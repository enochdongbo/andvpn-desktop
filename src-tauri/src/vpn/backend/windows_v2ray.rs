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
use base64::Engine as _;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

const DEFAULT_SOCKS_PORT: u16 = 10808;
const DEFAULT_HTTP_PORT: u16 = 10809;
const DEFAULT_STATS_API_PORT: u16 = 10085;
const STARTUP_WAIT_TIMEOUT: Duration = Duration::from_secs(10);
const PROXY_PROBE_TIMEOUT: Duration = Duration::from_secs(8);

#[derive(Default)]
pub struct WindowsV2RayBackend;

#[derive(Debug, Clone)]
pub struct PreparedXrayConfig {
    pub json: String,
    pub http_port: u16,
    pub stats_api_port: Option<u16>,
    #[allow(dead_code)]
    pub socks_port: u16,
    pub has_proxy_outbound: bool,
}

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

/// Turn AndVPN V2Ray blob into an Xray JSON config file body (default ports 10808/10809).
#[allow(dead_code)]
pub fn prepare_xray_config(
    raw: &str,
    endpoint_fallback: &str,
    port_fallback: i32,
) -> Result<String, BackendError> {
    prepare_xray_config_with_ports(
        raw,
        endpoint_fallback,
        port_fallback,
        DEFAULT_SOCKS_PORT,
        DEFAULT_HTTP_PORT,
    )
    .map(|p| p.json)
}

pub fn prepare_xray_config_with_ports(
    raw: &str,
    endpoint_fallback: &str,
    port_fallback: i32,
    socks_port: u16,
    http_port: u16,
) -> Result<PreparedXrayConfig, BackendError> {
    prepare_xray_config_with_stats_port(
        raw,
        endpoint_fallback,
        port_fallback,
        socks_port,
        http_port,
        DEFAULT_STATS_API_PORT,
    )
}

fn prepare_xray_config_with_stats_port(
    raw: &str,
    endpoint_fallback: &str,
    port_fallback: i32,
    socks_port: u16,
    http_port: u16,
    stats_api_port: u16,
) -> Result<PreparedXrayConfig, BackendError> {
    prepare_xray_config_with_optional_stats_port(
        raw,
        endpoint_fallback,
        port_fallback,
        socks_port,
        http_port,
        Some(stats_api_port),
    )
}

fn prepare_xray_config_with_optional_stats_port(
    raw: &str,
    endpoint_fallback: &str,
    port_fallback: i32,
    socks_port: u16,
    http_port: u16,
    stats_api_port: Option<u16>,
) -> Result<PreparedXrayConfig, BackendError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(BackendError::EmptyConfig);
    }

    let normalized = if trimmed.contains('\n') {
        trimmed.to_string()
    } else {
        trimmed.replace("\\n", "\n")
    };

    let mut value: serde_json::Value = if let Some(link) = first_share_link(&normalized) {
        let json = json_from_share_link(
            link,
            endpoint_fallback,
            port_fallback,
            socks_port,
            http_port,
        )?;
        serde_json::from_str(&json)
            .map_err(|e| BackendError::message(format!("Could not prepare V2Ray config: {e}")))?
    } else {
        // Strip trailing // comments that session-enhance may append.
        let json_candidate = strip_trailing_line_comments(&normalized);
        serde_json::from_str(json_candidate.trim()).map_err(|e| {
            BackendError::message(format!(
                "V2Ray config is neither valid JSON nor a vmess:// / vless:// link: {e}"
            ))
        })?
    };
    if let Some(obj) = value.as_object_mut() {
        obj.remove("_andvpn");
        if obj.get("log").is_none() {
            obj.insert("log".into(), serde_json::json!({ "loglevel": "warning" }));
        }
    }
    if value.get("outbounds").is_none() && value.get("inbounds").is_none() {
        return Err(BackendError::message(
            "V2Ray JSON is missing inbounds/outbounds — expected a full Xray client config \
             or a vmess:// / vless:// share link.",
        ));
    }

    let chosen_http_port = ensure_http_inbound(&mut value, http_port);
    if let Some(stats_api_port) = stats_api_port {
        enable_xray_stats_api(&mut value, stats_api_port)?;
    }
    let has_proxy_outbound = value
        .get("outbounds")
        .and_then(|o| o.as_array())
        .map(|arr| {
            arr.iter().any(|ob| {
                ob.get("protocol")
                    .and_then(|p| p.as_str())
                    .map(|p| {
                        let pl = p.to_ascii_lowercase();
                        pl != "freedom" && pl != "blackhole" && pl != "dns"
                    })
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false);

    let json =
        serde_json::to_string_pretty(&value).map_err(|e| BackendError::message(e.to_string()))?;

    Ok(PreparedXrayConfig {
        json,
        http_port: chosen_http_port,
        stats_api_port,
        socks_port,
        has_proxy_outbound,
    })
}

fn supports_xray_stats_api(executable: &Path) -> bool {
    executable
        .file_name()
        .map(|name| !name.to_string_lossy().eq_ignore_ascii_case("v2ray.exe"))
        .unwrap_or(true)
}

fn enable_xray_stats_api(
    value: &mut serde_json::Value,
    stats_api_port: u16,
) -> Result<(), BackendError> {
    let root = value
        .as_object_mut()
        .ok_or_else(|| BackendError::message("V2Ray config root must be a JSON object."))?;
    ensure_object_field(root, "stats")?;

    let policy = ensure_object_field(root, "policy")?;
    let system = ensure_object_field(policy, "system")?;
    system.insert("statsOutboundUplink".into(), serde_json::json!(true));
    system.insert("statsOutboundDownlink".into(), serde_json::json!(true));

    let api = ensure_object_field(root, "api")?;
    api.entry("tag")
        .or_insert_with(|| serde_json::json!("andvpn-api"));
    api.insert(
        "listen".into(),
        serde_json::json!(format!("127.0.0.1:{stats_api_port}")),
    );
    let services = api
        .entry("services")
        .or_insert_with(|| serde_json::json!([]))
        .as_array_mut()
        .ok_or_else(|| BackendError::message("V2Ray api.services must be a JSON array."))?;
    if !services.iter().any(|service| service == "StatsService") {
        services.push(serde_json::json!("StatsService"));
    }
    Ok(())
}

fn ensure_object_field<'a>(
    object: &'a mut serde_json::Map<String, serde_json::Value>,
    field: &str,
) -> Result<&'a mut serde_json::Map<String, serde_json::Value>, BackendError> {
    let value = object
        .entry(field.to_string())
        .or_insert_with(|| serde_json::json!({}));
    if value.is_null() {
        *value = serde_json::json!({});
    }
    value
        .as_object_mut()
        .ok_or_else(|| BackendError::message(format!("V2Ray {field} must be a JSON object.")))
}

