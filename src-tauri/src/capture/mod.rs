#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(target_os = "windows")]
pub mod windows;

#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(target_os = "windows")]
use windows as platform;

use crate::error::{AppError, AppResult};
use crate::models::{CapturePermissionStatus, MonitorInfo, RegionRect};
use image::{imageops::FilterType, DynamicImage, GenericImageView, ImageFormat, RgbaImage};
use std::fs;
use std::path::Path;

pub struct CapturedFrame {
    pub image: RgbaImage,
    pub monitor_name: String,
}

pub fn check_permission() -> CapturePermissionStatus {
    platform::check_permission()
}

pub fn request_permission() -> CapturePermissionStatus {
    platform::request_permission()
}

pub fn open_privacy_settings() -> AppResult<()> {
    platform::open_privacy_settings()
}

pub fn list_monitors() -> AppResult<Vec<MonitorInfo>> {
    platform::list_monitors()
}

pub fn capture_full_screen(monitor_id: Option<u32>) -> AppResult<CapturedFrame> {
    let perm = platform::check_permission();
    if !perm.granted {
        return Err(AppError::PermissionDenied(perm.message));
    }
    platform::capture_full_screen(monitor_id)
}

pub fn capture_active_window() -> AppResult<CapturedFrame> {
    let perm = platform::check_permission();
    if !perm.granted {
        return Err(AppError::PermissionDenied(perm.message));
    }
    platform::capture_active_window()
}

pub fn save_png_and_thumbnail(
    rgba: &RgbaImage,
    full_path: &Path,
    thumb_path: &Path,
) -> AppResult<(u32, u32)> {
    if let Some(p) = full_path.parent() {
        fs::create_dir_all(p)?;
    }
    if let Some(p) = thumb_path.parent() {
        fs::create_dir_all(p)?;
    }

    let (w, h) = rgba.dimensions();
    let dyn_img = DynamicImage::ImageRgba8(rgba.clone());

    // Write original full-resolution lossless PNG atomically
    let tmp_full = full_path.with_extension("png.tmp");
    dyn_img.save_with_format(&tmp_full, ImageFormat::Png)?;
    fs::rename(&tmp_full, full_path)?;

    // Generate fast thumbnail (max 440px wide) for high-volume gallery performance
    let max_thumb_w = 440u32;
    let thumb_img = if w > max_thumb_w {
        let new_h = ((h as f64) * (max_thumb_w as f64 / w as f64)).round().max(1.0) as u32;
        dyn_img.resize_exact(max_thumb_w, new_h, FilterType::Triangle)
    } else {
        dyn_img
    };

    let tmp_thumb = thumb_path.with_extension("png.tmp");
    thumb_img.save_with_format(&tmp_thumb, ImageFormat::Png)?;
    fs::rename(&tmp_thumb, thumb_path)?;

    Ok((w, h))
}

pub fn crop_region_from_file(preview_path: &Path, rect: &RegionRect) -> AppResult<RgbaImage> {
    let img = image::open(preview_path)?;
    let (img_w, img_h) = img.dimensions();

    if rect.width < 4 || rect.height < 4 {
        return Err(AppError::InvalidInput("Selected region is too small".into()));
    }
    if rect.viewport_width == 0 || rect.viewport_height == 0 {
        return Err(AppError::InvalidInput("Invalid viewport dimensions".into()));
    }

    let scale_x = img_w as f64 / rect.viewport_width as f64;
    let scale_y = img_h as f64 / rect.viewport_height as f64;

    let px_x = ((rect.x as f64) * scale_x).round().max(0.0) as u32;
    let px_y = ((rect.y as f64) * scale_y).round().max(0.0) as u32;
    let px_w = ((rect.width as f64) * scale_x)
        .round()
        .max(1.0)
        .min((img_w.saturating_sub(px_x)) as f64) as u32;
    let px_h = ((rect.height as f64) * scale_y)
        .round()
        .max(1.0)
        .min((img_h.saturating_sub(px_y)) as f64) as u32;

    if px_w == 0 || px_h == 0 {
        return Err(AppError::InvalidInput("Cropped region is empty".into()));
    }

    let cropped = img.crop_imm(px_x, px_y, px_w, px_h).to_rgba8();
    Ok(cropped)
}

