//! In-process VPN status + meta-protocol orchestration.

use super::backend::{
    select_backend, BackendError, ConnectParams, TunnelSession, VpnBackend, XrayStatsApi,
};
use super::cleanup::cleanup_owned_orphans;
use super::config_import::parse_and_resolve;
use super::models::{
    AndVpnConfig, AndVpnServerInfo, ConnectRequest, ConnectResult, DemoServersResponse,
    ImportRequest, ImportResult, ProfilesResult, ProfilesState, ProtocolsResponse,
    VpnStatusSnapshotDto,
};
use super::profiles::ProfileStore;
use super::protocols::{all_capabilities, current_os, session_protocol};
use super::session::{HeartbeatOutcome, SessionClient};
use super::traffic::{
    load_daily_totals, local_date_key, read_traffic, save_daily_totals, DailyTrafficTotals,
    TrafficTracker,
};
use super::usage::{local_hour_key, ProfileUsage, UsageHistory};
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
            bytes_rx_today: None,
            bytes_tx_today: None,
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
    daily_traffic: DailyTrafficTotals,
    usage: UsageHistory,
    tunnel: Option<TunnelSession>,
    heartbeat_stop: Option<Arc<AtomicBool>>,
    stats_stop: Option<Arc<AtomicBool>>,
    /// Cancel signal for an in-flight `connect()` so `disconnect()` aborts promptly.
    connect_cancel: Option<Arc<AtomicBool>>,
    /// Monotonically incremented on every connect/disconnect to prevent stale commits.
    connect_attempt: u64,
    /// Every imported profile; the active one supplies servers (preferred over demo).
    profiles: ProfileStore,
}

