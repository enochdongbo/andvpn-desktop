//! .andvpn import — v1 embedded multi-protocol configs + v2 manifest hydration.
//! Mirrors Windows `ConfigImportService` / Android `ConfigService`.

use super::models::{
    AndVpnConfig, AndVpnConnectionMeta, AndVpnManifest, AndVpnProtocolEntry, AndVpnServerInfo,
    BASE_URL, CONFIG_VERSION, MANIFEST_VERSION, USER_AGENT,
};
use super::protocols::DESKTOP_FETCH_PROTOCOLS;
use serde::Deserialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ImportError {
    #[error("{0}")]
    Message(String),
    #[error("Empty import")]
    Empty,
    #[error("Unsupported config version {0}")]
    Version(i32),
    #[error("Invalid AndVPN config")]
    Invalid,
    #[error("Could not decode andvpn:// payload")]
    BadBase64,
    #[error("Manifest fetch failed: {0}")]
    Fetch(String),
}

pub enum ImportOutcome {
    Config(AndVpnConfig),
    Manifest(AndVpnManifest),
}

/// Resolved import ready for the UI / VpnManager.
#[derive(Debug, Clone)]
pub struct ParsedImport {
    pub config: AndVpnConfig,
    pub source: String,
}

/// Full import path used by `vpn_import_config`: raw WG/OVPN wrap, v1 JSON,
/// or v2 manifest + HTTPS hydrate.
pub fn parse_and_resolve(raw: &str) -> Result<ParsedImport, ImportError> {
    parse_and_resolve_with_hint(raw, None)
}

pub fn parse_and_resolve_with_hint(raw: &str, format_hint: Option<&str>) -> Result<ParsedImport, ImportError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ImportError::Empty);
    }

    if let Some(hint) = format_hint.map(|value| value.to_ascii_lowercase()) {
        return match hint.as_str() {
            "wireguard" => {
                if !looks_like_wireguard(trimmed) || trimmed.starts_with('{') {
                    return Err(ImportError::Message("This file is not a WireGuard configuration.".into()));
                }
                Ok(ParsedImport {
                    config: wrap_wireguard_conf(trimmed),
                    source: "wireguard-conf".into(),
                })
            }
            "openvpn" => {
                if !looks_like_openvpn(trimmed) || trimmed.starts_with('{') {
                    return Err(ImportError::Message("This file is not an OpenVPN profile.".into()));
                }
                Ok(ParsedImport {
                    config: wrap_openvpn_conf(trimmed),
                    source: "openvpn-conf".into(),
                })
            }
            "andvpn" => match parse_json_local(trimmed)? {
                ImportOutcome::Config(cfg) => Ok(ParsedImport {
                    config: cfg,
                    source: "andvpn-v1".into(),
                }),
                ImportOutcome::Manifest(manifest) => Ok(ParsedImport {
                    config: resolve_manifest(&manifest)?,
                    source: "andvpn-manifest-v2".into(),
                }),
            },
            _ => Err(ImportError::Message("Unsupported import format selection.".into())),
        };
    }

    if looks_like_wireguard(trimmed) && !trimmed.starts_with('{') {
        return Ok(ParsedImport {
            config: wrap_wireguard_conf(trimmed),
            source: "wireguard-conf".into(),
        });
    }

    if looks_like_openvpn(trimmed) && !trimmed.starts_with('{') {
        return Ok(ParsedImport {
            config: wrap_openvpn_conf(trimmed),
            source: "openvpn-conf".into(),
        });
    }

    match parse_json_local(trimmed)? {
        ImportOutcome::Config(cfg) => Ok(ParsedImport {
            config: cfg,
            source: "andvpn-v1".into(),
        }),
        ImportOutcome::Manifest(manifest) => Ok(ParsedImport {
            config: resolve_manifest(&manifest)?,
            source: "andvpn-manifest-v2".into(),
        }),
    }
}

