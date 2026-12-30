//! Data used per profile, counted by this app and kept on this computer only.
//! The same shape as the phone app: a total per day, and per hour for today.
//! Traffic the app never read a counter for is missing, not guessed.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const FILE_NAME: &str = "usage-history.json";

/// "2026-12-30" or "2026-12-30T13" -> [received, sent]
pub type Buckets = BTreeMap<String, [u64; 2]>;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProfileUsage {
    pub days: Buckets,
    pub hours: Buckets,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    profiles: BTreeMap<String, ProfileUsage>,
}

#[derive(Debug, Default)]
pub struct UsageHistory {
    path: Option<PathBuf>,
    stored: Stored,
}

fn add_to(buckets: &mut Buckets, key: &str, received: u64, sent: u64) {
    let entry = buckets.entry(key.to_string()).or_insert([0, 0]);
    entry[0] = entry[0].saturating_add(received);
    entry[1] = entry[1].saturating_add(sent);
}

impl UsageHistory {
    pub fn load(path: Option<PathBuf>) -> Self {
        let stored = match path.as_deref().map(std::fs::read_to_string) {
            Some(Ok(raw)) => serde_json::from_str(&raw).unwrap_or_else(|err| {
                eprintln!("Could not read AndVPN usage history: {err}");
                keep_aside(path.as_deref());
                Stored::default()
            }),
            _ => Stored::default(),
        };
        Self { path, stored }
    }

    /// `hour` is the local time as "2026-12-30T13".
    pub fn add(&mut self, profile: &str, hour: &str, received: u64, sent: u64) {
        if profile.is_empty() || hour.len() < 10 || (received == 0 && sent == 0) {
            return;
        }
        let day = &hour[..10];
        let usage = self.stored.profiles.entry(profile.to_string()).or_default();
        add_to(&mut usage.days, day, received, sent);
        // Hours are only drawn for today.
        usage.hours.retain(|key, _| key.starts_with(day));
        add_to(&mut usage.hours, hour, received, sent);
    }

    pub fn profile(&self, profile: &str) -> ProfileUsage {
        self.stored
            .profiles
            .get(profile)
            .cloned()
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = self.path.as_deref() else {
            return;
        };
        // Written beside and renamed, so a crash cannot leave half a file.
        let next = path.with_extension("json.tmp");
        let result = serde_json::to_vec(&self.stored)
            .map_err(std::io::Error::other)
            .and_then(|bytes| std::fs::write(&next, bytes))
            .and_then(|()| std::fs::rename(&next, path));
        if let Err(err) = result {
            eprintln!("Could not save AndVPN usage history: {err}");
        }
    }
}

/// A file that cannot be read is kept, not written over.
fn keep_aside(path: Option<&Path>) {
    if let Some(path) = path {
        let _ = std::fs::rename(path, path.with_extension("json.unreadable"));
    }
}

pub fn local_hour_key() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_by_day_and_keeps_only_todays_hours() {
        let mut usage = UsageHistory::default();
        usage.add("a", "2026-12-29T23", 10, 1);
        usage.add("a", "2026-12-30T09", 5, 2);
        usage.add("a", "2026-12-30T09", 5, 2);
        usage.add("", "2026-12-30T09", 9, 9);
        let a = usage.profile("a");
        assert_eq!(a.days["2026-12-29"], [10, 1]);
        assert_eq!(a.days["2026-12-30"], [10, 4]);
        assert_eq!(a.hours.keys().collect::<Vec<_>>(), ["2026-12-30T09"]);
        assert_eq!(usage.profile("b"), ProfileUsage::default());
    }

    #[test]
    fn survives_a_restart_and_keeps_an_unreadable_file() {
        let dir = std::env::temp_dir().join(format!("andvpn-usage-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(FILE_NAME);
        let mut usage = UsageHistory::load(Some(path.clone()));
        usage.add("a", "2026-12-30T09", 7, 3);
        usage.save();
        usage.save();
        let again = UsageHistory::load(Some(path.clone()));
        assert_eq!(again.profile("a").days["2026-12-30"], [7, 3]);
        std::fs::write(&path, "not json").unwrap();
        assert_eq!(
            UsageHistory::load(Some(path.clone())).profile("a"),
            ProfileUsage::default()
        );
        assert!(path.with_extension("json.unreadable").is_file());
        let _ = std::fs::remove_dir_all(dir);
    }
}
