use crate::capture;
use crate::config::slugify;
use crate::error::{AppError, AppResult};
use crate::export::xlsx;
use crate::models::{
    AppConfig, CaptureMode, CapturePermissionStatus, CreateSessionInput, ExportHistoryItem,
    ExportResult, MonitorInfo, OcrReadyPayload, RegionRect, RegionSnapshot, ScreenshotItem,
    ScreenshotStatus, SessionInfo, StorageStats, TestCase, UpdateScreenshotInput,
};
use crate::shortcuts::register_all_shortcuts;
use crate::state::AppState;
use crate::windows_mgr::{
    emit_config_changed, open_or_focus_window, open_post_capture_panel, open_region_overlay,
    show_toolbar,
};
use chrono::{Local, Utc};
use image::{DynamicImage, ImageFormat};
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;
use uuid::Uuid;

#[tauri::command]
pub fn get_config(state: State<'_, AppState>) -> AppResult<AppConfig> {
    let cfg = state
        .config
        .lock()
        .map_err(|_| AppError::Window("Config mutex poisoned".into()))?;
    Ok(cfg.clone())
}

#[tauri::command]
pub fn update_config(
    app: AppHandle,
    state: State<'_, AppState>,
    config: AppConfig,
) -> AppResult<AppConfig> {
    let old_shortcuts = {
        let mut cfg = state
            .config
            .lock()
            .map_err(|_| AppError::Window("Config mutex poisoned".into()))?;
        let old = cfg.shortcuts.clone();
        *cfg = config.clone();
        state.storage.save_config(&cfg)?;
        old
    };

    if old_shortcuts.capture != config.shortcuts.capture
        || old_shortcuts.open_gallery != config.shortcuts.open_gallery
        || old_shortcuts.export_report != config.shortcuts.export_report
    {
        register_all_shortcuts(&app)?;
    }

    emit_config_changed(&app, &config);
    Ok(config)
}

#[tauri::command]
pub fn get_storage_stats(state: State<'_, AppState>) -> AppResult<StorageStats> {
    Ok(state.storage.storage_stats())
}

#[tauri::command]
pub fn open_data_folder(app: AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    let path = state.storage.root.to_string_lossy().to_string();
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|e| AppError::Window(e.to_string()))?;
    Ok(())
}

#[tauri::command]
pub fn open_file_in_os(app: AppHandle, path: String) -> AppResult<()> {
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|e| AppError::Window(e.to_string()))?;
    Ok(())
}

#[tauri::command]
pub fn check_capture_permission() -> CapturePermissionStatus {
    capture::check_permission()
}

#[tauri::command]
pub fn request_capture_permission() -> CapturePermissionStatus {
    capture::request_permission()
}

#[tauri::command]
pub fn open_privacy_settings() -> AppResult<()> {
    capture::open_privacy_settings()
}

#[tauri::command]
pub fn list_monitors() -> AppResult<Vec<MonitorInfo>> {
    capture::list_monitors()
}

#[tauri::command]
pub fn get_active_session(state: State<'_, AppState>) -> AppResult<Option<SessionInfo>> {
    let sid = {
        let cfg = state
            .config
            .lock()
            .map_err(|_| AppError::Window("Config lock error".into()))?;
        cfg.active_session_id.clone()
    };

    match sid {
        Some(id) => {
            let db = state
                .db
                .lock()
                .map_err(|_| AppError::Window("DB lock error".into()))?;
            db.get_session(&id)
        }
        None => Ok(None),
    }
}

#[tauri::command]
pub fn list_sessions(state: State<'_, AppState>, limit: Option<usize>) -> AppResult<Vec<SessionInfo>> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::Window("DB lock error".into()))?;
    db.list_sessions(limit.unwrap_or(20))
}

