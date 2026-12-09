//! Windows V2Ray/Xray via `xray.exe` / `v2ray.exe` sidecar + WinINET system proxy.
//! Accepts full Xray JSON or `vmess://` / `vless://` share links.
//! Prefers bundled / app-data engines, then system; may download on first connect.
//! Always snapshots and restores Windows system proxy settings on disconnect,
//! failure, cancel, quit, or crash recovery.

use super::windows_common::{elevated_taskkill, path_from_env, process_alive, unique_session_id};
use super::windows_proxy;
use super::{BackendError, ConnectParams, TunnelSession, VpnBackend, XrayStatsApi};
use crate::vpn::engines;
use crate::vpn::helper::sanitize_user_error;
use crate::vpn::win_process::{apply_no_window, silent_command};
use crate::vpn::xray_config::{
    prepare_xray_config_with_optional_stats_port, supports_xray_stats_api, DEFAULT_HTTP_PORT,
    DEFAULT_SOCKS_PORT, DEFAULT_STATS_API_PORT,
};
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

const STARTUP_WAIT_TIMEOUT: Duration = Duration::from_secs(10);
const PROXY_PROBE_TIMEOUT: Duration = Duration::from_secs(8);

#[derive(Default)]
pub struct WindowsV2RayBackend;

impl VpnBackend for WindowsV2RayBackend {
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

        let exe = engines::ensure_xray()
            .map_err(|e| BackendError::message(format!("{e} ({})", BackendError::XrayMissing)))?;
        if cancel.load(Ordering::SeqCst) {
            return Err(BackendError::Cancelled);
        }
        let install_note = engines::take_install_note();

        let socks_port = pick_local_port(DEFAULT_SOCKS_PORT, None)?;
        let http_port = pick_local_port(DEFAULT_HTTP_PORT, Some(socks_port))?;
        let stats_api_port =
            pick_local_port_excluding(DEFAULT_STATS_API_PORT, &[socks_port, http_port])?;
        let stats_api_port = supports_xray_stats_api(&exe).then_some(stats_api_port);
        let prepared = prepare_xray_config_with_optional_stats_port(
            &params.config,
            &params.endpoint,
            params.port,
            socks_port,
            http_port,
            stats_api_port,
        )?;

        let dir = xray_session_dir()?;
        let session_id = unique_session_id();
        let config_path = dir.join(format!("andvpn-{session_id}.json"));
        let log_path = dir.join(format!("andvpn-{session_id}.log"));
        fs::write(&config_path, &prepared.json)
            .map_err(|e| BackendError::message(e.to_string()))?;

