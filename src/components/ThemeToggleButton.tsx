import { Moon, Sun } from "lucide-react";
import { useAppStore } from "../store/useAppStore";

interface ThemeToggleButtonProps {
  showLabel?: boolean;
  className?: string;
}

export function ThemeToggleButton({
  showLabel = false,
  className = "",
}: ThemeToggleButtonProps) {
  const { config, updateConfig } = useAppStore();
  const pref = config?.theme ?? "system";
  const systemDark =
    typeof window !== "undefined" &&
    window.matchMedia("(prefers-color-scheme: dark)").matches;
  const isDark = pref === "dark" || (pref === "system" && systemDark);

  const toggle = () => {
    void updateConfig({ theme: isDark ? "light" : "dark" });
  };

  return (
    <button
      type="button"
      onClick={toggle}
      title={isDark ? "Switch to Light (White) Theme" : "Switch to Dark Theme"}
      className={`h-8 rounded-lg flex items-center justify-center gap-1.5 transition-colors cursor-pointer ${
        showLabel ? "px-2.5 text-xs font-medium surface-elevated hover:bg-slate-200/70 dark:hover:bg-white/10" : "w-8 hover:bg-slate-100 dark:hover:bg-white/10 text-slate-600 dark:text-slate-300"
      } ${className}`}
    >
      {isDark ? (
        <Sun className="w-3.5 h-3.5 text-amber-400" />
      ) : (
        <Moon className="w-3.5 h-3.5 text-slate-600" />
      )}
      {showLabel && <span>{isDark ? "White" : "Dark"}</span>}
    </button>
  );
}
