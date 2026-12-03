//! Windows WinINET system proxy manager for V2Ray/Xray.
//!
//! Uses native Registry (`advapi32`) + WinINET notifications (`wininet`) — zero
//! PowerShell/cmd spawns, zero console flashes, zero UAC. Persists the user's
//! pre-connect proxy settings under `%LOCALAPPDATA%\AndVPN\v2ray-proxy-state.json`
//! so disconnect, failed connect, quit, and crash recovery always restore cleanly.

use super::windows_common::path_from_env;
use serde::{Deserialize, Serialize};
use std::ffi::{c_void, OsStr};
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr;

const HKEY_CURRENT_USER: isize = -0x7fff_ffffisize; // 0x80000001
const KEY_READ_WRITE: u32 = 0x20019 | 0x20006; // KEY_READ | KEY_WRITE
const REG_OPTION_NON_VOLATILE: u32 = 0;
const REG_SZ: u32 = 1;
const REG_EXPAND_SZ: u32 = 2;
const REG_DWORD: u32 = 4;
const ERROR_SUCCESS: i32 = 0;
const ERROR_FILE_NOT_FOUND: i32 = 2;

const INTERNET_OPTION_REFRESH: u32 = 37;
const INTERNET_OPTION_SETTINGS_CHANGED: u32 = 39;

const INTERNET_SETTINGS_SUBKEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";

/// Standard bypass list so LAN, localhost, and Tauri IPC never route through Xray.
pub const DEFAULT_PROXY_OVERRIDE: &str =
    "localhost;127.*;10.*;172.16.*;172.17.*;172.18.*;172.19.*;172.20.*;172.21.*;172.22.*;172.23.*;172.24.*;172.25.*;172.26.*;172.27.*;172.28.*;172.29.*;172.30.*;172.31.*;192.168.*;<local>";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SavedProxyState {
    pub applied_proxy_server: String,
    pub proxy_enable: Option<u32>,
    pub proxy_server: Option<String>,
    pub proxy_override: Option<String>,
    pub auto_config_url: Option<String>,
}

fn proxy_state_path() -> PathBuf {
    let base = path_from_env("LOCALAPPDATA")
        .or_else(|| path_from_env("TEMP"))
        .unwrap_or_else(std::env::temp_dir);
    base.join("AndVPN").join("v2ray-proxy-state.json")
}

/// Enable the Windows system HTTP proxy (`127.0.0.1:<port>`) and snapshot the
/// user's original WinINET settings to disk for guaranteed restore.
pub fn enable_system_proxy(host_port: &str) -> Result<SavedProxyState, String> {
    let state_path = proxy_state_path();
    enable_system_proxy_in(INTERNET_SETTINGS_SUBKEY, &state_path, host_port, true)
}

/// Restore the original Windows system proxy settings saved before V2Ray started.
/// Returns `Ok(true)` if restored, `Ok(false)` if there was nothing owned to restore.
pub fn restore_system_proxy(expected_applied: Option<&str>) -> Result<bool, String> {
    let state_path = proxy_state_path();
    restore_system_proxy_in(INTERNET_SETTINGS_SUBKEY, &state_path, expected_applied, true)
}

/// Best-effort recovery for orphaned V2Ray proxy state (startup / cleanup / quit).
pub fn restore_owned_proxy_best_effort() {
    let _ = restore_system_proxy(None);
}

fn enable_system_proxy_in(
    subkey: &str,
    state_path: &Path,
    host_port: &str,
    notify_wininet: bool,
) -> Result<SavedProxyState, String> {
    let hkey = RegKeyHandle::create_or_open(subkey)?;
    let current_server = hkey.read_string("ProxyServer");

    // If a previous crash left an AndVPN-owned proxy active, keep the ORIGINAL
    // pre-AndVPN backup instead of overwriting it with our own loopback proxy.
    let mut backup = match read_saved_state(state_path) {
        Some(prev)
            if current_server.as_deref() == Some(prev.applied_proxy_server.as_str()) =>
        {
            prev
        }
        _ => SavedProxyState {
            applied_proxy_server: host_port.to_string(),
            proxy_enable: hkey.read_dword("ProxyEnable"),
            proxy_server: current_server,
            proxy_override: hkey.read_string("ProxyOverride"),
            auto_config_url: hkey.read_string("AutoConfigURL"),
        },
    };
    backup.applied_proxy_server = host_port.to_string();

    write_saved_state(state_path, &backup)?;

    let apply_res = (|| -> Result<(), String> {
        hkey.write_string("ProxyServer", host_port)?;
        hkey.write_string("ProxyOverride", DEFAULT_PROXY_OVERRIDE)?;
        hkey.delete_value("AutoConfigURL")?;
        hkey.write_dword("ProxyEnable", 1)?;
        if notify_wininet {
            notify_wininet_proxy_changed();
        }
        Ok(())
    })();

    if let Err(err) = apply_res {
        let _ = restore_from_snapshot(&hkey, &backup, notify_wininet);
        let _ = fs::remove_file(state_path);
        return Err(err);
    }

    Ok(backup)
}

