//! Shared Xray / V2Ray config preparation (JSON + vmess:// / vless://).
//! Used by Windows and Unix backends. No process spawn / system proxy here.

use crate::vpn::backend::BackendError;
use base64::Engine as _;
use std::net::TcpListener;
use std::path::Path;

pub const DEFAULT_SOCKS_PORT: u16 = 10808;
pub const DEFAULT_HTTP_PORT: u16 = 10809;
pub const DEFAULT_STATS_API_PORT: u16 = 10085;

#[derive(Debug, Clone)]
pub struct PreparedXrayConfig {
    pub json: String,
    pub http_port: u16,
    pub stats_api_port: Option<u16>,
    #[allow(dead_code)]
    pub socks_port: u16,
    pub has_proxy_outbound: bool,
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

pub fn prepare_xray_config_with_stats_port(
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

pub fn prepare_xray_config_with_optional_stats_port(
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

pub fn supports_xray_stats_api(executable: &Path) -> bool {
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
            raw, "x", 443, 18088, 18089, None,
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
}