fn ensure_http_inbound(value: &mut serde_json::Value, fallback_http_port: u16) -> u16 {
    let Some(obj) = value.as_object_mut() else {
        return fallback_http_port;
    };
    let inbounds = obj
        .entry("inbounds")
        .or_insert_with(|| serde_json::json!([]));
    let Some(arr) = inbounds.as_array_mut() else {
        return fallback_http_port;
    };

    for inbound in arr.iter_mut() {
        let is_http = inbound
            .get("protocol")
            .and_then(|p| p.as_str())
            .map(|p| p.eq_ignore_ascii_case("http"))
            .unwrap_or(false);
        if !is_http {
            continue;
        }
        let listen = inbound
            .get("listen")
            .and_then(|l| l.as_str())
            .unwrap_or("127.0.0.1");
        if listen != "127.0.0.1" && listen != "localhost" && listen != "0.0.0.0" {
            continue;
        }
        if let Some(p) = inbound.get("port").and_then(|x| x.as_u64()) {
            if let Ok(port_u16) = u16::try_from(p) {
                if TcpListener::bind(("127.0.0.1", port_u16)).is_ok() {
                    return port_u16;
                }
                if let Some(in_obj) = inbound.as_object_mut() {
                    in_obj.insert("listen".into(), serde_json::json!("127.0.0.1"));
                    in_obj.insert("port".into(), serde_json::json!(fallback_http_port));
                }
                return fallback_http_port;
            }
        }
    }

    arr.push(serde_json::json!({
        "tag": "andvpn-http",
        "port": fallback_http_port,
        "listen": "127.0.0.1",
        "protocol": "http",
        "sniffing": { "enabled": true, "destOverride": ["http", "tls"] }
    }));
    fallback_http_port
}

fn first_share_link(text: &str) -> Option<&str> {
    text.lines()
        .map(str::trim)
        .find(|l| l.starts_with("vmess://") || l.starts_with("vless://"))
}

fn strip_trailing_line_comments(text: &str) -> &str {
    if let Some(idx) = text.rfind('}') {
        &text[..=idx]
    } else {
        text
    }
}

