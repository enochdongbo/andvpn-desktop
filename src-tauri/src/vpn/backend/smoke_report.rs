//! Dev/smoke helpers for reporting engine presence + connect outcomes.
#![cfg(all(test, windows))]

use super::{select_backend, BackendError, ConnectParams};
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

fn attempt(protocol: &str, config: &str, endpoint: &str, port: i32) -> String {
    let backend = select_backend(protocol);
    match backend.connect(&ConnectParams {
        protocol: protocol.into(),
        config: config.into(),
        endpoint: endpoint.into(),
        port,
    }) {
        Ok(session) => {
            let _ = backend.disconnect(&session);
            format!("CONNECTED: {}", session.message)
        }
        Err(BackendError::WireGuardMissing)
        | Err(BackendError::OpenVpnMissing)
        | Err(BackendError::XrayMissing)
        | Err(BackendError::SoftEtherMissing)
        | Err(BackendError::OpenConnectMissing) => {
            format!("ENGINE_MISSING: {protocol}")
        }
        Err(err) => format!("ERROR: {err}"),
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

    let mut lines = Vec::new();
    for (proto, file, endpoint, port) in cases {
        let Some(cfg) = read_cfg(file) else {
            lines.push(format!("{proto}: SKIP (no test-configs/{file})"));
            continue;
        };
        // OpenVPN/WG live UAC prompts would block CI/agent — only exercise
        // missing-engine + validation paths unless ANDVPN_SMOKE_LIVE=1.
        let live = std::env::var("ANDVPN_SMOKE_LIVE").ok().as_deref() == Some("1");
        if !live && matches!(proto, "WIREGUARD" | "OPENVPN" | "IPSEC" | "OPENCONNECT") {
            // Still verify selection is Ready and empty-config path is honest.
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
                "{proto}: READY_SLOT (skipped live UAC; have {} bytes of config)",
                cfg.len()
            ));
            continue;
        }
        lines.push(format!("{proto}: {}", attempt(proto, &cfg, endpoint, port)));
    }

    // SoftEther / V2Ray do not need UAC elevation for the missing-binary path.
    for (proto, file, endpoint, port) in [
        ("V2RAY", "v2ray.txt", "vs.andgroupco.com", 443),
        ("SOFTETHER", "softether.json", "vs.andgroupco.com", 443),
    ] {
        if let Some(cfg) = read_cfg(file) {
            lines.push(format!(
                "{proto}_live_attempt: {}",
                attempt(proto, &cfg, endpoint, port)
            ));
        }
    }

    let report = lines.join("\n");
    eprintln!("--- AndVPN protocol smoke ---\n{report}");
    // Always pass — this test is a report for humans / CI logs.
    assert!(!report.is_empty());
}
