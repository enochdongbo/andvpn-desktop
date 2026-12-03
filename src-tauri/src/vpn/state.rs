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
        // Demo placeholder only — real locations come from an imported `.andvpn`
        // (or v2 API hydrate). Do not treat these as live dashboard inventory.
        DemoServersResponse {
            servers: vec![
                AndVpnServerInfo {
                    id: "sg-1".into(),
                    name: "Singapore".into(),
                    location: "Singapore".into(),
                    region: "apac".into(),
                    flag: "sg".into(),
                    endpoint: Some("vs.andgroupco.com".into()),
                    load: 22,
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
                AndVpnServerInfo {
                    id: "us-east-1".into(),
                    name: "US East".into(),
                    location: "New York".into(),
                    region: "americas".into(),
                    flag: "us".into(),
                    endpoint: Some("us-east.andgroupco.com".into()),
                    load: 48,
                    protocols: vec![
                        "WIREGUARD".into(),
                        "OPENVPN".into(),
                        "IPSEC".into(),
                        "V2RAY".into(),
                    ],
                    is_current: false,
                },
                AndVpnServerInfo {
                    id: "de-1".into(),
                    name: "Frankfurt".into(),
                    location: "Germany".into(),
                    region: "eu".into(),
                    flag: "de".into(),
                    endpoint: Some("de.andgroupco.com".into()),
                    load: 35,
                    protocols: vec![
                        "WIREGUARD".into(),
                        "OPENVPN".into(),
                        "IPSEC".into(),
                        "OPENCONNECT".into(),
                    ],
                    is_current: false,
                },
            ],
        }
    }

    pub fn import_config(&self, req: ImportRequest) -> ImportResult {
        match parse_and_resolve(&req.raw) {
            Ok(parsed) => ImportResult {
                ok: true,
                message: format!(
                    "Imported ({}) with {} protocol(s).",
                    parsed.source,
                    parsed.config.protocols.len()
                ),
                config: Some(parsed.config),
            },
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