pub(crate) fn select_monitor(monitor_id: Option<u32>) -> AppResult<xcap::Monitor> {
    let monitors = xcap::Monitor::all().map_err(|e| AppError::CaptureFailed(e.to_string()))?;
    if monitors.is_empty() {
        return Err(AppError::CaptureFailed("No active displays detected".into()));
    }

    if let Some(id) = monitor_id {
        if let Some(found) = monitors.into_iter().find(|m| m.id().ok() == Some(id)) {
            return Ok(found);
        }
        // Re-fetch if selected monitor disappeared
        let refreshed = xcap::Monitor::all().map_err(|e| AppError::CaptureFailed(e.to_string()))?;
        return select_primary_monitor(refreshed);
    }

    select_primary_monitor(monitors)
}

fn select_primary_monitor(monitors: Vec<xcap::Monitor>) -> AppResult<xcap::Monitor> {
    let mut iter = monitors.into_iter();
    let first = iter
        .next()
        .ok_or_else(|| AppError::CaptureFailed("No active displays detected".into()))?;
    if first.is_primary().unwrap_or(false) {
        return Ok(first);
    }
    for m in iter {
        if m.is_primary().unwrap_or(false) {
            return Ok(m);
        }
    }
    Ok(first)
}

pub(crate) fn collect_monitors() -> AppResult<Vec<MonitorInfo>> {
    let monitors = xcap::Monitor::all().map_err(|e| AppError::CaptureFailed(e.to_string()))?;
    let mut out = Vec::with_capacity(monitors.len());
    for m in monitors {
        let id = m.id().unwrap_or(0);
        let name = m
            .friendly_name()
            .or_else(|_| m.name())
            .unwrap_or_else(|_| format!("Display {}", id));
        out.push(MonitorInfo {
            id,
            name,
            x: m.x().unwrap_or(0),
            y: m.y().unwrap_or(0),
            width: m.width().unwrap_or(0),
            height: m.height().unwrap_or(0),
            scale_factor: m.scale_factor().unwrap_or(1.0),
            is_primary: m.is_primary().unwrap_or(false),
        });
    }
    Ok(out)
}

pub(crate) fn find_target_active_window() -> AppResult<xcap::Window> {
    let self_pid = std::process::id();
    let windows = xcap::Window::all().map_err(|e| AppError::CaptureFailed(e.to_string()))?;

    let mut fallback_frontmost: Option<xcap::Window> = None;

    for win in windows {
        let pid = win.pid().unwrap_or(0);
        if pid == self_pid {
            continue;
        }
        if win.is_minimized().unwrap_or(false) {
            continue;
        }
        let w = win.width().unwrap_or(0);
        let h = win.height().unwrap_or(0);
        if w < 60 || h < 60 {
            continue;
        }
        let app_name = win.app_name().unwrap_or_default();
        if app_name == "Window Server" || app_name == "Dock" || app_name == "SystemUIServer" {
            continue;
        }

        if win.is_focused().unwrap_or(false) {
            return Ok(win);
        }
        if fallback_frontmost.is_none() {
            fallback_frontmost = Some(win);
        }
    }

    fallback_frontmost.ok_or_else(|| {
        AppError::CaptureFailed(
            "No visible target application window found to capture".to_string(),
        )
    })
}

pub struct ActiveAppContext {
    pub app_name: String,
    pub browser_url: String,
}

pub fn detect_active_context(capture_url: bool) -> ActiveAppContext {
    let Ok(win) = find_target_active_window() else {
        return ActiveAppContext {
            app_name: String::new(),
            browser_url: String::new(),
        };
    };

    let app = win.app_name().unwrap_or_default();
    let title = win.title().unwrap_or_default();
    let label = if title.is_empty() || title == app {
        app.clone()
    } else if app.is_empty() {
        title
    } else {
        format!("{} — {}", app, title)
    };

    let browser_url = if capture_url {
        platform::get_browser_url(&app).unwrap_or_default()
    } else {
        String::new()
    };

    ActiveAppContext {
        app_name: label,
        browser_url,
    }
}

/// Computes a fast 64-bit perceptual difference hash (dHash) over a 9x8 grayscale downsample.
pub fn compute_dhash(rgba: &RgbaImage) -> String {
    let dyn_img = DynamicImage::ImageRgba8(rgba.clone());
    let small = dyn_img
        .resize_exact(9, 8, FilterType::Triangle)
        .to_luma8();

    let mut hash: u64 = 0;
    for y in 0..8 {
        for x in 0..8 {
            let left = small.get_pixel(x, y)[0];
            let right = small.get_pixel(x + 1, y)[0];
            if left > right {
                hash |= 1u64 << (y * 8 + x);
            }
        }
    }
    format!("{:016x}", hash)
}

