import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import { api, fileToAssetUrl } from "../api/tauri";
import type { RegionSnapshot } from "../types";

export function RegionOverlayWindow() {
  const [snapshot, setSnapshot] = useState<RegionSnapshot | null>(null);
  const [startPt, setStartPt] = useState<{ x: number; y: number } | null>(null);
  const [currPt, setCurrPt] = useState<{ x: number; y: number } | null>(null);
  const containerRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    invoke<RegionSnapshot | null>("get_pending_region")
      .then((snap) => setSnapshot(snap))
      .catch(() => {});
  }, []);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        void api.cancelRegionCapture(snapshot?.previewPath ?? "");
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [snapshot?.previewPath]);

  const rect =
    startPt && currPt
      ? {
          x: Math.min(startPt.x, currPt.x),
          y: Math.min(startPt.y, currPt.y),
          width: Math.abs(currPt.x - startPt.x),
          height: Math.abs(currPt.y - startPt.y),
        }
      : null;

  const handleMouseUp = async () => {
    if (!snapshot || !rect || !containerRef.current) {
      setStartPt(null);
      setCurrPt(null);
      return;
    }

    if (rect.width < 6 || rect.height < 6) {
      setStartPt(null);
      setCurrPt(null);
      return;
    }

    const bounds = containerRef.current.getBoundingClientRect();
    await api.commitRegionCapture(
      {
        monitorId: snapshot.monitor.id,
        x: Math.round(rect.x),
        y: Math.round(rect.y),
        width: Math.round(rect.width),
        height: Math.round(rect.height),
        viewportWidth: Math.round(bounds.width),
        viewportHeight: Math.round(bounds.height),
      },
      snapshot.previewPath
    );
  };

  if (!snapshot) {
    return <div className="w-screen h-screen bg-black/40 cursor-crosshair" />;
  }

  return (
    <div
      ref={containerRef}
      onMouseDown={(e) => {
        if (e.button !== 0) return;
        const pt = { x: e.clientX, y: e.clientY };
        setStartPt(pt);
        setCurrPt(pt);
      }}
      onMouseMove={(e) => {
        if (!startPt) return;
        setCurrPt({ x: e.clientX, y: e.clientY });
      }}
      onMouseUp={() => void handleMouseUp()}
      className="relative w-screen h-screen overflow-hidden cursor-crosshair select-none"
    >
      {/* Frozen crisp monitor backdrop */}
      <img
        src={fileToAssetUrl(snapshot.previewPath)}
        alt="Capture Backdrop"
        draggable={false}
        className="w-full h-full object-fill pointer-events-none"
      />

      {/* Dimming layer */}
      <div className="absolute inset-0 bg-black/35 pointer-events-none" />

      {/* Hint Pill */}
      {!rect && (
        <div className="absolute top-6 left-1/2 -translate-x-1/2 px-4 py-2 rounded-full bg-slate-900/90 text-white text-xs font-medium shadow-lg pointer-events-none border border-white/15">
          Drag to select screenshot region • Press <kbd className="px-1.5 py-0.5 bg-white/15 rounded">Esc</kbd> to cancel
        </div>
      )}

      {/* Active Selection Box */}
      {rect && rect.width > 0 && rect.height > 0 && (
        <>
          <div
            style={{
              left: `${rect.x}px`,
              top: `${rect.y}px`,
              width: `${rect.width}px`,
              height: `${rect.height}px`,
            }}
            className="absolute border-2 border-blue-400 bg-transparent shadow-[0_0_0_9999px_rgba(0,0,0,0.45)] pointer-events-none"
          />
          <div
            style={{
              left: `${rect.x}px`,
              top: `${Math.max(8, rect.y - 28)}px`,
            }}
            className="absolute px-2 py-0.5 rounded bg-slate-900/90 text-white font-mono text-[11px] pointer-events-none border border-white/15"
          >
            {Math.round(rect.width)} × {Math.round(rect.height)}
          </div>
        </>
      )}
    </div>
  );
}
