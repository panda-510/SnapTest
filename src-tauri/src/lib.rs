pub mod capture;
pub mod commands;
pub mod config;
pub mod db;
pub mod error;
pub mod export;
pub mod models;
pub mod ocr;
pub mod shortcuts;
pub mod state;
pub mod windows_mgr;

#[cfg(test)]
mod tests;

use crate::commands::{execute_capture_flow, execute_export_default, prepare_region_overlay_from_backend};
use crate::models::{CaptureMode, ToastPayload};
use crate::shortcuts::{handle_tray_pause_toggle, register_all_shortcuts};
use crate::state::AppState;
use crate::windows_mgr::{attach_toolbar_listeners, open_or_focus_window, show_toolbar};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app_state = AppState::init().expect("Failed to initialize SnapTest storage and database");

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            commands::get_config,
            commands::update_config,
            commands::get_storage_stats,
            commands::open_data_folder,
            commands::open_file_in_os,
            commands::check_capture_permission,
            commands::request_capture_permission,
            commands::open_privacy_settings,
            commands::list_monitors,
            commands::get_active_session,
            commands::list_sessions,
            commands::create_session,
            commands::resume_session,
            commands::toggle_pause_session,
            commands::capture_screenshot,
            commands::prepare_region_capture,
            commands::get_pending_region,
            commands::commit_region_capture,
            commands::cancel_region_capture,
            commands::undo_last_capture,
            commands::get_screenshot,
            commands::list_screenshots,
            commands::update_screenshot,
            commands::bulk_update_screenshots,
            commands::reorder_screenshots,
            commands::delete_screenshots,
            commands::list_test_cases,
            commands::create_test_case,
            commands::update_test_case,
            commands::reorder_test_cases,
            commands::delete_test_case,
            commands::set_active_test_case,
            commands::dismiss_post_capture,
            commands::export_report,
            commands::list_export_history,
            commands::open_window,
            commands::hide_toolbar_to_tray,
            commands::switch_to_floating_bar,
            commands::quit_app,
            commands::relaunch_app,
            commands::reregister_shortcuts,
        ])
        .setup(|app| {
            let handle = app.handle();

            // Explicitly allow SnapTest's data root (including legacy .thumbs and thumbnails)
            let data_root = app.state::<AppState>().storage.root.clone();
            let _ = app.asset_protocol_scope().allow_directory(&data_root, true);

            if let Some(toolbar) = app.get_webview_window("toolbar") {
                attach_toolbar_listeners(handle, &toolbar);
            }

            setup_tray(handle)?;

            // Register configured global shortcuts (don't crash app if OS conflict exists)
            if let Err(err) = register_all_shortcuts(handle) {
                eprintln!("Warning registering shortcuts: {}", err);
            }

            // Show compact session launcher on startup so user can create or 1-click resume
            let _ = open_or_focus_window(handle, "session", None);

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building SnapTest")
        .run(|app_handle, event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen {
                has_visible_windows,
                ..
            } = event
            {
                if !has_visible_windows {
                    let has_session = app_handle
                        .try_state::<AppState>()
                        .and_then(|s| s.config.lock().ok().and_then(|c| c.active_session_id.clone()))
                        .is_some();
                    if has_session {
                        let _ = show_toolbar(app_handle);
                    } else {
                        let _ = open_or_focus_window(app_handle, "session", None);
                    }
                }
            }
            let _ = (app_handle, event);
        });
}

fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let capture_item = MenuItem::with_id(app, "tray_capture", "Capture Screenshot", true, None::<&str>)?;
    let gallery_item = MenuItem::with_id(app, "tray_gallery", "Open Gallery", true, None::<&str>)?;
    let export_item = MenuItem::with_id(app, "tray_export", "Export Excel Report", true, None::<&str>)?;
    let pause_item = MenuItem::with_id(app, "tray_pause", "Pause / Resume Session", true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let toggle_bar_item = MenuItem::with_id(app, "tray_toggle_toolbar", "Show / Hide Toolbar", true, None::<&str>)?;
    let session_item = MenuItem::with_id(app, "tray_session", "Switch / New Session...", true, None::<&str>)?;
    let settings_item = MenuItem::with_id(app, "tray_settings", "Settings...", true, None::<&str>)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "tray_quit", "Quit SnapTest", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &capture_item,
            &gallery_item,
            &export_item,
            &pause_item,
            &sep1,
            &toggle_bar_item,
            &session_item,
            &settings_item,
            &sep2,
            &quit_item,
        ],
    )?;

    let mut builder = TrayIconBuilder::with_id("snaptest-tray")
        .menu(&menu)
        .tooltip("SnapTest — Capture. Organize. Report.")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "tray_capture" => {
                let handle = app.clone();
                std::thread::spawn(move || {
                    let state = handle.state::<AppState>();
                    let (mode, monitor_id) = state
                        .config
                        .lock()
                        .map(|c| (c.default_capture_mode.clone(), c.selected_monitor_id))
                        .unwrap_or((CaptureMode::FullScreen, None));
                    if mode == CaptureMode::Region {
                        let _ = prepare_region_overlay_from_backend(&handle, monitor_id);
                    } else {
                        match execute_capture_flow(&handle, mode, monitor_id) {
                            Ok(item) => {
                                let _ = handle.emit(
                                    "snaptest://toast",
                                    ToastPayload {
                                        kind: "success".into(),
                                        title: format!("Captured {}", item.screenshot_uid),
                                        detail: None,
                                        action_label: None,
                                        action_type: None,
                                        action_path: None,
                                    },
                                );
                            }
                            Err(err) => {
                                let _ = handle.emit(
                                    "snaptest://toast",
                                    ToastPayload {
                                        kind: "error".into(),
                                        title: "Capture blocked".into(),
                                        detail: Some(err.to_string()),
                                        action_label: None,
                                        action_type: None,
                                        action_path: None,
                                    },
                                );
                            }
                        }
                    }
                });
            }
            "tray_gallery" => {
                let _ = open_or_focus_window(app, "gallery", None);
            }
            "tray_export" => {
                let handle = app.clone();
                std::thread::spawn(move || {
                    let _ = execute_export_default(&handle);
                });
            }
            "tray_pause" => {
                handle_tray_pause_toggle(app);
            }
            "tray_toggle_toolbar" => {
                if let Some(w) = app.get_webview_window("toolbar") {
                    if w.is_visible().unwrap_or(false) {
                        let _ = w.hide();
                    } else {
                        let _ = show_toolbar(app);
                    }
                }
            }
            "tray_session" => {
                let _ = open_or_focus_window(app, "session", None);
            }
            "tray_settings" => {
                let _ = open_or_focus_window(app, "settings", None);
            }
            "tray_quit" => {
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
                let app = tray.app_handle();
                if let Some(w) = app.get_webview_window("toolbar") {
                    if w.is_visible().unwrap_or(false) {
                        let _ = w.set_focus();
                    } else {
                        let _ = show_toolbar(app);
                    }
                }
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    builder.build(app)?;
    Ok(())
}
