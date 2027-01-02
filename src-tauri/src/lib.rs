mod install_allow;
#[cfg(feature = "selftest")]
mod selftest;
mod launch;
#[cfg_attr(feature = "store", path = "releases_store.rs")]
mod releases;
mod tray;
mod vpn;

use tauri::webview::{PermissionKind, PermissionResponse};
use tauri::{AppHandle, Emitter, Manager, RunEvent};
use install_allow::InstallPermissionStatus;
use vpn::ping::{run_ping, PingRequest, PingResult};
use vpn::{
    helper_status, AndVpnConfig, ConnectRequest, ConnectResult, DemoServersResponse, ImportRequest,
    ImportResult, OpenFilePayload, ProfilesResult, ProfilesState, ProtocolsResponse,
    RenameProfileRequest, VpnManager, VpnStatusSnapshotDto,
};

/// Entry point for the Mac App Store build, called by `apple/App/main.swift`.
#[cfg(feature = "store")]
#[no_mangle]
pub extern "C" fn andvpn_run() {
    run();
}

/// Re-export so `main` can start the elevated helper before the UI.
pub use vpn::helper::try_run_as_helper;

/// Event the UI listens to for files opened via a (second) launch.
const OPEN_FILE_EVENT: &str = "andvpn://open-file";
const OPEN_FILE_ERROR_EVENT: &str = "andvpn://open-file-error";

#[tauri::command]
async fn vpn_status(state: tauri::State<'_, VpnManager>) -> Result<VpnStatusSnapshotDto, String> {
    Ok(state.status())
}

#[tauri::command]
async fn vpn_usage(
    state: tauri::State<'_, VpnManager>,
    profile_id: String,
) -> Result<vpn::ProfileUsage, String> {
    Ok(state.usage(&profile_id))
}

#[tauri::command]
async fn vpn_list_servers(
    state: tauri::State<'_, VpnManager>,
) -> Result<DemoServersResponse, String> {
    let mgr = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || mgr.list_servers())
        .await
        .map_err(|e| format!("server list task failed: {e}"))
}

#[tauri::command]
async fn vpn_protocols(state: tauri::State<'_, VpnManager>) -> Result<ProtocolsResponse, String> {
    Ok(state.protocols())
}

#[tauri::command]
async fn vpn_import_config(
    state: tauri::State<'_, VpnManager>,
    request: ImportRequest,
) -> Result<ImportResult, String> {
    let mgr = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || mgr.import_config(request))
        .await
        .map_err(|e| format!("import task failed: {e}"))
}

#[tauri::command]
async fn vpn_connect(
    state: tauri::State<'_, VpnManager>,
    request: ConnectRequest,
) -> Result<ConnectResult, String> {
    let mgr = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || mgr.connect(request))
        .await
        .map_err(|e| format!("connect task failed: {e}"))
}

#[tauri::command]
async fn vpn_disconnect(state: tauri::State<'_, VpnManager>) -> Result<ConnectResult, String> {
    let mgr = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || mgr.disconnect())
        .await
        .map_err(|e| format!("disconnect task failed: {e}"))
}

#[tauri::command]
async fn vpn_profiles(state: tauri::State<'_, VpnManager>) -> Result<ProfilesState, String> {
    Ok(state.profiles())
}

#[tauri::command]
async fn vpn_profile_add(
    state: tauri::State<'_, VpnManager>,
    config: AndVpnConfig,
) -> Result<ProfilesResult, String> {
    let mgr = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || mgr.add_profile(config))
        .await
        .map_err(|e| format!("profile add task failed: {e}"))
}

#[tauri::command]
async fn vpn_profile_select(
    state: tauri::State<'_, VpnManager>,
    id: String,
) -> Result<ProfilesResult, String> {
    let mgr = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || mgr.select_profile(&id))
        .await
        .map_err(|e| format!("profile select task failed: {e}"))
}

