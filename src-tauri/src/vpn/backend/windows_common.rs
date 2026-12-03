//! Shared Windows helpers. Privileged work goes through **AndVPN Helper**
//! (one AndVPN-branded UAC), never `Start-Process -Verb RunAs` on WireGuard/OpenVPN/PowerShell.

use crate::vpn::helper::{
    ensure_helper, ensure_helper_cancellable, kill_via_helper, run_via_helper,
    run_via_helper_cancellable, sanitize_user_error, start_via_helper,
    start_via_helper_cancellable,
};
use crate::vpn::win_process::silent_command;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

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

/// Run a short PowerShell script **without** elevation (hidden). Prefer helper for admin work.
pub fn run_powershell(script: &str, elevated: bool) -> Result<(), String> {
    if elevated {
        // Route through AndVPN Helper: powershell.exe as a child of elevated helper
        // (no second UAC, no visible console). Prefer avoiding this path.
        ensure_helper().map_err(|e| sanitize_user_error(&e))?;
        let encoded = {
            let utf16: Vec<u8> = script.encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &utf16)
        };
        let args = format!(
            "-NoProfile -NonInteractive -ExecutionPolicy Bypass -EncodedCommand {encoded}"
        );
        run_via_helper(&PathBuf::from("powershell.exe"), &args)
            .map_err(|e| sanitize_user_error(&e))
    } else {
        // One-shot connect/disconnect only — never call from a periodic poller.
        let mut cmd = silent_command("powershell");
        cmd.args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", script]);
        let output = cmd.output().map_err(|e| e.to_string())?;
        if output.status.success() {
            Ok(())
        } else {
            Err(sanitize_user_error(&format!(
                "system helper exited {}: {}{}",
                output.status,
                String::from_utf8_lossy(&output.stderr).trim(),
                String::from_utf8_lossy(&output.stdout).trim()
            )))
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
    // Prefer OpenProcess — no console spawn during connect wait loops.
    if native_pid_alive(pid) {
        return true;
    }
    let mut cmd = silent_command("tasklist");
    cmd.args(["/FI", &format!("PID eq {pid}"), "/NH"]);
    cmd.output()
        .ok()
        .map(|o| {
            let text = String::from_utf8_lossy(&o.stdout);
            text.contains(&pid.to_string())
        })
        .unwrap_or(false)
}

fn native_pid_alive(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_TIMEOUT};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, WaitForSingleObject, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    };
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, 0, pid);
        if handle.is_null() {
            return false;
        }
        let alive = WaitForSingleObject(handle, 0) == WAIT_TIMEOUT;
        CloseHandle(handle);
        alive
    }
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

/// Run a process via AndVPN Helper and wait (replaces elevated Start-Process).
pub fn run_elevated_wait(exe: &Path, args: &str) -> Result<(), String> {
    ensure_helper().map_err(|e| sanitize_user_error(&e))?;
    run_via_helper(&exe.to_path_buf(), args).map_err(|e| sanitize_user_error(&e))
}

/// Cancellable variant of `run_elevated_wait`.
pub fn run_elevated_wait_cancellable(
    exe: &Path,
    args: &str,
    cancel: &AtomicBool,
) -> Result<(), String> {
    ensure_helper_cancellable(Some(cancel)).map_err(|e| sanitize_user_error(&e))?;
    run_via_helper_cancellable(&exe.to_path_buf(), args, Some(cancel))
        .map_err(|e| sanitize_user_error(&e))
}

/// Start a long-running process via AndVPN Helper; returns PID (no per-connect UAC).
pub fn start_elevated_pid(exe: &Path, args: &str, cwd: &Path) -> Result<u32, String> {
    ensure_helper().map_err(|e| sanitize_user_error(&e))?;
    start_via_helper(&exe.to_path_buf(), args, &cwd.to_path_buf())
        .map_err(|e| sanitize_user_error(&e))
}

/// Cancellable variant of `start_elevated_pid`.
pub fn start_elevated_pid_cancellable(
    exe: &Path,
    args: &str,
    cwd: &Path,
    cancel: &AtomicBool,
) -> Result<u32, String> {
    ensure_helper_cancellable(Some(cancel)).map_err(|e| sanitize_user_error(&e))?;
    start_via_helper_cancellable(&exe.to_path_buf(), args, &cwd.to_path_buf(), Some(cancel))
        .map_err(|e| sanitize_user_error(&e))
}

/// Stop a helper-started process tree (no UAC).
pub fn elevated_taskkill(pid: u32) -> Result<(), String> {
    ensure_helper().map_err(|e| sanitize_user_error(&e))?;
    kill_via_helper(pid).map_err(|e| sanitize_user_error(&e))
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
