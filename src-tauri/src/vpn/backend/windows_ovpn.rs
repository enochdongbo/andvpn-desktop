//! Windows OpenVPN tunnel via **AndVPN Helper** + bundled/app-data engine.
//! Never elevates `openvpn.exe` directly (no OpenVPN-branded UAC).
//!
//! # Production path (all subscribers)
//! Prefer reachable public TCP `9443` when the probe succeeds (UDP is often filtered).
//! Otherwise: profile remotes in authored order, then TCP `9443` last-resort
//! (never nginx `:443`). A localhost TCP forward is used **only** when direct OpenVPN
//! TCP is unreachable — never exclusively when public `9443` works (flaky SSH forwards
//! can report Connected then black-hole traffic). Prefer `ovpn-dco`, fall back to
//! `--disable-dco` (TAP). Require a short post-ready stability window before Connected.
//! On networks that block OpenVPN entirely, use **V2Ray**.
//!
//! # Optional TCP-over-SSH (advanced)
//! Disabled by default. See `windows_ovpn_ssh` — requires explicit user config; never
//! auto-discovers personal SSH hosts or starts tunnels silently.

use super::windows_common::{
    elevated_taskkill, path_from_env, process_alive, quote_arg, start_elevated_pid_cancellable,
};
use super::windows_ovpn_ssh::{ensure_openvpn_ssh_forward, stop_owned_ssh_forward};
use super::{BackendError, ConnectParams, TunnelSession, VpnBackend};
use crate::vpn::cleanup::cleanup_owned_orphans;
use crate::vpn::engines;
use crate::vpn::helper::sanitize_user_error;
use std::fs;
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Profile remotes first, then optional TCP fallbacks; 60s surfaces unreachable errors cleanly.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(60);
/// Hold after the latest ready marker with no reset before claiming Connected.
const STABILITY_WINDOW: Duration = Duration::from_secs(8);
/// Soft-reset flaps after a ready marker → abort (avoids Connected + blackhole routes).
const MAX_POST_READY_FLAPS: u32 = 1;
const READY_MARKER: &str = "Initialization Sequence Completed";
/// Profile `mute 20` can suppress the ready marker; these are equally conclusive.
const READY_MARKERS_EXTRA: &[&str] = &[
    "test routes: ",
    "route addition via ipapi [adaptive] succeeded",
    "createipforwardentry succeeded",
    "initialization sequence completed",
];
/// Per-remote poll budget so UDP + TCP fallbacks fit inside CONNECT_TIMEOUT.
const REMOTE_CONNECT_TIMEOUT_SECS: u32 = 8;
/// Local SSH/TCP forwards used by some OpenVPN Connect profiles (e.g. 127.0.0.1:19443).
const LOCAL_TCP_FORWARD_PORTS: &[u16] = &[19443, 1194, 1195, 9443];
/// Probe budget for public OpenVPN TCP before deciding to use a local forward.
const DIRECT_TCP_PROBE_MS: u64 = 1200;
const OPENVPN_TCP_FALLBACK_PORT: u16 = 9443;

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

        // Optional SSH assist (off by default) or reuse an existing localhost forward.
        let ssh_note = ensure_openvpn_ssh_forward(&params.config, cancel)?;
        if cancel.load(Ordering::SeqCst) {
            stop_owned_ssh_forward();
            return Err(BackendError::Cancelled);
        }

        let profile = prepare_openvpn_config(&params.config)?;
        if cancel.load(Ordering::SeqCst) {
            stop_owned_ssh_forward();
            return Err(BackendError::Cancelled);
        }

        let dir = openvpn_session_dir()?;
        let cwd = exe
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        let overall_deadline = Instant::now() + CONNECT_TIMEOUT;

        // Prefer native DCO first (fast static interface setup, avoids TAP DHCP stalls),
        // and fall back automatically to `--disable-dco` (TAP) if DCO driver init fails.
        let result = match attempt_openvpn(&exe, &cwd, &dir, &profile, false, overall_deadline, cancel)
        {
            Err(AttemptError::DcoDriverFallback)
                if overall_deadline.saturating_duration_since(Instant::now())
                    >= Duration::from_secs(10)
                    && !cancel.load(Ordering::SeqCst) =>
            {
                match attempt_openvpn(&exe, &cwd, &dir, &profile, true, overall_deadline, cancel) {
                    Ok(session) => Ok(session),
                    Err(AttemptError::DcoDriverFallback) => Err(BackendError::message(
                        "AndVPN could not initialize a Windows OpenVPN tunnel adapter.",
                    )),
                    Err(AttemptError::Terminal(err)) => Err(err),
                }
            }
            Ok(session) => Ok(session),
            Err(AttemptError::DcoDriverFallback) => Err(BackendError::message(
                "AndVPN could not initialize a Windows OpenVPN tunnel adapter.",
            )),
            Err(AttemptError::Terminal(err)) => Err(err),
        };

        match result {
            Ok(mut session) => {
                if let Some(note) = ssh_note {
                    if !session.message.is_empty() {
                        session.message.push(' ');
                    }
                    session.message.push_str(&note);
                }
                Ok(session)
            }
            Err(err) => {
                stop_owned_ssh_forward();
                Err(err)
            }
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
        stop_owned_ssh_forward();
        cleanup_owned_orphans();
        Ok(())
    }
}

