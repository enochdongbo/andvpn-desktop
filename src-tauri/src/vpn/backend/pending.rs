use super::{BackendError, ConnectParams, TunnelSession, VpnBackend};

/// Placeholder for protocols/platforms not yet wired.
/// Connect always fails with a clear, actionable message.
pub struct PendingBackend {
    protocol: String,
    detail: String,
}

impl PendingBackend {
    pub fn new(protocol: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            protocol: protocol.into(),
            detail: detail.into(),
        }
    }
}

impl VpnBackend for PendingBackend {
    fn connect(&self, _params: &ConnectParams) -> Result<TunnelSession, BackendError> {
        Err(BackendError::not_ready(&self.protocol, &self.detail))
    }

    fn disconnect(&self, _session: &TunnelSession) -> Result<(), BackendError> {
        Ok(())
    }
}
