//! In-process VPN status + meta-protocol orchestration.

use super::backend::{select_backend, ConnectParams, TunnelSession};
use super::config_import::parse_and_resolve;
use super::models::{
    AndVpnConfig, AndVpnServerInfo, ProfilesResult, ProfilesState, ConnectRequest, ConnectResult, DemoServersResponse, ImportRequest,
    ImportResult, ProtocolsResponse, VpnStatusSnapshotDto,
};
use super::protocols::{all_capabilities, current_os};
use super::profiles::ProfileStore;
use super::session::SessionClient;
use super::cleanup::cleanup_owned_orphans;
use super::traffic::{read_traffic, TrafficTracker};
use chrono::Utc;
use parking_lot::Mutex;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

/// Default heartbeat cadence when the imported config does not specify one.
const DEFAULT_HEARTBEAT_SECS: u64 = 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnState {
    Disconnected,
    Connecting,
    Connected,
    Disconnecting,
    Failed,
}

impl ConnState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Disconnected => "disconnected",
            Self::Connecting => "connecting",
            Self::Connected => "connected",
            Self::Disconnecting => "disconnecting",
            Self::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone)]
pub struct VpnStatusSnapshot {
    pub state: ConnState,
    pub protocol: Option<String>,
    pub server_id: Option<String>,
    pub message: Option<String>,
    pub connected_since_ms: Option<i64>,
    pub session_token: Option<String>,
    pub device_id: Option<String>,
    pub stub: bool,
    pub bytes_rx: Option<u64>,
    pub bytes_tx: Option<u64>,
    pub rx_bps: Option<u64>,
    pub tx_bps: Option<u64>,
    pub packets_rx: Option<u64>,
    pub packets_tx: Option<u64>,
}

impl Default for VpnStatusSnapshot {
    fn default() -> Self {
        Self {
            state: ConnState::Disconnected,
            protocol: None,
            server_id: None,
            message: Some("Ready to connect".into()),
            connected_since_ms: None,
            session_token: None,
            device_id: None,
            stub: true,
            bytes_rx: None,
            bytes_tx: None,
            rx_bps: None,
            tx_bps: None,
            packets_rx: None,
            packets_tx: None,
        }
    }
}

impl VpnStatusSnapshot {
    pub fn to_dto(&self) -> VpnStatusSnapshotDto {
        VpnStatusSnapshotDto {
            state: self.state.as_str().into(),
            protocol: self.protocol.clone(),
            server_id: self.server_id.clone(),
            message: self.message.clone(),
            connected_since_ms: self.connected_since_ms,
            stub: self.stub,
            bytes_rx: self.bytes_rx,
            bytes_tx: self.bytes_tx,
            rx_bps: self.rx_bps,
            tx_bps: self.tx_bps,
            packets_rx: self.packets_rx,
            packets_tx: self.packets_tx,
        }
    }

    fn clear_traffic(&mut self) {
        self.bytes_rx = None;
        self.bytes_tx = None;
        self.rx_bps = None;
        self.tx_bps = None;
        self.packets_rx = None;
        self.packets_tx = None;
    }
}

struct ManagerInner {
    status: VpnStatusSnapshot,
    tunnel: Option<TunnelSession>,
    heartbeat_stop: Option<Arc<AtomicBool>>,
    stats_stop: Option<Arc<AtomicBool>>,
    /// Every imported profile; the active one supplies servers (preferred over demo).
    profiles: ProfileStore,
}

pub struct VpnManager {
    inner: Arc<Mutex<ManagerInner>>,
    /// Where `profiles.json` lives; `None` keeps profiles in memory only.
    store_path: Option<PathBuf>,
}

impl Default for VpnManager {
    fn default() -> Self {
        Self::build(None)
    }
}

fn stop_flag(flag: &Option<Arc<AtomicBool>>) {
    if let Some(stop) = flag {
        stop.store(true, Ordering::SeqCst);
    }
}

fn stop_heartbeat(flag: &Option<Arc<AtomicBool>>) {
    stop_flag(flag);
}

