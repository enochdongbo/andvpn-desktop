//! Elevate **AndVPN Helper** — never wireguard.exe / openvpn.exe.
//!
//! Prefers a sidecard copy named `andvpn-helper.exe` under LocalAppData so the
//! process is headless by executable stem even if ShellExecute drops argv.
//! Falls back to `current_exe --andvpn-helper` when the copy cannot be written.

use std::ffi::OsStr;
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr;
use std::time::Duration;

use super::protocol::helper_data_dir;

pub const HELPER_ARG: &str = "--andvpn-helper";
pub const HELPER_EXE_NAME: &str = "andvpn-helper.exe";

/// True when this process must stay headless (no Tauri / single-instance / window).
pub fn is_helper_process() -> bool {
    if std::env::args().any(|a| {
        let t = a.trim();
        t == HELPER_ARG || t.eq_ignore_ascii_case("/andvpn-helper")
    }) {
        return true;
    }
    exe_stem_is_helper()
}

fn exe_stem_is_helper() -> bool {
    std::env::current_exe()
        .ok()
        .as_ref()
        .and_then(|p| p.file_stem())
        .and_then(|s| s.to_str())
        .map(|stem| {
            let s = stem.to_ascii_lowercase();
            s == "andvpn-helper" || s == "andvpn_helper"
        })
        .unwrap_or(false)
}

/// Path used for the elevated helper process (sidecard copy when possible).
pub fn resolve_helper_exe() -> Result<PathBuf, String> {
    let src = std::env::current_exe().map_err(|e| e.to_string())?;
    if exe_stem_is_helper() {
        return Ok(src);
    }
    let Some(dir) = helper_data_dir() else {
        return Ok(src);
    };
    let _ = fs::create_dir_all(&dir);
    let dest = dir.join(HELPER_EXE_NAME);
    if let Err(e) = refresh_helper_copy(&src, &dest) {
        // Install dir / policy may block copies — fall back to same binary + arg.
        eprintln!("AndVPN Helper copy skipped ({e}); elevating main exe with {HELPER_ARG}");
        return Ok(src);
    }
    Ok(dest)
}

fn refresh_helper_copy(src: &Path, dest: &Path) -> Result<(), String> {
    let src_meta = fs::metadata(src).map_err(|e| e.to_string())?;
    let needs = match fs::metadata(dest) {
        Ok(m) => {
            m.len() != src_meta.len()
                || m.modified().ok() != src_meta.modified().ok()
                || m.modified()
                    .ok()
                    .zip(src_meta.modified().ok())
                    .map(|(d, s)| d < s)
                    .unwrap_or(true)
        }
        Err(_) => true,
    };
    if !needs {
        return Ok(());
    }
    let tmp = dest.with_extension("exe.tmp");
    fs::copy(src, &tmp).map_err(|e| e.to_string())?;
    // Replace atomically when possible; on Windows rename over existing may fail.
    let _ = fs::remove_file(dest);
    fs::rename(&tmp, dest).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e.to_string()
    })?;
    // Brief settle so AV scanners release the new image before ShellExecute.
    std::thread::sleep(Duration::from_millis(50));
    Ok(())
}

/// Launch helper with the Windows `runas` verb (UAC shows AndVPN’s icon when PE resources match).
/// Does not wait — the helper stays resident.
pub fn elevate_helper(exe: &Path) -> Result<(), String> {
    let exe_wide = to_wide(exe.as_os_str());
    // Always pass HELPER_ARG; stem-based detection is the backup if argv is dropped.
    let args_wide = to_wide(OsStr::new(HELPER_ARG));
    let verb_wide = to_wide(OsStr::new("runas"));
    let dir = exe
        .parent()
        .map(|p| to_wide(p.as_os_str()))
        .unwrap_or_else(|| to_wide(OsStr::new("")));

    let rc = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            verb_wide.as_ptr(),
            exe_wide.as_ptr(),
            args_wide.as_ptr(),
            if dir.len() > 1 {
                dir.as_ptr()
            } else {
                ptr::null()
            },
            SW_HIDE,
        )
    };

    if rc as usize <= 32 {
        let code = rc as i32;
        if code == SE_ERR_ACCESSDENIED || code == 0 {
            return Err(crate::vpn::helper::sanitize::helper_permission_code().into());
        }
        return Err(format!(
            "{}: could not start AndVPN Helper (shell code {code})",
            crate::vpn::helper::sanitize::helper_permission_code()
        ));
    }
    Ok(())
}

fn to_wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

const SW_HIDE: i32 = 0;
const SE_ERR_ACCESSDENIED: i32 = 5;

#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(
        hwnd: *mut core::ffi::c_void,
        lpOperation: *const u16,
        lpFile: *const u16,
        lpParameters: *const u16,
        lpDirectory: *const u16,
        nShowCmd: i32,
    ) -> *mut core::ffi::c_void;
}

/// True when this process token is elevated (admin).
pub fn process_is_elevated() -> bool {
    unsafe {
        let mut token: *mut core::ffi::c_void = ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION { token_is_elevated: 0 };
        let mut ret_len = 0u32;
        let ok = GetTokenInformation(
            token,
            TOKEN_ELEVATION,
            &mut elevation as *mut _ as *mut _,
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        );
        let _ = CloseHandle(token);
        ok != 0 && elevation.token_is_elevated != 0
    }
}

#[repr(C)]
struct TOKEN_ELEVATION {
    token_is_elevated: u32,
}

const TOKEN_QUERY: u32 = 0x0008;
const TOKEN_ELEVATION: u32 = 20;

#[link(name = "advapi32")]
extern "system" {
    fn OpenProcessToken(
        process: *mut core::ffi::c_void,
        desired: u32,
        token: *mut *mut core::ffi::c_void,
    ) -> i32;
    fn GetTokenInformation(
        token: *mut core::ffi::c_void,
        class: u32,
        info: *mut core::ffi::c_void,
        len: u32,
        ret_len: *mut u32,
    ) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcess() -> *mut core::ffi::c_void;
    fn CloseHandle(handle: *mut core::ffi::c_void) -> i32;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helper_arg_constant() {
        assert_eq!(HELPER_ARG, "--andvpn-helper");
        assert_eq!(HELPER_EXE_NAME, "andvpn-helper.exe");
    }
}
