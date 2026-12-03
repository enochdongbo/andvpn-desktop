//! Portable engine resolution + optional first-connect download.
//!
//! Lookup order (Windows):
//! 1. Bundled resources (`$RESOURCE/engines/<name>/…`)
//! 2. App-data sidecars (`$APPDATA/…/engines/<name>/…`)
//! 3. System PATH / Program Files (fallback)
//!
//! When nothing is found, WireGuard / OpenVPN / Xray can be fetched into
//! app-data on first connect so users do not need a pre-installed client.
//! Size impact (approx., amd64): WireGuard MSI ~8–12 MB, OpenVPN ~5 MB,
//! Xray zip ~15–25 MB. Base NSIS stays lean — engines are not in the setup EXE.

use parking_lot::RwLock;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[cfg(windows)]
use crate::vpn::win_process::silent_command;
#[cfg(not(windows))]
use std::process::Command;

static ENGINES_ROOT: OnceLock<PathBuf> = OnceLock::new();
static RESOURCE_ENGINES: OnceLock<PathBuf> = OnceLock::new();
static INIT_NOTE: RwLock<Option<String>> = RwLock::new(None);

/// Pinned official WireGuard for Windows MSI (bump when refreshing).
const WIREGUARD_MSI_URL: &str =
    "https://download.wireguard.com/windows-client/wireguard-amd64-0.5.3.msi";
/// OpenVPN Community Windows installer (amd64).
const OPENVPN_URL: &str =
    "https://swupdate.openvpn.org/community/releases/OpenVPN-2.6.12-I001-amd64.msi";
/// Xray-core Windows amd64 zip (GitHub release).
const XRAY_ZIP_URL: &str =
    "https://github.com/XTLS/Xray-core/releases/download/v25.3.6/Xray-windows-64.zip";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineKind {
    WireGuard,
    OpenVpn,
    Xray,
}

impl EngineKind {
    fn dir_name(self) -> &'static str {
        match self {
            Self::WireGuard => "wireguard",
            Self::OpenVpn => "openvpn",
            Self::Xray => "xray",
        }
    }

    fn display(self) -> &'static str {
        match self {
            Self::WireGuard => "WireGuard",
            Self::OpenVpn => "OpenVPN",
            Self::Xray => "Xray",
        }
    }
}

/// Call once from Tauri setup with app data + resource dirs.
pub fn init(app_data_dir: PathBuf, resource_dir: Option<PathBuf>) {
    let engines = app_data_dir.join("engines");
    let _ = fs::create_dir_all(&engines);
    let _ = ENGINES_ROOT.set(engines);
    if let Some(res) = resource_dir {
        let _ = RESOURCE_ENGINES.set(res.join("engines"));
    }
}

fn app_engines_root() -> Option<PathBuf> {
    ENGINES_ROOT.get().cloned()
}

fn resource_engines_root() -> Option<PathBuf> {
    RESOURCE_ENGINES.get().cloned()
}

/// Last auto-install note for UI (cleared on read).
pub fn take_install_note() -> Option<String> {
    INIT_NOTE.write().take()
}

fn set_install_note(msg: impl Into<String>) {
    *INIT_NOTE.write() = Some(msg.into());
}

fn candidate_dirs(kind: EngineKind) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(res) = resource_engines_root() {
        dirs.push(res.join(kind.dir_name()));
    }
    if let Some(root) = app_engines_root() {
        dirs.push(root.join(kind.dir_name()));
        // Administrative MSI extract often nests under Program Files style paths.
        dirs.push(root.join(kind.dir_name()).join("extract"));
    }
    dirs
}

fn find_in_dirs(dirs: &[PathBuf], names: &[&str]) -> Option<PathBuf> {
    for dir in dirs {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        // Shallow walk one level (MSI extract layouts).
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    for name in names {
                        let candidate = path.join(name);
                        if candidate.is_file() {
                            return Some(candidate);
                        }
                    }
                }
            }
        }
    }
    None
}

