//! Portable engine resolution + optional first-connect download.
//!
//! Lookup order (all platforms):
//! 1. Bundled resources (`$RESOURCE/engines/<name>/…`) — preferred; release CI
//!    ships OpenVPN + Xray + WireGuard tools inside the installer/DMG so users
//!    need no system VPN apps for Ready protocols
//! 2. App-data sidecars (`…/engines/<name>/…`) — first-connect download lands here
//! 3. System PATH / Program Files (fallback only)
//!
//! Users are never told to “install OpenVPN / WireGuard first” when AndVPN can
//! provide the engine. Size impact (approx.): OpenVPN ~2–6 MB, Xray ~15–25 MB,
//! WireGuard tools ~1–3 MB (per-OS ABI; no fat multi-arch packs).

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
#[cfg(windows)]
const WIREGUARD_MSI_URL: &str =
    "https://download.wireguard.com/windows-client/wireguard-amd64-0.5.3.msi";
/// OpenVPN Community Windows installer (amd64).
#[cfg(windows)]
const OPENVPN_URL: &str =
    "https://swupdate.openvpn.org/community/releases/OpenVPN-2.6.12-I001-amd64.msi";
/// Xray-core zip (GitHub release; OS/arch selected below).
#[cfg(windows)]
const XRAY_ZIP_URL: &str =
    "https://github.com/XTLS/Xray-core/releases/download/v25.3.6/Xray-windows-64.zip";

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
const XRAY_ZIP_URL: &str =
    "https://github.com/XTLS/Xray-core/releases/download/v25.3.6/Xray-macos-arm64-v8a.zip";
#[cfg(all(target_os = "macos", not(target_arch = "aarch64")))]
const XRAY_ZIP_URL: &str =
    "https://github.com/XTLS/Xray-core/releases/download/v25.3.6/Xray-macos-64.zip";
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
const XRAY_ZIP_URL: &str =
    "https://github.com/XTLS/Xray-core/releases/download/v25.3.6/Xray-linux-arm64-v8a.zip";
#[cfg(all(target_os = "linux", not(target_arch = "aarch64")))]
const XRAY_ZIP_URL: &str =
    "https://github.com/XTLS/Xray-core/releases/download/v25.3.6/Xray-linux-64.zip";

/// Relocatable OpenVPN sidecar published with AndVPN Desktop releases.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
const OPENVPN_SIDECAR_URL: &str = "https://github.com/enochdongbo/andvpn-desktop/releases/latest/download/engine-openvpn-macos-arm64.tar.gz";
#[cfg(all(target_os = "macos", not(target_arch = "aarch64")))]
const OPENVPN_SIDECAR_URL: &str = "https://github.com/enochdongbo/andvpn-desktop/releases/latest/download/engine-openvpn-macos-x64.tar.gz";
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
const OPENVPN_SIDECAR_URL: &str = "https://github.com/enochdongbo/andvpn-desktop/releases/latest/download/engine-openvpn-linux-arm64.tar.gz";
#[cfg(all(target_os = "linux", not(target_arch = "aarch64")))]
const OPENVPN_SIDECAR_URL: &str = "https://github.com/enochdongbo/andvpn-desktop/releases/latest/download/engine-openvpn-linux-x64.tar.gz";

/// Relocatable WireGuard tools (`wg` + `wg-quick`) sidecar published with releases.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
const WIREGUARD_SIDECAR_URL: &str = "https://github.com/enochdongbo/andvpn-desktop/releases/latest/download/engine-wireguard-macos-arm64.tar.gz";
#[cfg(all(target_os = "macos", not(target_arch = "aarch64")))]
const WIREGUARD_SIDECAR_URL: &str = "https://github.com/enochdongbo/andvpn-desktop/releases/latest/download/engine-wireguard-macos-x64.tar.gz";
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
const WIREGUARD_SIDECAR_URL: &str = "https://github.com/enochdongbo/andvpn-desktop/releases/latest/download/engine-wireguard-linux-arm64.tar.gz";
#[cfg(all(target_os = "linux", not(target_arch = "aarch64")))]
const WIREGUARD_SIDECAR_URL: &str = "https://github.com/enochdongbo/andvpn-desktop/releases/latest/download/engine-wireguard-linux-x64.tar.gz";
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineKind {
    WireGuard,
    OpenVpn,
    Xray,
    SoftEther,
}

