//! Optional OpenVPN **TCP-over-SSH** assist (advanced / power-user).
//!
//! # Security model (product defaults)
//! - **Default: off.** Subscribers connect with profile remotes + TCP `9443` only.
//! - **No hardcoded** hosts, keys, passwords, or personal jump aliases in the binary.
//! - **No silent SSH.** AndVPN never starts `ssh` unless the user explicitly enables
//!   assist and sets `sshHost` in `%LOCALAPPDATA%\AndVPN\openvpn-ssh-fallback.json`
//!   (or matching `ANDVPN_OPENVPN_SSH_*` env vars).
//! - **Localhost bind only** (`-L <port>:127.0.0.1:<remotePort>`).
//! - **Detect-only** for an already-listening forward (user started Desktop strip /
//!   their own tunnel) — that does not spawn SSH or touch keys.
//! - Host strings are validated; args are passed as discrete `ssh.exe` argv (no shell).
//!
//! On networks that block OpenVPN UDP **and** direct TCP, the supported product
//! path for general users is **V2Ray**. SSH assist is an optional escape hatch.

use super::windows_common::{path_from_env, process_alive, run_elevated_wait};
use super::BackendError;
use crate::vpn::win_process::silent_command;
use serde::{Deserialize, Serialize};
use std::fs;
use std::net::{TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

const DEFAULT_LOCAL_PORT: u16 = 19443;
const DEFAULT_REMOTE_PORT: u16 = 9443;
const DIRECT_PROBE_MS: u64 = 1200;
const TUNNEL_WAIT_SECS: u64 = 20;

static OWNED_SSH: Mutex<Option<OwnedSshTunnel>> = Mutex::new(None);

#[derive(Debug)]
struct OwnedSshTunnel {
    pid: u32,
    child: Child,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SshFallbackConfig {
    /// Must be explicitly `true` — defaults to false (secure product default).
    #[serde(default)]
    pub enabled: bool,
    /// User-chosen SSH config Host alias or hostname. Required when enabled.
    #[serde(default)]
    pub ssh_host: String,
    #[serde(default = "default_local_port")]
    pub local_port: u16,
    #[serde(default = "default_remote_port")]
    pub remote_port: u16,
    /// Optional /32 host-route target so redirect-gateway does not black-hole SSH.
    #[serde(default)]
    pub vps_ip: Option<String>,
}

fn default_local_port() -> u16 {
    DEFAULT_LOCAL_PORT
}
fn default_remote_port() -> u16 {
    DEFAULT_REMOTE_PORT
}

impl Default for SshFallbackConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            ssh_host: String::new(),
            local_port: DEFAULT_LOCAL_PORT,
            remote_port: DEFAULT_REMOTE_PORT,
            vps_ip: None,
        }
    }
}

