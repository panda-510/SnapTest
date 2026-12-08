use crate::error::{AppError, AppResult};
use crate::models::{AppConfig, MonitorInfo, WindowPosition};
use crate::state::AppState;
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent,
};

pub fn show_toolbar(app: &AppHandle) -> AppResult<()> {
    let state = app.state::<AppState>();
    let win = match app.get_webview_window("toolbar") {
        Some(w) => w,
        None => return Err(AppError::Window("Toolbar window not found".into())),
    };

    let (saved_pos, collapsed) = {
        let cfg = state
            .config
            .lock()
            .map_err(|_| AppError::Window("Config lock error".into()))?;
        (cfg.toolbar_position.clone(), cfg.toolbar_collapsed)
    };

    let width = if collapsed { 364.0 } else { 768.0 };
    let _ = win.set_size(tauri::LogicalSize::new(width, 58.0));

    if let Some(pos) = saved_pos {
        if is_position_visible_on_tauri_monitors(&win, &pos) {
            let _ = win.set_position(PhysicalPosition::new(pos.x, pos.y));
        } else {
            position_toolbar_default(&win);
        }
    } else {
        position_toolbar_default(&win);
    }

    win.show().map_err(|e| AppError::Window(e.to_string()))?;
    let _ = win.set_always_on_top(true);
    let _ = win.set_focus();
    Ok(())
}

fn position_toolbar_default(win: &WebviewWindow) {
    if let Ok(Some(monitor)) = win.primary_monitor() {
        let size = monitor.size();
        let pos = monitor.position();
        let scale = monitor.scale_factor();
        let bar_w_px = (768.0 * scale) as i32;
        let x = pos.x + ((size.width as i32 - bar_w_px) / 2);
        let y = pos.y + (28.0 * scale) as i32;
        let _ = win.set_position(PhysicalPosition::new(x, y));
    } else {
        let _ = win.center();
    }
}

fn is_position_visible_on_tauri_monitors(win: &WebviewWindow, pos: &WindowPosition) -> bool {
    if pos.x <= -10000 || pos.y <= -10000 {
        return false;
    }
    let Ok(monitors) = win.available_monitors() else {
        return pos.x >= -100 && pos.y >= -50;
    };
    if monitors.is_empty() {
        return pos.x >= -100 && pos.y >= -50;
    }
    monitors.iter().any(|m| {
        let mp = m.position();
        let ms = m.size();
        let max_x = mp.x + ms.width as i32;
        let max_y = mp.y + ms.height as i32;
        pos.x >= mp.x - 100 && pos.x < max_x - 60 && pos.y >= mp.y - 40 && pos.y < max_y - 40
    })
}

pub fn attach_toolbar_listeners(app: &AppHandle, win: &WebviewWindow) {
    let app_handle = app.clone();
    win.on_window_event(move |event| match event {
        WindowEvent::Moved(pos) => {
            if pos.x <= -10000 || pos.y <= -10000 {
                return;
            }
            if let Some(w) = app_handle.get_webview_window("toolbar") {
                if !w.is_visible().unwrap_or(false) || w.is_minimized().unwrap_or(false) {
                    return;
                }
            }
            if let Some(state) = app_handle.try_state::<AppState>() {
                if let Ok(mut cfg) = state.config.lock() {
                    cfg.toolbar_position = Some(WindowPosition { x: pos.x, y: pos.y });
                    let _ = state.storage.save_config(&cfg);
                }
            }
        }
        WindowEvent::CloseRequested { api, .. } => {
            // Hide floating toolbar to system tray / menu bar instead of exiting app
            api.prevent_close();
            if let Some(w) = app_handle.get_webview_window("toolbar") {
                let _ = w.hide();
            }
        }
        _ => {}
    });
}

