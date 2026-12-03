//! Windows IKEv2 / IPSec via built-in RAS (`Add-VpnConnection` + `rasdial`).
//! Mirrors `andvpn-windows` `ProtocolTunnelService.Ikev2`.
//! Accepts JSON `{server,username,password,psk?}` or Apple mobileconfig XML.

use super::windows_common::{json_string_prop, ps_single_quoted, run_powershell};
use super::{BackendError, ConnectParams, TunnelSession, VpnBackend};

const CONNECTION_NAME: &str = "AndVPN-IKEv2";

#[derive(Default)]
pub struct WindowsIkev2Backend;

#[derive(Debug, Clone)]
struct Ikev2Creds {
    host: String,
    username: String,
    password: String,
    psk: Option<String>,
}

impl VpnBackend for WindowsIkev2Backend {
    fn connect(&self, params: &ConnectParams) -> Result<TunnelSession, BackendError> {
        let creds = parse_ikev2_config(&params.config, &params.endpoint)?;
        if creds.host.is_empty() {
            return Err(BackendError::message(
                "IKEv2 configuration has no server endpoint.",
            ));
        }

        let name = ps_single_quoted(CONNECTION_NAME);
        let host = ps_single_quoted(&creds.host);
        let user = ps_single_quoted(&creds.username);
        let pass = ps_single_quoted(&creds.password);

        let script = if let Some(ref psk) = creds.psk {
            let psk_q = ps_single_quoted(psk);
            // PSK path (mobileconfig SharedSecret / ikev2-psk). L2tpPsk is used by
            // some Windows builds for storing a shared secret on IKEv2 profiles.
            format!(
                "Remove-VpnConnection -Name {name} -Force -ErrorAction SilentlyContinue; \
                 Add-VpnConnection -Name {name} -ServerAddress {host} -TunnelType Ikev2 \
                   -EncryptionLevel Required -AuthenticationMethod Psk -L2tpPsk {psk_q} \
                   -RememberCredential:$false -Force -PassThru | Out-Null; \
                 rasdial.exe {name} {user} {pass}; \
                 if ($LASTEXITCODE -ne 0) {{ exit $LASTEXITCODE }}"
            )
        } else {
            format!(
                "Remove-VpnConnection -Name {name} -Force -ErrorAction SilentlyContinue; \
                 Add-VpnConnection -Name {name} -ServerAddress {host} -TunnelType Ikev2 \
                   -EncryptionLevel Required -AuthenticationMethod EAP \
                   -RememberCredential:$false -Force -PassThru | Out-Null; \
                 rasdial.exe {name} {user} {pass}; \
                 if ($LASTEXITCODE -ne 0) {{ exit $LASTEXITCODE }}"
            )
        };

        run_powershell(&script, true).map_err(|e| {
            BackendError::message(format!(
                "IKEv2 RAS connect failed ({e}). Windows RAS is built-in — check \
                 username/password (EAP) or PSK, and that UDP 500/4500 reach the server."
            ))
        })?;

        Ok(TunnelSession {
            protocol: "IPSEC".into(),
            tunnel_name: Some(CONNECTION_NAME.into()),
            config_path: None,
            log_path: None,
            process_id: None,
            message: "IKEv2 VPN profile connected via Windows RAS.".into(),
            live: true,
        })
    }

    fn disconnect(&self, _session: &TunnelSession) -> Result<(), BackendError> {
        let name = ps_single_quoted(CONNECTION_NAME);
        let script = format!(
            "rasdial.exe {name} /disconnect; \
             Remove-VpnConnection -Name {name} -Force -ErrorAction SilentlyContinue"
        );
        run_powershell(&script, false).map_err(|e| {
            BackendError::message(format!("IKEv2 disconnect failed: {e}"))
        })?;
        Ok(())
    }
}

