//! Menu bar / system tray status item — Connect, Disconnect, Show, Quit.
//! macOS: appears near battery/Wi‑Fi. Windows/Linux: notification area.

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::vpn::{AndVpnConfig, ConnectRequest, VpnManager};

fn focus_main(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

fn preferred_entry(cfg: &AndVpnConfig) -> Option<&crate::vpn::AndVpnProtocolEntry> {
    let entries: Vec<_> = cfg
        .protocols
        .iter()
        .filter(|p| !p.config.trim().is_empty())
        .collect();
    if entries.is_empty() {
        return None;
    }
    entries
        .iter()
        .find(|p| p.protocol.eq_ignore_ascii_case("V2RAY"))
        .or_else(|| {
            entries
                .iter()
                .find(|p| p.protocol.eq_ignore_ascii_case(&cfg.active_protocol))
        })
        .copied()
        .or_else(|| entries.first().copied())
}

fn tray_connect(app: &AppHandle) {
    let Some(mgr) = app.try_state::<VpnManager>() else {
        focus_main(app);
        return;
    };
    let mgr = mgr.inner().clone();
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let profiles = mgr.profiles();
        let Some(cfg) = profiles.profiles.iter().find(|p| {
            profiles
                .active_id
                .as_deref()
                .is_some_and(|id| id == p.device_id)
        }) else {
            focus_main(&app2);
            return;
        };
        let Some(entry) = preferred_entry(cfg) else {
            focus_main(&app2);
            return;
        };
        let req = ConnectRequest {
            protocol: entry.protocol.clone(),
            endpoint: if entry.endpoint.trim().is_empty() {
                "vs.andgroupco.com".into()
            } else {
                entry.endpoint.clone()
            },
            port: if entry.port > 0 { entry.port } else { 51820 },
            device_id: Some(cfg.device_id.clone()),
            device_token: cfg.connection.fetch_token.clone(),
            config: Some(entry.config.clone()),
        };
        let _ = mgr.connect(req);
    });
}

fn tray_disconnect(app: &AppHandle) {
    let Some(mgr) = app.try_state::<VpnManager>() else {
        return;
    };
    let mgr = mgr.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _ = mgr.disconnect();
    });
}

/// The four menu lines, kept so the app can write them in its language.
pub struct TrayItems([MenuItem<tauri::Wry>; 4]);

/// Called by the screen on start and when the language changes.
#[tauri::command]
pub fn set_tray_labels(
    app: AppHandle,
    show: String,
    connect: String,
    disconnect: String,
    quit: String,
) -> Result<(), String> {
    let Some(items) = app.try_state::<TrayItems>() else {
        return Ok(());
    };
    for (item, text) in items.0.iter().zip([show, connect, disconnect, quit]) {
        item.set_text(text).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Register the menu-bar / tray icon. Call once from `setup`.
pub fn setup_tray(app: &AppHandle) -> Result<(), String> {
    let show_i = MenuItem::with_id(app, "show", "Show AndVPN", true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let connect_i = MenuItem::with_id(app, "connect", "Connect", true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let disconnect_i = MenuItem::with_id(app, "disconnect", "Disconnect", true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let sep = PredefinedMenuItem::separator(app).map_err(|e| e.to_string())?;
    let quit_i = MenuItem::with_id(app, "quit", "Quit AndVPN", true, None::<&str>)
        .map_err(|e| e.to_string())?;

    let menu = Menu::with_items(
        app,
        &[&show_i, &sep, &connect_i, &disconnect_i, &sep, &quit_i],
    )
    .map_err(|e| e.to_string())?;

    app.manage(TrayItems([show_i, connect_i, disconnect_i, quit_i]));

    let icon = app
        .default_window_icon()
        .cloned()
        .ok_or_else(|| "AndVPN window icon missing for tray.".to_string())?;

    let _tray = TrayIconBuilder::with_id("andvpn-tray")
        .icon(icon)
        .menu(&menu)
        .tooltip("AndVPN")
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => focus_main(app),
            "connect" => tray_connect(app),
            "disconnect" => tray_disconnect(app),
            "quit" => {
                if let Some(mgr) = app.try_state::<VpnManager>() {
                    mgr.shutdown_cleanup();
                }
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                focus_main(tray.app_handle());
            }
        })
        .build(app)
        .map_err(|e| e.to_string())?;

    Ok(())
}
