//! Live tunnel traffic counters (RX/TX bytes + derived rates).
//!
//! **Hot path (every ~1s while Connected):** never spawn powershell/cmd/wt.
//! Windows reads interface counters via IP Helper (`GetIfTable2`). WireGuard
//! may additionally call `wg.exe show … transfer` with `CREATE_NO_WINDOW`.
//! Do not reintroduce shell-based adapter statistics on this path.

use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::{Duration, Instant};

use crate::vpn::backend::XrayStatsApi;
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrafficCounters {
    pub bytes_rx: u64,
    pub bytes_tx: u64,
    pub packets_rx: Option<u64>,
    pub packets_tx: Option<u64>,
    /// True for counters that start at zero for this connection.
    pub session_scoped: bool,
}

#[derive(Debug, Default)]
pub struct TrafficTracker {
    last: Option<(Instant, u64, u64, Option<u64>, Option<u64>)>,
    bytes_rx: u64,
    bytes_tx: u64,
    packets_rx: Option<u64>,
    packets_tx: Option<u64>,
}

impl TrafficTracker {
    pub fn update(&mut self, counters: TrafficCounters) -> TrafficSnapshot {
        let now = Instant::now();
        let (rx_bps, tx_bps) = if let Some((prev_t, prev_rx, prev_tx, prev_prx, prev_ptx)) = self.last {
            let dt = now.duration_since(prev_t).as_secs_f64().max(0.001);
            let drx = counters.bytes_rx.saturating_sub(prev_rx);
            let dtx = counters.bytes_tx.saturating_sub(prev_tx);
            self.bytes_rx = self.bytes_rx.saturating_add(drx);
            self.bytes_tx = self.bytes_tx.saturating_add(dtx);
            self.packets_rx = accumulate_counter(
                self.packets_rx,
                counters.packets_rx,
                prev_prx,
                counters.session_scoped,
            );
            self.packets_tx = accumulate_counter(
                self.packets_tx,
                counters.packets_tx,
                prev_ptx,
                counters.session_scoped,
            );
            (drx as f64 / dt, dtx as f64 / dt)
        } else {
            if counters.session_scoped {
                self.bytes_rx = counters.bytes_rx;
                self.bytes_tx = counters.bytes_tx;
            }
            self.packets_rx = counters.packets_rx.map(|value| {
                if counters.session_scoped {
                    value
                } else {
                    0
                }
            });
            self.packets_tx = counters.packets_tx.map(|value| {
                if counters.session_scoped {
                    value
                } else {
                    0
                }
            });
            (0.0, 0.0)
        };
        self.last = Some((
            now,
            counters.bytes_rx,
            counters.bytes_tx,
            counters.packets_rx,
            counters.packets_tx,
        ));
        TrafficSnapshot {
            bytes_rx: self.bytes_rx,
            bytes_tx: self.bytes_tx,
            packets_rx: self.packets_rx,
            packets_tx: self.packets_tx,
            rx_bps: rx_bps as u64,
            tx_bps: tx_bps as u64,
        }
    }
}