fn private_direct_routing() -> serde_json::Value {
    serde_json::json!({
        "domainStrategy": "AsIs",
        "rules": [
            {
                "type": "field",
                "ip": [
                    "127.0.0.0/8",
                    "10.0.0.0/8",
                    "172.16.0.0/12",
                    "192.168.0.0/16",
                    "169.254.0.0/16",
                    "::1/128",
                    "fc00::/7"
                ],
                "outboundTag": "direct"
            },
            {
                "type": "field",
                "outboundTag": "proxy",
                "network": "tcp,udp"
            }
        ]
    })
}

fn build_stream_settings(
    network_raw: &str,
    tls_raw: &str,
    sni: &str,
    host: &str,
    path: &str,
    alpn_csv: Option<&str>,
) -> serde_json::Value {
    let is_ws = network_raw == "ws" || network_raw == "websocket";
    let network = if is_ws { "ws" } else { network_raw };
    let mut stream = serde_json::json!({ "network": network });

    if tls_raw == "tls" {
        let alpn: Vec<String> = if let Some(csv) = alpn_csv.filter(|s| !s.trim().is_empty()) {
            csv.split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        } else if is_ws {
            vec!["http/1.1".to_string()]
        } else {
            Vec::new()
        };
        let mut tls_settings = serde_json::json!({
            "serverName": sni,
            "allowInsecure": false
        });
        if !alpn.is_empty() {
            tls_settings["alpn"] = serde_json::json!(alpn);
        }
        stream["security"] = serde_json::json!("tls");
        stream["tlsSettings"] = tls_settings;
    } else {
        stream["security"] = serde_json::json!("none");
    }

    if is_ws {
        stream["wsSettings"] = serde_json::json!({
            "path": if path.is_empty() { "/" } else { path },
            "headers": { "Host": host }
        });
    }
    stream
}

fn wrap_single_outbound(
    proxy_outbound: serde_json::Value,
    socks_port: u16,
    http_port: u16,
) -> Result<String, BackendError> {
    let config = serde_json::json!({
        "log": { "loglevel": "warning" },
        "inbounds": [
            {
                "tag": "socks",
                "port": socks_port,
                "listen": "127.0.0.1",
                "protocol": "socks",
                "settings": { "auth": "noauth", "udp": true },
                "sniffing": { "enabled": true, "destOverride": ["http", "tls"] }
            },
            {
                "tag": "http",
                "port": http_port,
                "listen": "127.0.0.1",
                "protocol": "http",
                "sniffing": { "enabled": true, "destOverride": ["http", "tls"] }
            }
        ],
        "outbounds": [
            proxy_outbound,
            {
                "tag": "direct",
                "protocol": "freedom",
                "settings": { "domainStrategy": "UseIP" }
            }
        ],
        "routing": private_direct_routing(),
        "dns": { "servers": ["1.1.1.1", "8.8.8.8"] }
    });
    serde_json::to_string_pretty(&config).map_err(|e| BackendError::message(e.to_string()))
}