fn spawn_heartbeat(session_token: String, interval_secs: u64) -> Arc<AtomicBool> {
    let stop = Arc::new(AtomicBool::new(false));
    let stop_flag = Arc::clone(&stop);
    let interval = interval_secs.max(15);
    thread::spawn(move || {
        loop {
            for _ in 0..interval {
                if stop_flag.load(Ordering::SeqCst) {
                    return;
                }
                thread::sleep(Duration::from_secs(1));
            }
            if stop_flag.load(Ordering::SeqCst) {
                return;
            }
            if let Ok(client) = SessionClient::new() {
                let _ = client.heartbeat(&session_token);
            }
        }
    });
    stop
}

fn spawn_stats_poller(
    manager: Arc<Mutex<ManagerInner>>,
    protocol: String,
    tunnel_name: Option<String>,
) -> Arc<AtomicBool> {
    let stop = Arc::new(AtomicBool::new(false));
    let stop_flag = Arc::clone(&stop);
    thread::spawn(move || {
        let mut tracker = TrafficTracker::default();
        while !stop_flag.load(Ordering::SeqCst) {
            if let Some((rx, tx, prx, ptx)) =
                read_traffic(&protocol, tunnel_name.as_deref())
            {
                let snap = tracker.update(rx, tx, (prx, ptx));
                let mut guard = manager.lock();
                if guard.status.state == ConnState::Connected {
                    guard.status.bytes_rx = Some(snap.bytes_rx);
                    guard.status.bytes_tx = Some(snap.bytes_tx);
                    guard.status.rx_bps = Some(snap.rx_bps);
                    guard.status.tx_bps = Some(snap.tx_bps);
                    guard.status.packets_rx = snap.packets_rx;
                    guard.status.packets_tx = snap.packets_tx;
                }
            }
            for _ in 0..10 {
                if stop_flag.load(Ordering::SeqCst) {
                    return;
                }
                thread::sleep(Duration::from_millis(100));
            }
        }
    });
    stop
}

impl VpnManager {
    fn build(store_path: Option<PathBuf>) -> Self {
        let profiles = store_path
            .as_deref()
            .map(ProfileStore::load)
            .unwrap_or_default();
        Self {
            inner: Arc::new(Mutex::new(ManagerInner {
                status: VpnStatusSnapshot::default(),
                tunnel: None,
                heartbeat_stop: None,
                stats_stop: None,
                profiles,
            })),
            store_path,
        }
    }

    /// Manager that persists profiles to `store_path` (loaded immediately).
    pub fn with_store(store_path: PathBuf) -> Self {
        Self::build(Some(store_path))
    }

    fn persist(&self, store: &ProfileStore) -> Result<(), String> {
        match &self.store_path {
            Some(path) => store
                .save(path)
                .map_err(|e| format!("Could not save profiles: {e}")),
            None => Ok(()),
        }
    }

    fn profiles_result(&self, ok: bool, message: String, store: &ProfileStore) -> ProfilesResult {
        ProfilesResult {
            ok,
            message,
            state: ProfilesState::from_store(store),
        }
    }

    pub fn profiles(&self) -> ProfilesState {
        ProfilesState::from_store(&self.inner.lock().profiles)
    }

    /// Add (or refresh) a profile and make it active.
    pub fn add_profile(&self, cfg: AndVpnConfig) -> ProfilesResult {
        let mut guard = self.inner.lock();
        let name = cfg.device_name.clone();
        let replaced = guard.profiles.upsert(cfg);
        let saved = self.persist(&guard.profiles);
        let message = match (&saved, replaced) {
            (Err(e), _) => e.clone(),
            (Ok(()), true) => format!("Updated profile “{name}”."),
            (Ok(()), false) => format!("Added profile “{name}”."),
        };
        self.profiles_result(saved.is_ok(), message, &guard.profiles)
    }

    fn tunnel_busy(guard: &ManagerInner) -> bool {
        matches!(
            guard.status.state,
            ConnState::Connected | ConnState::Connecting | ConnState::Disconnecting
        )
    }

