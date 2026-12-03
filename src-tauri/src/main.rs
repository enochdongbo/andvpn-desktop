// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Elevated / sidecard AndVPN Helper (no UI, no single-instance) — MUST be
    // before any Tauri builder or window. Detects `--andvpn-helper` or an
    // executable named `andvpn-helper.exe`.
    if andvpn_desktop_lib::try_run_as_helper() {
        return;
    }
    andvpn_desktop_lib::run()
}
