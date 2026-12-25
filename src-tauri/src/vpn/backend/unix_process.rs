//! Unix (macOS + Linux) process helpers for live tunnels.
//!
//! WireGuard / OpenVPN / OpenConnect need CAP_NET_ADMIN (or macOS admin).
//! Elevation uses `pkexec` (Linux) or `osascript` administrator privileges (macOS)
//! — never interactive `sudo` from the GUI (would hang). V2Ray/Xray runs as a
//! user-local proxy and does not require elevation.

use super::{
    is_wireguard_config, BackendError, ConnectParams, TunnelSession, VpnBackend, XrayStatsApi,
};
use crate::vpn::engines;
use crate::vpn::xray_config::{
    prepare_xray_config_with_ports, supports_xray_stats_api, DEFAULT_HTTP_PORT, DEFAULT_SOCKS_PORT,
    DEFAULT_STATS_API_PORT,
};
use std::fs;
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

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
        wg_quick: engines::find_wireguard_exe().or_else(|| which("wg-quick")),
        openvpn: engines::find_openvpn_exe().or_else(|| which("openvpn")),
        openconnect: which("openconnect"),
        xray: engines::find_xray_exe().or_else(|| which("xray").or_else(|| which("v2ray"))),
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
    // Common Homebrew / local prefixes when PATH is thin (GUI apps).
    for prefix in [
        "/opt/homebrew/bin",
        "/opt/homebrew/sbin",
        "/usr/local/bin",
        "/usr/local/sbin",
        "/usr/sbin",
        "/usr/bin",
    ] {
        let candidate = Path::new(prefix).join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn effective_uid_is_root() -> bool {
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

#[cfg(target_os = "linux")]
fn pkexec_available() -> bool {
    which("pkexec").is_some()
}

/// Run a shell command that needs privileges. Returns stdout (trimmed).
/// Never uses interactive sudo.
pub(super) fn run_privileged_shell(script: &str) -> Result<String, BackendError> {
    if effective_uid_is_root() || allow_rootless_attempt() {
        let output = Command::new("sh")
            .args(["-c", script])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(|e| BackendError::message(e.to_string()))?;
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(BackendError::message(format!(
                "Privileged command failed: {}",
                err.trim()
            )));
        }
        return Ok(String::from_utf8_lossy(&output.stdout).trim().to_string());
    }

    #[cfg(target_os = "macos")]
    {
        // osascript prompts once for admin; escapes for AppleScript string literal.
        let escaped = script
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', " ");
        let apple = format!(
            "do shell script \"{escaped}\" with administrator privileges"
        );
        let output = Command::new("osascript")
            .args(["-e", &apple])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(|e| BackendError::message(format!("Could not elevate via osascript: {e}")))?;
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(BackendError::message(format!(
                "AndVPN needs administrator approval once to configure the tunnel. {}",
                err.trim()
            )));
        }
        return Ok(String::from_utf8_lossy(&output.stdout).trim().to_string());
    }

    #[cfg(target_os = "linux")]
    {
        if pkexec_available() {
            let output = Command::new("pkexec")
                .args(["sh", "-c", script])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .output()
                .map_err(|e| BackendError::message(format!("Could not elevate via pkexec: {e}")))?;
            if !output.status.success() {
                let err = String::from_utf8_lossy(&output.stderr);
                return Err(BackendError::message(format!(
                    "AndVPN needs administrator approval once (polkit/pkexec) to configure the tunnel. {}",
                    err.trim()
                )));
            }
            return Ok(String::from_utf8_lossy(&output.stdout).trim().to_string());
        }
        return Err(BackendError::message(
            "Tunnel setup needs CAP_NET_ADMIN. Install polkit (`pkexec`), re-run AndVPN as root, \
             or set ANDVPN_ALLOW_ROOTLESS=1 for a best-effort non-elevated attempt. \
             Refusing interactive sudo (would hang the GUI).",
        ));
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = script;
        Err(BackendError::message("Privileged Unix helper is unavailable on this OS."))
    }
}

