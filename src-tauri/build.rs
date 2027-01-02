fn main() {
    // The store build has no updater or process plugin to grant anything to.
    let mut attributes = tauri_build::Attributes::new();
    if std::env::var_os("CARGO_FEATURE_STORE").is_some() {
        attributes = attributes.capabilities_path_pattern("./capabilities/default.json");
    }
    tauri_build::try_build(attributes).expect("error while running tauri-build");
}
