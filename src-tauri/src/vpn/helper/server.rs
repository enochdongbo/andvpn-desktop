//! Elevated AndVPN Helper daemon — owns engine process control (hidden windows).

use super::elevate::{process_is_elevated, HELPER_ARG};
use super::guard;
use super::protocol::{
    helper_data_dir, HelperRequest, HelperResponse, DEFAULT_PORT, PID_FILE, PORT_FILE, TOKEN_FILE,
};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use crate::vpn::win_process::apply_no_window;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

pub fn run_helper_server() -> Result<(), String> {
    if !process_is_elevated() {
        return Err(
            "AndVPN Helper must run elevated. Approve AndVPN when Windows asks.".into(),
        );
    }

    let dir = helper_data_dir().ok_or_else(|| "LOCALAPPDATA missing".to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    let token = ensure_token(&dir)?;
    let listener = bind_listener()?;
    let port = listener
        .local_addr()
        .map_err(|e| e.to_string())?
        .port();
    fs::write(dir.join(PORT_FILE), port.to_string()).map_err(|e| e.to_string())?;
    fs::write(dir.join(PID_FILE), std::process::id().to_string()).map_err(|e| e.to_string())?;

    let stop = Arc::new(AtomicBool::new(false));
    eprintln!("AndVPN Helper listening on 127.0.0.1:{port} ({HELPER_ARG})");

    listener
        .set_nonblocking(false)
        .map_err(|e| e.to_string())?;

    while !stop.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _)) => {
                let token_c = token.clone();
                let stop_c = Arc::clone(&stop);
                thread::spawn(move || {
                    if let Err(e) = handle_client(stream, &token_c, &stop_c) {
                        eprintln!("AndVPN Helper client error: {e}");
                    }
                });
            }
            Err(e) => {
                eprintln!("AndVPN Helper accept: {e}");
                thread::sleep(Duration::from_millis(200));
            }
        }
    }
    let _ = fs::remove_file(dir.join(PORT_FILE));
    let _ = fs::remove_file(dir.join(PID_FILE));
    Ok(())
}

fn bind_listener() -> Result<TcpListener, String> {
    // Prefer fixed port; fall back to ephemeral and publish via PORT_FILE.
    match TcpListener::bind(("127.0.0.1", DEFAULT_PORT)) {
        Ok(l) => Ok(l),
        Err(_) => TcpListener::bind(("127.0.0.1", 0)).map_err(|e| e.to_string()),
    }
}

fn ensure_token(dir: &Path) -> Result<String, String> {
    let path = dir.join(TOKEN_FILE);
    if let Ok(existing) = fs::read_to_string(&path) {
        let t = existing.trim().to_string();
        if guard::is_strong_token(&t) {
            return Ok(t);
        }
    }
    let token = guard::new_token()?;
    fs::write(&path, &token).map_err(|e| e.to_string())?;
    Ok(token)
}

fn handle_client(
    stream: TcpStream,
    token: &str,
    stop: &AtomicBool,
) -> Result<(), String> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(120)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
    let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
    let mut writer = stream;
    let mut line = String::new();
    line.clear();
    reader.read_line(&mut line).map_err(|e| e.to_string())?;
    if line.trim().is_empty() {
        return Ok(());
    }
    let req: HelperRequest = serde_json::from_str(line.trim()).map_err(|e| e.to_string())?;
    let resp = dispatch(req, token, stop);
    let mut out = serde_json::to_string(&resp).map_err(|e| e.to_string())?;
    out.push('\n');
    writer.write_all(out.as_bytes()).map_err(|e| e.to_string())?;
    writer.flush().map_err(|e| e.to_string())?;
    Ok(())
}

fn check_token(got: &str, expect: &str) -> Result<(), HelperResponse> {
    if got != expect {
        Err(HelperResponse::err("AndVPN Helper auth failed."))
    } else {
        Ok(())
    }
}

