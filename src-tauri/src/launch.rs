//! Launch-argument handling: double-clicking a `.andvpn` file (first launch or
//! a second launch forwarded by the single-instance plugin).

use crate::vpn::OpenFilePayload;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

static PENDING_OPEN_FILES: OnceLock<Mutex<Vec<OpenFilePayload>>> = OnceLock::new();

/// Import files are small JSON / conf blobs; refuse anything absurd.
const MAX_IMPORT_BYTES: u64 = 2 * 1024 * 1024;

const IMPORT_EXTENSIONS: &[&str] = &["andvpn", "conf", "ovpn", "json", "txt"];

/// First CLI argument (after argv[0]) that looks like an importable file.
pub fn launch_file_arg(argv: &[String]) -> Option<String> {
    for argument in argv.iter().skip(1) {
        if let Some(path) = normalize_import_path(argument) {
            if is_supported_import_path(&path) {
                return Some(path);
            }
        }
    }
    None
}

pub fn normalize_import_path(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.starts_with('-') {
        return None;
    }

    if let Ok(url) = url::Url::parse(trimmed) {
        if url.scheme() == "file" {
            return url.to_file_path().ok().and_then(|path| path.to_str().map(str::to_owned));
        }
    }

    Some(trimmed.to_owned())
}

pub fn is_supported_import_path(path: &str) -> bool {
    Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| IMPORT_EXTENSIONS.iter().any(|x| x.eq_ignore_ascii_case(e)))
        .unwrap_or(false)
}

pub fn queue_open_file(payload: OpenFilePayload) {
    let queue = PENDING_OPEN_FILES.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(mut pending) = queue.lock() {
        pending.push(payload);
    }
}

pub fn take_pending_open_file() -> Option<OpenFilePayload> {
    let queue = PENDING_OPEN_FILES.get_or_init(|| Mutex::new(Vec::new()));
    queue.lock().ok()?.pop()
}

pub fn read_import_file(path: &str) -> Result<OpenFilePayload, String> {
    let p = Path::new(path);
    let meta = std::fs::metadata(p).map_err(|e| format!("Cannot open {path}: {e}"))?;
    if !meta.is_file() {
        return Err(format!("{path} is not a file."));
    }
    if meta.len() > MAX_IMPORT_BYTES {
        return Err("Config file is too large.".into());
    }
    let raw = std::fs::read_to_string(p).map_err(|e| format!("Cannot read {path}: {e}"))?;
    let name = p
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("import.andvpn")
        .to_string();
    Ok(OpenFilePayload { name, raw })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn picks_andvpn_file_and_skips_exe_and_flags() {
        let a = args(&["C:\\AndVPN.exe", "--flag", "D:\\x\\My Profile.ANDVPN"]);
        assert_eq!(launch_file_arg(&a).as_deref(), Some("D:\\x\\My Profile.ANDVPN"));
    }

    #[test]
    fn ignores_launch_without_file() {
        assert_eq!(launch_file_arg(&args(&["AndVPN.exe"])), None);
        assert_eq!(launch_file_arg(&args(&["AndVPN.exe", "notes.pdf"])), None);
        // argv[0] is never treated as a file even if it has a matching extension.
        assert_eq!(launch_file_arg(&args(&["profile.andvpn"])), None);
    }

    #[test]
    fn accepts_supported_file_urls() {
        let a = args(&[
            "AndVPN",
            "file:///Users/ekd/Downloads/VPN.ovpn",
            "file:///Users/ekd/Downloads/profile.pdf",
        ]);
        assert_eq!(launch_file_arg(&a).as_deref(), Some("/Users/ekd/Downloads/VPN.ovpn"));
    }

    #[test]
    fn accepts_every_supported_extension() {
        for extension in ["andvpn", "conf", "ovpn", "json", "txt"] {
            let path = format!("/tmp/profile.{extension}");
            assert_eq!(launch_file_arg(&args(&["AndVPN", &path])).as_deref(), Some(path.as_str()));
        }
    }

    #[test]
    fn reads_file_and_rejects_missing() {
        let mut p = std::env::temp_dir();
        p.push(format!("andvpn-launch-{}.andvpn", std::process::id()));
        std::fs::write(&p, "{\"version\":1}").unwrap();
        let payload = read_import_file(p.to_str().unwrap()).unwrap();
        assert_eq!(payload.raw, "{\"version\":1}");
        assert!(payload.name.ends_with(".andvpn"));
        let _ = std::fs::remove_file(&p);
        assert!(read_import_file(p.to_str().unwrap()).is_err());
    }
}