enum AttemptError {
    DcoDriverFallback,
    Terminal(BackendError),
}

fn attempt_openvpn(
    exe: &Path,
    cwd: &Path,
    dir: &Path,
    profile: &str,
    disable_dco: bool,
    deadline: Instant,
    cancel: &AtomicBool,
) -> Result<TunnelSession, AttemptError> {
    let session_id = unique_session_id();
    let config_path = dir.join(format!("andvpn-{session_id}.ovpn"));
    let log_path = dir.join(format!("andvpn-{session_id}.log"));

    fs::write(&config_path, profile)
        .map_err(|e| AttemptError::Terminal(BackendError::message(e.to_string())))?;
    // Touch log so share-mode readers never race a missing file.
    let _ = fs::write(&log_path, "");

    let dco_flag = if disable_dco { " --disable-dco" } else { "" };
    // --mute 0 overrides profile mute so readiness markers stay visible in the log.
    let args = format!(
        "--config {} --log {} --verb 3 --mute 0{dco_flag} --connect-timeout {REMOTE_CONNECT_TIMEOUT_SECS} --server-poll-timeout {REMOTE_CONNECT_TIMEOUT_SECS} --connect-retry 2 5 --script-security 1",
        quote_arg(&config_path.display().to_string()),
        quote_arg(&log_path.display().to_string())
    );

    let pid = match start_elevated_pid_cancellable(exe, &args, cwd, cancel) {
        Ok(pid) => pid,
        Err(err) => {
            cleanup_files(&config_path, &log_path);
            if cancel.load(Ordering::SeqCst) {
                return Err(AttemptError::Terminal(BackendError::Cancelled));
            }
            cleanup_owned_orphans();
            return Err(AttemptError::Terminal(BackendError::message(
                sanitize_user_error(&err),
            )));
        }
    };

    let mut ready_hold_since: Option<Instant> = None;
    let mut last_phase = TunnelPhase::Starting;
    let mut flaps_after_ready: u32 = 0;
    let mut ever_ready = false;

    loop {
        if cancel.load(Ordering::SeqCst) {
            let _ = elevated_taskkill(pid);
            cleanup_files(&config_path, &log_path);
            return Err(AttemptError::Terminal(BackendError::Cancelled));
        }

        if Instant::now() >= deadline {
            let _ = elevated_taskkill(pid);
            let log = read_log(&log_path);
            let detail = if ever_ready {
                unstable_tunnel_detail()
            } else {
                summarize_timeout(&log)
            };
            preserve_failure_artifacts(&config_path, &log_path, &log);
            cleanup_files(&config_path, &log_path);
            cleanup_owned_orphans();
            return Err(AttemptError::Terminal(BackendError::message(format!(
                "AndVPN did not establish a tunnel within {} seconds.{detail}",
                CONNECT_TIMEOUT.as_secs()
            ))));
        }

        if !process_alive(pid) {
            let log = read_log(&log_path);
            if !disable_dco && is_dco_driver_failure(&log) {
                cleanup_files(&config_path, &log_path);
                cleanup_owned_orphans();
                return Err(AttemptError::DcoDriverFallback);
            }
            let failure = startup_failure(&log)
                .unwrap_or_else(|| "AndVPN tunnel engine exited before connecting.".into());
            preserve_failure_artifacts(&config_path, &log_path, &log);
            cleanup_files(&config_path, &log_path);
            cleanup_owned_orphans();
            return Err(AttemptError::Terminal(BackendError::message(
                sanitize_user_error(&failure),
            )));
        }

        let log = read_log(&log_path);
        let phase = latest_tunnel_phase(&log);
        if matches!(phase, TunnelPhase::Ready) && matches!(last_phase, TunnelPhase::Ready) {
            // still ready — hold timer continues
        } else if matches!(phase, TunnelPhase::Ready) {
            ever_ready = true;
            ready_hold_since = Some(Instant::now());
        } else if matches!(phase, TunnelPhase::Restarting)
            && matches!(last_phase, TunnelPhase::Ready)
        {
            flaps_after_ready = flaps_after_ready.saturating_add(1);
            ready_hold_since = None;
            if flaps_after_ready > MAX_POST_READY_FLAPS {
                let _ = elevated_taskkill(pid);
                preserve_failure_artifacts(&config_path, &log_path, &log);
                cleanup_files(&config_path, &log_path);
                cleanup_owned_orphans();
                return Err(AttemptError::Terminal(BackendError::message(format!(
                    "AndVPN OpenVPN tunnel kept resetting after connect — not usable.{}",
                    unstable_tunnel_detail()
                ))));
            }
        } else if !matches!(phase, TunnelPhase::Ready) {
            ready_hold_since = None;
        }
        last_phase = phase;

        if let Some(since) = ready_hold_since {
            if since.elapsed() >= STABILITY_WINDOW {
                if cancel.load(Ordering::SeqCst) {
                    let _ = elevated_taskkill(pid);
                    cleanup_files(&config_path, &log_path);
                    return Err(AttemptError::Terminal(BackendError::Cancelled));
                }
                return Ok(TunnelSession {
                    protocol: "OPENVPN".into(),
                    tunnel_name: Some(format!("andvpn-ovpn-{session_id}")),
                    config_path: Some(config_path.display().to_string()),
                    log_path: Some(log_path.display().to_string()),
                    process_id: Some(pid),
                    xray_stats_api: None,
                    message: "Tunnel connected.".into(),
                    live: true,
                });
            }
        }

        if !disable_dco && is_dco_driver_failure(&log) {
            let _ = elevated_taskkill(pid);
            cleanup_files(&config_path, &log_path);
            cleanup_owned_orphans();
            return Err(AttemptError::DcoDriverFallback);
        }

        if let Some(failure) = startup_failure(&log) {
            let _ = elevated_taskkill(pid);
            preserve_failure_artifacts(&config_path, &log_path, &log);
            cleanup_files(&config_path, &log_path);
            cleanup_owned_orphans();
            return Err(AttemptError::Terminal(BackendError::message(
                sanitize_user_error(&failure),
            )));
        }

        thread::sleep(Duration::from_millis(200));
    }
}