/// Search PATH then Program Files (system fallback).
pub fn find_on_system(names: &[&str], program_dirs: &[&str]) -> Option<PathBuf> {
    if let Ok(path_env) = std::env::var("PATH") {
        for segment in path_env.split(';') {
            let dir = Path::new(segment.trim());
            for name in names {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    for root in [
        std::env::var_os("ProgramFiles").map(PathBuf::from),
        std::env::var_os("ProgramFiles(x86)").map(PathBuf::from),
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from),
    ]
    .into_iter()
    .flatten()
    {
        for dir in program_dirs {
            for name in names {
                let candidate = root.join(dir).join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

fn find_bundled_or_appdata(kind: EngineKind, names: &[&str]) -> Option<PathBuf> {
    find_in_dirs(&candidate_dirs(kind), names)
}

pub fn find_wireguard_exe() -> Option<PathBuf> {
    // Prefer AndVPN-owned copies. System Program Files is last resort only
    // (never required; never elevated directly — AndVPN Helper owns that).
    find_bundled_or_appdata(EngineKind::WireGuard, &["wireguard.exe"])
        .or_else(|| find_on_system(&["wireguard.exe"], &["AndVPN\\engines\\wireguard", "WireGuard"]))
}

pub fn find_wg_exe() -> Option<PathBuf> {
    // Prefer sibling of wireguard.exe.
    if let Some(wg) = find_wireguard_exe() {
        let sibling = wg.with_file_name("wg.exe");
        if sibling.is_file() {
            return Some(sibling);
        }
    }
    find_bundled_or_appdata(EngineKind::WireGuard, &["wg.exe"])
        .or_else(|| find_on_system(&["wg.exe"], &["AndVPN\\engines\\wireguard", "WireGuard"]))
}

pub fn find_openvpn_exe() -> Option<PathBuf> {
    find_bundled_or_appdata(EngineKind::OpenVpn, &["openvpn.exe"]).or_else(|| {
        find_on_system(
            &["openvpn.exe"],
            &["AndVPN\\engines\\openvpn", "OpenVPN\\bin", "OpenVPN"],
        )
    })
}

pub fn find_xray_exe() -> Option<PathBuf> {
    find_bundled_or_appdata(EngineKind::Xray, &["xray.exe", "v2ray.exe"]).or_else(|| {
        find_on_system(
            &["xray.exe", "v2ray.exe"],
            &[
                "AndVPN\\engines\\xray",
                "Xray",
                "v2ray",
                "Xray-core",
                "v2ray-core",
            ],
        )
    })
}

/// Resolve WireGuard, downloading into app-data when missing.
pub fn ensure_wireguard() -> Result<PathBuf, String> {
    if let Some(p) = find_wireguard_exe() {
        return Ok(p);
    }
    download_and_extract_msi(
        EngineKind::WireGuard,
        WIREGUARD_MSI_URL,
        &["wireguard.exe"],
    )?;
    find_wireguard_exe().ok_or_else(|| {
        "WireGuard engine was downloaded but wireguard.exe was not found under app data."
            .into()
    })
}

pub fn ensure_openvpn() -> Result<PathBuf, String> {
    if let Some(p) = find_openvpn_exe() {
        return Ok(p);
    }
    download_and_extract_msi(EngineKind::OpenVpn, OPENVPN_URL, &["openvpn.exe"])?;
    find_openvpn_exe().ok_or_else(|| {
        "OpenVPN engine was downloaded but openvpn.exe was not found under app data.".into()
    })
}

pub fn ensure_xray() -> Result<PathBuf, String> {
    if let Some(p) = find_xray_exe() {
        return Ok(p);
    }
    download_and_extract_zip(EngineKind::Xray, XRAY_ZIP_URL, &["xray.exe", "v2ray.exe"])?;
    find_xray_exe()
        .ok_or_else(|| "Xray engine was downloaded but xray.exe was not found under app data.".into())
}

fn download_file(url: &str, dest: &Path) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let client = reqwest::blocking::Client::builder()
        .user_agent(concat!("AndVPN-Desktop/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(std::time::Duration::from_secs(12))
        .timeout(std::time::Duration::from_secs(90))
        .build()
        .map_err(|e| e.to_string())?;
    let mut response = client
        .get(url)
        .send()
        .map_err(|e| format!("Download failed ({url}): {e}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "Download failed ({url}): HTTP {}",
            response.status()
        ));
    }
    let part = dest.with_extension("part");
    let mut file = fs::File::create(&part).map_err(|e| e.to_string())?;
    if let Err(e) = std::io::copy(&mut response, &mut file) {
        drop(file);
        let _ = fs::remove_file(&part);
        return Err(e.to_string());
    }
    drop(file);
    let _ = fs::remove_file(dest);
    fs::rename(&part, dest).map_err(|e| {
        let _ = fs::remove_file(&part);
        e.to_string()
    })?;
    Ok(())
}

fn download_and_extract_msi(
    kind: EngineKind,
    url: &str,
    must_contain: &[&str],
) -> Result<(), String> {
    let root = app_engines_root().ok_or_else(|| {
        "App data engines folder is not initialized — restart AndVPN and try again.".to_string()
    })?;
    let dest_dir = root.join(kind.dir_name());
    let extract_dir = dest_dir.join("extract");
    fs::create_dir_all(&extract_dir).map_err(|e| e.to_string())?;

    let msi = dest_dir.join(format!("{}.msi", kind.dir_name()));
    set_install_note("Downloading AndVPN network engine for first use…");
    download_file(url, &msi)?;

    set_install_note("Preparing AndVPN network engine…");
    // Administrative install extracts files without registering the product.
    #[cfg(windows)]
    let mut cmd = silent_command("msiexec");
    #[cfg(not(windows))]
    let mut cmd = Command::new("msiexec");
    cmd.args([
        "/a",
        &msi.display().to_string(),
        "/qn",
        &format!("TARGETDIR={}", extract_dir.display()),
    ]);
    let status = cmd
        .status()
        .map_err(|e| format!("Could not prepare AndVPN engine: {e}"))?;
    if !status.success() {
        return Err(format!(
            "Could not prepare AndVPN network engine. Drop {} into {} and retry.",
            must_contain.join(" / "),
            dest_dir.display()
        ));
    }

    if find_in_dirs(&[extract_dir.clone(), dest_dir.clone()], must_contain).is_none() {
        // Some MSIs nest deeply — walk a bit.
        if walk_find(&extract_dir, must_contain).is_none() {
            return Err(format!(
                "AndVPN engine extract finished but {} was not found. Drop the binary into {}.",
                must_contain.join(" / "),
                dest_dir.display()
            ));
        }
    }

    set_install_note("AndVPN network engine ready.");
    let _ = kind; // kept for dest path
    Ok(())
}

fn download_and_extract_zip(
    kind: EngineKind,
    url: &str,
    must_contain: &[&str],
) -> Result<(), String> {
    let root = app_engines_root().ok_or_else(|| {
        "App data engines folder is not initialized — restart AndVPN and try again.".to_string()
    })?;
    let dest_dir = root.join(kind.dir_name());
    fs::create_dir_all(&dest_dir).map_err(|e| e.to_string())?;
    let zip_path = dest_dir.join(format!("{}.zip", kind.dir_name()));

    set_install_note("Downloading AndVPN network engine for first use…");
    download_file(url, &zip_path)?;

    set_install_note("Preparing AndVPN network engine…");
    let dest_lit = ps_quote(&dest_dir.display().to_string());
    let zip_lit = ps_quote(&zip_path.display().to_string());
    let script = format!(
        "Expand-Archive -LiteralPath {zip_lit} -DestinationPath {dest_lit} -Force"
    );
    #[cfg(windows)]
    let mut cmd = silent_command("powershell");
    #[cfg(not(windows))]
    let mut cmd = Command::new("powershell");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-WindowStyle",
        "Hidden",
        "-Command",
        &script,
    ]);
    let output = cmd.output().map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(
            "Could not prepare AndVPN network engine. Check disk space and retry.".into(),
        );
    }

    if walk_find(&dest_dir, must_contain).is_none() {
        return Err(format!(
            "AndVPN engine extract finished but {} was not found under {}.",
            must_contain.join(" / "),
            dest_dir.display()
        ));
    }
    let _ = fs::remove_file(&zip_path);
    set_install_note("AndVPN network engine ready.");
    let _ = kind;
    Ok(())
}

fn walk_find(root: &Path, names: &[&str]) -> Option<PathBuf> {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if names.iter().any(|n| n.eq_ignore_ascii_case(name)) {
                    return Some(path);
                }
            }
        }
    }
    None
}

fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_dir_names() {
        assert_eq!(EngineKind::WireGuard.dir_name(), "wireguard");
        assert_eq!(EngineKind::Xray.dir_name(), "xray");
    }

    #[test]
    fn ps_quote_escapes() {
        assert_eq!(ps_quote(r"C:\a'b"), r"'C:\a''b'");
    }
}