/// Prefer an already-open localhost forward; only spawn SSH when the user opted in.
/// Returns a short UI note when a local forward will be used.
pub fn ensure_openvpn_ssh_forward(
    config: &str,
    cancel: &AtomicBool,
) -> Result<Option<String>, BackendError> {
    let remote_host = match primary_remote_host(config) {
        Some(host) if !is_loopback_host(&host) => host,
        // Loopback / missing remote: prepare_openvpn_config handles profile as-is.
        _ => return Ok(None),
    };

    let mut cfg = load_config();
    sanitize_ports(&mut cfg);

    // Direct OpenVPN TCP reachable — prefer it over any local forward / SSH assist.
    // A flaky existing forward can report Connected then black-hole traffic.
    let direct_ok = tcp_open_host(&remote_host, cfg.remote_port, DIRECT_PROBE_MS);
    if direct_ok {
        return Ok(None);
    }

    // Safe for everyone: reuse a forward the user (or Desktop strip) already started,
    // but only when public OpenVPN TCP is unreachable.
    if tcp_open("127.0.0.1", cfg.local_port, 200) {
        return Ok(Some(format!(
            "(using existing local TCP forward 127.0.0.1:{})",
            cfg.local_port
        )));
    }

    // Secure default: do not start SSH for general subscribers.
    if !cfg.enabled {
        return Ok(None);
    }

    let ssh_host = cfg.ssh_host.trim().to_string();
    if ssh_host.is_empty() {
        return Err(BackendError::message(
            "OpenVPN SSH assist is enabled but sshHost is empty. Set sshHost in \
             %LOCALAPPDATA%\\AndVPN\\openvpn-ssh-fallback.json, or set enabled to false \
             and use V2Ray on filtered networks.",
        ));
    }
    validate_ssh_host(&ssh_host).map_err(BackendError::message)?;

    if cancel.load(Ordering::SeqCst) {
        return Err(BackendError::Cancelled);
    }

    if let Some(ip) = cfg.vps_ip.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        validate_ipv4(ip).map_err(BackendError::message)?;
        let _ = ensure_vps_host_route(ip);
    }

    if cancel.load(Ordering::SeqCst) {
        return Err(BackendError::Cancelled);
    }

    start_owned_ssh_forward(&cfg, &ssh_host).map_err(BackendError::message)?;
    wait_for_local_port(cfg.local_port, Duration::from_secs(TUNNEL_WAIT_SECS), cancel)?;
    Ok(Some(format!(
        "(via user-configured SSH LocalForward 127.0.0.1:{})",
        cfg.local_port
    )))
}

/// Stop an SSH forward that AndVPN Desktop started (never touch foreign ssh).
pub fn stop_owned_ssh_forward() {
    let mut guard = match OWNED_SSH.lock() {
        Ok(g) => g,
        Err(_) => return,
    };
    if let Some(mut owned) = guard.take() {
        let _ = owned.child.kill();
        let _ = owned.child.wait();
        if process_alive(owned.pid) {
            let _ = silent_command("taskkill")
                .args(["/PID", &owned.pid.to_string(), "/F", "/T"])
                .output();
        }
    }
    let _ = fs::remove_file(owned_pid_path());
}

fn sanitize_ports(cfg: &mut SshFallbackConfig) {
    if cfg.local_port == 0 {
        cfg.local_port = DEFAULT_LOCAL_PORT;
    }
    if cfg.remote_port == 0 {
        cfg.remote_port = DEFAULT_REMOTE_PORT;
    }
}

fn start_owned_ssh_forward(cfg: &SshFallbackConfig, ssh_host: &str) -> Result<(), String> {
    stop_owned_ssh_forward();

    let ssh = find_ssh_exe().ok_or_else(|| {
        String::from(
            "ssh.exe not found. Install OpenSSH Client (Windows Optional Feature), then retry.",
        )
    })?;

    // Localhost-only remote side of the forward (never bind a public listen here).
    let forward = format!("{}:127.0.0.1:{}", cfg.local_port, cfg.remote_port);
    let mut cmd = silent_command(&ssh);
    cmd.args([
        "-o",
        "BatchMode=yes",
        "-o",
        "ExitOnForwardFailure=yes",
        "-o",
        "ServerAliveInterval=30",
        "-o",
        "ServerAliveCountMax=3",
        "-N",
        "-L",
        &forward,
        ssh_host,
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null());

    let child = cmd
        .spawn()
        .map_err(|e| format!("Could not start SSH local forward: {e}"))?;
    let pid = child.id();

    if let Ok(mut guard) = OWNED_SSH.lock() {
        *guard = Some(OwnedSshTunnel { pid, child });
    }
    let _ = fs::write(owned_pid_path(), pid.to_string());
    Ok(())
}

fn wait_for_local_port(
    port: u16,
    budget: Duration,
    cancel: &AtomicBool,
) -> Result<(), BackendError> {
    let deadline = Instant::now() + budget;
    while Instant::now() < deadline {
        if cancel.load(Ordering::SeqCst) {
            stop_owned_ssh_forward();
            return Err(BackendError::Cancelled);
        }
        if tcp_open("127.0.0.1", port, 200) {
            return Ok(());
        }
        if let Ok(guard) = OWNED_SSH.lock() {
            if let Some(owned) = guard.as_ref() {
                if !process_alive(owned.pid) {
                    break;
                }
            }
        }
        thread::sleep(Duration::from_millis(400));
    }
    stop_owned_ssh_forward();
    Err(BackendError::message(format!(
        "Configured SSH local forward did not open on 127.0.0.1:{port}. \
         Verify key-based BatchMode access to sshHost, or disable SSH assist and use V2Ray."
    )))
}

/// Reject shell/metacharacter injection; allow SSH Host aliases and DNS labels.
fn validate_ssh_host(host: &str) -> Result<(), String> {
    let host = host.trim();
    if host.is_empty() || host.len() > 255 {
        return Err(String::from("sshHost is invalid."));
    }
    if host.starts_with('-') {
        return Err(String::from("sshHost must not look like an ssh flag."));
    }
    let ok = host
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '@'));
    if !ok {
        return Err(String::from(
            "sshHost may only contain letters, digits, '.', '-', '_', '@' (no shell metacharacters).",
        ));
    }
    Ok(())
}