pub(super) fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\"'\"'"))
}

pub(super) fn session_dir() -> Result<PathBuf, BackendError> {
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("TMPDIR").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    let dir = base.join("andvpn");
    fs::create_dir_all(&dir).map_err(|e| BackendError::message(e.to_string()))?;
    Ok(dir)
}

pub(super) fn unique_id() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
        .to_string()
}

/// A new file only its owner can read, for profiles that hold secrets.
pub(super) fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?
        .write_all(text.as_bytes())
}

fn kill_pid(pid: u32) {
    let _ = Command::new("kill")
        .args(["-TERM", &pid.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

// ── WireGuard (wg-quick) ─────────────────────────────────────────────

pub struct UnixWireGuardBackend;

impl VpnBackend for UnixWireGuardBackend {
    fn connect(&self, params: &ConnectParams) -> Result<TunnelSession, BackendError> {
        // Prefer bundled / app-data WireGuard tools (release CI ships them). Never
        // require a separate brew/apt wireguard-tools install for end users.
        let exe = engines::ensure_wireguard().map_err(|e| {
            BackendError::message(format!("{e} ({})", BackendError::WireGuardMissing))
        })?;
        let trimmed = params.config.trim();
        if trimmed.is_empty() {
            return Err(BackendError::EmptyConfig);
        }
        if !is_wireguard_config(trimmed) {
            return Err(BackendError::InvalidWireGuardConfig);
        }

        let dir = session_dir()?;
        let id = unique_id();
        let name = format!("andvpn{}", &id[id.len().saturating_sub(8)..]);
        let path = dir.join(format!("{name}.conf"));
        fs::write(&path, trimmed).map_err(|e| BackendError::message(e.to_string()))?;

        // Ensure bundled `wg` is on PATH for wg-quick (sibling of wg-quick).
        let path_prefix = exe
            .parent()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let script = if path_prefix.is_empty() {
            format!(
                "{} up {}",
                shell_quote(&exe.display().to_string()),
                shell_quote(&path.display().to_string())
            )
        } else {
            format!(
                "PATH={}:\"$PATH\" {} up {}",
                shell_quote(&path_prefix),
                shell_quote(&exe.display().to_string()),
                shell_quote(&path.display().to_string())
            )
        };
        if let Err(e) = run_privileged_shell(&script) {
            let _ = fs::remove_file(&path);
            return Err(e);
        }
        Ok(TunnelSession {
            protocol: "WIREGUARD".into(),
            tunnel_name: Some(name),
            config_path: Some(path.display().to_string()),
            log_path: None,
            process_id: None,
            xray_stats_api: None,
            message: format!("wg-quick up via {}", exe.display()),
            live: true,
        })
    }

    fn disconnect(&self, session: &TunnelSession) -> Result<(), BackendError> {
        let exe = engines::ensure_wireguard().map_err(|e| {
            BackendError::message(format!("{e} ({})", BackendError::WireGuardMissing))
        })?;
        let path = session
            .config_path
            .as_deref()
            .ok_or_else(|| BackendError::message("No wg-quick config path in session."))?;
        let path_prefix = exe
            .parent()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let script = if path_prefix.is_empty() {
            format!(
                "{} down {}",
                shell_quote(&exe.display().to_string()),
                shell_quote(path)
            )
        } else {
            format!(
                "PATH={}:\"$PATH\" {} down {}",
                shell_quote(&path_prefix),
                shell_quote(&exe.display().to_string()),
                shell_quote(path)
            )
        };
        let result = run_privileged_shell(&script);
        let _ = fs::remove_file(path);
        result.map(|_| ())
    }
}

// ── OpenVPN ──────────────────────────────────────────────────────────

pub struct UnixOpenVpnBackend;

impl VpnBackend for UnixOpenVpnBackend {
    fn connect(&self, params: &ConnectParams) -> Result<TunnelSession, BackendError> {
        // Prefer bundled / app-data OpenVPN (release CI ships it). Never require a
        // separate Homebrew/apt OpenVPN install for end users.
        let exe = engines::ensure_openvpn().map_err(|e| {
            BackendError::message(format!(
                "{e} ({})",
                BackendError::OpenVpnMissing
            ))
        })?;
        ensure_unix_executable(&exe);
        if params.config.trim().is_empty() {
            return Err(BackendError::EmptyConfig);
        }

        let dir = session_dir()?;
        let id = unique_id();
        let config_path = dir.join(format!("andvpn-{id}.ovpn"));
        let log_path = dir.join(format!("andvpn-{id}.log"));
        let pid_path = dir.join(format!("andvpn-{id}.pid"));
        fs::write(&config_path, params.config.trim())
            .map_err(|e| BackendError::message(e.to_string()))?;

        // Run from the OpenVPN directory so @executable_path/lib dylibs resolve
        // (Homebrew-relocated bundle via dylibbundler). --mute 0 keeps readiness
        // markers visible even when the profile sets mute.
        let ovpn_dir = exe
            .parent()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| ".".into());
        let script = format!(
            "cd {dir} && chmod +x {bin} 2>/dev/null || true; \
             {bin} --config {cfg} --log {log} --writepid {pid} --verb 3 --mute 0 \
             --script-security 2 --daemon andvpn-ovpn; \
             sleep 0.4; cat {pid}",
            dir = shell_quote(&ovpn_dir),
            bin = shell_quote(&exe.display().to_string()),
            cfg = shell_quote(&config_path.display().to_string()),
            log = shell_quote(&log_path.display().to_string()),
            pid = shell_quote(&pid_path.display().to_string()),
        );
        let pid_raw = run_privileged_shell(&script).map_err(|e| {
            persist_openvpn_failure(&log_path, &config_path);
            let _ = fs::remove_file(&config_path);
            e
        })?;
        let pid: u32 = pid_raw
            .lines()
            .rev()
            .find_map(|l| l.trim().parse().ok())
            .ok_or_else(|| {
                persist_openvpn_failure(&log_path, &config_path);
                let _ = fs::remove_file(&config_path);
                BackendError::message(format!(
                    "OpenVPN started but PID was not captured. Log: {}",
                    log_path.display()
                ))
            })?;

        let deadline = Instant::now() + Duration::from_secs(45);
        while Instant::now() < deadline {
            let log = fs::read_to_string(&log_path).unwrap_or_default();
            let lower = log.to_ascii_lowercase();
            // Only this line means traffic can flow.
            let ready = lower.contains("initialization sequence completed");
            if ready {
                let tun = parse_openvpn_tun_name(&log)
                    .unwrap_or_else(|| format!("andvpn-ovpn-{id}"));
                return Ok(TunnelSession {
                    protocol: "OPENVPN".into(),
                    tunnel_name: Some(tun),
                    config_path: Some(config_path.display().to_string()),
                    log_path: Some(log_path.display().to_string()),
                    process_id: Some(pid),
                    xray_stats_api: None,
                    message: "OpenVPN tunnel connected.".into(),
                    live: true,
                });
            }
            if lower.contains("exiting due to fatal error")
                || lower.contains("auth_failed")
                || lower.contains("cannot allocate tun")
                || lower.contains("exiting")
                    && lower.contains("error")
            {
                kill_pid(pid);
                persist_openvpn_failure(&log_path, &config_path);
                let detail = summarize_openvpn_failure(&log);
                let _ = fs::remove_file(&config_path);
                return Err(BackendError::message(detail));
            }
            thread::sleep(Duration::from_millis(250));
        }

        // Still not up. Saying "connected" here showed a working VPN while
        // traffic was going out unprotected. Stop it and say so.
        let log = fs::read_to_string(&log_path).unwrap_or_default();
        let _ = run_privileged_shell(&format!("kill -TERM {pid} 2>/dev/null || true"));
        persist_openvpn_failure(&log_path, &config_path);
        let _ = fs::remove_file(&config_path);
        Err(BackendError::message(summarize_openvpn_timeout(&log)))
    }

    fn disconnect(&self, session: &TunnelSession) -> Result<(), BackendError> {
        if let Some(pid) = session.process_id {
            let script = format!("kill -TERM {pid} 2>/dev/null || true");
            let _ = run_privileged_shell(&script);
            kill_pid(pid);
        }
        if let Some(path) = session.config_path.as_deref() {
            let _ = fs::remove_file(path);
        }
        Ok(())
    }
}

fn ensure_unix_executable(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = fs::metadata(path) {
            let mut perms = meta.permissions();
            if perms.mode() & 0o111 == 0 {
                perms.set_mode(perms.mode() | 0o755);
                let _ = fs::set_permissions(path, perms);
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

/// Pull `utunN` / `tunN` from OpenVPN log so Darwin traffic polling can match the NIC.
fn parse_openvpn_tun_name(log: &str) -> Option<String> {
    for line in log.lines() {
        let lower = line.to_ascii_lowercase();
        for marker in ["utun", "tun", "tap"] {
            if let Some(idx) = lower.find(marker) {
                let rest = &lower[idx..];
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric())
                    .collect();
                if name.starts_with("utun")
                    || ((name.starts_with("tun") || name.starts_with("tap"))
                        && name.chars().any(|c| c.is_ascii_digit()))
                {
                    return Some(name);
                }
            }
        }
    }
    None
}

fn summarize_openvpn_timeout(log: &str) -> String {
    let lower = log.to_ascii_lowercase();
    if lower.contains("tls: initial packet from") {
        "OpenVPN reached the server but could not finish signing in. Try again, or use V2Ray."
            .into()
    } else {
        "OpenVPN got no answer from the server. This network may block it; use V2Ray.".into()
    }
}

fn summarize_openvpn_failure(log: &str) -> String {
    let lower = log.to_ascii_lowercase();
    if lower.contains("auth_failed") {
        return "OpenVPN authentication failed. Check username/password in the profile.".into();
    }
    if lower.contains("cannot allocate tun") || lower.contains("cannot open tun") {
        return "OpenVPN could not open a TUN device. Approve the administrator prompt and retry."
            .into();
    }
    if lower.contains("no route to host") || lower.contains("network is unreachable") {
        return "OpenVPN could not reach the server. Prefer V2Ray if your profile includes it.".into();
    }
    if lower.contains("connection refused") || lower.contains("connection timed out") {
        return "OpenVPN timed out reaching the server. Prefer V2Ray if your profile includes it."
            .into();
    }
    let tail: String = log
        .lines()
        .rev()
        .take(6)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join(" | ");
    if tail.trim().is_empty() {
        "OpenVPN failed to start. See AndVPN OpenVPN last-failure.log.".into()
    } else {
        format!("OpenVPN failed: {tail}")
    }
}

fn persist_openvpn_failure(log_path: &Path, config_path: &Path) {
    let base = engines::app_data_dir().unwrap_or_else(|| {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
            .join("Library/Application Support/com.ekddigital.andvpn.desktop")
    });
    let dir = base.join("OpenVPN");
    let _ = fs::create_dir_all(&dir);
    if log_path.is_file() {
        let _ = fs::copy(log_path, dir.join("last-failure.log"));
    }
    if config_path.is_file() {
        let _ = fs::copy(config_path, dir.join("last-failure.ovpn"));
    }
}

// ── OpenConnect ──────────────────────────────────────────────────────

pub struct UnixOpenConnectBackend;

impl VpnBackend for UnixOpenConnectBackend {
    fn connect(&self, params: &ConnectParams) -> Result<TunnelSession, BackendError> {
        let exe = detect_engines().openconnect.ok_or_else(|| {
            BackendError::message(format!("{}", BackendError::OpenConnectMissing))
        })?;
        if params.config.trim().is_empty() {
            return Err(BackendError::EmptyConfig);
        }
        let profile = parse_openconnect_profile(&params.config, &params.endpoint, params.port)?;
        if profile.server.is_empty() {
            return Err(BackendError::message(
                "OpenConnect profile has no server= host.",
            ));
        }
        if profile.password.is_empty() {
            return Err(BackendError::message(
                "OpenConnect needs `password = …` for non-interactive connect.",
            ));
        }

        let target = if profile.port > 0 {
            format!("{}:{}", profile.server, profile.port)
        } else {
            profile.server.clone()
        };
        let dir = session_dir()?;
        let id = unique_id();
        let conf_path = dir.join(format!("andvpn-oc-{id}.conf"));
        let pid_path = dir.join(format!("andvpn-oc-{id}.pid"));
        let pass_path = dir.join(format!("andvpn-oc-{id}.pass"));
        fs::write(
            &conf_path,
            format!(
                "server = {}\nuser = {}\nprotocol = {}\n",
                profile.server, profile.user, profile.protocol
            ),
        )
        .map_err(|e| BackendError::message(e.to_string()))?;
        fs::write(&pass_path, format!("{}\n", profile.password))
            .map_err(|e| BackendError::message(e.to_string()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&pass_path, fs::Permissions::from_mode(0o600));
        }

        let mut args = format!(
            "{} --protocol={} --user={} --passwd-on-stdin --non-inter --background --pid-file={} {}",
            shell_quote(&exe.display().to_string()),
            shell_quote(&profile.protocol),
            shell_quote(&profile.user),
            shell_quote(&pid_path.display().to_string()),
            shell_quote(&target),
        );
        if let Some(ref g) = profile.authgroup {
            if !g.is_empty() {
                args.push_str(&format!(" --authgroup={}", shell_quote(g)));
            }
        }
        let script = format!(
            "cat {} | {}; sleep 0.3; cat {}",
            shell_quote(&pass_path.display().to_string()),
            args,
            shell_quote(&pid_path.display().to_string()),
        );
        let pid_raw = run_privileged_shell(&script).map_err(|e| {
            let _ = fs::remove_file(&pass_path);
            let _ = fs::remove_file(&conf_path);
            e
        })?;
        let _ = fs::remove_file(&pass_path);
        let pid: u32 = pid_raw
            .lines()
            .rev()
            .find_map(|l| l.trim().parse().ok())
            .unwrap_or(0);

        Ok(TunnelSession {
            protocol: "OPENCONNECT".into(),
            tunnel_name: Some(format!("andvpn-oc-{id}")),
            config_path: Some(conf_path.display().to_string()),
            log_path: None,
            process_id: if pid > 0 { Some(pid) } else { None },
            xray_stats_api: None,
            message: "OpenConnect tunnel process started.".into(),
            live: true,
        })
    }

    fn disconnect(&self, session: &TunnelSession) -> Result<(), BackendError> {
        if let Some(pid) = session.process_id {
            let script = format!("kill -TERM {pid} 2>/dev/null || true");
            let _ = run_privileged_shell(&script);
            kill_pid(pid);
        }
        if let Some(path) = session.config_path.as_deref() {
            let _ = fs::remove_file(path);
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
struct OcProfile {
    server: String,
    port: i32,
    user: String,
    password: String,
    protocol: String,
    authgroup: Option<String>,
}

fn parse_openconnect_profile(
    raw: &str,
    endpoint_fallback: &str,
    port_fallback: i32,
) -> Result<OcProfile, BackendError> {
    let normalized = if raw.contains('\n') {
        raw.to_string()
    } else {
        raw.replace("\\n", "\n")
    };
    let kv = |key: &str| -> Option<String> {
        for line in normalized.lines() {
            let t = line.trim();
            if t.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = t.split_once('=') {
                if k.trim().eq_ignore_ascii_case(key) {
                    let val = v.trim().trim_matches('"').to_string();
                    if !val.is_empty() {
                        return Some(val);
                    }
                }
            }
        }
        None
    };
    Ok(OcProfile {
        server: kv("server").unwrap_or_else(|| endpoint_fallback.to_string()),
        port: kv("port")
            .and_then(|p| p.parse().ok())
            .unwrap_or(port_fallback),
        user: kv("user").unwrap_or_default(),
        password: kv("password").unwrap_or_default(),
        protocol: kv("protocol").unwrap_or_else(|| "anyconnect".into()),
        authgroup: kv("authgroup"),
    })
}

// ── V2Ray / Xray (user-local proxy; shared config prep with Windows) ─

pub struct UnixV2RayBackend;

impl VpnBackend for UnixV2RayBackend {
    fn connect(&self, params: &ConnectParams) -> Result<TunnelSession, BackendError> {
        let exe = engines::ensure_xray()
            .or_else(|e| detect_engines().xray.ok_or(e))
            .map_err(|e| BackendError::message(format!("{e} ({})", BackendError::XrayMissing)))?;

        if params.config.trim().is_empty() {
            return Err(BackendError::EmptyConfig);
        }

        // prepare_* enables the stats API in JSON; wire the poller handle (Windows already does).
        let prepared = prepare_xray_config_with_ports(
            &params.config,
            &params.endpoint,
            params.port,
            DEFAULT_SOCKS_PORT,
            DEFAULT_HTTP_PORT,
        )?;
        let stats_port = if supports_xray_stats_api(&exe) {
            prepared.stats_api_port.or(Some(DEFAULT_STATS_API_PORT))
        } else {
            None
        };

        let dir = session_dir()?;
        let id = unique_id();
        let config_path = dir.join(format!("andvpn-xray-{id}.json"));
        let log_path = dir.join(format!("andvpn-xray-{id}.log"));
        fs::write(&config_path, &prepared.json)
            .map_err(|e| BackendError::message(e.to_string()))?;

        let log_file = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&log_path)
            .map_err(|e| BackendError::message(e.to_string()))?;
        let log_err = log_file.try_clone().map_err(|e| BackendError::message(e.to_string()))?;

        let mut child = Command::new(&exe)
            .args(["run", "-c", &config_path.display().to_string()])
            .current_dir(exe.parent().unwrap_or(dir.as_path()))
            .stdin(Stdio::null())
            .stdout(Stdio::from(log_file))
            .stderr(Stdio::from(log_err))
            .spawn()
            .map_err(|e| {
                let _ = fs::remove_file(&config_path);
                BackendError::message(format!("Could not start xray: {e}"))
            })?;
        let pid = child.id();

        let addr: SocketAddr = ([127, 0, 0, 1], prepared.http_port).into();
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut listening = false;
        while Instant::now() < deadline {
            if TcpStream::connect_timeout(&addr, Duration::from_millis(120)).is_ok() {
                listening = true;
                break;
            }
            // Process died?
            if let Ok(Some(status)) = child.try_wait() {
                let _ = fs::remove_file(&config_path);
                return Err(BackendError::message(format!(
                    "Xray exited early ({status}). See {}",
                    log_path.display()
                )));
            }
            thread::sleep(Duration::from_millis(100));
        }
        if !listening {
            let _ = child.kill();
            let _ = child.wait();
            let _ = fs::remove_file(&config_path);
            return Err(BackendError::message(format!(
                "Xray did not open the local HTTP proxy on 127.0.0.1:{}. See {}",
                prepared.http_port,
                log_path.display()
            )));
        }
        std::mem::forget(child);

        // Best-effort system proxy hints (non-fatal).
        let proxy_note = apply_system_proxy_best_effort(prepared.http_port);

        Ok(TunnelSession {
            protocol: "V2RAY".into(),
            tunnel_name: Some(format!("127.0.0.1:{}", prepared.http_port)),
            config_path: Some(config_path.display().to_string()),
            log_path: Some(log_path.display().to_string()),
            process_id: Some(pid),
            xray_stats_api: stats_port.map(|port| XrayStatsApi {
                executable: exe.clone(),
                port,
            }),
            message: format!(
                "Xray local proxy on 127.0.0.1:{} (SOCKS {}).{proxy_note}",
                prepared.http_port, prepared.socks_port
            ),
            live: true,
        })
    }

    fn disconnect(&self, session: &TunnelSession) -> Result<(), BackendError> {
        clear_system_proxy_best_effort();
        if let Some(pid) = session.process_id {
            kill_pid(pid);
        }
        if let Some(path) = session.config_path.as_deref() {
            let _ = fs::remove_file(path);
        }
        if let Some(path) = session.log_path.as_deref() {
            let _ = fs::remove_file(path);
        }
        Ok(())
    }
}

fn apply_system_proxy_best_effort(http_port: u16) -> String {
    #[cfg(target_os = "macos")]
    {
        // Prefer the primary service; fall back quietly.
        let services = Command::new("networksetup")
            .args(["-listallnetworkservices"])
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
            .unwrap_or_default();
        let service = services
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty() && !l.starts_with('*') && (*l == "Wi-Fi" || *l == "Ethernet"))
            .unwrap_or("Wi-Fi");
        let _ = Command::new("networksetup")
            .args([
                "-setwebproxy",
                service,
                "127.0.0.1",
                &http_port.to_string(),
            ])
            .status();
        let _ = Command::new("networksetup")
            .args([
                "-setsecurewebproxy",
                service,
                "127.0.0.1",
                &http_port.to_string(),
            ])
            .status();
        return format!(" System HTTP(S) proxy set on {service}.");
    }
    #[cfg(target_os = "linux")]
    {
        let _ = http_port;
        let _ = Command::new("gsettings")
            .args([
                "set",
                "org.gnome.system.proxy",
                "mode",
                "manual",
            ])
            .status();
        let _ = Command::new("gsettings")
            .args([
                "set",
                "org.gnome.system.proxy.http",
                "host",
                "127.0.0.1",
            ])
            .status();
        let _ = Command::new("gsettings")
            .args([
                "set",
                "org.gnome.system.proxy.http",
                "port",
                &http_port.to_string(),
            ])
            .status();
        return " GNOME proxy mode set when available.".into();
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = http_port;
        String::new()
    }
}

fn clear_system_proxy_best_effort() {
    #[cfg(target_os = "macos")]
    {
        let services = Command::new("networksetup")
            .args(["-listallnetworkservices"])
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
            .unwrap_or_default();
        let service = services
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty() && !l.starts_with('*') && (*l == "Wi-Fi" || *l == "Ethernet"))
            .unwrap_or("Wi-Fi");
        let _ = Command::new("networksetup")
            .args(["-setwebproxystate", service, "off"])
            .status();
        let _ = Command::new("networksetup")
            .args(["-setsecurewebproxystate", service, "off"])
            .status();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("gsettings")
            .args(["set", "org.gnome.system.proxy", "mode", "none"])
            .status();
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
    fn shell_quote_wraps() {
        assert_eq!(shell_quote("a b"), "'a b'");
        assert!(shell_quote("a'b").contains("\"'\""));
    }

    #[test]
    fn openconnect_empty_config() {
        let b = UnixOpenConnectBackend;
        let err = b
            .connect(&ConnectParams {
                protocol: "OPENCONNECT".into(),
                config: "".into(),
                endpoint: "x".into(),
                port: 443,
            })
            .unwrap_err();
        match err {
            BackendError::EmptyConfig | BackendError::Message(_) => {}
            other => panic!("unexpected {other}"),
        }
    }
}