        let log_file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&log_path)
            .map_err(|e| {
                let _ = fs::remove_file(&config_path);
                BackendError::message(format!("Could not create Xray log file: {e}"))
            })?;
        let log_err = log_file.try_clone().map_err(|e| {
            let _ = fs::remove_file(&config_path);
            let _ = fs::remove_file(&log_path);
            BackendError::message(format!("Could not open Xray log handle: {e}"))
        })?;

        let mut cmd = Command::new(&exe);
        cmd.args(["run", "-c", &config_path.display().to_string()])
            .current_dir(exe.parent().unwrap_or(dir.as_path()))
            .stdin(Stdio::null())
            .stdout(Stdio::from(log_file))
            .stderr(Stdio::from(log_err));
        apply_no_window(&mut cmd);

        let mut child = cmd.spawn().map_err(|e| {
            cleanup_files(&config_path, &log_path);
            BackendError::message(format!("Could not start Xray: {e}"))
        })?;
        let pid = child.id();

        // Wait until the local HTTP proxy listener is bound (or process dies / cancelled).
        let addr: SocketAddr = ([127, 0, 0, 1], prepared.http_port).into();
        let deadline = Instant::now() + STARTUP_WAIT_TIMEOUT;
        let mut listening = false;
        while Instant::now() < deadline {
            if cancel.load(Ordering::SeqCst) {
                stop_pid(pid);
                let _ = child.try_wait();
                cleanup_files(&config_path, &log_path);
                return Err(BackendError::Cancelled);
            }
            if !process_alive(pid) {
                let _ = child.try_wait();
                let detail = summarize_xray_failure(&read_log(&log_path));
                cleanup_files(&config_path, &log_path);
                return Err(BackendError::message(detail));
            }
            if TcpStream::connect_timeout(&addr, Duration::from_millis(120)).is_ok() {
                listening = true;
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }

        if !listening {
            stop_pid(pid);
            let _ = child.try_wait();
            let detail = summarize_xray_failure(&read_log(&log_path));
            cleanup_files(&config_path, &log_path);
            return Err(BackendError::message(detail));
        }

        if cancel.load(Ordering::SeqCst) {
            stop_pid(pid);
            let _ = child.try_wait();
            cleanup_files(&config_path, &log_path);
            return Err(BackendError::Cancelled);
        }

        // Verify the remote V2Ray tunnel actually accepts a connection BEFORE setting system proxy.
        if prepared.has_proxy_outbound {
            if let Err(err) = probe_http_proxy_tunnel(prepared.http_port, &log_path, cancel) {
                stop_pid(pid);
                let _ = child.try_wait();
                cleanup_files(&config_path, &log_path);
                return Err(err);
            }
        }

        let proxy_target = format!("127.0.0.1:{}", prepared.http_port);
        if let Err(err) = windows_proxy::enable_system_proxy(&proxy_target) {
            stop_pid(pid);
            let _ = child.try_wait();
            cleanup_files(&config_path, &log_path);
            return Err(BackendError::message(sanitize_user_error(&err)));
        }

        let mut message = format!("Connected via V2Ray (Windows system proxy on {proxy_target}).");
        if let Some(note) = install_note {
            message = format!("{note} {message}");
        }

        Ok(TunnelSession {
            protocol: "V2RAY".into(),
            tunnel_name: Some(proxy_target),
            config_path: Some(config_path.display().to_string()),
            log_path: Some(log_path.display().to_string()),
            process_id: Some(pid),
            xray_stats_api: prepared.stats_api_port.map(|port| XrayStatsApi {
                executable: exe,
                port,
            }),
            message,
            live: true,
        })
    }

    fn disconnect(&self, session: &TunnelSession) -> Result<(), BackendError> {
        // Restore Windows system proxy FIRST so apps never hit a closed proxy port.
        let proxy_res = windows_proxy::restore_system_proxy(session.tunnel_name.as_deref());

        if let Some(pid) = session.process_id {
            stop_pid(pid);
        }
        if let Some(path) = session.config_path.as_deref() {
            let _ = fs::remove_file(path);
        }
        if let Some(path) = session.log_path.as_deref() {
            let _ = fs::remove_file(path);
        }

        if let Err(err) = proxy_res {
            return Err(BackendError::message(sanitize_user_error(&err)));
        }
        Ok(())
    }
}

fn stop_pid(pid: u32) {
    // V2Ray/Xray runs unelevated — kill silently without UAC first.
    let _ = silent_command("taskkill")
        .args(["/F", "/PID", &pid.to_string(), "/T"])
        .output();
    if process_alive(pid) {
        let _ = elevated_taskkill(pid);
    }
}

fn xray_session_dir() -> Result<PathBuf, BackendError> {
    let base = path_from_env("LOCALAPPDATA")
        .or_else(|| path_from_env("TEMP"))
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("AndVPN").join("Xray");
    fs::create_dir_all(&dir).map_err(|e| BackendError::message(e.to_string()))?;
    Ok(dir)
}

fn pick_local_port(preferred: u16, exclude: Option<u16>) -> Result<u16, BackendError> {
    pick_local_port_excluding(preferred, exclude.as_slice())
}

fn pick_local_port_excluding(preferred: u16, excluded: &[u16]) -> Result<u16, BackendError> {
    if !excluded.contains(&preferred) {
        if let Ok(listener) = TcpListener::bind(("127.0.0.1", preferred)) {
            if let Ok(addr) = listener.local_addr() {
                return Ok(addr.port());
            }
        }
    }
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .map_err(|e| BackendError::message(format!("No free local proxy port: {e}")))?;
    let port = listener
        .local_addr()
        .map_err(|e| BackendError::message(e.to_string()))?
        .port();
    if excluded.contains(&port) {
        drop(listener);
        return pick_local_port_excluding(0, excluded);
    }
    Ok(port)
}

