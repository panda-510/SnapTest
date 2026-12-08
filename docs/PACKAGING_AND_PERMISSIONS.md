# SnapTest — Platform Permissions, Architecture & Packaging Guide

## 1. Local Data & Storage Layout

SnapTest is 100% offline-first. No cloud storage, accounts, or telemetry are used.

- **macOS**: `~/Library/Application Support/SnapTest/`
- **Windows**: `%LOCALAPPDATA%\SnapTest\`

```text
SnapTest/
├── config.json
├── database/
│   └── snaptest.db           (SQLite in WAL mode for crash recovery)
├── projects/
│   └── <project-slug>/
│       └── <ENV>/
│           └── <session-slug>/
│               ├── screenshots/
│               │   ├── 001_<id>.png
│               │   └── .thumbs/
│               │       └── 001_<id>_thumb.png
│               └── reports/
│                   └── SnapTest_<Project>_<Session>_<Timestamp>.xlsx
└── templates/
```

---

## 2. macOS Permissions & Behavior

### Screen Recording & Automation Permissions
macOS requires explicit **Screen Recording** consent (`CoreGraphics` `CGPreflightScreenCaptureAccess` / `CGRequestScreenCaptureAccess` and `ScreenCaptureKit` `SCScreenshotManager` on macOS 14+).

- On macOS 14+, SnapTest uses native `ScreenCaptureKit` (`SCScreenshotManager` via `native/macos_capture.m`) with Retina HiDPI scaling and excludes SnapTest's own toolbar windows automatically; on macOS 12–13 it falls back to `xcap`.
- On first capture (or from **Settings → Platform Capture Permissions**), if permission has not been granted, SnapTest registers itself with macOS Screen Recording (`CGRequestScreenCaptureAccess`) and surfaces **Request Permission**, **Open System Settings**, **Restart SnapTest**, and **Re-check** actions instead of failing silently.
- Grant path: **System Settings → Privacy & Security → Screen Recording → enable SnapTest**, then click **Restart SnapTest** so macOS applies the TCC grant to the running process.
- `tauri.conf.json` configures `signingIdentity: "-"` so local/CI builds bind `Info.plist` (`NSScreenCaptureUsageDescription`, `NSAppleEventsUsageDescription`, `NSHighResolutionCapable=true`) to `com.snaptest.utility` for reliable macOS TCC tracking.
- Optional **Capture active browser URL** defaults to `false` (opt-in in Settings) so testers are not prompted for macOS Automation access unless enabled.

### Apple Silicon & Intel Support
- Native Apple Silicon (`aarch64-apple-darwin`) and Intel (`x86_64-apple-darwin`) targets are supported.
- Menu bar status item (`TrayIconBuilder`) provides quick access to Capture, Gallery, Export, Pause/Resume, Toolbar toggle, Session switcher, Settings, and Quit.

### Code Signing & Notarization (for Public Distribution)
Unsigned `.dmg` builds trigger macOS Gatekeeper ("unidentified developer") warnings on other Macs. For public GitHub Releases:
1. Enroll in the **Apple Developer Program** and obtain a **Developer ID Application** certificate.
2. Set `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD` (app-specific password), and `APPLE_TEAM_ID` in GitHub Actions secrets.
3. Sign with Hardened Runtime (`codesign --options runtime`) and notarize via `xcrun notarytool submit --wait` + `xcrun stapler staple`.

---

## 3. Windows 10 & Windows 11 Behavior

- **Display Scaling & Multiple Monitors**: Tauri 2 runs with Per-Monitor V2 DPI awareness; `xcap` captures each monitor at native physical pixel resolution. Region capture scales logical viewport coordinates to physical pixels automatically.
- **Active Window Capture**: Uses Win32 `GetForegroundWindow` + `DwmGetWindowAttribute(DWMWA_EXTENDED_FRAME_BOUNDS)` and skips SnapTest's own PID so clicking **Snap** on the floating toolbar captures the application under test rather than the toolbar itself.
- **Always-on-Top & System Tray**: The floating toolbar uses `alwaysOnTop: true` and minimizes to the Windows System Tray (`TrayIconBuilder`) when closed/minimized.
- **WebView2 Runtime**: Windows 11 includes Microsoft Edge WebView2 by default; Windows 10 builds include WebView2 via the NSIS installer bootstrapper or standard Windows Updates.

### Windows Distribution
- **Portable ZIP**: Contains `SnapTest.exe` (single self-contained executable with bundled SQLite and frontend assets; zero external runtime required).
- **NSIS Installer**: Optional per-user installer generated via `pnpm tauri build --bundles nsis`.

---

## 4. Global Keyboard Shortcuts & Conflict Handling

| Action | macOS Default | Windows Default |
|---|---|---|
| Capture Screenshot | `Cmd + Shift + S` | `Ctrl + Shift + S` |
| Open Gallery | `Cmd + Shift + G` | `Ctrl + Shift + G` |
| Export Excel Report | `Cmd + Shift + E` | `Ctrl + Shift + E` |

All shortcuts can be customized in **Settings → Global Keyboard Shortcuts**. If an OS or third-party app already claims a shortcut, SnapTest reports the conflict clearly in Settings without crashing.
