//! Windows OpenVPN tunnel via **AndVPN Helper** + bundled/app-data engine.
//! Never elevates `openvpn.exe` directly (no OpenVPN-branded UAC).

use super::windows_common::{
    elevated_taskkill, path_from_env, process_alive, quote_arg, start_elevated_pid_cancellable,
};
use super::{BackendError, ConnectParams, TunnelSession, VpnBackend};
use crate::vpn::cleanup::cleanup_owned_orphans;
use crate::vpn::engines;
use crate::vpn::helper::sanitize_user_error;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// 4 remotes × 12s + restart pauses ≈ 50s for a full pass; 60s surfaces unreachable errors cleanly.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(60);
const READY_MARKER: &str = "Initialization Sequence Completed";
/// Fail over remotes (UDP → TCP) inside the overall 60s budget.
const REMOTE_CONNECT_TIMEOUT_SECS: u32 = 12;

#[derive(Default)]
pub struct WindowsOpenVpnBackend;

impl VpnBackend for WindowsOpenVpnBackend {
    fn connect(&self, params: &ConnectParams) -> Result<TunnelSession, BackendError> {
        let cancel = AtomicBool::new(false);
        self.connect_cancellable(params, &cancel)
    }

    fn connect_cancellable(
        &self,
        params: &ConnectParams,
        cancel: &AtomicBool,
    ) -> Result<TunnelSession, BackendError> {
        if cancel.load(Ordering::SeqCst) {
            return Err(BackendError::Cancelled);
        }
        let exe = engines::ensure_openvpn().map_err(|e| {
            BackendError::message(format!("{e} ({})", BackendError::OpenVpnMissing))
        })?;
        let profile = prepare_openvpn_config(&params.config)?;
        if cancel.load(Ordering::SeqCst) {
            return Err(BackendError::Cancelled);
        }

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
        // Prefer TAP over ovpn-dco when DCO stalls ("dco connect timeout").
        // Short per-remote connect timeout so TCP 9443 is reached inside 60s.
        let args = format!(
            "--config {} --log {} --verb 3 --disable-dco --connect-timeout {REMOTE_CONNECT_TIMEOUT_SECS} --server-poll-timeout {REMOTE_CONNECT_TIMEOUT_SECS}",
            quote_arg(&config_path.display().to_string()),
            quote_arg(&log_path.display().to_string())
        );

        let pid = match start_elevated_pid_cancellable(&exe, &args, &cwd, cancel) {
            Ok(pid) => pid,
            Err(err) => {
                cleanup_files(&config_path, &log_path);
                if cancel.load(Ordering::SeqCst) {
                    return Err(BackendError::Cancelled);
                }
                cleanup_owned_orphans();
                return Err(BackendError::message(sanitize_user_error(&err)));
            }
        };

        let deadline = Instant::now() + CONNECT_TIMEOUT;
        loop {
            if cancel.load(Ordering::SeqCst) {
                let _ = elevated_taskkill(pid);
                cleanup_files(&config_path, &log_path);
                return Err(BackendError::Cancelled);
            }

            if Instant::now() >= deadline {
                let _ = elevated_taskkill(pid);
                let log = read_log(&log_path);
                let detail = summarize_timeout(&log);
                cleanup_files(&config_path, &log_path);
                cleanup_owned_orphans();
                return Err(BackendError::message(format!(
                    "AndVPN did not establish a tunnel within {} seconds.{detail}",
                    CONNECT_TIMEOUT.as_secs()
                )));
            }

            if !process_alive(pid) {
                let log = read_log(&log_path);
                let failure = startup_failure(&log)
                    .unwrap_or_else(|| "AndVPN tunnel engine exited before connecting.".into());
                cleanup_files(&config_path, &log_path);
                cleanup_owned_orphans();
                return Err(BackendError::message(sanitize_user_error(&failure)));
            }

            let log = read_log(&log_path);
            if log
                .to_ascii_lowercase()
                .contains(&READY_MARKER.to_ascii_lowercase())
            {
                if cancel.load(Ordering::SeqCst) {
                    let _ = elevated_taskkill(pid);
                    cleanup_files(&config_path, &log_path);
                    return Err(BackendError::Cancelled);
                }
                return Ok(TunnelSession {
                    protocol: "OPENVPN".into(),
                    tunnel_name: Some(format!("andvpn-ovpn-{session_id}")),
                    config_path: Some(config_path.display().to_string()),
                    log_path: Some(log_path.display().to_string()),
                    process_id: Some(pid),
                    message: "Tunnel connected.".into(),
                    live: true,
                });
            }
            if let Some(failure) = startup_failure(&log) {
                let _ = elevated_taskkill(pid);
                cleanup_files(&config_path, &log_path);
                cleanup_owned_orphans();
                return Err(BackendError::message(sanitize_user_error(&failure)));
            }

            thread::sleep(Duration::from_millis(200));
        }
    }

