import { LogicalSize } from "@tauri-apps/api/dpi";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  AppWindow,
  Camera,
  CheckCircle2,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  CopyCheck,
  Crop,
  Eye,
  FileSpreadsheet,
  FolderSync,
  GripVertical,
  Images,
  Layers,
  Maximize2,
  Minus,
  Monitor,
  MoreHorizontal,
  Pause,
  Play,
  Plus,
  Power,
  Settings,
  Undo2,
} from "lucide-react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { api, fileToAssetUrl } from "../api/tauri";
import { ThemeToggleButton } from "../components/ThemeToggleButton";
import { useAppStore } from "../store/useAppStore";
import type { CaptureMode } from "../types";
import { isTypingElement } from "../utils/format";

export function ToolbarWindow() {
  const {
    config,
    activeSession,
    screenshots,
    testCases,
    monitors,
    toast,
    recentCaptureAnim,
    isCapturing,
    isExporting,
    setToast,
    updateConfig,
    setActiveTestCase,
    triggerCapture,
    triggerUndo,
    triggerTogglePause,
    triggerExport,
    refreshMonitorsAndPerm,
    refreshSessionData,
  } = useAppStore();

  const [openMenu, setOpenMenu] = useState<"none" | "mode" | "testcase" | "more">("none");
  const [newTcName, setNewTcName] = useState("");
  const containerRef = useRef<HTMLDivElement>(null);

  const collapsed = config?.toolbarCollapsed ?? false;
  const mode = config?.defaultCaptureMode ?? "full_screen";
  const isPaused = activeSession?.status === "paused";
  const count = activeSession?.screenshotCount ?? screenshots.length;

  const activeTc = useMemo(
    () => testCases.find((t) => t.id === config?.lastSelectedTestCaseId) ?? null,
    [testCases, config?.lastSelectedTestCaseId]
  );

  const counts = useMemo(() => {
    let pass = 0;
    let fail = 0;
    let blocked = 0;
    for (const sc of screenshots) {
      if (sc.status === "Pass") pass += 1;
      else if (sc.status === "Fail") fail += 1;
      else if (sc.status === "Blocked") blocked += 1;
    }
    return { pass, fail, blocked };
  }, [screenshots]);

  // Dynamically size the Tauri transparent window to exactly fit the visible toolbar + popovers
  useLayoutEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const win = getCurrentWindow();

    const syncSize = () => {
      const rect = el.getBoundingClientRect();
      const w = Math.max(240, Math.ceil(rect.width) + 8);
      const h = Math.max(58, Math.ceil(rect.height) + 8);
      win.setSize(new LogicalSize(w, h)).catch(() => {});
    };

    syncSize();
    const ro = new ResizeObserver(syncSize);
    ro.observe(el);
    return () => ro.disconnect();
  }, [collapsed, openMenu, toast, recentCaptureAnim, activeSession?.name, count, activeTc?.code]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setOpenMenu("none");
        return;
      }
      if (isTypingElement(e.target)) return;

      if (e.code === "Space") {
        e.preventDefault();
        setOpenMenu("none");
        void triggerCapture();
      } else if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "z") {
        e.preventDefault();
        void triggerUndo();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [triggerCapture, triggerUndo]);

  const handleModeSelect = async (nextMode: CaptureMode) => {
    setOpenMenu("none");
    await updateConfig({ defaultCaptureMode: nextMode });
  };

  const handleToastAction = async () => {
    if (!toast) return;
    if (toast.actionType === "open_settings") {
      await api.openWindow("settings");
    } else if (toast.actionType === "open_gallery") {
      await api.openWindow("gallery");
    } else if (toast.actionType === "open_report" && toast.actionPath) {
      await api.openFileInOs(toast.actionPath);
    }
    setToast(null);
  };

  const handleCreateQuickTc = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = newTcName.trim();
    if (!trimmed) return;
    const tc = await api.createTestCase(trimmed);
    setNewTcName("");
    await refreshSessionData();
    await setActiveTestCase(tc.id);
    setOpenMenu("none");
  };

  const modeIcon =
    mode === "active_window" ? (
      <AppWindow className="w-3.5 h-3.5" />
    ) : mode === "region" ? (
      <Crop className="w-3.5 h-3.5" />
    ) : (
      <Monitor className="w-3.5 h-3.5" />
    );

  return (
    <div className="w-full h-full flex items-start justify-start p-1 select-none bg-transparent">
      <div ref={containerRef} className="inline-flex flex-col items-stretch w-max">
        {/* Main Floating Bar */}
        <div
          className={`toolbar-glass h-[50px] rounded-2xl px-2 flex items-center gap-1.5 w-max transition-all ${
            recentCaptureAnim ? "animate-capture-flash" : ""
          }`}
        >
          {/* Drag Handle + Status Dot + Optional Session Name */}
          <div
            data-tauri-drag-region
            className="flex items-center gap-1.5 pl-1 pr-1.5 py-1.5 cursor-grab active:cursor-grabbing shrink-0 overflow-hidden"
            title={
              activeSession
                ? `${activeSession.projectName} • ${activeSession.environment} • ${activeSession.name}`
                : "Drag SnapTest toolbar"
            }
          >
            <GripVertical className="w-3.5 h-3.5 text-slate-400 shrink-0 pointer-events-none" />
            <span
              className={`w-2 h-2 rounded-full shrink-0 pointer-events-none transition-colors ${
                !activeSession
                  ? "bg-slate-400"
                  : isPaused
                    ? "bg-amber-500"
                    : "bg-emerald-500 shadow-[0_0_8px_rgba(16,185,129,0.65)]"
              }`}
            />
            {!collapsed && (
              <span className="text-[11px] font-semibold truncate max-w-[116px] pointer-events-none text-slate-700 dark:text-slate-200">
                {activeSession ? activeSession.name : "No Session"}
              </span>
            )}
          </div>

          {/* Capture or Resume Pill */}
          {isPaused ? (
            <button
              onClick={() => {
                setOpenMenu("none");
                void triggerTogglePause();
              }}
              className="h-8 px-3 rounded-xl bg-amber-500 hover:bg-amber-600 text-white text-xs font-semibold flex items-center gap-1.5 shrink-0 shadow-sm transition-colors cursor-pointer"
              title="Session is paused — click to resume capturing"
            >
              <Play className="w-3.5 h-3.5" />
              <span>Resume</span>
            </button>
          ) : (
            <div className="flex items-center rounded-xl overflow-hidden border border-blue-600/25 shadow-sm shrink-0">
              <button
                onClick={() => {
                  setOpenMenu("none");
                  void triggerCapture();
                }}
                disabled={isCapturing}
                title={`Capture screenshot (Space or ${config?.shortcuts.capture ?? ""})`}
                className="h-8 px-3 bg-blue-600 hover:bg-blue-700 active:bg-blue-800 disabled:opacity-60 text-white text-xs font-semibold flex items-center gap-1.5 transition-colors cursor-pointer shrink-0"
              >
                <Camera className="w-3.5 h-3.5 shrink-0" />
                <span>{isCapturing ? "Capturing..." : "Capture"}</span>
              </button>
              <button
                onClick={async () => {
                  if (openMenu !== "mode") await refreshMonitorsAndPerm();
                  setOpenMenu(openMenu === "mode" ? "none" : "mode");
                }}
                title="Capture mode & display"
                className="h-8 px-1.5 bg-blue-700 hover:bg-blue-800 text-white/90 flex items-center gap-0.5 transition-colors cursor-pointer border-l border-white/15 shrink-0"
              >
                {modeIcon}
                <ChevronDown className="w-3 h-3" />
              </button>
            </div>
          )}

          {/* Screenshots / Expand Gallery Button */}
          <button
            onClick={() => {
              setOpenMenu("none");
              void api.openWindow("gallery");
            }}
            title={`View All Screenshots (${count} total: ${counts.pass} Pass, ${counts.fail} Fail, ${counts.blocked} Blocked)`}
            className="h-8 px-2.5 rounded-xl bg-slate-100/90 dark:bg-white/[0.08] hover:bg-slate-200/80 dark:hover:bg-white/15 flex items-center gap-1.5 transition-colors cursor-pointer shrink-0 border border-slate-200/80 dark:border-white/10"
          >
            <Images className="w-3.5 h-3.5 text-blue-600 dark:text-blue-400 shrink-0" />
            {!collapsed && <span className="text-[11px] font-semibold">Screenshots</span>}
            <span className="text-[11px] font-bold tabular-nums px-1.5 py-0.5 rounded-md bg-white/90 dark:bg-black/35 leading-none">
              {count}
            </span>
            {!collapsed && (
              <span className="flex items-center gap-1 text-[10px] font-semibold tabular-nums border-l border-slate-300/70 dark:border-white/15 pl-1.5">
                <span className="text-emerald-600 dark:text-emerald-400">{counts.pass}P</span>
                <span className="text-rose-600 dark:text-rose-400">{counts.fail}F</span>
                <span className="text-amber-600 dark:text-amber-400">{counts.blocked}B</span>
              </span>
            )}
            <Maximize2 className="w-3 h-3 text-slate-400 shrink-0" />
          </button>

          {!collapsed && (
            <>
              {/* Active Test Case Switcher Pill */}
              <button
                onClick={() =>
                  setOpenMenu(openMenu === "testcase" ? "none" : "testcase")
                }
                disabled={!activeSession}
                title="Active test case (new captures auto-associate)"
                className={`h-8 max-w-[110px] px-2 rounded-xl text-[11px] font-medium flex items-center gap-1 transition-colors cursor-pointer border shrink-0 overflow-hidden ${
                  activeTc
                    ? "bg-blue-500/10 border-blue-500/25 text-blue-700 dark:text-blue-300"
                    : "bg-slate-100/80 dark:bg-white/[0.06] border-transparent text-slate-500 dark:text-slate-400 hover:bg-slate-200/70 dark:hover:bg-white/10"
                }`}
              >
                <Layers className="w-3 h-3 shrink-0" />
                <span className="truncate">
                  {activeTc ? activeTc.code : "No TC"}
                </span>
                <ChevronDown className="w-3 h-3 shrink-0 opacity-60" />
              </button>

              {/* Pause */}
              {!isPaused && (
                <button
                  onClick={() => {
                    setOpenMenu("none");
                    void triggerTogglePause();
                  }}
                  disabled={!activeSession}
                  title="Pause session"
                  className="h-8 w-8 rounded-xl hover:bg-slate-100 dark:hover:bg-white/10 text-slate-600 dark:text-slate-300 flex items-center justify-center transition-colors cursor-pointer shrink-0"
                >
                  <Pause className="w-3.5 h-3.5" />
                </button>
              )}

              {/* Export */}
              <button
                onClick={() => {
                  setOpenMenu("none");
                  void triggerExport();
                }}
                disabled={isExporting || count === 0}
                title={`Export Excel report (${config?.shortcuts.exportReport ?? ""})`}
                className="h-8 px-2.5 rounded-xl bg-emerald-600/10 hover:bg-emerald-600/20 disabled:opacity-35 text-emerald-700 dark:text-emerald-400 text-[11px] font-semibold flex items-center gap-1 transition-colors cursor-pointer shrink-0"
              >
                <FileSpreadsheet className="w-3.5 h-3.5 shrink-0" />
                <span>Export</span>
              </button>
            </>
          )}

          {/* Theme Toggle + More + Collapse/Expand + Minimize */}
          <div className="flex items-center gap-0.5 pl-1 border-l border-slate-200 dark:border-white/10 shrink-0">
            <ThemeToggleButton className="h-7 w-7 shrink-0" />
            <button
              onClick={() => setOpenMenu(openMenu === "more" ? "none" : "more")}
              title="More actions"
              className={`h-7 w-7 rounded-lg flex items-center justify-center transition-colors cursor-pointer shrink-0 ${
                openMenu === "more"
                  ? "bg-slate-200 dark:bg-white/15"
                  : "hover:bg-slate-100 dark:hover:bg-white/10 text-slate-600 dark:text-slate-300"
              }`}
            >
              <MoreHorizontal className="w-4 h-4" />
            </button>
            <button
              onClick={() => {
                setOpenMenu("none");
                void updateConfig({ toolbarCollapsed: !collapsed });
              }}
              title={collapsed ? "Expand toolbar" : "Collapse toolbar"}
              className="h-7 w-6 rounded-md hover:bg-slate-100 dark:hover:bg-white/10 flex items-center justify-center text-slate-500 dark:text-slate-400 cursor-pointer shrink-0"
            >
              {collapsed ? (
                <ChevronRight className="w-3.5 h-3.5" />
              ) : (
                <ChevronLeft className="w-3.5 h-3.5" />
              )}
            </button>
            <button
              onClick={() => {
                setOpenMenu("none");
                void api.hideToolbarToTray();
              }}
              title="Minimize to Tray / Menu Bar"
              className="h-7 w-6 rounded-md hover:bg-slate-100 dark:hover:bg-white/10 flex items-center justify-center text-slate-500 dark:text-slate-400 cursor-pointer shrink-0"
            >
              <Minus className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>

        {/* Mode Selection Popover */}
        {openMenu === "mode" && (
          <div className="mt-1.5 toolbar-glass rounded-xl p-2 text-xs animate-pop flex flex-col gap-1 min-w-[260px]">
            <div className="px-2 py-1 text-[10px] font-semibold uppercase tracking-wider text-slate-400">
              Capture Mode
            </div>
            {(
              [
                { id: "full_screen", label: "Full Screen", icon: Monitor },
                { id: "active_window", label: "Active Window", icon: AppWindow },
                { id: "region", label: "Selected Region", icon: Crop },
              ] as const
            ).map((item) => {
              const Icon = item.icon;
              const active = mode === item.id;
              return (
                <button
                  key={item.id}
                  onClick={() => void handleModeSelect(item.id)}
                  className={`w-full px-2.5 py-1.5 rounded-lg flex items-center justify-between transition-colors cursor-pointer ${
                    active
                      ? "bg-blue-600 text-white"
                      : "hover:bg-slate-100 dark:hover:bg-white/10"
                  }`}
                >
                  <span className="flex items-center gap-2 font-medium">
                    <Icon className="w-3.5 h-3.5" />
                    {item.label}
                  </span>
                  {active && <span className="text-[10px] opacity-85">Active</span>}
                </button>
              );
            })}

            {monitors.length > 0 && (
              <>
                <div className="my-1 border-t border-slate-200 dark:border-white/10" />
                <div className="px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wider text-slate-400">
                  Target Display
                </div>
                <div className="max-h-24 overflow-y-auto flex flex-col gap-0.5">
                  <button
                    onClick={() => {
                      setOpenMenu("none");
                      void updateConfig({ selectedMonitorId: null });
                    }}
                    className={`w-full px-2.5 py-1.5 rounded-lg text-left flex items-center justify-between cursor-pointer ${
                      config?.selectedMonitorId === null
                        ? "bg-slate-200/80 dark:bg-white/15 font-medium"
                        : "hover:bg-slate-100 dark:hover:bg-white/10"
                    }`}
                  >
                    <span>Primary Display</span>
                  </button>
                  {monitors.map((m) => (
                    <button
                      key={m.id}
                      onClick={() => {
                        setOpenMenu("none");
                        void updateConfig({ selectedMonitorId: m.id });
                      }}
                      className={`w-full px-2.5 py-1.5 rounded-lg text-left flex items-center justify-between cursor-pointer ${
                        config?.selectedMonitorId === m.id
                          ? "bg-slate-200/80 dark:bg-white/15 font-medium"
                          : "hover:bg-slate-100 dark:hover:bg-white/10"
                      }`}
                    >
                      <span className="truncate">
                        {m.name} ({m.width}×{m.height})
                      </span>
                      {m.isPrimary && (
                        <span className="text-[10px] text-slate-400 ml-2">Main</span>
                      )}
                    </button>
                  ))}
                </div>
              </>
            )}
          </div>
        )}

        {/* Test Case Quick Switcher Popover */}
        {openMenu === "testcase" && (
          <div className="mt-1.5 toolbar-glass rounded-xl p-2 text-xs animate-pop flex flex-col gap-1.5 min-w-[280px]">
            <div className="px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wider text-slate-400">
              Active Test Case (Auto-tag captures)
            </div>
            <div className="max-h-36 overflow-y-auto flex flex-col gap-0.5">
              <button
                onClick={() => {
                  setOpenMenu("none");
                  void setActiveTestCase(null);
                }}
                className={`w-full px-2.5 py-1.5 rounded-lg text-left flex items-center justify-between cursor-pointer ${
                  !activeTc
                    ? "bg-blue-600 text-white"
                    : "hover:bg-slate-100 dark:hover:bg-white/10"
                }`}
              >
                <span>Unassigned (No active test case)</span>
              </button>
              {testCases.map((tc) => (
                <button
                  key={tc.id}
                  onClick={() => {
                    setOpenMenu("none");
                    void setActiveTestCase(tc.id);
                  }}
                  className={`w-full px-2.5 py-1.5 rounded-lg text-left flex items-center justify-between cursor-pointer ${
                    activeTc?.id === tc.id
                      ? "bg-blue-600 text-white"
                      : "hover:bg-slate-100 dark:hover:bg-white/10"
                  }`}
                >
                  <span className="truncate">
                    <span className="font-mono opacity-80 mr-1.5">{tc.code}</span>
                    {tc.name}
                  </span>
                  <span className="text-[10px] opacity-75 ml-2">{tc.screenshotCount}</span>
                </button>
              ))}
            </div>

            <form
              onSubmit={handleCreateQuickTc}
              className="flex items-center gap-1.5 pt-1 border-t border-slate-200 dark:border-white/10"
            >
              <input
                type="text"
                value={newTcName}
                onChange={(e) => setNewTcName(e.target.value)}
                placeholder="New test case name..."
                className="flex-1 h-7 px-2 rounded-lg text-xs surface-elevated focus:outline-none"
              />
              <button
                type="submit"
                className="h-7 px-2.5 rounded-lg bg-blue-600 hover:bg-blue-700 text-white text-[11px] font-semibold flex items-center gap-1 cursor-pointer"
              >
                <Plus className="w-3 h-3" /> Add
              </button>
            </form>
          </div>
        )}

        {/* More Actions Popover */}
        {openMenu === "more" && (
          <div className="mt-1.5 toolbar-glass rounded-xl p-2 text-xs animate-pop flex flex-col gap-1 min-w-[290px]">
            {activeSession && (
              <div className="px-2.5 py-1.5 rounded-lg bg-slate-100/80 dark:bg-white/5 mb-0.5 flex items-center justify-between gap-2">
                <div className="min-w-0">
                  <div className="font-semibold truncate text-[12px]">
                    {activeSession.projectName}
                  </div>
                  <div className="text-[11px] text-slate-500 dark:text-slate-400 truncate">
                    {activeSession.environment} • {activeSession.name}
                  </div>
                </div>
                <span className="text-[10px] font-mono text-slate-400 shrink-0">
                  {counts.pass}P / {counts.fail}F / {counts.blocked}B
                </span>
              </div>
            )}

            <button
              onClick={() => {
                setOpenMenu("none");
                void api.openWindow("gallery");
              }}
              className="w-full px-2.5 py-1.5 rounded-lg hover:bg-slate-100 dark:hover:bg-white/10 flex items-center justify-between cursor-pointer"
            >
              <span className="flex items-center gap-2 font-medium">
                <Images className="w-3.5 h-3.5 text-blue-500" /> View All Screenshots
              </span>
              <span className="text-[10px] text-slate-400">{count} items</span>
            </button>

            <button
              onClick={() => {
                setOpenMenu("none");
                void triggerUndo();
              }}
              disabled={count === 0 || isPaused}
              className="w-full px-2.5 py-1.5 rounded-lg hover:bg-slate-100 dark:hover:bg-white/10 disabled:opacity-40 flex items-center justify-between cursor-pointer"
            >
              <span className="flex items-center gap-2">
                <Undo2 className="w-3.5 h-3.5" /> Undo Last Capture
              </span>
              <span className="kbd-chip">⌘/Ctrl+Z</span>
            </button>

            {collapsed && (
              <>
                <button
                  onClick={() => {
                    setOpenMenu("none");
                    void triggerTogglePause();
                  }}
                  className="w-full px-2.5 py-1.5 rounded-lg hover:bg-slate-100 dark:hover:bg-white/10 flex items-center gap-2 cursor-pointer"
                >
                  {isPaused ? <Play className="w-3.5 h-3.5" /> : <Pause className="w-3.5 h-3.5" />}
                  {isPaused ? "Resume Session" : "Pause Session"}
                </button>
                <button
                  onClick={() => {
                    setOpenMenu("none");
                    void triggerExport();
                  }}
                  disabled={isExporting || count === 0}
                  className="w-full px-2.5 py-1.5 rounded-lg hover:bg-slate-100 dark:hover:bg-white/10 disabled:opacity-40 flex items-center gap-2 text-emerald-700 dark:text-emerald-400 cursor-pointer"
                >
                  <FileSpreadsheet className="w-3.5 h-3.5" /> Export Excel Report
                </button>
              </>
            )}

            <button
              onClick={() => {
                setOpenMenu("none");
                void api.openWindow("session");
              }}
              className="w-full px-2.5 py-1.5 rounded-lg hover:bg-slate-100 dark:hover:bg-white/10 flex items-center gap-2 cursor-pointer"
            >
              <FolderSync className="w-3.5 h-3.5" /> Switch / New Session
            </button>

            <button
              onClick={() => {
                setOpenMenu("none");
                void api.openWindow("settings");
              }}
              className="w-full px-2.5 py-1.5 rounded-lg hover:bg-slate-100 dark:hover:bg-white/10 flex items-center gap-2 cursor-pointer"
            >
              <Settings className="w-3.5 h-3.5" /> Settings, OCR & Shortcuts
            </button>

            <div className="my-0.5 border-t border-slate-200 dark:border-white/10" />

            <button
              onClick={() => void api.quitApp()}
              className="w-full px-2.5 py-1.5 rounded-lg hover:bg-rose-500/10 text-rose-600 dark:text-rose-400 flex items-center gap-2 cursor-pointer"
            >
              <Power className="w-3.5 h-3.5" /> Quit SnapTest
            </button>
          </div>
        )}

        {/* Subtle Thumbnail Pop & Confirmation Animation */}
        {openMenu === "none" && recentCaptureAnim && (
          <div className="mt-1.5 toolbar-glass rounded-xl px-2.5 py-1.5 text-xs animate-thumb-pop flex items-center justify-between gap-2.5 border-emerald-500/35">
            <div className="flex items-center gap-2.5 min-w-0">
              <img
                src={fileToAssetUrl(
                  recentCaptureAnim.thumbnailPath || recentCaptureAnim.filePath
                )}
                alt={recentCaptureAnim.screenshotUid}
                className="w-12 h-8 rounded-md object-cover border border-slate-200 dark:border-white/15 shrink-0 cursor-pointer"
                onClick={() => void api.openWindow("preview", recentCaptureAnim.id)}
              />
              <CheckCircle2 className="w-4 h-4 text-emerald-500 shrink-0" />
              <div className="min-w-0">
                <div className="font-semibold text-[11px] flex items-center gap-1.5">
                  <span>Screenshot captured</span>
                  <span className="font-mono text-slate-500 dark:text-slate-400">
                    {recentCaptureAnim.screenshotUid}
                  </span>
                </div>
                {recentCaptureAnim.duplicateOfUid && (
                  <div className="text-[10px] text-amber-600 dark:text-amber-400 flex items-center gap-1">
                    <CopyCheck className="w-3 h-3" />
                    Possible duplicate of {recentCaptureAnim.duplicateOfUid}
                  </div>
                )}
              </div>
            </div>

            <div className="flex items-center gap-1.5 shrink-0">
              <button
                onClick={() => void api.openWindow("preview", recentCaptureAnim.id)}
                className="px-2 py-1 rounded-lg bg-blue-600 hover:bg-blue-700 text-white text-[10px] font-semibold flex items-center gap-1 cursor-pointer"
              >
                <Eye className="w-3 h-3" /> Preview
              </button>
              <button
                onClick={() => void api.openWindow("post-capture", recentCaptureAnim.id)}
                className="px-2 py-1 rounded-lg bg-slate-100 dark:bg-white/10 hover:bg-slate-200 dark:hover:bg-white/15 text-[10px] font-medium cursor-pointer"
              >
                Review
              </button>
            </div>
          </div>
        )}

        {/* Non-intrusive Toast when no capture anim is showing */}
        {openMenu === "none" && !recentCaptureAnim && toast && (
          <div
            className={`mt-1.5 toolbar-glass rounded-xl px-3 py-1.5 text-xs animate-pop flex items-center justify-between gap-2 ${
              toast.kind === "error"
                ? "border-rose-500/40"
                : toast.kind === "warning"
                  ? "border-amber-500/40"
                  : "border-emerald-500/30"
            }`}
          >
            <div className="min-w-0 flex items-center gap-2">
              <span
                className={`w-1.5 h-1.5 rounded-full shrink-0 ${
                  toast.kind === "error"
                    ? "bg-rose-500"
                    : toast.kind === "warning"
                      ? "bg-amber-500"
                      : toast.kind === "info"
                        ? "bg-blue-500"
                        : "bg-emerald-500"
                }`}
              />
              <span className="font-medium truncate">{toast.title}</span>
              {toast.detail && (
                <span className="text-[11px] text-slate-500 dark:text-slate-400 truncate">
                  {toast.detail}
                </span>
              )}
            </div>
            {toast.actionLabel && (
              <button
                onClick={() => void handleToastAction()}
                className="px-2 py-0.5 rounded-md bg-blue-600 text-white text-[11px] font-medium shrink-0 hover:bg-blue-700 cursor-pointer"
              >
                {toast.actionLabel}
              </button>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