fn validate_ipv4(ip: &str) -> Result<(), String> {
    ip.parse::<std::net::Ipv4Addr>()
        .map(|_| ())
        .map_err(|_| String::from("vpsIp must be a dotted IPv4 address."))
}

fn ensure_vps_host_route(vps_ip: &str) -> Result<(), String> {
    // vps_ip already validated as IPv4 — safe to embed in the elevated script.
    let script = format!(
        r#"
$ErrorActionPreference = 'SilentlyContinue'
$ip = '{vps_ip}'
$def = Get-NetRoute -DestinationPrefix '0.0.0.0/0' |
  Sort-Object RouteMetric, InterfaceMetric |
  Select-Object -First 1
if (-not $def) {{ exit 0 }}
$existing = Get-NetRoute -DestinationPrefix ($ip + '/32') |
  Where-Object {{ $_.NextHop -eq $def.NextHop }}
if ($existing) {{ exit 0 }}
route.exe add $ip mask 255.255.255.255 $($def.NextHop) metric 5 if $($def.InterfaceIndex) | Out-Null
exit 0
"#
    );
    let encoded = {
        let utf16: Vec<u8> = script.encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
        base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &utf16)
    };
    let args = format!(
        "-NoProfile -NonInteractive -ExecutionPolicy Bypass -EncodedCommand {encoded}"
    );
    run_elevated_wait(std::path::Path::new("powershell.exe"), &args)
}

fn load_config() -> SshFallbackConfig {
    // Env overrides only apply when the user set them (still require enabled path).
    let mut cfg = SshFallbackConfig::default();

    if let Some(path) = config_path() {
        if let Ok(text) = fs::read_to_string(&path) {
            if let Ok(file_cfg) = serde_json::from_str::<SshFallbackConfig>(&text) {
                cfg = file_cfg;
            }
        }
    }

    if let Ok(raw) = std::env::var("ANDVPN_OPENVPN_SSH_ENABLED") {
        let lower = raw.trim().to_ascii_lowercase();
        cfg.enabled = !(lower == "0" || lower == "false" || lower == "no" || lower == "off");
    }
    if let Ok(host) = std::env::var("ANDVPN_OPENVPN_SSH_HOST") {
        let host = host.trim().to_string();
        if !host.is_empty() {
            cfg.ssh_host = host;
            // Setting a host via env implies the user wants assist for this session.
            if std::env::var("ANDVPN_OPENVPN_SSH_ENABLED").is_err() {
                cfg.enabled = true;
            }
        }
    }
    if let Ok(port) = std::env::var("ANDVPN_OPENVPN_SSH_LOCAL_PORT") {
        if let Ok(n) = port.trim().parse() {
            cfg.local_port = n;
        }
    }
    if let Ok(port) = std::env::var("ANDVPN_OPENVPN_SSH_REMOTE_PORT") {
        if let Ok(n) = port.trim().parse() {
            cfg.remote_port = n;
        }
    }
    if let Ok(ip) = std::env::var("ANDVPN_OPENVPN_SSH_VPS_IP") {
        let ip = ip.trim().to_string();
        if !ip.is_empty() {
            cfg.vps_ip = Some(ip);
        }
    }

    cfg
}