    fn disconnect(&self, session: &TunnelSession) -> Result<(), BackendError> {
        if let Some(pid) = session.process_id {
            if process_alive(pid) {
                elevated_taskkill(pid).map_err(|e| {
                    BackendError::message(sanitize_user_error(&format!(
                        "Could not stop the AndVPN tunnel: {e}"
                    )))
                })?;
            }
        }
        if let Some(path) = session.config_path.as_deref() {
            let _ = fs::remove_file(path);
        }
        if let Some(path) = session.log_path.as_deref() {
            let _ = fs::remove_file(path);
        }
        cleanup_owned_orphans();
        Ok(())
    }
}

/// Android/Windows-aligned profile prep: validate remotes, prefer TCP 9443.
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

    let host = remotes[0].host.trim();
    if host.is_empty() {
        return Ok(prepared);
    }

    Ok(rewrite_remotes_tcp_first(&prepared, host))
}

#[derive(Clone, Debug)]
struct RemoteLine {
    host: String,
}

fn collect_remotes(profile: &str) -> Vec<RemoteLine> {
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
                out.push(RemoteLine {
                    host: host.to_string(),
                });
            }
        }
    }
    out
}

/// Strip existing `remote` lines and prepend TCP 9443, then original remotes, then 443 TCP.
/// OpenVPN tries remotes in order; TCP-first avoids 90s stuck on blocked UDP.
fn rewrite_remotes_tcp_first(profile: &str, host: &str) -> String {
    let mut body = String::new();
    let mut kept_remotes: Vec<String> = Vec::new();

    for line in profile.lines() {
        let trimmed = line.split('#').next().unwrap_or("").trim();
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("remote ") {
            // Keep non-duplicate original remotes (will be appended after TCP 9443).
            if !kept_remotes.iter().any(|r| r.eq_ignore_ascii_case(trimmed)) {
                kept_remotes.push(trimmed.to_string());
            }
            continue;
        }
        body.push_str(line);
        body.push('\n');
    }

    let mut out = body.trim_end().to_string();
    out.push_str("\n\n# AndVPN: TCP 9443 first (UDP often blocked); then profile remotes; then 443 TCP\n");
    out.push_str(&format!("remote {host} 9443 tcp-client\n"));

    for r in kept_remotes {
        let lower = r.to_ascii_lowercase();
        // Skip duplicates of the TCP 9443 / 443 lines we manage.
        if lower.contains(" 9443 ") && (lower.contains("tcp") || ends_with_tcp_proto(&lower)) {
            continue;
        }
        if lower.contains(" 443 ") && (lower.contains("tcp") || ends_with_tcp_proto(&lower)) {
            continue;
        }
        out.push_str(&r);
        out.push('\n');
    }

    if !has_exact_remote(&out, host, 443, true) {
        out.push_str(&format!("remote {host} 443 tcp-client\n"));
    }
    out
}

fn ends_with_tcp_proto(lower_remote_line: &str) -> bool {
    lower_remote_line
        .split_whitespace()
        .last()
        .map(|p| p == "tcp" || p == "tcp-client")
        .unwrap_or(false)
}

