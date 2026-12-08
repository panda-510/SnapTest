# SnapTest

**Capture. Review. Export.**

SnapTest is a lightweight, offline-first desktop utility for manual QA testers on **Windows 10/11** and **macOS (Apple Silicon & Intel)**. It keeps a compact floating toolbar accessible over any application, provides an immediate non-blocking post-capture review panel with local offline OCR description suggestions, organizes evidence in a responsive screenshot gallery, and exports formatted Excel reports with embedded screenshots.

## Core Features

- **Offline-First & Zero Overhead**: No dashboard, no backend, no cloud sync, no accounts. All data lives locally in SQLite (`WAL` mode) and PNG files under:
  - **macOS**: `~/Library/Application Support/SnapTest/`
  - **Windows**: `%LOCALAPPDATA%\SnapTest\`
- **Floating Toolbar ↔ Screenshots Gallery**:
  - Compact draggable floating toolbar with **Capture** (Full Screen, Active Window, Selected Region), **Screenshots (N)** expand button, **Active Test Case** switcher, live **Pass / Fail / Blocked** counters, **1-click White / Dark Theme toggle**, **Pause/Resume**, **Export**, and **Minimize to Tray / Menu Bar**.
  - Switch seamlessly between the full **Screenshots** gallery view and the compact **Float Bar** (`Minimize2`).
- **Immediate Post-Capture Panel & Capture Feedback**:
  - Subtle camera-flash animation and thumbnail pop confirmation (`"Screenshot captured"`).
  - Non-blocking bottom-right review card with thumbnail preview, optional description, **local offline OCR description suggestion** (`Vision.framework` on macOS, `Windows.Media.Ocr` on Windows, or `tesseract` CLI), `Pass` (`P`), `Fail` (`F`), `Blocked` (`B`), `Not Tested` (`N`), `Save & Continue` (`Enter`), `Preview`, and `Dismiss` (`Esc`).
- **Screenshot Gallery & Full Preview**:
  - Lazy-loaded thumbnail grid with search, filter by status/test case, sort (sequence, newest, oldest), single/multi-select, bulk status/test-case updates, drag-and-drop reordering, and full-size Preview with zoom/fit, bottom filmstrip navigation, and keyboard controls.
- **One-Click Excel Reporting (`rust_xlsxwriter`)**:
  - **Summary** worksheet with session metadata and Pass / Fail / Blocked / Not Tested counts.
  - **Evidence** worksheet with frozen headers, autofilters, borders, status styling, auto-sized row heights, and **embedded scaled PNG screenshots**.

---

## How to Run on macOS

### Prerequisites
- macOS 12+ (macOS 14+ recommended for `ScreenCaptureKit` & `Vision.framework` OCR)
- Xcode Command Line Tools (`xcode-select --install`)
- Node.js 20+ & `pnpm` (`brew install pnpm`)
- Rust stable toolchain (`brew install rustup && /opt/homebrew/opt/rustup/bin/rustup default stable`)

### Development & Production Commands (macOS)

```bash
# 1. Clone and install dependencies
git clone https://github.com/panda-510/SnapTest.git
cd SnapTest
pnpm install

# 2. Ensure Rust/Cargo is on PATH (required if rustup was installed via Homebrew)
export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"

# 3. Run in development mode (hot reload)
pnpm tauri dev

# 4. Run frontend build & Rust test suite
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml

# 5. Build native macOS .app and .dmg installer
CI=true pnpm tauri build --bundles app,dmg

# 6. Launch the built macOS application
open src-tauri/target/release/bundle/macos/SnapTest.app
```

> **macOS Screen Recording Permission**: On first capture, grant **System Settings → Privacy & Security → Screen Recording → SnapTest** (or Terminal if running `pnpm tauri dev`), then click **Restart SnapTest**.

---

## How to Run on Windows (Windows 10 / 11)

### Prerequisites
- Microsoft C++ Build Tools (Desktop development with C++ via Visual Studio Build Tools)
- Microsoft Edge WebView2 Runtime (preinstalled on Windows 11; included on Windows 10)
- Node.js 20+ & `pnpm` (`corepack enable` or `npm install -g pnpm`)
- Rust stable toolchain (`https://win.rustup.rs` or `winget install Rustlang.Rustup`)

### Development & Production Commands (Windows PowerShell)

```powershell
# 1. Clone and install dependencies
git clone https://github.com/panda-510/SnapTest.git
cd SnapTest
pnpm install

# 2. Run in development mode (hot reload)
pnpm tauri dev

# 3. Run frontend build & Rust test suite
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml

# 4. Build Windows executable & NSIS installer
pnpm tauri build --bundles nsis

# 5. Launch the built Windows executable
.\src-tauri\target\release\snaptest.exe
```

To package a standalone Windows Portable ZIP:
```powershell
New-Item -ItemType Directory -Force -Path dist-portable | Out-Null
Copy-Item "src-tauri\target\release\snaptest.exe" "dist-portable\SnapTest.exe"
Compress-Archive -Path "dist-portable\*" -DestinationPath "SnapTest-windows-x64-portable.zip" -Force
```

See [docs/PACKAGING_AND_PERMISSIONS.md](docs/PACKAGING_AND_PERMISSIONS.md) for macOS code signing/notarization, Windows DPI handling, and CI workflow details.