fn config_path() -> Option<PathBuf> {
    path_from_env("LOCALAPPDATA").map(|p| p.join("AndVPN").join("openvpn-ssh-fallback.json"))
}

fn owned_pid_path() -> PathBuf {
    path_from_env("LOCALAPPDATA")
        .unwrap_or_else(std::env::temp_dir)
        .join("AndVPN")
        .join("openvpn-ssh.pid")
}

fn find_ssh_exe() -> Option<PathBuf> {
    let system = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let candidate = system.join("System32").join("OpenSSH").join("ssh.exe");
    if candidate.is_file() {
        return Some(candidate);
    }
    let output = silent_command("where.exe").arg("ssh.exe").output().ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(PathBuf::from)
}

fn primary_remote_host(config: &str) -> Option<String> {
    let prepared = if config.contains('\n') {
        config.to_string()
    } else {
        config.replace("\\n", "\n")
    };
    for line in prepared.lines() {
        let trimmed = line.split('#').next().unwrap_or("").trim();
        let mut parts = trimmed.split_whitespace();
        if parts
            .next()
            .map(|k| k.eq_ignore_ascii_case("remote"))
            .unwrap_or(false)
        {
            if let Some(host) = parts.next() {
                return Some(host.to_string());
            }
        }
    }
    None
}

fn is_loopback_host(host: &str) -> bool {
    let h = host.trim().to_ascii_lowercase();
    h == "127.0.0.1" || h == "localhost" || h == "::1" || h == "[::1]"
}

fn tcp_open(host: &str, port: u16, timeout_ms: u64) -> bool {
    let Ok(mut addrs) = (host, port).to_socket_addrs() else {
        return false;
    };
    let Some(addr) = addrs.next() else {
        return false;
    };
    TcpStream::connect_timeout(&addr, Duration::from_millis(timeout_ms)).is_ok()
}

fn tcp_open_host(host: &str, port: u16, timeout_ms: u64) -> bool {
    let host = host.trim();
    if host.is_empty() {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_disabled_secure() {
        let cfg = SshFallbackConfig::default();
        assert!(!cfg.enabled);
        assert!(cfg.ssh_host.is_empty());
        assert_eq!(cfg.local_port, 19443);
        assert_eq!(cfg.remote_port, 9443);
    }

    #[test]
    fn serde_defaults_enabled_false_when_omitted() {
        let cfg: SshFallbackConfig = serde_json::from_str(r#"{"sshHost":"jump.example"}"#).unwrap();
        assert!(!cfg.enabled);
        assert_eq!(cfg.ssh_host, "jump.example");
    }

    #[test]
    fn validate_ssh_host_rejects_metacharacters() {
        assert!(validate_ssh_host("jump.example").is_ok());
        assert!(validate_ssh_host("user@jump").is_ok());
        assert!(validate_ssh_host("bad;rm").is_err());
        assert!(validate_ssh_host("-oProxyCommand=x").is_err());
        assert!(validate_ssh_host("a b").is_err());
    }

    #[test]
    fn validate_ipv4_strict() {
        assert!(validate_ipv4("31.97.41.230").is_ok());
        assert!(validate_ipv4("not-an-ip").is_err());
        assert!(validate_ipv4("31.97.41.230;calc").is_err());
    }

    #[test]
    fn primary_remote_parses_first_remote() {
        let cfg = "client\nremote vpn.example.com 1194 udp\n";
        assert_eq!(primary_remote_host(cfg).as_deref(), Some("vpn.example.com"));
    }
}
