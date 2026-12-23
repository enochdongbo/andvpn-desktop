//! Session API client — mirrors Windows `SessionApiClient` /
//! mobile session start/heartbeat/end.

use super::models::{BASE_URL, USER_AGENT};
use serde::Deserialize;
use serde_json::json;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SessionError {
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("Session API returned HTTP {status}")]
    Api { status: u16 },
    #[error("Session response missing sessionToken/sessionId")]
    MissingToken,
}

pub struct SessionClient {
    http: reqwest::blocking::Client,
}

impl SessionClient {
    pub fn new() -> Result<Self, SessionError> {
        let http = reqwest::blocking::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(std::time::Duration::from_secs(10))
            .build()?;
        Ok(Self { http })
    }

    pub fn start(
        &self,
        device_id: &str,
        protocol: &str,
        device_token: Option<&str>,
    ) -> Result<String, SessionError> {
        let url = format!("{BASE_URL}/api/vpn/session/start");
        let mut req = self.http.post(&url).json(&json!({
            "deviceId": device_id,
            "protocol": protocol,
            "clientType": "andvpn-app"
        }));
        if let Some(token) = device_token {
            if !token.is_empty() {
                req = req.bearer_auth(token);
            }
        }
        let response = req.send()?;
        let status = response.status().as_u16();
        if !(200..300).contains(&status) {
            return Err(SessionError::Api { status });
        }
        let body = response.text()?;
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct StartBody {
            session_token: Option<String>,
            session_id: Option<String>,
        }
        let parsed: StartBody =
            serde_json::from_str(&body).map_err(|_| SessionError::MissingToken)?;
        parsed
            .session_token
            .or(parsed.session_id)
            .ok_or(SessionError::MissingToken)
    }

    /// `bytes` is (received, sent) since this connection started.
    pub fn heartbeat(
        &self,
        session_token: &str,
        bytes: Option<(u64, u64)>,
    ) -> Result<HeartbeatOutcome, SessionError> {
        let url = format!("{BASE_URL}/api/vpn/session/heartbeat");
        let response = self
            .http
            .post(&url)
            .json(&heartbeat_payload(session_token, bytes))
            .send()?;
        let status = response.status().as_u16();
        let body = response.text().unwrap_or_default();
        Ok(heartbeat_outcome(status, &body))
    }

    pub fn end(&self, session_token: &str, device_id: &str) -> Result<(), SessionError> {
        self.post_json(
            "/api/vpn/session/end",
            &json!({ "sessionToken": session_token, "deviceId": device_id }),
        )
    }

    fn post_json(&self, path: &str, payload: &serde_json::Value) -> Result<(), SessionError> {
        let url = format!("{BASE_URL}{path}");
        let response = self.http.post(&url).json(payload).send()?;
        let status = response.status().as_u16();
        if !(200..300).contains(&status) {
            return Err(SessionError::Api { status });
        }
        Ok(())
    }
}

/// What the site said about a heartbeat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeartbeatOutcome {
    Ok,
    /// The session closed because it went quiet (for example the computer
    /// slept). The tunnel may still be up, so open a new session.
    Restart,
    /// The site closed the session on purpose. Stop reporting it.
    Ended,
    /// Server or network trouble. Try again at the next beat.
    Retry,
}

fn heartbeat_payload(session_token: &str, bytes: Option<(u64, u64)>) -> serde_json::Value {
    match bytes {
        Some((received, sent)) => json!({
            "sessionToken": session_token,
            "bytesReceived": received,
            "bytesSent": sent
        }),
        None => json!({ "sessionToken": session_token }),
    }
}

fn heartbeat_outcome(status: u16, body: &str) -> HeartbeatOutcome {
    if (200..300).contains(&status) {
        return HeartbeatOutcome::Ok;
    }
    if status != 400 {
        return HeartbeatOutcome::Retry;
    }
    let restart = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| v.get("restart").and_then(|r| r.as_bool()));
    match restart {
        Some(true) => HeartbeatOutcome::Restart,
        Some(false) => HeartbeatOutcome::Ended,
        // Sites from before this field: keep the old behaviour.
        None => HeartbeatOutcome::Retry,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heartbeat_reports_data_when_known() {
        let p = heartbeat_payload("t", Some((786, 193)));
        assert_eq!(p["bytesReceived"], 786);
        assert_eq!(p["bytesSent"], 193);
        assert!(heartbeat_payload("t", None).get("bytesSent").is_none());
    }

    #[test]
    fn heartbeat_follows_the_sites_answer() {
        assert_eq!(heartbeat_outcome(200, "{}"), HeartbeatOutcome::Ok);
        assert_eq!(heartbeat_outcome(400, r#"{"restart":true}"#), HeartbeatOutcome::Restart);
        assert_eq!(heartbeat_outcome(400, r#"{"restart":false}"#), HeartbeatOutcome::Ended);
        assert_eq!(heartbeat_outcome(400, r#"{"error":"x"}"#), HeartbeatOutcome::Retry);
        assert_eq!(heartbeat_outcome(502, "<html>"), HeartbeatOutcome::Retry);
    }

    #[test]
    fn user_agent_carries_the_real_version() {
        assert!(USER_AGENT.starts_with(&format!("AndVPN-Desktop/{}", env!("CARGO_PKG_VERSION"))));
    }

    #[test]
    fn api_error_does_not_expose_response_body() {
        let err = SessionError::Api { status: 502 }.to_string();
        assert_eq!(err, "Session API returned HTTP 502");
        assert!(!err.contains("<html>"));
    }
}
