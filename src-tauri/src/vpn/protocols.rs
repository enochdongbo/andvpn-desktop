//! Canonical AndVPN protocol IDs — mirrors `andvpn/src/lib/protocols`.
//! AndVPN is a meta-orchestrator over these backends, not a VPN protocol itself.

use serde::{Deserialize, Serialize};

pub const ALL_PROTOCOLS: &[&str] = &[
    "WIREGUARD",
    "OPENVPN",
    "IPSEC",
    "OPENCONNECT",
    "SOFTETHER",
    "V2RAY",
];

/// Protocol IDs advertised to bundle/fetch (`protocols=` query), matching
/// Windows `ConfigImportService.SupportedProtocolIds` plus OPENCONNECT for parity with API.
pub const DESKTOP_FETCH_PROTOCOLS: &[&str] = &[
    "WIREGUARD",
    "OPENVPN",
    "V2RAY",
    "IPSEC",
    "SOFTETHER",
    "OPENCONNECT",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendReadiness {
    /// Real OS helper is implemented and will be invoked.
    Ready,
    /// Wired like `Ready`, but not yet seen working against our server.
    Untested,
    /// Trait/slot exists; connect returns a clear not-wired error.
    Planned,
    /// Not applicable on this OS (rare).
    Unavailable,
}

impl BackendReadiness {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Untested => "untested",
            Self::Planned => "planned",
            Self::Unavailable => "unavailable",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProtocolCapability {
    pub id: String,
    pub display_name: String,
    pub readiness: String,
    pub helper: String,
    pub config_shape: String,
    /// Prefer system-installed engine over bundling.
    pub system_engine: String,
}

pub fn display_name(id: &str) -> &'static str {
    match id.trim().to_ascii_uppercase().as_str() {
        "WIREGUARD" => "WireGuard",
        "OPENVPN" => "OpenVPN",
        "IPSEC" => "IKEv2/IPSec",
        "OPENCONNECT" => "OpenConnect",
        "SOFTETHER" => "SoftEther",
        "V2RAY" => "V2Ray",
        _ => "Unknown",
    }
}

pub fn config_shape(id: &str) -> &'static str {
    match id.trim().to_ascii_uppercase().as_str() {
        "WIREGUARD" => "INI [Interface]/[Peer] (.conf)",
        "OPENVPN" => "OpenVPN profile (.ovpn)",
        "IPSEC" => "JSON / mobileconfig (IKE host, auth)",
        "OPENCONNECT" => "XML / AnyConnect-style profile",
        "SOFTETHER" => "JSON / SoftEther account fields",
        "V2RAY" => "JSON (VMess/VLESS/Xray config)",
        _ => "opaque string",
    }
}

pub fn current_os() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        "unknown"
    }
}

