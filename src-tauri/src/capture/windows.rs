use crate::capture::{
    collect_monitors, find_target_active_window, select_monitor, CapturedFrame,
};
use crate::error::{AppError, AppResult};
use crate::models::{CapturePermissionStatus, MonitorInfo};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

pub fn check_permission() -> CapturePermissionStatus {
    CapturePermissionStatus {
        granted: true,
        can_request: false,
        platform: "windows".to_string(),
        message: "Screen capture is available on Windows.".to_string(),
    }
}

pub fn request_permission() -> CapturePermissionStatus {
    check_permission()
}

pub fn open_privacy_settings() -> AppResult<()> {
    Ok(())
}

pub fn list_monitors() -> AppResult<Vec<MonitorInfo>> {
    collect_monitors()
}

pub fn capture_full_screen(monitor_id: Option<u32>) -> AppResult<CapturedFrame> {
    let monitor = select_monitor(monitor_id)?;
    let monitor_name = monitor
        .friendly_name()
        .or_else(|_| monitor.name())
        .unwrap_or_else(|_| "Display".to_string());

    let rgba = monitor
        .capture_image()
        .map_err(|e| AppError::CaptureFailed(format!("Windows display capture failed: {}", e)))?;

    Ok(CapturedFrame {
        image: rgba,
        monitor_name,
    })
}

pub fn capture_active_window() -> AppResult<CapturedFrame> {
    // Verify DWM foreground bounds are accessible when a non-SnapTest window is active
    let _ = foreground_dwm_bounds();

    let win = find_target_active_window()?;
    let title = win.title().unwrap_or_default();
    let app = win.app_name().unwrap_or_else(|_| "Window".to_string());
    let label = if title.is_empty() {
        app
    } else {
        format!("{} - {}", app, title)
    };

    let rgba = win
        .capture_image()
        .map_err(|e| AppError::CaptureFailed(format!("Windows active window capture failed: {}", e)))?;

    Ok(CapturedFrame {
        image: rgba,
        monitor_name: label,
    })
}

fn foreground_dwm_bounds() -> Option<RECT> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return None;
        }
        let mut rect = RECT::default();
        let hr = DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut rect as *mut RECT as *mut _,
            std::mem::size_of::<RECT>() as u32,
        );
        if hr.is_ok() {
            Some(rect)
        } else {
            None
        }
    }
}

pub fn get_browser_url(_app_name: &str) -> Option<String> {
    // Browser URLs on Windows require UI Automation; window title & app name are already captured safely.
    None
}
