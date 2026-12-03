//! macOS Packet Tunnel / companion IPC boundary.
//!
//! The Tauri webview **never** owns the tunnel. Real traffic must run inside a
//! Network Extension appex (same pattern as `andvpn-ios-macos`:
//! `NETunnelProviderManager` + `PacketTunnelProvider`, IKEv2 via `NEVPNManager`).
//!
//! This module documents the IPC contract and returns honest not-ready errors
//! until the companion appex + XPC/app-group bridge is packaged with the DMG.

use super::{BackendError, ConnectParams, TunnelSession, VpnBackend};

/// Well-known keys mirrored from `andvpn-ios-macos` providerConfiguration.
pub mod ipc {
    /// App group / suite used to share imported `.andvpn` blobs with the appex.
    pub const APP_GROUP: &str = "group.com.andgroupco.andvpn"; // placeholder — match signed bundle

    /// XPC / CFMessagePort name for host ↔ companion status (future).
    pub const STATUS_PORT: &str = "com.andgroupco.andvpn.tunnel.status";

    /// providerConfiguration key: protocol id (`WIREGUARD`, `OPENVPN`, …).
    pub const KEY_PROTOCOL: &str = "protocol";
    /// providerConfiguration key: opaque engine config string / JSON.
    pub const KEY_CONFIG: &str = "config";
    /// Optional OpenVPN user/pass bag (never log).
    pub const KEY_OVPN_CREDENTIALS: &str = "openVpnCredentials";

    /// Host → appex: start tunnel with providerConfiguration.
    pub const CMD_START: &str = "startTunnel";
    /// Host → appex: stopTunnel.
    pub const CMD_STOP: &str = "stopTunnel";
    /// Appex → host: ConnState + bytesIn/bytesOut (JSON).
    pub const EVT_STATUS: &str = "tunnelStatus";
}

/// Stub backend: validates intent, never opens a UTUN from the webview process.
pub struct MacosNetworkExtensionBackend {
    protocol: String,
}

impl MacosNetworkExtensionBackend {
    pub fn new(protocol: impl Into<String>) -> Self {
        Self {
            protocol: protocol.into(),
        }
    }
}

impl VpnBackend for MacosNetworkExtensionBackend {
    fn connect(&self, params: &ConnectParams) -> Result<TunnelSession, BackendError> {
        if params.config.trim().is_empty() {
            return Err(BackendError::EmptyConfig);
        }
        // Documented IPC payload (not sent until companion is linked):
        // {
        //   "cmd": "startTunnel",
        //   "protocol": "<ID>",
        //   "config": "<engine blob>",
        //   "endpoint": "...", "port": N
        // }
        // Delivered via NETunnelProviderManager.connection.startVPNTunnel(options:)
        // or a future XPC service wrapping the same providerConfiguration keys
        // (see ipc::KEY_*). IKEv2 uses NEVPNProtocolIKEv2 instead of Packet Tunnel.
        let _ = (
            ipc::CMD_START,
            ipc::KEY_PROTOCOL,
            ipc::KEY_CONFIG,
            ipc::APP_GROUP,
            ipc::STATUS_PORT,
        );
        Err(BackendError::not_ready(
            &self.protocol,
            format!(
                "macOS requires the AndVPN Packet Tunnel Network Extension companion \
                 (andvpn-ios-macos pattern). Host must call NETunnelProviderManager / \
                 NEVPNManager — not tunnel from Tauri. IPC stubs: {} / {} / {}. \
                 Bundle the appex separately; do not embed full WG/OpenVPN/Xray in the base DMG.",
                ipc::CMD_START,
                ipc::EVT_STATUS,
                ipc::STATUS_PORT
            ),
        ))
    }

    fn disconnect(&self, _session: &TunnelSession) -> Result<(), BackendError> {
        // Future: send ipc::CMD_STOP to companion / stopVPNTunnel().
        let _ = ipc::CMD_STOP;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connect_is_honest_not_ready() {
        let b = MacosNetworkExtensionBackend::new("WIREGUARD");
        let err = b
            .connect(&ConnectParams {
                protocol: "WIREGUARD".into(),
                config: "[Interface]\n".into(),
                endpoint: "x".into(),
                port: 51820,
            })
            .unwrap_err();
        match err {
            BackendError::NotReady { protocol, detail } => {
                assert_eq!(protocol, "WIREGUARD");
                assert!(detail.contains("Network Extension"));
            }
            other => panic!("unexpected {other}"),
        }
    }
}
