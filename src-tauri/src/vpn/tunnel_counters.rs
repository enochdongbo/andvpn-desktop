//! Byte counters of the tunnel's own network interface on Mac and Linux.
//!
//! With a full tunnel, the route to the internet goes through the tunnel, so
//! asking the system for that route names it. If the route does not go through
//! a tunnel interface, nothing is counted.

#![cfg(any(target_os = "macos", target_os = "linux"))]

use std::process::Command;

use super::traffic::TrafficCounters;

/// Any public address: only the route to it is looked up, nothing is sent.
const PROBE: &str = "1.1.1.1";

fn is_tunnel(name: &str) -> bool {
    ["utun", "tun", "wg", "ppp", "awg", "andvpn"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

/// The word after `marker` in the output of the route command.
fn word_after<'a>(text: &'a str, marker: &str) -> Option<&'a str> {
    let mut words = text.split_whitespace();
    words.find(|word| *word == marker)?;
    words.next()
}

fn output(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The tunnel interface that internet traffic currently goes through.
pub fn tunnel_interface() -> Option<String> {
    tunnel_interface_to(PROBE)
}

/// The tunnel interface that traffic to `address` goes through.
pub fn tunnel_interface_to(address: &str) -> Option<String> {
    let name = if cfg!(target_os = "macos") {
        let text = output("/sbin/route", &["-n", "get", address])?;
        word_after(&text, "interface:")?.to_string()
    } else {
        let text = output("ip", &["route", "get", address])?;
        word_after(&text, "dev")?.to_string()
    };
    is_tunnel(&name).then_some(name)
}

pub fn read(name: &str) -> Option<TrafficCounters> {
    let (bytes_rx, bytes_tx) = if cfg!(target_os = "macos") {
        parse_netstat(&output("/usr/sbin/netstat", &["-ibn", "-I", name])?, name)?
    } else {
        let count = |file: &str| {
            std::fs::read_to_string(format!("/sys/class/net/{name}/statistics/{file}"))
                .ok()?
                .trim()
                .parse::<u64>()
                .ok()
        };
        (count("rx_bytes")?, count("tx_bytes")?)
    };
    Some(TrafficCounters {
        bytes_rx,
        bytes_tx,
        packets_rx: None,
        packets_tx: None,
        // The interface was made for this connection.
        session_scoped: true,
    })
}

/// The `<Link#n>` row of `netstat -ibn`. A tunnel has no hardware address, so
/// columns are counted from the end: Ibytes is 5th, Obytes 2nd.
fn parse_netstat(text: &str, name: &str) -> Option<(u64, u64)> {
    text.lines().find_map(|line| {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 9 || cols[0] != name || !cols[2].starts_with("<Link#") {
            return None;
        }
        let back = |n: usize| cols[cols.len() - n].parse::<u64>().ok();
        Some((back(5)?, back(2)?))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_route_and_netstat_output() {
        let mac = "   route to: 1.1.1.1\n  interface: utun4\n      flags: <UP>\n";
        assert_eq!(word_after(mac, "interface:"), Some("utun4"));
        assert_eq!(
            word_after("1.1.1.1 dev tun0 src 10.8.0.2", "dev"),
            Some("tun0")
        );
        assert!(is_tunnel("utun4") && is_tunnel("awg0"));
        assert!(!is_tunnel("en0") && !is_tunnel("eth0") && !is_tunnel("wlan0"));
        let stats = "Name  Mtu   Network  Address  Ipkts Ierrs  Ibytes  Opkts Oerrs  Obytes  Coll\n\
                     utun4 1420  <Link#20>            12     0    3456      7     0     890     0\n\
                     utun4 1420  10.8/24  10.8.0.2    12     -    1111      7     -     222     -\n";
        assert_eq!(parse_netstat(stats, "utun4"), Some((3456, 890)));
        assert_eq!(parse_netstat(stats, "utun5"), None);
    }
}