#[derive(Clone)]
pub struct VpnManager {
    inner: Arc<Mutex<ManagerInner>>,
    /// Where `profiles.json` lives; `None` keeps profiles in memory only.
    store_path: Option<PathBuf>,
    traffic_store_path: Option<PathBuf>,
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

/// What a heartbeat needs to open a new session for the same connection.
struct HeartbeatIdentity {
    device_id: String,
    protocol: String,
    device_token: Option<String>,
}

fn spawn_heartbeat(
    manager: Arc<Mutex<ManagerInner>>,
    mut session_token: String,
    identity: HeartbeatIdentity,
    interval_secs: u64,
) -> Arc<AtomicBool> {
    let stop = Arc::new(AtomicBool::new(false));
    let stop_flag = Arc::clone(&stop);
    let interval = interval_secs.max(15);
    thread::spawn(move || loop {
        for _ in 0..interval {
            if stop_flag.load(Ordering::SeqCst) {
                return;
            }
            thread::sleep(Duration::from_secs(1));
        }
        if stop_flag.load(Ordering::SeqCst) {
            return;
        }
        let bytes = {
            let guard = manager.lock();
            guard.status.bytes_rx.zip(guard.status.bytes_tx)
        };
        let Ok(client) = SessionClient::new() else {
            continue;
        };
        match client.heartbeat(&session_token, bytes) {
            Ok(HeartbeatOutcome::Ended) => return,
            Ok(HeartbeatOutcome::Restart) => {
                let Ok(token) = client.start(
                    &identity.device_id,
                    &identity.protocol,
                    identity.device_token.as_deref(),
                ) else {
                    continue;
                };
                // Disconnected while the request was out: close it again.
                let mut guard = manager.lock();
                if stop_flag.load(Ordering::SeqCst) {
                    drop(guard);
                    let _ = client.end(&token, &identity.device_id);
                    return;
                }
                guard.status.session_token = Some(token.clone());
                session_token = token;
            }
            Ok(HeartbeatOutcome::Ok | HeartbeatOutcome::Retry) | Err(_) => {}
        }
    });
    stop
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
use super::tunnel_counters::{read as read_interface, tunnel_interface as find_interface};

/// Windows finds the tunnel's adapter itself, in `read_traffic`.
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn find_interface() -> Option<String> {
    None
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn read_interface(_name: &str) -> Option<super::traffic::TrafficCounters> {
    None
}

fn spawn_stats_poller(
    manager: Arc<Mutex<ManagerInner>>,
    protocol: String,
    tunnel_name: Option<String>,
    xray_stats_api: Option<XrayStatsApi>,
    traffic_store_path: Option<PathBuf>,
    interface: Option<String>,
) -> Arc<AtomicBool> {
    let stop = Arc::new(AtomicBool::new(false));
    let stop_flag = Arc::clone(&stop);
    thread::spawn(move || {
        let mut tracker = TrafficTracker::default();
        let mut last_saved = std::time::Instant::now();
        while !stop_flag.load(Ordering::SeqCst) {
            // macOS can end a tunnel by itself; stop saying "Connected" then.
            #[cfg(feature = "store")]
            if super::backend::store::dropped() {
                let mut guard = manager.lock();
                if guard.status.state == ConnState::Connected && !stop_flag.load(Ordering::SeqCst) {
                    guard.status.state = ConnState::Failed;
                    guard.status.message = Some("The VPN connection ended.".into());
                    guard.tunnel = None;
                    stop_heartbeat(&guard.heartbeat_stop);
                }
                break;
            }
            let reading = match interface.as_deref() {
                Some(name) => read_interface(name),
                None => read_traffic(&protocol, tunnel_name.as_deref(), xray_stats_api.as_ref()),
            };
            if let Some(counters) = reading {
                let snap = tracker.update(counters);
                let mut guard = manager.lock();
                if guard.status.state == ConnState::Connected {
                    let previous_rx = guard.status.bytes_rx.unwrap_or(0);
                    let previous_tx = guard.status.bytes_tx.unwrap_or(0);
                    let date = local_date_key();
                    let received = snap.bytes_rx.saturating_sub(previous_rx);
                    let sent = snap.bytes_tx.saturating_sub(previous_tx);
                    guard.daily_traffic.add(&date, received, sent);
                    let profile = guard.status.device_id.clone().unwrap_or_default();
                    guard.usage.add(&profile, &local_hour_key(), received, sent);
                    guard.status.bytes_rx = Some(snap.bytes_rx);
                    guard.status.bytes_tx = Some(snap.bytes_tx);
                    guard.status.rx_bps = Some(snap.rx_bps);
                    guard.status.tx_bps = Some(snap.tx_bps);
                    guard.status.packets_rx = snap.packets_rx;
                    guard.status.packets_tx = snap.packets_tx;
                    if last_saved.elapsed() >= Duration::from_secs(10) {
                        save_daily_totals(traffic_store_path.as_deref(), &guard.daily_traffic);
                        guard.usage.save();
                        last_saved = std::time::Instant::now();
                    }
                }
            }
            for _ in 0..10 {
                if stop_flag.load(Ordering::SeqCst) {
                    break;
                }
                thread::sleep(Duration::from_millis(100));
            }
        }
        manager.lock().usage.save();
    });
    stop
}

impl VpnManager {
    fn build(store_path: Option<PathBuf>) -> Self {
        let profiles = store_path
            .as_deref()
            .map(ProfileStore::load)
            .unwrap_or_default();
        let traffic_store_path = store_path
            .as_ref()
            .map(|path| path.with_file_name("traffic-totals.json"));
        let daily_traffic = load_daily_totals(traffic_store_path.as_deref());
        Self {
            inner: Arc::new(Mutex::new(ManagerInner {
                status: VpnStatusSnapshot::default(),
                daily_traffic,
                usage: UsageHistory::load(
                    store_path
                        .as_ref()
                        .map(|path| path.with_file_name(super::usage::FILE_NAME)),
                ),
                tunnel: None,
                heartbeat_stop: None,
                stats_stop: None,
                connect_cancel: None,
                connect_attempt: 0,
                profiles,
            })),
            store_path,
            traffic_store_path,
        }
    }

    fn status_dto(guard: &ManagerInner) -> VpnStatusSnapshotDto {
        let mut dto = guard.status.to_dto();
        let daily = guard.daily_traffic.for_today();
        dto.bytes_rx_today = Some(daily.bytes_rx);
        dto.bytes_tx_today = Some(daily.bytes_tx);
        dto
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
                let msg = saved
                    .clone()
                    .err()
                    .unwrap_or_else(|| "Profile switched.".into());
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
                let msg = saved
                    .clone()
                    .err()
                    .unwrap_or_else(|| "Profile removed.".into());
                self.profiles_result(saved.is_ok(), msg, &guard.profiles)
            }
            Err(e) => self.profiles_result(false, e.to_string(), &guard.profiles),
        }
    }

    /// Rename a profile. Refused while that profile is the connected/active tunnel.
    pub fn rename_profile(&self, id: &str, name: &str) -> ProfilesResult {
        let mut guard = self.inner.lock();
        if Self::tunnel_busy(&guard) && guard.profiles.active_id.as_deref() == Some(id) {
            let msg =
                "Disconnect or switch to another profile before renaming the connected one."
                    .to_string();
            return self.profiles_result(false, msg, &guard.profiles);
        }
        match guard.profiles.rename(id, name) {
            Ok(()) => {
                let saved = self.persist(&guard.profiles);
                let msg = saved
                    .clone()
                    .err()
                    .unwrap_or_else(|| "Profile renamed.".into());
                self.profiles_result(saved.is_ok(), msg, &guard.profiles)
            }
            Err(e) => self.profiles_result(false, e.to_string(), &guard.profiles),
        }
    }

    /// Data counted for one profile, by day and for today by hour.
    pub fn usage(&self, profile: &str) -> ProfileUsage {
        self.inner.lock().usage.profile(profile)
    }

    pub fn status(&self) -> VpnStatusSnapshotDto {
        let guard = self.inner.lock();
        Self::status_dto(&guard)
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
        let format_hint = req.format_hint.as_deref();
        match super::config_import::parse_and_resolve_with_hint(&req.raw, format_hint) {
            Ok(mut parsed) => {
                if let Some(message) = parsed.config.protocols.iter().find_map(|p| {
                    super::safety::check_profile(&p.protocol, &p.config).err()
                }) {
                    return ImportResult {
                        ok: false,
                        message,
                        config: None,
                    };
                }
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
        #[cfg(feature = "store")]
        let req = super::sign_in::with_sign_in(self, req);
        let backend = select_backend(&req.protocol);
        self.connect_with_backend(req, backend)
    }

    /// Connect using an injected backend (production uses `select_backend`; tests inject fakes).
    /// NEVER holds `self.inner` across network I/O, process spawns, sleeps, or helper IPC.
    pub(crate) fn connect_with_backend(
        &self,
        req: ConnectRequest,
        backend: Box<dyn VpnBackend>,
    ) -> ConnectResult {
        let (attempt, cancel) = {
            let mut guard = self.inner.lock();
            if guard.status.state == ConnState::Connected
                || guard.status.state == ConnState::Connecting
            {
                return ConnectResult {
                    ok: false,
                    message: "Already connected or connecting.".into(),
                    status: Self::status_dto(&guard),
                };
            }
            // Stop any lingering background pollers while transitioning into Connecting.
            stop_heartbeat(&guard.heartbeat_stop);
            stop_flag(&guard.stats_stop);
            guard.heartbeat_stop = None;
            guard.stats_stop = None;

            guard.connect_attempt = guard.connect_attempt.wrapping_add(1);
            let attempt = guard.connect_attempt;
            let cancel = Arc::new(AtomicBool::new(false));
            guard.connect_cancel = Some(Arc::clone(&cancel));
            guard.status.state = ConnState::Connecting;
            guard.status.protocol = Some(req.protocol.clone());
            guard.status.message = Some(format!("Connecting via {}…", req.protocol));
            guard.status.connected_since_ms = None;
            guard.status.clear_traffic();
            guard.status.stub = true;
            (attempt, cancel)
        };

        // Checked here too: profiles saved before this rule, or fetched from a
        // server, never went through the import check.
        let offered = req.config.as_deref().unwrap_or_default();
        if let Err(message) = super::safety::check_profile(&req.protocol, offered) {
            let mut guard = self.inner.lock();
            if guard.connect_attempt == attempt {
                guard.connect_cancel = None;
                guard.status = VpnStatusSnapshot {
                    state: ConnState::Failed,
                    protocol: Some(req.protocol),
                    message: Some(message.clone()),
                    stub: true,
                    ..VpnStatusSnapshot::default()
                };
            }
            return ConnectResult {
                ok: false,
                message,
                status: Self::status_dto(&guard),
            };
        }

        let mut session_token = None;
        let mut device_id = None;
        if !cancel.load(Ordering::SeqCst) {
            if let Some(id) = req.device_id.as_deref() {
                if !id.is_empty() {
                    device_id = Some(id.to_string());
                    match SessionClient::new() {
                        Ok(client) => {
                            match client.start(
                                id,
                                session_protocol(&req.protocol),
                                req.device_token.as_deref(),
                            ) {
                                Ok(token) => session_token = Some(token),
                                Err(err) => {
                                    eprintln!(
                                        "AndVPN session start failed; continuing with VPN connection: {err}"
                                    );
                                }
                            }
                        }
                        Err(err) => {
                            eprintln!(
                                "AndVPN session client unavailable; continuing with VPN connection: {err}"
                            );
                        }
                    }
                }
            }
        }

        if cancel.load(Ordering::SeqCst) {
            let guard = self.inner.lock();
            return ConnectResult {
                ok: false,
                message: "Connection cancelled.".into(),
                status: Self::status_dto(&guard),
            };
        }

        let config = req.config.clone().unwrap_or_default();
        if config.trim().is_empty() {
            let mut guard = self.inner.lock();
            if guard.connect_attempt != attempt || cancel.load(Ordering::SeqCst) {
                return ConnectResult {
                    ok: false,
                    message: "Connection cancelled.".into(),
                    status: Self::status_dto(&guard),
                };
            }
            guard.connect_cancel = None;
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
                status: Self::status_dto(&guard),
            };
        }

        let params = ConnectParams {
            protocol: req.protocol.clone(),
            config,
            endpoint: req.endpoint.clone(),
            port: req.port,
        };

        match backend.connect_cancellable(&params, &cancel) {
            Ok(session) => {
                // Looked up before taking the lock: it starts a system program.
                let interface = if cfg!(feature = "store")
                    || req.protocol.eq_ignore_ascii_case("V2RAY")
                {
                    None
                } else {
                    find_interface()
                };
                // Check if cancelled or superseded while connect was finishing.
                let superseded = {
                    let mut guard = self.inner.lock();
                    if cancel.load(Ordering::SeqCst) || guard.connect_attempt != attempt {
                        if guard.connect_attempt == attempt {
                            guard.connect_cancel = None;
                        }
                        true
                    } else {
                        stop_heartbeat(&guard.heartbeat_stop);
                        stop_flag(&guard.stats_stop);
                        guard.heartbeat_stop = None;
                        guard.stats_stop = None;
                        guard.connect_cancel = None;
                        let live = session.live;
                        let tunnel_name = session.tunnel_name.clone();
                        let message = session.message.clone();
                        if let Some(ref token) = session_token {
                            guard.heartbeat_stop = Some(spawn_heartbeat(
                                Arc::clone(&self.inner),
                                token.clone(),
                                HeartbeatIdentity {
                                    device_id: device_id.clone().unwrap_or_default(),
                                    protocol: req.protocol.clone(),
                                    device_token: req.device_token.clone(),
                                },
                                DEFAULT_HEARTBEAT_SECS,
                            ));
                        }
                        let xray_stats_api = session.xray_stats_api.clone();
                        let has_traffic_source = if cfg!(feature = "store") {
                            true
                        } else if req.protocol.eq_ignore_ascii_case("V2RAY") {
                            xray_stats_api.is_some()
                        } else {
                            cfg!(windows) || interface.is_some()
                        };
                        if live && has_traffic_source {
                            guard.stats_stop = Some(spawn_stats_poller(
                                Arc::clone(&self.inner),
                                req.protocol.clone(),
                                tunnel_name,
                                xray_stats_api,
                                self.traffic_store_path.clone(),
                                interface,
                            ));
                        }
                        guard.tunnel = Some(session.clone());
                        guard.status = VpnStatusSnapshot {
                            state: ConnState::Connected,
                            protocol: Some(req.protocol),
                            server_id: None,
                            message: Some(message.clone()),
                            connected_since_ms: Some(Utc::now().timestamp_millis()),
                            session_token,
                            device_id,
                            stub: !live,
                            bytes_rx: if has_traffic_source { Some(0) } else { None },
                            bytes_tx: if has_traffic_source { Some(0) } else { None },
                            rx_bps: if has_traffic_source { Some(0) } else { None },
                            tx_bps: if has_traffic_source { Some(0) } else { None },
                            packets_rx: None,
                            packets_tx: None,
                        };
                        return ConnectResult {
                            ok: true,
                            message,
                            status: Self::status_dto(&guard),
                        };
                    }
                };

                if superseded {
                    let _ = backend.disconnect(&session);
                    cleanup_owned_orphans();
                }
                let guard = self.inner.lock();
                ConnectResult {
                    ok: false,
                    message: "Connection cancelled.".into(),
                    status: Self::status_dto(&guard),
                }
            }
            Err(BackendError::Cancelled) => {
                let mut guard = self.inner.lock();
                if guard.connect_attempt == attempt {
                    guard.connect_cancel = None;
                }
                ConnectResult {
                    ok: false,
                    message: "Connection cancelled.".into(),
                    status: Self::status_dto(&guard),
                }
            }
            Err(err) => {
                if cancel.load(Ordering::SeqCst) {
                    let mut guard = self.inner.lock();
                    if guard.connect_attempt == attempt {
                        guard.connect_cancel = None;
                    }
                    return ConnectResult {
                        ok: false,
                        message: "Connection cancelled.".into(),
                        status: Self::status_dto(&guard),
                    };
                }
                // Tear down any AndVPN Desktop orphans from the failed attempt;
                // never touch Desktop\AndVPN strip.
                cleanup_owned_orphans();
                let mut guard = self.inner.lock();
                if guard.connect_attempt != attempt {
                    return ConnectResult {
                        ok: false,
                        message: "Connection cancelled.".into(),
                        status: Self::status_dto(&guard),
                    };
                }
                stop_heartbeat(&guard.heartbeat_stop);
                stop_flag(&guard.stats_stop);
                guard.heartbeat_stop = None;
                guard.stats_stop = None;
                guard.connect_cancel = None;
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
                    status: Self::status_dto(&guard),
                }
            }
        }
    }

    pub fn disconnect(&self) -> ConnectResult {
        self.disconnect_with_cleanup(true)
    }

    fn disconnect_with_cleanup(&self, run_orphan_sweep: bool) -> ConnectResult {
        let (attempt, handle, session_token, device_id, packets_rx, packets_tx) = {
            let mut guard = self.inner.lock();
            if guard.status.state == ConnState::Disconnected
                && guard.tunnel.is_none()
                && guard.connect_cancel.is_none()
            {
                return ConnectResult {
                    ok: true,
                    message: "Already disconnected.".into(),
                    status: Self::status_dto(&guard),
                };
            }
            // Abort any in-flight connect immediately without waiting 60s.
            guard.connect_attempt = guard.connect_attempt.wrapping_add(1);
            let attempt = guard.connect_attempt;
            if let Some(cancel) = guard.connect_cancel.take() {
                cancel.store(true, Ordering::SeqCst);
            }
            stop_heartbeat(&guard.heartbeat_stop);
            stop_flag(&guard.stats_stop);
            guard.heartbeat_stop = None;
            guard.stats_stop = None;
            guard.status.state = ConnState::Disconnecting;
            guard.status.message = Some("Disconnecting…".into());
            (
                attempt,
                guard.tunnel.take(),
                guard.status.session_token.clone(),
                guard.status.device_id.clone(),
                guard.status.packets_rx,
                guard.status.packets_tx,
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
        if run_orphan_sweep {
            cleanup_owned_orphans();
        }

        let mut guard = self.inner.lock();
        if guard.connect_attempt == attempt {
            let last_session = guard.status.clone();
            guard.tunnel = None;
            guard.status = VpnStatusSnapshot {
                message: Some(if let Some(ref e) = disconnect_err {
                    format!("Disconnect incomplete: {e}")
                } else {
                    "Disconnected".into()
                }),
                bytes_rx: last_session.bytes_rx,
                bytes_tx: last_session.bytes_tx,
                packets_rx,
                packets_tx,
                rx_bps: None,
                tx_bps: None,
                ..VpnStatusSnapshot::default()
            };
            save_daily_totals(
                self.traffic_store_path.as_deref(),
                &guard.daily_traffic.for_today(),
            );
        }

        ConnectResult {
            ok: disconnect_err.is_none(),
            message: guard.status.message.clone().unwrap_or_default(),
            status: Self::status_dto(&guard),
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
    vec![AndVpnServerInfo {
        id: "vs.andgroupco.com".into(),
        name: "Primary Server".into(),
        location: "vs.andgroupco.com".into(),
        region: "global".into(),
        flag: "sg".into(),
        endpoint: Some("vs.andgroupco.com".into()),
        load: 0,
        protocols: vec![
            "WIREGUARD".into(),
            "AMNEZIAWG".into(),
            "OPENVPN".into(),
            "V2RAY".into(),
            "IPSEC".into(),
            "SOFTETHER".into(),
            "OPENCONNECT".into(),
        ],
        is_current: true,
    }]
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
    let res = client
        .get(&url)
        .header("Accept", "application/json")
        .send()
        .ok()?;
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
        assert!(
            m.import_config(ImportRequest {
                format_hint: None,
                raw: wg_conf("1.1.1.1"),
                name: None
            })
            .ok
        );
        std::thread::sleep(std::time::Duration::from_millis(1100)); // unique local-* id
        assert!(
            m.import_config(ImportRequest {
                format_hint: None,
                raw: wg_conf("2.2.2.2"),
                name: None
            })
            .ok
        );
        let state = m.profiles();
        assert_eq!(state.profiles.len(), 2);
        assert_eq!(
            state.active_id.as_deref(),
            Some(state.profiles[1].device_id.as_str())
        );
    }

    #[test]
    fn bare_conf_import_is_named_after_the_file() {
        let m = VpnManager::default();
        let res = m.import_config(ImportRequest {
            format_hint: None,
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

    struct SlowCancellableBackend {
        started: Arc<AtomicBool>,
        cancelled: Arc<AtomicBool>,
        max_wait: Duration,
    }

    impl VpnBackend for SlowCancellableBackend {
        fn connect(&self, _params: &ConnectParams) -> Result<TunnelSession, BackendError> {
            self.connect_cancellable(_params, &AtomicBool::new(false))
        }

        fn connect_cancellable(
            &self,
            params: &ConnectParams,
            cancel: &AtomicBool,
        ) -> Result<TunnelSession, BackendError> {
            self.started.store(true, Ordering::SeqCst);
            let deadline = std::time::Instant::now() + self.max_wait;
            while std::time::Instant::now() < deadline {
                if cancel.load(Ordering::SeqCst) {
                    self.cancelled.store(true, Ordering::SeqCst);
                    return Err(BackendError::Cancelled);
                }
                thread::sleep(Duration::from_millis(20));
            }
            Ok(TunnelSession {
                protocol: params.protocol.clone(),
                tunnel_name: Some("test-tun".into()),
                config_path: None,
                log_path: None,
                process_id: None,
                xray_stats_api: None,
                message: "Connected".into(),
                live: false,
            })
        }

        fn disconnect(&self, _session: &TunnelSession) -> Result<(), BackendError> {
            Ok(())
        }
    }

    #[test]
    fn status_returns_immediately_during_slow_connect() {
        let mgr = VpnManager::default();
        let started = Arc::new(AtomicBool::new(false));
        let cancelled = Arc::new(AtomicBool::new(false));
        let backend = Box::new(SlowCancellableBackend {
            started: Arc::clone(&started),
            cancelled: Arc::clone(&cancelled),
            max_wait: Duration::from_secs(5),
        });

        let mgr_c = mgr.clone();
        let handle = thread::spawn(move || {
            mgr_c.connect_with_backend(
                ConnectRequest {
                    protocol: "OPENVPN".into(),
                    endpoint: "vs.andgroupco.com".into(),
                    port: 9443,
                    device_id: None,
                    device_token: None,
                    config: Some("client\nremote vs.andgroupco.com 9443 tcp-client\n".into()),
                },
                backend,
            )
        });

        // Wait until the slow backend is actively running.
        let wait_start = std::time::Instant::now();
        while !started.load(Ordering::SeqCst) {
            assert!(
                wait_start.elapsed() < Duration::from_secs(2),
                "backend never started"
            );
            thread::sleep(Duration::from_millis(10));
        }

        // `status()` must NOT block behind the in-flight connect (<100ms).
        let t0 = std::time::Instant::now();
        let snap = mgr.status();
        let elapsed = t0.elapsed();
        assert_eq!(snap.state, "connecting");
        assert!(
            elapsed < Duration::from_millis(100),
            "status() blocked for {elapsed:?} during slow connect"
        );

        // Clean up the background connect thread promptly.
        let _ = mgr.disconnect_with_cleanup(false);
        let _ = handle.join();
    }

    #[test]
    fn disconnect_cancels_in_flight_connect_promptly() {
        let mgr = VpnManager::default();
        let started = Arc::new(AtomicBool::new(false));
        let cancelled = Arc::new(AtomicBool::new(false));
        let backend = Box::new(SlowCancellableBackend {
            started: Arc::clone(&started),
            cancelled: Arc::clone(&cancelled),
            max_wait: Duration::from_secs(10),
        });

        let mgr_c = mgr.clone();
        let handle = thread::spawn(move || {
            mgr_c.connect_with_backend(
                ConnectRequest {
                    protocol: "OPENVPN".into(),
                    endpoint: "vs.andgroupco.com".into(),
                    port: 9443,
                    device_id: None,
                    device_token: None,
                    config: Some("client\nremote vs.andgroupco.com 9443 tcp-client\n".into()),
                },
                backend,
            )
        });

        let wait_start = std::time::Instant::now();
        while !started.load(Ordering::SeqCst) {
            assert!(
                wait_start.elapsed() < Duration::from_secs(2),
                "backend never started"
            );
            thread::sleep(Duration::from_millis(10));
        }

        let t0 = std::time::Instant::now();
        let disc = mgr.disconnect_with_cleanup(false);
        let disc_elapsed = t0.elapsed();
        assert!(disc.ok);
        assert_eq!(disc.status.state, "disconnected");
        assert!(
            disc_elapsed < Duration::from_millis(500),
            "disconnect() took {disc_elapsed:?}"
        );

        let conn_res = handle.join().expect("connect thread panicked");
        let total_elapsed = t0.elapsed();
        assert!(!conn_res.ok);
        assert!(
            cancelled.load(Ordering::SeqCst),
            "backend should have observed cancel flag"
        );
        assert!(
            total_elapsed < Duration::from_millis(500),
            "in-flight connect did not abort promptly ({total_elapsed:?})"
        );
        // Cancelled connect must never overwrite Disconnected back to Failed/Connected.
        assert_eq!(mgr.status().state, "disconnected");
    }

    #[test]
    fn all_tauri_commands_are_async() {
        let lib_src = include_str!("../lib.rs");
        let lines: Vec<&str> = lib_src.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            if line.trim() == "#[tauri::command]" {
                let next = lines.get(i + 1).map(|l| l.trim()).unwrap_or("");
                assert!(
                    next.starts_with("async fn "),
                    "Tauri command at lib.rs:{} must be `async fn` to avoid freezing the UI thread; found: `{next}`",
                    i + 2
                );
            }
        }
    }
}
