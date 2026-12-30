//! WireGuard Plus (AmneziaWG) on macOS and Linux: bundled `awg-quick`, which
//! uses the Linux kernel module when there is one and `amneziawg-go` otherwise.

use super::unix_process::{
    run_privileged_shell, session_dir, shell_quote, unique_id, write_private,
};
use super::{is_wireguard_config, BackendError, ConnectParams, TunnelSession, VpnBackend};
use crate::vpn::engines;
use std::fs;
use std::path::Path;

/// How long the first handshake may take before the connect counts as failed.
const HANDSHAKE_WAIT_SECS: u32 = 15;

const NO_ENGINE: &str = "This copy of AndVPN has no WireGuard Plus engine. Update AndVPN, \
                         or choose another connection type.";

const NO_ANSWER: &str = "WireGuard Plus got no answer from the server. This network may \
                         block it; try another type.";

pub struct UnixAmneziaWgBackend;

impl VpnBackend for UnixAmneziaWgBackend {
    fn connect(&self, params: &ConnectParams) -> Result<TunnelSession, BackendError> {
        let exe = engines::find_awg_quick().ok_or_else(|| BackendError::message(NO_ENGINE))?;
        let config = params.config.trim();
        if config.is_empty() {
            return Err(BackendError::EmptyConfig);
        }
        if !is_wireguard_config(config) {
            return Err(BackendError::InvalidWireGuardConfig);
        }

        let id = unique_id();
        let name = format!("andvpn{}", &id[id.len().saturating_sub(8)..]);
        let path = session_dir()?.join(format!("{name}.conf"));
        write_private(&path, config).map_err(|e| BackendError::message(e.to_string()))?;

        let script = up_script(&exe, &path, &name, has_keepalive(config));
        if let Err(e) = run_privileged_shell(&script) {
            let _ = fs::remove_file(&path);
            return Err(plain_error(e));
        }
        Ok(TunnelSession {
            protocol: "AMNEZIAWG".into(),
            tunnel_name: Some(name),
            config_path: Some(path.display().to_string()),
            log_path: None,
            process_id: None,
            xray_stats_api: None,
            message: "WireGuard Plus connected.".into(),
            live: true,
        })
    }

    fn disconnect(&self, session: &TunnelSession) -> Result<(), BackendError> {
        let exe = engines::find_awg_quick().ok_or_else(|| BackendError::message(NO_ENGINE))?;
        let path = session
            .config_path
            .as_deref()
            .ok_or_else(|| BackendError::message("No awg-quick config path in session."))?;
        let result = run_privileged_shell(&quick_command(&exe, "down", Path::new(path)));
        let _ = fs::remove_file(path);
        result.map(|_| ())
    }
}

/// The elevation wraps a failure in the script's whole log, and on a Mac in
/// words about administrator approval. No answer is not an approval problem.
fn plain_error(error: BackendError) -> BackendError {
    if error.to_string().contains(NO_ANSWER) {
        BackendError::message(NO_ANSWER)
    } else {
        error
    }
}

/// Without a keepalive no handshake happens until something sends traffic.
fn has_keepalive(config: &str) -> bool {
    config.lines().any(|line| {
        line.split_once('=').is_some_and(|(key, value)| {
            key.trim().eq_ignore_ascii_case("PersistentKeepalive")
                && value.trim().parse::<u32>().is_ok_and(|secs| secs > 0)
        })
    })
}

/// `awg-quick` finds `awg`, `amneziawg-go` and (macOS) `bash` beside itself.
fn quick_command(exe: &Path, action: &str, config: &Path) -> String {
    let dir = exe.parent().unwrap_or(Path::new("."));
    format!(
        "PATH={}:\"$PATH\" {} {action} {}",
        shell_quote(&dir.display().to_string()),
        shell_quote(&exe.display().to_string()),
        shell_quote(&config.display().to_string())
    )
}