fn has_exact_remote(profile: &str, host: &str, port: u16, tcp: bool) -> bool {
    let host_l = host.to_ascii_lowercase();
    for line in profile.lines() {
        let trimmed = line.split('#').next().unwrap_or("").trim().to_ascii_lowercase();
        if !trimmed.starts_with("remote ") {
            continue;
        }
        let parts: Vec<_> = trimmed.split_whitespace().collect();
        if parts.len() < 3 {
            continue;
        }
        if parts[1] != host_l {
            continue;
        }
        if parts[2] != port.to_string() {
            continue;
        }
        if !tcp {
            return true;
        }
        if parts.len() >= 4 {
            let proto = parts[3];
            if proto == "tcp" || proto == "tcp-client" {
                return true;
            }
        }
    }
    false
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

fn summarize_timeout(log: &str) -> String {
    let lower = log.to_ascii_lowercase();
    if lower.contains("dco connect timeout") || lower.contains("dco-connect-timeout") {
        return " The tunnel adapter timed out (DCO). AndVPN will prefer TAP on retry."
            .into();
    }
    if lower.contains("auth_failed") {
        return " Authentication failed — re-import the device profile.".into();
    }
    if lower.contains("preserving recently used remote address") {
        return " Could not reach the VPN server (network or protocol blocked). Try again or use another protocol."
            .into();
    }
    let last = last_log_line(log);
    if last.is_empty() {
        String::new()
    } else {
        // Keep one short line; strip noisy timestamps/prefixes when possible.
        let clean = sanitize_engine_line(&last);
        format!(" Last engine message: {clean}")
    }
}

fn sanitize_engine_line(line: &str) -> String {
    let trimmed = line.trim();
    // Drop leading "YYYY-MM-DD HH:MM:SS " if present.
    let rest = if trimmed.len() > 20
        && trimmed.as_bytes().get(4) == Some(&b'-')
        && trimmed.as_bytes().get(10) == Some(&b' ')
    {
        trimmed[19..].trim()
    } else {
        trimmed
    };
    rest.chars().take(160).collect()
}

fn startup_failure(log: &str) -> Option<String> {
    let lower = log.to_ascii_lowercase();
    if lower.contains("auth_failed") {
        return Some(
            "AndVPN rejected the profile credentials or client certificate (AUTH_FAILED)."
                .into(),
        );
    }
    if lower.contains("options error:") {
        return Some(format!(
            "AndVPN rejected a profile option: {}",
            sanitize_engine_line(&last_log_line(log))
        ));
    }
    if lower.contains("dco connect timeout") || lower.contains("dco-connect-timeout") {
        // Soft: OpenVPN may retry with next remote / TAP; only fail if process exits.
        return None;
    }
    if lower.contains("exiting due to fatal error")
        || lower.contains("cannot load")
        || lower.contains("all tap-windows adapters")
    {
        return Some(format!(
            "AndVPN could not initialize the tunnel: {}",
            sanitize_engine_line(&last_log_line(log))
        ));
    }
    None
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
    fn prepare_puts_tcp_9443_first() {
        let profile = "client\nproto udp\nremote vpn.example.com 1194 udp\n";
        let out = prepare_openvpn_config(profile).unwrap();
        let first_remote = out
            .lines()
            .map(str::trim)
            .find(|l| l.to_ascii_lowercase().starts_with("remote "))
            .unwrap();
        assert!(
            first_remote.contains("9443") && first_remote.contains("tcp-client"),
            "expected TCP 9443 first, got: {first_remote}"
        );
        assert!(out.contains("remote vpn.example.com 1194 udp"));
        assert!(out.contains("remote vpn.example.com 443 tcp-client"));
    }

    #[test]
    fn prepare_dedupes_existing_tcp_fallbacks() {
        let profile =
            "client\nremote vpn.example.com 1194 udp\nremote vpn.example.com 9443 tcp-client\n";
        let out = prepare_openvpn_config(profile).unwrap();
        assert_eq!(
            out.to_ascii_lowercase()
                .matches("remote vpn.example.com 9443 tcp-client")
                .count(),
            1
        );
    }

    #[test]
    fn summarize_preserves_clean_timeout() {
        let msg = summarize_timeout(
            "2026-12-04 03:05:33 TCP/UDP: Preserving recently used remote address: [AF_INET]1.2.3.4:9443",
        );
        assert!(msg.contains("Could not reach"));
        assert!(!msg.contains("Preserving recently"));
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
        match err {
            BackendError::OpenVpnMissing | BackendError::EmptyConfig => {}
            other => panic!("unexpected {other}"),
        }
    }
}
