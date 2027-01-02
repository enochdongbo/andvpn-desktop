//! Connects once with the active profile, reports the outcome, and quits. Only
//! built with the `selftest` feature, which no released build uses.

use crate::vpn::{ConnectRequest, VpnManager};
use tauri::{AppHandle, Manager};

pub fn start(app: &AppHandle) {
    let Ok(protocol) = std::env::var("ANDVPN_SELFTEST") else {
        return;
    };
    let app = app.clone();
    std::thread::spawn(move || {
        #[cfg(not(test))]
        if protocol == "FORGET_IKEV2" {
            eprintln!("SELFTEST {protocol} {}", crate::vpn::forget_ikev2());
            std::process::exit(0);
        }
        let manager = app.state::<VpnManager>().inner().clone();
        let profiles = manager.profiles();
        let entry = profiles
            .profiles
            .iter()
            .find(|p| Some(p.device_id.as_str()) == profiles.active_id.as_deref())
            .and_then(|p| {
                let found = p
                    .protocols
                    .iter()
                    .find(|e| e.protocol.eq_ignore_ascii_case(&protocol));
                found.map(|e| (p, e))
            });
        let Some((profile, entry)) = entry else {
            eprintln!("SELFTEST {protocol} missing from the profile");
            std::process::exit(2);
        };
        let result = manager.connect(ConnectRequest {
            protocol: entry.protocol.clone(),
            endpoint: entry.endpoint.clone(),
            port: entry.port,
            device_id: Some(profile.device_id.clone()),
            device_token: profile.connection.fetch_token.clone(),
            config: Some(entry.config.clone()),
        });
        eprintln!("SELFTEST {protocol} ok={} {}", result.ok, result.message);
        if result.ok {
            std::thread::sleep(std::time::Duration::from_secs(25));
        }
        let _ = manager.disconnect();
        std::process::exit(0);
    });
}