fn parse_ikev2_config(raw: &str, endpoint_fallback: &str) -> Result<Ikev2Creds, BackendError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(BackendError::EmptyConfig);
    }
    let normalized = if trimmed.contains('\n') {
        trimmed.to_string()
    } else {
        trimmed.replace("\\n", "\n")
    };

    if normalized.trim_start().starts_with('{') {
        let host = {
            let s = json_string_prop(&normalized, "server", "");
            if s.is_empty() {
                json_string_prop(&normalized, "endpoint", endpoint_fallback)
            } else {
                s
            }
        };
        let host = host_only(&host);
        let username = json_string_prop(&normalized, "username", "");
        let password = json_string_prop(&normalized, "password", "");
        let psk = {
            let p = json_string_prop(&normalized, "psk", "");
            let p2 = json_string_prop(&normalized, "sharedSecret", "");
            let p3 = json_string_prop(&normalized, "SharedSecret", "");
            [p, p2, p3]
                .into_iter()
                .find(|s| !s.is_empty())
        };
        return Ok(Ikev2Creds {
            host,
            username,
            password,
            psk,
        });
    }

    // Apple mobileconfig / plist XML
    if normalized.contains("IKEv2") || normalized.contains("RemoteAddress") {
        let host = xml_string_after_key(&normalized, "RemoteAddress")
            .or_else(|| xml_string_after_key(&normalized, "ServerAddress"))
            .unwrap_or_else(|| endpoint_fallback.to_string());
        let username = xml_string_after_key(&normalized, "AuthName")
            .or_else(|| xml_string_after_key(&normalized, "LocalIdentifier"))
            .unwrap_or_default();
        let password = xml_string_after_key(&normalized, "AuthPassword").unwrap_or_default();
        let psk = xml_string_after_key(&normalized, "SharedSecret");
        return Ok(Ikev2Creds {
            host: host_only(&host),
            username,
            password,
            psk,
        });
    }

    Err(BackendError::message(
        "IKEv2 config must be JSON ({server,username,password}) or an Apple mobileconfig profile.",
    ))
}

fn host_only(raw: &str) -> String {
    let mut host = raw.trim().to_string();
    if let Some(stripped) = host.strip_prefix('[') {
        if let Some(end) = stripped.find(']') {
            return stripped[..end].to_string();
        }
    }
    if let Some((h, _)) = host.split_once(':') {
        if !h.is_empty() && !host.starts_with("http") {
            host = h.to_string();
        }
    }
    host.trim_start_matches("https://")
        .trim_start_matches("http://")
        .split('/')
        .next()
        .unwrap_or("")
        .to_string()
}

fn xml_string_after_key(xml: &str, key: &str) -> Option<String> {
    let needle = format!("<key>{key}</key>");
    let idx = xml.find(&needle)?;
    let after = &xml[idx + needle.len()..];
    let start = after.find("<string>")? + "<string>".len();
    let rest = &after[start..];
    let end = rest.find("</string>")?;
    Some(rest[..end].trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_json() {
        let c = parse_ikev2_config(
            r#"{"server":"vs.andgroupco.com","username":"u","password":"p"}"#,
            "fallback",
        )
        .unwrap();
        assert_eq!(c.host, "vs.andgroupco.com");
        assert_eq!(c.username, "u");
        assert!(c.psk.is_none());
    }

    #[test]
    fn parses_mobileconfig_psk() {
        let xml = r#"<?xml version="1.0"?>
        <dict>
          <key>RemoteAddress</key>
          <string>vs.andgroupco.com</string>
          <key>LocalIdentifier</key>
          <string>device1</string>
          <key>SharedSecret</key>
          <string>sekrit</string>
        </dict>"#;
        let c = parse_ikev2_config(xml, "x").unwrap();
        assert_eq!(c.host, "vs.andgroupco.com");
        assert_eq!(c.psk.as_deref(), Some("sekrit"));
        assert_eq!(c.username, "device1");
    }
}