#[tauri::command]
async fn vpn_profile_remove(
    state: tauri::State<'_, VpnManager>,
    id: String,
) -> Result<ProfilesResult, String> {
    let mgr = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || mgr.remove_profile(&id))
        .await
        .map_err(|e| format!("profile remove task failed: {e}"))
}

#[tauri::command]
async fn vpn_profile_rename(
    state: tauri::State<'_, VpnManager>,
    request: RenameProfileRequest,
) -> Result<ProfilesResult, String> {
    let mgr = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || mgr.rename_profile(&request.id, &request.name))
        .await
        .map_err(|e| format!("profile rename task failed: {e}"))
}

/// Real TCP/HTTP latency probe — failures stay failures (no fake success).
#[tauri::command]
async fn vpn_ping(request: PingRequest) -> Result<PingResult, String> {
    tauri::async_runtime::spawn_blocking(move || run_ping(&request))
        .await
        .map_err(|e| format!("ping task failed: {e}"))
}

/// File this process was launched with (e.g. double-clicked `.andvpn`), if any.
#[tauri::command]
async fn vpn_launch_file() -> Result<Option<OpenFilePayload>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        if let Some(payload) = launch::take_pending_open_file() {
            return Ok(Some(payload));
        }
        let argv: Vec<String> = std::env::args().collect();
        let Some(path) = launch::launch_file_arg(&argv) else {
            return Ok(None);
        };
        launch::read_import_file(&path).map(Some)
    })
    .await
    .map_err(|e| format!("launch file task failed: {e}"))?
}

