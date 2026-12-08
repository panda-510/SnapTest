import { listen } from "@tauri-apps/api/event";
import { create } from "zustand";
import { api } from "../api/tauri";
import type {
  AppConfig,
  CaptureMode,
  CapturePermissionStatus,
  MonitorInfo,
  OcrReadyPayload,
  ScreenshotItem,
  SessionInfo,
  TestCase,
  ToastPayload,
} from "../types";
import { applyTheme } from "../utils/format";

interface AppStore {
  config: AppConfig | null;
  activeSession: SessionInfo | null;
  screenshots: ScreenshotItem[];
  testCases: TestCase[];
  monitors: MonitorInfo[];
  permission: CapturePermissionStatus | null;
  toast: ToastPayload | null;
  recentCaptureAnim: ScreenshotItem | null;
  isCapturing: boolean;
  isExporting: boolean;
  initialized: boolean;

  init: () => Promise<() => void>;
  refreshSessionData: () => Promise<void>;
  refreshMonitorsAndPerm: () => Promise<void>;
  setToast: (toast: ToastPayload | null) => void;
  updateConfig: (patch: Partial<AppConfig>) => Promise<void>;
  setActiveTestCase: (testCaseId: string | null) => Promise<void>;
  triggerCapture: (mode?: CaptureMode, monitorId?: number | null) => Promise<void>;
  triggerUndo: () => Promise<void>;
  triggerTogglePause: () => Promise<void>;
  triggerExport: (customPath?: string | null) => Promise<void>;
}

let toastTimer: ReturnType<typeof setTimeout> | null = null;
let animTimer: ReturnType<typeof setTimeout> | null = null;