/// Bring the tunnel up and, where a handshake is due at once, take it down
/// again if none arrives: an interface that is up can still carry nothing.
/// One script, so the computer asks for approval only once. It stays a list of
/// `;`-ended commands because the macOS elevation joins lines with spaces.
fn up_script(exe: &Path, config: &Path, name: &str, verify: bool) -> String {
    let up = quick_command(exe, "up", config);
    if !verify {
        return up;
    }
    let awg = shell_quote(&exe.with_file_name("awg").display().to_string());
    let down = quick_command(exe, "down", config);
    // macOS names the interface utunN and records it in this file.
    let interface = if cfg!(target_os = "macos") {
        format!("$(cat /var/run/amneziawg/{name}.name)")
    } else {
        name.to_string()
    };
    format!(
        "{up} || exit 1; i=0; while [ $i -lt {HANDSHAKE_WAIT_SECS} ]; do \
         {awg} show \"{interface}\" latest-handshakes | grep -q '[[:space:]][1-9]' && exit 0; \
         sleep 1; i=$((i+1)); done; {down}; \
         echo '{NO_ANSWER}' >&2; \
         exit 1"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keepalive_decides_whether_to_wait_for_a_handshake() {
        assert!(has_keepalive("[Peer]\nPersistentKeepalive = 25"));
        assert!(!has_keepalive("[Peer]\nPersistentKeepalive = 0"));
        assert!(!has_keepalive("[Peer]\nAllowedIPs = 0.0.0.0/0"));
    }

    #[test]
    fn up_script_survives_being_joined_into_one_line() {
        let script = up_script(
            Path::new("/opt/a b/awg-quick"),
            Path::new("/tmp/andvpn1.conf"),
            "andvpn1",
            true,
        );
        assert!(!script.contains('\n'));
        assert!(script.contains("'/opt/a b/awg-quick' up '/tmp/andvpn1.conf' || exit 1;"));
        assert!(script.contains(" down '/tmp/andvpn1.conf'; "));
    }

    #[test]
    fn no_answer_is_shown_without_the_script_log() {
        let wrapped = BackendError::message(format!("needs approval. [#] ip link {NO_ANSWER}"));
        assert_eq!(plain_error(wrapped).to_string(), NO_ANSWER);
        let other = BackendError::message("User canceled.");
        assert_eq!(plain_error(other).to_string(), "User canceled.");
    }

    #[test]
    fn profile_file_is_readable_by_the_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let path = std::env::temp_dir().join(format!("andvpn-awg-test-{}", unique_id()));
        write_private(&path, "x").unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        let _ = fs::remove_file(&path);
        assert_eq!(mode & 0o077, 0);
    }

    /// A real tunnel to the server `scripts/*/test-amneziawg.sh` starts,
    /// through this backend and the bundled tools.
    #[test]
    #[ignore = "needs root and a test server: run scripts/*/test-amneziawg.sh"]
    fn live_tunnel_through_bundled_tools() {
        use std::process::Command;

        engines::init(
            std::env::temp_dir().join("andvpn-awg-live"),
            Some(env!("CARGO_MANIFEST_DIR").into()),
        );
        let params = |var: &str| ConnectParams {
            protocol: "AMNEZIAWG".into(),
            config: fs::read_to_string(std::env::var(var).expect(var)).unwrap(),
            endpoint: String::new(),
            port: 51830,
        };
        let awg = engines::find_awg_quick().unwrap().with_file_name("awg");
        let show = |args: &[&str]| {
            let out = Command::new(&awg)
                .arg("show")
                .args(args)
                .output()
                .unwrap();
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };
        // The server's interface is listed too.
        let before = show(&["interfaces"]);
        let backend = UnixAmneziaWgBackend;

        let session = backend.connect(&params("ANDVPN_AWG_TEST_CONF")).unwrap();
        let name = session.tunnel_name.clone().unwrap();
        // macOS calls the interface utunN; it is the one that was not there.
        let interface = if cfg!(target_os = "macos") {
            fs::read_to_string(format!("/var/run/amneziawg/{name}.name"))
                .unwrap()
                .trim()
                .to_string()
        } else {
            name
        };
        // On one Mac a ping to the server would never enter the tunnel.
        if cfg!(target_os = "linux") {
            let ping = Command::new("ping")
                .args(["-c", "3", "-W", "2", "100.90.0.1"])
                .status()
                .unwrap();
            assert!(ping.success(), "no ping through the tunnel");
        }
        for what in ["latest-handshakes", "transfer"] {
            let text = show(&[&interface, what]);
            println!("{what}: {text}");
            assert!(text.split_whitespace().nth(1).is_some_and(|v| v != "0"));
        }
        // The data usage view counts this interface: the app must find it from
        // the route alone, and read what went through it.
        use crate::vpn::tunnel_counters;
        // The Mac test tunnel carries only the server's address; Linux's carries all.
        let found = if cfg!(target_os = "macos") {
            tunnel_counters::tunnel_interface_to("100.90.0.1")
        } else {
            tunnel_counters::tunnel_interface()
        };
        assert_eq!(found, Some(interface.clone()));
        let counted = tunnel_counters::read(&interface).expect("interface counters");
        println!("counted: {} received, {} sent", counted.bytes_rx, counted.bytes_tx);
        if cfg!(target_os = "linux") {
            assert!(counted.bytes_rx > 0 && counted.bytes_tx > 0);
        }
        backend.disconnect(&session).unwrap();
        std::thread::sleep(std::time::Duration::from_secs(1));
        assert_eq!(show(&["interfaces"]), before, "interface left behind");

        // Different disguise values from the server's: no handshake, and the
        // connect must say so and leave nothing up.
        let error = backend
            .connect(&params("ANDVPN_AWG_TEST_BAD_CONF"))
            .unwrap_err()
            .to_string();
        println!("mismatched values: {error}");
        assert_eq!(error, NO_ANSWER);
        std::thread::sleep(std::time::Duration::from_secs(1));
        assert_eq!(show(&["interfaces"]), before, "interface left behind");
    }
}
