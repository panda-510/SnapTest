import { useEffect, useMemo } from "react";
import { useAppStore } from "./store/useAppStore";
import { GalleryWindow } from "./windows/GalleryWindow";
import { PostCaptureWindow } from "./windows/PostCaptureWindow";
import { PreviewWindow } from "./windows/PreviewWindow";
import { RegionOverlayWindow } from "./windows/RegionOverlayWindow";
import { SessionWindow } from "./windows/SessionWindow";
import { SettingsWindow } from "./windows/SettingsWindow";
import { ToolbarWindow } from "./windows/ToolbarWindow";

export function App() {
  const init = useAppStore((s) => s.init);

  const windowType = useMemo(() => {
    const params = new URLSearchParams(window.location.search);
    return params.get("window") || "toolbar";
  }, []);

  useEffect(() => {
    let cleanup: (() => void) | undefined;
    init()
      .then((fn) => {
        cleanup = fn;
      })
      .catch((err) => {
        console.error("SnapTest init failed:", err);
      });
    return () => {
      if (cleanup) cleanup();
    };
  }, [init]);

  switch (windowType) {
    case "session":
      return <SessionWindow />;
    case "gallery":
      return <GalleryWindow />;
    case "preview":
      return <PreviewWindow />;
    case "settings":
      return <SettingsWindow />;
    case "region-overlay":
      return <RegionOverlayWindow />;
    case "post-capture":
      return <PostCaptureWindow />;
    default:
      return <ToolbarWindow />;
  }
}

export default App;
