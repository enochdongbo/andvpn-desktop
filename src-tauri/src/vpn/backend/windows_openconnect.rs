//! Windows OpenConnect via optional `openconnect.exe`.
//! Parses AndVPN OpenConnect profiles (`server=`, `user=`, …) and connects
//! non-interactively with `--passwd-on-stdin` when a password is present.

use super::windows_common::{
    elevated_taskkill, find_executable, process_alive, quote_arg, start_elevated_pid,
    temp_engine_dir, unique_session_id,
};
use super::{BackendError, ConnectParams, TunnelSession, VpnBackend};
use crate::vpn::win_process::{apply_no_window, silent_command};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

#[derive(Default)]
pub struct WindowsOpenConnectBackend;

#[derive(Debug, Clone)]
struct OcProfile {
    server: String,
    port: i32,
    user: String,
    password: String,
    protocol: String,
    authgroup: Option<String>,
}

impl VpnBackend for WindowsOpenConnectBackend {
    fn connect(&self, params: &ConnectParams) -> Result<TunnelSession, BackendError> {
        let exe = find_openconnect().ok_or(BackendError::OpenConnectMissing)?;
        let profile = parse_openconnect(&params.config, &params.endpoint, params.port)?;
        if profile.server.is_empty() {
            return Err(BackendError::message(
                "OpenConnect profile has no server= host.",
            ));
        }
        if profile.password.is_empty() {
            return Err(BackendError::message(
                "OpenConnect needs a non-interactive password. Add `password = …` to the \
                 profile (or JSON password field). Refusing to spawn interactive openconnect \
                 (would hang the GUI waiting for a TTY password prompt).",
            ));
        }

        let target = if profile.port > 0 {
            format!("{}:{}", profile.server, profile.port)
        } else {
            profile.server.clone()
        };

        let dir = temp_engine_dir("OpenConnect").map_err(|e| BackendError::message(e))?;
        let session_id = unique_session_id();
        let conf_path = dir.join(format!("andvpn-{session_id}.conf"));
        // Keep a minimal conf for diagnostics; auth still via argv + stdin.
        fs::write(
            &conf_path,
            format!(
                "server = {}\nuser = {}\nprotocol = {}\n",
                profile.server, profile.user, profile.protocol
            ),
        )
        .map_err(|e| BackendError::message(e.to_string()))?;

        let mut args = format!(
            "--protocol={} --user={} --passwd-on-stdin --non-inter {}",
            quote_arg(&profile.protocol),
            quote_arg(&profile.user),
            quote_arg(&target)
        );
        if let Some(ref group) = profile.authgroup {
            if !group.is_empty() {
                args = format!(
                    "--protocol={} --user={} --authgroup={} --passwd-on-stdin --non-inter {}",
                    quote_arg(&profile.protocol),
                    quote_arg(&profile.user),
                    quote_arg(group),
                    quote_arg(&target)
                );
            }
        }

        // Prefer elevated start (TUN needs admin on Windows). Fall back to
        // stdin-piped non-elevated spawn when UAC is cancelled / unavailable.
        let cwd = exe
            .parent()
            .map(PathBuf::from)
            .unwrap_or_else(|| dir.clone());

        // Write password to a temp file consumed by a tiny PowerShell wrapper so
        // elevated Start-Process can still feed stdin without a TTY hang.
        let pw_path = dir.join(format!("andvpn-{session_id}.pw"));
        fs::write(&pw_path, format!("{}\n", profile.password))
            .map_err(|e| BackendError::message(e.to_string()))?;

        let wrapper = format!(
            "Get-Content -Raw {} | & {} {}",
            quote_arg(&pw_path.display().to_string()),
            quote_arg(&exe.display().to_string()),
            args
        );
        let wrapper_path = dir.join(format!("andvpn-{session_id}.ps1"));
        fs::write(&wrapper_path, &wrapper).map_err(|e| BackendError::message(e.to_string()))?;

        let pid = match start_elevated_pid(
            std::path::Path::new("powershell.exe"),
            &format!(
                "-NoProfile -NonInteractive -ExecutionPolicy Bypass -File {}",
                quote_arg(&wrapper_path.display().to_string())
            ),
            &cwd,
        ) {
            Ok(pid) => pid,
            Err(_) => {
                // Non-elevated fallback with piped password.
                let mut cmd = Command::new(&exe);
                cmd.args(build_oc_argv(&profile, &target))
                    .current_dir(&cwd)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null());
                apply_no_window(&mut cmd);
                let mut child = cmd.spawn().map_err(|e| {
                    BackendError::message(crate::vpn::helper::sanitize_user_error(&format!(
                        "Could not start AndVPN tunnel engine: {e}"
                    )))
                })?;
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = writeln!(stdin, "{}", profile.password);
                }
                child.id()
            }
        };

        thread::sleep(Duration::from_millis(1500));
        // Best-effort wipe of the password file after spawn.
        let _ = fs::remove_file(&pw_path);

        if !process_alive(pid) {
            let _ = fs::remove_file(&conf_path);
            let _ = fs::remove_file(&wrapper_path);
            return Err(BackendError::message(
                "openconnect exited immediately. Check server reachability, credentials, \
                 and that the Windows TAP/Wintun adapter is available.",
            ));
        }

        Ok(TunnelSession {
            protocol: "OPENCONNECT".into(),
            tunnel_name: Some(format!("andvpn-oc-{session_id}")),
            config_path: Some(conf_path.display().to_string()),
            log_path: Some(wrapper_path.display().to_string()),
            process_id: Some(pid),
            xray_stats_api: None,
            message: "OpenConnect tunnel process started.".into(),
            live: true,
        })
    }

    fn disconnect(&self, session: &TunnelSession) -> Result<(), BackendError> {
        if let Some(pid) = session.process_id {
            let _ = elevated_taskkill(pid);
            let _ = silent_command("taskkill")
                .args(["/F", "/PID", &pid.to_string(), "/T"])
                .output();
        }
        if let Some(path) = session.config_path.as_deref() {
            let _ = fs::remove_file(path);
        }
        if let Some(path) = session.log_path.as_deref() {
            let _ = fs::remove_file(path);
        }
        Ok(())
    }
}

