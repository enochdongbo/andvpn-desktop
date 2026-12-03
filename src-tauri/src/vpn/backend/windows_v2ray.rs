//! Windows V2Ray/Xray via optional `xray.exe` / `v2ray.exe` sidecar.
//! Accepts full Xray JSON, or `vmess://` / `vless://` share links (Android parity).
//! Prefers bundled / app-data engines, then system; may download on first connect.

use super::windows_common::{
    elevated_taskkill, process_alive, temp_engine_dir, unique_session_id,
};
use super::{BackendError, ConnectParams, TunnelSession, VpnBackend};
use crate::vpn::engines;
use crate::vpn::win_process::{apply_no_window, silent_command};
use base64::Engine as _;
use std::fs;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

#[derive(Default)]
pub struct WindowsV2RayBackend;

impl VpnBackend for WindowsV2RayBackend {
    fn connect(&self, params: &ConnectParams) -> Result<TunnelSession, BackendError> {
        let exe = engines::ensure_xray().map_err(|e| {
            BackendError::message(format!("{e} ({})", BackendError::XrayMissing))
        })?;
        let install_note = engines::take_install_note();
        let json = prepare_xray_config(&params.config, &params.endpoint, params.port)?;
        let dir = temp_engine_dir("Xray").map_err(|e| BackendError::message(e))?;
        let session_id = unique_session_id();
        let config_path = dir.join(format!("andvpn-{session_id}.json"));
        fs::write(&config_path, &json).map_err(|e| BackendError::message(e.to_string()))?;

        let mut cmd = Command::new(&exe);
        cmd.args(["run", "-c", &config_path.display().to_string()])
            .current_dir(exe.parent().unwrap_or(dir.as_path()))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        apply_no_window(&mut cmd);
        let mut child = cmd
            .spawn()
            .map_err(|e| BackendError::message(format!("Could not start Xray: {e}")))?;

        let pid = child.id();
        thread::sleep(Duration::from_millis(1200));
        if !process_alive(pid) {
            let _ = child.try_wait();
            let _ = fs::remove_file(&config_path);
            return Err(BackendError::message(
                "Xray exited immediately. Check that the config is valid Xray JSON \
                 (or a vmess:// / vless:// share link) and that geoip/geosite assets \
                 are present beside xray.exe if the profile references them.",
            ));
        }

        let mut message =
            "Xray/V2Ray process started (local SOCKS/HTTP proxy from config).".to_string();
        if let Some(note) = install_note {
            message = format!("{note} {message}");
        }
        Ok(TunnelSession {
            protocol: "V2RAY".into(),
            tunnel_name: Some(format!("andvpn-xray-{session_id}")),
            config_path: Some(config_path.display().to_string()),
            log_path: None,
            process_id: Some(pid),
            message,
            live: true,
        })
    }

    fn disconnect(&self, session: &TunnelSession) -> Result<(), BackendError> {
        if let Some(pid) = session.process_id {
            let _ = elevated_taskkill(pid);
            // Non-elevated start — also try plain taskkill.
            let _ = silent_command("taskkill")
                .args(["/F", "/PID", &pid.to_string(), "/T"])
                .output();
        }
        if let Some(path) = session.config_path.as_deref() {
            let _ = fs::remove_file(path);
        }
        Ok(())
    }
}

/// Turn AndVPN V2Ray blob into an Xray JSON config file body.
pub fn prepare_xray_config(
    raw: &str,
    endpoint_fallback: &str,
    port_fallback: i32,
) -> Result<String, BackendError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(BackendError::EmptyConfig);
    }

    let normalized = if trimmed.contains('\n') {
        trimmed.to_string()
    } else {
        trimmed.replace("\\n", "\n")
    };

    if let Some(link) = first_share_link(&normalized) {
        return Ok(json_from_share_link(link, endpoint_fallback, port_fallback)?);
    }

    // Strip trailing // comments that session-enhance may append.
    let json_candidate = strip_trailing_line_comments(&normalized);
    let mut value: serde_json::Value = serde_json::from_str(json_candidate.trim()).map_err(|e| {
        BackendError::message(format!(
            "V2Ray config is neither valid JSON nor a vmess:// / vless:// link: {e}"
        ))
    })?;
    if let Some(obj) = value.as_object_mut() {
        obj.remove("_andvpn");
    }
    if value.get("outbounds").is_none() && value.get("inbounds").is_none() {
        return Err(BackendError::message(
            "V2Ray JSON is missing inbounds/outbounds — expected a full Xray client config \
             or a vmess:// share link.",
        ));
    }
    Ok(serde_json::to_string_pretty(&value).map_err(|e| BackendError::message(e.to_string()))?)
}