fn dispatch(req: HelperRequest, token: &str, stop: &AtomicBool) -> HelperResponse {
    match req {
        HelperRequest::Ping { token: t } => {
            if let Err(e) = check_token(&t, token) {
                return e;
            }
            HelperResponse {
                ok: true,
                message: "pong".into(),
                pid: Some(std::process::id()),
                exit_code: Some(0),
                elevated: true,
            }
        }
        HelperRequest::Status { token: t } => {
            if let Err(e) = check_token(&t, token) {
                return e;
            }
            HelperResponse {
                ok: true,
                message: "AndVPN Helper running".into(),
                pid: Some(std::process::id()),
                exit_code: Some(0),
                elevated: true,
            }
        }
        HelperRequest::Shutdown { token: t } => {
            if let Err(e) = check_token(&t, token) {
                return e;
            }
            stop.store(true, Ordering::SeqCst);
            HelperResponse::ok_msg("shutting down")
        }
        HelperRequest::Run {
            token: t,
            exe,
            args,
            cwd,
        } => {
            if let Err(e) = check_token(&t, token) {
                return e;
            }
            match guard::allowed_program(&exe)
                .and_then(|exe| run_hidden(&exe, &args, cwd.as_deref(), true))
            {
                Ok((code, _)) => HelperResponse {
                    ok: code == 0,
                    message: if code == 0 {
                        "ok".into()
                    } else {
                        format!("process exited {code}")
                    },
                    pid: None,
                    exit_code: Some(code),
                    elevated: true,
                },
                Err(e) => HelperResponse::err(e),
            }
        }
        HelperRequest::Start {
            token: t,
            exe,
            args,
            cwd,
        } => {
            if let Err(e) = check_token(&t, token) {
                return e;
            }
            match guard::allowed_program(&exe)
                .and_then(|exe| run_hidden(&exe, &args, cwd.as_deref(), false))
            {
                Ok((_, Some(pid))) => HelperResponse {
                    ok: true,
                    message: "started".into(),
                    pid: Some(pid),
                    exit_code: None,
                    elevated: true,
                },
                Ok(_) => HelperResponse::err("started without pid"),
                Err(e) => HelperResponse::err(e),
            }
        }
        HelperRequest::Kill { token: t, pid } => {
            if let Err(e) = check_token(&t, token) {
                return e;
            }
            match run_hidden(&guard::system32("taskkill.exe"), &format!("/F /PID {pid} /T"), None, true) {
                Ok((code, _)) => HelperResponse {
                    ok: code == 0 || code == 128,
                    message: "stopped".into(),
                    pid: None,
                    exit_code: Some(code),
                    elevated: true,
                },
                Err(e) => HelperResponse::err(e),
            }
        }
    }
}

/// Split a Windows argument string into argv (handles simple quoted segments).
fn split_args(args: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    for ch in args.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            c if c.is_whitespace() && !in_quotes => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn run_hidden(
    exe: &str,
    args: &str,
    cwd: Option<&str>,
    wait: bool,
) -> Result<(i32, Option<u32>), String> {
    if !PathBuf::from(exe).is_file() {
        return Err(format!("AndVPN engine binary missing: {exe}"));
    }

    let argv = split_args(args);
    let mut cmd = Command::new(exe);
    cmd.args(&argv)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    apply_no_window(&mut cmd);

    if wait {
        let status = cmd.status().map_err(|e| e.to_string())?;
        Ok((status.code().unwrap_or(-1), None))
    } else {
        let child = cmd.spawn().map_err(|e| e.to_string())?;
        Ok((0, Some(child.id())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_quoted_args() {
        let parts = split_args(r#"/installtunnelservice "C:\Temp\a b.conf""#);
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0], "/installtunnelservice");
        assert_eq!(parts[1], r"C:\Temp\a b.conf");
    }

    #[test]
    fn helper_answers_only_the_right_password_and_programs() {
        let token = guard::new_token().unwrap();
        let stop = AtomicBool::new(false);
        let ask = |token_sent: &str, exe: &str| {
            dispatch(
                HelperRequest::Run {
                    token: token_sent.into(),
                    exe: exe.into(),
                    args: "-NoProfile -Command exit".into(),
                    cwd: None,
                },
                &token,
                &stop,
            )
        };
        assert!(!ask("andvpn-1-2", "powershell.exe").ok);
        assert!(!ask(&token, "cmd.exe").ok);
        let ran = ask(&token, "powershell.exe");
        assert!(ran.ok, "{}", ran.message);
    }
}
