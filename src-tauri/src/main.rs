// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Elevated AndVPN Helper daemon (no UI) — must run before Tauri.
    if andvpn_desktop_lib::try_run_as_helper() {
        return;
    }
    andvpn_desktop_lib::run()
}
