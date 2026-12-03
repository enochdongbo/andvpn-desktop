//! Windows OpenVPN via elevated Community `openvpn.exe`.
//! Mirrors `andvpn-windows` `ProtocolTunnelService` OpenVPN path:
//! prepare profile → UAC start → poll log for `Initialization Sequence Completed`.
//! System engine only — not bundled (OpenVPN Connect is a different client).

use super::windows_common::{
    elevated_taskkill, path_from_env, quote_arg, start_elevated_pid,
};
use super::{BackendError, ConnectParams, TunnelSession, VpnBackend};
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(90);
const READY_MARKER: &str = "Initialization Sequence Completed";

#[derive(Default)]
pub struct WindowsOpenVpnBackend;

impl VpnBackend for WindowsOpenVpnBackend {
    fn connect(&self, params: &ConnectParams) -> Result<TunnelSession, BackendError> {
        let exe = find_openvpn_exe().ok_or(BackendError::OpenVpnMissing)?;
        let profile = prepare_openvpn_config(&params.config)?;

        let dir = openvpn_session_dir()?;
        let session_id = unique_session_id();
        let config_path = dir.join(format!("andvpn-{session_id}.ovpn"));
        let log_path = dir.join(format!("andvpn-{session_id}.log"));

        fs::write(&config_path, &profile).map_err(|e| BackendError::message(e.to_string()))?;
        // Touch log so share-mode readers never race a missing file.
        let _ = fs::write(&log_path, "");

        let cwd = exe
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        let args = format!(
            "--config {} --log {} --verb 3",
            quote_arg(&config_path.display().to_string()),
            quote_arg(&log_path.display().to_string())
        );

        let pid = match start_elevated_pid(&exe, &args, &cwd) {
            Ok(pid) => pid,
            Err(err) => {
                cleanup_files(&config_path, &log_path);
                return Err(BackendError::message(err));
            }
        };

        let deadline = Instant::now() + CONNECT_TIMEOUT;
        loop {
            if Instant::now() >= deadline {
                let _ = elevated_taskkill(pid);
                let last = last_log_line(&read_log(&log_path));
                let detail = if last.is_empty() {
                    String::new()
                } else {
                    format!(" Last OpenVPN message: {last}")
                };
                let log_disp = log_path.display().to_string();
                cleanup_files(&config_path, &log_path);
                return Err(BackendError::message(format!(
                    "OpenVPN did not establish a tunnel within {} seconds.{detail}\n\n\
                     OpenVPN diagnostic log: {log_disp}",
                    CONNECT_TIMEOUT.as_secs()
                )));
            }

            if !process_alive(pid) {
                let log = read_log(&log_path);
                let failure = startup_failure(&log)
                    .unwrap_or_else(|| "OpenVPN exited before connecting.".into());
                let log_disp = log_path.display().to_string();
                cleanup_files(&config_path, &log_path);
                return Err(BackendError::message(format!(
                    "{failure}\n\nOpenVPN diagnostic log: {log_disp}"
                )));
            }

            let log = read_log(&log_path);
            if log.to_ascii_lowercase().contains(&READY_MARKER.to_ascii_lowercase()) {
                return Ok(TunnelSession {
                    protocol: "OPENVPN".into(),
                    tunnel_name: Some(format!("andvpn-ovpn-{session_id}")),
                    config_path: Some(config_path.display().to_string()),
                    log_path: Some(log_path.display().to_string()),
                    process_id: Some(pid),
                    message: "OpenVPN tunnel connected.".into(),
                    live: true,
                });
            }
            if let Some(failure) = startup_failure(&log) {
                let _ = elevated_taskkill(pid);
                let log_disp = log_path.display().to_string();
                cleanup_files(&config_path, &log_path);
                return Err(BackendError::message(format!(
                    "{failure}\n\nOpenVPN diagnostic log: {log_disp}"
                )));
            }

            thread::sleep(Duration::from_millis(500));
        }
    }

