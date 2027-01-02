//! Protocol-agnostic VPN backends.
//!
//! Thin orchestration: shell out to bundled / app-data / system engines /
//! Unix process helpers. Base installer stays lean; engines may download into
//! app data on first connect. UI + .andvpn + session API are shared across OSes.

#[cfg(all(any(target_os = "linux", target_os = "macos"), not(feature = "store")))]
mod unix_process;
#[cfg(all(any(target_os = "linux", target_os = "macos"), not(feature = "store")))]
mod unix_amneziawg;
#[cfg(all(any(target_os = "linux", target_os = "macos"), not(feature = "store")))]
mod unix_tunnel;
#[cfg(target_os = "macos")]
pub mod macos_ne;
mod pending;
#[cfg(feature = "store")]
pub mod store;
#[cfg(feature = "store")]
mod store_xray;
#[cfg(all(test, windows))]
mod smoke_report;
#[cfg(windows)]
mod windows_common;
#[cfg(windows)]
pub use windows_common::run_elevated_wait;
#[cfg(windows)]
mod windows_ipsec;
#[cfg(windows)]
mod windows_openconnect;
#[cfg(windows)]
mod windows_ovpn;
#[cfg(windows)]
mod windows_ovpn_ssh;
#[cfg(windows)]
mod windows_proxy;
#[cfg(windows)]
pub use windows_proxy::restore_owned_proxy_best_effort;
#[cfg(windows)]
mod windows_softether;
#[cfg(windows)]
mod windows_v2ray;
#[cfg(windows)]
mod windows_wg;

use super::protocols::{capability_for, BackendReadiness};
use std::path::PathBuf;
use thiserror::Error;

pub use pending::PendingBackend;

#[derive(Debug, Error)]
pub enum BackendError {
    #[error("{0}")]
    Message(String),
    #[error("{protocol}: {detail}")]
    NotReady { protocol: String, detail: String },
    #[error(
        "AndVPN could not prepare its network engine. Check your network, then retry. \
         Or place the engine binary under the AndVPN engines folder (app data)."
    )]
    WireGuardMissing,
    #[error(
        "AndVPN could not prepare its OpenVPN engine. Check your network, then retry. \
         Or place an `openvpn` binary under the AndVPN engines/openvpn folder. \
         Prefer V2Ray when your profile includes it — no separate VPN app install is required."
    )]
    OpenVpnMissing,
    #[error(
        "AndVPN could not prepare its Xray engine. Check your network, then retry. \
         Or place xray under the AndVPN engines folder (app data)."
    )]
    XrayMissing,
    #[error(
        "AndVPN could not find SoftEther (vpncmd). SoftEther remains an optional advanced \
         backend — place vpncmd under AndVPN engines or use WireGuard / OpenVPN / V2Ray."
    )]
    SoftEtherMissing,
    #[error(
        "AndVPN could not find OpenConnect. Prefer WireGuard / OpenVPN / V2Ray when your \
         profile includes them, or place `openconnect` under AndVPN engines / PATH."
    )]
    OpenConnectMissing,
    #[error("Config payload is empty.")]
    EmptyConfig,
    #[error("WireGuard config must contain [Interface] and [Peer] sections.")]
    InvalidWireGuardConfig,
    #[error("OpenVPN profile must contain a remote server.")]
    InvalidOpenVpnConfig,
    #[error("Connection cancelled.")]
    Cancelled,
}

impl BackendError {
    pub fn message(msg: impl Into<String>) -> Self {
        Self::Message(msg.into())
    }

    pub fn not_ready(protocol: &str, detail: impl Into<String>) -> Self {
        Self::NotReady {
            protocol: protocol.into(),
            detail: detail.into(),
        }
    }
}

#[derive(Debug, Clone)]
#[allow(dead_code)] // endpoint/port reserved for RAS / NE IPC / future helpers
pub struct ConnectParams {
    pub protocol: String,
    pub config: String,
    pub endpoint: String,
    pub port: i32,
}

#[derive(Debug, Clone)]
pub struct XrayStatsApi {
    pub executable: PathBuf,
    pub port: u16,
}

#[derive(Debug, Clone)]
pub struct TunnelSession {
    pub protocol: String,
    pub tunnel_name: Option<String>,
    pub config_path: Option<String>,
    pub log_path: Option<String>,
    pub process_id: Option<u32>,
    pub xray_stats_api: Option<XrayStatsApi>,
    pub message: String,
    /// True when a real OS tunnel was brought up.
    pub live: bool,
}

/// Shared contract for Windows helpers, macOS, and Linux process helpers.
pub trait VpnBackend: Send + Sync {
    fn connect(&self, params: &ConnectParams) -> Result<TunnelSession, BackendError>;

    /// Cancellable connect: backends with long wait loops override this and poll
    /// `cancel` frequently (~200ms) so Disconnect aborts promptly.
    fn connect_cancellable(
        &self,
        params: &ConnectParams,
        cancel: &std::sync::atomic::AtomicBool,
    ) -> Result<TunnelSession, BackendError> {
        if cancel.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(BackendError::Cancelled);
        }
        self.connect(params)
    }

    fn disconnect(&self, session: &TunnelSession) -> Result<(), BackendError>;
}