/// Profile prep for all subscribers.
/// - If public OpenVPN TCP `9443` is reachable: prefer it ahead of blocked UDP remotes.
/// - Else if a localhost TCP forward is listening: use it exclusively (SSH assist path).
/// - Else: profile remotes first, then TCP `9443` last-resort.
/// Port 443 is nginx (V2Ray WSS), not OpenVPN — never inject it.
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
    if host.is_empty() || is_loopback_host(host) {
        return Ok(prepared);
    }

    let direct_tcp_ok = tcp_connect_ok(host, OPENVPN_TCP_FALLBACK_PORT, DIRECT_TCP_PROBE_MS);
    let local_forward = detect_local_tcp_forward();
    Ok(rewrite_remotes(&prepared, host, local_forward, direct_tcp_ok))
}

fn is_loopback_host(host: &str) -> bool {
    let h = host.trim().to_ascii_lowercase();
    h == "127.0.0.1" || h == "localhost" || h == "::1" || h == "[::1]"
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

/// Rewrite remotes: prefer reachable public TCP, else exclusive local forward, else profile+9443.
fn rewrite_remotes(
    profile: &str,
    host: &str,
    local_forward: Option<u16>,
    direct_tcp_ok: bool,
) -> String {
    let mut body = String::new();
    let mut kept_remotes: Vec<String> = Vec::new();

    for line in profile.lines() {
        let trimmed = line.split('#').next().unwrap_or("").trim();
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("remote ") {
            if !kept_remotes.iter().any(|r| r.eq_ignore_ascii_case(trimmed)) {
                kept_remotes.push(trimmed.to_string());
            }
            continue;
        }
        body.push_str(line);
        body.push('\n');
    }

    let mut out = body.trim_end().to_string();
    out.push('\n');

    // Local forward is an assist for blocked nets only. When public TCP works, using a
    // flaky SSH forward exclusively can mark Connected then black-hole all traffic.
    if !direct_tcp_ok {
        if let Some(port) = local_forward {
            out = force_proto_tcp(out);
            out.push_str(&format!(
                "\n# AndVPN: direct OpenVPN TCP unreachable; using local TCP forward\n\
                 remote 127.0.0.1 {port} tcp-client\n"
            ));
            return out;
        }
    }

    if direct_tcp_ok {
        // UDP remotes often waste the whole connect budget on filtered networks.
        out = force_proto_tcp(out);
        out.push_str(&format!(
            "\n# AndVPN: public OpenVPN TCP {OPENVPN_TCP_FALLBACK_PORT} reachable — prefer it first\n\
             remote {host} {OPENVPN_TCP_FALLBACK_PORT} tcp-client\n"
        ));
        out.push_str("# AndVPN: remaining profile remotes\n");
        for r in &kept_remotes {
            let lower = r.to_ascii_lowercase();
            if lower.contains(&format!(" {OPENVPN_TCP_FALLBACK_PORT} "))
                && (lower.contains("tcp") || ends_with_tcp_proto(&lower))
            {
                continue;
            }
            out.push_str(r);
            out.push('\n');
        }
        return out;
    }

    out.push_str("\n# AndVPN: profile remotes first (standalone client parity)\n");
    for r in &kept_remotes {
        out.push_str(r);
        out.push('\n');
    }

    let already_has_9443_tcp = kept_remotes.iter().any(|r| {
        let lower = r.to_ascii_lowercase();
        lower.contains(" 9443 ") && (lower.contains("tcp") || ends_with_tcp_proto(&lower))
    });
    if !already_has_9443_tcp {
        out.push_str(&format!(
            "\n# AndVPN: TCP 9443 last-resort fallback (never inject nginx :443)\n\
             remote {host} 9443 tcp-client\n"
        ));
    }

    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TunnelPhase {
    Starting,
    Ready,
    Restarting,
}

/// Walk the log chronologically; the last ready vs soft-reset wins.
fn latest_tunnel_phase(log: &str) -> TunnelPhase {
    let mut phase = TunnelPhase::Starting;
    for line in log.lines() {
        let lower = line.to_ascii_lowercase();
        if lower.contains("initialization sequence completed") {
            phase = TunnelPhase::Ready;
            continue;
        }
        // Soft reset after ready leaves redirect-gateway routes while the data channel is dead.
        if matches!(phase, TunnelPhase::Ready | TunnelPhase::Restarting)
            && (lower.contains("connection reset")
                || lower.contains("sigusr1")
                || lower.contains("process restarting"))
        {
            phase = TunnelPhase::Restarting;
        }
    }
    if matches!(phase, TunnelPhase::Starting) && openvpn_log_shows_ready(log) {
        // Mute-suppressed ready markers: do not claim Ready if the session already reset.
        let lower = log.to_ascii_lowercase();
        if lower.contains("connection reset")
            || lower.contains("sigusr1")
            || lower.contains("process restarting")
        {
            return TunnelPhase::Restarting;
        }
        return TunnelPhase::Ready;
    }
    phase
}

fn unstable_tunnel_detail() -> String {
    " OpenVPN briefly came up then kept resetting (routes can black-hole traffic). \
     Prefer V2Ray on this network. \
     Diagnostics: %LOCALAPPDATA%\\AndVPN\\OpenVPN\\last-failure.log"
        .into()
}

fn tcp_connect_ok(host: &str, port: u16, timeout_ms: u64) -> bool {
    let host = host.trim();
    if host.is_empty() || is_loopback_host(host) {
        return false;
    }
    let Ok(addrs) = (host, port).to_socket_addrs() else {
        return false;
    };
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    for addr in addrs {
        let remain = deadline.saturating_duration_since(Instant::now());
        if remain.is_zero() {
            break;
        }
        if TcpStream::connect_timeout(&addr, remain).is_ok() {
            return true;
        }
    }
    false
}

fn force_proto_tcp(profile: String) -> String {
    let mut out = String::with_capacity(profile.len() + 16);
    let mut replaced = false;
    for line in profile.lines() {
        let trimmed = line.split('#').next().unwrap_or("").trim();
        if trimmed.to_ascii_lowercase().starts_with("proto ") {
            if !replaced {
                out.push_str("proto tcp\n");
                replaced = true;
            }
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    if !replaced {
        out.push_str("proto tcp\n");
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

fn detect_local_tcp_forward() -> Option<u16> {
    use std::net::{SocketAddr, TcpStream};
    use std::time::Duration as StdDuration;

    for &port in LOCAL_TCP_FORWARD_PORTS {
        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        if TcpStream::connect_timeout(&addr, StdDuration::from_millis(200)).is_ok() {
            return Some(port);
        }
    }
    None
}

fn openvpn_log_shows_ready(log: &str) -> bool {
    let lower = log.to_ascii_lowercase();
    if lower.contains(&READY_MARKER.to_ascii_lowercase()) {
        return true;
    }
    // Mute-suppressed ready marker: require PUSH_REPLY plus a successful route/ifconfig step.
    let pushed = lower.contains("push_reply") || lower.contains("push: received control message");
    if !pushed {
        return false;
    }
    let route_ok = READY_MARKERS_EXTRA
        .iter()
        .any(|m| lower.contains(&m.to_ascii_lowercase()));
    let ifconfig_ok =
        lower.contains("ifconfig") && (lower.contains("netsh:") || lower.contains("do_ifconfig"));
    route_ok || ifconfig_ok
}

fn preserve_failure_artifacts(config_path: &Path, log_path: &Path, log: &str) {
    let Ok(dir) = openvpn_session_dir() else {
        return;
    };
    let stamp = unique_session_id();
    let _ = fs::write(dir.join("last-failure.log"), log);
    if let Ok(cfg) = fs::read(config_path) {
        let _ = fs::write(dir.join("last-failure.ovpn"), cfg);
    }
    // Keep a dated copy so rapid retries do not lose the previous capture.
    let _ = fs::write(dir.join(format!("failure-{stamp}.log")), log);
    if let Ok(cfg) = fs::read(config_path) {
        let _ = fs::write(dir.join(format!("failure-{stamp}.ovpn")), cfg);
    }
    let _ = log_path; // session log already copied above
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
    if lower.contains("auth_failed") {
        return " Authentication failed — re-import the device profile.".into();
    }
    // Diagnose adapter/route stalls when the server ACTUALLY responded with PUSH_REPLY.
    if lower.contains("push_reply")
        || lower.contains("options import:")
        || lower.contains("route addition failed")
        || lower.contains("open_tun")
    {
        return " Server responded, but Windows tunnel adapter or route setup timed out \
                (close any other active OpenVPN tunnel on the same subnet and retry)."
            .into();
    }

    let saw_udp_poll = lower.contains("udpv4 link remote") && lower.contains("server poll timeout");
    let saw_tcp_fail = lower.contains("tcp: connect to") && lower.contains("failed");
    let saw_tcp_dead_handshake = lower.contains("tcp connection established")
        && lower.contains("server poll timeout")
        && !lower.contains("push_reply");

    if saw_udp_poll && (saw_tcp_fail || saw_tcp_dead_handshake) {
        return " UDP and TCP OpenVPN remotes were unreachable from this network \
                (UDP often blocked; TCP 9443 may be filtered). Switch to V2Ray, \
                or (advanced) enable optional SSH assist in \
                %LOCALAPPDATA%\\AndVPN\\openvpn-ssh-fallback.json. \
                Diagnostics: %LOCALAPPDATA%\\AndVPN\\OpenVPN\\last-failure.log"
            .into();
    }
    if saw_udp_poll && !lower.contains("attempting to establish tcp") {
        return " OpenVPN UDP remotes timed out (UDP may be blocked). \
                TCP 9443 is tried automatically; if it also fails, switch to V2Ray. \
                Diagnostics: %LOCALAPPDATA%\\AndVPN\\OpenVPN\\last-failure.log"
            .into();
    }
    if lower.contains("tcp: connect to")
        || lower.contains("server poll timeout")
        || lower.contains("dco connect timeout")
        || lower.contains("dco-connect-timeout")
        || lower.contains("tls key negotiation failed")
        || lower.contains("connection reset")
        || lower.contains("preserving recently used remote address")
    {
        return " Could not reach the VPN server (network or protocol blocked). \
                Prefer V2Ray on filtered networks. \
                Diagnostics: %LOCALAPPDATA%\\AndVPN\\OpenVPN\\last-failure.log"
            .into();
    }
    let last = last_log_line(log);
    if last.is_empty() {
        String::new()
    } else {
        let clean = sanitize_engine_line(&last);
        format!(" Last engine message: {clean}")
    }
}

fn is_dco_driver_failure(log: &str) -> bool {
    let lower = log.to_ascii_lowercase();
    lower.contains("cannot open ovpn-dco")
        || lower.contains("failed to open ovpn-dco")
        || (lower.contains("ovpn-dco")
            && (lower.contains("exiting due to fatal error")
                || lower.contains("not found")
                || lower.contains("cannot load")))
}

fn sanitize_engine_line(line: &str) -> String {
    let trimmed = line.trim();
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
            "AndVPN rejected the profile credentials or client certificate (AUTH_FAILED).".into(),
        );
    }
    if lower.contains("options error:") {
        return Some(format!(
            "AndVPN rejected a profile option: {}",
            sanitize_engine_line(&last_log_line(log))
        ));
    }
    if lower.contains("dco connect timeout") || lower.contains("dco-connect-timeout") {
        // Soft: OpenVPN moves to next remote; only fail on overall timeout/exit.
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
    fn rewrite_profile_first_when_direct_tcp_closed() {
        let profile = "client\nproto udp\nremote vpn.example.com 1194 udp\n";
        let out = rewrite_remotes(profile, "vpn.example.com", None, false);
        let remotes: Vec<_> = out
            .lines()
            .map(str::trim)
            .filter(|l| l.to_ascii_lowercase().starts_with("remote "))
            .collect();
        assert_eq!(remotes[0], "remote vpn.example.com 1194 udp");
        assert!(
            remotes.iter().any(|r| r.contains("9443") && r.contains("tcp-client")),
            "expected TCP 9443 last-resort fallback, got: {remotes:?}"
        );
        assert!(!out.contains(" 443 "));
    }

    #[test]
    fn rewrite_prefers_public_tcp_when_direct_ok() {
        let profile = "client\nproto udp\nremote vpn.example.com 1194 udp\nremote vpn.example.com 9443 tcp-client\n";
        let out = rewrite_remotes(profile, "vpn.example.com", Some(19443), true);
        let remotes: Vec<_> = out
            .lines()
            .map(str::trim)
            .filter(|l| l.to_ascii_lowercase().starts_with("remote "))
            .collect();
        assert_eq!(remotes[0], "remote vpn.example.com 9443 tcp-client");
        assert!(remotes.iter().any(|r| r.contains("1194")));
        assert!(
            !remotes.iter().any(|r| r.contains("127.0.0.1")),
            "must not exclusive-bind local forward when public TCP works: {remotes:?}"
        );
        assert_eq!(
            remotes
                .iter()
                .filter(|r| r.contains("9443") && r.contains("tcp-client"))
                .count(),
            1
        );
    }

    #[test]
    fn rewrite_uses_local_forward_only_when_direct_blocked() {
        let profile = "client\nproto udp\nremote vpn.example.com 1194 udp\n";
        let out = rewrite_remotes(profile, "vpn.example.com", Some(19443), false);
        let remotes: Vec<_> = out
            .lines()
            .map(str::trim)
            .filter(|l| l.to_ascii_lowercase().starts_with("remote "))
            .collect();
        assert_eq!(remotes, vec!["remote 127.0.0.1 19443 tcp-client"]);
    }

    #[test]
    fn rewrite_keeps_explicit_443_if_profile_had_it() {
        let profile = "client\nremote vpn.example.com 443 tcp-client\n";
        let out = rewrite_remotes(profile, "vpn.example.com", None, false);
        assert!(out.contains("remote vpn.example.com 443 tcp-client"));
        assert!(out.contains("remote vpn.example.com 9443 tcp-client"));
        let remotes: Vec<_> = out
            .lines()
            .map(str::trim)
            .filter(|l| l.to_ascii_lowercase().starts_with("remote "))
            .collect();
        assert_eq!(remotes[0], "remote vpn.example.com 443 tcp-client");
    }

    #[test]
    fn prepare_preserves_localhost_ssh_tunnel_remote() {
        let profile = "client\nproto tcp\nremote 127.0.0.1 19443 tcp\n";
        let out = prepare_openvpn_config(profile).unwrap();
        assert!(out.contains("remote 127.0.0.1 19443 tcp"));
        assert!(!out.contains(" 9443 "));
    }

    #[test]
    fn rewrite_dedupes_existing_tcp_fallbacks() {
        let profile =
            "client\nremote vpn.example.com 1194 udp\nremote vpn.example.com 9443 tcp-client\n";
        let out = rewrite_remotes(profile, "vpn.example.com", None, false);
        assert_eq!(
            out.to_ascii_lowercase()
                .matches("remote vpn.example.com 9443 tcp-client")
                .count(),
            1
        );
        let remotes: Vec<_> = out
            .lines()
            .map(str::trim)
            .filter(|l| l.to_ascii_lowercase().starts_with("remote "))
            .collect();
        assert_eq!(remotes[0], "remote vpn.example.com 1194 udp");
    }

    #[test]
    fn latest_phase_ready_then_reset_is_restarting() {
        let log = "\
Initialization Sequence Completed\n\
Data Channel: cipher 'AES-256-GCM'\n\
Connection reset, restarting [-1]\n\
SIGUSR1[soft,connection-reset] received, process restarting\n";
        assert_eq!(latest_tunnel_phase(log), TunnelPhase::Restarting);
    }

    #[test]
    fn latest_phase_reset_then_ready_is_ready() {
        let log = "\
Initialization Sequence Completed\n\
Connection reset, restarting [-1]\n\
Initialization Sequence Completed\n";
        assert_eq!(latest_tunnel_phase(log), TunnelPhase::Ready);
    }

    #[test]
    fn unstable_detail_suggests_v2ray() {
        let msg = unstable_tunnel_detail();
        assert!(msg.to_ascii_lowercase().contains("v2ray"));
        assert!(msg.to_ascii_lowercase().contains("reset"));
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
    fn summarize_reports_adapter_stall_when_push_reply_arrived() {
        let log = "\
2026-12-04 04:51:59 TCP/UDP: Preserving recently used remote address: [AF_INET]127.0.0.1:19443\n\
2026-12-04 04:52:04 PUSH: Received control message: 'PUSH_REPLY,route-gateway 10.8.130.1'\n\
2026-12-04 04:52:04 OPTIONS IMPORT: timers and/or timeouts modified\n";
        let msg = summarize_timeout(log);
        assert!(msg.contains("Server responded"));
        assert!(!msg.contains("Could not reach"));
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
