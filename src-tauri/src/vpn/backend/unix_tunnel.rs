//! SoftEther and IKEv2 on macOS and Linux: the bundled `andvpn-tunnel` helper
//! (`helpers/tunnel`), run as root until the app asks it to stop.

use super::unix_process::{
    run_privileged_shell, session_dir, shell_quote, unique_id, write_private,
};
use super::{BackendError, ConnectParams, TunnelSession, VpnBackend};
use crate::vpn::engines;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

/// Longer than the helper's own sign-in limit, so its reason is the one shown.
const CONNECT_WAIT_SECS: u32 = 30;

const NO_ENGINE: &str = "This copy of AndVPN has no engine for this connection type. \
                         Update AndVPN, or choose another type.";

/// One connection type the helper speaks.
pub struct UnixTunnelBackend {
    /// What the app calls it, such as `IPSEC`.
    protocol: &'static str,
    /// What the helper calls it.
    kind: &'static str,
    name: &'static str,
}

pub const SOFTETHER: UnixTunnelBackend = UnixTunnelBackend {
    protocol: "SOFTETHER",
    kind: "softether",
    name: "SoftEther",
};

pub const IKEV2: UnixTunnelBackend = UnixTunnelBackend {
    protocol: "IPSEC",
    kind: "ikev2",
    name: "IKEv2",
};

impl VpnBackend for UnixTunnelBackend {
    fn connect(&self, params: &ConnectParams) -> Result<TunnelSession, BackendError> {
        if params.config.trim().is_empty() {
            return Err(BackendError::EmptyConfig);
        }
        let helper =
            engines::find_tunnel_helper().ok_or_else(|| BackendError::message(NO_ENGINE))?;
        let base = session_dir()?.join(format!("andvpn-{}-{}", self.kind, unique_id()));
        let profile = base.with_extension("profile");
        let log = base.with_extension("log");
        let stop = base.with_extension("stop");
        let io = |e: std::io::Error| BackendError::message(e.to_string());
        write_private(&profile, params.config.trim()).map_err(io)?;
        write_private(&log, "").map_err(io)?;

        let result = run_privileged_shell(&start_script(&helper, self.kind, &profile, &stop, &log));
        // The helper has read the password by the time it answers.
        let _ = fs::remove_file(&profile);
        let said = fs::read_to_string(&log).unwrap_or_default();

        let connected = result.and_then(|out| {
            let pid = out.lines().rev().find_map(|l| l.trim().parse::<u32>().ok());
            pid.zip(last_line(&said, "CONNECTED "))
                .ok_or_else(|| BackendError::message(format!("{} did not start.", self.name)))
        });
        match connected {
            Ok((pid, interface)) => Ok(TunnelSession {
                protocol: self.protocol.into(),
                tunnel_name: Some(interface),
                config_path: Some(stop.display().to_string()),
                log_path: Some(log.display().to_string()),
                process_id: Some(pid),
                xray_stats_api: None,
                message: format!("{} connected.", self.name),
                live: true,
            }),
            Err(error) => {
                let _ = fs::remove_file(&log);
                // The helper's own words are clearer than the script's failure.
                Err(last_line(&said, "ERROR ")
                    .map(|why| BackendError::message(format!("{}: {why}", self.name)))
                    .unwrap_or(error))
            }
        }
    }

    fn disconnect(&self, session: &TunnelSession) -> Result<(), BackendError> {
        let stop = session
            .config_path
            .as_deref()
            .map(PathBuf::from)
            .ok_or_else(|| BackendError::message("No tunnel session to stop."))?;
        fs::write(&stop, "").map_err(|e| BackendError::message(e.to_string()))?;
        let mut result = Ok(());
        if let Some(pid) = session.process_id {
            if !ended_within(pid, Duration::from_secs(8)) {
                result = run_privileged_shell(&format!("kill -TERM {pid} 2>/dev/null || true"))
                    .map(|_| ());
            }
        }
        let _ = fs::remove_file(&stop);
        if let Some(log) = session.log_path.as_deref() {
            let _ = fs::remove_file(log);
        }
        result
    }
}

/// Start the helper in the background and wait for it to say it is connected.
/// It stays `;`-ended because the macOS elevation joins lines with spaces.
fn start_script(helper: &Path, kind: &str, profile: &Path, stop: &Path, log: &Path) -> String {
    let quote = |p: &Path| shell_quote(&p.display().to_string());
    let (helper, profile, stop, log) = (quote(helper), quote(profile), quote(stop), quote(log));
    format!(
        "nohup {helper} -type {kind} -profile {profile} -stop {stop} >{log} 2>&1 </dev/null & pid=$!; \
         i=0; while [ $i -lt {CONNECT_WAIT_SECS} ]; do \
         grep -q '^CONNECTED ' {log} && {{ echo $pid; exit 0; }}; \
         kill -0 $pid 2>/dev/null || exit 1; sleep 1; i=$((i+1)); done; \
         kill -TERM $pid 2>/dev/null; exit 1"
    )
}

/// The rest of the last line that starts with `prefix`.
fn last_line(log: &str, prefix: &str) -> Option<String> {
    log.lines()
        .rev()
        .find_map(|l| l.strip_prefix(prefix))
        .map(|rest| rest.trim().to_string())
}

