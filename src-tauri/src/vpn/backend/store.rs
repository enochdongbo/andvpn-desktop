//! Mac App Store build: tunnels run in the app's Network Extension, so no
//! administrator password is asked for. The functions below are Swift, in
//! `apple/App/VpnBridge.swift`, linked in by Xcode.

use super::{BackendError, ConnectParams, TunnelSession, VpnBackend};
use crate::vpn::traffic::TrafficCounters;
use serde_json::{json, Value};
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

#[cfg(not(test))]
extern "C" {
    fn andvpn_ne_start(request: *const c_char) -> *mut c_char;
    fn andvpn_ne_stop();
    fn andvpn_ne_status() -> *mut c_char;
    fn andvpn_ne_traffic() -> *mut c_char;
    fn andvpn_ne_free(text: *mut c_char);
}

/// Unit tests are linked without the Swift half.
#[cfg(test)]
mod no_bridge {
    use std::os::raw::c_char;
    pub unsafe fn andvpn_ne_start(_: *const c_char) -> *mut c_char {
        std::ptr::null_mut()
    }
    pub unsafe fn andvpn_ne_stop() {}
    pub unsafe fn andvpn_ne_status() -> *mut c_char {
        std::ptr::null_mut()
    }
    pub unsafe fn andvpn_ne_traffic() -> *mut c_char {
        std::ptr::null_mut()
    }
    pub unsafe fn andvpn_ne_free(_: *mut c_char) {}
}
#[cfg(test)]
use no_bridge::*;

/// Reads and frees a JSON answer from Swift.
fn take(text: *mut c_char) -> Value {
    if text.is_null() {
        return Value::Null;
    }
    // SAFETY: Swift hands over a NUL-terminated copy that only we free.
    let value = unsafe { serde_json::from_slice(CStr::from_ptr(text).to_bytes()) };
    unsafe { andvpn_ne_free(text) };
    value.unwrap_or(Value::Null)
}

fn start(request: &CString) -> Result<(), BackendError> {
    let reply = take(unsafe { andvpn_ne_start(request.as_ptr()) });
    if reply["ok"].as_bool() == Some(true) {
        return Ok(());
    }
    let message = reply["error"]
        .as_str()
        .unwrap_or("The connection could not start.");
    Err(BackendError::message(message))
}

fn stop() {
    unsafe { andvpn_ne_stop() }
}

/// Test builds only: removes the IKEv2 entry and its saved key.
#[cfg(all(feature = "selftest", not(test)))]
pub fn forget_ikev2() -> String {
    extern "C" {
        fn andvpn_ne_forget_ikev2() -> *mut c_char;
    }
    take(unsafe { andvpn_ne_forget_ikev2() }).to_string()
}

/// True once the system says the tunnel is gone.
pub fn dropped() -> bool {
    take(unsafe { andvpn_ne_status() })["state"] == "disconnected"
}

pub fn traffic() -> Option<TrafficCounters> {
    let reply = take(unsafe { andvpn_ne_traffic() });
    Some(TrafficCounters {
        bytes_rx: reply["rxBytes"].as_u64()?,
        bytes_tx: reply["txBytes"].as_u64()?,
        packets_rx: None,
        packets_tx: None,
        session_scoped: true,
    })
}

/// What the extension needs to start this profile.
fn request(params: &ConnectParams) -> Result<CString, BackendError> {
    let protocol = params.protocol.trim().to_ascii_uppercase();
    let mut request = json!({
        "protocol": protocol,
        "config": params.config,
        "endpoint": params.endpoint,
        "port": params.port,
    });
    if protocol == "V2RAY" {
        let tunnel = super::store_xray::tunnel_config(params)?;
        request["config"] = json!("");
        request["xrayConfig"] = json!(tunnel.json);
        request["endpoint"] = json!(tunnel.host);
        request["port"] = json!(tunnel.port);
    }
    CString::new(request.to_string())
        .map_err(|_| BackendError::message("The profile contains an unusable character."))
}

pub struct StoreBackend;

impl VpnBackend for StoreBackend {
    fn connect(&self, params: &ConnectParams) -> Result<TunnelSession, BackendError> {
        self.connect_cancellable(params, &AtomicBool::new(false))
    }

    fn connect_cancellable(
        &self,
        params: &ConnectParams,
        cancel: &AtomicBool,
    ) -> Result<TunnelSession, BackendError> {
        if cancel.load(Ordering::SeqCst) {
            return Err(BackendError::Cancelled);
        }
        let request = request(params)?;
        let (done, result) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = done.send(start(&request));
        });
        loop {
            match result.recv_timeout(Duration::from_millis(200)) {
                Ok(outcome) => {
                    outcome?;
                    break;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if cancel.load(Ordering::SeqCst) {
                        stop();
                        return Err(BackendError::Cancelled);
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(BackendError::message("The connection could not start."));
                }
            }
        }
        Ok(TunnelSession {
            protocol: params.protocol.clone(),
            tunnel_name: None,
            config_path: None,
            log_path: None,
            process_id: None,
            xray_stats_api: None,
            message: "Connected.".into(),
            live: true,
        })
    }

    fn disconnect(&self, _session: &TunnelSession) -> Result<(), BackendError> {
        stop();
        Ok(())
    }
}
