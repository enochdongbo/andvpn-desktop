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
            "elevate wireguard.exe /installtunnelservice (Wintun)",
            "WireGuard for Windows (system)",
        ),
        ("windows", "OPENVPN") => (
            BackendReadiness::Planned,
            "elevate openvpn.exe --config (TAP/Wintun); wait for init",
            "OpenVPN Community (system)",
        ),
        ("windows", "IPSEC") => (
            BackendReadiness::Planned,
            "PowerShell Add-VpnConnection + rasdial (RAS/IKEv2)",
            "Windows RAS (built-in)",
        ),
        ("windows", "V2RAY") => (
            BackendReadiness::Planned,
            "spawn xray.exe run -c (optional sidecar)",
            "Xray/V2Ray binary (optional download)",
        ),
        ("windows", "SOFTETHER") => (
            BackendReadiness::Planned,
            "vpncmd.exe SoftEther client account",
            "SoftEther VPN Client (system)",
        ),
        ("windows", "OPENCONNECT") => (
            BackendReadiness::Planned,
            "openconnect.exe / optional sidecar",
            "OpenConnect (optional)",
        ),
        // ── macOS ────────────────────────────────────────────────
        ("macos", "WIREGUARD") => (
            BackendReadiness::Planned,
            "Packet Tunnel Network Extension companion (andvpn-ios-macos)",
            "System NE + bundled engine slot",
        ),
        ("macos", "OPENVPN") => (
            BackendReadiness::Planned,
            "NE companion with OpenVPN engine slot",
            "Bundled/optional OpenVPN runtime in appex",
        ),
        ("macos", "IPSEC") => (
            BackendReadiness::Planned,
            "NEVPNManager / NEVPNProtocolIKEv2",
            "macOS built-in IKEv2",
        ),
        ("macos", "V2RAY" | "OPENCONNECT" | "SOFTETHER") => (
            BackendReadiness::Planned,
            "NE companion engine slot (not bundled in base DMG)",
            "Optional sidecar / appex engine",
        ),
        // ── Linux ────────────────────────────────────────────────
        ("linux", "WIREGUARD") => (
            BackendReadiness::Planned,
            "wg-quick up / NetworkManager wg",
            "wireguard-tools (system)",
        ),
        ("linux", "OPENVPN") => (
            BackendReadiness::Planned,
            "openvpn --config or nmcli",
            "openvpn (system)",
        ),
        ("linux", "IPSEC") => (
            BackendReadiness::Planned,
            "strongswan / NetworkManager IPsec",
            "strongswan or NM (system)",
        ),
        ("linux", "V2RAY") => (
            BackendReadiness::Planned,
            "xray run -c (optional sidecar)",
            "Xray binary (optional)",
        ),
        ("linux", "OPENCONNECT") => (
            BackendReadiness::Planned,
            "openconnect process helper",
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
            let wg = caps.iter().find(|c| c.id == "WIREGUARD").unwrap();
            assert_eq!(wg.readiness, "ready");
            let ovpn = caps.iter().find(|c| c.id == "OPENVPN").unwrap();
            assert_eq!(ovpn.readiness, "planned");
        }
    }
}