    /// Switch the active profile. Refused while a tunnel is up so the UI must
    /// disconnect first (the tunnel was built from the previous profile).
    pub fn select_profile(&self, id: &str) -> ProfilesResult {
        let mut guard = self.inner.lock();
        if Self::tunnel_busy(&guard) && guard.profiles.active_id.as_deref() != Some(id) {
            let msg = "Disconnect before switching profiles.".to_string();
            return self.profiles_result(false, msg, &guard.profiles);
        }
        match guard.profiles.select(id) {
            Ok(()) => {
                let saved = self.persist(&guard.profiles);
                let msg = saved.clone().err().unwrap_or_else(|| "Profile switched.".into());
                self.profiles_result(saved.is_ok(), msg, &guard.profiles)
            }
            Err(e) => self.profiles_result(false, e.to_string(), &guard.profiles),
        }
    }

    pub fn remove_profile(&self, id: &str) -> ProfilesResult {
        let mut guard = self.inner.lock();
        if Self::tunnel_busy(&guard) && guard.profiles.active_id.as_deref() == Some(id) {
            let msg = "Disconnect before removing the active profile.".to_string();
            return self.profiles_result(false, msg, &guard.profiles);
        }
        match guard.profiles.remove(id) {
            Ok(()) => {
                let saved = self.persist(&guard.profiles);
                let msg = saved.clone().err().unwrap_or_else(|| "Profile removed.".into());
                self.profiles_result(saved.is_ok(), msg, &guard.profiles)
            }
            Err(e) => self.profiles_result(false, e.to_string(), &guard.profiles),
        }
    }

    pub fn status(&self) -> VpnStatusSnapshotDto {
        self.inner.lock().status.to_dto()
    }

    pub fn protocols(&self) -> ProtocolsResponse {
        ProtocolsResponse {
            os: current_os().into(),
            protocols: all_capabilities(),
        }
    }

    pub fn list_servers(&self) -> DemoServersResponse {
        // Prefer servers embedded in the last imported `.andvpn` (same as
        // Windows/Android). Optionally try the public client API; Clerk often
        // redirects unauthenticated callers, so failure falls through.
        {
            let guard = self.inner.lock();
            if let Some(active) = guard.profiles.active() {
                if !active.servers.is_empty() {
                    return DemoServersResponse {
                        servers: active.servers.clone(),
                    };
                }
            }
        }

        if let Some(live) = fetch_client_servers() {
            return DemoServersResponse { servers: live };
        }

        // Demo placeholder only — real locations come from an imported `.andvpn`.
        DemoServersResponse {
            servers: demo_placeholder_servers(),
        }
    }

    pub fn import_config(&self, req: ImportRequest) -> ImportResult {
        match parse_and_resolve(&req.raw) {
            Ok(mut parsed) => {
                name_bare_profile(&mut parsed.config, req.name.as_deref());
                let saved = self.add_profile(parsed.config.clone());
                ImportResult {
                    ok: saved.ok,
                    message: if saved.ok {
                        format!(
                            "Imported ({}) with {} protocol(s). {}",
                            parsed.source,
                            parsed.config.protocols.len(),
                            saved.message
                        )
                    } else {
                        saved.message
                    },
                    config: Some(parsed.config),
                }
            }
            Err(err) => ImportResult {
                ok: false,
                message: err.to_string(),
                config: None,
            },
        }
    }

