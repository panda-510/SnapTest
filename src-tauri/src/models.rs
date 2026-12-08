use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CaptureMode {
    FullScreen,
    ActiveWindow,
    Region,
}

impl Default for CaptureMode {
    fn default() -> Self {
        Self::FullScreen
    }
}

impl CaptureMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::FullScreen => "full_screen",
            Self::ActiveWindow => "active_window",
            Self::Region => "region",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ScreenshotStatus {
    #[serde(rename = "Not Tested", alias = "Unmarked")]
    NotTested,
    Pass,
    Fail,
    Blocked,
}

impl Default for ScreenshotStatus {
    fn default() -> Self {
        Self::NotTested
    }
}

impl ScreenshotStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::NotTested => "Not Tested",
            Self::Pass => "Pass",
            Self::Fail => "Fail",
            Self::Blocked => "Blocked",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "Pass" => Self::Pass,
            "Fail" => Self::Fail,
            "Blocked" => Self::Blocked,
            _ => Self::NotTested,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutConfig {
    pub capture: String,
    pub open_gallery: String,
    pub export_report: String,
}

impl Default for ShortcutConfig {
    fn default() -> Self {
        #[cfg(target_os = "macos")]
        {
            Self {
                capture: "Command+Shift+S".to_string(),
                open_gallery: "Command+Shift+G".to_string(),
                export_report: "Command+Shift+E".to_string(),
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            Self {
                capture: "Control+Shift+S".to_string(),
                open_gallery: "Control+Shift+G".to_string(),
                export_report: "Control+Shift+E".to_string(),
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowPosition {
    pub x: i32,
    pub y: i32,
}

fn default_true() -> bool {
    true
}

fn default_theme() -> String {
    "system".to_string()
}

fn default_env() -> String {
    "QA".to_string()
}

fn default_ocr_engine() -> String {
    "auto".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    #[serde(default = "default_theme")]
    pub theme: String, // "system" | "light" | "dark"
    #[serde(default)]
    pub default_capture_mode: CaptureMode,
    #[serde(default)]
    pub selected_monitor_id: Option<u32>,
    #[serde(default = "default_true")]
    pub show_capture_toast: bool,
    #[serde(default = "default_true")]
    pub post_capture_panel_enabled: bool,
    #[serde(default = "default_true")]
    pub ocr_enabled: bool,
    #[serde(default = "default_ocr_engine")]
    pub ocr_engine: String, // "auto" | "native" | "tesseract"
    #[serde(default = "default_true")]
    pub detect_duplicates: bool,
    #[serde(default)]
    pub capture_browser_url: bool,
    #[serde(default)]
    pub last_selected_test_case_id: Option<String>,
    #[serde(default)]
    pub toolbar_collapsed: bool,
    #[serde(default)]
    pub toolbar_position: Option<WindowPosition>,
    #[serde(default)]
    pub shortcuts: ShortcutConfig,
    #[serde(default)]
    pub last_project_name: String,
    #[serde(default = "default_env")]
    pub last_environment: String,
    #[serde(default)]
    pub last_tester_name: String,
    #[serde(default)]
    pub last_build_version: String,
    #[serde(default)]
    pub active_session_id: Option<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: default_theme(),
            default_capture_mode: CaptureMode::FullScreen,
            selected_monitor_id: None,
            show_capture_toast: true,
            post_capture_panel_enabled: true,
            ocr_enabled: true,
            ocr_engine: default_ocr_engine(),
            detect_duplicates: true,
            capture_browser_url: false,
            last_selected_test_case_id: None,
            toolbar_collapsed: false,
            toolbar_position: None,
            shortcuts: ShortcutConfig::default(),
            last_project_name: String::new(),
            last_environment: default_env(),
            last_tester_name: String::new(),
            last_build_version: String::new(),
            active_session_id: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    pub id: String,
    pub project_id: String,
    pub project_name: String,
    pub name: String,
    pub environment: String,
    pub tester_name: String,
    pub build_version: String,
    pub status: String, // "active" | "paused" | "completed"
    pub next_seq: i64,
    pub screenshot_count: i64,
    pub storage_dir: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSessionInput {
    pub project_name: String,
    pub session_name: String,
    pub environment: String,
    pub tester_name: Option<String>,
    pub build_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestCase {
    pub id: String,
    pub session_id: String,
    pub code: String,
    pub name: String,
    pub status: ScreenshotStatus,
    pub sort_order: i64,
    pub screenshot_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenshotItem {
    pub id: String,
    pub session_id: String,
    pub test_case_id: Option<String>,
    pub test_case_code: Option<String>,
    pub test_case_name: Option<String>,
    pub seq_number: i64,
    pub screenshot_uid: String,
    pub file_path: String,
    pub thumbnail_path: String,
    pub width: u32,
    pub height: u32,
    pub capture_mode: String,
    pub monitor_name: String,
    pub app_name: String,
    pub browser_url: String,
    pub description: String,
    pub suggested_description: String,
    pub ocr_status: String,
    pub image_hash: String,
    pub duplicate_of_uid: Option<String>,
    pub expected_result: String,
    pub actual_result: String,
    pub status: ScreenshotStatus,
    pub sort_order: i64,
    pub captured_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateScreenshotInput {
    pub id: String,
    pub description: Option<String>,
    pub expected_result: Option<String>,
    pub actual_result: Option<String>,
    pub status: Option<ScreenshotStatus>,
    /// Use Some(Some(tc_id)) to assign, Some(None) to unassign, None to leave unchanged
    pub test_case_id: Option<Option<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    pub id: u32,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale_factor: f32,
    pub is_primary: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapturePermissionStatus {
    pub granted: bool,
    pub can_request: bool,
    pub platform: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegionRect {
    pub monitor_id: Option<u32>,
    /// Logical coordinates relative to the monitor top-left (0, 0)
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    /// Display CSS width & height of the overlay image so we scale accurately to physical pixels
    pub viewport_width: u32,
    pub viewport_height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegionSnapshot {
    pub monitor: MonitorInfo,
    pub preview_path: String,
    pub image_width: u32,
    pub image_height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub file_path: String,
    pub screenshot_count: usize,
    pub pass_count: usize,
    pub fail_count: usize,
    pub blocked_count: usize,
    pub not_tested_count: usize,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportHistoryItem {
    pub id: String,
    pub session_id: String,
    pub file_path: String,
    pub screenshot_count: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageStats {
    pub data_dir: String,
    pub total_bytes_used: u64,
    pub available_disk_bytes: u64,
    pub low_disk_warning: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToastPayload {
    pub kind: String,
    pub title: String,
    pub detail: Option<String>,
    pub action_label: Option<String>,
    pub action_type: Option<String>,
    pub action_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrReadyPayload {
    pub screenshot_id: String,
    pub suggested_description: String,
    pub ocr_status: String,
}