fn json_from_share_link(
    link: &str,
    endpoint_fallback: &str,
    port_fallback: i32,
    socks_port: u16,
    http_port: u16,
) -> Result<String, BackendError> {
    if let Some(raw_b64) = link.strip_prefix("vmess://") {
        let decoded = decode_b64(raw_b64.trim())?;
        let v: serde_json::Value = serde_json::from_str(&decoded)
            .map_err(|e| BackendError::message(format!("Invalid vmess:// JSON payload: {e}")))?;
        let address = v
            .get("add")
            .and_then(|x| x.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(endpoint_fallback);
        let port = v
            .get("port")
            .and_then(|x| {
                x.as_i64()
                    .or_else(|| x.as_str().and_then(|s| s.parse().ok()))
            })
            .unwrap_or(port_fallback as i64) as u16;
        let id = v
            .get("id")
            .and_then(|x| x.as_str())
            .ok_or_else(|| BackendError::message("vmess:// link missing id (UUID)"))?;
        let alter_id = v
            .get("aid")
            .and_then(|x| {
                x.as_i64()
                    .or_else(|| x.as_str().and_then(|s| s.parse().ok()))
            })
            .unwrap_or(0);
        let security = v.get("scy").and_then(|x| x.as_str()).unwrap_or("auto");
        let network_raw = v.get("net").and_then(|x| x.as_str()).unwrap_or("tcp");
        let tls = v.get("tls").and_then(|x| x.as_str()).unwrap_or("");
        let host = v
            .get("host")
            .and_then(|x| x.as_str())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                v.get("sni")
                    .and_then(|x| x.as_str())
                    .filter(|s| !s.is_empty())
            })
            .unwrap_or(address);
        let sni = v
            .get("sni")
            .and_then(|x| x.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(host);
        let path = v.get("path").and_then(|x| x.as_str()).unwrap_or("/");
        let alpn = v.get("alpn").and_then(|x| x.as_str());

        let stream = build_stream_settings(network_raw, tls, sni, host, path, alpn);
        let outbound = serde_json::json!({
            "tag": "proxy",
            "protocol": "vmess",
            "settings": {
                "vnext": [{
                    "address": address,
                    "port": port,
                    "users": [{
                        "id": id,
                        "alterId": alter_id,
                        "security": security
                    }]
                }]
            },
            "streamSettings": stream,
            "mux": { "enabled": false }
        });
        return wrap_single_outbound(outbound, socks_port, http_port);
    }

    if let Some(rest) = link.strip_prefix("vless://") {
        let without_fragment = rest.split('#').next().unwrap_or(rest).trim();
        let (authority, query) = match without_fragment.split_once('?') {
            Some((a, q)) => (a, q),
            None => (without_fragment, ""),
        };
        let (uuid, host_port) = authority
            .split_once('@')
            .ok_or_else(|| BackendError::message("vless:// link missing uuid@host:port"))?;
        let (address, port) = parse_host_port(host_port, endpoint_fallback, port_fallback)?;

        let mut net = "tcp".to_string();
        let mut security = String::new();
        let mut sni = String::new();
        let mut host = String::new();
        let mut path = "/".to_string();
        let mut encryption = "none".to_string();
        let mut alpn: Option<String> = None;

        for pair in query.split('&').filter(|p| !p.is_empty()) {
            if let Some((k, v)) = pair.split_once('=') {
                let val = percent_decode(v);
                match k.to_ascii_lowercase().as_str() {
                    "type" | "net" => net = val,
                    "security" => security = val,
                    "sni" => sni = val,
                    "host" => host = val,
                    "path" => path = val,
                    "encryption" => encryption = val,
                    "alpn" => alpn = Some(val),
                    _ => {}
                }
            }
        }

        let effective_host = if !host.is_empty() {
            host.as_str()
        } else if !sni.is_empty() {
            sni.as_str()
        } else {
            address.as_str()
        };
        let effective_sni = if !sni.is_empty() {
            sni.as_str()
        } else {
            effective_host
        };
        let stream = build_stream_settings(
            &net,
            &security,
            effective_sni,
            effective_host,
            &path,
            alpn.as_deref(),
        );
        let outbound = serde_json::json!({
            "tag": "proxy",
            "protocol": "vless",
            "settings": {
                "vnext": [{
                    "address": address,
                    "port": port,
                    "users": [{
                        "id": uuid.trim(),
                        "encryption": encryption
                    }]
                }]
            },
            "streamSettings": stream
        });
        return wrap_single_outbound(outbound, socks_port, http_port);
    }

    Err(BackendError::message("Unsupported V2Ray share link"))
}

