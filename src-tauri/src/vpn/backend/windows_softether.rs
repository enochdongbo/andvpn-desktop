//! Windows SoftEther via system `vpncmd.exe` (SoftEther VPN Client).
//! Accepts JSON `{account,hub,username,password,server}` or SoftEther `.vpn` text.

use super::windows_common::{
    find_executable, json_string_prop, quote_arg, temp_engine_dir, unique_session_id,
};
use super::{BackendError, ConnectParams, TunnelSession, VpnBackend};
use crate::vpn::win_process::silent_command;
use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

#[derive(Default)]
pub struct WindowsSoftEtherBackend;

#[derive(Debug, Clone)]
struct SoftEtherAccount {
    account: String,
    hub: String,
    username: String,
    password: String,
    host: String,
    port: i32,
}

impl VpnBackend for WindowsSoftEtherBackend {
    fn connect(&self, params: &ConnectParams) -> Result<TunnelSession, BackendError> {
        let exe = find_vpncmd().ok_or(BackendError::SoftEtherMissing)?;
        let account = parse_softether(&params.config, &params.endpoint, params.port)?;
        if account.host.is_empty() {
            return Err(BackendError::message(
                "SoftEther configuration has no server hostname.",
            ));
        }

        let server = format!("{}:{}", account.host, account.port);
        // SoftEther vpncmd command-line form (more reliable than stdin redirect).
        let create_args = format!(
            "localhost /CLIENT /CMD AccountCreate {} /SERVER:{} /HUB:{} /USERNAME:{} /NICNAME:VPN",
            quote_arg(&account.account),
            quote_arg(&server),
            quote_arg(&account.hub),
            quote_arg(&account.username)
        );
        let _ = run_vpncmd(&exe, &create_args);

        if !account.password.is_empty() {
            let pw_args = format!(
                "localhost /CLIENT /CMD AccountPasswordSet {} /PASSWORD:{} /TYPE:standard",
                quote_arg(&account.account),
                quote_arg(&account.password)
            );
            let _ = run_vpncmd(&exe, &pw_args);
        }

        let connect_args = format!(
            "localhost /CLIENT /CMD AccountConnect {}",
            quote_arg(&account.account)
        );
        run_vpncmd(&exe, &connect_args).map_err(|e| {
            BackendError::message(format!(
                "SoftEther AccountConnect failed ({e}). Ensure SoftEther VPN Client \
                 service is running and the hub/username/password are correct."
            ))
        })?;

        // Brief settle — vpncmd returns before the virtual NIC is fully up.
        thread::sleep(Duration::from_millis(1200));

        let dir = temp_engine_dir("SoftEther").map_err(|e| BackendError::message(e))?;
        let marker = dir.join(format!("andvpn-{}.account", unique_session_id()));
        let _ = fs::write(&marker, &account.account);

        Ok(TunnelSession {
            protocol: "SOFTETHER".into(),
            tunnel_name: Some(account.account.clone()),
            config_path: Some(marker.display().to_string()),
            log_path: None,
            process_id: None,
            xray_stats_api: None,
            message: "SoftEther client account connected.".into(),
            live: true,
        })
    }

    fn disconnect(&self, session: &TunnelSession) -> Result<(), BackendError> {
        let exe = find_vpncmd().ok_or(BackendError::SoftEtherMissing)?;
        let account = session
            .tunnel_name
            .clone()
            .unwrap_or_else(|| "AndVPN".into());
        let args = format!(
            "localhost /CLIENT /CMD AccountDisconnect {}",
            quote_arg(&account)
        );
        let _ = run_vpncmd(&exe, &args);
        if let Some(path) = session.config_path.as_deref() {
            let _ = fs::remove_file(path);
        }
        Ok(())
    }
}

fn find_vpncmd() -> Option<PathBuf> {
    find_executable(
        &["vpncmd.exe"],
        &[
            "SoftEther VPN Client",
            "SoftEtherVPN",
            r"SoftEther VPN Client\vpncmd",
            "SoftEther",
        ],
    )
}

fn run_vpncmd(exe: &std::path::Path, args: &str) -> Result<(), String> {
    // Prefer invoking vpncmd directly (no cmd.exe console). Fall back to
    // silent `cmd /C` only if the argv split would break SoftEther's CLI.
    let cmdline = format!("{} {}", quote_arg(&exe.display().to_string()), args);
    let output = silent_command("cmd")
        .args(["/C", &cmdline])
        .output()
        .map_err(|e| e.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        Err(format!(
            "vpncmd exited {}: {}{}",
            output.status,
            stderr.trim(),
            stdout.trim()
        ))
    }
}