/// Parse local JSON / andvpn:// without network. Manifests are returned for hydration.
pub fn parse_json_local(raw: &str) -> Result<ImportOutcome, ImportError> {
    let trimmed = raw.trim();
    let json = if trimmed.starts_with('{') {
        trimmed.to_string()
    } else {
        decode_andvpn_uri(trimmed)?
    };

    #[derive(Deserialize)]
    struct Peek {
        version: Option<i32>,
        format: Option<String>,
    }
    let peek: Peek = serde_json::from_str(&json)
        .map_err(|e| ImportError::Message(format!("JSON parse error: {e}")))?;

    let is_manifest = peek.version == Some(MANIFEST_VERSION)
        || peek.format.as_deref() == Some("andvpn-manifest");

    if is_manifest {
        let manifest: AndVpnManifest = serde_json::from_str(&json)
            .map_err(|e| ImportError::Message(format!("Manifest decode failed: {e}")))?;
        return Ok(ImportOutcome::Manifest(manifest));
    }

    let cfg: AndVpnConfig = serde_json::from_str(&json)
        .map_err(|e| ImportError::Message(format!("Config decode failed: {e}")))?;
    if cfg.version != CONFIG_VERSION {
        return Err(ImportError::Version(cfg.version));
    }
    if cfg.device_id.is_empty() || cfg.protocols.is_empty() {
        return Err(ImportError::Invalid);
    }
    Ok(ImportOutcome::Config(cfg))
}

/// HTTPS hydrate — same candidate URL order as Windows/Android.
pub fn resolve_manifest(manifest: &AndVpnManifest) -> Result<AndVpnConfig, ImportError> {
    let token = &manifest.connection.fetch_token;
    let fetch_url = &manifest.connection.fetch_url;
    if token.is_empty() || fetch_url.is_empty() {
        return Err(ImportError::Fetch(
            "Manifest missing fetchUrl/fetchToken".into(),
        ));
    }

    let protocols = DESKTOP_FETCH_PROTOCOLS.join(",");
    let candidates = [
        append_query(
            fetch_url,
            &[
                ("token", token),
                ("protocols", &protocols),
                ("clientType", "desktop"),
            ],
        ),
        append_query(fetch_url, &[("token", token), ("protocols", &protocols)]),
        append_query(fetch_url, &[("token", token), ("clientType", "desktop")]),
        append_query(fetch_url, &[("token", token)]),
    ];

    let client = reqwest::blocking::Client::builder()
        .user_agent(USER_AGENT)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(45))
        .build()
        .map_err(|e| ImportError::Fetch(e.to_string()))?;

    let mut last_err = ImportError::Fetch("Failed to fetch config from server".into());
    for (i, url) in candidates.iter().enumerate() {
        match client.get(url).header("Accept", "application/json").send() {
            Ok(res) => {
                let status = res.status().as_u16();
                let body = res.text().unwrap_or_default();
                if matches!(status, 301 | 302 | 307 | 308) {
                    last_err = ImportError::Fetch(format!(
                        "Server returned {status} redirect. Ensure the app can reach the VPN API without auth."
                    ));
                    if i + 1 < candidates.len() {
                        continue;
                    }
                    return Err(last_err);
                }
                if !(200..300).contains(&status) {
                    last_err = ImportError::Fetch(http_error_detail(status, &body));
                    if i + 1 < candidates.len() {
                        continue;
                    }
                    return Err(last_err);
                }
                let mut cfg: AndVpnConfig = serde_json::from_str(&body).map_err(|e| {
                    ImportError::Fetch(format!("Resolved config decode failed: {e}"))
                })?;
                if cfg.version != CONFIG_VERSION {
                    return Err(ImportError::Version(cfg.version));
                }
                cfg.connection.fetch_url = Some(manifest.connection.fetch_url.clone());
                if cfg.connection.fetch_token.is_none() {
                    cfg.connection.fetch_token = Some(manifest.connection.fetch_token.clone());
                }
                return Ok(cfg);
            }
            Err(e) => {
                last_err = ImportError::Fetch(e.to_string());
                if i + 1 >= candidates.len() {
                    return Err(last_err);
                }
            }
        }
    }
    Err(last_err)
}

fn http_error_detail(status: u16, body: &str) -> String {
    match status {
        401 => "Config link expired. Re-download from the dashboard.".into(),
        403 => "Access denied for this config token. Re-download the .andvpn file.".into(),
        404 => "Device not found.".into(),
        _ => {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(body) {
                if let Some(err) = v.get("error").and_then(|x| x.as_str()) {
                    return format!("Server returned {status}: {err}");
                }
            }
            format!("Server returned {status}")
        }
    }
}

