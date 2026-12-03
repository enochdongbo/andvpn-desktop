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
    /// Trait/slot exists; connect returns a clear not-wired error.
    Planned,
    /// Not applicable on this OS (rare).
    Unavailable,
}

impl BackendReadiness {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ready => "ready",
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
            "elevate wireguard.exe /installtunnelservice (Wintun); bundled/app-data first",
            "WireGuard (bundled / app-data / system / first-connect download)",
        ),
        ("windows", "OPENVPN") => (
            BackendReadiness::Ready,
            "elevate openvpn.exe --config --log (TAP/Wintun); wait for Initialization Sequence Completed",
            "OpenVPN Community (bundled / app-data / system / first-connect download)",
        ),
        ("windows", "IPSEC") => (
            BackendReadiness::Ready,
            "PowerShell Add-VpnConnection + rasdial (RAS/IKEv2); JSON or mobileconfig",
            "Windows RAS (built-in)",
        ),
        ("windows", "V2RAY") => (
            BackendReadiness::Ready,
            "spawn xray.exe run -c (JSON or vmess://); bundled/app-data first",
            "Xray/V2Ray (bundled / app-data / system / first-connect download)",
        ),
        ("windows", "SOFTETHER") => (
            BackendReadiness::Ready,
            "vpncmd.exe AccountCreate/AccountConnect (JSON or SoftEther .vpn text)",
            "SoftEther VPN Client (system)",
        ),
        ("windows", "OPENCONNECT") => (
            BackendReadiness::Ready,
            "openconnect.exe --passwd-on-stdin (profile server=/user=/password=); optional binary",
            "OpenConnect (optional)",
        ),
        // ── macOS (IPC stubs → Packet Tunnel companion; not live until appex linked) ──
        ("macos", "WIREGUARD") => (
            BackendReadiness::Planned,
            "NETunnelProviderManager → Packet Tunnel companion (andvpn-ios-macos IPC)",
            "System NE + optional engine in appex (not base DMG)",
        ),
        ("macos", "OPENVPN") => (
            BackendReadiness::Planned,
            "NE companion OpenVPN engine slot via providerConfiguration",
            "Optional OpenVPN runtime in appex",
        ),
        ("macos", "IPSEC") => (
            BackendReadiness::Planned,
            "NEVPNManager / NEVPNProtocolIKEv2 (no Packet Tunnel)",
            "macOS built-in IKEv2",
        ),
        ("macos", "V2RAY" | "OPENCONNECT" | "SOFTETHER") => (
            BackendReadiness::Planned,
            "NE companion engine slot (IPC startTunnel/stopTunnel)",
            "Optional sidecar / appex engine",
        ),
        // ── Linux (process helpers; no interactive sudo) ─────────
        ("linux", "WIREGUARD") => (
            BackendReadiness::Ready,
            "wg-quick up/down when root (or ANDVPN_ALLOW_ROOTLESS=1); detects wireguard-tools",
            "wireguard-tools (system)",
        ),
        ("linux", "OPENVPN") => (
            BackendReadiness::Ready,
            "openvpn --config/--log process helper when root; detects openvpn binary",
            "openvpn (system)",
        ),
        ("linux", "IPSEC") => (
            BackendReadiness::Planned,
            "strongswan / NetworkManager IPsec",
            "strongswan or NM (system)",
        ),
        ("linux", "V2RAY") => (
            BackendReadiness::Ready,
            "xray/v2ray run -c when binary present (JSON config; no sudo required for local proxy)",
            "Xray binary (optional)",
        ),
        ("linux", "OPENCONNECT") => (
            BackendReadiness::Ready,
            "openconnect --passwd-on-stdin when password present; refuses interactive hang",
            "openconnect (system)",
        ),
        ("linux", "SOFTETHER") => (
            BackendReadiness::Planned,
            "vpnclient / vpncmd",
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
        #[cfg(windows)]
        {
            for id in ALL_PROTOCOLS {
                let c = caps.iter().find(|c| c.id == *id).unwrap();
                assert_eq!(c.readiness, "ready", "{id}");
            }
        }
        #[cfg(target_os = "linux")]
        {
            for id in ["WIREGUARD", "OPENVPN", "OPENCONNECT", "V2RAY"] {
                let c = caps.iter().find(|c| c.id == id).unwrap();
                assert_eq!(c.readiness, "ready", "{id}");
            }
        }
    }
}
