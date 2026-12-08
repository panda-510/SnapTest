use crate::commands::{execute_capture_flow, execute_export_default, toggle_pause_inner};
use crate::error::{AppError, AppResult};
use crate::models::{CaptureMode, ToastPayload};
use crate::state::AppState;
use crate::windows_mgr::open_or_focus_window;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub fn register_all_shortcuts(app: &AppHandle) -> AppResult<()> {
    let shortcuts = {
        let state = app.state::<AppState>();
        let cfg = state
            .config
            .lock()
            .map_err(|_| AppError::Window("Config lock error".into()))?;
        cfg.shortcuts.clone()
    };

    let gs = app.global_shortcut();
    let _ = gs.unregister_all();

    let mut errors: Vec<String> = Vec::new();

    if !shortcuts.capture.trim().is_empty() {
        let app_c = app.clone();
        if let Err(e) = gs.on_shortcut(shortcuts.capture.as_str(), move |_app, _sc, event| {
            if event.state == ShortcutState::Pressed {
                let handle = app_c.clone();
                std::thread::spawn(move || {
                    handle_capture_shortcut(&handle);
                });
            }
        }) {
            errors.push(format!("Capture ({}): {}", shortcuts.capture, e));
        }
    }

    if !shortcuts.open_gallery.trim().is_empty() {
        let app_g = app.clone();
        if let Err(e) = gs.on_shortcut(shortcuts.open_gallery.as_str(), move |_app, _sc, event| {
            if event.state == ShortcutState::Pressed {
                let _ = open_or_focus_window(&app_g, "gallery", None);
            }
        }) {
            errors.push(format!("Gallery ({}): {}", shortcuts.open_gallery, e));
        }
    }

    if !shortcuts.export_report.trim().is_empty() {
        let app_e = app.clone();
        if let Err(e) = gs.on_shortcut(shortcuts.export_report.as_str(), move |_app, _sc, event| {
            if event.state == ShortcutState::Pressed {
                let handle = app_e.clone();
                std::thread::spawn(move || {
                    match execute_export_default(&handle) {
                        Ok(res) => {
                            let _ = handle.emit(
                                "snaptest://toast",
                                ToastPayload {
                                    kind: "success".into(),
                                    title: "Report exported".into(),
                                    detail: Some(format!("{} screenshots exported", res.screenshot_count)),
                                    action_label: Some("Open".into()),
                                    action_type: Some("open_report".into()),
                                    action_path: Some(res.file_path),
                                },
                            );
                        }
                        Err(err) => {
                            let _ = handle.emit(
                                "snaptest://toast",
                                ToastPayload {
                                    kind: "error".into(),
                                    title: "Export failed".into(),
                                    detail: Some(err.to_string()),
                                    action_label: None,
                                    action_type: None,
                                    action_path: None,
                                },
                            );
                        }
                    }
                });
            }
        }) {
            errors.push(format!("Export ({}): {}", shortcuts.export_report, e));
        }
    }

    if !errors.is_empty() {
        return Err(AppError::InvalidInput(format!(
            "Shortcut registration conflict: {}",
            errors.join("; ")
        )));
    }

    Ok(())
}

fn handle_capture_shortcut(app: &AppHandle) {
    let state = app.state::<AppState>();
    let (mode, monitor_id) = {
        match state.config.lock() {
            Ok(cfg) => (cfg.default_capture_mode.clone(), cfg.selected_monitor_id),
            Err(_) => (CaptureMode::FullScreen, None),
        }
    };

    if mode == CaptureMode::Region {
        if let Err(err) = crate::commands::prepare_region_overlay_from_backend(app, monitor_id) {
            let _ = app.emit(
                "snaptest://toast",
                ToastPayload {
                    kind: "error".into(),
                    title: "Region capture failed".into(),
                    detail: Some(err.to_string()),
                    action_label: None,
                    action_type: None,
                    action_path: None,
                },
            );
        }
        return;
    }

    match execute_capture_flow(app, mode, monitor_id) {
        Ok(item) => {
            let _ = app.emit(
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
            let action_type = match err {
                AppError::PermissionDenied(_) => Some("open_settings".to_string()),
                _ => None,
            };
            let action_label = action_type.as_ref().map(|_| "Fix Permission".to_string());
            let _ = app.emit(
                "snaptest://toast",
                ToastPayload {
                    kind: "error".into(),
                    title: "Capture blocked".into(),
                    detail: Some(err.to_string()),
                    action_label,
                    action_type,
                    action_path: None,
                },
            );
        }
    }
}

pub fn handle_tray_pause_toggle(app: &AppHandle) {
    let _ = toggle_pause_inner(app);
}
