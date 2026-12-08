import { save } from "@tauri-apps/plugin-dialog";
import {
  ArrowDown,
  ArrowUp,
  Camera,
  Check,
  ChevronDown,
  ChevronRight,
  CopyCheck,
  Download,
  Edit3,
  Eye,
  FileSpreadsheet,
  FolderPlus,
  Grid2X2,
  Layers,
  Minimize2,
  Search,
  Sparkles,
  Trash2,
  X,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { api, fileToAssetUrl } from "../api/tauri";
import { ThemeToggleButton } from "../components/ThemeToggleButton";
import { useAppStore } from "../store/useAppStore";
import type { ScreenshotItem, ScreenshotStatus, TestCase } from "../types";
import {
  ALL_STATUSES,
  formatShortTime,
  isTypingElement,
  statusColorClasses,
  statusDotClass,
} from "../utils/format";

type ViewMode = "grid" | "grouped";
type SortMode = "order" | "newest" | "oldest";

export function GalleryWindow() {
  const {
    activeSession,
    screenshots,
    testCases,
    isCapturing,
    isExporting,
    triggerCapture,
    triggerUndo,
    refreshSessionData,
  } = useAppStore();

  const [viewMode, setViewMode] = useState<ViewMode>("grid");
  const [sortMode, setSortMode] = useState<SortMode>("order");
  const [statusFilter, setStatusFilter] = useState<"All" | ScreenshotStatus>("All");
  const [testCaseFilter, setTestCaseFilter] = useState<string>("All");
  const [searchQuery, setSearchQuery] = useState("");
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [draggedId, setDraggedId] = useState<string | null>(null);
  const [dragOverId, setDragOverId] = useState<string | null>(null);
  const [dragOverTcId, setDragOverTcId] = useState<string | null>(null);

  const [newTcName, setNewTcName] = useState("");
  const [showNewTcInput, setShowNewTcInput] = useState(false);
  const [editingTcId, setEditingTcId] = useState<string | null>(null);
  const [editingTcName, setEditingTcName] = useState("");
  const [collapsedTcs, setCollapsedTcs] = useState<Record<string, boolean>>({});
  const [exportBanner, setExportBanner] = useState<{ path: string; count: number } | null>(null);

  const filteredScreenshots = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    let list = screenshots.filter((s) => {
      if (statusFilter !== "All" && s.status !== statusFilter) return false;
      if (testCaseFilter === "__unassigned" && s.testCaseId !== null) return false;
      if (
        testCaseFilter !== "All" &&
        testCaseFilter !== "__unassigned" &&
        s.testCaseId !== testCaseFilter
      ) {
        return false;
      }
      if (!q) return true;
      return (
        s.screenshotUid.toLowerCase().includes(q) ||
        s.description.toLowerCase().includes(q) ||
        s.suggestedDescription.toLowerCase().includes(q) ||
        s.appName.toLowerCase().includes(q) ||
        s.browserUrl.toLowerCase().includes(q) ||
        (s.testCaseCode ?? "").toLowerCase().includes(q) ||
        (s.testCaseName ?? "").toLowerCase().includes(q) ||
        s.expectedResult.toLowerCase().includes(q) ||
        s.actualResult.toLowerCase().includes(q)
      );
    });

    if (sortMode === "newest") {
      list = [...list].sort((a, b) => b.seqNumber - a.seqNumber);
    } else if (sortMode === "oldest") {
      list = [...list].sort((a, b) => a.seqNumber - b.seqNumber);
    } else {
      list = [...list].sort((a, b) => a.sortOrder - b.sortOrder || a.seqNumber - b.seqNumber);
    }
    return list;
  }, [screenshots, statusFilter, testCaseFilter, searchQuery, sortMode]);

  const statusTotals = useMemo(() => {
    let pass = 0;
    let fail = 0;
    let blocked = 0;
    let notTested = 0;
    for (const s of screenshots) {
      if (s.status === "Pass") pass += 1;
      else if (s.status === "Fail") fail += 1;
      else if (s.status === "Blocked") blocked += 1;
      else notTested += 1;
    }
    return { pass, fail, blocked, notTested };
  }, [screenshots]);

  const canDragReorder =
    sortMode === "order" &&
    statusFilter === "All" &&
    testCaseFilter === "All" &&
    searchQuery.trim() === "";

  // Keyboard-first Gallery shortcuts
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (isTypingElement(e.target)) return;

      if (e.code === "Space") {
        e.preventDefault();
        void triggerCapture();
        return;
      }

      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "z") {
        e.preventDefault();
        void triggerUndo();
        return;
      }

      if (e.key === "Escape") {
        setSelectedIds([]);
        return;
      }

      if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
        if (filteredScreenshots.length === 0) return;
        e.preventDefault();
        const currId = selectedIds[selectedIds.length - 1];
        const currIdx = filteredScreenshots.findIndex((s) => s.id === currId);
        const nextIdx =
          currIdx === -1
            ? 0
            : e.key === "ArrowRight"
              ? Math.min(filteredScreenshots.length - 1, currIdx + 1)
              : Math.max(0, currIdx - 1);
        setSelectedIds([filteredScreenshots[nextIdx].id]);
        return;
      }

      if (selectedIds.length === 0) return;

      if (e.key === "Enter" && selectedIds.length === 1) {
        e.preventDefault();
        void api.openWindow("preview", selectedIds[0]);
      } else if (e.key === "Delete" || e.key === "Backspace") {
        e.preventDefault();
        void handleDeleteSelected();
      } else {
        const k = e.key.toLowerCase();
        if (k === "p") {
          e.preventDefault();
          void handleBulkStatus("Pass");
        } else if (k === "f") {
          e.preventDefault();
          void handleBulkStatus("Fail");
        } else if (k === "b") {
          e.preventDefault();
          void handleBulkStatus("Blocked");
        } else if (k === "n") {
          e.preventDefault();
          void handleBulkStatus("Not Tested");
        }
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  });

  const handleToggleSelect = (id: string, multi: boolean) => {
    if (multi) {
      setSelectedIds((prev) =>
        prev.includes(id) ? prev.filter((item) => item !== id) : [...prev, id]
      );
    } else {
      setSelectedIds([id]);
    }
  };

  const handleOpenPreview = (id: string) => {
    void api.openWindow("preview", id);
  };

  const handleDeleteSelected = async () => {
    if (selectedIds.length === 0) return;
    await api.deleteScreenshots(selectedIds);
    setSelectedIds([]);
  };

  const handleBulkStatus = async (status: ScreenshotStatus) => {
    if (selectedIds.length === 0) return;
    await api.bulkUpdateScreenshots(selectedIds, status, null, false);
  };

  const handleBulkTestCase = async (testCaseId: string | null) => {
    if (selectedIds.length === 0) return;
    await api.bulkUpdateScreenshots(selectedIds, null, testCaseId, true);
  };

  const handleDropReorder = async (targetId: string) => {
    if (!draggedId || draggedId === targetId || !canDragReorder) {
      setDraggedId(null);
      setDragOverId(null);
      return;
    }

    const ids = filteredScreenshots.map((s) => s.id);
    const fromIdx = ids.indexOf(draggedId);
    const toIdx = ids.indexOf(targetId);
    if (fromIdx === -1 || toIdx === -1) return;

    ids.splice(fromIdx, 1);
    ids.splice(toIdx, 0, draggedId);
    setDraggedId(null);
    setDragOverId(null);
    await api.reorderScreenshots(ids);
  };

  const handleDropToTestCase = async (tcId: string | null) => {
    if (!draggedId) return;
    const idsToMove = selectedIds.includes(draggedId) ? selectedIds : [draggedId];
    setDraggedId(null);
    setDragOverTcId(null);
    await api.bulkUpdateScreenshots(idsToMove, null, tcId, true);
  };

  const handleCreateTestCase = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = newTcName.trim();
    if (!trimmed) return;
    await api.createTestCase(trimmed);
    setNewTcName("");
    setShowNewTcInput(false);
    await refreshSessionData();
  };

  const handleRenameTestCase = async (tc: TestCase) => {
    const trimmed = editingTcName.trim();
    setEditingTcId(null);
    if (!trimmed || trimmed === tc.name) return;
    await api.updateTestCase(tc.id, trimmed, undefined);
  };

  const handleMoveTestCase = async (tcId: string, dir: -1 | 1) => {
    const ids = testCases.map((t) => t.id);
    const idx = ids.indexOf(tcId);
    const nextIdx = idx + dir;
    if (idx === -1 || nextIdx < 0 || nextIdx >= ids.length) return;
    [ids[idx], ids[nextIdx]] = [ids[nextIdx], ids[idx]];
    await api.reorderTestCases(ids);
  };

  const handleOneClickExport = async () => {
    const res = await api.exportReport(null);
    setExportBanner({ path: res.filePath, count: res.screenshotCount });
  };

  const handleExportAs = async () => {
    const defaultName = activeSession
      ? `SnapTest_${activeSession.projectName}_${activeSession.name}.xlsx`.replace(
          /[^a-zA-Z0-9._-]/g,
          "_"
        )
      : "SnapTest_Report.xlsx";
    const picked = await save({
      defaultPath: defaultName,
      filters: [{ name: "Excel Workbook", extensions: ["xlsx"] }],
    });
    if (!picked) return;
    const res = await api.exportReport(picked);
    setExportBanner({ path: res.filePath, count: res.screenshotCount });
  };

  if (!activeSession) {
    return (
      <div className="surface-panel h-full w-full flex flex-col items-center justify-center p-8 text-center">
        <p className="text-sm text-slate-500 dark:text-slate-400 mb-3">
          No active testing session.
        </p>
        <button
          onClick={() => void api.openWindow("session")}
          className="px-4 py-2 rounded-xl bg-blue-600 text-white text-xs font-semibold hover:bg-blue-700 cursor-pointer"
        >
          Create or Resume Session
        </button>
      </div>
    );
  }

  return (
    <div className="surface-panel h-full w-full flex flex-col overflow-hidden">
      {/* Top Bar */}
      <header className="px-4 py-3 border-b border-slate-200/80 dark:border-white/10 flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-3 min-w-0">
          <span className="px-2 py-0.5 rounded-md bg-blue-600/10 text-blue-600 dark:text-blue-400 text-[11px] font-semibold">
            {activeSession.environment}
          </span>
          <div className="min-w-0">
            <div className="text-xs font-semibold truncate">
              {activeSession.projectName} — {activeSession.name}
            </div>
            <div className="flex items-center gap-2 text-[11px] text-slate-500 dark:text-slate-400">
              <span>{screenshots.length} total</span>
              <span>•</span>
              <span className="text-emerald-600 dark:text-emerald-400 font-medium">
                {statusTotals.pass} Pass
              </span>
              <span className="text-rose-600 dark:text-rose-400 font-medium">
                {statusTotals.fail} Fail
              </span>
              <span className="text-amber-600 dark:text-amber-400 font-medium">
                {statusTotals.blocked} Blocked
              </span>
              <span className="text-slate-400">
                {statusTotals.notTested} Not Tested
              </span>
            </div>
          </div>
        </div>

        <div className="flex items-center gap-2">
          <button
            onClick={() => void triggerCapture()}
            disabled={isCapturing || activeSession.status === "paused"}
            className="h-8 px-3 rounded-lg bg-blue-600 hover:bg-blue-700 disabled:opacity-50 text-white text-xs font-semibold flex items-center gap-1.5 cursor-pointer"
            title="Capture screenshot (Space)"
          >
            <Camera className="w-3.5 h-3.5" />
            Capture
          </button>

          <button
            onClick={() => setShowNewTcInput((v) => !v)}
            className="h-8 px-2.5 rounded-lg surface-elevated hover:bg-slate-200/70 dark:hover:bg-white/10 text-xs font-medium flex items-center gap-1.5 cursor-pointer"
          >
            <FolderPlus className="w-3.5 h-3.5" />
            New Test Case
          </button>

          <div className="flex items-center rounded-lg overflow-hidden border border-emerald-600/25">
            <button
              onClick={() => void handleOneClickExport()}
              disabled={isExporting || screenshots.length === 0}
              className="h-8 px-3 bg-emerald-600 hover:bg-emerald-700 disabled:opacity-45 text-white text-xs font-semibold flex items-center gap-1.5 cursor-pointer"
              title="One-click Export Excel Report"
            >
              <FileSpreadsheet className="w-3.5 h-3.5" />
              Export Excel
            </button>
            <button
              onClick={() => void handleExportAs()}
              disabled={isExporting || screenshots.length === 0}
              className="h-8 px-2 bg-emerald-700 hover:bg-emerald-800 disabled:opacity-45 text-white border-l border-white/15 cursor-pointer"
              title="Export As..."
            >
              <Download className="w-3.5 h-3.5" />
            </button>
          </div>

          <ThemeToggleButton showLabel />

          <button
            onClick={() => void api.switchToFloatingBar()}
            title="Minimize to compact floating toolbar"
            className="h-8 px-2.5 rounded-lg surface-elevated hover:bg-slate-200/70 dark:hover:bg-white/10 text-xs font-medium flex items-center gap-1.5 cursor-pointer"
          >
            <Minimize2 className="w-3.5 h-3.5" />
            <span>Float Bar</span>
          </button>
        </div>
      </header>

      {/* Filter / Search / View Bar */}
      <div className="px-4 py-2 border-b border-slate-200/80 dark:border-white/10 flex flex-wrap items-center justify-between gap-2 bg-slate-50/70 dark:bg-white/[0.02]">
        <div className="flex flex-wrap items-center gap-2 flex-1 min-w-[260px]">
          <div className="relative flex-1 min-w-[180px] max-w-xs">
            <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-1/2 -translate-y-1/2" />
            <input
              type="text"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder="Search ID, description, app, test case..."
              className="w-full h-8 pl-8 pr-7 rounded-lg text-xs surface-elevated focus:outline-none focus:ring-2 focus:ring-blue-500/40"
            />
            {searchQuery && (
              <button
                onClick={() => setSearchQuery("")}
                className="absolute right-2 top-1/2 -translate-y-1/2 text-slate-400 hover:text-slate-600 cursor-pointer"
              >
                <X className="w-3.5 h-3.5" />
              </button>
            )}
          </div>

          <div className="flex items-center gap-1">
            {(["All", ...ALL_STATUSES] as const).map((st) => (
              <button
                key={st}
                onClick={() => setStatusFilter(st)}
                className={`px-2 py-1 rounded-md text-[11px] font-medium transition-colors cursor-pointer ${
                  statusFilter === st
                    ? "bg-slate-900 text-white dark:bg-white dark:text-slate-900"
                    : "text-slate-600 dark:text-slate-300 hover:bg-slate-200/70 dark:hover:bg-white/10"
                }`}
              >
                {st}
              </button>
            ))}
          </div>

          <select
            value={testCaseFilter}
            onChange={(e) => setTestCaseFilter(e.target.value)}
            className="h-8 px-2 rounded-lg text-xs surface-elevated focus:outline-none max-w-[170px]"
          >
            <option value="All">All Test Cases</option>
            <option value="__unassigned">Unassigned</option>
            {testCases.map((tc) => (
              <option key={tc.id} value={tc.id}>
                {tc.code}: {tc.name}
              </option>
            ))}
          </select>
        </div>

        <div className="flex items-center gap-2">
          <select
            value={sortMode}
            onChange={(e) => setSortMode(e.target.value as SortMode)}
            className="h-8 px-2 rounded-lg text-xs surface-elevated focus:outline-none"
          >
            <option value="order">Sort: Sequence Order</option>
            <option value="newest">Sort: Newest First</option>
            <option value="oldest">Sort: Oldest First</option>
          </select>

          <div className="flex items-center rounded-lg p-0.5 surface-elevated">
            <button
              onClick={() => setViewMode("grid")}
              className={`px-2 py-1 rounded-md text-xs flex items-center gap-1 cursor-pointer ${
                viewMode === "grid"
                  ? "bg-blue-600 text-white"
                  : "text-slate-600 dark:text-slate-300"
              }`}
            >
              <Grid2X2 className="w-3.5 h-3.5" />
              Grid
            </button>
            <button
              onClick={() => setViewMode("grouped")}
              className={`px-2 py-1 rounded-md text-xs flex items-center gap-1 cursor-pointer ${
                viewMode === "grouped"
                  ? "bg-blue-600 text-white"
                  : "text-slate-600 dark:text-slate-300"
              }`}
            >
              <Layers className="w-3.5 h-3.5" />
              Grouped
            </button>
          </div>
        </div>
      </div>

      {/* Inline New Test Case Form */}
      {showNewTcInput && (
        <form
          onSubmit={handleCreateTestCase}
          className="px-4 py-2 border-b border-slate-200/80 dark:border-white/10 bg-blue-500/5 flex items-center gap-2"
        >
          <input
            type="text"
            autoFocus
            value={newTcName}
            onChange={(e) => setNewTcName(e.target.value)}
            placeholder="Test case name (e.g. User Login Flow)..."
            className="flex-1 h-8 px-2.5 rounded-lg text-xs surface-elevated focus:outline-none focus:ring-2 focus:ring-blue-500/40"
          />
          <button
            type="submit"
            className="h-8 px-3 rounded-lg bg-blue-600 text-white text-xs font-semibold hover:bg-blue-700 cursor-pointer"
          >
            Add Test Case
          </button>
          <button
            type="button"
            onClick={() => setShowNewTcInput(false)}
            className="h-8 px-2.5 rounded-lg text-xs text-slate-500 hover:bg-slate-200/60 dark:hover:bg-white/10 cursor-pointer"
          >
            Cancel
          </button>
        </form>
      )}

      {/* Export Completed Banner */}
      {exportBanner && (
        <div className="px-4 py-2 bg-emerald-500/10 border-b border-emerald-500/25 flex items-center justify-between text-xs">
          <div className="flex items-center gap-2 min-w-0">
            <Check className="w-4 h-4 text-emerald-600 dark:text-emerald-400 shrink-0" />
            <span className="truncate">
              Exported {exportBanner.count} screenshots to{" "}
              <span className="font-mono text-[11px]">{exportBanner.path}</span>
            </span>
          </div>
          <div className="flex items-center gap-2 shrink-0">
            <button
              onClick={() => void api.openFileInOs(exportBanner.path)}
              className="px-2.5 py-1 rounded-md bg-emerald-600 text-white text-[11px] font-semibold hover:bg-emerald-700 cursor-pointer"
            >
              Open Report
            </button>
            <button
              onClick={() => setExportBanner(null)}
              className="text-slate-400 hover:text-slate-600 cursor-pointer"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>
      )}

      {/* Multi-select Bulk Actions Bar */}
      {selectedIds.length > 0 && (
        <div className="px-4 py-2 bg-blue-600/8 border-b border-blue-500/20 flex flex-wrap items-center justify-between gap-2 text-xs">
          <div className="flex items-center gap-2.5">
            <span className="font-semibold text-blue-700 dark:text-blue-300">
              {selectedIds.length} selected
            </span>
            <span className="text-[11px] text-slate-400">
              Press <span className="kbd-chip">P</span> <span className="kbd-chip">F</span>{" "}
              <span className="kbd-chip">B</span> <span className="kbd-chip">N</span> or{" "}
              <span className="kbd-chip">Del</span>
            </span>
            <button
              onClick={() => setSelectedIds([])}
              className="text-[11px] text-slate-500 hover:underline cursor-pointer"
            >
              Clear
            </button>
          </div>

          <div className="flex flex-wrap items-center gap-1.5">
            {ALL_STATUSES.map((st) => (
              <button
                key={st}
                onClick={() => void handleBulkStatus(st)}
                className={`px-2 py-1 rounded-md text-[11px] font-medium border cursor-pointer ${statusColorClasses(st)}`}
              >
                {st}
              </button>
            ))}

            <select
              value=""
              onChange={(e) => {
                const val = e.target.value;
                if (val === "__unassign") void handleBulkTestCase(null);
                else if (val) void handleBulkTestCase(val);
              }}
              className="h-7 px-2 rounded-md text-[11px] surface-elevated"
            >
              <option value="" disabled>
                Assign to Test Case...
              </option>
              <option value="__unassign">Unassigned</option>
              {testCases.map((tc) => (
                <option key={tc.id} value={tc.id}>
                  {tc.code}: {tc.name}
                </option>
              ))}
            </select>

            <button
              onClick={() => void handleDeleteSelected()}
              className="h-7 px-2.5 rounded-md bg-rose-600 hover:bg-rose-700 text-white text-[11px] font-semibold flex items-center gap-1 cursor-pointer"
            >
              <Trash2 className="w-3 h-3" />
              Delete
            </button>
          </div>
        </div>
      )}

      {/* Main Content */}
      <main className="flex-1 overflow-y-auto p-4">
        {filteredScreenshots.length === 0 && testCases.length === 0 ? (
          <div className="h-full flex flex-col items-center justify-center text-center text-slate-400">
            <Camera className="w-9 h-9 mb-2 opacity-30" />
            <p className="text-sm font-medium text-slate-600 dark:text-slate-300">
              No screenshots yet
            </p>
            <p className="text-xs mt-1">
              Click Capture or press <span className="kbd-chip">Space</span> to capture testing evidence.
            </p>
          </div>
        ) : filteredScreenshots.length === 0 && viewMode === "grid" ? (
          <div className="h-full flex flex-col items-center justify-center text-center text-slate-400">
            <Search className="w-8 h-8 mb-2 opacity-30" />
            <p className="text-xs font-medium text-slate-500 dark:text-slate-300">
              No screenshots match the current filters
            </p>
          </div>
        ) : viewMode === "grid" ? (
          <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5 gap-3">
            {filteredScreenshots.map((sc) => (
              <ScreenshotCard
                key={sc.id}
                item={sc}
                selected={selectedIds.includes(sc.id)}
                draggable={canDragReorder}
                isDragOver={dragOverId === sc.id}
                onSelect={(multi) => handleToggleSelect(sc.id, multi)}
                onPreview={() => handleOpenPreview(sc.id)}
                onDragStart={() => setDraggedId(sc.id)}
                onDragOver={(e) => {
                  if (!canDragReorder) return;
                  e.preventDefault();
                  setDragOverId(sc.id);
                }}
                onDragLeave={() => setDragOverId(null)}
                onDrop={() => void handleDropReorder(sc.id)}
              />
            ))}
          </div>
        ) : (
          <div className="flex flex-col gap-4">
            {testCases.map((tc, tcIdx) => {
              const items = filteredScreenshots.filter((s) => s.testCaseId === tc.id);
              const isCollapsed = collapsedTcs[tc.id] ?? false;

              return (
                <section
                  key={tc.id}
                  onDragOver={(e) => {
                    e.preventDefault();
                    setDragOverTcId(tc.id);
                  }}
                  onDragLeave={() => setDragOverTcId(null)}
                  onDrop={() => void handleDropToTestCase(tc.id)}
                  className={`rounded-xl surface-elevated overflow-hidden transition-colors ${
                    dragOverTcId === tc.id ? "ring-2 ring-blue-500" : ""
                  }`}
                >
                  <div className="px-3 py-2 bg-slate-100/80 dark:bg-white/[0.04] flex items-center justify-between gap-2">
                    <div className="flex items-center gap-2 min-w-0">
                      <button
                        onClick={() =>
                          setCollapsedTcs((prev) => ({ ...prev, [tc.id]: !isCollapsed }))
                        }
                        className="text-slate-500 hover:text-slate-700 dark:hover:text-slate-200 cursor-pointer"
                      >
                        {isCollapsed ? (
                          <ChevronRight className="w-4 h-4" />
                        ) : (
                          <ChevronDown className="w-4 h-4" />
                        )}
                      </button>
                      <span className="font-mono text-[11px] font-semibold px-1.5 py-0.5 rounded bg-slate-200 dark:bg-white/10">
                        {tc.code}
                      </span>

                      {editingTcId === tc.id ? (
                        <input
                          autoFocus
                          value={editingTcName}
                          onChange={(e) => setEditingTcName(e.target.value)}
                          onBlur={() => void handleRenameTestCase(tc)}
                          onKeyDown={(e) => {
                            if (e.key === "Enter") void handleRenameTestCase(tc);
                            if (e.key === "Escape") setEditingTcId(null);
                          }}
                          className="h-7 px-2 rounded text-xs surface-panel border border-blue-500 focus:outline-none"
                        />
                      ) : (
                        <span
                          className="text-xs font-semibold truncate cursor-pointer"
                          onDoubleClick={() => {
                            setEditingTcId(tc.id);
                            setEditingTcName(tc.name);
                          }}
                        >
                          {tc.name}
                        </span>
                      )}

                      <span className="text-[11px] text-slate-400">({items.length})</span>
                    </div>

                    <div className="flex items-center gap-1.5">
                      <select
                        value={tc.status}
                        onChange={(e) =>
                          void api.updateTestCase(
                            tc.id,
                            undefined,
                            e.target.value as ScreenshotStatus
                          )
                        }
                        className={`h-6 px-1.5 rounded text-[11px] font-medium border ${statusColorClasses(tc.status)}`}
                      >
                        {ALL_STATUSES.map((st) => (
                          <option key={st} value={st}>
                            {st}
                          </option>
                        ))}
                      </select>

                      <button
                        onClick={() => {
                          setEditingTcId(tc.id);
                          setEditingTcName(tc.name);
                        }}
                        title="Rename test case"
                        className="p-1 rounded hover:bg-slate-200 dark:hover:bg-white/10 text-slate-500 cursor-pointer"
                      >
                        <Edit3 className="w-3.5 h-3.5" />
                      </button>

                      <button
                        onClick={() => void handleMoveTestCase(tc.id, -1)}
                        disabled={tcIdx === 0}
                        title="Move up"
                        className="p-1 rounded hover:bg-slate-200 dark:hover:bg-white/10 disabled:opacity-30 text-slate-500 cursor-pointer"
                      >
                        <ArrowUp className="w-3.5 h-3.5" />
                      </button>

                      <button
                        onClick={() => void handleMoveTestCase(tc.id, 1)}
                        disabled={tcIdx === testCases.length - 1}
                        title="Move down"
                        className="p-1 rounded hover:bg-slate-200 dark:hover:bg-white/10 disabled:opacity-30 text-slate-500 cursor-pointer"
                      >
                        <ArrowDown className="w-3.5 h-3.5" />
                      </button>

                      <button
                        onClick={() => void api.deleteTestCase(tc.id)}
                        title="Delete test case (screenshots remain unassigned)"
                        className="p-1 rounded hover:bg-rose-500/15 text-rose-500 cursor-pointer"
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </button>
                    </div>
                  </div>

                  {!isCollapsed && (
                    <div className="p-3">
                      {items.length === 0 ? (
                        <div className="text-center py-5 text-[11px] text-slate-400 border border-dashed border-slate-300 dark:border-white/10 rounded-lg">
                          Drag screenshots here or select screenshots and assign them to {tc.code}.
                        </div>
                      ) : (
                        <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-4 gap-3">
                          {items.map((sc) => (
                            <ScreenshotCard
                              key={sc.id}
                              item={sc}
                              selected={selectedIds.includes(sc.id)}
                              draggable
                              isDragOver={dragOverId === sc.id}
                              onSelect={(multi) => handleToggleSelect(sc.id, multi)}
                              onPreview={() => handleOpenPreview(sc.id)}
                              onDragStart={() => setDraggedId(sc.id)}
                              onDragOver={(e) => {
                                e.preventDefault();
                                setDragOverId(sc.id);
                              }}
                              onDragLeave={() => setDragOverId(null)}
                              onDrop={() => void handleDropReorder(sc.id)}
                            />
                          ))}
                        </div>
                      )}
                    </div>
                  )}
                </section>
              );
            })}

            {/* Unassigned Screenshots */}
            <section
              onDragOver={(e) => {
                e.preventDefault();
                setDragOverTcId("__unassigned");
              }}
              onDragLeave={() => setDragOverTcId(null)}
              onDrop={() => void handleDropToTestCase(null)}
              className={`rounded-xl surface-elevated overflow-hidden ${
                dragOverTcId === "__unassigned" ? "ring-2 ring-blue-500" : ""
              }`}
            >
              <div className="px-3 py-2 bg-slate-100/80 dark:bg-white/[0.04] flex items-center justify-between">
                <span className="text-xs font-semibold text-slate-600 dark:text-slate-300">
                  Unassigned Screenshots (
                  {filteredScreenshots.filter((s) => !s.testCaseId).length})
                </span>
              </div>
              <div className="p-3">
                <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-4 gap-3">
                  {filteredScreenshots
                    .filter((s) => !s.testCaseId)
                    .map((sc) => (
                      <ScreenshotCard
                        key={sc.id}
                        item={sc}
                        selected={selectedIds.includes(sc.id)}
                        draggable
                        isDragOver={dragOverId === sc.id}
                        onSelect={(multi) => handleToggleSelect(sc.id, multi)}
                        onPreview={() => handleOpenPreview(sc.id)}
                        onDragStart={() => setDraggedId(sc.id)}
                        onDragOver={(e) => {
                          e.preventDefault();
                          setDragOverId(sc.id);
                        }}
                        onDragLeave={() => setDragOverId(null)}
                        onDrop={() => void handleDropReorder(sc.id)}
                      />
                    ))}
                </div>
              </div>
            </section>
          </div>
        )}
      </main>
    </div>
  );
}

