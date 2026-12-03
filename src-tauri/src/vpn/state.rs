//! In-process VPN status. Real tunnels will be invoked from here later.

use super::models::{
    AndVpnServerInfo, ConnectRequest, ConnectResult, DemoServersResponse, VpnStatusSnapshotDto,
};
use super::session::SessionClient;
use chrono::Utc;
use parking_lot::Mutex;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnState {
    Disconnected,
    Connecting,
    Connected,
    Disconnecting,
}

impl ConnState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Disconnected => "disconnected",
            Self::Connecting => "connecting",
            Self::Connected => "connected",
            Self::Disconnecting => "disconnecting",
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
            // Always true until platform tunnel helpers land.
            stub: true,
        }
    }
}

pub struct VpnManager {
    inner: Mutex<VpnStatusSnapshot>,
}

impl Default for VpnManager {
    fn default() -> Self {
        Self {
            inner: Mutex::new(VpnStatusSnapshot::default()),
        }
    }
}

impl VpnManager {
    pub fn status(&self) -> VpnStatusSnapshotDto {
        self.inner.lock().to_dto()
    }

    pub fn list_servers(&self) -> DemoServersResponse {
        // Placeholder locations — real list comes from imported .andvpn config.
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
                    protocols: vec!["WIREGUARD".into(), "OPENVPN".into()],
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
                    protocols: vec!["WIREGUARD".into(), "IPSEC".into()],
                    is_current: false,
                },
            ],
        }
    }

    pub fn connect(&self, req: ConnectRequest) -> ConnectResult {
        let mut snap = self.inner.lock();
        if snap.state == ConnState::Connected || snap.state == ConnState::Connecting {
            return ConnectResult {
                ok: false,
                message: "Already connected or connecting.".into(),
                status: snap.to_dto(),
            };
        }

        snap.state = ConnState::Connecting;
        snap.protocol = Some(req.protocol.clone());
        snap.message = Some(format!("Connecting via {}…", req.protocol));
        snap.connected_since_ms = None;

        // Optional session registration (best-effort; stub continues if offline).
        let mut session_token = None;
        if let Some(device_id) = req.device_id.as_deref() {
            if !device_id.is_empty() {
                match SessionClient::new() {
                    Ok(client) => match client.start(
                        device_id,
                        &req.protocol,
                        req.device_token.as_deref(),
                    ) {
                        Ok(token) => {
                            session_token = Some(token);
                            snap.device_id = Some(device_id.to_string());
                        }
                        Err(err) => {
                            snap.message = Some(format!(
                                "Session start skipped ({err}). Tunnel stub continuing."
                            ));
                        }
                    },
                    Err(err) => {
                        snap.message =
                            Some(format!("Session client unavailable ({err}). Stub continuing."));
                    }
                }
            }
        }

        // TODO(platform-tunnel):
        // - Windows WireGuard: elevate `wireguard.exe /installtunnelservice <conf>` (Wintun)
        // - Windows OpenVPN: elevate `openvpn.exe --config` (TAP/Wintun)
        // - Windows V2Ray: spawn `xray.exe run -c`
        // - Windows IKEv2: RAS / Add-VpnConnection
        // - macOS: companion Packet Tunnel Network Extension (existing AndVPNTunnel)
        // - Linux: wg-quick / openvpn / NetworkManager as available
        // Do NOT claim a real tunnel until those helpers succeed.

        snap.state = ConnState::Connected;
        snap.session_token = session_token;
        snap.connected_since_ms = Some(Utc::now().timestamp_millis());
        snap.message = Some(format!(
            "Stub connected via {} to {}:{} — platform tunnel helper not wired yet.",
            req.protocol, req.endpoint, req.port
        ));

        ConnectResult {
            ok: true,
            message: snap.message.clone().unwrap_or_default(),
            status: snap.to_dto(),
        }
    }

    pub fn disconnect(&self) -> ConnectResult {
        let mut snap = self.inner.lock();
        if snap.state == ConnState::Disconnected {
            return ConnectResult {
                ok: true,
                message: "Already disconnected.".into(),
                status: snap.to_dto(),
            };
        }

        snap.state = ConnState::Disconnecting;
        snap.message = Some("Disconnecting…".into());

        if let (Some(token), Some(device_id)) = (snap.session_token.clone(), snap.device_id.clone())
        {
            if let Ok(client) = SessionClient::new() {
                let _ = client.end(&token, &device_id);
            }
        }

        // TODO(platform-tunnel): uninstall WG service / kill openvpn / tear down NE session.

        *snap = VpnStatusSnapshot {
            message: Some("Disconnected".into()),
            ..VpnStatusSnapshot::default()
        };

        ConnectResult {
            ok: true,
            message: "Disconnected".into(),
            status: snap.to_dto(),
        }
    }
}