    fn disconnect(&self, session: &TunnelSession) -> Result<(), BackendError> {
        if let Some(pid) = session.process_id {
            if process_alive(pid) {
                elevated_taskkill(pid).map_err(|e| {
                    BackendError::message(format!(
                        "Could not stop OpenVPN (pid {pid}): {e}. Retry after checking UAC."
                    ))
                })?;
            }
        }
        if let Some(path) = session.config_path.as_deref() {
            let _ = fs::remove_file(path);
        }
        // Keep log for diagnostics unless caller removes it; optional cleanup:
        if let Some(path) = session.log_path.as_deref() {
            let _ = fs::remove_file(path);
        }
        Ok(())
    }
}

/// Android-aligned profile prep from `OpenVpnConfigBuilder.Prepare`.
pub fn prepare_openvpn_config(config: &str) -> Result<String, BackendError> {
    let prepared = if config.contains('\n') {
        config.to_string()
    } else {
        config.replace("\\n", "\n")
    };
    if prepared.trim().is_empty() {
        return Err(BackendError::EmptyConfig);
    }

    let lower = prepared.to_ascii_lowercase();
    for marker in [
        "# ca certificate will be inserted here",
        "certificate will be inserted here by server",
        "# tls-crypt key will be inserted here",
        "# client certificate will be inserted here",
    ] {
        if lower.contains(marker) {
            return Err(BackendError::message(
                "The OpenVPN profile contains placeholder certificates. \
                 Re-import the device config to fetch a complete profile.",
            ));
        }
    }

    let remotes = collect_remotes(&prepared);
    if remotes.is_empty() {
        return Err(BackendError::InvalidOpenVpnConfig);
    }

    if has_tcp_remote(&prepared) {
        return Ok(prepared);
    }

    let host = &remotes[0];
    if host.trim().is_empty() {
        return Ok(prepared);
    }

    // Server OpenVPN TCP lives on tun2-tcp (:9443). Port 443 is nginx (V2Ray WS/TLS).
    Ok(format!(
        "{}\n\n# Added by AndVPN: TCP fallbacks for networks that block UDP\n\
         remote {host} 9443 tcp-client\n\
         remote {host} 443 tcp-client\n",
        prepared.trim_end()
    ))
}

fn collect_remotes(profile: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in profile.lines() {
        let trimmed = line.split('#').next().unwrap_or("").trim();
        let mut parts = trimmed.split_whitespace();
        if parts
            .next()
            .map(|k| k.eq_ignore_ascii_case("remote"))
            .unwrap_or(false)
        {
            if let Some(host) = parts.next() {
                out.push(host.to_string());
            }
        }
    }
    out
}

fn has_tcp_remote(profile: &str) -> bool {
    for line in profile.lines() {
        let trimmed = line.split('#').next().unwrap_or("").trim().to_ascii_lowercase();
        if !trimmed.starts_with("remote ") {
            continue;
        }
        let parts: Vec<_> = trimmed.split_whitespace().collect();
        // remote host [port] [proto]
        if parts.len() >= 4 {
            let proto = parts[3];
            if proto == "tcp" || proto == "tcp-client" {
                return true;
            }
        }
    }
    false
}

fn find_openvpn_exe() -> Option<PathBuf> {
    // Prefer Program Files install (Community), not OpenVPN Connect.
    for root in [path_from_env("ProgramFiles"), path_from_env("ProgramFiles(x86)")]
        .into_iter()
        .flatten()
    {
        let candidate = root.join("OpenVPN").join("bin").join("openvpn.exe");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    if let Ok(path_env) = std::env::var("PATH") {
        for segment in path_env.split(';') {
            let candidate = Path::new(segment.trim()).join("openvpn.exe");
            if candidate.is_file() {
                // Skip obvious Connect install layouts if present under PATH.
                let s = candidate.display().to_string().to_ascii_lowercase();
                if s.contains("openvpn connect") {
                    continue;
                }
                return Some(candidate);
            }
        }
    }
    None
}

fn openvpn_session_dir() -> Result<PathBuf, BackendError> {
    let base = path_from_env("LOCALAPPDATA")
        .or_else(|| path_from_env("TEMP"))
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("AndVPN").join("OpenVPN");
    fs::create_dir_all(&dir).map_err(|e| BackendError::message(e.to_string()))?;
    Ok(dir)
}

fn unique_session_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{nanos:x}")
}

