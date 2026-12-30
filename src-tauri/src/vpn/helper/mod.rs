//! AndVPN privileged network helper (Windows).
//!
//! One elevation (UAC for **AndVPN**, never WireGuard/OpenVPN/PowerShell) starts
//! a long-lived helper that owns tunnel process control over localhost IPC.
//! Connect/Disconnect from the UI = JSON over TCP — no `Start-Process -Verb RunAs`.

#[cfg(windows)]
mod client;
#[cfg(windows)]
mod guard;
#[cfg(windows)]
pub mod elevate;
#[cfg(windows)]
mod protocol;
#[cfg(windows)]
mod sanitize;
#[cfg(windows)]
mod server;

#[cfg(windows)]
pub use client::{
    ensure_helper, ensure_helper_cancellable, helper_status, kill_via_helper, run_via_helper,
    run_via_helper_cancellable, start_via_helper, start_via_helper_cancellable,
};
#[cfg(windows)]
pub use sanitize::sanitize_user_error;

#[cfg(not(windows))]
pub fn sanitize_user_error(raw: &str) -> String {
    raw.chars().take(280).collect()
}

/// Helper lifecycle for Settings / connect gating.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelperStatus {
    /// Elevated helper is listening and answering ping.
    Running,
    /// App is present; helper needs one-time AndVPN permission.
    NeedsPermission,
    /// Non-Windows or helper unavailable.
    Unavailable,
}

impl HelperStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::NeedsPermission => "needs_permission",
            Self::Unavailable => "unavailable",
        }
    }

    pub fn label_en(self) -> &'static str {
        match self {
            Self::Running => "Running",
            Self::NeedsPermission => "Needs permission",
            Self::Unavailable => "Unavailable",
        }
    }
}

#[cfg(not(windows))]
pub fn helper_status() -> HelperStatus {
    HelperStatus::Unavailable
}

/// Entry for headless AndVPN Helper **before** any Tauri / single-instance / window.
///
/// Triggers on `--andvpn-helper` **or** when the executable stem is `andvpn-helper`
/// (sidecard copy). Must never fall through into the GUI path.
pub fn try_run_as_helper() -> bool {
    #[cfg(windows)]
    {
        if elevate::is_helper_process() {
            if let Err(e) = server::run_helper_server() {
                eprintln!("AndVPN Helper exited: {e}");
                std::process::exit(1);
            }
            std::process::exit(0);
        }
    }
    false
}
