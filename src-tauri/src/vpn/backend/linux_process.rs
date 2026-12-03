//! Linux process helpers: detect system engines and invoke them **without**
//! hanging forever on interactive `sudo` password prompts.
//!
//! Safe policy:
//! - Always detect binaries on PATH (`wg-quick`, `openvpn`, `openconnect`, `xray`).
//! - Only spawn tunnel commands when already root (`id -u == 0`) or when
//!   `ANDVPN_ALLOW_ROOTLESS=1` forces a best-effort attempt (still no `sudo`).
//! - Never call bare `sudo` / blocking password helpers from the GUI process.

use super::{
    is_wireguard_config, BackendError, ConnectParams, TunnelSession, VpnBackend,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Default)]
pub struct EnginePresence {
    pub wg_quick: Option<PathBuf>,
    pub openvpn: Option<PathBuf>,
    pub openconnect: Option<PathBuf>,
    pub xray: Option<PathBuf>,
    pub nmcli: Option<PathBuf>,
}

pub fn detect_engines() -> EnginePresence {
    EnginePresence {
        wg_quick: which("wg-quick"),
        openvpn: which("openvpn"),
        openconnect: which("openconnect"),
        xray: which("xray").or_else(|| which("v2ray")),
        nmcli: which("nmcli"),
    }
}

