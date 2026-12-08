import type { ScreenshotStatus, ThemePreference } from "../types";

export function applyTheme(pref: ThemePreference) {
  const root = document.documentElement;
  const prefersDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
  const useDark = pref === "dark" || (pref === "system" && prefersDark);
  if (useDark) {
    root.classList.add("dark");
  } else {
    root.classList.remove("dark");
  }
}

export function isTypingElement(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null;
  if (!el) return false;
  return (
    el.tagName === "INPUT" ||
    el.tagName === "TEXTAREA" ||
    el.tagName === "SELECT" ||
    el.isContentEditable
  );
}

export function isMacPlatform(): boolean {
  return navigator.platform.toLowerCase().includes("mac");
}

export function formatShortTime(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });
}

export function formatDateTime(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString([], {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function formatBytes(bytes: number): string {
  if (bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  const idx = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
  const val = bytes / Math.pow(1024, idx);
  return `${val >= 10 || idx === 0 ? val.toFixed(0) : val.toFixed(1)} ${units[idx]}`;
}

export function statusColorClasses(status: ScreenshotStatus): string {
  switch (status) {
    case "Pass":
      return "bg-emerald-500/12 text-emerald-700 dark:text-emerald-300 border-emerald-500/30";
    case "Fail":
      return "bg-rose-500/12 text-rose-700 dark:text-rose-300 border-rose-500/30";
    case "Blocked":
      return "bg-amber-500/12 text-amber-700 dark:text-amber-300 border-amber-500/30";
    default:
      return "bg-slate-500/10 text-slate-600 dark:text-slate-400 border-slate-500/20";
  }
}

export function statusDotClass(status: ScreenshotStatus): string {
  switch (status) {
    case "Pass":
      return "bg-emerald-500";
    case "Fail":
      return "bg-rose-500";
    case "Blocked":
      return "bg-amber-500";
    default:
      return "bg-slate-400";
  }
}

export const ALL_STATUSES: ScreenshotStatus[] = ["Not Tested", "Pass", "Fail", "Blocked"];
