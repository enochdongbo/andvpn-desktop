//! Per-OS helper boundaries. Shared product surface (UI, .andvpn, session)
//! lives above this; only native tunnel invocation differs.
//!
//! Lean install: orchestrator in-process; engines prefer sidecars / app-data / system.

/// macOS: tunnels must run in a Packet Tunnel Network Extension companion
/// (pattern from `andvpn-ios-macos`). The Tauri webview never owns the tunnel.
///
/// IPC contract (host app ↔ companion) — see also `backend::macos_ne::ipc`:
/// 1. Import `.andvpn` in the host; write providerConfiguration into
///    `NETunnelProviderManager` (keys: `protocol`, `config`, optional credentials).
/// 2. `startVPNTunnel(options:)` / `stopVPNTunnel()` — do not spawn openvpn/wg
///    from the UI process.
/// 3. Status: observe `NEVPNStatus` + optional app-group / XPC `tunnelStatus` JSON
///    (`state`, `bytesIn`, `bytesOut`).
/// 4. IKEv2: `NEVPNManager` + `NEVPNProtocolIKEv2` (no Packet Tunnel engine).
/// 5. Bundle the appex separately from the base DMG; engines live in the extension.
#[cfg(target_os = "macos")]
pub mod macos {
    pub const COMPANION_NOTE: &str =
        "Invoke AndVPN Packet Tunnel Network Extension; do not tunnel from the webview.";

    pub const IPC_START: &str = "startTunnel";
    pub const IPC_STOP: &str = "stopTunnel";
    pub const IPC_STATUS_EVENT: &str = "tunnelStatus";
}

/// Linux: prefer system `wg-quick` / `openvpn` / `nmcli` / optional `xray`.
/// Never call interactive `sudo` from the GUI (forever-hang). Use root session,
/// polkit helper (future), or `ANDVPN_ALLOW_ROOTLESS=1` for a best-effort attempt.
#[cfg(target_os = "linux")]
pub mod linux {
    pub const HELPER_NOTE: &str =
        "Shell out to wireguard-tools, openvpn, NetworkManager, or optional xray sidecars.";
}

/// Windows: one AndVPN Helper elevation; engines run as children (no product UAC).
#[cfg(windows)]
pub mod windows {
    #[allow(dead_code)] // documented boundary for agents / future installers
    pub const HELPER_NOTE: &str =
        "AndVPN Helper (one AndVPN-branded UAC) owns tunnel engines via localhost IPC; prefer app-data sidecars; base NSIS stays lean.";
}
