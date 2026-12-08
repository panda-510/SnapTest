use crate::capture::{
    collect_monitors, find_target_active_window, select_monitor, CapturedFrame,
};
use crate::error::{AppError, AppResult};
use crate::models::{CapturePermissionStatus, MonitorInfo};
use image::RgbaImage;
use std::process::Command;

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRequestScreenCaptureAccess() -> bool;
}

extern "C" {
    fn snaptest_sc_capture_display(
        display_id: u32,
        out_w: *mut u32,
        out_h: *mut u32,
        out_rgba: *mut *mut u8,
        out_perm_denied: *mut i32,
    ) -> i32;

    fn snaptest_sc_capture_window(
        window_id: u32,
        out_w: *mut u32,
        out_h: *mut u32,
        out_rgba: *mut *mut u8,
        out_perm_denied: *mut i32,
    ) -> i32;

    fn snaptest_macos_free_bytes(ptr: *mut u8);
}

pub fn check_permission() -> CapturePermissionStatus {
    let granted = unsafe { CGPreflightScreenCaptureAccess() };
    CapturePermissionStatus {
        granted,
        can_request: !granted,
        platform: "macos".to_string(),
        message: if granted {
            "Screen Recording permission is granted.".to_string()
        } else {
            "macOS requires Screen Recording permission for SnapTest. Enable SnapTest in System Settings → Privacy & Security → Screen Recording, then restart SnapTest.".to_string()
        },
    }
}

pub fn request_permission() -> CapturePermissionStatus {
    let granted = unsafe { CGRequestScreenCaptureAccess() };
    CapturePermissionStatus {
        granted,
        can_request: !granted,
        platform: "macos".to_string(),
        message: if granted {
            "Screen Recording permission granted.".to_string()
        } else {
            "Toggle SnapTest ON in System Settings → Privacy & Security → Screen Recording, then click Restart SnapTest.".to_string()
        },
    }
}

pub fn open_privacy_settings() -> AppResult<()> {
    Command::new("open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture")
        .spawn()?;
    Ok(())
}

pub fn list_monitors() -> AppResult<Vec<MonitorInfo>> {
    collect_monitors()
}

pub fn capture_full_screen(monitor_id: Option<u32>) -> AppResult<CapturedFrame> {
    if !unsafe { CGPreflightScreenCaptureAccess() } {
        let granted_now = unsafe { CGRequestScreenCaptureAccess() };
        if !granted_now {
            return Err(AppError::PermissionDenied(check_permission().message));
        }
    }

    let monitor = select_monitor(monitor_id)?;
    let display_id = monitor.id().unwrap_or(0);
    let monitor_name = monitor
        .friendly_name()
        .or_else(|_| monitor.name())
        .unwrap_or_else(|_| "Display".to_string());

    // Prefer modern ScreenCaptureKit (macOS 14+) to avoid CGWindowListCreateImage deprecation & prompts
    if let Some(rgba) = try_sckit_capture_display(display_id)? {
        return Ok(CapturedFrame {
            image: rgba,
            monitor_name,
        });
    }

    let rgba = monitor
        .capture_image()
        .map_err(|e| map_capture_error(e.to_string()))?;

    Ok(CapturedFrame {
        image: rgba,
        monitor_name,
    })
}

pub fn capture_active_window() -> AppResult<CapturedFrame> {
    if !unsafe { CGPreflightScreenCaptureAccess() } {
        let granted_now = unsafe { CGRequestScreenCaptureAccess() };
        if !granted_now {
            return Err(AppError::PermissionDenied(check_permission().message));
        }
    }

    let win = find_target_active_window()?;
    let win_id = win.id().unwrap_or(0);
    let title = win.title().unwrap_or_default();
    let app = win.app_name().unwrap_or_else(|_| "Window".to_string());
    let label = if title.is_empty() {
        app
    } else {
        format!("{} - {}", app, title)
    };

    if win_id > 0 {
        if let Some(rgba) = try_sckit_capture_window(win_id)? {
            return Ok(CapturedFrame {
                image: rgba,
                monitor_name: label,
            });
        }
    }

    let rgba = win
        .capture_image()
        .map_err(|e| map_capture_error(e.to_string()))?;

    Ok(CapturedFrame {
        image: rgba,
        monitor_name: label,
    })
}

fn try_sckit_capture_display(display_id: u32) -> AppResult<Option<RgbaImage>> {
    let mut w: u32 = 0;
    let mut h: u32 = 0;
    let mut ptr: *mut u8 = std::ptr::null_mut();
    let mut perm_denied: i32 = 0;

    let ok = unsafe {
        snaptest_sc_capture_display(display_id, &mut w, &mut h, &mut ptr, &mut perm_denied)
    };

    if perm_denied != 0 {
        return Err(AppError::PermissionDenied(check_permission().message));
    }
    if ok == 1 && !ptr.is_null() && w > 0 && h > 0 {
        let len = (w as usize) * (h as usize) * 4;
        let bytes = unsafe {
            let slice = std::slice::from_raw_parts(ptr, len);
            let vec = slice.to_vec();
            snaptest_macos_free_bytes(ptr);
            vec
        };
        let img = RgbaImage::from_raw(w, h, bytes)
            .ok_or_else(|| AppError::CaptureFailed("Failed to construct RGBA image".into()))?;
        return Ok(Some(img));
    }
    Ok(None)
}

fn try_sckit_capture_window(window_id: u32) -> AppResult<Option<RgbaImage>> {
    let mut w: u32 = 0;
    let mut h: u32 = 0;
    let mut ptr: *mut u8 = std::ptr::null_mut();
    let mut perm_denied: i32 = 0;

    let ok = unsafe {
        snaptest_sc_capture_window(window_id, &mut w, &mut h, &mut ptr, &mut perm_denied)
    };

    if perm_denied != 0 {
        return Err(AppError::PermissionDenied(check_permission().message));
    }
    if ok == 1 && !ptr.is_null() && w > 0 && h > 0 {
        let len = (w as usize) * (h as usize) * 4;
        let bytes = unsafe {
            let slice = std::slice::from_raw_parts(ptr, len);
            let vec = slice.to_vec();
            snaptest_macos_free_bytes(ptr);
            vec
        };
        let img = RgbaImage::from_raw(w, h, bytes)
            .ok_or_else(|| AppError::CaptureFailed("Failed to construct RGBA image".into()))?;
        return Ok(Some(img));
    }
    Ok(None)
}

fn map_capture_error(err: String) -> AppError {
    let granted = unsafe { CGPreflightScreenCaptureAccess() };
    if !granted {
        AppError::PermissionDenied(check_permission().message)
    } else {
        AppError::CaptureFailed(err)
    }
}

pub fn get_browser_url(app_name: &str) -> Option<String> {
    let script = match app_name {
        "Safari" => r#"tell application "Safari" to if (count of windows) > 0 then return URL of current tab of front window"#,
        "Google Chrome" => r#"tell application "Google Chrome" to if (count of windows) > 0 then return URL of active tab of front window"#,
        "Arc" => r#"tell application "Arc" to if (count of windows) > 0 then return URL of active tab of front window"#,
        "Brave Browser" => r#"tell application "Brave Browser" to if (count of windows) > 0 then return URL of active tab of front window"#,
        "Microsoft Edge" => r#"tell application "Microsoft Edge" to if (count of windows) > 0 then return URL of active tab of front window"#,
        _ => return None,
    };

    let output = Command::new("osascript").arg("-e").arg(script).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let url = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if url.starts_with("http://") || url.starts_with("https://") {
        Some(url)
    } else {
        None
    }
}