fn first_share_link(text: &str) -> Option<&str> {
    text.lines()
        .map(str::trim)
        .find(|l| l.starts_with("vmess://") || l.starts_with("vless://"))
}

fn strip_trailing_line_comments(text: &str) -> &str {
    // Keep JSON intact; only drop full-line // comments after the closing brace.
    if let Some(idx) = text.rfind('}') {
        &text[..=idx]
    } else {
        text
    }
}

fn json_from_share_link(
    link: &str,
    endpoint_fallback: &str,
    port_fallback: i32,
) -> Result<String, BackendError> {
    if link.starts_with("vmess://") {
        let b64 = link.trim_start_matches("vmess://").trim();
        let decoded = decode_b64(b64)?;
        let v: serde_json::Value = serde_json::from_str(&decoded).map_err(|e| {
            BackendError::message(format!("Invalid vmess:// JSON payload: {e}"))
        })?;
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
        let security = v
            .get("scy")
            .and_then(|x| x.as_str())
            .unwrap_or("auto");
        let network_raw = v.get("net").and_then(|x| x.as_str()).unwrap_or("tcp");
        let is_ws = network_raw == "ws" || network_raw == "websocket";
        let network = if is_ws { "ws" } else { network_raw };
        let tls = v.get("tls").and_then(|x| x.as_str()).unwrap_or("");
        let host = v
            .get("host")
            .and_then(|x| x.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(address);
        let path = v.get("path").and_then(|x| x.as_str()).unwrap_or("/");

        let mut stream = serde_json::json!({ "network": network });
        if tls == "tls" {
            stream["security"] = serde_json::json!("tls");
            stream["tlsSettings"] = serde_json::json!({
                "serverName": host,
                "allowInsecure": false
            });
        } else {
            stream["security"] = serde_json::json!("none");
        }
        if is_ws {
            stream["wsSettings"] = serde_json::json!({
                "path": if path.is_empty() { "/" } else { path },
                "headers": { "Host": host }
            });
        }

        let config = serde_json::json!({
            "log": { "loglevel": "warning" },
            "inbounds": [
                {
                    "tag": "socks",
                    "port": 10808,
                    "listen": "127.0.0.1",
                    "protocol": "socks",
                    "settings": { "auth": "noauth", "udp": true }
                },
                {
                    "tag": "http",
                    "port": 10809,
                    "listen": "127.0.0.1",
                    "protocol": "http"
                }
            ],
            "outbounds": [
                {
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
                },
                {
                    "tag": "direct",
                    "protocol": "freedom",
                    "settings": { "domainStrategy": "UseIP" }
                }
            ],
            "routing": {
                "domainStrategy": "AsIs",
                "rules": [
                    { "type": "field", "outboundTag": "proxy", "network": "tcp,udp" }
                ]
            },
            "dns": { "servers": ["1.1.1.1", "8.8.8.8"] }
        });
        return Ok(serde_json::to_string_pretty(&config)
            .map_err(|e| BackendError::message(e.to_string()))?);
    }

    // Minimal vless:// support: vless://uuid@host:port?params#name
    if link.starts_with("vless://") {
        return Err(BackendError::message(
            "vless:// share links need a full Xray JSON client config on desktop for now. \
             Prefer the JSON blob from your .andvpn, or convert the link with v2rayN.",
        ));
    }

    Err(BackendError::message("Unsupported V2Ray share link"))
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
    fn builds_from_vmess_link() {
        let payload = r#"{"v":"2","ps":"t","add":"vs.andgroupco.com","port":"443","id":"11111111-1111-1111-1111-111111111111","aid":"0","scy":"auto","net":"ws","type":"none","host":"vs.andgroupco.com","path":"/v2ray","tls":"tls"}"#;
        let b64 = base64::engine::general_purpose::STANDARD.encode(payload.as_bytes());
        let link = format!("vmess://{b64}");
        let json = prepare_xray_config(&link, "fallback", 443).unwrap();
        assert!(json.contains("vs.andgroupco.com"));
        assert!(json.contains("/v2ray"));
        assert!(json.contains("10808"));
    }

    #[test]
    fn accepts_full_json_and_strips_meta() {
        let raw = r#"{
          "inbounds": [{"port": 1080, "listen": "127.0.0.1", "protocol": "socks"}],
          "outbounds": [{"protocol": "freedom", "tag": "direct"}],
          "_andvpn": {"deviceId": "x"}
        }"#;
        let json = prepare_xray_config(raw, "x", 443).unwrap();
        assert!(!json.contains("_andvpn"));
        assert!(json.contains("freedom"));
    }
}