#[tauri::command]
pub fn create_session(
    app: AppHandle,
    state: State<'_, AppState>,
    input: CreateSessionInput,
) -> AppResult<SessionInfo> {
    let session_id = Uuid::new_v4().to_string();
    let paths = state.storage.session_dirs(
        &input.project_name,
        &input.environment,
        &input.session_name,
        &session_id,
    )?;

    let session = {
        let mut db = state
            .db
            .lock()
            .map_err(|_| AppError::Window("DB lock error".into()))?;
        db.create_session(
            &input,
            &session_id,
            &paths.session_root.to_string_lossy(),
        )?
    };

    {
        let mut cfg = state
            .config
            .lock()
            .map_err(|_| AppError::Window("Config lock error".into()))?;
        cfg.active_session_id = Some(session.id.clone());
        cfg.last_selected_test_case_id = None;
        cfg.last_project_name = session.project_name.clone();
        cfg.last_environment = session.environment.clone();
        cfg.last_tester_name = session.tester_name.clone();
        cfg.last_build_version = session.build_version.clone();
        state.storage.save_config(&cfg)?;
        emit_config_changed(&app, &cfg);
    }

    let _ = app.emit("snaptest://session-changed", &session);
    let _ = app.emit("snaptest://screenshots-changed", ());
    show_toolbar(&app)?;
    if let Some(sess_win) = app.get_webview_window("session") {
        let _ = sess_win.close();
    }

    Ok(session)
}

#[tauri::command]
pub fn resume_session(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    open_gallery: Option<bool>,
) -> AppResult<SessionInfo> {
    let session = {
        let mut db = state
            .db
            .lock()
            .map_err(|_| AppError::Window("DB lock error".into()))?;
        let existing = db
            .get_session(&session_id)?
            .ok_or_else(|| AppError::NotFound(format!("Session {}", session_id)))?;
        if existing.status == "completed" {
            db.set_session_status(&session_id, "active")?
        } else {
            existing
        }
    };

    // Ensure directories exist on disk
    let root = PathBuf::from(&session.storage_dir);
    fs::create_dir_all(root.join("screenshots").join("thumbnails"))?;
    fs::create_dir_all(root.join("reports"))?;

    {
        let mut cfg = state
            .config
            .lock()
            .map_err(|_| AppError::Window("Config lock error".into()))?;
        cfg.active_session_id = Some(session.id.clone());
        cfg.last_project_name = session.project_name.clone();
        cfg.last_environment = session.environment.clone();
        cfg.last_tester_name = session.tester_name.clone();
        cfg.last_build_version = session.build_version.clone();
        state.storage.save_config(&cfg)?;
        emit_config_changed(&app, &cfg);
    }

    let _ = app.emit("snaptest://session-changed", &session);
    let _ = app.emit("snaptest://screenshots-changed", ());
    show_toolbar(&app)?;
    let should_open_gallery = open_gallery.unwrap_or(session.screenshot_count > 0);
    if should_open_gallery {
        let _ = open_or_focus_window(&app, "gallery", None);
    }
    if let Some(sess_win) = app.get_webview_window("session") {
        let _ = sess_win.close();
    }

    Ok(session)
}

#[tauri::command]
pub fn toggle_pause_session(app: AppHandle) -> AppResult<SessionInfo> {
    toggle_pause_inner(&app)
}

pub fn toggle_pause_inner(app: &AppHandle) -> AppResult<SessionInfo> {
    let state = app.state::<AppState>();
    let current = state.require_active_session()?;
    let next_status = if current.status == "paused" {
        "active"
    } else {
        "paused"
    };

    let updated = {
        let mut db = state
            .db
            .lock()
            .map_err(|_| AppError::Window("DB lock error".into()))?;
        db.set_session_status(&current.id, next_status)?
    };

    let _ = app.emit("snaptest://session-changed", &updated);
    Ok(updated)
}

#[tauri::command]
pub async fn capture_screenshot(
    app: AppHandle,
    mode: Option<CaptureMode>,
    monitor_id: Option<u32>,
) -> AppResult<ScreenshotItem> {
    let state = app.state::<AppState>();
    let (resolved_mode, resolved_monitor) = {
        let cfg = state
            .config
            .lock()
            .map_err(|_| AppError::Window("Config lock error".into()))?;
        (
            mode.unwrap_or_else(|| cfg.default_capture_mode.clone()),
            monitor_id.or(cfg.selected_monitor_id),
        )
    };

    if resolved_mode == CaptureMode::Region {
        return Err(AppError::InvalidInput(
            "Use prepare_region_capture for region selection".into(),
        ));
    }

    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        execute_capture_flow(&handle, resolved_mode, resolved_monitor)
    })
    .await
    .map_err(|e| AppError::CaptureFailed(e.to_string()))?
}