/// Platform × protocol helper plan (thin orchestration; engines stay external).
pub fn capability_for(protocol: &str) -> ProtocolCapability {
    let id = protocol.trim().to_ascii_uppercase();
    let (readiness, helper, system_engine) = match (current_os(), id.as_str()) {
        // ── Windows ──────────────────────────────────────────────
        ("windows", "WIREGUARD") => (
            BackendReadiness::Ready,
            "AndVPN Helper installs the tunnel service (one AndVPN UAC); bundled/app-data engine",
            "AndVPN WireGuard engine (bundled / app-data / first-connect download)",
        ),
        ("windows", "OPENVPN") => (
            BackendReadiness::Ready,
            "AndVPN Helper starts the tunnel engine (one AndVPN UAC); no OpenVPN app prompt",
            "AndVPN OpenVPN engine (bundled / app-data / first-connect download)",
        ),
        ("windows", "IPSEC") => (
            BackendReadiness::Untested,
            "not proven yet: connect and tell us if it does not work",
            "Windows RAS (built-in)",
        ),
        ("windows", "V2RAY") => (
            BackendReadiness::Ready,
            "AndVPN starts bundled Xray (JSON or vmess://); app-data first",
            "AndVPN Xray engine (bundled / app-data / first-connect download)",
        ),
        ("windows", "SOFTETHER") => (
            BackendReadiness::Untested,
            "not proven yet: connect and tell us if it does not work",
            "SoftEther VPN Client (system)",
        ),
        ("windows", "OPENCONNECT") => (
            BackendReadiness::Untested,
            "not proven yet: connect and tell us if it does not work",
            "OpenConnect (optional)",
        ),
        // ── macOS (process helpers + one-time admin via osascript) ──
        ("macos", "WIREGUARD") if !super::engines::macos_wireguard_complete() => (
            BackendReadiness::Planned,
            "this copy of the app is missing part of its WireGuard engine; update AndVPN",
            "AndVPN WireGuard engine (incomplete)",
        ),
        ("macos", "WIREGUARD") => (
            BackendReadiness::Ready,
            "bundled wg-quick up/down with one-time administrator approval (osascript); no Homebrew required",
            "AndVPN WireGuard engine (bundled / app-data / first-connect download / PATH)",
        ),
        ("macos", "OPENVPN") => (
            BackendReadiness::Ready,
            "bundled openvpn daemon with one-time administrator approval (osascript); no Homebrew required",
            "AndVPN OpenVPN engine (bundled / app-data / first-connect download / PATH)",
        ),
        ("macos", "IPSEC") => (
            BackendReadiness::Planned,
            "NEVPNManager / NEVPNProtocolIKEv2 companion (not yet wired in Tauri host)",
            "macOS built-in IKEv2",
        ),
        ("macos", "V2RAY") => (
            BackendReadiness::Ready,
            "Xray local HTTP/SOCKS proxy (JSON or vmess:// / vless://); optional system proxy",
            "AndVPN Xray engine (bundled / app-data / first-connect download / PATH)",
        ),
        ("macos", "OPENCONNECT") => (
            BackendReadiness::Untested,
            "not proven yet: connect and tell us if it does not work",
            "openconnect (Homebrew / system)",
        ),
        ("macos", "SOFTETHER") => (
            BackendReadiness::Planned,
            "SoftEther vpnclient / vpncmd (not yet wired on macOS)",
            "SoftEther client (optional)",
        ),
        // ── Linux (process helpers + pkexec; no interactive sudo) ─────────
        ("linux", "WIREGUARD") => (
            BackendReadiness::Ready,
            "bundled wg-quick up/down via pkexec/root (or ANDVPN_ALLOW_ROOTLESS=1); no apt install required",
            "AndVPN WireGuard engine (bundled / app-data / first-connect download / PATH)",
        ),
        ("linux", "OPENVPN") => (
            BackendReadiness::Ready,
            "bundled openvpn daemon via pkexec/root; no apt install required for end users",
            "AndVPN OpenVPN engine (bundled / app-data / first-connect download / PATH)",
        ),
        ("linux", "IPSEC") => (
            BackendReadiness::Planned,
            "strongswan / NetworkManager IPsec (not yet wired)",
            "strongswan or NM (system)",
        ),
        ("linux", "V2RAY") => (
            BackendReadiness::Ready,
            "Xray local HTTP/SOCKS proxy (JSON or vmess:// / vless://); optional GNOME proxy",
            "AndVPN Xray engine (bundled / app-data / first-connect download / PATH)",
        ),
        ("linux", "OPENCONNECT") => (
            BackendReadiness::Untested,
            "not proven yet: connect and tell us if it does not work",
            "openconnect (system)",
        ),
        ("linux", "SOFTETHER") => (
            BackendReadiness::Planned,
            "vpnclient / vpncmd (not yet wired on Linux)",
            "SoftEther client (optional)",
        ),
        _ => (
            BackendReadiness::Unavailable,
            "no helper mapped",
            "n/a",
        ),
    };

    ProtocolCapability {
        id: id.clone(),
        display_name: display_name(&id).into(),
        readiness: readiness.as_str().into(),
        helper: helper.into(),
        config_shape: config_shape(&id).into(),
        system_engine: system_engine.into(),
    }
}

pub fn all_capabilities() -> Vec<ProtocolCapability> {
    ALL_PROTOCOLS.iter().map(|p| capability_for(p)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_api_protocols() {
        assert_eq!(ALL_PROTOCOLS.len(), 6);
        assert!(ALL_PROTOCOLS.contains(&"OPENCONNECT"));
    }

    #[test]
    fn capabilities_cover_all() {
        let caps = all_capabilities();
        assert_eq!(caps.len(), 6);
        for (id, expected) in [
            ("OPENVPN", "ready"),
            ("V2RAY", "ready"),
            // Can be tried, but not yet seen working against our server.
            ("OPENCONNECT", "untested"),
            // Built for Windows only.
            (
                "IPSEC",
                if cfg!(windows) { "untested" } else { "planned" },
            ),
            (
                "SOFTETHER",
                if cfg!(windows) { "untested" } else { "planned" },
            ),
        ] {
            let c = caps.iter().find(|c| c.id == id).unwrap();
            assert_eq!(c.readiness, expected, "{id}");
        }
    }
}