fn find_openconnect() -> Option<PathBuf> {
    find_executable(
        &["openconnect.exe"],
        &[
            "OpenConnect",
            "openconnect-gui",
            r"OpenConnect-GUI",
            r"Programs\OpenConnect",
        ],
    )
}

fn build_oc_argv(profile: &OcProfile, target: &str) -> Vec<String> {
    let mut args = vec![
        format!("--protocol={}", profile.protocol),
        format!("--user={}", profile.user),
        "--passwd-on-stdin".into(),
        "--non-inter".into(),
    ];
    if let Some(ref g) = profile.authgroup {
        if !g.is_empty() {
            args.push(format!("--authgroup={g}"));
        }
    }
    args.push(target.into());
    args
}

fn parse_openconnect(
    raw: &str,
    endpoint_fallback: &str,
    port_fallback: i32,
) -> Result<OcProfile, BackendError> {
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
        let server = {
            let s = super::windows_common::json_string_prop(&normalized, "server", "");
            if s.is_empty() {
                endpoint_fallback.to_string()
            } else {
                s
            }
        };
        let port = super::windows_common::json_string_prop(&normalized, "port", "")
            .parse()
            .unwrap_or(port_fallback);
        return Ok(OcProfile {
            server: host_only(&server),
            port,
            user: super::windows_common::json_string_prop(&normalized, "user", ""),
            password: super::windows_common::json_string_prop(&normalized, "password", ""),
            protocol: {
                let p = super::windows_common::json_string_prop(&normalized, "protocol", "");
                if p.is_empty() {
                    "anyconnect".into()
                } else {
                    p
                }
            },
            authgroup: {
                let g = super::windows_common::json_string_prop(&normalized, "authgroup", "");
                if g.is_empty() {
                    None
                } else {
                    Some(g)
                }
            },
        });
    }

    Ok(OcProfile {
        server: host_only(&kv(&normalized, "server").unwrap_or_else(|| endpoint_fallback.into())),
        port: kv(&normalized, "port")
            .and_then(|p| p.parse().ok())
            .unwrap_or(port_fallback),
        user: kv(&normalized, "user").unwrap_or_default(),
        password: kv(&normalized, "password").unwrap_or_default(),
        protocol: kv(&normalized, "protocol").unwrap_or_else(|| "anyconnect".into()),
        authgroup: kv(&normalized, "authgroup"),
    })
}

fn kv(text: &str, key: &str) -> Option<String> {
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = t.split_once('=') {
            if k.trim().eq_ignore_ascii_case(key) {
                let val = v.trim().trim_matches('"').to_string();
                if !val.is_empty() {
                    return Some(val);
                }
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
    fn parses_profile() {
        let raw = r#"
# Server Configuration
server = vs.andgroupco.com
port = 8443
protocol = anyconnect
user = phone1
password = secret
authgroup = AndVPN
"#;
        let p = parse_openconnect(raw, "x", 0).unwrap();
        assert_eq!(p.server, "vs.andgroupco.com");
        assert_eq!(p.port, 8443);
        assert_eq!(p.user, "phone1");
        assert_eq!(p.password, "secret");
        assert_eq!(p.authgroup.as_deref(), Some("AndVPN"));
    }

    #[test]
    fn refuses_empty() {
        assert!(matches!(
            parse_openconnect("  ", "x", 443),
            Err(BackendError::EmptyConfig)
        ));
    }
}
