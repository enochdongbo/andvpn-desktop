//! Multi-profile storage — every imported `.andvpn` is kept (not overwritten).
//!
//! Persisted as `profiles.json` in the app data dir. Same shape as the Android
//! profile list: a set of configs keyed by `deviceId` plus one active id.

use super::models::AndVpnConfig;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::Path;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileStore {
    #[serde(default)]
    pub active_id: Option<String>,
    #[serde(default)]
    pub profiles: Vec<AndVpnConfig>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileError {
    NotFound,
    EmptyName,
}

impl std::fmt::Display for ProfileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFound => write!(f, "Profile not found."),
            Self::EmptyName => write!(f, "Profile name cannot be empty."),
        }
    }
}

impl ProfileStore {
    /// Load from disk; a missing or corrupt file yields an empty store.
    pub fn load(path: &Path) -> Self {
        let Ok(text) = fs::read_to_string(path) else {
            return Self::default();
        };
        let mut store: Self = serde_json::from_str(&text).unwrap_or_default();
        store.normalize();
        store
    }

    /// Atomic-ish save (write temp file, then rename).
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json)?;
        if path.exists() {
            let _ = fs::remove_file(path);
        }
        fs::rename(&tmp, path)
    }

    /// Keep `active_id` pointing at an existing profile (or none when empty).
    fn normalize(&mut self) {
        let valid = self
            .active_id
            .as_ref()
            .map(|id| self.profiles.iter().any(|p| &p.device_id == id))
            .unwrap_or(false);
        if !valid {
            self.active_id = self.profiles.first().map(|p| p.device_id.clone());
        }
    }

    pub fn active(&self) -> Option<&AndVpnConfig> {
        let id = self.active_id.as_ref()?;
        self.profiles.iter().find(|p| &p.device_id == id)
    }

    /// Add a profile (or refresh one with the same `deviceId`) and make it
    /// active. Returns `true` when an existing profile was replaced.
    pub fn upsert(&mut self, cfg: AndVpnConfig) -> bool {
        let id = cfg.device_id.clone();
        let replaced = if let Some(slot) = self.profiles.iter_mut().find(|p| p.device_id == id) {
            *slot = cfg;
            true
        } else {
            self.profiles.push(cfg);
            false
        };
        self.active_id = Some(id);
        replaced
    }

    pub fn select(&mut self, id: &str) -> Result<(), ProfileError> {
        if self.profiles.iter().any(|p| p.device_id == id) {
            self.active_id = Some(id.to_string());
            Ok(())
        } else {
            Err(ProfileError::NotFound)
        }
    }

    /// Rename a profile's display name (`device_name`). Does not change active id.
    pub fn rename(&mut self, id: &str, name: &str) -> Result<(), ProfileError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(ProfileError::EmptyName);
        }
        if let Some(slot) = self.profiles.iter_mut().find(|p| p.device_id == id) {
            slot.device_name = trimmed.to_string();
            Ok(())
        } else {
            Err(ProfileError::NotFound)
        }
    }

    /// Remove a profile; if it was active, fall back to the first remaining.
    pub fn remove(&mut self, id: &str) -> Result<(), ProfileError> {
        let before = self.profiles.len();
        self.profiles.retain(|p| p.device_id != id);
        if self.profiles.len() == before {
            return Err(ProfileError::NotFound);
        }
        self.normalize();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vpn::models::AndVpnConnectionMeta;

    fn cfg(id: &str, name: &str) -> AndVpnConfig {
        AndVpnConfig {
            version: 1,
            device_id: id.into(),
            device_name: name.into(),
            ip_address: String::new(),
            created_at: None,
            expires_at: None,
            active_protocol: "WIREGUARD".into(),
            protocols: vec![],
            servers: vec![],
            connection: AndVpnConnectionMeta {
                session_endpoint: "https://example.test/api/vpn/session".into(),
                heartbeat_interval: 60,
                client_type: "andvpn-app".into(),
                fetch_url: None,
                fetch_token: None,
            },
        }
    }

    fn temp_path(tag: &str) -> std::path::PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!(
            "andvpn-profiles-test-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        p.push("profiles.json");
        p
    }

    #[test]
    fn second_import_adds_instead_of_overwriting() {
        let mut s = ProfileStore::default();
        assert!(!s.upsert(cfg("a", "Alpha")));
        assert!(!s.upsert(cfg("b", "Bravo")));
        assert_eq!(s.profiles.len(), 2);
        assert_eq!(s.active().unwrap().device_id, "b");
    }

    #[test]
    fn same_device_id_refreshes_in_place() {
        let mut s = ProfileStore::default();
        s.upsert(cfg("a", "Alpha"));
        s.upsert(cfg("b", "Bravo"));
        assert!(s.upsert(cfg("a", "Alpha v2")));
        assert_eq!(s.profiles.len(), 2);
        assert_eq!(s.profiles[0].device_name, "Alpha v2");
        assert_eq!(s.active_id.as_deref(), Some("a"));
    }

    #[test]
    fn select_switches_active_and_rejects_unknown() {
        let mut s = ProfileStore::default();
        s.upsert(cfg("a", "Alpha"));
        s.upsert(cfg("b", "Bravo"));
        s.select("a").unwrap();
        assert_eq!(s.active().unwrap().device_name, "Alpha");
        assert_eq!(s.select("zzz"), Err(ProfileError::NotFound));
        assert_eq!(s.active_id.as_deref(), Some("a"));
    }

    #[test]
    fn rename_updates_display_name() {
        let mut s = ProfileStore::default();
        s.upsert(cfg("a", "Alpha"));
        s.rename("a", "  Office  ").unwrap();
        assert_eq!(s.profiles[0].device_name, "Office");
        assert_eq!(s.rename("a", "   "), Err(ProfileError::EmptyName));
        assert_eq!(s.rename("zzz", "X"), Err(ProfileError::NotFound));
    }

    #[test]
    fn removing_active_falls_back_then_empties() {
        let mut s = ProfileStore::default();
        s.upsert(cfg("a", "Alpha"));
        s.upsert(cfg("b", "Bravo"));
        s.remove("b").unwrap();
        assert_eq!(s.active_id.as_deref(), Some("a"));
        assert_eq!(s.remove("nope"), Err(ProfileError::NotFound));
        s.remove("a").unwrap();
        assert!(s.active().is_none());
        assert!(s.profiles.is_empty());
    }

    #[test]
    fn persists_round_trip_and_survives_corruption() {
        let path = temp_path("rt");
        let mut s = ProfileStore::default();
        s.upsert(cfg("a", "Alpha"));
        s.upsert(cfg("b", "Bravo"));
        s.select("a").unwrap();
        s.save(&path).unwrap();

        let loaded = ProfileStore::load(&path);
        assert_eq!(loaded.profiles.len(), 2);
        assert_eq!(loaded.active_id.as_deref(), Some("a"));

        fs::write(&path, "{ not json").unwrap();
        let broken = ProfileStore::load(&path);
        assert!(broken.profiles.is_empty());
        assert!(broken.active_id.is_none());

        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn load_repairs_dangling_active_id() {
        let path = temp_path("repair");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut s = ProfileStore::default();
        s.upsert(cfg("a", "Alpha"));
        s.active_id = Some("ghost".into());
        s.save(&path).unwrap();
        let loaded = ProfileStore::load(&path);
        assert_eq!(loaded.active_id.as_deref(), Some("a"));
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
}