fn parse_host_port(
    host_port: &str,
    endpoint_fallback: &str,
    port_fallback: i32,
) -> Result<(String, u16), BackendError> {
    let trimmed = host_port.trim();
    if let Some(after_bracket) = trimmed.strip_prefix('[') {
        if let Some((addr, rest)) = after_bracket.split_once(']') {
            let port = rest
                .strip_prefix(':')
                .and_then(|p| p.parse::<u16>().ok())
                .unwrap_or(port_fallback.max(1) as u16);
            return Ok((addr.to_string(), port));
        }
    }
    match trimmed.rsplit_once(':') {
        Some((h, p)) => {
            let host = if h.is_empty() { endpoint_fallback } else { h };
            let port = p
                .parse::<u16>()
                .map_err(|_| BackendError::message("Invalid port in vless:// link"))?;
            Ok((host.to_string(), port))
        }
        None => {
            let host = if trimmed.is_empty() {
                endpoint_fallback
            } else {
                trimmed
            };
            Ok((host.to_string(), port_fallback.max(1) as u16))
        }
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn decode_b64(input: &str) -> Result<String, BackendError> {
    let normalised = input.replace('-', "+").replace('_', "/");
    let padded = match normalised.len() % 4 {
        2 => format!("{normalised}=="),
        3 => format!("{normalised}="),
        _ => normalised,
    };
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(padded.as_bytes())
        .map_err(|e| BackendError::message(format!("vmess:// base64 decode failed: {e}")))?;
    String::from_utf8(bytes)
        .map_err(|e| BackendError::message(format!("vmess:// payload is not UTF-8: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty() {
        let err = prepare_xray_config("  ", "x", 443).unwrap_err();
        assert!(matches!(err, BackendError::EmptyConfig));
    }

    #[test]
    fn builds_from_vmess_link_with_sni_alpn_and_private_direct() {
        let payload = r#"{"v":"2","ps":"t","add":"vs.andgroupco.com","port":"443","id":"11111111-1111-1111-1111-111111111111","aid":"0","scy":"auto","net":"ws","type":"none","host":"vs.andgroupco.com","sni":"edge.vs.andgroupco.com","path":"/v2ray","tls":"tls"}"#;
        let b64 = base64::engine::general_purpose::STANDARD.encode(payload.as_bytes());
        let link = format!("vmess://{b64}");
        let prep = prepare_xray_config_with_ports(&link, "fallback", 443, 10808, 10809).unwrap();
        assert!(prep.has_proxy_outbound);
        assert_eq!(prep.http_port, 10809);
        assert!(prep.json.contains("vs.andgroupco.com"));
        assert!(prep.json.contains("edge.vs.andgroupco.com"));
        assert!(prep.json.contains("/v2ray"));
        assert!(prep.json.contains("http/1.1"));
        assert!(prep.json.contains("192.168.0.0/16"));
        assert!(!prep.json.contains("geoip:private"));
        assert!(prep.json.contains("10808"));
        assert!(prep.json.contains("10809"));
    }

    #[test]
    fn accepts_full_json_strips_meta_and_injects_http_inbound() {
        let raw = r#"{
          "inbounds": [{"port": 1080, "listen": "127.0.0.1", "protocol": "socks"}],
          "outbounds": [{"protocol": "freedom", "tag": "direct"}],
          "_andvpn": {"deviceId": "x"}
        }"#;
        let prep = prepare_xray_config_with_ports(raw, "x", 443, 18088, 18089).unwrap();
        assert!(!prep.json.contains("_andvpn"));
        assert!(prep.json.contains("freedom"));
        assert_eq!(prep.http_port, 18089);
        assert!(!prep.has_proxy_outbound);
        let v: serde_json::Value = serde_json::from_str(&prep.json).unwrap();
        let inbounds = v["inbounds"].as_array().unwrap();
        assert!(inbounds
            .iter()
            .any(|i| i["protocol"] == "http" && i["port"] == 18089));
    }

    #[test]
    fn enables_loopback_traffic_stats_and_preserves_existing_api_settings() {
        let raw = r#"{
          "inbounds": [],
          "outbounds": [{"protocol": "freedom", "tag": "direct"}],
          "api": {
            "tag": "existing-api",
            "listen": "0.0.0.0:8080",
            "services": ["HandlerService"]
          },
          "policy": {
            "system": {"statsInboundUplink": true}
          }
        }"#;
        let prep =
            prepare_xray_config_with_stats_port(raw, "x", 443, 18088, 18089, 18090).unwrap();
        let value: serde_json::Value = serde_json::from_str(&prep.json).unwrap();
        assert_eq!(value["api"]["tag"], "existing-api");
        assert_eq!(value["api"]["listen"], "127.0.0.1:18090");
        assert!(value["api"]["services"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!("StatsService")));
        assert_eq!(value["policy"]["system"]["statsInboundUplink"], true);
        assert_eq!(value["policy"]["system"]["statsOutboundUplink"], true);
        assert_eq!(value["policy"]["system"]["statsOutboundDownlink"], true);
        assert_eq!(value["stats"], serde_json::json!({}));
    }

    #[test]
    fn legacy_v2ray_binary_skips_xray_specific_stats_config() {
        let raw = r#"{
          "inbounds": [],
          "outbounds": [{"protocol": "freedom", "tag": "direct"}]
        }"#;
        let prep = prepare_xray_config_with_optional_stats_port(
            raw,
            "x",
            443,
            18088,
            18089,
            None,
        )
        .unwrap();
        let value: serde_json::Value = serde_json::from_str(&prep.json).unwrap();

        assert_eq!(prep.stats_api_port, None);
        assert!(value.get("api").is_none());
        assert!(!supports_xray_stats_api(Path::new("v2ray.exe")));
        assert!(supports_xray_stats_api(Path::new("xray.exe")));
    }

    #[test]
    fn builds_from_vless_ws_tls_link() {
        let link = "vless://22222222-2222-2222-2222-222222222222@vs.andgroupco.com:443?encryption=none&security=tls&type=ws&host=vs.andgroupco.com&sni=vs.andgroupco.com&path=%2Fv2ray#Test";
        let prep = prepare_xray_config_with_ports(link, "fallback", 443, 18088, 18089).unwrap();
        assert!(prep.has_proxy_outbound);
        assert!(prep.json.contains("\"protocol\": \"vless\""));
        assert!(prep.json.contains("/v2ray"));
        assert!(prep.json.contains("http/1.1"));
    }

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
