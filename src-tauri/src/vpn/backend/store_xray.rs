//! The Xray configuration the tunnel extension runs: traffic comes in from the
//! system tunnel and leaves through the profile's server. Mirrors
//! `lib/vpn/xray_config.dart` in the phone app.

use super::{BackendError, ConnectParams};
use crate::vpn::xray_config::prepare_xray_config_with_optional_stats_port;
use serde_json::{json, Value};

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
    let tunnel = json!({
        "log": { "loglevel": "warning" },
        "dns": { "servers": ["1.1.1.1"] },
        "inbounds": [{
            "tag": "tun",
            "protocol": "tun",
            "settings": { "name": "utun", "MTU": 1500, "userLevel": 8 },
            "sniffing": { "enabled": true, "destOverride": ["http", "tls"] },
        }],
        "outbounds": [proxy],
        "routing": {
            "domainStrategy": "AsIs",
            "rules": [{ "type": "field", "outboundTag": "proxy", "network": "tcp,udp" }],
        },
    });
    Ok(TunnelConfig {
        json: tunnel.to_string(),
        host,
        port,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(value["outbounds"].as_array().unwrap().len(), 1);
    }
}
