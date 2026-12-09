//! Per-OS helper boundaries. Shared product surface (UI, .andvpn, session)
//! lives above this; only native tunnel invocation differs.
//!
//! Lean install: orchestrator in-process; engines prefer sidecars / app-data / system.

/// macOS: production tunnels use Unix process helpers with one-time
/// administrator elevation (`osascript`). A Packet Tunnel Network Extension
/// companion remains optional future work (see `backend::macos_ne::ipc`).
#[cfg(target_os = "macos")]
pub mod macos {
    pub const HELPER_NOTE: &str =
        "wg-quick / openvpn / openconnect via osascript admin; Xray as user-local proxy.";

    pub const IPC_START: &str = "startTunnel";
    pub const IPC_STOP: &str = "stopTunnel";
    pub const IPC_STATUS_EVENT: &str = "tunnelStatus";
}

/// Linux: system `wg-quick` / `openvpn` / `openconnect` / optional `xray`.
/// Elevate with `pkexec` (never interactive `sudo` from the GUI). Root session
/// or `ANDVPN_ALLOW_ROOTLESS=1` also works.
#[cfg(target_os = "linux")]
pub mod linux {
    pub const HELPER_NOTE: &str =
        "Shell out to wireguard-tools, openvpn, openconnect, or xray; elevate via pkexec.";
}

/// Windows: one AndVPN Helper elevation; engines run as children (no product UAC).
#[cfg(windows)]
pub mod windows {
    #[allow(dead_code)] // documented boundary for agents / future installers
    pub const HELPER_NOTE: &str =
        "AndVPN Helper (one AndVPN-branded UAC) owns tunnel engines via localhost IPC; prefer app-data sidecars; base NSIS stays lean.";
}