interface ScreenshotCardProps {
  item: ScreenshotItem;
  selected: boolean;
  draggable: boolean;
  isDragOver: boolean;
  onSelect: (multi: boolean) => void;
  onPreview: () => void;
  onDragStart: () => void;
  onDragOver: (e: React.DragEvent) => void;
  onDragLeave: () => void;
  onDrop: () => void;
}

function ScreenshotCard({
  item,
  selected,
  draggable,
  isDragOver,
  onSelect,
  onPreview,
  onDragStart,
  onDragOver,
  onDragLeave,
  onDrop,
}: ScreenshotCardProps) {
  return (
    <div
      draggable={draggable}
      onDragStart={onDragStart}
      onDragOver={onDragOver}
      onDragLeave={onDragLeave}
      onDrop={onDrop}
      className={`gallery-card-perf group rounded-xl overflow-hidden surface-elevated transition-all select-none ${
        selected
          ? "ring-2 ring-blue-500 border-blue-500"
          : isDragOver
            ? "ring-2 ring-emerald-500"
            : "hover:border-slate-300 dark:hover:border-white/25"
      }`}
    >
      {/* Thumbnail Preview (Click opens preview; Cmd/Ctrl+Click or checkbox selects) */}
      <div
        onClick={(e) => {
          if (e.metaKey || e.ctrlKey) {
            onSelect(true);
          } else {
            onPreview();
          }
        }}
        className="relative aspect-[16/10] bg-slate-100 dark:bg-black/40 overflow-hidden cursor-pointer"
      >
        <img
          src={fileToAssetUrl(item.thumbnailPath || item.filePath)}
          alt={item.screenshotUid}
          loading="lazy"
          decoding="async"
          className="w-full h-full object-cover transition-transform duration-200 group-hover:scale-[1.02]"
        />

        {/* Top-left selection checkbox + ID */}
        <div className="absolute top-1.5 left-1.5 flex items-center gap-1">
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              onSelect(true);
            }}
            title="Select / Multi-select"
            className={`w-5 h-5 rounded-md border flex items-center justify-center transition-all cursor-pointer ${
              selected
                ? "bg-blue-600 border-blue-600 text-white"
                : "bg-black/45 border-white/30 text-transparent opacity-0 group-hover:opacity-100 hover:border-white"
            }`}
          >
            <Check className="w-3 h-3" />
          </button>
          <span className="px-1.5 py-0.5 rounded bg-black/65 text-white font-mono text-[10px] font-semibold">
            {item.screenshotUid}
          </span>
        </div>

        {/* Top-right status pill */}
        <div
          className={`absolute top-1.5 right-1.5 px-1.5 py-0.5 rounded text-[10px] font-semibold border backdrop-blur-sm flex items-center gap-1 ${statusColorClasses(item.status)}`}
        >
          <span className={`w-1.5 h-1.5 rounded-full ${statusDotClass(item.status)}`} />
          {item.status}
        </div>

        {/* Hover Preview Hint */}
        <div className="absolute bottom-1.5 right-1.5 px-1.5 py-0.5 rounded bg-black/60 text-white text-[10px] opacity-0 group-hover:opacity-100 transition-opacity flex items-center gap-1 pointer-events-none">
          <Eye className="w-3 h-3" /> Preview
        </div>
      </div>

      {/* Card Footer (Click selects for keyboard P/F/B/N/Delete) */}
      <div
        onClick={(e) => onSelect(e.metaKey || e.ctrlKey)}
        className="p-2.5 flex flex-col gap-1 cursor-pointer"
      >
        <div className="flex items-center justify-between gap-1 text-[10px] text-slate-400">
          <span className="truncate">{formatShortTime(item.capturedAt)}</span>
          <div className="flex items-center gap-1 shrink-0">
            {item.duplicateOfUid && (
              <span
                title={`Similar to ${item.duplicateOfUid}`}
                className="text-amber-500"
              >
                <CopyCheck className="w-3 h-3" />
              </span>
            )}
            {item.testCaseCode && (
              <span className="px-1.5 py-0.2 rounded bg-blue-500/10 text-blue-600 dark:text-blue-400 font-mono truncate max-w-[85px]">
                {item.testCaseCode}
              </span>
            )}
          </div>
        </div>

        {item.description ? (
          <p className="text-[11px] text-slate-700 dark:text-slate-200 line-clamp-2 leading-snug">
            {item.description}
          </p>
        ) : item.suggestedDescription ? (
          <p className="text-[11px] text-slate-400 line-clamp-2 leading-snug flex items-start gap-1">
            <Sparkles className="w-3 h-3 text-blue-500 shrink-0 mt-0.5" />
            <span className="italic">{item.suggestedDescription}</span>
          </p>
        ) : (
          <p className="text-[11px] text-slate-400 italic truncate">
            {item.appName || "No description"}
          </p>
        )}
      </div>
    </div>
  );
}