fn restore_system_proxy_in(
    subkey: &str,
    state_path: &Path,
    expected_applied: Option<&str>,
    notify_wininet: bool,
) -> Result<bool, String> {
    let Some(saved) = read_saved_state(state_path) else {
        return Ok(false);
    };

    let hkey = RegKeyHandle::open_rw(subkey)?;
    let current_server = hkey.read_string("ProxyServer");

    let owned = current_server.as_deref() == Some(saved.applied_proxy_server.as_str())
        || expected_applied
            .map(|e| current_server.as_deref() == Some(e))
            .unwrap_or(false);

    if !owned {
        // User or another app replaced the system proxy; don't clobber their choice.
        let _ = fs::remove_file(state_path);
        return Ok(false);
    }

    restore_from_snapshot(&hkey, &saved, notify_wininet)?;
    let _ = fs::remove_file(state_path);
    Ok(true)
}

fn restore_from_snapshot(
    hkey: &RegKeyHandle,
    saved: &SavedProxyState,
    notify_wininet: bool,
) -> Result<(), String> {
    match saved.proxy_enable {
        Some(v) => hkey.write_dword("ProxyEnable", v)?,
        None => hkey.delete_value("ProxyEnable")?,
    }
    match saved.proxy_server.as_deref() {
        Some(v) => hkey.write_string("ProxyServer", v)?,
        None => hkey.delete_value("ProxyServer")?,
    }
    match saved.proxy_override.as_deref() {
        Some(v) => hkey.write_string("ProxyOverride", v)?,
        None => hkey.delete_value("ProxyOverride")?,
    }
    match saved.auto_config_url.as_deref() {
        Some(v) => hkey.write_string("AutoConfigURL", v)?,
        None => hkey.delete_value("AutoConfigURL")?,
    }
    if notify_wininet {
        notify_wininet_proxy_changed();
    }
    Ok(())
}

fn read_saved_state(path: &Path) -> Option<SavedProxyState> {
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

fn write_saved_state(path: &Path, state: &SavedProxyState) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let body = serde_json::to_string_pretty(state).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, &body).map_err(|e| e.to_string())?;
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    fs::rename(&tmp, path).or_else(|_| {
        let _ = fs::remove_file(&tmp);
        fs::write(path, &body)
    }).map_err(|e| e.to_string())
}

