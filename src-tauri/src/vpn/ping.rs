//! Real latency probes for profile / node rows.
//!
//! TCP: handshake time to `host:port` (node reachability).
//! HTTP: GET timing to a public URL (traffic-flow check).
//! Failures return `ok: false` — never invent a successful latency.

use serde::{Deserialize, Serialize};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PingRequest {
    /// `tcp` (default) or `http`.
    #[serde(default = "default_method")]
    pub method: String,
    /// Host or URL. For TCP: hostname. For HTTP: full URL or host (https assumed).
    pub target: String,
    /// TCP port (ignored for HTTP).
    #[serde(default)]
    pub port: Option<u16>,
    /// Probe deadline in milliseconds (clamped 500..=15_000).
    #[serde(default = "default_timeout_ms")]
    pub timeout_ms: u64,
}

fn default_method() -> String {
    "tcp".into()
}

fn default_timeout_ms() -> u64 {
    3_000
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PingResult {
    pub ok: bool,
    pub latency_ms: Option<u64>,
    pub message: String,
}

fn clamp_timeout(ms: u64) -> u64 {
    ms.clamp(500, 15_000)
}

fn is_loopback_host(host: &str) -> bool {
    let h = host.trim().trim_matches(|c| c == '[' || c == ']').to_ascii_lowercase();
    h == "localhost" || h == "127.0.0.1" || h == "::1" || h.starts_with("127.")
}

/// Measure TCP connect time to `host:port`.
pub fn tcp_ping(host: &str, port: u16, timeout_ms: u64) -> PingResult {
    let host = host.trim();
    if host.is_empty() {
        return PingResult {
            ok: false,
            latency_ms: None,
            message: "Missing host.".into(),
        };
    }
    if is_loopback_host(host) {
        return PingResult {
            ok: false,
            latency_ms: None,
            message: "Loopback targets are not probed.".into(),
        };
    }
    let timeout = Duration::from_millis(clamp_timeout(timeout_ms));
    let Ok(addrs) = (host, port).to_socket_addrs() else {
        return PingResult {
            ok: false,
            latency_ms: None,
            message: format!("Could not resolve {host}."),
        };
    };
    let deadline = Instant::now() + timeout;
    let mut last_err = "Unreachable.".to_string();
    for addr in addrs {
        let remain = deadline.saturating_duration_since(Instant::now());
        if remain.is_zero() {
            break;
        }
        let start = Instant::now();
        match TcpStream::connect_timeout(&addr, remain) {
            Ok(_) => {
                let ms = start.elapsed().as_millis() as u64;
                return PingResult {
                    ok: true,
                    latency_ms: Some(ms),
                    message: format!("{ms}ms"),
                };
            }
            Err(e) => last_err = e.to_string(),
        }
    }
    PingResult {
        ok: false,
        latency_ms: None,
        message: last_err,
    }
}

/// Measure HTTP GET round-trip (status success required).
pub fn http_ping(target: &str, timeout_ms: u64) -> PingResult {
    let raw = target.trim();
    if raw.is_empty() {
        return PingResult {
            ok: false,
            latency_ms: None,
            message: "Missing URL.".into(),
        };
    }
    let url = if raw.starts_with("http://") || raw.starts_with("https://") {
        raw.to_string()
    } else {
        format!("https://{raw}")
    };
    let client = match reqwest::blocking::Client::builder()
        .timeout(Duration::from_millis(clamp_timeout(timeout_ms)))
        .redirect(reqwest::redirect::Policy::limited(3))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            return PingResult {
                ok: false,
                latency_ms: None,
                message: e.to_string(),
            };
        }
    };
    let start = Instant::now();
    match client.get(&url).send() {
        Ok(resp) if resp.status().is_success() || resp.status().is_redirection() => {
            let ms = start.elapsed().as_millis() as u64;
            PingResult {
                ok: true,
                latency_ms: Some(ms),
                message: format!("{ms}ms"),
            }
        }
        Ok(resp) => PingResult {
            ok: false,
            latency_ms: None,
            message: format!("HTTP {}", resp.status()),
        },
        Err(e) => PingResult {
            ok: false,
            latency_ms: None,
            message: e.to_string(),
        },
    }
}

pub fn run_ping(req: &PingRequest) -> PingResult {
    let method = req.method.trim().to_ascii_lowercase();
    match method.as_str() {
        "http" | "connection" => http_ping(&req.target, req.timeout_ms),
        _ => {
            let port = req.port.unwrap_or(443);
            tcp_ping(&req.target, port, req.timeout_ms)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_and_loopback() {
        assert!(!tcp_ping("", 443, 1000).ok);
        assert!(!tcp_ping("127.0.0.1", 443, 1000).ok);
        assert!(!http_ping("", 1000).ok);
    }

    #[test]
    fn run_ping_defaults_to_tcp() {
        let r = run_ping(&PingRequest {
            method: "tcp".into(),
            target: "127.0.0.1".into(),
            port: Some(1),
            timeout_ms: 500,
        });
        assert!(!r.ok);
        assert!(r.latency_ms.is_none());
    }
}
