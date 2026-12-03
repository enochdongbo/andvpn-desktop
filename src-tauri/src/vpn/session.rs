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
    #[error("Session API returned HTTP {status}: {body}")]
    Api { status: u16, body: String },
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
        let body = response.text()?;
        if !(200..300).contains(&status) {
            return Err(SessionError::Api { status, body });
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct StartBody {
            session_token: Option<String>,
            session_id: Option<String>,
        }
        let parsed: StartBody = serde_json::from_str(&body).map_err(|_| SessionError::MissingToken)?;
        parsed
            .session_token
            .or(parsed.session_id)
            .ok_or(SessionError::MissingToken)
    }

    pub fn heartbeat(&self, session_token: &str) -> Result<(), SessionError> {
        self.post_json(
            "/api/vpn/session/heartbeat",
            &json!({ "sessionToken": session_token }),
        )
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
        let body = response.text()?;
        if !(200..300).contains(&status) {
            return Err(SessionError::Api { status, body });
        }
        Ok(())
    }
}