impl EngineKind {
    fn dir_name(self) -> &'static str {
        match self {
            Self::WireGuard => "wireguard",
            Self::OpenVpn => "openvpn",
            Self::Xray => "xray",
            Self::SoftEther => "softether",
        }
    }

    fn display(self) -> &'static str {
        match self {
            Self::WireGuard => "WireGuard",
            Self::OpenVpn => "OpenVPN",
            Self::Xray => "Xray",
            Self::SoftEther => "SoftEther",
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

/// Parent of the engines folder (app data dir). Used for OpenVPN failure logs etc.
#[cfg_attr(windows, allow(dead_code))]
pub fn app_data_dir() -> Option<PathBuf> {
    ENGINES_ROOT.get().and_then(|p| p.parent().map(PathBuf::from))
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

/// Search PATH then common install roots (system fallback).
pub fn find_on_system(names: &[&str], program_dirs: &[&str]) -> Option<PathBuf> {
    let path_sep = if cfg!(windows) { ';' } else { ':' };
    if let Ok(path_env) = std::env::var("PATH") {
        for segment in path_env.split(path_sep) {
            let dir = Path::new(segment.trim());
            for name in names {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    #[cfg(windows)]
    {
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
    }

    #[cfg(not(windows))]
    {
        let _ = program_dirs;
        for prefix in [
            "/opt/homebrew/bin",
            "/opt/homebrew/sbin",
            "/usr/local/bin",
            "/usr/local/sbin",
            "/usr/sbin",
            "/usr/bin",
        ] {
            for name in names {
                let candidate = Path::new(prefix).join(name);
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
    #[cfg(windows)]
    {
        return find_bundled_or_appdata(EngineKind::WireGuard, &["wireguard.exe"]).or_else(|| {
            find_on_system(&["wireguard.exe"], &["AndVPN\\engines\\wireguard", "WireGuard"])
        });
    }
    #[cfg(not(windows))]
    {
        find_bundled_or_appdata(EngineKind::WireGuard, &["wg-quick", "wireguard"])
            .or_else(|| find_on_system(&["wg-quick", "wireguard"], &[]))
    }
}

/// macOS has no WireGuard of its own and ships bash 3, while wg-quick needs
/// bash 4 and `wireguard-go`. Both must sit beside wg-quick.
pub fn macos_wireguard_complete() -> bool {
    find_wireguard_exe().is_some_and(|exe| wireguard_companions_present(&exe))
}

fn wireguard_companions_present(wg_quick: &Path) -> bool {
    ["wg", "wireguard-go", "bash"]
        .iter()
        .all(|name| wg_quick.with_file_name(name).is_file())
}

/// `awg-quick` ships in the WireGuard engine folder and shares its `bash`.
/// Only AndVPN's own copy is used: its helpers must match each other.
pub fn find_awg_quick() -> Option<PathBuf> {
    find_bundled_or_appdata(EngineKind::WireGuard, &["awg-quick"])
        .filter(|exe| amneziawg_companions_present(exe))
}

pub fn macos_amneziawg_complete() -> bool {
    find_awg_quick().is_some_and(|exe| exe.with_file_name("bash").is_file())
}

fn amneziawg_companions_present(awg_quick: &Path) -> bool {
    ["awg", "amneziawg-go"]
        .iter()
        .all(|name| awg_quick.with_file_name(name).is_file())
}

/// AndVPN's own SoftEther helper (macOS and Linux).
#[cfg(not(windows))]
pub fn find_softether_helper() -> Option<PathBuf> {
    find_bundled_or_appdata(EngineKind::SoftEther, &["andvpn-softether"])
}

pub fn find_wg_exe() -> Option<PathBuf> {
    // Prefer sibling of wireguard.exe.
    if let Some(wg) = find_wireguard_exe() {
        #[cfg(windows)]
        {
            let sibling = wg.with_file_name("wg.exe");
            if sibling.is_file() {
                return Some(sibling);
            }
        }
        #[cfg(not(windows))]
        {
            let sibling = wg.with_file_name("wg");
            if sibling.is_file() {
                return Some(sibling);
            }
        }
    }
    #[cfg(windows)]
    {
        return find_bundled_or_appdata(EngineKind::WireGuard, &["wg.exe"])
            .or_else(|| find_on_system(&["wg.exe"], &["AndVPN\\engines\\wireguard", "WireGuard"]));
    }
    #[cfg(not(windows))]
    {
        find_bundled_or_appdata(EngineKind::WireGuard, &["wg"])
            .or_else(|| find_on_system(&["wg"], &[]))
    }
}

pub fn find_openvpn_exe() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        return find_bundled_or_appdata(EngineKind::OpenVpn, &["openvpn.exe"]).or_else(|| {
            find_on_system(
                &["openvpn.exe"],
                &["AndVPN\\engines\\openvpn", "OpenVPN\\bin", "OpenVPN"],
            )
        });
    }
    #[cfg(not(windows))]
    {
        find_bundled_or_appdata(EngineKind::OpenVpn, &["openvpn"])
            .or_else(|| find_on_system(&["openvpn"], &[]))
    }
}

pub fn find_xray_exe() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        return find_bundled_or_appdata(EngineKind::Xray, &["xray.exe", "v2ray.exe"]).or_else(|| {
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
        });
    }
    #[cfg(not(windows))]
    {
        find_bundled_or_appdata(EngineKind::Xray, &["xray", "v2ray"])
            .or_else(|| find_on_system(&["xray", "v2ray"], &[]))
    }
}

/// Resolve WireGuard, downloading into app-data when missing.
pub fn ensure_wireguard() -> Result<PathBuf, String> {
    if let Some(p) = find_wireguard_exe() {
        return Ok(p);
    }
    #[cfg(windows)]
    {
        download_and_extract_msi(
            EngineKind::WireGuard,
            WIREGUARD_MSI_URL,
            &["wireguard.exe"],
        )?;
        return find_wireguard_exe().ok_or_else(|| {
            "WireGuard engine was downloaded but wireguard.exe was not found under app data."
                .into()
        });
    }
    #[cfg(not(windows))]
    {
        download_and_extract_tar_gz_unix(
            EngineKind::WireGuard,
            WIREGUARD_SIDECAR_URL,
            &["wg-quick", "wg", "wireguard"],
        )?;
        find_wireguard_exe().ok_or_else(|| {
            "WireGuard engine was downloaded but wg-quick was not found under app data. \
             Place `wg-quick` (and `wg`) under AndVPN’s engines/wireguard folder, or prefer \
             V2Ray / OpenVPN when your profile includes them."
                .into()
        })
    }
}

pub fn ensure_openvpn() -> Result<PathBuf, String> {
    if let Some(p) = find_openvpn_exe() {
        return Ok(p);
    }
    #[cfg(windows)]
    {
        download_and_extract_msi(EngineKind::OpenVpn, OPENVPN_URL, &["openvpn.exe"])?;
        return find_openvpn_exe().ok_or_else(|| {
            "OpenVPN engine was downloaded but openvpn.exe was not found under app data.".into()
        });
    }
    #[cfg(not(windows))]
    {
        download_and_extract_tar_gz_unix(EngineKind::OpenVpn, OPENVPN_SIDECAR_URL, &["openvpn"])?;
        find_openvpn_exe().ok_or_else(|| {
            "OpenVPN engine was downloaded but openvpn was not found under app data. \
             Prefer V2Ray if your profile includes it, or place an `openvpn` binary under \
             AndVPN’s engines/openvpn folder."
                .into()
        })
    }
}

pub fn ensure_xray() -> Result<PathBuf, String> {
    if let Some(p) = find_xray_exe() {
        return Ok(p);
    }
    #[cfg(windows)]
    {
        download_and_extract_zip(EngineKind::Xray, XRAY_ZIP_URL, &["xray.exe", "v2ray.exe"])?;
        return find_xray_exe().ok_or_else(|| {
            "Xray engine was downloaded but xray.exe was not found under app data.".into()
        });
    }
    #[cfg(not(windows))]
    {
        download_and_extract_zip_unix(EngineKind::Xray, XRAY_ZIP_URL, &["xray", "v2ray"])?;
        find_xray_exe()
            .ok_or_else(|| "Xray engine was downloaded but xray was not found under app data.".into())
    }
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

#[cfg(windows)]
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
    let mut cmd = silent_command("msiexec");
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

#[cfg(windows)]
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
    let mut cmd = silent_command("powershell");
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

#[cfg(not(windows))]
fn download_and_extract_zip_unix(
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
    extract_archive_unix(&zip_path, &dest_dir)?;

    chmod_found_bins(&dest_dir, must_contain)?;
    let _ = fs::remove_file(&zip_path);
    set_install_note("AndVPN network engine ready.");
    let _ = kind;
    Ok(())
}

#[cfg(not(windows))]
fn download_and_extract_tar_gz_unix(
    kind: EngineKind,
    url: &str,
    must_contain: &[&str],
) -> Result<(), String> {
    let root = app_engines_root().ok_or_else(|| {
        "App data engines folder is not initialized — restart AndVPN and try again.".to_string()
    })?;
    let dest_dir = root.join(kind.dir_name());
    fs::create_dir_all(&dest_dir).map_err(|e| e.to_string())?;
    let archive = dest_dir.join(format!("{}.tar.gz", kind.dir_name()));

    let label = kind.display();
    set_install_note(format!("Downloading AndVPN {label} engine for first use…"));
    download_file(url, &archive).map_err(|e| {
        format!(
            "{e} AndVPN could not fetch its {label} engine. Prefer another Ready protocol \
             if available, or place the binary under {}.",
            dest_dir.display()
        )
    })?;

    set_install_note(format!("Preparing AndVPN {label} engine…"));
    extract_archive_unix(&archive, &dest_dir)?;
    chmod_found_bins(&dest_dir, must_contain)?;
    // wg-quick is a shell script — mark every must_contain name executable when present.
    for name in must_contain {
        if let Some(bin) = walk_find(&dest_dir, &[name]) {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if let Ok(meta) = fs::metadata(&bin) {
                    let mut perms = meta.permissions();
                    perms.set_mode(perms.mode() | 0o755);
                    let _ = fs::set_permissions(&bin, perms);
                }
            }
        }
    }
    let _ = fs::remove_file(&archive);
    set_install_note(format!("AndVPN {label} engine ready."));
    let _ = kind;
    Ok(())
}

#[cfg(not(windows))]
fn extract_archive_unix(archive: &Path, dest_dir: &Path) -> Result<(), String> {
    let status = Command::new("bsdtar")
        .args([
            "-xf",
            &archive.display().to_string(),
            "-C",
            &dest_dir.display().to_string(),
        ])
        .status()
        .or_else(|_| {
            Command::new("tar")
                .args([
                    "-xzf",
                    &archive.display().to_string(),
                    "-C",
                    &dest_dir.display().to_string(),
                ])
                .status()
        })
        .or_else(|_| {
            // Zip fallback (Xray path historically used unzip).
            Command::new("unzip")
                .args([
                    "-o",
                    &archive.display().to_string(),
                    "-d",
                    &dest_dir.display().to_string(),
                ])
                .status()
        })
        .map_err(|e| format!("Could not extract engine archive (need bsdtar/tar/unzip): {e}"))?;
    if !status.success() {
        return Err(
            "Could not prepare AndVPN network engine. Check disk space and retry.".into(),
        );
    }
    Ok(())
}

#[cfg(not(windows))]
fn chmod_found_bins(dest_dir: &Path, must_contain: &[&str]) -> Result<(), String> {
    if let Some(bin) = walk_find(dest_dir, must_contain) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&bin)
                .map_err(|e| e.to_string())?
                .permissions();
            perms.set_mode(perms.mode() | 0o755);
            let _ = fs::set_permissions(&bin, perms);
            // Also mark sibling libs executable-bit free but readable.
            if let Some(parent) = bin.parent() {
                let lib = parent.join("lib");
                if lib.is_dir() {
                    if let Ok(entries) = fs::read_dir(&lib) {
                        for entry in entries.flatten() {
                            let path = entry.path();
                            if path.is_file() {
                                if let Ok(meta) = fs::metadata(&path) {
                                    let mut p = meta.permissions();
                                    p.set_mode(p.mode() | 0o755);
                                    let _ = fs::set_permissions(&path, p);
                                }
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    } else {
        Err(format!(
            "AndVPN engine extract finished but {} was not found under {}.",
            must_contain.join(" / "),
            dest_dir.display()
        ))
    }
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

#[cfg(windows)]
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
    #[cfg(windows)]
    fn ps_quote_escapes() {
        assert_eq!(ps_quote(r"C:\a'b"), r"'C:\a''b'");
    }
}