fn notify_wininet_proxy_changed() {
    unsafe {
        let _ = InternetSetOptionW(ptr::null_mut(), INTERNET_OPTION_SETTINGS_CHANGED, ptr::null_mut(), 0);
        let _ = InternetSetOptionW(ptr::null_mut(), INTERNET_OPTION_REFRESH, ptr::null_mut(), 0);
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

struct RegKeyHandle(isize);

impl RegKeyHandle {
    fn create_or_open(subkey: &str) -> Result<Self, String> {
        let sub_w = to_wide(subkey);
        let mut hkey: isize = 0;
        let mut disp: u32 = 0;
        let rc = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                sub_w.as_ptr(),
                0,
                ptr::null_mut(),
                REG_OPTION_NON_VOLATILE,
                KEY_READ_WRITE,
                ptr::null(),
                &mut hkey,
                &mut disp,
            )
        };
        if rc != ERROR_SUCCESS {
            return Err(format!("Could not open Windows proxy settings (code {rc})"));
        }
        Ok(Self(hkey))
    }

    fn open_rw(subkey: &str) -> Result<Self, String> {
        let sub_w = to_wide(subkey);
        let mut hkey: isize = 0;
        let rc = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                sub_w.as_ptr(),
                0,
                KEY_READ_WRITE,
                &mut hkey,
            )
        };
        if rc != ERROR_SUCCESS {
            return Err(format!("Could not open Windows proxy settings (code {rc})"));
        }
        Ok(Self(hkey))
    }

    fn read_dword(&self, name: &str) -> Option<u32> {
        let name_w = to_wide(name);
        let mut reg_type: u32 = 0;
        let mut data: u32 = 0;
        let mut size: u32 = 4;
        let rc = unsafe {
            RegQueryValueExW(
                self.0,
                name_w.as_ptr(),
                ptr::null_mut(),
                &mut reg_type,
                &mut data as *mut u32 as *mut u8,
                &mut size,
            )
        };
        if rc == ERROR_SUCCESS && reg_type == REG_DWORD && size == 4 {
            Some(data)
        } else {
            None
        }
    }

    fn read_string(&self, name: &str) -> Option<String> {
        let name_w = to_wide(name);
        let mut reg_type: u32 = 0;
        let mut size: u32 = 0;
        let rc = unsafe {
            RegQueryValueExW(
                self.0,
                name_w.as_ptr(),
                ptr::null_mut(),
                &mut reg_type,
                ptr::null_mut(),
                &mut size,
            )
        };
        if rc != ERROR_SUCCESS || (reg_type != REG_SZ && reg_type != REG_EXPAND_SZ) {
            return None;
        }
        if size == 0 {
            return Some(String::new());
        }
        let u16_len = (size as usize).div_ceil(2);
        let mut buf = vec![0u16; u16_len];
        let mut byte_len = (buf.len() * 2) as u32;
        let rc2 = unsafe {
            RegQueryValueExW(
                self.0,
                name_w.as_ptr(),
                ptr::null_mut(),
                &mut reg_type,
                buf.as_mut_ptr() as *mut u8,
                &mut byte_len,
            )
        };
        if rc2 != ERROR_SUCCESS {
            return None;
        }
        let actual_u16 = (byte_len as usize / 2).min(buf.len());
        let mut slice = &buf[..actual_u16];
        while let Some(&0) = slice.last() {
            slice = &slice[..slice.len() - 1];
        }
        Some(String::from_utf16_lossy(slice))
    }

    fn write_dword(&self, name: &str, value: u32) -> Result<(), String> {
        let name_w = to_wide(name);
        let bytes = value.to_le_bytes();
        let rc = unsafe {
            RegSetValueExW(
                self.0,
                name_w.as_ptr(),
                0,
                REG_DWORD,
                bytes.as_ptr(),
                4,
            )
        };
        if rc != ERROR_SUCCESS {
            return Err(format!("Could not update proxy {name} (code {rc})"));
        }
        Ok(())
    }

    fn write_string(&self, name: &str, value: &str) -> Result<(), String> {
        let name_w = to_wide(name);
        let val_w = to_wide(value);
        let rc = unsafe {
            RegSetValueExW(
                self.0,
                name_w.as_ptr(),
                0,
                REG_SZ,
                val_w.as_ptr() as *const u8,
                (val_w.len() * 2) as u32,
            )
        };
        if rc != ERROR_SUCCESS {
            return Err(format!("Could not update proxy {name} (code {rc})"));
        }
        Ok(())
    }

    fn delete_value(&self, name: &str) -> Result<(), String> {
        let name_w = to_wide(name);
        let rc = unsafe { RegDeleteValueW(self.0, name_w.as_ptr()) };
        if rc == ERROR_SUCCESS || rc == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            Err(format!("Could not clear proxy {name} (code {rc})"))
        }
    }
}

impl Drop for RegKeyHandle {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }
}

#[link(name = "advapi32")]
extern "system" {
    fn RegCreateKeyExW(
        hkey: isize,
        sub_key: *const u16,
        reserved: u32,
        class: *mut u16,
        options: u32,
        sam_desired: u32,
        security_attributes: *const c_void,
        phk_result: *mut isize,
        disposition: *mut u32,
    ) -> i32;

    fn RegOpenKeyExW(
        hkey: isize,
        sub_key: *const u16,
        options: u32,
        sam_desired: u32,
        phk_result: *mut isize,
    ) -> i32;

    fn RegQueryValueExW(
        hkey: isize,
        value_name: *const u16,
        reserved: *mut u32,
        reg_type: *mut u32,
        data: *mut u8,
        cb_data: *mut u32,
    ) -> i32;

    fn RegSetValueExW(
        hkey: isize,
        value_name: *const u16,
        reserved: u32,
        reg_type: u32,
        data: *const u8,
        cb_data: u32,
    ) -> i32;

    fn RegDeleteValueW(hkey: isize, value_name: *const u16) -> i32;

    fn RegCloseKey(hkey: isize) -> i32;

    #[cfg(test)]
    fn RegDeleteKeyW(hkey: isize, sub_key: *const u16) -> i32;
}

