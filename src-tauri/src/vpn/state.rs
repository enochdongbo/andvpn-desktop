//! In-process VPN status + meta-protocol orchestration.

use super::backend::{select_backend, ConnectParams, TunnelSession};
use super::config_import::parse_and_resolve;
use super::models::{
    AndVpnServerInfo, ConnectRequest, ConnectResult, DemoServersResponse, ImportRequest,
    ImportResult, ProtocolsResponse, VpnStatusSnapshotDto,
};
use super::protocols::{all_capabilities, current_os};
use super::session::SessionClient;
use chrono::Utc;
use parking_lot::Mutex;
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
        }
    }
}

struct ManagerInner {
    status: VpnStatusSnapshot,
    tunnel: Option<TunnelSession>,
    heartbeat_stop: Option<Arc<AtomicBool>>,
    /// Servers from the last successful `.andvpn` import (preferred over demo).
    imported_servers: Vec<AndVpnServerInfo>,
}

pub struct VpnManager {
    inner: Mutex<ManagerInner>,
}

impl Default for VpnManager {
    fn default() -> Self {
        Self {
            inner: Mutex::new(ManagerInner {
                status: VpnStatusSnapshot::default(),
                tunnel: None,
                heartbeat_stop: None,
                imported_servers: Vec::new(),
            }),
        }
    }
}

fn stop_heartbeat(flag: &Option<Arc<AtomicBool>>) {
    if let Some(stop) = flag {
        stop.store(true, Ordering::SeqCst);
    }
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

impl VpnManager {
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
            if !guard.imported_servers.is_empty() {
                return DemoServersResponse {
                    servers: guard.imported_servers.clone(),
                };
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
            Ok(parsed) => {
                {
                    let mut guard = self.inner.lock();
                    guard.imported_servers = parsed.config.servers.clone();
                }
                ImportResult {
                    ok: true,
                    message: format!(
                        "Imported ({}) with {} protocol(s).",
                        parsed.source,
                        parsed.config.protocols.len()
                    ),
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
                guard.heartbeat_stop = None;
                let live = session.live;
                let mut message = session.message.clone();
                if let Some(note) = session_note {
                    message = format!("{message} ({note})");
                }
                if let Some(ref token) = session_token {
                    guard.heartbeat_stop =
                        Some(spawn_heartbeat(token.clone(), DEFAULT_HEARTBEAT_SECS));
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
                };
                ConnectResult {
                    ok: true,
                    message,
                    status: guard.status.to_dto(),
                }
            }
            Err(err) => {
                let mut guard = self.inner.lock();
                stop_heartbeat(&guard.heartbeat_stop);
                guard.heartbeat_stop = None;
                guard.tunnel = None;
                let message = err.to_string();
                guard.status = VpnStatusSnapshot {
                    state: ConnState::Failed,
                    protocol: Some(req.protocol),
                    server_id: None,
                    message: Some(message.clone()),
                    connected_since_ms: None,
                    session_token: None,
                    device_id: None,
                    stub: true,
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
            guard.heartbeat_stop = None;
            guard.status.state = ConnState::Disconnecting;
            guard.status.message = Some("Disconnecting…".into());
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

