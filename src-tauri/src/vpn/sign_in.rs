//! Profiles are fetched once, at import. An older one can lack the sign-in
//! details the site has added since, so ask again before giving up on it.
//! Mirrors `lib/services/profile_refresh.dart` in the phone app.

use super::config_import::resolve_manifest;
use super::models::{AndVpnConfig, AndVpnManifest, ConnectRequest};
use super::VpnManager;
use serde_json::json;

/// The site writes this into every profile that carries sign-in details.
const SIGN_IN_MARK: &str = "andvpn-login:v1";

fn lacks_sign_in(protocol: &str, config: &str) -> bool {
    let protocol = protocol.trim().to_ascii_uppercase();
    matches!(protocol.as_str(), "IPSEC" | "OPENCONNECT" | "SOFTETHER")
        && !config.contains(SIGN_IN_MARK)
}

fn fetch_again(saved: &AndVpnConfig) -> Option<AndVpnConfig> {
    let manifest: AndVpnManifest = serde_json::from_value(json!({
        "version": saved.version,
        "deviceId": saved.device_id,
        "deviceName": saved.device_name,
        "ipAddress": "",
        "activeProtocol": saved.active_protocol,
        "connection": {
            "fetchUrl": saved.connection.fetch_url.as_deref()?,
            "fetchToken": saved.connection.fetch_token.as_deref()?,
            "sessionEndpoint": saved.connection.session_endpoint,
            "clientType": saved.connection.client_type,
        },
    }))
    .ok()?;
    let mut fresh = resolve_manifest(&manifest).ok()?;
    // Keep the name the person gave it.
    fresh.device_name = saved.device_name.clone();
    Some(fresh)
}

/// The request with freshly fetched settings, when the saved ones are too old.
pub fn with_sign_in(manager: &VpnManager, mut request: ConnectRequest) -> ConnectRequest {
    let config = request.config.as_deref().unwrap_or_default();
    if !lacks_sign_in(&request.protocol, config) {
        return request;
    }
    let profiles = manager.profiles();
    let Some(saved) = profiles
        .profiles
        .iter()
        .find(|p| Some(p.device_id.as_str()) == request.device_id.as_deref())
    else {
        return request;
    };
    let Some(fresh) = fetch_again(saved) else {
        return request;
    };
    let entry = fresh
        .protocols
        .iter()
        .find(|e| e.protocol.eq_ignore_ascii_case(&request.protocol))
        .cloned();
    manager.add_profile(fresh);
    if let Some(entry) = entry {
        request.config = Some(entry.config);
        request.endpoint = entry.endpoint;
        request.port = entry.port;
    }
    request
}

#[cfg(test)]
mod tests {
    use super::lacks_sign_in;

    #[test]
    fn only_sign_in_types_without_the_mark_are_fetched_again() {
        assert!(lacks_sign_in("SoftEther", "old profile"));
        assert!(!lacks_sign_in("SOFTETHER", "# andvpn-login:v1"));
        assert!(!lacks_sign_in("WIREGUARD", "old profile"));
    }
}
