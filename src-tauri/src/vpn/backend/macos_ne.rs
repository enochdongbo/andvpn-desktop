//! macOS Network Extension IPC contract (future appex companion).
//!
//! Production tunnels currently use Unix process helpers (`unix_process`) with
//! one-time administrator elevation via `osascript`. A Packet Tunnel Network
//! Extension companion remains the long-term Apple-native path (same pattern as
//! `andvpn-ios-macos`) and can replace process helpers once the appex is
//! codesigned and bundled.

/// Well-known keys mirrored from `andvpn-ios-macos` providerConfiguration.
pub mod ipc {
    /// App group / suite used to share imported `.andvpn` blobs with the appex.
    pub const APP_GROUP: &str = "group.com.andgroupco.andvpn";

    /// XPC / CFMessagePort name for host ↔ companion status (future).
    pub const STATUS_PORT: &str = "com.andgroupco.andvpn.tunnel.status";

    pub const KEY_PROTOCOL: &str = "protocol";
    pub const KEY_CONFIG: &str = "config";
    pub const KEY_OVPN_CREDENTIALS: &str = "openVpnCredentials";

    pub const CMD_START: &str = "startTunnel";
    pub const CMD_STOP: &str = "stopTunnel";
    pub const EVT_STATUS: &str = "tunnelStatus";
}

#[cfg(test)]
mod tests {
    use super::ipc;

    #[test]
    fn ipc_constants_stable() {
        assert_eq!(ipc::CMD_START, "startTunnel");
        assert_eq!(ipc::CMD_STOP, "stopTunnel");
        assert!(ipc::APP_GROUP.contains("andvpn"));
    }
}