fn which(name: &str) -> Option<PathBuf> {
    if let Ok(path_env) = std::env::var("PATH") {
        for segment in path_env.split(':') {
            let candidate = Path::new(segment.trim()).join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn effective_uid_is_root() -> bool {
    // Prefer geteuid; fall back to `id -u` (never prompts).
    #[cfg(unix)]
    {
        extern "C" {
            fn geteuid() -> u32;
        }
        // SAFETY: geteuid has no preconditions.
        if unsafe { geteuid() } == 0 {
            return true;
        }
    }
    let output = Command::new("id").arg("-u").output();
    matches!(output, Ok(out) if String::from_utf8_lossy(&out.stdout).trim() == "0")
}

fn allow_rootless_attempt() -> bool {
    std::env::var("ANDVPN_ALLOW_ROOTLESS")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

fn privilege_gate(engine: &str) -> Result<(), BackendError> {
    if effective_uid_is_root() || allow_rootless_attempt() {
        return Ok(());
    }
    Err(BackendError::message(format!(
        "{engine} needs CAP_NET_ADMIN / root to configure the tunnel. \
         Re-run AndVPN as root, use polkit from a future helper, or set \
         ANDVPN_ALLOW_ROOTLESS=1 for a best-effort non-sudo attempt. \
         Refusing to call interactive sudo (would hang the GUI)."
    )))
}

fn session_dir() -> Result<PathBuf, BackendError> {
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("TMPDIR").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    let dir = base.join("andvpn");
    fs::create_dir_all(&dir).map_err(|e| BackendError::message(e.to_string()))?;
    Ok(dir)
}

fn unique_id() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
        .to_string()
}

// ── WireGuard (wg-quick) ─────────────────────────────────────────────

pub struct LinuxWireGuardBackend;

impl VpnBackend for LinuxWireGuardBackend {
    fn connect(&self, params: &ConnectParams) -> Result<TunnelSession, BackendError> {
        let engines = detect_engines();
        let exe = engines.wg_quick.ok_or_else(|| {
            BackendError::message(
                "wg-quick not found. Install wireguard-tools (system), then retry. \
                 AndVPN does not bundle WireGuard.",
            )
        })?;
        let trimmed = params.config.trim();
        if trimmed.is_empty() {
            return Err(BackendError::EmptyConfig);
        }
        if !is_wireguard_config(trimmed) {
            return Err(BackendError::InvalidWireGuardConfig);
        }
        privilege_gate("wg-quick")?;

        let dir = session_dir()?;
        // Short iface-friendly name (wg-quick uses the file stem).
        let id = unique_id();
        let name = format!("andvpn{}", &id[id.len().saturating_sub(8)..]);
        let path = dir.join(format!("{name}.conf"));
        fs::write(&path, trimmed).map_err(|e| BackendError::message(e.to_string()))?;

        let output = Command::new(&exe)
            .args(["up", &path.display().to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(|e| BackendError::message(e.to_string()))?;
        if !output.status.success() {
            let _ = fs::remove_file(&path);
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(BackendError::message(format!(
                "wg-quick up failed: {}",
                err.trim()
            )));
        }
        Ok(TunnelSession {
            protocol: "WIREGUARD".into(),
            tunnel_name: Some(name),
            config_path: Some(path.display().to_string()),
            log_path: None,
            process_id: None,
            message: format!("wg-quick up via {}", exe.display()),
            live: true,
        })
    }

    fn disconnect(&self, session: &TunnelSession) -> Result<(), BackendError> {
        let engines = detect_engines();
        let exe = engines
            .wg_quick
            .ok_or_else(|| BackendError::message("wg-quick not found for disconnect."))?;
        let path = session
            .config_path
            .as_deref()
            .ok_or_else(|| BackendError::message("No wg-quick config path in session."))?;
        let output = Command::new(&exe)
            .args(["down", path])
            .stdin(Stdio::null())
            .output()
            .map_err(|e| BackendError::message(e.to_string()))?;
        let _ = fs::remove_file(path);
        if output.status.success() {
            Ok(())
        } else {
            Err(BackendError::message(format!(
                "wg-quick down failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )))
        }
    }
}

// ── OpenVPN ──────────────────────────────────────────────────────────

pub struct LinuxOpenVpnBackend;

impl VpnBackend for LinuxOpenVpnBackend {
    fn connect(&self, params: &ConnectParams) -> Result<TunnelSession, BackendError> {
        let engines = detect_engines();
        let exe = engines.openvpn.ok_or_else(|| {
            BackendError::message(
                "openvpn not found. Install openvpn (system package). Not bundled in base app.",
            )
        })?;
        if params.config.trim().is_empty() {
            return Err(BackendError::EmptyConfig);
        }
        privilege_gate("openvpn")?;

        let dir = session_dir()?;
        let id = unique_id();
        let config_path = dir.join(format!("andvpn-{id}.ovpn"));
        let log_path = dir.join(format!("andvpn-{id}.log"));
        fs::write(&config_path, params.config.trim())
            .map_err(|e| BackendError::message(e.to_string()))?;

        let child = Command::new(&exe)
            .args([
                "--config",
                &config_path.display().to_string(),
                "--log",
                &log_path.display().to_string(),
                "--verb",
                "3",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| BackendError::message(e.to_string()))?;

        let pid = child.id();
        // Brief non-blocking readiness check (no 90s hang without progress).
        std::thread::sleep(std::time::Duration::from_secs(2));
        let log = fs::read_to_string(&log_path).unwrap_or_default();
        if log
            .to_ascii_lowercase()
            .contains("initialization sequence completed")
        {
            return Ok(TunnelSession {
                protocol: "OPENVPN".into(),
                tunnel_name: Some(format!("andvpn-ovpn-{id}")),
                config_path: Some(config_path.display().to_string()),
                log_path: Some(log_path.display().to_string()),
                process_id: Some(pid),
                message: "OpenVPN tunnel connected (linux process helper).".into(),
                live: true,
            });
        }
        // Leave process running only if still alive and no fatal; otherwise kill.
        if log.to_ascii_lowercase().contains("exiting due to fatal error")
            || log.to_ascii_lowercase().contains("auth_failed")
        {
            let _ = Command::new("kill").args(["-TERM", &pid.to_string()]).output();
            let _ = fs::remove_file(&config_path);
            return Err(BackendError::message(format!(
                "OpenVPN failed to start. Log: {}",
                log_path.display()
            )));
        }
        // Process still starting — treat as live session; UI can refresh status later.
        Ok(TunnelSession {
            protocol: "OPENVPN".into(),
            tunnel_name: Some(format!("andvpn-ovpn-{id}")),
            config_path: Some(config_path.display().to_string()),
            log_path: Some(log_path.display().to_string()),
            process_id: Some(pid),
            message: format!(
                "OpenVPN process started (pid {pid}); watch {} for 'Initialization Sequence Completed'.",
                log_path.display()
            ),
            live: true,
        })
    }

    fn disconnect(&self, session: &TunnelSession) -> Result<(), BackendError> {
        if let Some(pid) = session.process_id {
            let _ = Command::new("kill")
                .args(["-TERM", &pid.to_string()])
                .output();
        }
        if let Some(path) = session.config_path.as_deref() {
            let _ = fs::remove_file(path);
        }
        Ok(())
    }
}

// ── OpenConnect (detect + honest stub unless root) ───────────────────

pub struct LinuxOpenConnectBackend;

impl VpnBackend for LinuxOpenConnectBackend {
    fn connect(&self, params: &ConnectParams) -> Result<TunnelSession, BackendError> {
        let engines = detect_engines();
        match engines.openconnect {
            None => Err(BackendError::not_ready(
                "OPENCONNECT",
                "openconnect binary not found on PATH. Install openconnect (system); not bundled.",
            )),
            Some(exe) => {
                if params.config.trim().is_empty() {
                    return Err(BackendError::EmptyConfig);
                }
                // Full AnyConnect XML → argv mapping is planned; refuse hang-prone auth.
                Err(BackendError::not_ready(
                    "OPENCONNECT",
                    format!(
                        "Detected {} — process helper argv/auth mapping is planned. \
                         Will not spawn interactive openconnect (password hang risk).",
                        exe.display()
                    ),
                ))
            }
        }
    }

    fn disconnect(&self, _session: &TunnelSession) -> Result<(), BackendError> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_does_not_panic() {
        let _ = detect_engines();
    }

    #[test]
    fn openconnect_honest_without_config() {
        let b = LinuxOpenConnectBackend;
        let err = b
            .connect(&ConnectParams {
                protocol: "OPENCONNECT".into(),
                config: "".into(),
                endpoint: "x".into(),
                port: 443,
            })
            .unwrap_err();
        // Empty may hit EmptyConfig only if binary exists; else NotReady missing binary.
        match err {
            BackendError::EmptyConfig | BackendError::NotReady { .. } | BackendError::Message(_) => {}
            other => panic!("unexpected {other}"),
        }
    }
}