pub fn execute_capture_flow(
    app: &AppHandle,
    mode: CaptureMode,
    monitor_id: Option<u32>,
) -> AppResult<ScreenshotItem> {
    let state = app.state::<AppState>();
    let _guard = state
        .capture_lock
        .lock()
        .map_err(|_| AppError::CaptureFailed("Capture lock poisoned".into()))?;

    let session = state.require_active_session()?;
    if session.status == "paused" {
        return Err(AppError::SessionPaused);
    }

    let perm = capture::check_permission();
    if !perm.granted {
        return Err(AppError::PermissionDenied(perm.message));
    }

    let capture_url = state
        .config
        .lock()
        .map(|c| c.capture_browser_url)
        .unwrap_or(true);
    let active_ctx = capture::detect_active_context(capture_url);

    // Temporarily hide floating toolbar so it doesn't obscure tested UI in full-screen captures
    let toolbar = app.get_webview_window("toolbar");
    let was_visible = toolbar
        .as_ref()
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false);

    if was_visible && mode == CaptureMode::FullScreen {
        if let Some(ref w) = toolbar {
            let _ = w.hide();
        }
        std::thread::sleep(std::time::Duration::from_millis(130));
    }

    let frame_result = match mode {
        CaptureMode::FullScreen => capture::capture_full_screen(monitor_id),
        CaptureMode::ActiveWindow => capture::capture_active_window(),
        CaptureMode::Region => Err(AppError::InvalidInput(
            "Region mode requires region selection".into(),
        )),
    };

    if was_visible && mode == CaptureMode::FullScreen {
        if let Some(ref w) = toolbar {
            let _ = w.show();
        }
    }

    let frame = frame_result?;
    let app_name = if active_ctx.app_name.is_empty() && mode == CaptureMode::ActiveWindow {
        frame.monitor_name.clone()
    } else {
        active_ctx.app_name
    };

    persist_captured_rgba(
        app,
        &state,
        &session,
        &frame.image,
        mode.as_str(),
        &frame.monitor_name,
        &app_name,
        &active_ctx.browser_url,
    )
}

#[tauri::command]
pub async fn prepare_region_capture(
    app: AppHandle,
    monitor_id: Option<u32>,
) -> AppResult<RegionSnapshot> {
    let state = app.state::<AppState>();
    let resolved_monitor = {
        let cfg = state
            .config
            .lock()
            .map_err(|_| AppError::Window("Config lock error".into()))?;
        monitor_id.or(cfg.selected_monitor_id)
    };

    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        prepare_region_overlay_from_backend(&handle, resolved_monitor)
    })
    .await
    .map_err(|e| AppError::CaptureFailed(e.to_string()))?
}

pub fn prepare_region_overlay_from_backend(
    app: &AppHandle,
    monitor_id: Option<u32>,
) -> AppResult<RegionSnapshot> {
    let state = app.state::<AppState>();
    let _guard = state
        .capture_lock
        .lock()
        .map_err(|_| AppError::CaptureFailed("Capture lock poisoned".into()))?;

    let session = state.require_active_session()?;
    if session.status == "paused" {
        return Err(AppError::SessionPaused);
    }

    let perm = capture::check_permission();
    if !perm.granted {
        return Err(AppError::PermissionDenied(perm.message));
    }

    let toolbar = app.get_webview_window("toolbar");
    let was_visible = toolbar
        .as_ref()
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false);

    if was_visible {
        if let Some(ref w) = toolbar {
            let _ = w.hide();
        }
        std::thread::sleep(std::time::Duration::from_millis(140));
    }

    let monitors = capture::list_monitors()?;
    let target_monitor = if let Some(mid) = monitor_id {
        monitors
            .iter()
            .find(|m| m.id == mid)
            .cloned()
            .or_else(|| monitors.iter().find(|m| m.is_primary).cloned())
            .or_else(|| monitors.into_iter().next())
    } else {
        monitors
            .iter()
            .find(|m| m.is_primary)
            .cloned()
            .or_else(|| monitors.into_iter().next())
    }
    .ok_or_else(|| AppError::CaptureFailed("No displays found".into()))?;

    let frame = match capture::capture_full_screen(Some(target_monitor.id)) {
        Ok(f) => f,
        Err(err) => {
            if was_visible {
                if let Some(ref w) = toolbar {
                    let _ = w.show();
                }
            }
            return Err(err);
        }
    };

    let tmp_dir = PathBuf::from(&session.storage_dir)
        .join("screenshots")
        .join("thumbnails");
    fs::create_dir_all(&tmp_dir)?;
    let tmp_path = tmp_dir.join(format!("_region_tmp_{}.png", Uuid::new_v4()));

    let (img_w, img_h) = frame.image.dimensions();
    DynamicImage::ImageRgba8(frame.image).save_with_format(&tmp_path, ImageFormat::Png)?;

    let snapshot = RegionSnapshot {
        monitor: target_monitor.clone(),
        preview_path: tmp_path.to_string_lossy().to_string(),
        image_width: img_w,
        image_height: img_h,
    };

    {
        let mut pending = state
            .pending_region
            .lock()
            .map_err(|_| AppError::Window("Region state poisoned".into()))?;
        *pending = Some(snapshot.clone());
    }
    {
        let mut hidden = state
            .toolbar_hidden_for_region
            .lock()
            .map_err(|_| AppError::Window("Region state poisoned".into()))?;
        *hidden = was_visible;
    }

    open_region_overlay(app, &target_monitor)?;
    Ok(snapshot)
}

