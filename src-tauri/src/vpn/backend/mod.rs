//! Protocol-agnostic VPN backends.
//!
//! Thin orchestration: shell out to system engines / optional sidecars /
//! macOS Network Extension companions. Do not bundle every engine in the
//! base installer. UI + .andvpn + session API are shared across OSes.

mod pending;
#[cfg(windows)]
mod windows_wg;

use super::protocols::{capability_for, BackendReadiness};
use thiserror::Error;

pub use pending::PendingBackend;

#[derive(Debug, Error)]
pub enum BackendError {
    #[error("{0}")]
    Message(String),
    #[error("{protocol}: {detail}")]
    NotReady { protocol: String, detail: String },
    #[error("WireGuard for Windows was not found. Install WireGuard, then retry.")]
    WireGuardMissing,
    #[error("Config payload is empty.")]
    EmptyConfig,
    #[error("WireGuard config must contain [Interface] and [Peer] sections.")]
    InvalidWireGuardConfig,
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
pub struct ConnectParams {
    pub protocol: String,
    pub config: String,
    pub endpoint: String,
    pub port: i32,
}

#[derive(Debug, Clone)]
pub struct TunnelSession {
    pub protocol: String,
    pub tunnel_name: Option<String>,
    pub config_path: Option<String>,
    pub message: String,
    /// True when a real OS tunnel was brought up.
    pub live: bool,
}

/// Shared contract for Windows helpers, macOS NE companions, and Linux process helpers.
pub trait VpnBackend: Send + Sync {
    fn connect(&self, params: &ConnectParams) -> Result<TunnelSession, BackendError>;
    fn disconnect(&self, session: &TunnelSession) -> Result<(), BackendError>;
}

/// Select the backend for the active OS + protocol.
/// Ready backends run for real; others return honest PendingBackend errors.
pub fn select_backend(protocol: &str) -> Box<dyn VpnBackend> {
    let proto = protocol.trim().to_ascii_uppercase();
    let cap = capability_for(&proto);

    if cap.readiness == BackendReadiness::Ready.as_str() {
        #[cfg(windows)]
        if proto == "WIREGUARD" {
            return Box::new(windows_wg::WindowsWireGuardBackend::default());
        }
        // Future: #[cfg(target_os = "macos")] NE backends, #[cfg(target_os = "linux")] process helpers
    }

    let detail = format!(
        "{} on {} — {}. System engine: {}. Config: {}. (Slim desktop: engines are optional/system, not bundled in base install.)",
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
    fn pending_openvpn_is_honest() {
        let backend = select_backend("OPENVPN");
        let err = backend
            .connect(&ConnectParams {
                protocol: "OPENVPN".into(),
                config: "client".into(),
                endpoint: "x".into(),
                port: 1194,
            })
            .unwrap_err();
        match err {
            BackendError::NotReady { protocol, .. } => assert_eq!(protocol, "OPENVPN"),
            other => panic!("unexpected {other}"),
        }
    }

    #[test]
    fn all_api_protocols_have_backend_slot() {
        for p in super::super::protocols::ALL_PROTOCOLS {
            let _ = select_backend(p);
        }
    }
}
