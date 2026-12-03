//! AndVPN Desktop VPN orchestration — **meta-protocol** over WireGuard,
//! OpenVPN, IKEv2, OpenConnect, SoftEther, and V2Ray.
//!
//! Shared across Windows / macOS / Linux: UI, `.andvpn` import, session API,
//! protocol selection. Only `backend` + `platform` invoke OS-specific helpers.
//! Engines stay system-installed or optional sidecars (slim install).

mod backend;
mod config_import;
mod models;
mod platform;
mod profiles;
mod protocols;
mod session;
mod state;

pub use models::*;
pub use state::VpnManager;