fn parse_softether(
    raw: &str,
    endpoint_fallback: &str,
    port_fallback: i32,
) -> Result<SoftEtherAccount, BackendError> {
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
        let account = json_string_prop(&normalized, "account", "AndVPN");
        let hub = json_string_prop(&normalized, "hub", "VPN");
        let username = json_string_prop(&normalized, "username", "");
        let password = json_string_prop(&normalized, "password", "");
        let host = {
            let s = json_string_prop(&normalized, "server", "");
            if s.is_empty() {
                endpoint_fallback.to_string()
            } else {
                s
            }
        };
        let port =
            json_string_prop(&normalized, "port", "")
                .parse()
                .unwrap_or(if port_fallback > 0 {
                    port_fallback
                } else {
                    443
                });
        return Ok(SoftEtherAccount {
            account,
            hub,
            username,
            password,
            host: host_only(&host),
            port,
        });
    }

    // SoftEther .vpn / comment-header style from device-config.ts
    let account = se_field(&normalized, "AccountName")
        .or_else(|| comment_field(&normalized, "Username"))
        .unwrap_or_else(|| "AndVPN".into());
    let hub = se_field(&normalized, "HubName")
        .or_else(|| comment_field(&normalized, "Hub"))
        .unwrap_or_else(|| "VPN".into());
    let username = se_field(&normalized, "Username")
        .or_else(|| comment_field(&normalized, "Username"))
        .unwrap_or_else(|| account.clone());
    let password = se_field(&normalized, "HashedPassword")
        .or_else(|| comment_field(&normalized, "Password"))
        .unwrap_or_default();
    let host = se_field(&normalized, "Hostname")
        .or_else(|| comment_field(&normalized, "Server"))
        .unwrap_or_else(|| endpoint_fallback.to_string());
    let port = se_field(&normalized, "Port")
        .or_else(|| comment_field(&normalized, "Port"))
        .and_then(|p| p.parse().ok())
        .unwrap_or(if port_fallback > 0 {
            port_fallback
        } else {
            443
        });

    Ok(SoftEtherAccount {
        account,
        hub,
        username,
        password,
        host: host_only(&host),
        port,
    })
}

fn se_field(text: &str, key: &str) -> Option<String> {
    // Matches SoftEther "string Key value" / "uint Key value" lines.
    for line in text.lines() {
        let t = line.trim();
        if let Some(rest) = t
            .strip_prefix("string ")
            .or_else(|| t.strip_prefix("uint "))
        {
            let mut parts = rest.splitn(2, char::is_whitespace);
            let k = parts.next()?.trim();
            if k.eq_ignore_ascii_case(key) {
                return parts.next().map(|v| v.trim().to_string());
            }
        }
    }
    None
}

fn comment_field(text: &str, key: &str) -> Option<String> {
    let prefix = format!("{key}:");
    for line in text.lines() {
        let t = line.trim().trim_start_matches('#').trim();
        if let Some(rest) = t.strip_prefix(&prefix) {
            let v = rest.trim();
            if !v.is_empty() && !v.starts_with('[') {
                return Some(v.to_string());
            }
        }
    }
    None
}

fn host_only(raw: &str) -> String {
    raw.trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .split('/')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_json() {
        let a = parse_softether(
            r#"{"account":"dev1","hub":"VPN","username":"u","password":"p","server":"vs.andgroupco.com","port":"443"}"#,
            "x",
            443,
        )
        .unwrap();
        assert_eq!(a.host, "vs.andgroupco.com");
        assert_eq!(a.account, "dev1");
        assert_eq!(a.port, 443);
    }

    #[test]
    fn parses_vpn_text() {
        let raw = r#"
# Server: vs.andgroupco.com
# Port: 443
# Hub: DEFAULT
# Username: phone1
declare root
{
  string AccountName phone1
  string Hostname vs.andgroupco.com
  uint Port 443
  string HubName DEFAULT
  string Username phone1
}
"#;
        let a = parse_softether(raw, "x", 0).unwrap();
        assert_eq!(a.host, "vs.andgroupco.com");
        assert_eq!(a.hub, "DEFAULT");
        assert_eq!(a.username, "phone1");
    }
}