fn read_log(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

fn last_log_line(log: &str) -> String {
    log.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .last()
        .unwrap_or("")
        .to_string()
}

fn startup_failure(log: &str) -> Option<String> {
    let lower = log.to_ascii_lowercase();
    if lower.contains("auth_failed") {
        return Some(
            "OpenVPN rejected the profile credentials or client certificate (AUTH_FAILED)."
                .into(),
        );
    }
    if lower.contains("options error:") {
        return Some(format!(
            "OpenVPN rejected a profile option: {}",
            last_log_line(log)
        ));
    }
    if lower.contains("exiting due to fatal error")
        || lower.contains("cannot load")
        || lower.contains("all tap-windows adapters")
    {
        return Some(format!(
            "OpenVPN could not initialize the tunnel: {}",
            last_log_line(log)
        ));
    }
    None
}

fn process_alive(pid: u32) -> bool {
    // `tasklist /FI "PID eq N"` is available without elevation for query.
    let output = std::process::Command::new("tasklist.exe")
        .args(["/FI", &format!("PID eq {pid}"), "/NH"])
        .output();
    match output {
        Ok(out) => {
            let text = String::from_utf8_lossy(&out.stdout);
            text.contains(&pid.to_string())
        }
        Err(_) => false,
    }
}

fn cleanup_files(config: &Path, log: &Path) {
    let _ = fs::remove_file(config);
    let _ = fs::remove_file(log);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prepare_rejects_empty_and_placeholders() {
        assert!(matches!(
            prepare_openvpn_config("  "),
            Err(BackendError::EmptyConfig)
        ));
        let ph = "client\nremote x 1194\n# CA Certificate will be inserted here\n";
        assert!(prepare_openvpn_config(ph).is_err());
    }

    #[test]
    fn prepare_rejects_missing_remote() {
        assert!(matches!(
            prepare_openvpn_config("client\ndev tun\n"),
            Err(BackendError::InvalidOpenVpnConfig)
        ));
    }

    #[test]
    fn prepare_adds_tcp_fallback_when_udp_only() {
        let profile = "client\nproto udp\nremote vpn.example.com 1194 udp\n";
        let out = prepare_openvpn_config(profile).unwrap();
        assert!(out.contains("remote vpn.example.com 9443 tcp-client"));
        assert!(out.contains("remote vpn.example.com 443 tcp-client"));
    }

    #[test]
    fn prepare_skips_fallback_when_tcp_present() {
        let profile =
            "client\nremote vpn.example.com 1194 udp\nremote vpn.example.com 9443 tcp-client\n";
        let out = prepare_openvpn_config(profile).unwrap();
        assert_eq!(out.matches("tcp-client").count(), 1);
    }

    #[test]
    fn rejects_empty_connect() {
        let t = WindowsOpenVpnBackend;
        let err = t
            .connect(&ConnectParams {
                protocol: "OPENVPN".into(),
                config: "  ".into(),
                endpoint: "x".into(),
                port: 1194,
            })
            .unwrap_err();
        // Missing exe OR empty — empty hits first after exe find; either is fine.
        // If OpenVPN is installed locally, EmptyConfig; else OpenVpnMissing after prepare.
        // prepare runs after exe find — so OpenVpnMissing if not installed, else EmptyConfig.
        match err {
            BackendError::OpenVpnMissing | BackendError::EmptyConfig => {}
            other => panic!("unexpected {other}"),
        }
    }
}