pub fn open_or_focus_window(
    app: &AppHandle,
    label: &str,
    screenshot_id: Option<&str>,
) -> AppResult<()> {
    if label == "toolbar" {
        return show_toolbar(app);
    }
    if label == "post-capture" {
        if let Some(sid) = screenshot_id {
            return open_post_capture_panel(app, sid);
        }
        return Err(AppError::InvalidInput("screenshot_id required for post-capture".into()));
    }

    if let Some(existing) = app.get_webview_window(label) {
        if label == "preview" {
            if let Some(sid) = screenshot_id {
                let _ = app.emit("snaptest://preview-select", sid);
            }
        }
        let _ = existing.unminimize();
        existing.show().map_err(|e| AppError::Window(e.to_string()))?;
        existing
            .set_focus()
            .map_err(|e| AppError::Window(e.to_string()))?;
        return Ok(());
    }

    let (title, url, width, height, min_w, min_h, resizable, decorations, always_on_top) =
        match label {
            "session" => (
                "SnapTest — Session",
                "index.html?window=session".to_string(),
                460.0,
                540.0,
                420.0,
                460.0,
                false,
                true,
                false,
            ),
            "gallery" => (
                "SnapTest — Gallery",
                "index.html?window=gallery".to_string(),
                1040.0,
                700.0,
                740.0,
                520.0,
                true,
                true,
                false,
            ),
            "preview" => {
                let q = match screenshot_id {
                    Some(sid) => format!("index.html?window=preview&screenshotId={}", sid),
                    None => "index.html?window=preview".to_string(),
                };
                (
                    "SnapTest — Preview",
                    q,
                    1120.0,
                    760.0,
                    760.0,
                    540.0,
                    true,
                    true,
                    false,
                )
            }
            "settings" => (
                "SnapTest — Settings",
                "index.html?window=settings".to_string(),
                580.0,
                660.0,
                520.0,
                540.0,
                false,
                true,
                false,
            ),
            _ => return Err(AppError::InvalidInput(format!("Unknown window: {}", label))),
        };

    let mut builder = WebviewWindowBuilder::new(app, label, WebviewUrl::App(url.into()))
        .title(title)
        .inner_size(width, height)
        .min_inner_size(min_w, min_h)
        .resizable(resizable)
        .decorations(decorations)
        .always_on_top(always_on_top)
        .center();

    if label == "session" {
        builder = builder.maximizable(false);
    }

    let win = builder.build().map_err(|e| AppError::Window(e.to_string()))?;
    let _ = win.set_focus();
    Ok(())
}

pub fn open_post_capture_panel(app: &AppHandle, screenshot_id: &str) -> AppResult<()> {
    if let Some(existing) = app.get_webview_window("post-capture") {
        let _ = app.emit("snaptest://post-capture-select", screenshot_id);
        let _ = existing.unminimize();
        existing.show().map_err(|e| AppError::Window(e.to_string()))?;
        let _ = existing.set_always_on_top(true);
        let _ = existing.set_focus();
        return Ok(());
    }

    let url = format!("index.html?window=post-capture&screenshotId={}", screenshot_id);
    let panel_w = 412.0;
    let panel_h = 376.0;

    let win = WebviewWindowBuilder::new(app, "post-capture", WebviewUrl::App(url.into()))
        .title("SnapTest — Quick Review")
        .inner_size(panel_w, panel_h)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .shadow(false)
        .build()
        .map_err(|e| AppError::Window(e.to_string()))?;

    // Place cleanly at bottom-right of primary monitor so it never blocks central workspace
    if let Ok(Some(monitor)) = win.primary_monitor() {
        let size = monitor.size();
        let pos = monitor.position();
        let scale = monitor.scale_factor();
        let w_px = (panel_w * scale) as i32;
        let h_px = (panel_h * scale) as i32;
        let margin_x = (24.0 * scale) as i32;
        let margin_bottom = (64.0 * scale) as i32;
        let x = pos.x + size.width as i32 - w_px - margin_x;
        let y = pos.y + size.height as i32 - h_px - margin_bottom;
        let _ = win.set_position(PhysicalPosition::new(x, y));
    }

    let _ = win.set_focus();
    Ok(())
}

pub fn open_region_overlay(app: &AppHandle, monitor: &MonitorInfo) -> AppResult<()> {
    if let Some(existing) = app.get_webview_window("region-overlay") {
        let _ = existing.close();
    }

    // xcap returns logical points on macOS and physical pixels on Windows
    #[cfg(target_os = "windows")]
    let (pos_x, pos_y, width, height) = {
        let scale = (monitor.scale_factor as f64).max(1.0);
        (
            monitor.x as f64 / scale,
            monitor.y as f64 / scale,
            monitor.width as f64 / scale,
            monitor.height as f64 / scale,
        )
    };
    #[cfg(not(target_os = "windows"))]
    let (pos_x, pos_y, width, height) = (
        monitor.x as f64,
        monitor.y as f64,
        monitor.width as f64,
        monitor.height as f64,
    );

    let win = WebviewWindowBuilder::new(
        app,
        "region-overlay",
        WebviewUrl::App("index.html?window=region-overlay".into()),
    )
    .title("Select Capture Region")
    .position(pos_x, pos_y)
    .inner_size(width, height)
    .decorations(false)
    .transparent(true)
    .always_on_top(true)
    .resizable(false)
    .skip_taskbar(true)
    .shadow(false)
    .build()
    .map_err(|e| AppError::Window(e.to_string()))?;

    let _ = win.set_focus();
    Ok(())
}

pub fn emit_config_changed(app: &AppHandle, config: &AppConfig) {
    let _ = app.emit("snaptest://config-changed", config);
}
