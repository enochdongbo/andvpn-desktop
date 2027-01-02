//! AndVPN Desktop VPN orchestration — **meta-protocol** over WireGuard,
//! OpenVPN, IKEv2, OpenConnect, SoftEther, and V2Ray.
//!
//! Shared across Windows / macOS / Linux: UI, `.andvpn` import, session API,
//! protocol selection. Only `backend` + `platform` invoke OS-specific helpers.
//! Engines: bundled / app-data sidecars first, then system PATH; optional
//! first-connect download keeps the base installer lean.

mod backend;
mod cleanup;
mod config_import;
pub mod engines;
pub mod helper;
mod models;
pub(crate) mod ping;
mod platform;
mod profiles;
mod protocols;
mod safety;
mod session;
#[cfg(feature = "store")]
mod sign_in;
mod state;
mod traffic;
mod tunnel_counters;
mod usage;
pub(crate) mod xray_config;
#[cfg(windows)]
mod win_process;

pub use cleanup::{cleanup_owned_orphans, recover_stale_v2ray_proxy};
pub use helper::helper_status;
pub use models::*;
pub use state::VpnManager;
#[cfg(all(feature = "selftest", not(test)))]
pub use backend::store::forget_ikev2;
pub use usage::ProfileUsage;
