//! Live tunnel traffic counters (RX/TX bytes + derived rates).
//!
//! Windows WireGuard: prefer `wg show <tunnel> transfer`, then fall back to
//! `Get-NetAdapterStatistics` for AndVPN-named adapters. Other protocols use
//! the adapter-name heuristic when a tunnel name is known.

use serde::{Deserialize, Serialize};
use std::process::Command;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrafficSnapshot {
    pub bytes_rx: u64,
    pub bytes_tx: u64,
    pub packets_rx: Option<u64>,
    pub packets_tx: Option<u64>,
    /// Bytes/sec since previous sample (0 on first sample).
    pub rx_bps: u64,
    pub tx_bps: u64,
}

#[derive(Debug, Default)]
pub struct TrafficTracker {
    last: Option<(Instant, u64, u64)>,
}

impl TrafficTracker {
    pub fn update(&mut self, bytes_rx: u64, bytes_tx: u64, packets: (Option<u64>, Option<u64>)) -> TrafficSnapshot {
        let now = Instant::now();
        let (rx_bps, tx_bps) = if let Some((prev_t, prev_rx, prev_tx)) = self.last {
            let dt = now.duration_since(prev_t).as_secs_f64().max(0.001);
            let drx = bytes_rx.saturating_sub(prev_rx) as f64 / dt;
            let dtx = bytes_tx.saturating_sub(prev_tx) as f64 / dt;
            (drx as u64, dtx as u64)
        } else {
            (0, 0)
        };
        self.last = Some((now, bytes_rx, bytes_tx));
        TrafficSnapshot {
            bytes_rx,
            bytes_tx,
            packets_rx: packets.0,
            packets_tx: packets.1,
            rx_bps,
            tx_bps,
        }
    }

}

/// Read counters for an active session.
pub fn read_traffic(protocol: &str, tunnel_name: Option<&str>) -> Option<(u64, u64, Option<u64>, Option<u64>)> {
    let proto = protocol.trim().to_ascii_uppercase();
    if proto == "WIREGUARD" {
        if let Some(name) = tunnel_name {
            if let Some(v) = read_wg_transfer(name) {
                return Some(v);
            }
        }
    }
    if let Some(name) = tunnel_name {
        if let Some(v) = read_adapter_stats(name) {
            return Some(v);
        }
    }
    // Broad fallback: any AndVPN / WireGuard adapter.
    read_adapter_stats_fuzzy()
}

fn read_wg_transfer(tunnel_name: &str) -> Option<(u64, u64, Option<u64>, Option<u64>)> {
    let wg = crate::vpn::engines::find_wg_exe()?;
    let output = Command::new(&wg)
        .args(["show", tunnel_name, "transfer"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_wg_transfer(&String::from_utf8_lossy(&output.stdout))
}

/// `wg show <iface> transfer` lines: `<pubkey>\t<rx>\t<tx>`
pub fn parse_wg_transfer(text: &str) -> Option<(u64, u64, Option<u64>, Option<u64>)> {
    let mut rx = 0u64;
    let mut tx = 0u64;
    let mut any = false;
    for line in text.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 3 {
            if let (Ok(r), Ok(t)) = (parts[1].parse::<u64>(), parts[2].parse::<u64>()) {
                rx = rx.saturating_add(r);
                tx = tx.saturating_add(t);
                any = true;
            }
        }
    }
    any.then_some((rx, tx, None, None))
}

fn read_adapter_stats(tunnel_name: &str) -> Option<(u64, u64, Option<u64>, Option<u64>)> {
    let name_lit = tunnel_name.replace('\'', "''");
    let script = format!(
        "$ErrorActionPreference='SilentlyContinue'; \
         $a = Get-NetAdapter -Name '{name_lit}' -ErrorAction SilentlyContinue; \
         if (-not $a) {{ $a = Get-NetAdapter | Where-Object {{ $_.Name -like '*{name_lit}*' }} | Select-Object -First 1 }}; \
         if (-not $a) {{ exit 2 }}; \
         $s = Get-NetAdapterStatistics -Name $a.Name; \
         Write-Output (\"{{0}} {{1}} {{2}} {{3}}\" -f $s.ReceivedBytes,$s.SentBytes,$s.ReceivedUnicastPackets,$s.SentUnicastPackets)"
    );
    run_stats_script(&script)
}

fn read_adapter_stats_fuzzy() -> Option<(u64, u64, Option<u64>, Option<u64>)> {
    let script = "\
$ErrorActionPreference='SilentlyContinue'; \
$a = Get-NetAdapter | Where-Object { \
  $_.InterfaceDescription -match 'WireGuard|Wintun|TAP-Windows|OpenVPN|AndVPN' \
  -or $_.Name -like 'andvpn*' \
} | Select-Object -First 1; \
if (-not $a) { exit 2 }; \
$s = Get-NetAdapterStatistics -Name $a.Name; \
Write-Output (\"{0} {1} {2} {3}\" -f $s.ReceivedBytes,$s.SentBytes,$s.ReceivedUnicastPackets,$s.SentUnicastPackets)";
    run_stats_script(script)
}

fn run_stats_script(script: &str) -> Option<(u64, u64, Option<u64>, Option<u64>)> {
    let output = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let line = String::from_utf8_lossy(&output.stdout);
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() < 2 {
        return None;
    }
    let rx = parts[0].parse().ok()?;
    let tx = parts[1].parse().ok()?;
    let prx = parts.get(2).and_then(|p| p.parse().ok());
    let ptx = parts.get(3).and_then(|p| p.parse().ok());
    Some((rx, tx, prx, ptx))
}

#[allow(dead_code)]
pub fn poll_interval() -> Duration {
    Duration::from_secs(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wg_transfer() {
        let sample = "abcd1234\t1024\t2048\notherkey\t10\t20\n";
        let (rx, tx, _, _) = parse_wg_transfer(sample).unwrap();
        assert_eq!(rx, 1034);
        assert_eq!(tx, 2068);
    }

    #[test]
    fn rates_from_delta() {
        let mut t = TrafficTracker::default();
        let first = t.update(1000, 2000, (None, None));
        assert_eq!(first.rx_bps, 0);
        std::thread::sleep(Duration::from_millis(50));
        let second = t.update(3000, 4000, (None, None));
        assert!(second.rx_bps > 0);
        assert!(second.tx_bps > 0);
    }
}
