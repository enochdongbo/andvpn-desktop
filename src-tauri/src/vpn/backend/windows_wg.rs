//! Windows WireGuard via elevated `wireguard.exe /installtunnelservice`.
//! Mirrors `andvpn-windows` `WireGuardTunnelStub`.
//! Prefers bundled / app-data engines, then system PATH; may download on first connect.

use super::windows_common::run_elevated_wait;
use super::{
    is_wireguard_config, BackendError, ConnectParams, TunnelSession, VpnBackend,
};
use crate::vpn::engines;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Default)]
pub struct WindowsWireGuardBackend;

impl VpnBackend for WindowsWireGuardBackend {
    fn connect(&self, params: &ConnectParams) -> Result<TunnelSession, BackendError> {
        let trimmed = params.config.trim();
        if trimmed.is_empty() {
            return Err(BackendError::EmptyConfig);
        }
        if !is_wireguard_config(trimmed) {
            return Err(BackendError::InvalidWireGuardConfig);
        }

        let exe = engines::ensure_wireguard().map_err(|e| {
            BackendError::message(format!("{e} ({})", BackendError::WireGuardMissing))
        })?;
        let install_note = engines::take_install_note();
        let dir = std::env::temp_dir().join("AndVPN");
        fs::create_dir_all(&dir).map_err(|e| BackendError::message(e.to_string()))?;

        let tunnel_name = unique_tunnel_name();
        let path = dir.join(format!("{tunnel_name}.conf"));
        fs::write(&path, trimmed).map_err(|e| BackendError::message(e.to_string()))?;

        let args = format!("/installtunnelservice \"{}\"", path.display());
        match run_elevated_wait(&exe, &args) {
            Ok(()) => {
                if wait_for_tunnel_service(&tunnel_name, Duration::from_secs(30)) {
                    let mut message = "WireGuard tunnel is up.".to_string();
                    if let Some(note) = install_note {
                        message = format!("{note} {message}");
                    }
                    Ok(TunnelSession {
                        protocol: "WIREGUARD".into(),
                        tunnel_name: Some(tunnel_name),
                        config_path: Some(path.display().to_string()),
                        log_path: None,
                        process_id: None,
                        message,
                        live: true,
                    })
                } else {
                    let _ = try_uninstall(&exe, &tunnel_name);
                    let _ = fs::remove_file(&path);
                    Err(BackendError::message(format!(
                        "WireGuard was started, but its tunnel service did not become ready. \
                         Check that elevation was approved. Config: {}",
                        path.display()
                    )))
                }
            }
            Err(err) => Err(BackendError::message(format!(
                "Could not start elevated WireGuard ({err}).\n\nConfig saved at:\n{}\n\nRun manually:\n  \"{}\" {}",
                path.display(),
                exe.display(),
                args
            ))),
        }
    }

    fn disconnect(&self, session: &TunnelSession) -> Result<(), BackendError> {
        let name = session.tunnel_name.as_deref().ok_or_else(|| {
            BackendError::message("No active WireGuard tunnel is known in this session.")
        })?;
        // Prefer an already-present binary — never download during disconnect.
        let exe = engines::find_wireguard_exe()
            .or_else(|| engines::ensure_wireguard().ok())
            .ok_or(BackendError::WireGuardMissing)?;
        try_uninstall(&exe, name)?;
        if let Some(path) = session.config_path.as_deref() {
            let _ = fs::remove_file(path);
        }
        Ok(())
    }
}

fn try_uninstall(exe: &Path, tunnel_name: &str) -> Result<(), BackendError> {
    let args = format!("/uninstalltunnelservice \"{tunnel_name}\"");
    run_elevated_wait(exe, &args)
        .map_err(|e| BackendError::message(format!("Could not uninstall WireGuard tunnel: {e}")))
}

fn unique_tunnel_name() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("andvpn-wg-{nanos:x}")
}

fn wait_for_tunnel_service(tunnel_name: &str, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if service_list_contains(tunnel_name) {
            return true;
        }
        thread::sleep(Duration::from_millis(500));
    }
    false
}

fn service_list_contains(tunnel_name: &str) -> bool {
    let output = Command::new("sc.exe")
        .args(["query", "type=", "service", "state=", "all"])
        .output();
    match output {
        Ok(out) => {
            let text = String::from_utf8_lossy(&out.stdout);
            text.to_ascii_lowercase()
                .contains(&tunnel_name.to_ascii_lowercase())
        }
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_and_invalid() {
        let t = WindowsWireGuardBackend;
        let empty = t.connect(&ConnectParams {
            protocol: "WIREGUARD".into(),
            config: "  ".into(),
            endpoint: "x".into(),
            port: 51820,
        });
        assert!(matches!(empty, Err(BackendError::EmptyConfig)));

        let bad = t.connect(&ConnectParams {
            protocol: "WIREGUARD".into(),
            config: "not a wg conf".into(),
            endpoint: "x".into(),
            port: 51820,
        });
        assert!(matches!(bad, Err(BackendError::InvalidWireGuardConfig)));
    }
}