/// `ps` can see a root process from a user account, where `kill -0` cannot.
fn ended_within(pid: u32, limit: Duration) -> bool {
    let step = Duration::from_millis(200);
    let mut waited = Duration::ZERO;
    while waited < limit {
        let alive = Command::new("ps")
            .args(["-o", "stat=", "-p", &pid.to_string()])
            .stderr(Stdio::null())
            .output()
            // A finished process nobody has collected yet still has a row.
            .map(|o| o.status.success() && !o.stdout.trim_ascii().starts_with(b"Z"))
            .unwrap_or(false);
        if !alive {
            return true;
        }
        thread::sleep(step);
        waited += step;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_script_survives_being_joined_into_one_line() {
        let script = start_script(
            Path::new("/opt/a b/andvpn-tunnel"),
            "ikev2",
            Path::new("/tmp/a.profile"),
            Path::new("/tmp/a.stop"),
            Path::new("/tmp/a.log"),
        );
        assert!(!script.contains('\n'));
        assert!(script.starts_with(
            "nohup '/opt/a b/andvpn-tunnel' -type ikev2 -profile '/tmp/a.profile' -stop '/tmp/a.stop' "
        ));
        assert!(script.contains("& pid=$!; "));
    }

    #[test]
    fn the_helpers_reason_is_read_from_its_output() {
        let log = "WARNING x\nERROR the server refused the login: authentication failed\n";
        assert_eq!(
            last_line(log, "ERROR ").as_deref(),
            Some("the server refused the login: authentication failed")
        );
        assert_eq!(last_line(log, "CONNECTED "), None);
    }

    #[test]
    fn an_ended_process_is_noticed() {
        let mut child = Command::new("true").spawn().unwrap();
        assert!(ended_within(child.id(), Duration::from_secs(5)));
        let _ = child.wait();
        assert!(!ended_within(
            std::process::id(),
            Duration::from_millis(400)
        ));
    }

    /// A real tunnel to the server the `scripts/*/test-{softether,ikev2}.sh`
    /// scripts start, through this backend and the bundled helper.
    #[test]
    #[ignore = "needs root and a test server: run scripts/*/test-softether.sh or test-ikev2.sh"]
    fn live_tunnel_through_bundled_helper() {
        engines::init(
            std::env::temp_dir().join("andvpn-tunnel-live"),
            Some(env!("CARGO_MANIFEST_DIR").into()),
        );
        let var = |name: &str| std::env::var(name).expect(name);
        let backend = match var("ANDVPN_TUNNEL_TEST_TYPE").as_str() {
            "ikev2" => IKEV2,
            _ => SOFTETHER,
        };
        // An address that answers only through the tunnel.
        let gateway = var("ANDVPN_TUNNEL_TEST_PING");
        let profile = |file: &str| ConnectParams {
            protocol: backend.protocol.into(),
            config: fs::read_to_string(var(file)).unwrap(),
            endpoint: String::new(),
            port: 5555,
        };
        let run = |program: &str, args: &[&str]| {
            let out = Command::new(program).args(args).output().unwrap();
            (
                out.status.success(),
                String::from_utf8_lossy(&out.stdout).into_owned(),
            )
        };
        let route = || {
            if cfg!(target_os = "macos") {
                run("route", &["-n", "get", &gateway]).1
            } else {
                run("ip", &["route", "get", &gateway]).1
            }
        };

        // The tunnel carries IPv4 only, so IPv6 must be refused, not left to
        // go around it.
        let ipv6_blocked = || {
            if cfg!(target_os = "macos") {
                run("route", &["-n", "get", "-inet6", "2001:db8::1"])
                    .1
                    .contains("REJECT")
            } else {
                run("ip", &["-6", "route", "show"])
                    .1
                    .contains("unreachable ::/1")
            }
        };

        let session = backend
            .connect(&profile("ANDVPN_TUNNEL_TEST_PROFILE"))
            .unwrap();
        let interface = session.tunnel_name.clone().unwrap();
        let through = route();
        let blocked = ipv6_blocked();
        let (answered, ping) = run("ping", &["-c", "3", &gateway]);
        println!("interface {interface}\n{through}\n{ping}");
        backend.disconnect(&session).unwrap();
        assert!(through.contains(&interface), "not routed into the tunnel");
        assert!(answered, "no ping through the tunnel");
        assert!(!route().contains(&interface), "route left behind");
        println!("IPv6 refused while connected: {blocked}");
        assert!(blocked, "IPv6 not blocked while connected");
        assert!(!ipv6_blocked(), "IPv6 block left behind");

        let refused = backend
            .connect(&profile("ANDVPN_TUNNEL_TEST_BAD_PASSWORD"))
            .unwrap_err()
            .to_string();
        println!("wrong password: {refused}");
        assert!(refused.contains("authentication failed"), "{refused}");

        let untrusted = backend
            .connect(&profile("ANDVPN_TUNNEL_TEST_BAD_NAME"))
            .unwrap_err()
            .to_string();
        println!("wrong server name: {untrusted}");
        assert!(
            untrusted.contains("could not verify the server"),
            "{untrusted}"
        );
    }
}
