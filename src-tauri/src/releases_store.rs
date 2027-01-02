//! The Mac App Store installs updates itself.

#[tauri::command]
pub async fn install_release(_version: String) -> Result<(), String> {
    Err("Updates come from the Mac App Store.".into())
}
