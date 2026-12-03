//! Per-OS helper boundaries. Shared product surface (UI, .andvpn, session)
//! lives above this; only native tunnel invocation differs.

/// macOS: tunnels must run in a Packet Tunnel Network Extension companion
/// (pattern from `andvpn-ios-macos`). The Tauri webview never owns the tunnel.
#[cfg(target_os = "macos")]
pub mod macos {
    pub const COMPANION_NOTE: &str =
        "Invoke AndVPN Packet Tunnel Network Extension; do not tunnel from the webview.";
}

/// Linux: prefer system `wg-quick` / `openvpn` / `nmcli` / optional `xray`.
#[cfg(target_os = "linux")]
pub mod linux {
    pub const HELPER_NOTE: &str =
        "Shell out to wireguard-tools, openvpn, NetworkManager, or optional xray sidecars.";
}

/// Windows: elevate system engines (WireGuard, OpenVPN Community, RAS, SoftEther, Xray).
#[cfg(windows)]
pub mod windows {
    pub const HELPER_NOTE: &str =
        "Elevate wireguard.exe / openvpn.exe / rasdial / vpncmd / optional xray — never bundle all engines in base MSI.";
}