    pub fn connect(&self, req: ConnectRequest) -> ConnectResult {
        {
            let mut guard = self.inner.lock();
            if guard.status.state == ConnState::Connected
                || guard.status.state == ConnState::Connecting
            {
                return ConnectResult {
                    ok: false,
                    message: "Already connected or connecting.".into(),
                    status: guard.status.to_dto(),
                };
            }
            guard.status.state = ConnState::Connecting;
            guard.status.protocol = Some(req.protocol.clone());
            guard.status.message = Some(format!("Connecting via {}…", req.protocol));
            guard.status.connected_since_ms = None;
            guard.status.stub = true;
        }

        let mut session_token = None;
        let mut device_id = None;
        let mut session_note: Option<String> = None;
        if let Some(id) = req.device_id.as_deref() {
            if !id.is_empty() {
                device_id = Some(id.to_string());
                match SessionClient::new() {
                    Ok(client) => match client.start(id, &req.protocol, req.device_token.as_deref())
                    {
                        Ok(token) => session_token = Some(token),
                        Err(err) => {
                            session_note =
                                Some(format!("Session start skipped ({err}). Continuing."));
                        }
                    },
                    Err(err) => {
                        session_note =
                            Some(format!("Session client unavailable ({err}). Continuing."));
                    }
                }
            }
        }

        let config = req.config.clone().unwrap_or_default();
        if config.trim().is_empty() {
            let mut guard = self.inner.lock();
            let message = format!(
                "No {} config blob — import a multi-protocol .andvpn (or protocol profile) first.",
                req.protocol
            );
            guard.status = VpnStatusSnapshot {
                state: ConnState::Failed,
                protocol: Some(req.protocol),
                message: Some(message.clone()),
                stub: true,
                ..VpnStatusSnapshot::default()
            };
            return ConnectResult {
                ok: false,
                message,
                status: guard.status.to_dto(),
            };
        }

        let backend = select_backend(&req.protocol);
        let params = ConnectParams {
            protocol: req.protocol.clone(),
            config,
            endpoint: req.endpoint.clone(),
            port: req.port,
        };

        match backend.connect(&params) {
            Ok(session) => {
                let mut guard = self.inner.lock();
                stop_heartbeat(&guard.heartbeat_stop);
                stop_flag(&guard.stats_stop);
                guard.heartbeat_stop = None;
                guard.stats_stop = None;
                let live = session.live;
                let tunnel_name = session.tunnel_name.clone();
                let mut message = session.message.clone();
                if let Some(note) = session_note {
                    message = format!("{message} ({note})");
                }
                if let Some(ref token) = session_token {
                    guard.heartbeat_stop =
                        Some(spawn_heartbeat(token.clone(), DEFAULT_HEARTBEAT_SECS));
                }
                if live {
                    guard.stats_stop = Some(spawn_stats_poller(
                        Arc::clone(&self.inner),
                        req.protocol.clone(),
                        tunnel_name,
                    ));
                }
                guard.tunnel = Some(session);
                guard.status = VpnStatusSnapshot {
                    state: ConnState::Connected,
                    protocol: Some(req.protocol),
                    server_id: None,
                    message: Some(message.clone()),
                    connected_since_ms: Some(Utc::now().timestamp_millis()),
                    session_token,
                    device_id,
                    stub: !live,
                    bytes_rx: Some(0),
                    bytes_tx: Some(0),
                    rx_bps: Some(0),
                    tx_bps: Some(0),
                    packets_rx: None,
                    packets_tx: None,
                };
                ConnectResult {
                    ok: true,
                    message,
                    status: guard.status.to_dto(),
                }
            }
            Err(err) => {
                // Tear down any AndVPN Desktop orphans from the failed attempt;
                // never touch Desktop\AndVPN strip.
                cleanup_owned_orphans();
                let mut guard = self.inner.lock();
                stop_heartbeat(&guard.heartbeat_stop);
                stop_flag(&guard.stats_stop);
                guard.heartbeat_stop = None;
                guard.stats_stop = None;
                guard.tunnel = None;
                let message = super::helper::sanitize_user_error(&err.to_string());
                guard.status = VpnStatusSnapshot {
                    state: ConnState::Failed,
                    protocol: Some(req.protocol),
                    server_id: None,
                    message: Some(message.clone()),
                    connected_since_ms: None,
                    session_token: None,
                    device_id: None,
                    stub: true,
                    ..VpnStatusSnapshot::default()
                };
                ConnectResult {
                    ok: false,
                    message,
                    status: guard.status.to_dto(),
                }
            }
        }
    }