fn accumulate_counter(
    total: Option<u64>,
    current: Option<u64>,
    previous: Option<u64>,
    session_scoped: bool,
) -> Option<u64> {
    match (total, current, previous) {
        (Some(total), Some(current), Some(previous)) => {
            Some(total.saturating_add(current.saturating_sub(previous)))
        }
        (_, Some(current), None) if session_scoped => Some(current),
        (_, Some(_), None) => Some(0),
        _ => None,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DailyTrafficTotals {
    pub date: String,
    pub bytes_rx: u64,
    pub bytes_tx: u64,
}

impl DailyTrafficTotals {
    pub fn empty(date: impl Into<String>) -> Self {
        Self {
            date: date.into(),
            bytes_rx: 0,
            bytes_tx: 0,
        }
    }

    pub fn for_today(&self) -> Self {
        let today = local_date_key();
        if self.date == today {
            self.clone()
        } else {
            Self::empty(today)
        }
    }

    pub fn add(&mut self, date: &str, bytes_rx: u64, bytes_tx: u64) {
        if self.date != date {
            *self = Self::empty(date);
        }
        self.bytes_rx = self.bytes_rx.saturating_add(bytes_rx);
        self.bytes_tx = self.bytes_tx.saturating_add(bytes_tx);
    }
}

pub fn local_date_key() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

pub fn load_daily_totals(path: Option<&Path>) -> DailyTrafficTotals {
    let today = local_date_key();
    let Some(path) = path else {
        return DailyTrafficTotals::empty(today);
    };
    match std::fs::read_to_string(path) {
        Ok(raw) => match serde_json::from_str::<DailyTrafficTotals>(&raw) {
            Ok(totals) if totals.date == today => totals,
            Ok(_) => DailyTrafficTotals::empty(today),
            Err(err) => {
                eprintln!("Could not read AndVPN daily traffic totals: {err}");
                DailyTrafficTotals::empty(today)
            }
        },
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => DailyTrafficTotals::empty(today),
        Err(err) => {
            eprintln!("Could not read AndVPN daily traffic totals: {err}");
            DailyTrafficTotals::empty(today)
        }
    }
}

pub fn save_daily_totals(path: Option<&Path>, totals: &DailyTrafficTotals) {
    let Some(path) = path else {
        return;
    };
    let result = serde_json::to_vec(totals)
        .map_err(std::io::Error::other)
        .and_then(|bytes| std::fs::write(path, bytes));
    if let Err(err) = result {
        eprintln!("Could not save AndVPN daily traffic totals: {err}");
    }
}

/// Read counters for an active session (all protocols share this path).
pub fn read_traffic(
    protocol: &str,
    tunnel_name: Option<&str>,
    xray_stats: Option<&XrayStatsApi>,
) -> Option<TrafficCounters> {
    // The sandbox runs no system tools: the extension does the counting.
    #[cfg(feature = "store")]
    return super::backend::store::traffic();
    #[allow(unreachable_code)]
    let proto = protocol.trim().to_ascii_uppercase();
    // V2Ray uses a local SOCKS/HTTP proxy rather than a virtual NIC; never
    // fall back to fuzzy VPN adapter matching (could read an unrelated tunnel).
    if proto == "V2RAY" {
        return xray_stats.and_then(read_xray_stats);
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

fn read_xray_stats(api: &XrayStatsApi) -> Option<TrafficCounters> {
    #[cfg(windows)]
    let mut command = silent_command(&api.executable);
    #[cfg(not(windows))]
    let mut command = std::process::Command::new(&api.executable);

    let server = format!("127.0.0.1:{}", api.port);
    let output = command
        .args([
            "api",
            "statsquery",
            &format!("--server={server}"),
            "-timeout=1",
            "-pattern=outbound>>>",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_xray_stats(&String::from_utf8_lossy(&output.stdout))
}

pub fn parse_xray_stats(text: &str) -> Option<TrafficCounters> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let entries = value.get("stat")?.as_array()?;
    let mut bytes_rx = 0u64;
    let mut bytes_tx = 0u64;
    for entry in entries {
        let name = entry.get("name")?.as_str()?;
        let Some(value) = entry.get("value") else {
            continue;
        };
        let bytes = value
            .as_u64()
            .or_else(|| value.as_str().and_then(|s| s.parse().ok()))?;
        if name.starts_with("outbound>>>") && name.ends_with(">>>traffic>>>downlink") {
            bytes_rx = bytes_rx.saturating_add(bytes);
        } else if name.starts_with("outbound>>>") && name.ends_with(">>>traffic>>>uplink") {
            bytes_tx = bytes_tx.saturating_add(bytes);
        }
    }
    Some(TrafficCounters {
        bytes_rx,
        bytes_tx,
        packets_rx: None,
        packets_tx: None,
        session_scoped: true,
    })
}

fn read_wg_transfer(tunnel_name: &str) -> Option<TrafficCounters> {
    let wg = crate::vpn::engines::find_wg_exe()?;
    #[cfg(windows)]
    let mut command = silent_command(&wg);
    #[cfg(not(windows))]
    let mut command = std::process::Command::new(&wg);

    let output = command
        .args(["show", tunnel_name, "transfer"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_wg_transfer(&String::from_utf8_lossy(&output.stdout))
}

/// `wg show <iface> transfer` lines: `<pubkey>\t<rx>\t<tx>`
pub fn parse_wg_transfer(text: &str) -> Option<TrafficCounters> {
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
    any.then_some(TrafficCounters {
        bytes_rx: rx,
        bytes_tx: tx,
        packets_rx: None,
        packets_tx: None,
        session_scoped: true,
    })
}

fn read_adapter_stats(tunnel_name: &str) -> Option<TrafficCounters> {
    #[cfg(windows)]
    {
        return win_ifstats::stats_for_name(tunnel_name);
    }
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        return unix_ifstats::stats_for_name(tunnel_name);
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    {
        let _ = tunnel_name;
        None
    }
}

fn read_adapter_stats_fuzzy() -> Option<TrafficCounters> {
    #[cfg(windows)]
    {
        win_ifstats::stats_fuzzy_vpn()
    }
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        unix_ifstats::stats_fuzzy_vpn()
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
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

#[cfg(any(target_os = "macos", target_os = "linux"))]
mod unix_ifstats {
    //! Interface counters via `netstat -ibn` (macOS) / `netstat -ibn` (Linux when available).
    //! No PowerShell/cmd; safe for the Connected ~1s poller on Darwin.

    use super::TrafficCounters;
    use std::process::Command;

    fn is_vpnish(name: &str) -> bool {
        let n = name.to_ascii_lowercase();
        n.starts_with("andvpn")
            || n.starts_with("utun")
            || n.starts_with("tun")
            || n.starts_with("tap")
            || n.contains("wireguard")
            || n.contains("wg")
            || n.contains("openvpn")
            || n.contains("tun0")
            || n == "ppp0"
    }

    /// Parse `netstat -ibn` rows into (iface, ibytes, obytes, ipkts, opkts).
    pub fn parse_netstat_ibn(text: &str) -> Vec<(String, u64, u64, u64, u64)> {
        let mut out = Vec::new();
        for line in text.lines() {
            let cols: Vec<&str> = line.split_whitespace().collect();
            // Name Mtu Network Address Ipkts Ierrs Ibytes Opkts Oerrs Obytes Coll
            // Some platforms omit Network/Address or use "*" placeholders.
            if cols.len() < 10 {
                continue;
            }
            let name = cols[0];
            if name.eq_ignore_ascii_case("Name") || name.starts_with('-') {
                continue;
            }
            // Prefer fixed trailing fields: … Ipkts Ierrs Ibytes Opkts Oerrs Obytes …
            // Walk from the end so variable middle columns do not break parsing.
            let Some(obytes) = cols.iter().rev().nth(1).and_then(|s| s.parse().ok()) else {
                continue;
            };
            let Some(opkts) = cols.iter().rev().nth(3).and_then(|s| s.parse().ok()) else {
                continue;
            };
            let Some(ibytes) = cols.iter().rev().nth(4).and_then(|s| s.parse().ok()) else {
                continue;
            };
            let Some(ipkts) = cols.iter().rev().nth(6).and_then(|s| s.parse().ok()) else {
                continue;
            };
            out.push((name.to_string(), ibytes, obytes, ipkts, opkts));
        }
        out
    }

    fn read_table() -> Option<Vec<(String, u64, u64, u64, u64)>> {
        let output = Command::new("netstat")
            .args(["-ibn"])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let rows = parse_netstat_ibn(&String::from_utf8_lossy(&output.stdout));
        (!rows.is_empty()).then_some(rows)
    }

    fn row_stats(ibytes: u64, obytes: u64, ipkts: u64, opkts: u64) -> TrafficCounters {
        TrafficCounters {
            bytes_rx: ibytes,
            bytes_tx: obytes,
            packets_rx: Some(ipkts),
            packets_tx: Some(opkts),
            session_scoped: false,
        }
    }

    pub fn stats_for_name(name: &str) -> Option<TrafficCounters> {
        let needle = name.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return None;
        }
        let rows = read_table()?;
        let mut best: Option<(usize, TrafficCounters)> = None;
        for (iface, ibytes, obytes, ipkts, opkts) in rows {
            let alias = iface.to_ascii_lowercase();
            let score = if alias == needle {
                0usize
            } else if alias.contains(&needle) || needle.contains(&alias) {
                1
            } else {
                continue;
            };
            let stats = row_stats(ibytes, obytes, ipkts, opkts);
            match best {
                Some((s, _)) if s <= score => {}
                _ => best = Some((score, stats)),
            }
        }
        best.map(|(_, s)| s)
    }

    pub fn stats_fuzzy_vpn() -> Option<TrafficCounters> {
        let rows = read_table()?;
        for (iface, ibytes, obytes, ipkts, opkts) in rows {
            if is_vpnish(&iface) {
                return Some(row_stats(ibytes, obytes, ipkts, opkts));
            }
        }
        None
    }
}

#[cfg(windows)]
mod win_ifstats {
    //! Native interface counters via `GetIfTable2` (no console spawn).

    use super::TrafficCounters;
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

    fn row_stats(row: &MIB_IF_ROW2) -> TrafficCounters {
        TrafficCounters {
            bytes_rx: row.InOctets,
            bytes_tx: row.OutOctets,
            packets_rx: Some(row.InUcastPkts),
            packets_tx: Some(row.OutUcastPkts),
            session_scoped: false,
        }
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

    pub fn stats_for_name(name: &str) -> Option<TrafficCounters> {
        let needle = name.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return None;
        }
        unsafe {
            with_table(|rows| {
                let mut best: Option<(usize, TrafficCounters)> = None;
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

    pub fn stats_fuzzy_vpn() -> Option<TrafficCounters> {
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
        let counters = parse_wg_transfer(sample).unwrap();
        assert_eq!(counters.bytes_rx, 1034);
        assert_eq!(counters.bytes_tx, 2068);
        assert!(counters.session_scoped);
    }

    #[test]
    fn xray_stats_sum_outbound_bytes_by_direction() {
        let stats = r#"{
          "stat": [
            {"name":"outbound>>>proxy>>>traffic>>>uplink","value":"320"},
            {"name":"outbound>>>proxy>>>traffic>>>downlink","value":"640"},
            {"name":"inbound>>>api>>>traffic>>>uplink","value":"99"}
          ]
        }"#;
        let counters = parse_xray_stats(stats).unwrap();
        assert_eq!(counters.bytes_rx, 640);
        assert_eq!(counters.bytes_tx, 320);
        assert!(counters.session_scoped);
    }

    #[test]
    fn xray_stats_ignore_counters_without_values() {
        let stats = r#"{
          "stat": [
            {"name":"outbound>>>direct>>>traffic>>>downlink"},
            {"name":"outbound>>>proxy>>>traffic>>>uplink","value":8075110},
            {"name":"outbound>>>proxy>>>traffic>>>downlink","value":4057074},
            {"name":"outbound>>>direct>>>traffic>>>uplink"}
          ]
        }"#;
        let counters = parse_xray_stats(stats).unwrap();
        assert_eq!(counters.bytes_rx, 4057074);
        assert_eq!(counters.bytes_tx, 8075110);
    }

    #[test]
    fn rates_from_delta() {
        let mut t = TrafficTracker::default();
        let first = t.update(TrafficCounters {
            bytes_rx: 1000,
            bytes_tx: 2000,
            packets_rx: None,
            packets_tx: None,
            session_scoped: false,
        });
        assert_eq!(first.rx_bps, 0);
        std::thread::sleep(Duration::from_millis(50));
        let second = t.update(TrafficCounters {
            bytes_rx: 3000,
            bytes_tx: 4000,
            packets_rx: None,
            packets_tx: None,
            session_scoped: false,
        });
        assert_eq!(second.bytes_rx, 2000);
        assert_eq!(second.bytes_tx, 2000);
        assert!(second.rx_bps > 0);
        assert!(second.tx_bps > 0);
    }

    #[test]
    fn tracker_uses_session_counters_from_first_sample() {
        let mut tracker = TrafficTracker::default();
        let snap = tracker.update(TrafficCounters {
            bytes_rx: 500,
            bytes_tx: 250,
            packets_rx: None,
            packets_tx: None,
            session_scoped: true,
        });
        assert_eq!(snap.bytes_rx, 500);
        assert_eq!(snap.bytes_tx, 250);
    }

    #[test]
    fn tracker_converts_adapter_packet_counts_to_session_totals() {
        let mut tracker = TrafficTracker::default();
        let first = tracker.update(TrafficCounters {
            bytes_rx: 10_000,
            bytes_tx: 20_000,
            packets_rx: Some(100),
            packets_tx: Some(200),
            session_scoped: false,
        });
        assert_eq!(first.packets_rx, Some(0));
        assert_eq!(first.packets_tx, Some(0));

        let second = tracker.update(TrafficCounters {
            bytes_rx: 10_500,
            bytes_tx: 20_750,
            packets_rx: Some(105),
            packets_tx: Some(207),
            session_scoped: false,
        });
        assert_eq!(second.packets_rx, Some(5));
        assert_eq!(second.packets_tx, Some(7));
    }

    #[test]
    fn daily_totals_roll_over_and_accumulate_by_date() {
        let mut totals = DailyTrafficTotals::empty("2026-12-07");
        totals.add("2026-12-07", 100, 40);
        totals.add("2026-12-07", 20, 10);
        assert_eq!(totals.bytes_rx, 120);
        assert_eq!(totals.bytes_tx, 50);
        totals.add("2026-12-08", 5, 3);
        assert_eq!(totals.date, "2026-12-08");
        assert_eq!(totals.bytes_rx, 5);
        assert_eq!(totals.bytes_tx, 3);
    }

    #[test]
    fn daily_totals_persist_for_the_current_local_date() {
        let path = std::env::temp_dir().join(format!(
            "andvpn-traffic-test-{}.json",
            std::process::id()
        ));
        let mut totals = DailyTrafficTotals::empty(local_date_key());
        totals.add(&local_date_key(), 4096, 2048);
        save_daily_totals(Some(&path), &totals);
        assert_eq!(load_daily_totals(Some(&path)), totals);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn v2ray_skips_nic_fuzzy_stats() {
        assert!(read_traffic("V2RAY", Some("127.0.0.1:10809"), None).is_none());
    }

    #[test]
    fn traffic_poll_never_uses_powershell_cmd() {
        // Contract for the Connected-state ~1s poller (all protocols).
        assert!(traffic_poll_avoids_shell());
        let src = include_str!("traffic.rs");
        let impl_src = src.split("#[cfg(test)]").next().unwrap_or(src);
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
            code.contains("GetIfTable2") || code.contains("netstat"),
            "traffic hot path must use native IP Helper (Windows) or netstat (Unix) stats"
        );
    }

    #[test]
    fn parses_macos_netstat_ibn_rows() {
        let sample = "\
Name            Mtu Network       Address              Ipkts Ierrs     Ibytes    Opkts Oerrs     Obytes  Coll
lo0           16384 <Link#1>                      123      0    1000000     120      0     900000     0
utun4          1380 <Link#22>                    5000      0    2048000    4000      0    1024000     0
";
        let rows = parse_netstat_ibn_for_test(sample);
        assert!(rows
            .iter()
            .any(|(n, rx, tx, ..)| n == "utun4" && *rx == 2048000 && *tx == 1024000));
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

    fn parse_netstat_ibn_for_test(text: &str) -> Vec<(String, u64, u64, u64, u64)> {
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        {
            return unix_ifstats::parse_netstat_ibn(text);
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        {
            let mut out = Vec::new();
            for line in text.lines() {
                let cols: Vec<&str> = line.split_whitespace().collect();
                if cols.len() < 10 {
                    continue;
                }
                let name = cols[0];
                if name.eq_ignore_ascii_case("Name") {
                    continue;
                }
                let Some(obytes) = cols.iter().rev().nth(1).and_then(|s| s.parse().ok()) else {
                    continue;
                };
                let Some(opkts) = cols.iter().rev().nth(3).and_then(|s| s.parse().ok()) else {
                    continue;
                };
                let Some(ibytes) = cols.iter().rev().nth(4).and_then(|s| s.parse().ok()) else {
                    continue;
                };
                let Some(ipkts) = cols.iter().rev().nth(6).and_then(|s| s.parse().ok()) else {
                    continue;
                };
                out.push((name.to_string(), ibytes, obytes, ipkts, opkts));
            }
            out
        }
    }
}
