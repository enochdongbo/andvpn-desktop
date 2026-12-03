//! VPN lifecycle orchestration for AndVPN Desktop.
//!
//! Platform tunnel helpers (WireGuard/Wintun, OpenVPN elevated process,
//! macOS Network Extension companions, V2Ray/Xray binary) remain OUTSIDE
//! this module for now. Commands here track session state and return clear
//! TODOs until those helpers are wired.

mod models;
mod session;
mod state;

pub use models::*;
pub use session::SessionClient;
pub use state::{VpnManager, VpnStatusSnapshot};
