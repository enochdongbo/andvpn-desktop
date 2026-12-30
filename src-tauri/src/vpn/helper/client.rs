//! UI-side client: ensure AndVPN Helper is up, then send privileged ops over localhost.

use super::elevate::elevate_helper;
use super::protocol::{
    helper_data_dir, HelperRequest, HelperResponse, DEFAULT_PORT, PORT_FILE, TOKEN_FILE,
};
use super::sanitize::{helper_permission_code, HELPER_PERMISSION_NEEDED_EN};
use super::HelperStatus;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

fn token_and_port() -> Result<(String, u16), String> {
    let dir = helper_data_dir().ok_or_else(|| "LOCALAPPDATA missing".to_string())?;
    let token = fs::read_to_string(dir.join(TOKEN_FILE))
        .map_err(|_| "AndVPN Helper is not running yet.".to_string())?;
    let token = token.trim().to_string();
    let port = fs::read_to_string(dir.join(PORT_FILE))
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(DEFAULT_PORT);
    Ok((token, port))
}

fn request_with_timeout(
    req: HelperRequest,
    connect_timeout: Duration,
    read_timeout: Duration,
) -> Result<HelperResponse, String> {
    let (_token, port) = token_and_port()?;
    let addr: SocketAddr = ([127, 0, 0, 1], port).into();
    let stream = TcpStream::connect_timeout(&addr, connect_timeout).map_err(|_| {
        format!(
            "{}: AndVPN Helper is not running.",
            helper_permission_code()
        )
    })?;
    let _ = stream.set_read_timeout(Some(read_timeout));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
    let mut stream = stream;
    let mut line = serde_json::to_string(&req).map_err(|e| e.to_string())?;
    line.push('\n');
    stream
        .write_all(line.as_bytes())
        .map_err(|e| e.to_string())?;
    stream.flush().map_err(|e| e.to_string())?;
    let mut reader = BufReader::new(stream);
    let mut resp_line = String::new();
    reader
        .read_line(&mut resp_line)
        .map_err(|e| e.to_string())?;
    serde_json::from_str(resp_line.trim()).map_err(|e| e.to_string())
}

fn request(req: HelperRequest) -> Result<HelperResponse, String> {
    request_with_timeout(req, Duration::from_secs(5), Duration::from_secs(120))
}

fn ping_ok() -> bool {
    let Ok((token, _)) = token_and_port() else {
        return false;
    };
    matches!(
        request_with_timeout(
            HelperRequest::Ping { token },
            Duration::from_secs(1),
            Duration::from_secs(2),
        ),
        Ok(r) if r.ok
    )
}

/// A helper left running by an earlier version still has its guessable password
/// and runs anything. Stop it, so that the new one takes its place.
fn retire_old_helper() {
    let Ok((token, port)) = token_and_port() else {
        return;
    };
    if super::guard::is_strong_token(&token) {
        return;
    }
    let _ = request_with_timeout(
        HelperRequest::Shutdown { token },
        Duration::from_secs(1),
        Duration::from_secs(2),
    );
    // It leaves its accept loop on the next connection.
    let _ = TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_secs(1));
    thread::sleep(Duration::from_millis(500));
}

pub fn helper_status() -> HelperStatus {
    if ping_ok() {
        HelperStatus::Running
    } else {
        HelperStatus::NeedsPermission
    }
}

/// Ensure the elevated AndVPN Helper is listening. May show one AndVPN-branded UAC.
pub fn ensure_helper() -> Result<(), String> {
    ensure_helper_cancellable(None)
}

/// Cancellable variant of `ensure_helper` so Disconnect aborts UAC/startup waits promptly.
pub fn ensure_helper_cancellable(cancel: Option<&AtomicBool>) -> Result<(), String> {
    if cancel.is_some_and(|c| c.load(Ordering::SeqCst)) {
        return Err("Connection cancelled.".into());
    }
    retire_old_helper();
    if ping_ok() {
        return Ok(());
    }

    // Prefer LocalAppData\AndVPN\andvpn-helper.exe so UAC never starts the GUI
    // binary under single-instance (stem ⇒ headless even if argv is stripped).
    let exe = super::elevate::resolve_helper_exe().map_err(|e| e.to_string())?;
    elevate_helper(&exe).map_err(|_| {
        format!("{HELPER_PERMISSION_NEEDED_EN} ({})", helper_permission_code())
    })?;

    let deadline = Instant::now() + Duration::from_secs(90);
    while Instant::now() < deadline {
        if cancel.is_some_and(|c| c.load(Ordering::SeqCst)) {
            return Err("Connection cancelled.".into());
        }
        if ping_ok() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(200));
    }
    Err(format!(
        "{}: AndVPN Helper did not become ready. Approve AndVPN when Windows asks, then try again.",
        helper_permission_code()
    ))
}

fn with_token_cancellable<F>(
    cancel: Option<&AtomicBool>,
    f: F,
) -> Result<HelperResponse, String>
where
    F: FnOnce(String) -> HelperRequest,
{
    ensure_helper_cancellable(cancel)?;
    if cancel.is_some_and(|c| c.load(Ordering::SeqCst)) {
        return Err("Connection cancelled.".into());
    }
    let (token, _) = token_and_port()?;
    let resp = request(f(token))?;
    if !resp.ok {
        return Err(if resp.message.is_empty() {
            "AndVPN Helper request failed.".into()
        } else {
            resp.message
        });
    }
    Ok(resp)
}

/// Run an engine binary via the helper (already elevated; CREATE_NO_WINDOW).
pub fn run_via_helper(exe: &PathBuf, args: &str) -> Result<(), String> {
    run_via_helper_cancellable(exe, args, None)
}

pub fn run_via_helper_cancellable(
    exe: &PathBuf,
    args: &str,
    cancel: Option<&AtomicBool>,
) -> Result<(), String> {
    let exe_s = exe.display().to_string();
    let args_s = args.to_string();
    let resp = with_token_cancellable(cancel, |token| HelperRequest::Run {
        token,
        exe: exe_s,
        args: args_s,
        cwd: None,
    })?;
    if resp.exit_code.unwrap_or(1) != 0 {
        return Err(resp.message);
    }
    Ok(())
}

/// Start a long-running engine via the helper; returns PID.
pub fn start_via_helper(exe: &PathBuf, args: &str, cwd: &PathBuf) -> Result<u32, String> {
    start_via_helper_cancellable(exe, args, cwd, None)
}

pub fn start_via_helper_cancellable(
    exe: &PathBuf,
    args: &str,
    cwd: &PathBuf,
    cancel: Option<&AtomicBool>,
) -> Result<u32, String> {
    let exe_s = exe.display().to_string();
    let args_s = args.to_string();
    let cwd_s = cwd.display().to_string();
    let resp = with_token_cancellable(cancel, |token| HelperRequest::Start {
        token,
        exe: exe_s,
        args: args_s,
        cwd: Some(cwd_s),
    })?;
    resp.pid
        .ok_or_else(|| "AndVPN Helper started the tunnel but returned no process id.".into())
}

pub fn kill_via_helper(pid: u32) -> Result<(), String> {
    let _ = with_token_cancellable(None, |token| HelperRequest::Kill { token, pid })?;
    Ok(())
}
