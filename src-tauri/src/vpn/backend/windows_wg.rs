//! Windows WireGuard via elevated `wireguard.exe /installtunnelservice`.
//! Mirrors `andvpn-windows` `WireGuardTunnelStub`. System engine — not bundled.

use super::{
    is_wireguard_config, BackendError, ConnectParams, TunnelSession, VpnBackend,
};
use std::fs;
use std::path::{Path, PathBuf};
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

        let exe = find_wireguard_exe().ok_or(BackendError::WireGuardMissing)?;
        let dir = std::env::temp_dir().join("AndVPN");
        fs::create_dir_all(&dir).map_err(|e| BackendError::message(e.to_string()))?;

        let tunnel_name = unique_tunnel_name();
        let path = dir.join(format!("{tunnel_name}.conf"));
        fs::write(&path, trimmed).map_err(|e| BackendError::message(e.to_string()))?;

        let args = format!("/installtunnelservice \"{}\"", path.display());
        match run_elevated(&exe, &args) {
            Ok(()) => {
                if wait_for_tunnel_service(&tunnel_name, Duration::from_secs(30)) {
                    Ok(TunnelSession {
                        protocol: "WIREGUARD".into(),
                        tunnel_name: Some(tunnel_name),
                        config_path: Some(path.display().to_string()),
                        message: "WireGuard tunnel service installed.".into(),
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
        let exe = find_wireguard_exe().ok_or(BackendError::WireGuardMissing)?;
        try_uninstall(&exe, name)?;
        if let Some(path) = session.config_path.as_deref() {
            let _ = fs::remove_file(path);
        }
        Ok(())
    }
}

fn try_uninstall(exe: &Path, tunnel_name: &str) -> Result<(), BackendError> {
    let args = format!("/uninstalltunnelservice \"{tunnel_name}\"");
    run_elevated(exe, &args)
        .map_err(|e| BackendError::message(format!("Could not uninstall WireGuard tunnel: {e}")))
}

fn unique_tunnel_name() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("andvpn-wg-{nanos:x}")
}

fn find_wireguard_exe() -> Option<PathBuf> {
    if let Ok(path_env) = std::env::var("PATH") {
        for segment in path_env.split(';') {
            let candidate = Path::new(segment.trim()).join("wireguard.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    for root in [
        std::env::var_os("ProgramFiles").map(PathBuf::from),
        std::env::var_os("ProgramFiles(x86)").map(PathBuf::from),
    ]
    .into_iter()
    .flatten()
    {
        let bundled = root.join("WireGuard").join("wireguard.exe");
        if bundled.is_file() {
            return Some(bundled);
        }
    }
    None
}

fn run_elevated(exe: &Path, args: &str) -> Result<(), String> {
    let exe_lit = ps_single_quoted(&exe.display().to_string());
    let args_lit = ps_single_quoted(args);
    let script = format!(
        "Start-Process -FilePath {exe_lit} -ArgumentList {args_lit} -Verb RunAs -Wait"
    );
    let output = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .output()
        .map_err(|e| e.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        Err(format!(
            "elevated process exited {}: {}{}",
            output.status,
            stderr.trim(),
            stdout.trim()
        ))
    }
}

fn ps_single_quoted(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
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

    #[test]
    fn ps_quote_escapes() {
        assert_eq!(
            ps_single_quoted(r"C:\WireGuard\wireguard.exe"),
            r"'C:\WireGuard\wireguard.exe'"
        );
        assert_eq!(ps_single_quoted("a'b"), "'a''b'");
    }
}
