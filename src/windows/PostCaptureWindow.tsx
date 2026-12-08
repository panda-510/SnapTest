import { listen } from "@tauri-apps/api/event";
import {
  AlertCircle,
  Check,
  CheckCircle2,
  CopyCheck,
  ExternalLink,
  Sparkles,
  X,
} from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, fileToAssetUrl } from "../api/tauri";
import { useAppStore } from "../store/useAppStore";
import type { OcrReadyPayload, ScreenshotItem, ScreenshotStatus } from "../types";
import { formatShortTime, isMacPlatform, isTypingElement } from "../utils/format";

export function PostCaptureWindow() {
  const { testCases, setActiveTestCase } = useAppStore();

  const initialId = useMemo(() => {
    const params = new URLSearchParams(window.location.search);
    return params.get("screenshotId");
  }, []);

  const [screenshotId, setScreenshotId] = useState<string | null>(initialId);
  const [item, setItem] = useState<ScreenshotItem | null>(null);
  const [description, setDescription] = useState("");
  const [userEditedDesc, setUserEditedDesc] = useState(false);
  const [saving, setSaving] = useState(false);
  const descRef = useRef<HTMLTextAreaElement>(null);

  const loadItem = useCallback(async (id: string) => {
    const fetched = await api.getScreenshot(id);
    if (fetched) {
      setItem(fetched);
      setDescription(fetched.description);
      setUserEditedDesc(Boolean(fetched.description));
    }
  }, []);

  useEffect(() => {
    if (screenshotId) {
      void loadItem(screenshotId);
    }
  }, [screenshotId, loadItem]);

  useEffect(() => {
    const unlistenSelect = listen<string>("snaptest://post-capture-select", (ev) => {
      setScreenshotId(ev.payload);
      setUserEditedDesc(false);
    });

    const unlistenOcr = listen<OcrReadyPayload>("snaptest://ocr-ready", (ev) => {
      setItem((prev) => {
        if (!prev || prev.id !== ev.payload.screenshotId) return prev;
        return {
          ...prev,
          suggestedDescription: ev.payload.suggestedDescription,
          ocrStatus: ev.payload.ocrStatus,
        };
      });
    });

    return () => {
      unlistenSelect.then((u) => u()).catch(() => {});
      unlistenOcr.then((u) => u()).catch(() => {});
    };
  }, []);

  const handleStatusChange = useCallback(
    async (status: ScreenshotStatus) => {
      if (!item) return;
      setItem((prev) => (prev ? { ...prev, status } : prev));
      const updated = await api.updateScreenshot({
        id: item.id,
        status,
        description,
      });
      setItem(updated);
    },
    [item, description]
  );

  const handleSaveAndContinue = useCallback(async () => {
    if (!item || saving) return;
    setSaving(true);
    try {
      await api.updateScreenshot({
        id: item.id,
        description,
      });
      await api.dismissPostCapture();
    } finally {
      setSaving(false);
    }
  }, [item, description, saving]);

  const handleDismiss = useCallback(async () => {
    // Save any typed description silently before hiding; never delete screenshot
    if (item && userEditedDesc && description !== item.description) {
      await api.updateScreenshot({ id: item.id, description }).catch(() => {});
    }
    await api.dismissPostCapture();
  }, [item, userEditedDesc, description]);

  // Keyboard-first workflow: P, F, B, N, Enter, Escape
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        void handleDismiss();
        return;
      }

      if ((e.metaKey || e.ctrlKey) && e.key === "Enter") {
        e.preventDefault();
        void handleSaveAndContinue();
        return;
      }

      if (isTypingElement(e.target)) {
        return;
      }

      if (e.key === "Enter") {
        e.preventDefault();
        void handleSaveAndContinue();
        return;
      }

      const k = e.key.toLowerCase();
      if (k === "p") {
        e.preventDefault();
        void handleStatusChange("Pass");
      } else if (k === "f") {
        e.preventDefault();
        void handleStatusChange("Fail");
      } else if (k === "b") {
        e.preventDefault();
        void handleStatusChange("Blocked");
      } else if (k === "n") {
        e.preventDefault();
        void handleStatusChange("Not Tested");
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [handleStatusChange, handleSaveAndContinue, handleDismiss]);

  if (!item) {
    return (
      <div className="w-full h-full p-2 bg-transparent">
        <div className="toolbar-glass w-full h-full rounded-2xl flex items-center justify-center text-xs text-slate-400">
          Loading capture...
        </div>
      </div>
    );
  }

  const showSuggestion =
    Boolean(item.suggestedDescription) &&
    description.trim() !== item.suggestedDescription.trim();

  return (
    <div className="w-full h-full p-1.5 bg-transparent select-none animate-pop">
      <div className="toolbar-glass w-full h-full rounded-2xl flex flex-col overflow-hidden">
        {/* Draggable Top Header */}
        <div
          data-tauri-drag-region
          className="px-3.5 py-2.5 border-b border-slate-200/80 dark:border-white/10 flex items-center justify-between gap-2 cursor-grab active:cursor-grabbing"
        >
          <div className="flex items-center gap-2 min-w-0 pointer-events-none">
            <CheckCircle2 className="w-4 h-4 text-emerald-500 shrink-0" />
            <span className="text-xs font-semibold">Screenshot captured</span>
            <span className="font-mono text-[11px] px-1.5 py-0.5 rounded bg-slate-100 dark:bg-white/10 text-slate-700 dark:text-slate-200">
              {item.screenshotUid}
            </span>
            <span className="text-[11px] text-slate-400 truncate">
              {formatShortTime(item.capturedAt)}
            </span>
          </div>

          <button
            onClick={() => void handleDismiss()}
            title="Dismiss (Esc)"
            className="w-6 h-6 rounded-lg hover:bg-slate-200/70 dark:hover:bg-white/10 flex items-center justify-center text-slate-400 hover:text-slate-600 dark:hover:text-slate-200 cursor-pointer"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>

        {/* Body */}
        <div className="flex-1 p-3.5 flex flex-col gap-2.5 overflow-y-auto">
          {/* Thumbnail + Context Row */}
          <div className="flex items-start gap-3">
            <button
              onClick={() => void api.openWindow("preview", item.id)}
              title="Open full preview"
              className="relative w-28 h-[72px] rounded-xl overflow-hidden border border-slate-200 dark:border-white/10 bg-slate-100 dark:bg-black/40 shrink-0 group cursor-pointer"
            >
              <img
                src={fileToAssetUrl(item.thumbnailPath || item.filePath)}
                alt={item.screenshotUid}
                className="w-full h-full object-cover"
              />
              <div className="absolute inset-0 bg-black/40 opacity-0 group-hover:opacity-100 transition-opacity flex items-center justify-center">
                <ExternalLink className="w-3.5 h-3.5 text-white" />
              </div>
            </button>

            <div className="flex-1 min-w-0 flex flex-col gap-1.5">
              {item.appName && (
                <div className="text-[11px] font-medium text-slate-700 dark:text-slate-200 truncate">
                  {item.appName}
                </div>
              )}
              {item.browserUrl && (
                <div className="text-[10px] font-mono text-slate-400 truncate">
                  {item.browserUrl}
                </div>
              )}

              {/* Test Case quick selector */}
              <select
                value={item.testCaseId ?? ""}
                onChange={async (e) => {
                  const tcId = e.target.value || null;
                  const updated = await api.updateScreenshot({
                    id: item.id,
                    testCaseId: tcId,
                  });
                  setItem(updated);
                  await setActiveTestCase(tcId);
                }}
                className="h-7 px-2 rounded-lg text-[11px] surface-elevated focus:outline-none truncate"
              >
                <option value="">No Test Case</option>
                {testCases.map((tc) => (
                  <option key={tc.id} value={tc.id}>
                    {tc.code}: {tc.name}
                  </option>
                ))}
              </select>

              {item.duplicateOfUid && (
                <div className="inline-flex items-center gap-1 text-[10px] text-amber-600 dark:text-amber-400">
                  <CopyCheck className="w-3 h-3 shrink-0" />
                  <span>Similar to {item.duplicateOfUid}</span>
                </div>
              )}
            </div>
          </div>

          {/* Optional Description */}
          <div>
            <textarea
              ref={descRef}
              rows={2}
              value={description}
              onChange={(e) => {
                setDescription(e.target.value);
                setUserEditedDesc(true);
              }}
              onBlur={() => {
                if (item && description !== item.description) {
                  void api.updateScreenshot({ id: item.id, description });
                }
              }}
              placeholder="Add optional description or note..."
              className="w-full px-2.5 py-2 rounded-xl text-xs surface-elevated resize-none focus:outline-none focus:ring-2 focus:ring-blue-500/40"
            />

            {/* OCR Suggestion Banner */}
            {item.ocrStatus === "pending" && !item.suggestedDescription && (
              <div className="mt-1.5 flex items-center gap-1.5 text-[11px] text-slate-400">
                <Sparkles className="w-3 h-3 animate-pulse text-blue-500" />
                <span>Reading screen text offline...</span>
              </div>
            )}

            {showSuggestion && (
              <div className="mt-1.5 rounded-xl border border-blue-500/25 bg-blue-500/[0.06] px-2.5 py-1.5 flex items-start justify-between gap-2">
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-1 text-[10px] font-semibold uppercase tracking-wider text-blue-600 dark:text-blue-400">
                    <Sparkles className="w-3 h-3" />
                    Suggested description
                  </div>
                  <p className="text-[11px] text-slate-700 dark:text-slate-200 line-clamp-2 mt-0.5 leading-snug">
                    {item.suggestedDescription}
                  </p>
                </div>
                <button
                  type="button"
                  onClick={async () => {
                    const nextDesc = item.suggestedDescription;
                    setDescription(nextDesc);
                    setUserEditedDesc(true);
                    const updated = await api.updateScreenshot({
                      id: item.id,
                      description: nextDesc,
                    });
                    setItem(updated);
                  }}
                  className="px-2 py-1 rounded-lg bg-blue-600 hover:bg-blue-700 text-white text-[10px] font-semibold shrink-0 cursor-pointer"
                >
                  Use
                </button>
              </div>
            )}
          </div>

          {/* Pass / Fail / Blocked / Not Tested Buttons */}
          <div className="grid grid-cols-4 gap-1.5">
            {(
              [
                {
                  status: "Pass" as const,
                  key: "P",
                  active:
                    "bg-emerald-600 text-white border-emerald-600 shadow-sm",
                  idle: "surface-elevated hover:border-emerald-500/40 text-emerald-700 dark:text-emerald-400",
                },
                {
                  status: "Fail" as const,
                  key: "F",
                  active: "bg-rose-600 text-white border-rose-600 shadow-sm",
                  idle: "surface-elevated hover:border-rose-500/40 text-rose-700 dark:text-rose-400",
                },
                {
                  status: "Blocked" as const,
                  key: "B",
                  active: "bg-amber-600 text-white border-amber-600 shadow-sm",
                  idle: "surface-elevated hover:border-amber-500/40 text-amber-700 dark:text-amber-400",
                },
                {
                  status: "Not Tested" as const,
                  key: "N",
                  active:
                    "bg-slate-700 text-white border-slate-700 dark:bg-slate-200 dark:text-slate-900 shadow-sm",
                  idle: "surface-elevated hover:border-slate-400 text-slate-600 dark:text-slate-300",
                },
              ] as const
            ).map((btn) => {
              const isSelected = item.status === btn.status;
              return (
                <button
                  key={btn.status}
                  type="button"
                  onClick={() => void handleStatusChange(btn.status)}
                  className={`h-8 px-1.5 rounded-xl border text-[11px] font-semibold flex items-center justify-center gap-1 transition-all cursor-pointer ${
                    isSelected ? btn.active : btn.idle
                  }`}
                >
                  <span className="truncate">{btn.status}</span>
                  <span
                    className={`text-[9px] px-1 rounded font-mono ${
                      isSelected
                        ? "bg-white/20 text-current"
                        : "bg-slate-500/10 text-slate-400"
                    }`}
                  >
                    {btn.key}
                  </span>
                </button>
              );
            })}
          </div>
        </div>

        {/* Footer Actions */}
        <div className="px-3.5 py-2.5 border-t border-slate-200/80 dark:border-white/10 flex items-center justify-between gap-2 bg-slate-50/60 dark:bg-white/[0.02]">
          <button
            type="button"
            onClick={() => void handleDismiss()}
            className="h-8 px-3 rounded-lg text-xs font-medium text-slate-500 hover:text-slate-800 dark:text-slate-400 dark:hover:text-slate-200 hover:bg-slate-200/60 dark:hover:bg-white/10 flex items-center gap-1.5 cursor-pointer"
          >
            <span>Dismiss</span>
            <span className="kbd-chip">Esc</span>
          </button>

          <div className="flex items-center gap-1.5">
            {item.ocrStatus === "failed" && !item.suggestedDescription && (
              <span
                className="text-[10px] text-slate-400 flex items-center gap-1 mr-1"
                title="No readable screen text detected"
              >
                <AlertCircle className="w-3 h-3" />
              </span>
            )}
            <button
              type="button"
              onClick={() => void api.openWindow("preview", item.id)}
              className="h-8 px-2.5 rounded-lg surface-elevated hover:bg-slate-200/70 dark:hover:bg-white/10 text-xs font-medium flex items-center gap-1 cursor-pointer"
              title="Open full-size screenshot preview"
            >
              <ExternalLink className="w-3.5 h-3.5" />
              <span>Preview</span>
            </button>
            <button
              type="button"
              onClick={() => void handleSaveAndContinue()}
              disabled={saving}
              className="h-8 px-3.5 rounded-xl bg-blue-600 hover:bg-blue-700 text-white text-xs font-semibold flex items-center gap-1.5 shadow-sm transition-colors cursor-pointer"
              title={`Save & Continue (Enter or ${isMacPlatform() ? "Cmd" : "Ctrl"}+Enter)`}
            >
              <Check className="w-3.5 h-3.5" />
              <span>Save & Continue</span>
              <span className="text-[9px] px-1 py-0.5 rounded bg-white/20 font-mono">
                ↵
              </span>
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