#[tauri::command]
pub fn get_pending_region(state: State<'_, AppState>) -> AppResult<Option<RegionSnapshot>> {
    let pending = state
        .pending_region
        .lock()
        .map_err(|_| AppError::Window("Region state poisoned".into()))?;
    Ok(pending.clone())
}

#[tauri::command]
pub async fn commit_region_capture(
    app: AppHandle,
    rect: RegionRect,
    preview_path: String,
) -> AppResult<ScreenshotItem> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<AppState>();
        let session = state.require_active_session()?;

        let capture_url = state
            .config
            .lock()
            .map(|c| c.capture_browser_url)
            .unwrap_or(true);
        let active_ctx = capture::detect_active_context(capture_url);

        let path = PathBuf::from(&preview_path);
        let cropped = capture::crop_region_from_file(&path, &rect);
        let _ = fs::remove_file(&path);

        if let Ok(mut pending) = state.pending_region.lock() {
            *pending = None;
        }

        if let Some(overlay) = handle.get_webview_window("region-overlay") {
            let _ = overlay.close();
        }
        restore_toolbar_after_region(&handle, &state);

        let rgba = cropped?;
        let monitor_name = capture::list_monitors()
            .ok()
            .and_then(|ms| {
                rect.monitor_id
                    .and_then(|id| ms.into_iter().find(|m| m.id == id))
            })
            .map(|m| m.name)
            .unwrap_or_else(|| "Selected Region".to_string());

        persist_captured_rgba(
            &handle,
            &state,
            &session,
            &rgba,
            "region",
            &monitor_name,
            &active_ctx.app_name,
            &active_ctx.browser_url,
        )
    })
    .await
    .map_err(|e| AppError::CaptureFailed(e.to_string()))?
}

#[tauri::command]
pub fn cancel_region_capture(app: AppHandle, state: State<'_, AppState>, preview_path: String) -> AppResult<()> {
    if !preview_path.is_empty() {
        let _ = fs::remove_file(&preview_path);
    }
    if let Ok(mut pending) = state.pending_region.lock() {
        *pending = None;
    }
    if let Some(overlay) = app.get_webview_window("region-overlay") {
        let _ = overlay.close();
    }
    restore_toolbar_after_region(&app, &state);
    Ok(())
}

