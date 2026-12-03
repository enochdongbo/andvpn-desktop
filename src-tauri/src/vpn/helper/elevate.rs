//! Elevate **AndVPN** (this executable with `--andvpn-helper`) — never wireguard.exe / openvpn.exe.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr;

pub const HELPER_ARG: &str = "--andvpn-helper";

/// Launch `exe HELPER_ARG` with the Windows `runas` verb (UAC shows AndVPN’s exe name/icon).
/// Does not wait for the elevated process to exit — the helper stays resident.
pub fn elevate_helper(exe: &Path) -> Result<(), String> {
    let exe_wide = to_wide(exe.as_os_str());
    let args_wide = to_wide(OsStr::new(HELPER_ARG));
    let verb_wide = to_wide(OsStr::new("runas"));
    let dir = exe
        .parent()
        .map(|p| to_wide(p.as_os_str()))
        .unwrap_or_else(|| to_wide(OsStr::new("")));

    // ShellExecuteW: returns > 32 on success. HINSTANCE cast as isize.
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

    // ERROR_CANCELLED = 1223 → user dismissed UAC.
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
