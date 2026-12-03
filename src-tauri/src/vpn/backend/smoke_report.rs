//! Dev/smoke helpers for reporting engine presence + connect outcomes.
//!
//! Default path is **non-live** (no UAC, no real tunnels). Live connects require
//! `ANDVPN_SMOKE_LIVE=1` and always disconnect in a finally-style block, then
//! sweep AndVPN Desktop orphans — never the Desktop\AndVPN connectivity strip.
#![cfg(all(test, windows))]

use super::{select_backend, BackendError, ConnectParams, TunnelSession, VpnBackend};
use crate::vpn::cleanup::cleanup_owned_orphans;
use std::fs;
use std::path::PathBuf;

fn test_configs_dir() -> PathBuf {
    // src-tauri/../test-configs
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("test-configs")
}

fn read_cfg(name: &str) -> Option<String> {
    let path = test_configs_dir().join(name);
    fs::read_to_string(path).ok()
}

/// Connect then **always** disconnect (even if disconnect panics mid-path).
fn attempt(protocol: &str, config: &str, endpoint: &str, port: i32) -> String {
    let backend = select_backend(protocol);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        backend.connect(&ConnectParams {
            protocol: protocol.into(),
            config: config.into(),
            endpoint: endpoint.into(),
            port,
        })
    }));

    let outcome = match result {
        Ok(Ok(session)) => {
            let msg = session.message.clone();
            force_disconnect(&*backend, &session);
            format!("CONNECTED_THEN_DISCONNECTED: {msg}")
        }
        Ok(Err(BackendError::WireGuardMissing))
        | Ok(Err(BackendError::OpenVpnMissing))
        | Ok(Err(BackendError::XrayMissing))
        | Ok(Err(BackendError::SoftEtherMissing))
        | Ok(Err(BackendError::OpenConnectMissing)) => {
            format!("ENGINE_MISSING: {protocol}")
        }
        Ok(Err(err)) => format!("ERROR: {err}"),
        Err(_) => "PANIC_DURING_CONNECT".into(),
    };
    cleanup_owned_orphans();
    outcome
}

fn force_disconnect(backend: &dyn VpnBackend, session: &TunnelSession) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = backend.disconnect(session);
    }));
    // Extra: kill by pid if still alive.
    if let Some(pid) = session.process_id {
        let _ = crate::vpn::win_process::silent_command("taskkill")
            .args(["/F", "/PID", &pid.to_string(), "/T"])
            .output();
    }
    if let Some(name) = session.tunnel_name.as_deref() {
        if name.to_ascii_lowercase().starts_with("andvpn-wg-") {
            if let Some(exe) = crate::vpn::engines::find_wireguard_exe() {
                let args = format!("/uninstalltunnelservice \"{name}\"");
                let _ = crate::vpn::backend::run_elevated_wait(&exe, &args);
            }
        }
    }
}

#[test]
fn smoke_report_local_test_configs() {
    let cases = [
        ("WIREGUARD", "wireguard.conf", "vs.andgroupco.com", 51820),
        ("OPENVPN", "openvpn.ovpn", "vs.andgroupco.com", 9443),
        ("V2RAY", "v2ray.txt", "vs.andgroupco.com", 443),
        ("IPSEC", "ipsec.json", "vs.andgroupco.com", 500),
        ("SOFTETHER", "softether.json", "vs.andgroupco.com", 443),
        ("OPENCONNECT", "openconnect.conf", "vs.andgroupco.com", 8443),
    ];

    let live = std::env::var("ANDVPN_SMOKE_LIVE").ok().as_deref() == Some("1");
    let mut lines = Vec::new();
    for (proto, file, endpoint, port) in cases {
        let Some(cfg) = read_cfg(file) else {
            lines.push(format!("{proto}: SKIP (no test-configs/{file})"));
            continue;
        };
        // Default: validation / Ready-slot only — never leave live tunnels.
        if !live {
            let backend = select_backend(proto);
            let err = backend
                .connect(&ConnectParams {
                    protocol: proto.into(),
                    config: " ".into(),
                    endpoint: endpoint.into(),
                    port,
                })
                .unwrap_err();
            assert!(
                !matches!(err, BackendError::NotReady { .. }),
                "{proto} NotReady"
            );
            lines.push(format!(
                "{proto}: READY_SLOT (skipped live; have {} bytes of config)",
                cfg.len()
            ));
            continue;
        }
        lines.push(format!("{proto}: {}", attempt(proto, &cfg, endpoint, port)));
    }

    cleanup_owned_orphans();

    let report = lines.join("\n");
    eprintln!("--- AndVPN protocol smoke ---\n{report}");
    assert!(!report.is_empty());
}
