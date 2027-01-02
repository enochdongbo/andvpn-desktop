//! The Xray configuration the tunnel extension runs: traffic comes in from the
//! system tunnel and leaves through the profile's server. Mirrors
//! `lib/vpn/xray_config.dart` in the phone app.

use super::{BackendError, ConnectParams};
use crate::vpn::xray_config::prepare_xray_config_with_optional_stats_port;
use serde_json::{json, Value};
use std::net::{IpAddr, ToSocketAddrs};

pub struct TunnelConfig {
    pub json: String,
    pub host: String,
    pub port: u16,
}

pub fn tunnel_config(params: &ConnectParams) -> Result<TunnelConfig, BackendError> {
    // The local proxy ports are thrown away with the inbounds below.
    let prepared = prepare_xray_config_with_optional_stats_port(
        &params.config,
        &params.endpoint,
        params.port,
        10808,
        10809,
        None,
    )?;
    let full: Value = serde_json::from_str(&prepared.json)
        .map_err(|e| BackendError::message(format!("Could not prepare V2Ray: {e}")))?;
    let proxy = full["outbounds"]
        .as_array()
        .and_then(|all| {
            all.iter().find(|one| {
                let protocol = one["protocol"].as_str().unwrap_or_default();
                !matches!(protocol, "" | "freedom" | "blackhole" | "dns")
            })
        })
        .ok_or_else(|| BackendError::message("The V2Ray profile has no server."))?;
    let settings = &proxy["settings"];
    let server = [&settings["vnext"][0], &settings["servers"][0]]
        .into_iter()
        .find(|one| one["address"].is_string())
        .ok_or_else(|| BackendError::message("The V2Ray profile has no server address."))?;
    let host = server["address"].as_str().unwrap_or_default().to_string();
    let port = server["port"]
        .as_u64()
        .and_then(|p| u16::try_from(p).ok())
        .filter(|p| *p > 0)
        .ok_or_else(|| BackendError::message("The V2Ray profile has no server port."))?;

    let mut proxy = proxy.clone();
    proxy["tag"] = json!("proxy");
    pin_address(&mut proxy, &host);
    let tunnel = json!({
        "log": { "loglevel": "warning" },
        // The server has no IPv6, yet the tunnel accepts an IPv6 connection at
        // once, so apps would wait on it. Names get IPv4 answers only.
        "dns": { "servers": ["tcp://1.1.1.1"], "queryStrategy": "UseIPv4" },
        "inbounds": [{
            "tag": "tun",
            "protocol": "tun",
            "settings": { "name": "utun", "MTU": 1500, "userLevel": 8 },
            "sniffing": { "enabled": true, "destOverride": ["http", "tls"] },
        }],
        "outbounds": [proxy, { "protocol": "dns", "tag": "dns-out" }],
        "routing": {
            "domainStrategy": "AsIs",
            "rules": [
                { "type": "field", "inboundTag": ["tun"], "port": "53", "outboundTag": "dns-out" },
                { "type": "field", "outboundTag": "proxy", "network": "tcp,udp" },
            ],
        },
    });
    Ok(TunnelConfig {
        json: tunnel.to_string(),
        host,
        port,
    })
}

/// Puts the server's address in place of its name: the first one the system
/// gives, which also works on IPv6-only networks. Looked up later, from
/// inside the tunnel, the name could only be answered through that same server.
/// The name stays wherever the server expects to be called by it.
fn pin_address(proxy: &mut Value, host: &str) {
    if host.parse::<IpAddr>().is_ok() {
        return;
    }
    let Some(address) = (host, 0)
        .to_socket_addrs()
        .ok()
        .and_then(|mut all| all.next())
    else {
        return;
    };
    let address = json!(address.ip().to_string());
    for list in ["vnext", "servers"] {
        if proxy["settings"][list][0]["address"].is_string() {
            proxy["settings"][list][0]["address"] = address.clone();
        }
    }
    let Some(stream) = proxy["streamSettings"].as_object_mut() else {
        return;
    };
    let security = stream
        .get("security")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if security == "tls" || security == "reality" {
        let tls = stream
            .entry(format!("{security}Settings"))
            .or_insert_with(|| json!({}));
        if tls["serverName"].as_str().unwrap_or_default().is_empty() {
            tls["serverName"] = json!(host);
        }
    }
    if stream.get("network").and_then(Value::as_str) == Some("ws") {
        let ws = stream.entry("wsSettings").or_insert_with(|| json!({}));
        if ws["headers"]["Host"].as_str().unwrap_or_default().is_empty() {
            ws["headers"]["Host"] = json!(host);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_named_server_is_pinned_and_still_called_by_name() {
        let mut proxy = json!({
            "settings": { "vnext": [{ "address": "localhost", "port": 443 }] },
            "streamSettings": { "network": "ws", "security": "tls" },
        });
        pin_address(&mut proxy, "localhost");
        let address = proxy["settings"]["vnext"][0]["address"].as_str().unwrap();
        assert!(address.parse::<IpAddr>().unwrap().is_loopback());
        assert_eq!(proxy["streamSettings"]["tlsSettings"]["serverName"], "localhost");
        assert_eq!(proxy["streamSettings"]["wsSettings"]["headers"]["Host"], "localhost");
    }

    #[test]
    fn share_link_becomes_a_tunnel_config() {
        let params = ConnectParams {
            protocol: "V2RAY".into(),
            config: "vless://11111111-2222-3333-4444-555555555555@vpn.example:443?security=tls&type=ws".into(),
            endpoint: "fallback.example".into(),
            port: 1,
        };
        let tunnel = tunnel_config(&params).unwrap();
        assert_eq!((tunnel.host.as_str(), tunnel.port), ("vpn.example", 443));
        let value: Value = serde_json::from_str(&tunnel.json).unwrap();
        assert_eq!(value["inbounds"][0]["protocol"], "tun");
        assert_eq!(value["outbounds"][0]["tag"], "proxy");
        assert_eq!(value["dns"]["queryStrategy"], "UseIPv4");
    }
}
