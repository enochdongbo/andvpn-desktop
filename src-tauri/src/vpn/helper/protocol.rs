//! JSON line protocol between Desktop UI and AndVPN Helper.

use serde::{Deserialize, Serialize};

pub const DEFAULT_PORT: u16 = 17845;
pub const HELPER_DIR_NAME: &str = "AndVPN";
pub const TOKEN_FILE: &str = "helper.token";
pub const PORT_FILE: &str = "helper.port";
pub const PID_FILE: &str = "helper.pid";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum HelperRequest {
    Ping { token: String },
    /// Run exe+args elevated (already admin in helper) and wait for exit.
    Run {
        token: String,
        exe: String,
        args: String,
        #[serde(default)]
        cwd: Option<String>,
    },
    /// Start long-running process; return PID.
    Start {
        token: String,
        exe: String,
        args: String,
        #[serde(default)]
        cwd: Option<String>,
    },
    Kill {
        token: String,
        pid: u32,
    },
    Status { token: String },
    Shutdown { token: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HelperResponse {
    pub ok: bool,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub pid: Option<u32>,
    #[serde(default)]
    pub exit_code: Option<i32>,
    #[serde(default)]
    pub elevated: bool,
}

impl HelperResponse {
    pub fn ok_msg(msg: impl Into<String>) -> Self {
        Self {
            ok: true,
            message: msg.into(),
            pid: None,
            exit_code: Some(0),
            elevated: true,
        }
    }

    pub fn err(msg: impl Into<String>) -> Self {
        Self {
            ok: false,
            message: msg.into(),
            pid: None,
            exit_code: None,
            elevated: true,
        }
    }
}

pub fn helper_data_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|p| std::path::PathBuf::from(p).join(HELPER_DIR_NAME))
}