fn append_query(base: &str, pairs: &[(&str, &str)]) -> String {
    let mut url = base.to_string();
    let sep = if url.contains('?') { '&' } else { '?' };
    let encoded: Vec<String> = pairs
        .iter()
        .map(|(k, v)| format!("{}={}", urlencoding_lite(k), urlencoding_lite(v)))
        .collect();
    url.push(sep);
    url.push_str(&encoded.join("&"));
    url
}

fn urlencoding_lite(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn decode_andvpn_uri(raw: &str) -> Result<String, ImportError> {
    use base64::Engine;
    let prefix = "andvpn://";
    let payload = if raw.to_ascii_lowercase().starts_with(prefix) {
        raw[prefix.len()..].replace([' ', '\r', '\n'], "")
    } else {
        raw.replace([' ', '\r', '\n'], "")
    };
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload.as_bytes())
        .or_else(|_| base64::engine::general_purpose::URL_SAFE.decode(payload.as_bytes()))
        .or_else(|_| {
            let std = payload.replace('-', "+").replace('_', "/");
            let padded = match std.len() % 4 {
                2 => format!("{std}=="),
                3 => format!("{std}="),
                _ => std,
            };
            base64::engine::general_purpose::STANDARD.decode(padded.as_bytes())
        })
        .map_err(|_| ImportError::BadBase64)?;
    String::from_utf8(bytes).map_err(|_| ImportError::BadBase64)
}

fn looks_like_wireguard(text: &str) -> bool {
    let upper = text.to_ascii_uppercase();
    upper.contains("[INTERFACE]") && upper.contains("[PEER]")
}

fn looks_like_openvpn(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("client") && (lower.contains("remote ") || lower.contains("<ca>"))
}

/// AmneziaWG profiles are wg-quick files with a few more `[Interface]` values.
pub fn is_amneziawg_config(conf: &str) -> bool {
    conf.lines().any(|line| {
        line.split_once('=').is_some_and(|(key, _)| {
            ["Jc", "Jmin", "Jmax", "S1", "S2", "H1"]
                .iter()
                .any(|name| key.trim().eq_ignore_ascii_case(name))
        })
    })
}

fn wrap_wireguard_conf(conf: &str) -> AndVpnConfig {
    let endpoint_line = conf.lines().find_map(|l| {
        let t = l.trim();
        if t.to_ascii_lowercase().starts_with("endpoint") {
            t.split('=').nth(1).map(|s| s.trim().to_string())
        } else {
            None
        }
    });
    let endpoint_raw = endpoint_line.unwrap_or_else(|| "wireguard.local:51820".into());
    let (host, port) = match endpoint_raw.rsplit_once(':') {
        Some((h, p)) => (
            h.trim_matches(|c| c == '[' || c == ']').to_string(),
            p.parse().unwrap_or(51820),
        ),
        None => (endpoint_raw, 51820),
    };
    let (id, name) = if is_amneziawg_config(conf) {
        ("AMNEZIAWG", "WireGuard Plus")
    } else {
        ("WIREGUARD", "WireGuard")
    };
    wrap_single(id, name, conf, &host, port, "udp")
}

fn wrap_openvpn_conf(conf: &str) -> AndVpnConfig {
    let mut host = "openvpn.local".to_string();
    let mut port = 1194;
    for line in conf.lines() {
        let parts: Vec<_> = line.split_whitespace().collect();
        if parts.len() >= 2 && parts[0].eq_ignore_ascii_case("remote") {
            host = parts[1].to_string();
            if let Some(p) = parts.get(2).and_then(|x| x.parse().ok()) {
                port = p;
            }
            break;
        }
    }
    wrap_single("OPENVPN", "OpenVPN", conf, &host, port, "tcp")
}

