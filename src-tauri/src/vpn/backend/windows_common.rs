//! Shared Windows elevation helpers for system VPN engines.
//! Engines stay external — this only shells out with UAC.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Search PATH then Program Files roots for an engine binary.
pub fn find_executable(names: &[&str], program_dirs: &[&str]) -> Option<PathBuf> {
    if let Ok(path_env) = std::env::var("PATH") {
        for segment in path_env.split(';') {
            let dir = Path::new(segment.trim());
            for name in names {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    for root in [
        std::env::var_os("ProgramFiles").map(PathBuf::from),
        std::env::var_os("ProgramFiles(x86)").map(PathBuf::from),
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from),
    ]
    .into_iter()
    .flatten()
    {
        for dir in program_dirs {
            for name in names {
                let candidate = root.join(dir).join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

/// Run PowerShell (optionally elevated via Start-Process RunAs) and wait.
pub fn run_powershell(script: &str, elevated: bool) -> Result<(), String> {
    if elevated {
        // UTF-16LE + Base64 — same as PowerShell -EncodedCommand.
        let utf16: Vec<u8> = script.encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
        let encoded =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &utf16);
        let script_elev = format!(
            "$ErrorActionPreference='Stop'; \
             $args = @('-NoProfile','-NonInteractive','-ExecutionPolicy','Bypass','-EncodedCommand','{encoded}'); \
             $p = Start-Process -FilePath powershell.exe -ArgumentList $args -Verb RunAs -Wait -PassThru; \
             if ($null -eq $p) {{ exit 1 }}; exit $p.ExitCode"
        );
        let output = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script_elev])
            .output()
            .map_err(|e| e.to_string())?;
        if output.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            Err(format!(
                "elevated PowerShell exited {}: {}{}",
                output.status,
                stderr.trim(),
                stdout.trim()
            ))
        }
    } else {
        let output = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .output()
            .map_err(|e| e.to_string())?;
        if output.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            Err(format!(
                "PowerShell exited {}: {}{}",
                output.status,
                stderr.trim(),
                stdout.trim()
            ))
        }
    }
}

pub fn temp_engine_dir(engine: &str) -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join("AndVPN").join(engine);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

pub fn unique_session_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
        .to_string()
}

pub fn process_alive(pid: u32) -> bool {
    Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH"])
        .output()
        .ok()
        .map(|o| {
            let text = String::from_utf8_lossy(&o.stdout);
            text.contains(&pid.to_string())
        })
        .unwrap_or(false)
}

/// Extract a JSON string property, falling back when missing/invalid JSON.
pub fn json_string_prop(content: &str, key: &str, fallback: &str) -> String {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(content.trim()) else {
        return fallback.to_string();
    };
    match v.get(key) {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(other) => other.to_string().trim_matches('"').to_string(),
        None => fallback.to_string(),
    }
}

/// Run an elevated process and wait for exit (WireGuard service install/uninstall).
pub fn run_elevated_wait(exe: &Path, args: &str) -> Result<(), String> {
    let exe_lit = ps_single_quoted(&exe.display().to_string());
    let args_lit = ps_single_quoted(args);
    let script = format!(
        "Start-Process -FilePath {exe_lit} -ArgumentList {args_lit} -Verb RunAs -Wait"
    );
    let output = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .output()
        .map_err(|e| e.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        Err(format!(
            "elevated process exited {}: {}{}",
            output.status,
            stderr.trim(),
            stdout.trim()
        ))
    }
}

/// Start an elevated long-running process (OpenVPN). Returns child PID after UAC.
/// Does **not** wait for the process to exit.
pub fn start_elevated_pid(exe: &Path, args: &str, cwd: &Path) -> Result<u32, String> {
    let exe_lit = ps_single_quoted(&exe.display().to_string());
    let args_lit = ps_single_quoted(args);
    let cwd_lit = ps_single_quoted(&cwd.display().to_string());
    // PassThru after RunAs yields the elevated process once UAC is approved/cancelled.
    let script = format!(
        "$ErrorActionPreference='Stop'; \
         try {{ \
           $p = Start-Process -FilePath {exe_lit} -ArgumentList {args_lit} \
             -WorkingDirectory {cwd_lit} -Verb RunAs -PassThru -WindowStyle Hidden; \
           if ($null -eq $p) {{ Write-Error 'Start-Process returned no process (UAC cancelled?)'; exit 1 }}; \
           Write-Output $p.Id \
         }} catch {{ \
           Write-Error $_.Exception.Message; exit 1 \
         }}"
    );
    let output = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .output()
        .map_err(|e| e.to_string())?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        let msg = if stderr.to_ascii_lowercase().contains("canceled")
            || stderr.to_ascii_lowercase().contains("cancelled")
            || stderr.contains("1223")
        {
            "Administrator approval was cancelled. OpenVPN needs permission to configure the Windows tunnel adapter."
                .to_string()
        } else {
            format!(
                "elevated start failed {}: {}{}",
                output.status,
                stderr.trim(),
                stdout
            )
        };
        return Err(msg);
    }
    stdout
        .lines()
        .rev()
        .find_map(|line| line.trim().parse::<u32>().ok())
        .ok_or_else(|| {
            format!("elevated start succeeded but no PID was returned (stdout={stdout:?})")
        })
}

/// Elevate `taskkill` to stop an elevated VPN process tree.
pub fn elevated_taskkill(pid: u32) -> Result<(), String> {
    let args = format!("/F /PID {pid} /T");
    run_elevated_wait(Path::new("taskkill.exe"), &args)
}

pub fn ps_single_quoted(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

pub fn quote_arg(value: &str) -> String {
    format!("\"{}\"", value.replace('\"', "\\\""))
}

pub fn path_from_env(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ps_quote_escapes() {
        assert_eq!(
            ps_single_quoted(r"C:\OpenVPN\bin\openvpn.exe"),
            r"'C:\OpenVPN\bin\openvpn.exe'"
        );
        assert_eq!(ps_single_quoted("a'b"), "'a''b'");
    }

    #[test]
    fn quote_arg_wraps() {
        assert_eq!(quote_arg(r"C:\a b\c.ovpn"), r#""C:\a b\c.ovpn""#);
    }
}
