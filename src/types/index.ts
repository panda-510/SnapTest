export type CaptureMode = "full_screen" | "active_window" | "region";

export type ScreenshotStatus = "Not Tested" | "Pass" | "Fail" | "Blocked";

export type ThemePreference = "system" | "light" | "dark";

export type OcrEnginePreference = "auto" | "native" | "tesseract";

export interface ShortcutConfig {
  capture: string;
  openGallery: string;
  exportReport: string;
}

export interface WindowPosition {
  x: number;
  y: number;
}

export interface AppConfig {
  theme: ThemePreference;
  defaultCaptureMode: CaptureMode;
  selectedMonitorId: number | null;
  showCaptureToast: boolean;
  postCapturePanelEnabled: boolean;
  ocrEnabled: boolean;
  ocrEngine: OcrEnginePreference;
  detectDuplicates: boolean;
  captureBrowserUrl: boolean;
  lastSelectedTestCaseId: string | null;
  toolbarCollapsed: boolean;
  toolbarPosition: WindowPosition | null;
  shortcuts: ShortcutConfig;
  lastProjectName: string;
  lastEnvironment: string;
  lastTesterName: string;
  lastBuildVersion: string;
  activeSessionId: string | null;
}

export interface SessionInfo {
  id: string;
  projectId: string;
  projectName: string;
  name: string;
  environment: string;
  testerName: string;
  buildVersion: string;
  status: "active" | "paused" | "completed";
  nextSeq: number;
  screenshotCount: number;
  storageDir: string;
  createdAt: string;
  updatedAt: string;
}

export interface CreateSessionInput {
  projectName: string;
  sessionName: string;
  environment: string;
  testerName?: string;
  buildVersion?: string;
}

export interface TestCase {
  id: string;
  sessionId: string;
  code: string;
  name: string;
  status: ScreenshotStatus;
  sortOrder: number;
  screenshotCount: number;
  createdAt: string;
  updatedAt: string;
}

export interface ScreenshotItem {
  id: string;
  sessionId: string;
  testCaseId: string | null;
  testCaseCode: string | null;
  testCaseName: string | null;
  seqNumber: number;
  screenshotUid: string;
  filePath: string;
  thumbnailPath: string;
  width: number;
  height: number;
  captureMode: string;
  monitorName: string;
  appName: string;
  browserUrl: string;
  description: string;
  suggestedDescription: string;
  ocrStatus: "pending" | "done" | "failed" | "skipped";
  imageHash: string;
  duplicateOfUid: string | null;
  expectedResult: string;
  actualResult: string;
  status: ScreenshotStatus;
  sortOrder: number;
  capturedAt: string;
  updatedAt: string;
}

export interface UpdateScreenshotInput {
  id: string;
  description?: string;
  expectedResult?: string;
  actualResult?: string;
  status?: ScreenshotStatus;
  testCaseId?: string | null;
}

export interface MonitorInfo {
  id: number;
  name: string;
  x: number;
  y: number;
  width: number;
  height: number;
  scaleFactor: number;
  isPrimary: boolean;
}

export interface CapturePermissionStatus {
  granted: boolean;
  canRequest: boolean;
  platform: string;
  message: string;
}

export interface RegionRect {
  monitorId: number | null;
  x: number;
  y: number;
  width: number;
  height: number;
  viewportWidth: number;
  viewportHeight: number;
}

export interface RegionSnapshot {
  monitor: MonitorInfo;
  previewPath: string;
  imageWidth: number;
  imageHeight: number;
}

export interface ExportResult {
  filePath: string;
  screenshotCount: number;
  passCount: number;
  failCount: number;
  blockedCount: number;
  notTestedCount: number;
  createdAt: string;
}

export interface ExportHistoryItem {
  id: string;
  sessionId: string;
  filePath: string;
  screenshotCount: number;
  createdAt: string;
}

export interface StorageStats {
  dataDir: string;
  totalBytesUsed: number;
  availableDiskBytes: number;
  lowDiskWarning: boolean;
}

export interface ToastPayload {
  kind: "success" | "info" | "warning" | "error";
  title: String | string;
  detail?: string;
  actionLabel?: string;
  actionType?: "open_gallery" | "open_settings" | "open_report";
  actionPath?: string;
}

export interface OcrReadyPayload {
  screenshotId: string;
  suggestedDescription: string;
  ocrStatus: "pending" | "done" | "failed" | "skipped";
}
