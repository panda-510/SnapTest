import { AlertTriangle, ArrowRight, Camera, Clock, Images, Play, Plus } from "lucide-react";
import { useEffect, useState } from "react";
import { api, fileToAssetUrl } from "../api/tauri";
import { ThemeToggleButton } from "../components/ThemeToggleButton";
import { useAppStore } from "../store/useAppStore";
import type { ScreenshotItem, SessionInfo } from "../types";
import { formatDateTime } from "../utils/format";

const ENVIRONMENTS = ["QA", "UAT", "Staging", "Production", "Custom"] as const;

export function SessionWindow() {
  const { config, permission, refreshMonitorsAndPerm } = useAppStore();
  const [recentSessions, setRecentSessions] = useState<SessionInfo[]>([]);
  const [latestThumbs, setLatestThumbs] = useState<ScreenshotItem[]>([]);
  const [projectName, setProjectName] = useState("");
  const [sessionName, setSessionName] = useState("");
  const [environment, setEnvironment] = useState("QA");
  const [customEnv, setCustomEnv] = useState("");
  const [testerName, setTesterName] = useState("");
  const [buildVersion, setBuildVersion] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api
      .listSessions(5)
      .then((list) => {
        setRecentSessions(list);
        if (list[0] && list[0].screenshotCount > 0) {
          api
            .listScreenshots(list[0].id)
            .then((shots) => setLatestThumbs(shots.slice(-4).reverse()))
            .catch(() => {});
        }
      })
      .catch(() => {});
  }, []);

  useEffect(() => {
    if (!config) return;
    setProjectName((prev) => prev || config.lastProjectName || "");
    setTesterName((prev) => prev || config.lastTesterName || "");
    setBuildVersion((prev) => prev || config.lastBuildVersion || "");

    const lastEnv = config.lastEnvironment || "QA";
    if (["QA", "UAT", "Staging", "Production"].includes(lastEnv)) {
      setEnvironment(lastEnv);
    } else {
      setEnvironment("Custom");
      setCustomEnv(lastEnv);
    }
  }, [config]);

  const handleStartNew = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setSubmitting(true);
    try {
      const resolvedEnv =
        environment === "Custom" ? customEnv.trim() || "Custom" : environment;
      await api.createSession({
        projectName: projectName.trim(),
        sessionName: sessionName.trim(),
        environment: resolvedEnv,
        testerName: testerName.trim() || undefined,
        buildVersion: buildVersion.trim() || undefined,
      });
    } catch (err: unknown) {
      const msg = (err as { message?: string })?.message || String(err);
      setError(msg);
      setSubmitting(false);
    }
  };

  const handleResume = async (sid: string, openGallery: boolean) => {
    setError(null);
    setSubmitting(true);
    try {
      await api.resumeSession(sid, openGallery);
    } catch (err: unknown) {
      const msg = (err as { message?: string })?.message || String(err);
      setError(msg);
      setSubmitting(false);
    }
  };

  const latestSession = recentSessions[0];

  return (
    <div className="surface-panel h-full w-full flex flex-col p-5 overflow-y-auto">
      {/* Header */}
      <div className="flex items-center justify-between mb-4">
        <div className="flex items-center gap-2.5">
          <div className="w-8 h-8 rounded-xl bg-blue-600 text-white flex items-center justify-center shadow-sm">
            <Camera className="w-4 h-4" />
          </div>
          <div>
            <h1 className="text-sm font-semibold leading-tight">SnapTest</h1>
            <p className="text-[11px] text-slate-500 dark:text-slate-400">
              Capture. Review. Export.
            </p>
          </div>
        </div>
        <ThemeToggleButton showLabel />
      </div>

      {/* macOS Screen Recording Permission Warning if missing */}
      {permission && !permission.granted && (
        <div className="mb-3.5 rounded-xl border border-amber-500/30 bg-amber-500/10 p-3 text-xs">
          <div className="flex items-start gap-2">
            <AlertTriangle className="w-4 h-4 text-amber-600 dark:text-amber-400 shrink-0 mt-0.5" />
            <div className="flex-1">
              <div className="font-semibold text-amber-800 dark:text-amber-300">
                Screen Recording Permission Required
              </div>
              <p className="text-[11px] text-amber-700/90 dark:text-amber-200/80 mt-0.5 leading-relaxed">
                {permission.message}
              </p>
              <div className="flex flex-wrap items-center gap-2 mt-2">
                <button
                  type="button"
                  onClick={async () => {
                    await api.requestCapturePermission();
                    await refreshMonitorsAndPerm();
                  }}
                  className="px-2.5 py-1 rounded-md bg-amber-600 text-white text-[11px] font-medium hover:bg-amber-700 cursor-pointer"
                >
                  Request Permission
                </button>
                <button
                  type="button"
                  onClick={() => void api.openPrivacySettings()}
                  className="px-2.5 py-1 rounded-md border border-amber-600/30 text-amber-800 dark:text-amber-200 text-[11px] font-medium hover:bg-amber-500/10 cursor-pointer"
                >
                  Open System Settings
                </button>
                <button
                  type="button"
                  onClick={() => void api.relaunchApp()}
                  className="px-2.5 py-1 rounded-md border border-amber-600/30 text-amber-800 dark:text-amber-200 text-[11px] font-medium hover:bg-amber-500/10 cursor-pointer"
                >
                  Restart SnapTest
                </button>
              </div>
            </div>
          </div>
        </div>
      )}

      {/* Resume Previous Session */}
      {latestSession && (
        <div className="mb-4">
          <div className="text-[11px] font-semibold uppercase tracking-wider text-slate-400 mb-1.5">
            Resume Previous Session
          </div>
          <div className="rounded-xl p-3 surface-elevated flex flex-col gap-2.5">
            <div className="flex items-start justify-between gap-3">
              <div className="min-w-0">
                <div className="flex items-center gap-2">
                  <span className="font-semibold text-xs truncate">
                    {latestSession.projectName}
                  </span>
                  <span className="px-1.5 py-0.5 rounded text-[10px] font-medium bg-blue-500/10 text-blue-600 dark:text-blue-400">
                    {latestSession.environment}
                  </span>
                </div>
                <div className="text-xs text-slate-600 dark:text-slate-300 truncate mt-0.5">
                  {latestSession.name}
                </div>
                <div className="flex items-center gap-3 text-[11px] text-slate-400 mt-1">
                  <span>{latestSession.screenshotCount} screenshots</span>
                  <span className="flex items-center gap-1">
                    <Clock className="w-3 h-3" />
                    {formatDateTime(latestSession.updatedAt)}
                  </span>
                </div>
              </div>
            </div>

            {latestThumbs.length > 0 && (
              <div className="grid grid-cols-4 gap-1.5">
                {latestThumbs.map((sc) => (
                  <div
                    key={sc.id}
                    className="aspect-[16/10] rounded-lg overflow-hidden border border-slate-200 dark:border-white/10 bg-slate-100 dark:bg-black/30 relative"
                  >
                    <img
                      src={fileToAssetUrl(sc.thumbnailPath || sc.filePath)}
                      alt={sc.screenshotUid}
                      className="w-full h-full object-cover"
                    />
                    <span className="absolute bottom-0.5 left-0.5 px-1 rounded bg-black/65 text-white font-mono text-[9px]">
                      {sc.screenshotUid}
                    </span>
                  </div>
                ))}
              </div>
            )}

            <div className="flex items-center gap-2">
              <button
                type="button"
                disabled={submitting}
                onClick={() => void handleResume(latestSession.id, true)}
                className="flex-1 h-8 px-3 rounded-lg bg-blue-600 hover:bg-blue-700 text-white text-xs font-semibold flex items-center justify-center gap-1.5 transition-colors cursor-pointer"
              >
                <Images className="w-3.5 h-3.5" />
                <span>
                  {latestSession.screenshotCount > 0
                    ? "Resume & View Screenshots"
                    : "Resume Session"}
                </span>
              </button>
              <button
                type="button"
                disabled={submitting}
                onClick={() => void handleResume(latestSession.id, false)}
                className="h-8 px-3 rounded-lg surface-panel border border-slate-200 dark:border-white/15 hover:bg-slate-100 dark:hover:bg-white/10 text-xs font-medium flex items-center gap-1.5 cursor-pointer"
                title="Resume with compact floating toolbar only"
              >
                <Play className="w-3 h-3" />
                <span>Toolbar Only</span>
              </button>
            </div>
          </div>

          {recentSessions.length > 1 && (
            <div className="mt-1.5 flex items-center gap-1.5 overflow-x-auto pb-1">
              {recentSessions.slice(1, 4).map((s) => (
                <button
                  key={s.id}
                  type="button"
                  disabled={submitting}
                  onClick={() => void handleResume(s.id, s.screenshotCount > 0)}
                  className="px-2.5 py-1 rounded-lg text-[11px] surface-elevated hover:border-blue-500/40 truncate max-w-[140px] cursor-pointer"
                  title={`${s.projectName} • ${s.name} (${s.screenshotCount})`}
                >
                  {s.name} ({s.screenshotCount})
                </button>
              ))}
            </div>
          )}
        </div>
      )}

      {/* Start New Session Form */}
      <form onSubmit={handleStartNew} className="flex flex-col gap-3 flex-1">
        <div className="text-[11px] font-semibold uppercase tracking-wider text-slate-400 flex items-center gap-1.5">
          <Plus className="w-3.5 h-3.5" /> Start New Session
        </div>

        <div className="grid grid-cols-2 gap-2.5">
          <div>
            <label className="block text-[11px] font-medium text-slate-500 dark:text-slate-400 mb-1">
              Project Name
            </label>
            <input
              type="text"
              value={projectName}
              onChange={(e) => setProjectName(e.target.value)}
              placeholder="Default Project"
              className="w-full h-9 px-2.5 rounded-lg text-xs surface-elevated focus:outline-none focus:ring-2 focus:ring-blue-500/40"
            />
          </div>
          <div>
            <label className="block text-[11px] font-medium text-slate-500 dark:text-slate-400 mb-1">
              Session Name
            </label>
            <input
              type="text"
              value={sessionName}
              onChange={(e) => setSessionName(e.target.value)}
              placeholder="Auto-named if empty"
              className="w-full h-9 px-2.5 rounded-lg text-xs surface-elevated focus:outline-none focus:ring-2 focus:ring-blue-500/40"
            />
          </div>
        </div>

        <div>
          <label className="block text-[11px] font-medium text-slate-500 dark:text-slate-400 mb-1">
            Environment
          </label>
          <div className="flex flex-wrap gap-1.5">
            {ENVIRONMENTS.map((env) => (
              <button
                key={env}
                type="button"
                onClick={() => setEnvironment(env)}
                className={`px-2.5 py-1 rounded-lg text-xs font-medium transition-colors cursor-pointer ${
                  environment === env
                    ? "bg-blue-600 text-white"
                    : "surface-elevated hover:bg-slate-200/70 dark:hover:bg-white/10"
                }`}
              >
                {env}
              </button>
            ))}
          </div>
          {environment === "Custom" && (
            <input
              type="text"
              value={customEnv}
              onChange={(e) => setCustomEnv(e.target.value)}
              placeholder="Enter custom environment (e.g. Pre-Prod)"
              className="mt-2 w-full h-9 px-2.5 rounded-lg text-xs surface-elevated focus:outline-none focus:ring-2 focus:ring-blue-500/40"
            />
          )}
        </div>

        <div className="grid grid-cols-2 gap-2.5">
          <div>
            <label className="block text-[11px] font-medium text-slate-500 dark:text-slate-400 mb-1">
              Tester Name <span className="text-slate-400">(optional)</span>
            </label>
            <input
              type="text"
              value={testerName}
              onChange={(e) => setTesterName(e.target.value)}
              placeholder="e.g. Alex"
              className="w-full h-9 px-2.5 rounded-lg text-xs surface-elevated focus:outline-none focus:ring-2 focus:ring-blue-500/40"
            />
          </div>
          <div>
            <label className="block text-[11px] font-medium text-slate-500 dark:text-slate-400 mb-1">
              Build / Version <span className="text-slate-400">(optional)</span>
            </label>
            <input
              type="text"
              value={buildVersion}
              onChange={(e) => setBuildVersion(e.target.value)}
              placeholder="e.g. v2.4.0-rc1"
              className="w-full h-9 px-2.5 rounded-lg text-xs surface-elevated focus:outline-none focus:ring-2 focus:ring-blue-500/40"
            />
          </div>
        </div>

        {error && (
          <div className="text-xs text-rose-600 dark:text-rose-400 bg-rose-500/10 rounded-lg px-3 py-2">
            {error}
          </div>
        )}

        <div className="mt-auto pt-2">
          <button
            type="submit"
            disabled={submitting}
            className="w-full h-10 rounded-xl bg-blue-600 hover:bg-blue-700 active:bg-blue-800 disabled:opacity-50 text-white text-sm font-semibold flex items-center justify-center gap-2 shadow-sm transition-colors cursor-pointer"
          >
            <span>Start Session</span>
            <ArrowRight className="w-4 h-4" />
          </button>
        </div>
      </form>
    </div>
  );
}