/// Select the backend for the active OS + protocol.
/// Ready backends run for real; others return honest PendingBackend errors.
pub fn select_backend(protocol: &str) -> Box<dyn VpnBackend> {
    let proto = protocol.trim().to_ascii_uppercase();
    let cap = capability_for(&proto);

    if cap.readiness == BackendReadiness::Ready.as_str()
        || cap.readiness == BackendReadiness::Untested.as_str()
    {
        #[cfg(windows)]
        {
            match proto.as_str() {
                "WIREGUARD" => return Box::new(windows_wg::WindowsWireGuardBackend::default()),
                "OPENVPN" => return Box::new(windows_ovpn::WindowsOpenVpnBackend::default()),
                "V2RAY" => return Box::new(windows_v2ray::WindowsV2RayBackend::default()),
                "IPSEC" => return Box::new(windows_ipsec::WindowsIkev2Backend::default()),
                "SOFTETHER" => {
                    return Box::new(windows_softether::WindowsSoftEtherBackend::default())
                }
                "OPENCONNECT" => {
                    return Box::new(windows_openconnect::WindowsOpenConnectBackend::default())
                }
                _ => {}
            }
        }
        #[cfg(feature = "store")]
        {
            return Box::new(store::StoreBackend);
        }
        #[cfg(all(any(target_os = "macos", target_os = "linux"), not(feature = "store")))]
        {
            match proto.as_str() {
                "WIREGUARD" => return Box::new(unix_process::UnixWireGuardBackend),
                "AMNEZIAWG" => return Box::new(unix_amneziawg::UnixAmneziaWgBackend),
                "SOFTETHER" => return Box::new(unix_tunnel::SOFTETHER),
                "IPSEC" => return Box::new(unix_tunnel::IKEV2),
                "OPENVPN" => return Box::new(unix_process::UnixOpenVpnBackend),
                "OPENCONNECT" => return Box::new(unix_process::UnixOpenConnectBackend),
                "V2RAY" => return Box::new(unix_process::UnixV2RayBackend),
                _ => {}
            }
        }
    }

    let detail = format!(
        "{} on {} — {}. Engine: {}. Config: {}. (AndVPN prefers bundled/app-data engines, then system PATH; base install stays lean.)",
        cap.display_name,
        super::protocols::current_os(),
        cap.helper,
        cap.system_engine,
        cap.config_shape
    );
    Box::new(PendingBackend::new(proto, detail))
}

pub fn is_wireguard_config(config: &str) -> bool {
    let upper = config.to_ascii_uppercase();
    upper.contains("[INTERFACE]") && upper.contains("[PEER]")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(windows)]
    fn windows_openvpn_backend_selected() {
        let backend = select_backend("OPENVPN");
        let err = backend
            .connect(&ConnectParams {
                protocol: "OPENVPN".into(),
                config: "client\nremote example.com 1194\n".into(),
                endpoint: "x".into(),
                port: 1194,
            })
            .unwrap_err();
        assert!(
            !matches!(err, BackendError::NotReady { .. }),
            "OpenVPN should be Ready on Windows, got {err}"
        );
    }

    #[test]
    #[cfg(windows)]
    fn windows_all_six_are_ready_backends() {
        for p in [
            "WIREGUARD",
            "OPENVPN",
            "V2RAY",
            "IPSEC",
            "SOFTETHER",
            "OPENCONNECT",
        ] {
            let backend = select_backend(p);
            let err = backend
                .connect(&ConnectParams {
                    protocol: p.into(),
                    config: " ".into(),
                    endpoint: "x".into(),
                    port: 443,
                })
                .unwrap_err();
            assert!(
                !matches!(err, BackendError::NotReady { .. }),
                "{p} should not be NotReady on Windows, got {err}"
            );
        }
    }

    #[test]
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    fn unix_ready_protocols_are_not_not_ready_stubs() {
        // WireGuard on a Mac depends on the bundled engine; OpenConnect waits
        // for accounts on the server. See protocols.rs.
        for p in ["OPENVPN", "V2RAY"] {
            let backend = select_backend(p);
            let err = backend
                .connect(&ConnectParams {
                    protocol: p.into(),
                    config: if p == "OPENVPN" {
                        "client\nremote example.com 1194\n".into()
                    } else {
                        " ".into()
                    },
                    endpoint: "x".into(),
                    port: 443,
                })
                .unwrap_err();
            assert!(
                !matches!(err, BackendError::NotReady { .. }),
                "{p} must invoke a real helper (missing engine/privilege ok), got {err}"
            );
        }
    }

    #[test]
    #[cfg(not(windows))]
    fn openvpn_off_windows_does_not_claim_success() {
        let backend = select_backend("OPENVPN");
        let result = backend.connect(&ConnectParams {
            protocol: "OPENVPN".into(),
            config: "client\nremote example.com 1194\n".into(),
            endpoint: "x".into(),
            port: 1194,
        });
        assert!(result.is_err());
    }

    #[test]
    fn all_api_protocols_have_backend_slot() {
        for p in super::super::protocols::ALL_PROTOCOLS {
            let _ = select_backend(p);
        }
    }
}