fn probe_http_proxy_tunnel(
    http_port: u16,
    log_path: &Path,
    cancel: &AtomicBool,
) -> Result<(), BackendError> {
    if cancel.load(Ordering::SeqCst) {
        return Err(BackendError::Cancelled);
    }
    let addr: SocketAddr = ([127, 0, 0, 1], http_port).into();
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(2))
        .map_err(|e| BackendError::message(format!("V2Ray local proxy unavailable: {e}")))?;
    let _ = stream.set_read_timeout(Some(PROXY_PROBE_TIMEOUT));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));

    let req = b"CONNECT 1.1.1.1:443 HTTP/1.1\r\nHost: 1.1.1.1:443\r\n\r\n";
    stream
        .write_all(req)
        .map_err(|e| BackendError::message(format!("V2Ray proxy write failed: {e}")))?;

    let mut buf = [0u8; 512];
    let n = stream.read(&mut buf).map_err(|e| {
        if cancel.load(Ordering::SeqCst) {
            return BackendError::Cancelled;
        }
        let log = read_log(log_path);
        let detail = extract_xray_error_line(&log).unwrap_or_else(|| e.to_string());
        BackendError::message(format!("V2Ray could not reach the remote server: {detail}"))
    })?;

    if cancel.load(Ordering::SeqCst) {
        return Err(BackendError::Cancelled);
    }

    let head = String::from_utf8_lossy(&buf[..n]);
    let status_line = head.lines().next().unwrap_or("").trim();
    if status_line.contains(" 200 ") || status_line.ends_with(" 200") {
        return Ok(());
    }

    let log = read_log(log_path);
    let detail = extract_xray_error_line(&log).unwrap_or_else(|| {
        if status_line.is_empty() {
            "remote server closed the tunnel handshake".to_string()
        } else {
            status_line.to_string()
        }
    });
    Err(BackendError::message(format!(
        "V2Ray could not establish a remote tunnel: {detail}"
    )))
}

fn read_log(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

fn extract_xray_error_line(log: &str) -> Option<String> {
    let mut best: Option<&str> = None;
    for line in log.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if lower.contains("[error]")
            || lower.contains("failed to")
            || lower.contains("rejected")
            || lower.contains("x509:")
            || lower.contains("websocket")
            || lower.contains("timeout")
        {
            best = Some(trimmed);
        }
    }
    best.or_else(|| log.lines().map(str::trim).rfind(|l| !l.is_empty()))
        .map(|s| s.chars().take(180).collect())
}

fn summarize_xray_failure(log: &str) -> String {
    if let Some(err) = extract_xray_error_line(log) {
        return format!("V2Ray failed to start: {err}");
    }
    "Xray exited before opening its local proxy. Check that the V2Ray profile is valid.".into()
}

fn cleanup_files(config: &Path, log: &Path) {
    let _ = fs::remove_file(config);
    let _ = fs::remove_file(log);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "live network/registry smoke; run with ANDVPN_LIVE_V2RAY_SMOKE=1"]
    fn live_v2ray_connect_and_proxy_restore() {
        if std::env::var("ANDVPN_LIVE_V2RAY_SMOKE").as_deref() != Ok("1") {
            return;
        }
        let appdata = path_from_env("APPDATA").expect("APPDATA missing");
        let app_dir = appdata.join("com.ekddigital.andvpn.desktop");
        engines::init(app_dir.clone(), None);

        let profiles_raw =
            fs::read_to_string(app_dir.join("profiles.json")).expect("profiles.json");
        let parsed: serde_json::Value = serde_json::from_str(&profiles_raw).expect("valid json");
        let v2ray_blob = parsed["profiles"][0]["protocols"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["protocol"] == "V2RAY")
            .unwrap()["config"]
            .as_str()
            .unwrap()
            .to_string();

        let backend = WindowsV2RayBackend;
        let cancel = AtomicBool::new(false);
        let session = backend
            .connect_cancellable(
                &ConnectParams {
                    protocol: "V2RAY".into(),
                    config: v2ray_blob,
                    endpoint: "vs.andgroupco.com".into(),
                    port: 443,
                },
                &cancel,
            )
            .expect("live V2Ray connect");

        assert!(session.live);
        let proxy_addr = session.tunnel_name.as_deref().expect("proxy addr");
        let curl_out = silent_command("curl.exe")
            .args([
                "-sS",
                "--max-time",
                "12",
                "-x",
                &format!("http://{proxy_addr}"),
                "https://api.ipify.org",
            ])
            .output()
            .expect("curl");
        let ip = String::from_utf8_lossy(&curl_out.stdout).trim().to_string();
        assert!(
            curl_out.status.success(),
            "curl failed: {}",
            String::from_utf8_lossy(&curl_out.stderr)
        );
        assert_eq!(ip, "31.97.41.230");

        backend.disconnect(&session).expect("disconnect restore");
    }
}
