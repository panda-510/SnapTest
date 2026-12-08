import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  Camera,
  ChevronLeft,
  ChevronRight,
  CopyCheck,
  ExternalLink,
  Grid2X2,
  Maximize2,
  PanelRightClose,
  PanelRightOpen,
  Plus,
  Sparkles,
  Trash2,
  ZoomIn,
  ZoomOut,
} from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, fileToAssetUrl } from "../api/tauri";
import { ThemeToggleButton } from "../components/ThemeToggleButton";
import { useAppStore } from "../store/useAppStore";
import type { ScreenshotStatus } from "../types";
import {
  formatDateTime,
  isTypingElement,
  statusColorClasses,
  statusDotClass,
} from "../utils/format";

export function PreviewWindow() {
  const { screenshots, testCases, refreshSessionData, triggerCapture, triggerUndo } =
    useAppStore();

  const initialId = useMemo(() => {
    const params = new URLSearchParams(window.location.search);
    return params.get("screenshotId");
  }, []);

  const [currentId, setCurrentId] = useState<string | null>(initialId);
  const [zoom, setZoom] = useState<"fit" | number>("fit");
  const [showInspector, setShowInspector] = useState(true);
  const [description, setDescription] = useState("");
  const [expectedResult, setExpectedResult] = useState("");
  const [actualResult, setActualResult] = useState("");
  const [newTcName, setNewTcName] = useState("");
  const [creatingTc, setCreatingTc] = useState(false);

  const filmstripRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const unlistenPromise = listen<string>("snaptest://preview-select", (ev) => {
      setCurrentId(ev.payload);
      setZoom("fit");
    });
    return () => {
      unlistenPromise.then((u) => u()).catch(() => {});
    };
  }, []);

  const currentIndex = useMemo(() => {
    if (screenshots.length === 0) return -1;
    if (!currentId) return 0;
    const idx = screenshots.findIndex((s) => s.id === currentId);
    return idx >= 0 ? idx : 0;
  }, [screenshots, currentId]);

  const current = currentIndex >= 0 ? screenshots[currentIndex] : null;

  useEffect(() => {
    if (!current) return;
    setDescription(current.description);
    setExpectedResult(current.expectedResult);
    setActualResult(current.actualResult);
  }, [current?.id]);

  // Keep active filmstrip thumbnail centered
  useEffect(() => {
    if (!current || !filmstripRef.current) return;
    const el = filmstripRef.current.querySelector<HTMLElement>(
      `[data-thumb-id="${current.id}"]`
    );
    el?.scrollIntoView({ behavior: "smooth", block: "nearest", inline: "center" });
  }, [current?.id]);

  const saveMetadata = useCallback(
    async (patch?: {
      description?: string;
      expectedResult?: string;
      actualResult?: string;
      status?: ScreenshotStatus;
      testCaseId?: string | null;
    }) => {
      if (!current) return;
      await api.updateScreenshot({
        id: current.id,
        description: patch?.description ?? description,
        expectedResult: patch?.expectedResult ?? expectedResult,
        actualResult: patch?.actualResult ?? actualResult,
        status: patch?.status,
        testCaseId: patch?.testCaseId,
      });
    },
    [current, description, expectedResult, actualResult]
  );

  const handleDelete = useCallback(async () => {
    if (!current) return;
    const nextTarget =
      screenshots[currentIndex + 1]?.id ?? screenshots[currentIndex - 1]?.id ?? null;
    await api.deleteScreenshots([current.id]);
    if (nextTarget) {
      setCurrentId(nextTarget);
    } else {
      void getCurrentWindow().close();
    }
  }, [current, screenshots, currentIndex]);

  // Keyboard-first Preview workflow
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        void getCurrentWindow().close();
        return;
      }

      if (isTypingElement(e.target)) return;

      if (e.code === "Space") {
        e.preventDefault();
        void triggerCapture();
      } else if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "z") {
        e.preventDefault();
        void triggerUndo();
      } else if (e.key === "ArrowLeft" && currentIndex > 0) {
        e.preventDefault();
        setCurrentId(screenshots[currentIndex - 1].id);
        setZoom("fit");
      } else if (e.key === "ArrowRight" && currentIndex < screenshots.length - 1) {
        e.preventDefault();
        setCurrentId(screenshots[currentIndex + 1].id);
        setZoom("fit");
      } else if (e.key === "Delete" || e.key === "Backspace") {
        e.preventDefault();
        void handleDelete();
      } else {
        const k = e.key.toLowerCase();
        if (k === "p") {
          e.preventDefault();
          void saveMetadata({ status: "Pass" });
        } else if (k === "f") {
          e.preventDefault();
          void saveMetadata({ status: "Fail" });
        } else if (k === "b") {
          e.preventDefault();
          void saveMetadata({ status: "Blocked" });
        } else if (k === "n") {
          e.preventDefault();
          void saveMetadata({ status: "Not Tested" });
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    currentIndex,
    screenshots,
    saveMetadata,
    handleDelete,
    triggerCapture,
    triggerUndo,
  ]);

  const handleQuickCreateTc = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!current || !newTcName.trim()) return;
    const tc = await api.createTestCase(newTcName.trim());
    await api.updateScreenshot({ id: current.id, testCaseId: tc.id });
    setNewTcName("");
    setCreatingTc(false);
    await refreshSessionData();
  };

  if (!current) {
    return (
      <div className="surface-panel h-full w-full flex items-center justify-center text-xs text-slate-400">
        No screenshot selected.
      </div>
    );
  }

  const showOcrChip =
    Boolean(current.suggestedDescription) &&
    description.trim() !== current.suggestedDescription.trim();

  return (
    <div className="surface-panel h-full w-full flex flex-col overflow-hidden">
      {/* Top Toolbar */}
      <header className="px-4 py-2 border-b border-slate-200/80 dark:border-white/10 flex items-center justify-between gap-3">
        <div className="flex items-center gap-3 min-w-0">
          <div className="flex items-center gap-1 shrink-0">
            <button
              onClick={() => {
                if (currentIndex > 0) {
                  setCurrentId(screenshots[currentIndex - 1].id);
                  setZoom("fit");
                }
              }}
              disabled={currentIndex <= 0}
              className="h-8 w-8 rounded-lg surface-elevated disabled:opacity-35 flex items-center justify-center hover:bg-slate-200/70 dark:hover:bg-white/10 cursor-pointer"
              title="Previous (Left Arrow)"
            >
              <ChevronLeft className="w-4 h-4" />
            </button>
            <button
              onClick={() => {
                if (currentIndex < screenshots.length - 1) {
                  setCurrentId(screenshots[currentIndex + 1].id);
                  setZoom("fit");
                }
              }}
              disabled={currentIndex >= screenshots.length - 1}
              className="h-8 w-8 rounded-lg surface-elevated disabled:opacity-35 flex items-center justify-center hover:bg-slate-200/70 dark:hover:bg-white/10 cursor-pointer"
              title="Next (Right Arrow)"
            >
              <ChevronRight className="w-4 h-4" />
            </button>
          </div>

          <div className="min-w-0">
            <div className="flex items-center gap-2">
              <span className="font-mono text-xs font-semibold">{current.screenshotUid}</span>
              <span
                className={`px-1.5 py-0.5 rounded text-[10px] font-semibold border flex items-center gap-1 ${statusColorClasses(current.status)}`}
              >
                <span className={`w-1.5 h-1.5 rounded-full ${statusDotClass(current.status)}`} />
                {current.status}
              </span>
              <span className="text-[11px] text-slate-400">
                {currentIndex + 1} / {screenshots.length}
              </span>
              <span className="text-[11px] text-slate-400 hidden sm:inline">
                • {current.width}×{current.height}
              </span>
            </div>
            <div className="text-[11px] text-slate-500 dark:text-slate-400 truncate">
              {formatDateTime(current.capturedAt)}
              {current.appName ? ` • ${current.appName}` : ""}
            </div>
          </div>
        </div>

        {/* Zoom, Capture, Delete, Inspector Toggle */}
        <div className="flex items-center gap-1.5 shrink-0">
          <button
            onClick={() => void triggerCapture()}
            className="h-8 px-2.5 rounded-lg bg-blue-600 hover:bg-blue-700 text-white text-xs font-semibold flex items-center gap-1 cursor-pointer mr-1"
            title="Capture screenshot (Space)"
          >
            <Camera className="w-3.5 h-3.5" />
            Snap
          </button>

          <button
            onClick={() =>
              setZoom((z) => {
                const curr = z === "fit" ? 1 : z;
                return Math.max(0.25, Number((curr - 0.25).toFixed(2)));
              })
            }
            className="h-8 w-8 rounded-lg surface-elevated flex items-center justify-center hover:bg-slate-200/70 dark:hover:bg-white/10 cursor-pointer"
            title="Zoom out"
          >
            <ZoomOut className="w-4 h-4" />
          </button>
          <button
            onClick={() => setZoom("fit")}
            className={`h-8 px-2.5 rounded-lg text-xs font-medium flex items-center gap-1 cursor-pointer ${
              zoom === "fit" ? "bg-slate-900 text-white dark:bg-white dark:text-slate-900" : "surface-elevated"
            }`}
            title="Fit to screen"
          >
            <Maximize2 className="w-3.5 h-3.5" />
            Fit
          </button>
          <button
            onClick={() => setZoom(1)}
            className={`h-8 px-2.5 rounded-lg text-xs font-medium cursor-pointer ${
              zoom === 1 ? "bg-slate-900 text-white dark:bg-white dark:text-slate-900" : "surface-elevated"
            }`}
          >
            {zoom === "fit" ? "100%" : `${Math.round(zoom * 100)}%`}
          </button>
          <button
            onClick={() =>
              setZoom((z) => {
                const curr = z === "fit" ? 1 : z;
                return Math.min(4, Number((curr + 0.25).toFixed(2)));
              })
            }
            className="h-8 w-8 rounded-lg surface-elevated flex items-center justify-center hover:bg-slate-200/70 dark:hover:bg-white/10 cursor-pointer"
            title="Zoom in"
          >
            <ZoomIn className="w-4 h-4" />
          </button>

          <div className="w-px h-5 bg-slate-200 dark:bg-white/10 mx-1" />

          <button
            onClick={() => void api.openWindow("gallery")}
            title="View all screenshots"
            className="h-8 px-2.5 rounded-lg surface-elevated hover:bg-slate-200/70 dark:hover:bg-white/10 text-xs font-medium flex items-center gap-1.5 cursor-pointer"
          >
            <Grid2X2 className="w-3.5 h-3.5" />
            <span className="hidden md:inline">All</span>
          </button>

          <ThemeToggleButton className="surface-elevated" />

          <button
            onClick={() => void handleDelete()}
            title="Delete screenshot (Delete)"
            className="h-8 px-2.5 rounded-lg bg-rose-500/10 hover:bg-rose-500/20 text-rose-600 dark:text-rose-400 text-xs font-semibold flex items-center gap-1 cursor-pointer"
          >
            <Trash2 className="w-3.5 h-3.5" />
          </button>

          <button
            onClick={() => setShowInspector((v) => !v)}
            title={showInspector ? "Hide details panel" : "Show details panel"}
            className="h-8 w-8 rounded-lg surface-elevated flex items-center justify-center hover:bg-slate-200/70 dark:hover:bg-white/10 cursor-pointer"
          >
            {showInspector ? (
              <PanelRightClose className="w-4 h-4" />
            ) : (
              <PanelRightOpen className="w-4 h-4" />
            )}
          </button>
        </div>
      </header>

      {/* Main Content: Large Screenshot + Compact Details Drawer */}
      <div className="flex-1 flex overflow-hidden">
        <div className="flex-1 flex flex-col overflow-hidden bg-slate-100/90 dark:bg-[#090b0e]">
          {/* Primary Screenshot Stage */}
          <div className="flex-1 overflow-auto flex items-center justify-center p-4">
            <img
              src={fileToAssetUrl(current.filePath)}
              alt={current.screenshotUid}
              style={
                zoom === "fit"
                  ? { maxWidth: "100%", maxHeight: "100%", objectFit: "contain" }
                  : {
                      width: `${current.width * zoom}px`,
                      height: `${current.height * zoom}px`,
                      maxWidth: "none",
                      maxHeight: "none",
                    }
              }
              className="rounded-lg shadow-xl select-none"
            />
          </div>

          {/* Bottom Filmstrip Navigation */}
          {screenshots.length > 1 && (
            <div
              ref={filmstripRef}
              className="h-16 px-3 py-1.5 border-t border-slate-200/80 dark:border-white/10 bg-white/80 dark:bg-[#111318]/90 flex items-center gap-2 overflow-x-auto shrink-0"
            >
              {screenshots.map((sc) => {
                const isActive = sc.id === current.id;
                return (
                  <button
                    key={sc.id}
                    data-thumb-id={sc.id}
                    onClick={() => {
                      setCurrentId(sc.id);
                      setZoom("fit");
                    }}
                    title={`${sc.screenshotUid} • ${sc.status}`}
                    className={`relative h-12 w-20 rounded-lg overflow-hidden shrink-0 border transition-all cursor-pointer ${
                      isActive
                        ? "ring-2 ring-blue-500 border-blue-500 scale-[1.03]"
                        : "border-slate-200 dark:border-white/10 opacity-70 hover:opacity-100"
                    }`}
                  >
                    <img
                      src={fileToAssetUrl(sc.thumbnailPath || sc.filePath)}
                      alt={sc.screenshotUid}
                      loading="lazy"
                      decoding="async"
                      className="w-full h-full object-cover"
                    />
                    <span
                      className={`absolute bottom-1 right-1 w-2 h-2 rounded-full ring-1 ring-white/80 ${statusDotClass(sc.status)}`}
                    />
                  </button>
                );
              })}
            </div>
          )}
        </div>

        {/* Collapsible Right Inspector */}
        {showInspector && (
          <aside className="w-76 border-l border-slate-200/80 dark:border-white/10 p-4 flex flex-col gap-3.5 overflow-y-auto shrink-0">
            {/* Context Metadata */}
            {(current.browserUrl || current.duplicateOfUid) && (
              <div className="rounded-xl surface-elevated p-2.5 flex flex-col gap-1.5 text-[11px]">
                {current.browserUrl && (
                  <button
                    onClick={() => void api.openFileInOs(current.browserUrl)}
                    className="flex items-center gap-1.5 text-blue-600 dark:text-blue-400 hover:underline truncate text-left cursor-pointer"
                    title={current.browserUrl}
                  >
                    <ExternalLink className="w-3 h-3 shrink-0" />
                    <span className="truncate font-mono">{current.browserUrl}</span>
                  </button>
                )}
                {current.duplicateOfUid && (
                  <div className="flex items-center gap-1.5 text-amber-600 dark:text-amber-400">
                    <CopyCheck className="w-3.5 h-3.5 shrink-0" />
                    <span>Similar to {current.duplicateOfUid}</span>
                  </div>
                )}
              </div>
            )}

            <div>
              <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1.5">
                Result Status
              </label>
              <div className="grid grid-cols-2 gap-1.5">
                {(
                  [
                    { status: "Pass" as const, key: "P" },
                    { status: "Fail" as const, key: "F" },
                    { status: "Blocked" as const, key: "B" },
                    { status: "Not Tested" as const, key: "N" },
                  ] as const
                ).map((btn) => {
                  const active = current.status === btn.status;
                  return (
                    <button
                      key={btn.status}
                      onClick={() => void saveMetadata({ status: btn.status })}
                      className={`h-8 px-2 rounded-lg text-xs font-semibold border flex items-center justify-between transition-all cursor-pointer ${
                        active
                          ? `${statusColorClasses(btn.status)} ring-2 ring-blue-500/35`
                          : "surface-elevated text-slate-600 dark:text-slate-300"
                      }`}
                    >
                      <span>{btn.status}</span>
                      <span className="kbd-chip">{btn.key}</span>
                    </button>
                  );
                })}
              </div>
            </div>

            <div>
              <div className="flex items-center justify-between mb-1.5">
                <label className="text-[10px] font-semibold uppercase tracking-wider text-slate-400">
                  Test Case
                </label>
                <button
                  onClick={() => setCreatingTc((v) => !v)}
                  className="text-[11px] text-blue-600 dark:text-blue-400 flex items-center gap-0.5 hover:underline cursor-pointer"
                >
                  <Plus className="w-3 h-3" /> New
                </button>
              </div>
              <select
                value={current.testCaseId ?? ""}
                onChange={(e) =>
                  void saveMetadata({ testCaseId: e.target.value ? e.target.value : null })
                }
                className="w-full h-9 px-2.5 rounded-lg text-xs surface-elevated focus:outline-none"
              >
                <option value="">Unassigned</option>
                {testCases.map((tc) => (
                  <option key={tc.id} value={tc.id}>
                    {tc.code}: {tc.name}
                  </option>
                ))}
              </select>

              {creatingTc && (
                <form onSubmit={handleQuickCreateTc} className="mt-2 flex gap-1.5">
                  <input
                    type="text"
                    autoFocus
                    value={newTcName}
                    onChange={(e) => setNewTcName(e.target.value)}
                    placeholder="Test case name..."
                    className="flex-1 h-8 px-2 rounded-lg text-xs surface-elevated focus:outline-none"
                  />
                  <button
                    type="submit"
                    className="h-8 px-2.5 rounded-lg bg-blue-600 text-white text-xs font-semibold cursor-pointer"
                  >
                    Add
                  </button>
                </form>
              )}
            </div>

            <div>
              <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1.5">
                Description
              </label>
              <textarea
                rows={4}
                value={description}
                onChange={(e) => setDescription(e.target.value)}
                onBlur={() => void saveMetadata()}
                placeholder="Describe what was tested or observed..."
                className="w-full p-2.5 rounded-lg text-xs surface-elevated resize-none focus:outline-none focus:ring-2 focus:ring-blue-500/40"
              />

              {showOcrChip && (
                <div className="mt-1.5 rounded-lg border border-blue-500/25 bg-blue-500/[0.06] p-2 text-[11px] flex flex-col gap-1.5">
                  <div className="flex items-center justify-between">
                    <span className="flex items-center gap-1 text-[10px] font-semibold uppercase tracking-wider text-blue-600 dark:text-blue-400">
                      <Sparkles className="w-3 h-3" /> OCR Suggestion
                    </span>
                    <button
                      onClick={async () => {
                        const next = current.suggestedDescription;
                        setDescription(next);
                        await saveMetadata({ description: next });
                      }}
                      className="px-2 py-0.5 rounded bg-blue-600 text-white text-[10px] font-semibold hover:bg-blue-700 cursor-pointer"
                    >
                      Use
                    </button>
                  </div>
                  <p className="text-slate-600 dark:text-slate-300 leading-snug">
                    {current.suggestedDescription}
                  </p>
                </div>
              )}
            </div>

            <div>
              <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1.5">
                Expected Result <span className="font-normal">(optional)</span>
              </label>
              <textarea
                rows={2}
                value={expectedResult}
                onChange={(e) => setExpectedResult(e.target.value)}
                onBlur={() => void saveMetadata()}
                placeholder="Expected behavior..."
                className="w-full p-2 rounded-lg text-xs surface-elevated resize-none focus:outline-none focus:ring-2 focus:ring-blue-500/40"
              />
            </div>

            <div>
              <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1.5">
                Actual Result <span className="font-normal">(optional)</span>
              </label>
              <textarea
                rows={2}
                value={actualResult}
                onChange={(e) => setActualResult(e.target.value)}
                onBlur={() => void saveMetadata()}
                placeholder="Actual observed outcome..."
                className="w-full p-2 rounded-lg text-xs surface-elevated resize-none focus:outline-none focus:ring-2 focus:ring-blue-500/40"
              />
            </div>

            <div className="mt-auto text-[11px] text-slate-400">
              Autosaves locally. <span className="kbd-chip">←</span>{" "}
              <span className="kbd-chip">→</span> navigate • <span className="kbd-chip">Esc</span>{" "}
              close
            </div>
          </aside>
        )}
      </div>
    </div>
  );
}