export const useAppStore = create<AppStore>((set, get) => ({
  config: null,
  activeSession: null,
  screenshots: [],
  testCases: [],
  monitors: [],
  permission: null,
  toast: null,
  recentCaptureAnim: null,
  isCapturing: false,
  isExporting: false,
  initialized: false,

  setToast: (toast) => {
    if (toastTimer) {
      clearTimeout(toastTimer);
      toastTimer = null;
    }
    set({ toast });
    if (toast) {
      toastTimer = setTimeout(() => {
        set({ toast: null });
      }, toast.kind === "error" ? 6500 : 2800);
    }
  },

  init: async () => {
    const [config, activeSession, permission, monitors] = await Promise.all([
      api.getConfig(),
      api.getActiveSession(),
      api.checkCapturePermission(),
      api.listMonitors().catch(() => [] as MonitorInfo[]),
    ]);

    applyTheme(config.theme);

    let screenshots: ScreenshotItem[] = [];
    let testCases: TestCase[] = [];
    if (activeSession) {
      [screenshots, testCases] = await Promise.all([
        api.listScreenshots(activeSession.id),
        api.listTestCases(activeSession.id),
      ]);
    }

    set({
      config,
      activeSession,
      screenshots,
      testCases,
      permission,
      monitors,
      initialized: true,
    });

    const mediaQuery = window.matchMedia("(prefers-color-scheme: dark)");
    const onSystemThemeChange = () => {
      const curr = get().config;
      if (curr) applyTheme(curr.theme);
    };
    mediaQuery.addEventListener("change", onSystemThemeChange);

    const unlistenPromises = [
      listen<AppConfig>("snaptest://config-changed", (ev) => {
        applyTheme(ev.payload.theme);
        set({ config: ev.payload });
      }),
      listen<SessionInfo>("snaptest://session-changed", async (ev) => {
        set({ activeSession: ev.payload });
        await get().refreshSessionData();
      }),
      listen("snaptest://screenshots-changed", async () => {
        const sess = get().activeSession;
        if (sess) {
          const [screenshots, updatedSession] = await Promise.all([
            api.listScreenshots(sess.id),
            api.getActiveSession(),
          ]);
          set({ screenshots, activeSession: updatedSession ?? sess });
        }
      }),
      listen("snaptest://testcases-changed", async () => {
        const sess = get().activeSession;
        if (sess) {
          const testCases = await api.listTestCases(sess.id);
          set({ testCases });
        }
      }),
      listen<ScreenshotItem>("snaptest://captured-anim", (ev) => {
        if (animTimer) {
          clearTimeout(animTimer);
          animTimer = null;
        }
        set({ recentCaptureAnim: ev.payload });
        animTimer = setTimeout(() => {
          set({ recentCaptureAnim: null });
        }, 2600);
      }),
      listen<OcrReadyPayload>("snaptest://ocr-ready", (ev) => {
        set((state) => ({
          screenshots: state.screenshots.map((sc) =>
            sc.id === ev.payload.screenshotId
              ? {
                  ...sc,
                  suggestedDescription: ev.payload.suggestedDescription,
                  ocrStatus: ev.payload.ocrStatus,
                }
              : sc
          ),
        }));
      }),
      listen<ToastPayload>("snaptest://toast", (ev) => {
        get().setToast(ev.payload);
      }),
    ];

    const unlisteners = await Promise.all(unlistenPromises);

    return () => {
      mediaQuery.removeEventListener("change", onSystemThemeChange);
      unlisteners.forEach((u) => u());
    };
  },

  refreshSessionData: async () => {
    const sess = await api.getActiveSession();
    if (!sess) {
      set({ activeSession: null, screenshots: [], testCases: [] });
      return;
    }
    const [screenshots, testCases] = await Promise.all([
      api.listScreenshots(sess.id),
      api.listTestCases(sess.id),
    ]);
    set({ activeSession: sess, screenshots, testCases });
  },

  refreshMonitorsAndPerm: async () => {
    const [permission, monitors] = await Promise.all([
      api.checkCapturePermission(),
      api.listMonitors().catch(() => [] as MonitorInfo[]),
    ]);
    set({ permission, monitors });
  },

  updateConfig: async (patch) => {
    const current = get().config;
    if (!current) return;
    const next = { ...current, ...patch };
    applyTheme(next.theme);
    set({ config: next });
    const saved = await api.updateConfig(next);
    set({ config: saved });
  },

  setActiveTestCase: async (testCaseId) => {
    const saved = await api.setActiveTestCase(testCaseId);
    set({ config: saved });
  },

  triggerCapture: async (modeOverride, monitorOverride) => {
    const { isCapturing, config, activeSession, setToast } = get();
    if (isCapturing) return;

    if (!activeSession) {
      await api.openWindow("session");
      return;
    }
    if (activeSession.status === "paused") {
      setToast({
        kind: "warning",
        title: "Session is paused",
        detail: "Resume the session to capture screenshots.",
      });
      return;
    }

    const mode = modeOverride ?? config?.defaultCaptureMode ?? "full_screen";
    const monitorId =
      monitorOverride !== undefined ? monitorOverride : config?.selectedMonitorId ?? null;

    set({ isCapturing: true });
    try {
      if (mode === "region") {
        await api.prepareRegionCapture(monitorId);
      } else {
        await api.captureScreenshot(mode, monitorId);
      }
    } catch (err: unknown) {
      const e = err as { code?: string; message?: string };
      if (e?.code === "PERMISSION_DENIED") {
        setToast({
          kind: "error",
          title: "Screen Recording required",
          detail: e.message || "Enable Screen Recording permission for SnapTest.",
          actionLabel: "Fix Permission",
          actionType: "open_settings",
        });
      } else {
        setToast({
          kind: "error",
          title: "Capture failed",
          detail: e?.message || String(err),
        });
      }
    } finally {
      set({ isCapturing: false });
    }
  },

  triggerUndo: async () => {
    const { setToast } = get();
    try {
      const removed = await api.undoLastCapture();
      if (removed) {
        setToast({
          kind: "info",
          title: `Undid ${removed.screenshotUid}`,
        });
      }
    } catch (err: unknown) {
      const e = err as { message?: string };
      setToast({
        kind: "error",
        title: "Undo failed",
        detail: e?.message || String(err),
      });
    }
  },

  triggerTogglePause: async () => {
    const { setToast } = get();
    try {
      const updated = await api.togglePauseSession();
      set({ activeSession: updated });
      setToast({
        kind: "info",
        title: updated.status === "paused" ? "Session paused" : "Session resumed",
      });
    } catch (err: unknown) {
      const e = err as { message?: string };
      setToast({
        kind: "error",
        title: "Could not update session",
        detail: e?.message || String(err),
      });
    }
  },

  triggerExport: async (customPath) => {
    const { isExporting, setToast } = get();
    if (isExporting) return;
    set({ isExporting: true });
    try {
      const res = await api.exportReport(customPath);
      setToast({
        kind: "success",
        title: "Excel report ready",
        detail: `${res.screenshotCount} screenshots exported`,
        actionLabel: "Open",
        actionType: "open_report",
        actionPath: res.filePath,
      });
    } catch (err: unknown) {
      const e = err as { message?: string };
      setToast({
        kind: "error",
        title: "Export failed",
        detail: e?.message || String(err),
      });
    } finally {
      set({ isExporting: false });
    }
  },
}));