fn wrap_single(
    protocol: &str,
    display: &str,
    conf: &str,
    host: &str,
    port: i32,
    transport: &str,
) -> AndVpnConfig {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    AndVpnConfig {
        version: CONFIG_VERSION,
        device_id: format!("local-{}-{stamp}", protocol.to_ascii_lowercase()),
        device_name: format!("Imported {display}"),
        ip_address: String::new(),
        created_at: None,
        expires_at: None,
        active_protocol: protocol.into(),
        protocols: vec![AndVpnProtocolEntry {
            protocol: protocol.into(),
            display_name: display.into(),
            config: conf.trim().into(),
            transport: transport.into(),
            port,
            endpoint: host.into(),
            supports_qr: false,
            speed_rating: 5,
            security_rating: 5,
            best_for: vec!["desktop".into()],
            recommended: Some(true),
        }],
        servers: vec![AndVpnServerInfo {
            id: format!("imported-{}", protocol.to_ascii_lowercase()),
            name: format!("Imported {display}"),
            location: host.into(),
            region: "imported".into(),
            flag: "zz".into(),
            endpoint: Some(host.into()),
            load: 0,
            protocols: vec![protocol.into()],
            is_current: true,
        }],
        connection: AndVpnConnectionMeta {
            session_endpoint: format!("{BASE_URL}/api/vpn/session"),
            heartbeat_interval: 60,
            client_type: "andvpn-app".into(),
            fetch_url: None,
            fetch_token: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_resolve_wg_conf() {
        let raw = "[Interface]\nPrivateKey=abc\n[Peer]\nPublicKey=def\nEndpoint=1.2.3.4:51820\n";
        let parsed = parse_and_resolve(raw).unwrap();
        assert_eq!(parsed.source, "wireguard-conf");
        assert_eq!(parsed.config.active_protocol, "WIREGUARD");
    }

    #[test]
    fn format_hint_forces_selected_wireguard_type() {
        let raw = "[Interface]\nPrivateKey=abc\n[Peer]\nPublicKey=def\nEndpoint=1.2.3.4:51820\n";
        let parsed = parse_and_resolve_with_hint(raw, Some("wireguard")).unwrap();
        assert_eq!(parsed.source, "wireguard-conf");
        assert_eq!(parsed.config.active_protocol, "WIREGUARD");

        let error = parse_and_resolve_with_hint("client\nremote vpn.example.com 443", Some("wireguard"));
        assert!(error.is_err());
    }

    #[test]
    fn conf_with_disguise_values_is_wireguard_plus() {
        let raw = "[Interface]\nPrivateKey=abc\nJc = 5\nS1 = 20\nH1 = 7\n[Peer]\nPublicKey=def\nEndpoint=1.2.3.4:51830\n";
        for parsed in [
            parse_and_resolve(raw).unwrap(),
            parse_and_resolve_with_hint(raw, Some("wireguard")).unwrap(),
        ] {
            assert_eq!(parsed.config.active_protocol, "AMNEZIAWG");
            assert_eq!(parsed.config.protocols[0].port, 51830);
        }
    }

    #[test]
    fn format_hint_forces_selected_openvpn_type() {
        let raw = "client\nremote vpn.example.com 443\n";
        let parsed = parse_and_resolve_with_hint(raw, Some("openvpn")).unwrap();
        assert_eq!(parsed.source, "openvpn-conf");
        assert_eq!(parsed.config.active_protocol, "OPENVPN");

        let error = parse_and_resolve_with_hint("plain text", Some("openvpn"));
        assert!(error.is_err());
    }

    #[test]
    fn parses_multi_protocol_v1() {
        let json = r#"{
          "version": 1,
          "deviceId": "dev-1",
          "deviceName": "Test",
          "ipAddress": "10.0.0.2",
          "activeProtocol": "OPENVPN",
          "protocols": [
            {
              "protocol": "OPENVPN",
              "displayName": "OpenVPN",
              "config": "client",
              "transport": "tcp",
              "port": 443,
              "endpoint": "vpn.example.com",
              "supportsQR": false,
              "speedRating": 3,
              "securityRating": 5,
              "bestFor": []
            },
            {
              "protocol": "WIREGUARD",
              "displayName": "WireGuard",
              "config": "[Interface]\n[Peer]\n",
              "transport": "udp",
              "port": 51820,
              "endpoint": "vpn.example.com",
              "supportsQR": true,
              "speedRating": 5,
              "securityRating": 5,
              "bestFor": []
            }
          ],
          "servers": [],
          "connection": {
            "sessionEndpoint": "https://vpn.andgroupco.com/api/vpn/session",
            "heartbeatInterval": 60,
            "clientType": "andvpn-app"
          }
        }"#;
        match parse_json_local(json).unwrap() {
            ImportOutcome::Config(cfg) => {
                assert_eq!(cfg.protocols.len(), 2);
                assert_eq!(cfg.active_protocol, "OPENVPN");
            }
            ImportOutcome::Manifest(_) => panic!("expected v1 config"),
        }
    }
}
