import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import type {
  AppConfig,
  CaptureMode,
  CapturePermissionStatus,
  CreateSessionInput,
  ExportHistoryItem,
  ExportResult,
  MonitorInfo,
  RegionRect,
  RegionSnapshot,
  ScreenshotItem,
  ScreenshotStatus,
  SessionInfo,
  StorageStats,
  TestCase,
  UpdateScreenshotInput,
} from "../types";

export function fileToAssetUrl(path: string): string {
  if (!path) return "";
  return convertFileSrc(path);
}

export const api = {
  // App Config & Platform
  getConfig: () => invoke<AppConfig>("get_config"),
  updateConfig: (config: AppConfig) => invoke<AppConfig>("update_config", { config }),
  getStorageStats: () => invoke<StorageStats>("get_storage_stats"),
  openDataFolder: () => invoke<void>("open_data_folder"),
  openFileInOs: (path: string) => invoke<void>("open_file_in_os", { path }),

  // Permissions & Monitors
  checkCapturePermission: () =>
    invoke<CapturePermissionStatus>("check_capture_permission"),
  requestCapturePermission: () =>
    invoke<CapturePermissionStatus>("request_capture_permission"),
  openPrivacySettings: () => invoke<void>("open_privacy_settings"),
  listMonitors: () => invoke<MonitorInfo[]>("list_monitors"),

  // Sessions
  getActiveSession: () => invoke<SessionInfo | null>("get_active_session"),
  listSessions: (limit = 20) => invoke<SessionInfo[]>("list_sessions", { limit }),
  createSession: (input: CreateSessionInput) =>
    invoke<SessionInfo>("create_session", { input }),
  resumeSession: (sessionId: string, openGallery?: boolean) =>
    invoke<SessionInfo>("resume_session", { sessionId, openGallery }),
  togglePauseSession: () => invoke<SessionInfo>("toggle_pause_session"),

  // Capture
  captureScreenshot: (mode?: CaptureMode, monitorId?: number | null) =>
    invoke<ScreenshotItem>("capture_screenshot", { mode, monitorId }),
  prepareRegionCapture: (monitorId?: number | null) =>
    invoke<RegionSnapshot>("prepare_region_capture", { monitorId }),
  commitRegionCapture: (rect: RegionRect, previewPath: string) =>
    invoke<ScreenshotItem>("commit_region_capture", { rect, previewPath }),
  cancelRegionCapture: (previewPath: string) =>
    invoke<void>("cancel_region_capture", { previewPath }),
  undoLastCapture: () => invoke<ScreenshotItem | null>("undo_last_capture"),

  // Screenshots
  getScreenshot: (id: string) => invoke<ScreenshotItem | null>("get_screenshot", { id }),
  listScreenshots: (sessionId?: string) =>
    invoke<ScreenshotItem[]>("list_screenshots", { sessionId }),
  updateScreenshot: (input: UpdateScreenshotInput) =>
    invoke<ScreenshotItem>("update_screenshot", { input }),
  bulkUpdateScreenshots: (
    ids: string[],
    status?: ScreenshotStatus | null,
    testCaseId?: string | null,
    updateTestCase?: boolean
  ) =>
    invoke<number>("bulk_update_screenshots", {
      ids,
      status,
      testCaseId,
      updateTestCase: Boolean(updateTestCase),
    }),
  reorderScreenshots: (orderedIds: string[]) =>
    invoke<void>("reorder_screenshots", { orderedIds }),
  deleteScreenshots: (ids: string[]) =>
    invoke<number>("delete_screenshots", { ids }),

  // Test Cases
  listTestCases: (sessionId?: string) =>
    invoke<TestCase[]>("list_test_cases", { sessionId }),
  createTestCase: (name: string) => invoke<TestCase>("create_test_case", { name }),
  updateTestCase: (id: string, name?: string, status?: ScreenshotStatus) =>
    invoke<TestCase>("update_test_case", { id, name, status }),
  reorderTestCases: (orderedIds: string[]) =>
    invoke<void>("reorder_test_cases", { orderedIds }),
  deleteTestCase: (id: string) => invoke<void>("delete_test_case", { id }),
  setActiveTestCase: (testCaseId: string | null) =>
    invoke<AppConfig>("set_active_test_case", { testCaseId }),

  // Windows & Post-Capture
  openWindow: (
    label: "toolbar" | "session" | "gallery" | "preview" | "settings" | "post-capture",
    screenshotId?: string
  ) => invoke<void>("open_window", { label, screenshotId }),
  dismissPostCapture: () => invoke<void>("dismiss_post_capture"),
  hideToolbarToTray: () => invoke<void>("hide_toolbar_to_tray"),
  switchToFloatingBar: () => invoke<void>("switch_to_floating_bar"),
  quitApp: () => invoke<void>("quit_app"),
  relaunchApp: () => invoke<void>("relaunch_app"),
  reregisterShortcuts: () => invoke<void>("reregister_shortcuts"),

  // Export
  exportReport: (destinationPath?: string | null) =>
    invoke<ExportResult>("export_report", { destinationPath }),
  listExportHistory: (sessionId?: string) =>
    invoke<ExportHistoryItem[]>("list_export_history", { sessionId }),
};