fn restore_toolbar_after_region(app: &AppHandle, state: &AppState) {
    let should_show = state
        .toolbar_hidden_for_region
        .lock()
        .map(|mut flag| {
            let v = *flag;
            *flag = false;
            v
        })
        .unwrap_or(false);

    if should_show {
        if let Some(w) = app.get_webview_window("toolbar") {
            let _ = w.show();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn persist_captured_rgba(
    app: &AppHandle,
    state: &AppState,
    session: &SessionInfo,
    rgba: &image::RgbaImage,
    capture_mode: &str,
    monitor_name: &str,
    app_name: &str,
    browser_url: &str,
) -> AppResult<ScreenshotItem> {
    let (
        active_tc_id,
        ocr_enabled,
        ocr_engine,
        detect_duplicates,
        post_capture_enabled,
    ) = {
        let cfg = state
            .config
            .lock()
            .map_err(|_| AppError::Window("Config lock error".into()))?;
        (
            cfg.last_selected_test_case_id.clone(),
            cfg.ocr_enabled,
            cfg.ocr_engine.clone(),
            cfg.detect_duplicates,
            cfg.post_capture_panel_enabled,
        )
    };

    let seq_number = {
        let mut db = state
            .db
            .lock()
            .map_err(|_| AppError::Window("DB lock error".into()))?;
        db.allocate_next_seq(&session.id)?
    };

    let screenshot_id = Uuid::new_v4().to_string();
    let short_uid = &screenshot_id[..8];
    let screenshot_uid = format!("SS-{:03}", seq_number);
    let file_name = format!("{:03}_{}.png", seq_number, short_uid);
    let thumb_name = format!("{:03}_{}_thumb.png", seq_number, short_uid);

    let session_root = PathBuf::from(&session.storage_dir);
    let full_path = session_root.join("screenshots").join(file_name);
    let thumb_path = session_root
        .join("screenshots")
        .join("thumbnails")
        .join(thumb_name);

    let (width, height) = capture::save_png_and_thumbnail(rgba, &full_path, &thumb_path)?;
    let image_hash = capture::compute_dhash(rgba);
    let now = Utc::now().to_rfc3339();
    let initial_ocr_status = if ocr_enabled { "pending" } else { "skipped" };

    let item = {
        let mut db = state
            .db
            .lock()
            .map_err(|_| AppError::Window("DB lock error".into()))?;
        let duplicate_uid = if detect_duplicates {
            db.find_recent_duplicate_uid(&session.id, &image_hash)?
        } else {
            None
        };

        db.insert_screenshot(
            &screenshot_id,
            &session.id,
            active_tc_id.as_deref(),
            seq_number,
            &screenshot_uid,
            &full_path.to_string_lossy(),
            &thumb_path.to_string_lossy(),
            width,
            height,
            capture_mode,
            monitor_name,
            app_name,
            browser_url,
            initial_ocr_status,
            &image_hash,
            duplicate_uid.as_deref(),
            &now,
        )?
    };

    if let Ok(db) = state.db.lock() {
        if let Ok(Some(updated_sess)) = db.get_session(&session.id) {
            let _ = app.emit("snaptest://session-changed", &updated_sess);
        }
    }
    let _ = app.emit("snaptest://screenshots-changed", ());
    let _ = app.emit("snaptest://captured-anim", &item);

    if post_capture_enabled {
        let _ = open_post_capture_panel(app, &item.id);
    }

    if ocr_enabled {
        let app_bg = app.clone();
        let sc_id_bg = item.id.clone();
        let path_bg = full_path.clone();
        std::thread::spawn(move || {
            let result = crate::ocr::analyze_screenshot_ocr(&path_bg, &ocr_engine);
            let (suggested, status) = match result {
                Some(out) => (out.suggested_description, "done"),
                None => (String::new(), "failed"),
            };

            if let Some(st) = app_bg.try_state::<AppState>() {
                if let Ok(mut db) = st.db.lock() {
                    let _ = db.update_screenshot_ocr(&sc_id_bg, &suggested, status);
                }
            }

            let _ = app_bg.emit(
                "snaptest://ocr-ready",
                OcrReadyPayload {
                    screenshot_id: sc_id_bg,
                    suggested_description: suggested,
                    ocr_status: status.to_string(),
                },
            );
            let _ = app_bg.emit("snaptest://screenshots-changed", ());
        });
    }

    Ok(item)
}

#[tauri::command]
pub fn undo_last_capture(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Option<ScreenshotItem>> {
    let session = state.require_active_session()?;
    let (removed_item, removed_paths) = {
        let mut db = state
            .db
            .lock()
            .map_err(|_| AppError::Window("DB lock error".into()))?;
        let last = db.get_last_screenshot(&session.id)?;
        match last {
            Some(item) => {
                let paths = db.delete_screenshots(std::slice::from_ref(&item.id))?;
                (Some(item), paths)
            }
            None => (None, Vec::new()),
        }
    };

    for (fp, tp) in removed_paths {
        let _ = fs::remove_file(fp);
        let _ = fs::remove_file(tp);
    }

    if let Ok(db) = state.db.lock() {
        if let Ok(Some(updated_sess)) = db.get_session(&session.id) {
            let _ = app.emit("snaptest://session-changed", &updated_sess);
        }
    }
    let _ = app.emit("snaptest://screenshots-changed", ());
    Ok(removed_item)
}

#[tauri::command]
pub fn list_screenshots(
    state: State<'_, AppState>,
    session_id: Option<String>,
) -> AppResult<Vec<ScreenshotItem>> {
    let sid = match session_id {
        Some(id) => id,
        None => state.require_active_session()?.id,
    };
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::Window("DB lock error".into()))?;
    db.list_screenshots(&sid)
}

#[tauri::command]
pub fn update_screenshot(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateScreenshotInput,
) -> AppResult<ScreenshotItem> {
    let item = {
        let mut db = state
            .db
            .lock()
            .map_err(|_| AppError::Window("DB lock error".into()))?;
        db.update_screenshot(&input)?
    };
    let _ = app.emit("snaptest://screenshots-changed", ());
    let _ = app.emit("snaptest://testcases-changed", ());
    Ok(item)
}

#[tauri::command]
pub fn bulk_update_screenshots(
    app: AppHandle,
    state: State<'_, AppState>,
    ids: Vec<String>,
    status: Option<ScreenshotStatus>,
    test_case_id: Option<String>,
    update_test_case: bool,
) -> AppResult<usize> {
    let tc_patch = if update_test_case {
        Some(test_case_id)
    } else {
        None
    };

    let count = {
        let mut db = state
            .db
            .lock()
            .map_err(|_| AppError::Window("DB lock error".into()))?;
        db.bulk_update_screenshots(&ids, status, tc_patch)?
    };
    let _ = app.emit("snaptest://screenshots-changed", ());
    let _ = app.emit("snaptest://testcases-changed", ());
    Ok(count)
}

#[tauri::command]
pub fn reorder_screenshots(
    app: AppHandle,
    state: State<'_, AppState>,
    ordered_ids: Vec<String>,
) -> AppResult<()> {
    let session = state.require_active_session()?;
    {
        let mut db = state
            .db
            .lock()
            .map_err(|_| AppError::Window("DB lock error".into()))?;
        db.reorder_screenshots(&session.id, &ordered_ids)?;
    }
    let _ = app.emit("snaptest://screenshots-changed", ());
    Ok(())
}

#[tauri::command]
pub fn delete_screenshots(
    app: AppHandle,
    state: State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<usize> {
    let session = state.require_active_session()?;
    let removed_paths = {
        let mut db = state
            .db
            .lock()
            .map_err(|_| AppError::Window("DB lock error".into()))?;
        db.delete_screenshots(&ids)?
    };
    let count = removed_paths.len();
    for (fp, tp) in removed_paths {
        let _ = fs::remove_file(fp);
        let _ = fs::remove_file(tp);
    }
    if let Ok(db) = state.db.lock() {
        if let Ok(Some(updated_sess)) = db.get_session(&session.id) {
            let _ = app.emit("snaptest://session-changed", &updated_sess);
        }
    }
    let _ = app.emit("snaptest://screenshots-changed", ());
    let _ = app.emit("snaptest://testcases-changed", ());
    Ok(count)
}

#[tauri::command]
pub fn list_test_cases(
    state: State<'_, AppState>,
    session_id: Option<String>,
) -> AppResult<Vec<TestCase>> {
    let sid = match session_id {
        Some(id) => id,
        None => state.require_active_session()?.id,
    };
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::Window("DB lock error".into()))?;
    db.list_test_cases(&sid)
}

#[tauri::command]
pub fn create_test_case(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
) -> AppResult<TestCase> {
    let session = state.require_active_session()?;
    let tc = {
        let mut db = state
            .db
            .lock()
            .map_err(|_| AppError::Window("DB lock error".into()))?;
        db.create_test_case(&session.id, &name)?
    };
    let _ = app.emit("snaptest://testcases-changed", ());
    Ok(tc)
}

#[tauri::command]
pub fn update_test_case(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    name: Option<String>,
    status: Option<ScreenshotStatus>,
) -> AppResult<TestCase> {
    let tc = {
        let mut db = state
            .db
            .lock()
            .map_err(|_| AppError::Window("DB lock error".into()))?;
        db.update_test_case(&id, name, status)?
    };
    let _ = app.emit("snaptest://testcases-changed", ());
    let _ = app.emit("snaptest://screenshots-changed", ());
    Ok(tc)
}

#[tauri::command]
pub fn reorder_test_cases(
    app: AppHandle,
    state: State<'_, AppState>,
    ordered_ids: Vec<String>,
) -> AppResult<()> {
    let session = state.require_active_session()?;
    {
        let mut db = state
            .db
            .lock()
            .map_err(|_| AppError::Window("DB lock error".into()))?;
        db.reorder_test_cases(&session.id, &ordered_ids)?;
    }
    let _ = app.emit("snaptest://testcases-changed", ());
    Ok(())
}

#[tauri::command]
pub fn delete_test_case(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> AppResult<()> {
    {
        let mut db = state
            .db
            .lock()
            .map_err(|_| AppError::Window("DB lock error".into()))?;
        db.delete_test_case(&id)?;
    }
    let _ = app.emit("snaptest://testcases-changed", ());
    let _ = app.emit("snaptest://screenshots-changed", ());
    Ok(())
}

#[tauri::command]
pub async fn export_report(
    app: AppHandle,
    destination_path: Option<String>,
) -> AppResult<ExportResult> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        execute_export(&handle, destination_path.as_deref().map(Path::new))
    })
    .await
    .map_err(|e| AppError::Excel(rust_xlsxwriter::XlsxError::IoError(std::io::Error::other(e.to_string()))))?
}

pub fn execute_export_default(app: &AppHandle) -> AppResult<ExportResult> {
    execute_export(app, None)
}

fn execute_export(app: &AppHandle, custom_path: Option<&Path>) -> AppResult<ExportResult> {
    let state = app.state::<AppState>();
    let session = state.require_active_session()?;
    let screenshots = {
        let db = state
            .db
            .lock()
            .map_err(|_| AppError::Window("DB lock error".into()))?;
        db.list_screenshots(&session.id)?
    };

    let output_path = match custom_path {
        Some(p) => p.to_path_buf(),
        None => {
            let ts = Local::now().format("%Y%m%d_%H%M%S");
            let proj = slugify(&session.project_name, "Project");
            let sess = slugify(&session.name, "Session");
            PathBuf::from(&session.storage_dir)
                .join("reports")
                .join(format!("SnapTest_{}_{}_{}.xlsx", proj, sess, ts))
        }
    };

    let result = xlsx::generate_session_report(&session, &screenshots, &output_path)?;

    {
        let mut db = state
            .db
            .lock()
            .map_err(|_| AppError::Window("DB lock error".into()))?;
        db.record_export(&session.id, &result.file_path, result.screenshot_count)?;
    }

    let _ = app.emit("snaptest://exports-changed", ());
    Ok(result)
}

#[tauri::command]
pub fn list_export_history(
    state: State<'_, AppState>,
    session_id: Option<String>,
) -> AppResult<Vec<ExportHistoryItem>> {
    let sid = match session_id {
        Some(id) => id,
        None => state.require_active_session()?.id,
    };
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::Window("DB lock error".into()))?;
    db.list_export_history(&sid)
}