#[tauri::command]
async fn vpn_read_import_path(path: String) -> Result<OpenFilePayload, String> {
    tauri::async_runtime::spawn_blocking(move || launch::read_import_file(&path))
        .await
        .map_err(|e| format!("import file task failed: {e}"))?
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct HelperStatusDto {
    status: String,
    label: String,
}

fn current_helper_status_dto() -> HelperStatusDto {
    let s = helper_status();
    HelperStatusDto {
        status: s.as_str().into(),
        label: s.label_en().into(),
    }
}

#[tauri::command]
async fn vpn_helper_status() -> Result<HelperStatusDto, String> {
    tauri::async_runtime::spawn_blocking(current_helper_status_dto)
        .await
        .map_err(|e| format!("helper status task failed: {e}"))
}

#[tauri::command]
async fn vpn_helper_install() -> Result<HelperStatusDto, String> {
    tauri::async_runtime::spawn_blocking(|| {
        #[cfg(windows)]
        {
            vpn::helper::ensure_helper().map_err(|e| vpn::helper::sanitize_user_error(&e))?;
        }
        Ok(current_helper_status_dto())
    })
    .await
    .map_err(|e| format!("helper install task failed: {e}"))?
}

/// Background quarantine / MOTW clear + status for the first-run Continue anyway sheet.
#[tauri::command]
async fn install_permission_prepare() -> Result<InstallPermissionStatus, String> {
    tauri::async_runtime::spawn_blocking(install_allow::apply_background_allow)
        .await
        .map_err(|e| format!("install permission task failed: {e}"))
}

#[tauri::command]
async fn install_permission_status() -> Result<InstallPermissionStatus, String> {
    tauri::async_runtime::spawn_blocking(install_allow::permission_status)
        .await
        .map_err(|e| format!("install permission status failed: {e}"))
}

/// Bring the one-and-only main window to the front.
fn focus_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

fn shutdown_tunnels(app: &AppHandle) {
    if let Some(mgr) = app.try_state::<VpnManager>() {
        mgr.shutdown_cleanup();
    } else {
        vpn::cleanup_owned_orphans();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Defense in depth: helper must never reach here (main calls try_run_as_helper
    // first). If it does, refuse to open a WebView — exit instead of thrashing
    // single-instance focus loops.
    #[cfg(windows)]
    {
        if vpn::helper::elevate::is_helper_process() {
            eprintln!("AndVPN Helper refused GUI path; use try_run_as_helper before run().");
            std::process::exit(2);
        }
    }

    let builder = tauri::Builder::default();
    // MUST be registered first: a second GUI launch forwards its argv here and
    // exits before any window is created. Helper argv must never focus/flash.
    // macOS already keeps one copy of a Mac App Store app.
    #[cfg(feature = "direct")]
    let builder = builder
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            #[cfg(windows)]
            {
                if argv.iter().any(|a| {
                    let t = a.trim();
                    t == vpn::helper::elevate::HELPER_ARG
                        || t.eq_ignore_ascii_case("/andvpn-helper")
                }) {
                    // Stale/misrouted helper launch — do not flash the main window.
                    return;
                }
            }
            focus_main_window(app);
            if let Some(path) = launch::launch_file_arg(&argv) {
                match launch::read_import_file(&path) {
                    Ok(payload) => {
                        let _ = app.emit(OPEN_FILE_EVENT, payload);
                    }
                    Err(err) => {
                        let _ = app.emit(OPEN_FILE_ERROR_EVENT, err);
                    }
                }
            }
        }))
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build());

    builder
        // Auto-grant camera so WebView2 never shows "http://tauri.localhost wants to
        // Use your cameras". AndVPN shows its own branded QR consent UI instead.
        .on_permission_request(|_webview, kind| match kind {
            PermissionKind::Camera => PermissionResponse::Allow,
            _ => PermissionResponse::Default,
        })
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("app data dir unavailable: {e}"))?;
            let resource = app.path().resource_dir().ok();
            // The store build downloads and starts no engines.
            if cfg!(not(feature = "store")) {
                vpn::engines::init(dir.clone(), resource);
            }
            std::thread::spawn(vpn::recover_stale_v2ray_proxy);
            // Interim unsigned path: clear quarantine/MOTW in the background on launch.
            std::thread::spawn(|| {
                let _ = install_allow::apply_background_allow();
            });
            app.manage(VpnManager::with_store(dir.join("profiles.json")));
            #[cfg(feature = "selftest")]
            selftest::start(app.handle());
            if let Err(err) = tray::setup_tray(app.handle()) {
                eprintln!("AndVPN tray/menu-bar status item unavailable: {err}");
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            vpn_status,
            vpn_usage,
            tray::set_tray_labels,
            vpn_list_servers,
            vpn_protocols,
            vpn_import_config,
            vpn_connect,
            vpn_disconnect,
            vpn_profiles,
            vpn_profile_add,
            vpn_profile_select,
            vpn_profile_remove,
            vpn_profile_rename,
            vpn_ping,
            vpn_launch_file,
            vpn_read_import_path,
            vpn_helper_status,
            vpn_helper_install,
            install_permission_prepare,
            install_permission_status,
            releases::install_release
        ])
        .build(tauri::generate_context!())
        .expect("error while building AndVPN desktop")
        .run(|app, event| match event {
            #[cfg(target_os = "macos")]
            RunEvent::Opened { urls } => {
                for url in urls {
                    if let Ok(path) = url.to_file_path() {
                        if let Some(path) = launch::normalize_import_path(path.to_string_lossy().as_ref()) {
                            if launch::is_supported_import_path(&path) {
                                match launch::read_import_file(&path) {
                                    Ok(payload) => {
                                        launch::queue_open_file(payload.clone());
                                        focus_main_window(app);
                                        let _ = app.emit(OPEN_FILE_EVENT, payload);
                                    }
                                    Err(err) => {
                                        focus_main_window(app);
                                        let _ = app.emit(OPEN_FILE_ERROR_EVENT, err);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            // Quit / window close: tear down AndVPN Desktop tunnels (never the
            // Desktop\AndVPN SSH+OpenVPN strip).
            RunEvent::ExitRequested { .. } | RunEvent::Exit => {
                shutdown_tunnels(app);
            }
            _ => {}
        });
}
