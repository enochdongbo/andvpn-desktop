//! Installs a chosen release, newer or older, so someone can go back if a new
//! version does not work. The download is checked against the app's signing key,
//! exactly as a normal update is.

use tauri::AppHandle;
use tauri_plugin_updater::UpdaterExt;

const DOWNLOADS: &str = "https://github.com/enochdongbo/andvpn-desktop/releases/download";

/// The update feed of one release. Only plain `1.2.3` versions are accepted, so
/// nothing from the page can point the updater somewhere else.
fn feed_url(version: &str) -> Result<String, String> {
    let parts: Vec<&str> = version.split('.').collect();
    let plain = parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.len() < 6 && p.bytes().all(|b| b.is_ascii_digit()));
    if !plain {
        return Err(format!("Not a release version: {version}"));
    }
    Ok(format!("{DOWNLOADS}/v{version}/latest.json"))
}

#[tauri::command]
pub async fn install_release(app: AppHandle, version: String) -> Result<(), String> {
    let url = feed_url(&version)?
        .parse()
        .map_err(|e| format!("Bad release address: {e}"))?;
    let release = app
        .updater_builder()
        .endpoints(vec![url])
        .map_err(|e| e.to_string())?
        // Any version that is not the one running, older ones included.
        .version_comparator(|current, release| release.version != current)
        .build()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())?
        .ok_or("That version is already installed.")?;
    release
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::feed_url;

    #[test]
    fn only_plain_versions_make_a_feed_address() {
        assert_eq!(
            feed_url("0.1.39").unwrap(),
            "https://github.com/enochdongbo/andvpn-desktop/releases/download/v0.1.39/latest.json"
        );
        for bad in ["", "1.2", "1.2.3-rc.1", "../../x", "1.2.3/..", "v1.2.3"] {
            assert!(feed_url(bad).is_err(), "{bad}");
        }
    }
}