#[tauri::command]
pub fn open_window(
    app: AppHandle,
    label: String,
    screenshot_id: Option<String>,
) -> AppResult<()> {
    open_or_focus_window(&app, &label, screenshot_id.as_deref())
}

#[tauri::command]
pub fn hide_toolbar_to_tray(app: AppHandle) -> AppResult<()> {
    if let Some(w) = app.get_webview_window("toolbar") {
        w.hide().map_err(|e| AppError::Window(e.to_string()))?;
    }
    Ok(())
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
pub fn reregister_shortcuts(app: AppHandle) -> AppResult<()> {
    register_all_shortcuts(&app)
}

#[tauri::command]
pub fn get_screenshot(state: State<'_, AppState>, id: String) -> AppResult<Option<ScreenshotItem>> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::Window("DB lock error".into()))?;
    db.get_screenshot(&id)
}

#[tauri::command]
pub fn set_active_test_case(
    app: AppHandle,
    state: State<'_, AppState>,
    test_case_id: Option<String>,
) -> AppResult<AppConfig> {
    let updated = {
        let mut cfg = state
            .config
            .lock()
            .map_err(|_| AppError::Window("Config lock error".into()))?;
        cfg.last_selected_test_case_id = test_case_id;
        state.storage.save_config(&cfg)?;
        cfg.clone()
    };
    emit_config_changed(&app, &updated);
    Ok(updated)
}

#[tauri::command]
pub fn dismiss_post_capture(app: AppHandle) -> AppResult<()> {
    if let Some(win) = app.get_webview_window("post-capture") {
        let _ = win.hide();
    }
    Ok(())
}

#[tauri::command]
pub fn relaunch_app(app: AppHandle) {
    app.restart();
}

#[tauri::command]
pub fn switch_to_floating_bar(app: AppHandle) -> AppResult<()> {
    if let Some(g) = app.get_webview_window("gallery") {
        let _ = g.hide();
    }
    show_toolbar(&app)
}
