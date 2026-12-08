import { invoke } from "@tauri-apps/api/core";
import {
  AlertTriangle,
  CheckCircle2,
  FolderOpen,
  HardDrive,
  Keyboard,
  Monitor,
  Palette,
  RotateCcw,
  ShieldCheck,
  Sparkles,
} from "lucide-react";
import { useEffect, useState } from "react";
import { api } from "../api/tauri";
import { useAppStore } from "../store/useAppStore";
import type {
  CaptureMode,
  OcrEnginePreference,
  ShortcutConfig,
  StorageStats,
  ThemePreference,
} from "../types";
import { formatBytes } from "../utils/format";

function keyEventToShortcutString(e: React.KeyboardEvent): string | null {
  const ignored = ["Control", "Shift", "Alt", "Meta"];
  if (ignored.includes(e.key)) return null;

  const mods: string[] = [];
  if (e.metaKey) mods.push("Command");
  if (e.ctrlKey) mods.push("Control");
  if (e.altKey) mods.push("Alt");
  if (e.shiftKey) mods.push("Shift");

  if (mods.length === 0) return null;

  let key = e.key.length === 1 ? e.key.toUpperCase() : e.key;
  if (key === " ") key = "Space";
  return [...mods, key].join("+");
}

export function SettingsWindow() {
  const { config, monitors, permission, updateConfig, refreshMonitorsAndPerm } = useAppStore();
  const [storage, setStorage] = useState<StorageStats | null>(null);
  const [shortcuts, setShortcuts] = useState<ShortcutConfig>({
    capture: "",
    openGallery: "",
    exportReport: "",
  });
  const [recordingField, setRecordingField] = useState<keyof ShortcutConfig | null>(null);
  const [shortcutError, setShortcutError] = useState<string | null>(null);
  const [shortcutSaved, setShortcutSaved] = useState(false);

  useEffect(() => {
    api
      .getStorageStats()
      .then(setStorage)
      .catch(() => {});
    void refreshMonitorsAndPerm();
  }, [refreshMonitorsAndPerm]);

  useEffect(() => {
    if (config) {
      setShortcuts(config.shortcuts);
    }
  }, [config]);

  const handleSaveShortcuts = async (next: ShortcutConfig) => {
    setShortcutError(null);
    setShortcutSaved(false);
    try {
      await updateConfig({ shortcuts: next });
      setShortcutSaved(true);
      setTimeout(() => setShortcutSaved(false), 2000);
    } catch (err: unknown) {
      const msg = (err as { message?: string })?.message || String(err);
      setShortcutError(msg);
    }
  };

  const handleResetShortcuts = async () => {
    const isMac =
      permission?.platform === "macos" || navigator.platform.toLowerCase().includes("mac");
    const mod = isMac ? "Command" : "Control";
    const defaults: ShortcutConfig = {
      capture: `${mod}+Shift+S`,
      openGallery: `${mod}+Shift+G`,
      exportReport: `${mod}+Shift+E`,
    };
    setShortcuts(defaults);
    await handleSaveShortcuts(defaults);
  };

  if (!config) {
    return (
      <div className="surface-panel h-full w-full flex items-center justify-center text-xs text-slate-400">
        Loading settings...
      </div>
    );
  }

  return (
    <div className="surface-panel h-full w-full overflow-y-auto p-5 flex flex-col gap-4 text-xs">
      <div>
        <h1 className="text-base font-semibold tracking-tight">Settings</h1>
        <p className="text-[11px] text-slate-500 dark:text-slate-400">
          Configure post-capture workflow, offline OCR automation, shortcuts, and storage.
        </p>
      </div>

      {/* Theme */}
      <section className="rounded-xl surface-elevated p-3.5 flex flex-col gap-2.5">
        <div className="flex items-center gap-2 font-semibold">
          <Palette className="w-4 h-4 text-blue-500" />
          Appearance
        </div>
        <div className="grid grid-cols-3 gap-2">
          {(
            [
              { id: "system" as ThemePreference, label: "System" },
              { id: "light" as ThemePreference, label: "White (Light)" },
              { id: "dark" as ThemePreference, label: "Dark" },
            ] as const
          ).map((t) => (
            <button
              key={t.id}
              onClick={() => void updateConfig({ theme: t.id })}
              className={`h-8 rounded-lg font-medium border transition-colors cursor-pointer ${
                config.theme === t.id
                  ? "bg-blue-600 text-white border-blue-600"
                  : "surface-panel border-slate-200 dark:border-white/10 hover:bg-slate-100 dark:hover:bg-white/5"
              }`}
            >
              {t.label}
            </button>
          ))}
        </div>
      </section>

      {/* Workflow & Smart Automation */}
      <section className="rounded-xl surface-elevated p-3.5 flex flex-col gap-3">
        <div className="flex items-center gap-2 font-semibold">
          <Sparkles className="w-4 h-4 text-blue-500" />
          Workflow & Smart Automation (100% Offline)
        </div>

        <label className="flex items-center justify-between gap-3 cursor-pointer">
          <div>
            <div className="font-medium text-slate-700 dark:text-slate-200">
              Show immediate post-capture review panel
            </div>
            <div className="text-[11px] text-slate-400">
              Disable to capture silently in the background without opening the quick-review card.
            </div>
          </div>
          <input
            type="checkbox"
            checked={config.postCapturePanelEnabled}
            onChange={(e) =>
              void updateConfig({ postCapturePanelEnabled: e.target.checked })
            }
            className="w-4 h-4 accent-blue-600 shrink-0"
          />
        </label>

        <label className="flex items-center justify-between gap-3 cursor-pointer">
          <div>
            <div className="font-medium text-slate-700 dark:text-slate-200">
              Smart OCR description suggestions
            </div>
            <div className="text-[11px] text-slate-400">
              Runs local OCR asynchronously after saving to suggest readable descriptions.
            </div>
          </div>
          <input
            type="checkbox"
            checked={config.ocrEnabled}
            onChange={(e) => void updateConfig({ ocrEnabled: e.target.checked })}
            className="w-4 h-4 accent-blue-600 shrink-0"
          />
        </label>

        {config.ocrEnabled && (
          <div className="flex items-center justify-between gap-3 pl-3 border-l-2 border-blue-500/30">
            <span className="text-[11px] text-slate-500 dark:text-slate-400">
              Local OCR Engine
            </span>
            <select
              value={config.ocrEngine}
              onChange={(e) =>
                void updateConfig({ ocrEngine: e.target.value as OcrEnginePreference })
              }
              className="h-8 px-2 rounded-lg text-[11px] surface-panel border border-slate-200 dark:border-white/10"
            >
              <option value="auto">Auto (Tesseract / OS Native)</option>
              <option value="native">OS Native Offline OCR</option>
              <option value="tesseract">Tesseract CLI</option>
            </select>
          </div>
        )}

        <label className="flex items-center justify-between gap-3 cursor-pointer">
          <div>
            <div className="font-medium text-slate-700 dark:text-slate-200">
              Detect near-duplicate screenshots
            </div>
            <div className="text-[11px] text-slate-400">
              Shows a non-blocking warning if a capture closely matches a recent screenshot.
            </div>
          </div>
          <input
            type="checkbox"
            checked={config.detectDuplicates}
            onChange={(e) => void updateConfig({ detectDuplicates: e.target.checked })}
            className="w-4 h-4 accent-blue-600 shrink-0"
          />
        </label>

        <label className="flex items-center justify-between gap-3 cursor-pointer">
          <div>
            <div className="font-medium text-slate-700 dark:text-slate-200">
              Capture active browser URL when available
            </div>
            <div className="text-[11px] text-slate-400">
              Records the active tab URL from supported browsers alongside the app name.
            </div>
          </div>
          <input
            type="checkbox"
            checked={config.captureBrowserUrl}
            onChange={(e) => void updateConfig({ captureBrowserUrl: e.target.checked })}
            className="w-4 h-4 accent-blue-600 shrink-0"
          />
        </label>
      </section>

      {/* Capture Defaults */}
      <section className="rounded-xl surface-elevated p-3.5 flex flex-col gap-3">
        <div className="flex items-center gap-2 font-semibold">
          <Monitor className="w-4 h-4 text-blue-500" />
          Capture Preferences
        </div>

        <div className="grid grid-cols-2 gap-3">
          <div>
            <label className="block text-[11px] text-slate-500 dark:text-slate-400 mb-1">
              Default Capture Mode
            </label>
            <select
              value={config.defaultCaptureMode}
              onChange={(e) =>
                void updateConfig({ defaultCaptureMode: e.target.value as CaptureMode })
              }
              className="w-full h-8 px-2 rounded-lg surface-panel border border-slate-200 dark:border-white/10"
            >
              <option value="full_screen">Full Screen</option>
              <option value="active_window">Active Window</option>
              <option value="region">Selected Region</option>
            </select>
          </div>

          <div>
            <label className="block text-[11px] text-slate-500 dark:text-slate-400 mb-1">
              Target Display
            </label>
            <select
              value={config.selectedMonitorId ?? ""}
              onChange={(e) =>
                void updateConfig({
                  selectedMonitorId: e.target.value ? Number(e.target.value) : null,
                })
              }
              className="w-full h-8 px-2 rounded-lg surface-panel border border-slate-200 dark:border-white/10"
            >
              <option value="">Primary Display</option>
              {monitors.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.name} ({m.width}×{m.height})
                </option>
              ))}
            </select>
          </div>
        </div>
      </section>

      {/* Global Shortcuts */}
      <section className="rounded-xl surface-elevated p-3.5 flex flex-col gap-3">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2 font-semibold">
            <Keyboard className="w-4 h-4 text-blue-500" />
            Global Keyboard Shortcuts
          </div>
          <button
            onClick={() => void handleResetShortcuts()}
            className="text-[11px] text-slate-500 hover:text-slate-800 dark:hover:text-slate-200 flex items-center gap-1 cursor-pointer"
          >
            <RotateCcw className="w-3 h-3" /> Reset Defaults
          </button>
        </div>

        {(
          [
            { key: "capture", label: "Capture Screenshot" },
            { key: "openGallery", label: "Open Gallery" },
            { key: "exportReport", label: "Export Excel Report" },
          ] as const
        ).map((row) => {
          const isRec = recordingField === row.key;
          return (
            <div key={row.key} className="flex items-center justify-between gap-3">
              <span className="text-slate-600 dark:text-slate-300">{row.label}</span>
              <input
                type="text"
                readOnly
                value={isRec ? "Press shortcut keys..." : shortcuts[row.key]}
                onFocus={() => setRecordingField(row.key)}
                onBlur={() => setRecordingField(null)}
                onKeyDown={(e) => {
                  e.preventDefault();
                  if (e.key === "Escape") {
                    setRecordingField(null);
                    return;
                  }
                  const combo = keyEventToShortcutString(e);
                  if (combo) {
                    const next = { ...shortcuts, [row.key]: combo };
                    setShortcuts(next);
                    setRecordingField(null);
                    void handleSaveShortcuts(next);
                  }
                }}
                className={`w-48 h-8 px-2.5 rounded-lg text-center font-mono text-[11px] border cursor-pointer focus:outline-none ${
                  isRec
                    ? "border-blue-500 bg-blue-500/10 text-blue-600 dark:text-blue-300"
                    : "surface-panel border-slate-200 dark:border-white/10"
                }`}
                title="Click and press desired shortcut combination"
              />
            </div>
          );
        })}

        <div className="text-[11px] text-slate-400 pt-1 border-t border-slate-200/70 dark:border-white/10">
          In-app shortcuts when SnapTest is focused: <span className="kbd-chip">Space</span> Capture •{" "}
          <span className="kbd-chip">P</span> Pass • <span className="kbd-chip">F</span> Fail •{" "}
          <span className="kbd-chip">B</span> Blocked • <span className="kbd-chip">N</span> Not Tested •{" "}
          <span className="kbd-chip">⌘/Ctrl+Z</span> Undo
        </div>

        {shortcutError && (
          <div className="text-[11px] text-rose-600 dark:text-rose-400 bg-rose-500/10 rounded-lg px-2.5 py-1.5">
            {shortcutError}
          </div>
        )}
        {shortcutSaved && (
          <div className="text-[11px] text-emerald-600 dark:text-emerald-400">
            Shortcuts updated and registered.
          </div>
        )}
      </section>

      {/* Permissions */}
      <section className="rounded-xl surface-elevated p-3.5 flex flex-col gap-2.5">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2 font-semibold">
            <ShieldCheck className="w-4 h-4 text-blue-500" />
            Platform Capture Permissions
          </div>
          {permission?.granted ? (
            <span className="inline-flex items-center gap-1 text-[11px] text-emerald-600 dark:text-emerald-400 font-medium">
              <CheckCircle2 className="w-3.5 h-3.5" /> Granted
            </span>
          ) : (
            <span className="inline-flex items-center gap-1 text-[11px] text-amber-600 dark:text-amber-400 font-medium">
              <AlertTriangle className="w-3.5 h-3.5" /> Action Needed
            </span>
          )}
        </div>

        <p className="text-[11px] text-slate-500 dark:text-slate-400 leading-relaxed">
          {permission?.message}
        </p>

        {!permission?.granted && (
          <div className="flex flex-wrap items-center gap-2">
            <button
              onClick={async () => {
                await invoke("request_capture_permission");
                await refreshMonitorsAndPerm();
              }}
              className="px-3 py-1.5 rounded-lg bg-blue-600 text-white text-[11px] font-semibold hover:bg-blue-700 cursor-pointer"
            >
              Request Permission
            </button>
            <button
              onClick={() => void api.openPrivacySettings()}
              className="px-3 py-1.5 rounded-lg surface-panel border border-slate-200 dark:border-white/10 text-[11px] font-medium cursor-pointer"
            >
              Open Privacy Settings
            </button>
            <button
              onClick={() => void api.relaunchApp()}
              className="px-3 py-1.5 rounded-lg surface-panel border border-slate-200 dark:border-white/10 text-[11px] font-medium cursor-pointer"
            >
              Restart SnapTest
            </button>
            <button
              onClick={() => void refreshMonitorsAndPerm()}
              className="px-3 py-1.5 rounded-lg text-slate-500 hover:text-slate-800 dark:hover:text-slate-200 text-[11px] font-medium cursor-pointer"
            >
              Re-check
            </button>
          </div>
        )}
      </section>

      {/* Local Storage */}
      <section className="rounded-xl surface-elevated p-3.5 flex flex-col gap-2.5">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2 font-semibold">
            <HardDrive className="w-4 h-4 text-blue-500" />
            Offline Storage
          </div>
          <button
            onClick={() => void api.openDataFolder()}
            className="px-2.5 py-1 rounded-lg surface-panel border border-slate-200 dark:border-white/10 hover:bg-slate-100 dark:hover:bg-white/5 text-[11px] font-medium flex items-center gap-1 cursor-pointer"
          >
            <FolderOpen className="w-3.5 h-3.5" /> Open Folder
          </button>
        </div>

        {storage && (
          <>
            <div className="font-mono text-[11px] text-slate-500 dark:text-slate-400 break-all">
              {storage.dataDir}
            </div>
            <div className="flex items-center gap-4 text-[11px]">
              <span>
                Used by SnapTest: <strong>{formatBytes(storage.totalBytesUsed)}</strong>
              </span>
              <span>
                Free Disk Space: <strong>{formatBytes(storage.availableDiskBytes)}</strong>
              </span>
            </div>
            {storage.lowDiskWarning && (
              <div className="text-[11px] text-amber-600 dark:text-amber-400 bg-amber-500/10 rounded-lg px-2.5 py-1.5">
                Low disk space detected (&lt; 500 MB remaining). Free up space or export and clean old sessions.
              </div>
            )}
          </>
        )}
      </section>
    </div>
  );
}
