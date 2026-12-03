mod vpn;

use vpn::{
    ConnectRequest, ConnectResult, DemoServersResponse, ImportRequest, ImportResult,
    ProtocolsResponse, VpnManager, VpnStatusSnapshotDto,
};

#[tauri::command]
fn vpn_status(state: tauri::State<'_, VpnManager>) -> VpnStatusSnapshotDto {
    state.status()
}

#[tauri::command]
fn vpn_list_servers(state: tauri::State<'_, VpnManager>) -> DemoServersResponse {
    state.list_servers()
}

#[tauri::command]
fn vpn_protocols(state: tauri::State<'_, VpnManager>) -> ProtocolsResponse {
    state.protocols()
}

#[tauri::command]
fn vpn_import_config(state: tauri::State<'_, VpnManager>, request: ImportRequest) -> ImportResult {
    state.import_config(request)
}

#[tauri::command]
fn vpn_connect(state: tauri::State<'_, VpnManager>, request: ConnectRequest) -> ConnectResult {
    state.connect(request)
}

#[tauri::command]
fn vpn_disconnect(state: tauri::State<'_, VpnManager>) -> ConnectResult {
    state.disconnect()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(VpnManager::default())
        .invoke_handler(tauri::generate_handler![
            vpn_status,
            vpn_list_servers,
            vpn_protocols,
            vpn_import_config,
            vpn_connect,
            vpn_disconnect
        ])
        .run(tauri::generate_context!())
        .expect("error while running AndVPN desktop");
}
