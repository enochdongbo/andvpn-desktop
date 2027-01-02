//! Interim unsigned-install path (no paid Apple notarization / Azure Trusted Signing).
//!
//! Flip [`INTERIM_UNSIGNED_INSTALL`] to `false` once CI ships Developer ID + notarization
//! and Azure Authenticode. Background quarantine/MOTW clearing and the first-run sheet
//! then become no-ops.

use serde::Serialize;
use std::path::{Path, PathBuf};

/// Feature flag: remove interim UX after Apple + Azure signing are live in release CI.
pub const INTERIM_UNSIGNED_INSTALL: bool = true;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallPermissionStatus {
    /// When false, the UI must not show the grant-permission sheet.
    pub interim: bool,
    pub platform: String,
    /// True after background clear ran (or was unnecessary).
    pub cleared: bool,
    /// Short EN status for Settings / diagnostics.
    pub message: String,
    /// OS settings URL the UI can open (Privacy & Security / SmartScreen guidance).
    pub settings_url: Option<String>,
}

fn bundle_root_from_exe(exe: &Path) -> PathBuf {
    // macOS: .../AndVPN.app/Contents/MacOS/AndVPN → AndVPN.app
    #[cfg(target_os = "macos")]
    {
        let mut p = exe.to_path_buf();
        for _ in 0..3 {
            if p.file_name().and_then(|n| n.to_str()) == Some("Contents") {
                if let Some(parent) = p.parent() {
                    return parent.to_path_buf();
                }
            }
            if let Some(parent) = p.parent() {
                p = parent.to_path_buf();
            } else {
                break;
            }
        }
    }
    exe.to_path_buf()
}

fn clear_macos_quarantine(target: &Path) -> bool {
    #[cfg(all(target_os = "macos", not(feature = "store")))]
    {
        let status = std::process::Command::new("/usr/bin/xattr")
            .args(["-cr"])
            .arg(target)
            .status();
        matches!(status, Ok(s) if s.success())
    }
    #[cfg(any(not(target_os = "macos"), feature = "store"))]
    {
        let _ = target;
        false
    }
}

fn clear_windows_motw(target: &Path) -> bool {
    #[cfg(windows)]
    {
        let zone = format!("{}:Zone.Identifier", target.display());
        match std::fs::remove_file(&zone) {
            Ok(()) => true,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => true,
            Err(_) => false,
        }
    }
    #[cfg(not(windows))]
    {
        let _ = target;
        false
    }
}

fn ensure_linux_executable(target: &Path) -> bool {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::PermissionsExt;
        match std::fs::metadata(target).and_then(|m| {
            let mut perms = m.permissions();
            let mode = perms.mode();
            if mode & 0o111 != 0 {
                return Ok(true);
            }
            perms.set_mode(mode | 0o111);
            std::fs::set_permissions(target, perms)?;
            Ok(true)
        }) {
            Ok(v) => v,
            Err(_) => false,
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = target;
        false
    }
}

fn platform_name() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        "other"
    }
}

fn settings_url_for_platform() -> Option<&'static str> {
    if cfg!(target_os = "macos") {
        Some("x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension")
    } else if cfg!(windows) {
        // Windows Security → App & browser control (SmartScreen).
        Some("windowsdefender://smartscreen")
    } else {
        None
    }
}

/// Best-effort background clear of download quarantine / MOTW / +exec on this install.
pub fn apply_background_allow() -> InstallPermissionStatus {
    if !INTERIM_UNSIGNED_INSTALL {
        return InstallPermissionStatus {
            interim: false,
            platform: platform_name().into(),
            cleared: true,
            message: "Signed release path — interim allow-install disabled.".into(),
            settings_url: None,
        };
    }

    let exe = std::env::current_exe().ok();
    let target = exe
        .as_ref()
        .map(|p| bundle_root_from_exe(p))
        .unwrap_or_else(|| PathBuf::from("."));

    let cleared = if cfg!(target_os = "macos") {
        clear_macos_quarantine(&target)
    } else if cfg!(windows) {
        let mut ok = clear_windows_motw(&target);
        if let Some(exe) = exe.as_ref() {
            ok = clear_windows_motw(exe) || ok;
        }
        ok
    } else if cfg!(target_os = "linux") {
        exe.as_ref()
            .map(|p| ensure_linux_executable(p))
            .unwrap_or(false)
    } else {
        true
    };

    let message = if cleared {
        "Install allow applied in the background.".into()
    } else {
        "Could not fully clear OS download marks; Continue anyway still available.".into()
    };

    InstallPermissionStatus {
        interim: true,
        platform: platform_name().into(),
        cleared,
        message,
        settings_url: settings_url_for_platform().map(str::to_string),
    }
}

pub fn permission_status() -> InstallPermissionStatus {
    apply_background_allow()
}
