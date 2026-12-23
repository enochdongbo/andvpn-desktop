//! Shared AndVPN config / API models — mirrors mobile + Windows clients
//! and `web/andvpn/andvpn/src/lib/proto/andvpn/types.ts`.

use serde::{Deserialize, Serialize};

use super::protocols::ProtocolCapability;

pub const BASE_URL: &str = "https://vpn.andgroupco.com";
/// Sent with every request. The version comes from Cargo.toml: it used to be
/// typed here by hand and stayed at 0.1.7 through 32 releases.
#[cfg(target_os = "macos")]
pub const USER_AGENT: &str =
    concat!("AndVPN-Desktop/", env!("CARGO_PKG_VERSION"), " (macOS)");
#[cfg(target_os = "windows")]
pub const USER_AGENT: &str =
    concat!("AndVPN-Desktop/", env!("CARGO_PKG_VERSION"), " (Windows)");
#[cfg(target_os = "linux")]
pub const USER_AGENT: &str =
    concat!("AndVPN-Desktop/", env!("CARGO_PKG_VERSION"), " (Linux)");
#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
pub const USER_AGENT: &str = concat!("AndVPN-Desktop/", env!("CARGO_PKG_VERSION"));
pub const CONFIG_VERSION: i32 = 1;
pub const MANIFEST_VERSION: i32 = 2;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AndVpnConfig {
    pub version: i32,
    pub device_id: String,
    pub device_name: String,
    pub ip_address: String,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub expires_at: Option<String>,
    pub active_protocol: String,
    pub protocols: Vec<AndVpnProtocolEntry>,
    #[serde(default)]
    pub servers: Vec<AndVpnServerInfo>,
    pub connection: AndVpnConnectionMeta,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AndVpnProtocolEntry {
    pub protocol: String,
    pub display_name: String,
    pub config: String,
    pub transport: String,
    pub port: i32,
    pub endpoint: String,
    #[serde(default, rename = "supportsQR", alias = "supportsQr")]
    pub supports_qr: bool,
    #[serde(default)]
    pub speed_rating: i32,
    #[serde(default)]
    pub security_rating: i32,
    #[serde(default)]
    pub best_for: Vec<String>,
    #[serde(default)]
    pub recommended: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AndVpnServerInfo {
    pub id: String,
    pub name: String,
    pub location: String,
    pub region: String,
    pub flag: String,
    #[serde(default)]
    pub endpoint: Option<String>,
    #[serde(default)]
    pub load: i32,
    pub protocols: Vec<String>,
    #[serde(default)]
    pub is_current: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AndVpnConnectionMeta {
    pub session_endpoint: String,
    #[serde(default)]
    pub heartbeat_interval: i32,
    pub client_type: String,
    #[serde(default)]
    pub fetch_url: Option<String>,
    #[serde(default)]
    pub fetch_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AndVpnManifest {
    pub version: i32,
    #[serde(default)]
    pub format: String,
    pub device_id: String,
    pub device_name: String,
    pub ip_address: String,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub expires_at: Option<String>,
    pub active_protocol: String,
    #[serde(default)]
    pub available_protocols: Vec<String>,
    #[serde(default)]
    pub servers: Vec<AndVpnServerInfo>,
    pub connection: AndVpnManifestConnection,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AndVpnManifestConnection {
    pub fetch_url: String,
    pub fetch_token: String,
    #[serde(default)]
    pub fetch_token_expires: Option<String>,
    pub session_endpoint: String,
    #[serde(default)]
    pub heartbeat_interval: i32,
    pub client_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectRequest {
    pub protocol: String,
    pub endpoint: String,
    pub port: i32,
    #[serde(default)]
    pub device_id: Option<String>,
    #[serde(default)]
    pub device_token: Option<String>,
    /// Raw protocol blob (WireGuard .conf, OpenVPN .ovpn, V2Ray JSON, etc.).
    #[serde(default)]
    pub config: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectResult {
    pub ok: bool,
    pub message: String,
    pub status: VpnStatusSnapshotDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VpnStatusSnapshotDto {
    pub state: String,
    pub protocol: Option<String>,
    pub server_id: Option<String>,
    pub message: Option<String>,
    pub connected_since_ms: Option<i64>,
    pub stub: bool,
    #[serde(default)]
    pub bytes_rx: Option<u64>,
    #[serde(default)]
    pub bytes_tx: Option<u64>,
    #[serde(default)]
    pub rx_bps: Option<u64>,
    #[serde(default)]
    pub tx_bps: Option<u64>,
    #[serde(default)]
    pub packets_rx: Option<u64>,
    #[serde(default)]
    pub packets_tx: Option<u64>,
    #[serde(default)]
    pub bytes_rx_today: Option<u64>,
    #[serde(default)]
    pub bytes_tx_today: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DemoServersResponse {
    pub servers: Vec<AndVpnServerInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProtocolsResponse {
    pub os: String,
    pub protocols: Vec<ProtocolCapability>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportRequest {
    pub raw: String,
    /// Original file name (without path); names bare `.conf` / `.ovpn` profiles.
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub format_hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub ok: bool,
    pub message: String,
    #[serde(default)]
    pub config: Option<AndVpnConfig>,
}

/// Snapshot of every saved profile + which one is active.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfilesState {
    pub active_id: Option<String>,
    pub profiles: Vec<AndVpnConfig>,
}

impl ProfilesState {
    pub(crate) fn from_store(store: &super::profiles::ProfileStore) -> Self {
        Self {
            active_id: store.active_id.clone(),
            profiles: store.profiles.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfilesResult {
    pub ok: bool,
    pub message: String,
    pub state: ProfilesState,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenameProfileRequest {
    pub id: String,
    pub name: String,
}

/// File handed to the UI when AndVPN is launched / re-launched with a path
/// (e.g. double-clicking a `.andvpn` file).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenFilePayload {
    pub name: String,
    pub raw: String,
}