#[link(name = "wininet")]
extern "system" {
    fn InternetSetOptionW(
        internet: *mut c_void,
        option: u32,
        buffer: *mut c_void,
        buffer_length: u32,
    ) -> i32;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TestRegGuard {
        subkey: String,
        parent: String,
        state_dir: PathBuf,
    }

    impl Drop for TestRegGuard {
        fn drop(&mut self) {
            unsafe {
                let sub = to_wide(&self.subkey);
                let par = to_wide(&self.parent);
                let _ = RegDeleteKeyW(HKEY_CURRENT_USER, sub.as_ptr());
                let _ = RegDeleteKeyW(HKEY_CURRENT_USER, par.as_ptr());
            }
            let _ = fs::remove_dir_all(&self.state_dir);
        }
    }

    fn make_test_env(name: &str) -> TestRegGuard {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let parent = format!(r"Software\AndVPNProxyTest-{}-{nanos}", std::process::id());
        let subkey = format!(r"{parent}\{name}");
        let state_dir = std::env::temp_dir().join(format!(
            "andvpn-proxy-test-{}-{nanos}-{name}",
            std::process::id()
        ));
        TestRegGuard {
            subkey,
            parent,
            state_dir,
        }
    }

    #[test]
    fn enable_then_restore_preserves_original_proxy_settings() {
        let env = make_test_env("basic");
        let state_path = env.state_dir.join("v2ray-proxy-state.json");

        {
            let h = RegKeyHandle::create_or_open(&env.subkey).unwrap();
            h.write_dword("ProxyEnable", 0).unwrap();
            h.write_string("ProxyServer", "127.0.0.1:4780").unwrap();
            h.write_string("ProxyOverride", "<local>").unwrap();
            h.write_string("AutoConfigURL", "http://pac.local/proxy.pac")
                .unwrap();
        }

        let saved = enable_system_proxy_in(&env.subkey, &state_path, "127.0.0.1:10809", false)
            .unwrap();
        assert_eq!(saved.proxy_enable, Some(0));
        assert_eq!(saved.proxy_server.as_deref(), Some("127.0.0.1:4780"));
        assert_eq!(
            saved.auto_config_url.as_deref(),
            Some("http://pac.local/proxy.pac")
        );

        {
            let h = RegKeyHandle::open_rw(&env.subkey).unwrap();
            assert_eq!(h.read_dword("ProxyEnable"), Some(1));
            assert_eq!(h.read_string("ProxyServer").as_deref(), Some("127.0.0.1:10809"));
            assert!(h.read_string("ProxyOverride").unwrap().contains("192.168.*"));
            assert_eq!(h.read_string("AutoConfigURL"), None);
        }

        // Second enable (crash recovery) must keep the ORIGINAL pre-AndVPN backup.
        enable_system_proxy_in(&env.subkey, &state_path, "127.0.0.1:10810", false).unwrap();

        let restored =
            restore_system_proxy_in(&env.subkey, &state_path, Some("127.0.0.1:10810"), false)
                .unwrap();
        assert!(restored);
        assert!(!state_path.exists());

        {
            let h = RegKeyHandle::open_rw(&env.subkey).unwrap();
            assert_eq!(h.read_dword("ProxyEnable"), Some(0));
            assert_eq!(h.read_string("ProxyServer").as_deref(), Some("127.0.0.1:4780"));
            assert_eq!(h.read_string("ProxyOverride").as_deref(), Some("<local>"));
            assert_eq!(
                h.read_string("AutoConfigURL").as_deref(),
                Some("http://pac.local/proxy.pac")
            );
        }
    }

    #[test]
    fn restore_skips_when_user_changed_proxy_manually() {
        let env = make_test_env("manual");
        let state_path = env.state_dir.join("v2ray-proxy-state.json");

        {
            let h = RegKeyHandle::create_or_open(&env.subkey).unwrap();
            h.write_dword("ProxyEnable", 0).unwrap();
        }

        enable_system_proxy_in(&env.subkey, &state_path, "127.0.0.1:10809", false).unwrap();

        {
            let h = RegKeyHandle::open_rw(&env.subkey).unwrap();
            h.write_string("ProxyServer", "127.0.0.1:7890").unwrap();
        }

        let restored = restore_system_proxy_in(&env.subkey, &state_path, None, false).unwrap();
        assert!(!restored);
        assert!(!state_path.exists());

        let h = RegKeyHandle::open_rw(&env.subkey).unwrap();
        assert_eq!(h.read_string("ProxyServer").as_deref(), Some("127.0.0.1:7890"));
        assert_eq!(h.read_dword("ProxyEnable"), Some(1));
    }
}