    pub fn disconnect(&self) -> ConnectResult {
        let (handle, session_token, device_id) = {
            let mut guard = self.inner.lock();
            if guard.status.state == ConnState::Disconnected && guard.tunnel.is_none() {
                return ConnectResult {
                    ok: true,
                    message: "Already disconnected.".into(),
                    status: guard.status.to_dto(),
                };
            }
            stop_heartbeat(&guard.heartbeat_stop);
            stop_flag(&guard.stats_stop);
            guard.heartbeat_stop = None;
            guard.stats_stop = None;
            guard.status.state = ConnState::Disconnecting;
            guard.status.message = Some("Disconnecting…".into());
            guard.status.clear_traffic();
            (
                guard.tunnel.take(),
                guard.status.session_token.clone(),
                guard.status.device_id.clone(),
            )
        };

        if let (Some(token), Some(dev)) = (session_token, device_id) {
            if let Ok(client) = SessionClient::new() {
                let _ = client.end(&token, &dev);
            }
        }

        let mut disconnect_err: Option<String> = None;
        if let Some(session) = handle {
            let backend = select_backend(session.protocol.as_str());
            if let Err(err) = backend.disconnect(&session) {
                disconnect_err = Some(err.to_string());
            }
        }
        // Always sweep AndVPN Desktop orphans (never the Desktop\AndVPN strip).
        cleanup_owned_orphans();

        let mut guard = self.inner.lock();
        guard.tunnel = None;
        guard.status = VpnStatusSnapshot {
            message: Some(if let Some(ref e) = disconnect_err {
                format!("Disconnect incomplete: {e}")
            } else {
                "Disconnected".into()
            }),
            ..VpnStatusSnapshot::default()
        };

        ConnectResult {
            ok: disconnect_err.is_none(),
            message: guard.status.message.clone().unwrap_or_default(),
            status: guard.status.to_dto(),
        }
    }

    /// Best-effort teardown on app quit / crash path. Never blocks the UI long-term.
    pub fn shutdown_cleanup(&self) {
        let _ = self.disconnect();
        cleanup_owned_orphans();
    }
}

/// Bare `.conf` / `.ovpn` imports get the generic "Imported X" name; use the
/// file stem instead so several of them are distinguishable as profiles.
fn name_bare_profile(cfg: &mut AndVpnConfig, file_name: Option<&str>) {
    if !cfg.device_name.starts_with("Imported ") {
        return;
    }
    let stem = file_name
        .and_then(|n| std::path::Path::new(n).file_stem())
        .and_then(|s| s.to_str())
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "qr-code");
    if let Some(stem) = stem {
        cfg.device_name = stem.to_string();
        for server in &mut cfg.servers {
            server.name = stem.to_string();
        }
    }
}

fn demo_placeholder_servers() -> Vec<AndVpnServerInfo> {
    vec![
        AndVpnServerInfo {
            id: "vs.andgroupco.com".into(),
            name: "Primary Server".into(),
            location: "vs.andgroupco.com".into(),
            region: "global".into(),
            flag: "sg".into(),
            endpoint: Some("vs.andgroupco.com".into()),
            load: 0,
            protocols: vec![
                "WIREGUARD".into(),
                "OPENVPN".into(),
                "V2RAY".into(),
                "IPSEC".into(),
                "SOFTETHER".into(),
                "OPENCONNECT".into(),
            ],
            is_current: true,
        },
    ]
}

