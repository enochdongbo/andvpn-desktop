//! Live tunnel traffic counters (RX/TX bytes + derived rates).
//!
//! **Hot path (every ~1s while Connected):** never spawn powershell/cmd/wt.
//! Windows reads interface counters via IP Helper (`GetIfTable2`). WireGuard
//! may additionally call `wg.exe show … transfer` with `CREATE_NO_WINDOW`.
//! Do not reintroduce shell-based adapter statistics on this path.

use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[cfg(windows)]
use crate::vpn::win_process::silent_command;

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
    pub fn update(
        &mut self,
        bytes_rx: u64,
        bytes_tx: u64,
        packets: (Option<u64>, Option<u64>),
    ) -> TrafficSnapshot {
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

/// Read counters for an active session (all protocols share this path).
pub fn read_traffic(
    protocol: &str,
    tunnel_name: Option<&str>,
) -> Option<(u64, u64, Option<u64>, Option<u64>)> {
    let proto = protocol.trim().to_ascii_uppercase();
    // V2Ray uses a local SOCKS/HTTP proxy rather than a virtual NIC; never
    // fall back to fuzzy VPN adapter matching (could read an unrelated tunnel).
    if proto == "V2RAY" {
        return None;
    }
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
    read_adapter_stats_fuzzy()
}

fn read_wg_transfer(tunnel_name: &str) -> Option<(u64, u64, Option<u64>, Option<u64>)> {
    #[cfg(windows)]
    {
        let wg = crate::vpn::engines::find_wg_exe()?;
        let output = silent_command(&wg)
            .args(["show", tunnel_name, "transfer"])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        return parse_wg_transfer(&String::from_utf8_lossy(&output.stdout));
    }
    #[cfg(not(windows))]
    {
        let _ = tunnel_name;
        None
    }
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
    #[cfg(windows)]
    {
        return win_ifstats::stats_for_name(tunnel_name);
    }
    #[cfg(not(windows))]
    {
        let _ = tunnel_name;
        None
    }
}

fn read_adapter_stats_fuzzy() -> Option<(u64, u64, Option<u64>, Option<u64>)> {
    #[cfg(windows)]
    {
        win_ifstats::stats_fuzzy_vpn()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[allow(dead_code)]
pub fn poll_interval() -> Duration {
    Duration::from_secs(1)
}

/// True when the traffic hot path never shells to powershell/cmd for polls.
pub fn traffic_poll_avoids_shell() -> bool {
    true
}

#[cfg(windows)]
mod win_ifstats {
    //! Native interface counters via `GetIfTable2` (no console spawn).

    use std::ptr;
    use windows_sys::Win32::Foundation::NO_ERROR;
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        FreeMibTable, GetIfTable2, MIB_IF_ROW2, MIB_IF_TABLE2,
    };

    /// `IfOperStatusUp` from `ifdef.h`.
    const IF_OPER_STATUS_UP: i32 = 1;

    fn utf16_to_string(buf: &[u16]) -> String {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..len])
    }

    fn row_stats(row: &MIB_IF_ROW2) -> (u64, u64, Option<u64>, Option<u64>) {
        (
            row.InOctets,
            row.OutOctets,
            Some(row.InUcastPkts),
            Some(row.OutUcastPkts),
        )
    }

    fn is_vpnish(alias: &str, desc: &str) -> bool {
        let a = alias.to_ascii_lowercase();
        let d = desc.to_ascii_lowercase();
        a.starts_with("andvpn")
            || a.contains("wireguard")
            || d.contains("wireguard")
            || d.contains("wintun")
            || d.contains("tap-windows")
            || d.contains("tap-win")
            || d.contains("openvpn")
            || d.contains("andvpn")
            || d.contains("softether")
            || d.contains("openconnect")
            || (d.contains("vpn") && !d.contains("wan miniport"))
    }

    unsafe fn with_table<F, R>(f: F) -> Option<R>
    where
        F: FnOnce(&[MIB_IF_ROW2]) -> Option<R>,
    {
        let mut table: *mut MIB_IF_TABLE2 = ptr::null_mut();
        let status = GetIfTable2(&mut table);
        if status != NO_ERROR || table.is_null() {
            return None;
        }
        let result = {
            let t = &*table;
            let rows = std::slice::from_raw_parts(t.Table.as_ptr(), t.NumEntries as usize);
            f(rows)
        };
        FreeMibTable(table as *mut _);
        result
    }

    pub fn stats_for_name(name: &str) -> Option<(u64, u64, Option<u64>, Option<u64>)> {
        let needle = name.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return None;
        }
        unsafe {
            with_table(|rows| {
                let mut best: Option<(usize, (u64, u64, Option<u64>, Option<u64>))> = None;
                for row in rows {
                    if row.OperStatus != IF_OPER_STATUS_UP {
                        continue;
                    }
                    let alias = utf16_to_string(&row.Alias);
                    let alias_l = alias.to_ascii_lowercase();
                    let score = if alias_l == needle {
                        0usize
                    } else if alias_l.contains(&needle) || needle.contains(&alias_l) {
                        1
                    } else {
                        continue;
                    };
                    let stats = row_stats(row);
                    match best {
                        Some((s, _)) if s <= score => {}
                        _ => best = Some((score, stats)),
                    }
                }
                best.map(|(_, s)| s)
            })
        }
    }

    pub fn stats_fuzzy_vpn() -> Option<(u64, u64, Option<u64>, Option<u64>)> {
        unsafe {
            with_table(|rows| {
                for row in rows {
                    if row.OperStatus != IF_OPER_STATUS_UP {
                        continue;
                    }
                    let alias = utf16_to_string(&row.Alias);
                    let desc = utf16_to_string(&row.Description);
                    if is_vpnish(&alias, &desc) {
                        return Some(row_stats(row));
                    }
                }
                None
            })
        }
    }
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

    #[test]
    fn v2ray_skips_nic_fuzzy_stats() {
        assert!(read_traffic("V2RAY", Some("127.0.0.1:10809")).is_none());
    }

    #[test]
    fn traffic_poll_never_uses_powershell_cmd() {
        // Contract for the Connected-state ~1s poller (all protocols).
        assert!(traffic_poll_avoids_shell());
        let src = include_str!("traffic.rs");
        let impl_src = src
            .split("#[cfg(test)]")
            .next()
            .unwrap_or(src);
        let code: String = impl_src
            .lines()
            .filter(|l| {
                let t = l.trim_start();
                !(t.starts_with("//") || t.starts_with("//!"))
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !code.contains("Command::new(\"powershell\")"),
            "traffic hot path must not spawn powershell"
        );
        assert!(
            !code.contains("Command::new(\"cmd\")"),
            "traffic hot path must not spawn cmd"
        );
        assert!(
            !code.contains("Get-NetAdapterStatistics") && !code.contains("Get-NetAdapter "),
            "traffic hot path must not shell NetAdapter cmdlets"
        );
        assert!(
            code.contains("GetIfTable2"),
            "traffic hot path must use native IP Helper stats"
        );
    }

    #[test]
    #[cfg(windows)]
    fn wg_transfer_uses_silent_spawn_helper() {
        let src = include_str!("traffic.rs");
        assert!(
            src.contains("silent_command"),
            "wg.exe must go through silent_command (CREATE_NO_WINDOW)"
        );
    }
}