/// Best-effort live list. Returns None when Clerk redirects / auth is required.
fn fetch_client_servers() -> Option<Vec<AndVpnServerInfo>> {
    use super::models::{BASE_URL, USER_AGENT};
    let client = reqwest::blocking::Client::builder()
        .user_agent(USER_AGENT)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(8))
        .build()
        .ok()?;
    let url = format!("{BASE_URL}/api/client/servers");
    let res = client.get(&url).header("Accept", "application/json").send().ok()?;
    let status = res.status().as_u16();
    if !(200..300).contains(&status) {
        return None;
    }
    let body = res.text().ok()?;
    #[derive(serde::Deserialize)]
    struct ApiServer {
        id: String,
        name: String,
        #[serde(default)]
        location: String,
        #[serde(default)]
        region: String,
        #[serde(default)]
        endpoint: Option<String>,
        #[serde(default)]
        load: i32,
        #[serde(default)]
        flag: Option<String>,
        #[serde(default)]
        protocols: serde_json::Value,
    }
    #[derive(serde::Deserialize)]
    struct Envelope {
        #[serde(default)]
        servers: Vec<ApiServer>,
    }
    let env: Envelope = serde_json::from_str(&body).ok()?;
    if env.servers.is_empty() {
        return None;
    }
    Some(
        env.servers
            .into_iter()
            .enumerate()
            .map(|(i, s)| {
                let protocols = match s.protocols {
                    serde_json::Value::Array(arr) => arr
                        .iter()
                        .filter_map(|v| v.as_str().map(|s| s.to_ascii_uppercase()))
                        .collect(),
                    serde_json::Value::Object(map) => map
                        .iter()
                        .filter(|(_, v)| !v.is_null())
                        .map(|(k, _)| match k.to_ascii_lowercase().as_str() {
                            "wireguard" => "WIREGUARD".into(),
                            "openvpn" => "OPENVPN".into(),
                            "ipsec" => "IPSEC".into(),
                            "softether" => "SOFTETHER".into(),
                            "openconnect" => "OPENCONNECT".into(),
                            "v2ray" => "V2RAY".into(),
                            other => other.to_ascii_uppercase(),
                        })
                        .collect(),
                    _ => Vec::new(),
                };
                AndVpnServerInfo {
                    id: s.id,
                    name: s.name,
                    location: s.location,
                    region: s.region,
                    flag: s.flag.unwrap_or_else(|| "un".into()),
                    endpoint: s.endpoint,
                    load: s.load,
                    protocols,
                    is_current: i == 0,
                }
            })
            .collect(),
    )
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::vpn::config_import::parse_and_resolve;

    fn wg_conf(host: &str) -> String {
        format!("[Interface]\nPrivateKey=abc\n[Peer]\nPublicKey=def\nEndpoint={host}:51820\n")
    }

    fn profile(id: &str) -> AndVpnConfig {
        let mut cfg = parse_and_resolve(&wg_conf("1.2.3.4")).unwrap().config;
        cfg.device_id = id.into();
        cfg.device_name = id.into();
        cfg
    }

    #[test]
    fn importing_twice_keeps_both_profiles() {
        let m = VpnManager::default();
        assert!(m.import_config(ImportRequest { raw: wg_conf("1.1.1.1"), name: None }).ok);
        std::thread::sleep(std::time::Duration::from_millis(1100)); // unique local-* id
        assert!(m.import_config(ImportRequest { raw: wg_conf("2.2.2.2"), name: None }).ok);
        let state = m.profiles();
        assert_eq!(state.profiles.len(), 2);
        assert_eq!(state.active_id.as_deref(), Some(state.profiles[1].device_id.as_str()));
    }

    #[test]
    fn bare_conf_import_is_named_after_the_file() {
        let m = VpnManager::default();
        let res = m.import_config(ImportRequest {
            raw: wg_conf("9.9.9.9"),
            name: Some("Office VPN.conf".into()),
        });
        assert!(res.ok);
        let cfg = res.config.unwrap();
        assert_eq!(cfg.device_name, "Office VPN");
        assert_eq!(m.profiles().profiles[0].servers[0].name, "Office VPN");
    }

    #[test]
    fn switching_profile_changes_server_list() {
        let m = VpnManager::default();
        let mut a = profile("a");
        a.servers[0].name = "Server A".into();
        let mut b = profile("b");
        b.servers[0].name = "Server B".into();
        m.add_profile(a);
        m.add_profile(b);
        assert_eq!(m.list_servers().servers[0].name, "Server B");
        assert!(m.select_profile("a").ok);
        assert_eq!(m.list_servers().servers[0].name, "Server A");
    }

    #[test]
    fn switch_and_remove_active_are_refused_while_connected() {
        let m = VpnManager::default();
        m.add_profile(profile("a"));
        m.add_profile(profile("b"));
        m.inner.lock().status.state = ConnState::Connected;

        let denied = m.select_profile("a");
        assert!(!denied.ok);
        assert_eq!(denied.state.active_id.as_deref(), Some("b"));
        assert!(!m.remove_profile("b").ok);
        // Removing a non-active profile is fine while connected.
        assert!(m.remove_profile("a").ok);

        m.inner.lock().status.state = ConnState::Disconnected;
        assert!(m.remove_profile("b").ok);
        assert!(m.profiles().profiles.is_empty());
    }

    #[test]
    fn profiles_survive_restart_via_store_file() {
        let mut path = std::env::temp_dir();
        path.push(format!("andvpn-state-test-{}", std::process::id()));
        path.push("profiles.json");
        {
            let m = VpnManager::with_store(path.clone());
            m.add_profile(profile("a"));
            m.add_profile(profile("b"));
            m.select_profile("a");
        }
        let reopened = VpnManager::with_store(path.clone());
        let st = reopened.profiles();
        assert_eq!(st.profiles.len(), 2);
        assert_eq!(st.active_id.as_deref(), Some("a"));
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
