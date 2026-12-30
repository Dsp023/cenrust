<div align="center">
  <img src="app-icon.png" alt="Cenrust Icon" width="112" />
  <h1>Cenrust</h1>
  <p><strong>A fast, minimal, 100% pure Rust application launcher for Windows 11.</strong></p>
  <p>Built with <code>eframe</code> / <code>egui</code> (<code>glow</code>) and native Win32 APIs — no WebView2, no Electron, no Node.js, no JavaScript.</p>
  <p>
    <img alt="Pure Rust" src="https://img.shields.io/badge/Rust-100%25%20Pure-b7410e?logo=rust" />
    <img alt="Platform" src="https://img.shields.io/badge/Platform-Windows%2011-0078D6?logo=windows11" />
    <img alt="Binary Size" src="https://img.shields.io/badge/Binary-3.06%20MB-2ea44f" />
    <img alt="Version" src="https://img.shields.io/badge/Version-v0.2.0-blue" />
  </p>
</div>

---

## Why Cenrust is Fast & Lightweight

Measured on Windows 11 (`x86_64-pc-windows-msvc`, `cargo build --release` with `lto = true`, `codegen-units = 1`, `opt-level = 3`, `strip = true`):

| Metric | Cenrust (`v0.2.0` Release) |
| --- | --- |
| Standalone executable | **3.06 MB** (`3,211,776` bytes — **30.9% smaller** than `v0.1.0`) |
| Idle private memory | **~50 MB** *(zero idle repaint wakeups when hidden)* |
| Runtime dependencies | **None** — single self-contained `.exe` |
| UI stack | Native OpenGL (`eframe` / `egui` / `glow`) + Win32 |
| Indexing & file search | Background worker threads with `120ms` debounce (UI thread never blocks) |

- **No browser engine** — Skips WebView2/Chromium startup and per-process memory overhead.
- **Zero-clutter startup** — Opens as a clean customizable search bar (`520–820px`); apps and results appear only while typing.
- **Zero-copy hot paths** — Uses `Arc<AppEntry>` / `Arc<[u8]>` icons, a reused `SkimMatcherV2`, and cached highlight indices to avoid per-frame allocations.
- **Stale-query cancellation** — Background file searches carry a monotonic sequence ID and `120ms` debounce so slow older scans never overwrite newer results.
- **Cached arrow-free icons** — Native Windows icons are extracted once as 48×48 PNGs with RAII GDI/COM handle cleanup and reused from disk.

---

## Features

### Custom Theme Engine & Minimal Native UI
- **6 Original Theme Presets** — Live-previewable themes built for Windows 11: `SystemAuto`, `Obsidian`, `MicaGlass`, `Ferrite` (signature Rust copper-orange), `PaperLight`, and `Frost`.
- **Customizable Accents & Geometry** — Pick from accent swatches or enter any custom `#RRGGBB` hex color; tune row density (`Compact` / `Comfortable`), window width (`520–820px`), max visible rows, and corner radius (`0–16px`).
- **Optional Hints & Badges** — Toggle the slim bottom keybind footer (`↵ Launch · Right-click Options · Esc Hide`) and right-aligned `Ctrl K` row action badges.
- **Clean typography** — Uses native Windows system fonts (`Segoe UI Variable` / `Segoe UI` and `Cascadia Mono` / `Consolas`) with zero bundled font bloat.
- **Match highlighting & grouped results** — Highlights matched characters directly inside titles using UTF-8-safe fuzzy indices, grouped into `Apps`, `Files`, `Commands`, and `Other`.
- **Multi-monitor & DPI aware** — Opens on the monitor under your cursor using `rcWork` (excluding the taskbar) and `GetDpiForMonitor`. Drag the search bar padding to reposition; the location is saved as monitor-relative fractions.
- **Focus & single instance** — Enforced via Win32 `CreateMutexW` and a named wake event; relaunching `cenrust.exe` focuses the existing bar. Supports `hide_on_blur` and optional `clear_query_on_hide`.

### Smart Windows Search Ranking
- Prioritizes **pinned favorites** → **exact name** → **executable stem** (`cmd.exe`, `wt.exe`, `code.exe`, `calc.exe`, `chrome.exe`) → **Windows shorthand aliases** → **name prefix** → **word-boundary prefix** → **acronyms** → **substring**, while suppressing noisy scattered or subtitle-only matches.
- Built-in shorthand examples:
  - `cmd` → **Command Prompt**
  - `wt` / `term` → **Windows Terminal**
  - `ps` / `pwsh` → **PowerShell**
  - `vsc` / `vscode` / `code` → **Visual Studio Code**
  - `exp` → **File Explorer**
  - `tm` / `taskmgr` → **Task Manager**
  - `cp` / `control` → **Control Panel**
  - `calc`, `np`, `snip`, `mspaint`, `regedit`, `devmgmt`, `rdp`, `edge`, `ff`, `wsl`, `settings`
- Learns your launch frequency over time (`%LocalAppData%\Cenrust\usage.json`).

### Unified Actions Menu & Administrator Tools
- Press **`Ctrl+K`** or **right-click** any row for the shared actions menu:
  - `Open` (`Enter`)
  - `Run as Administrator` (elevates via Win32 `ShellExecuteW` `"runas"`, handling UAC cancel gracefully)
  - `Open File Location` (`Ctrl+Enter`)
  - `Copy Path`
  - `Cenrust Settings...`
- Inline toast notifications surface launch or execution errors clearly instead of failing silently.
- System tray includes `Toggle Cenrust`, `Settings...`, `Restart as Administrator` (shows `(Admin)` when elevated), `Open Terminal (Admin)`, `Launch at Windows Startup`, and `Quit`.

### Preferred File Manager (`File Explorer` or `rustyfiles`)
- Choose between **File Explorer** (default) and **rustyfiles** in **Settings → General → Files**.
- Supports opening folders, `Ctrl+Enter` reveal, `Open File Location`, and `Open folder` from Settings (`rustyfiles.exe --select <file>`).
- Auto-detects indexed `rustyfiles`, includes a native **Browse** picker / paste field, and falls back to File Explorer with a toast if the executable is missing.
- Adds a `"Search files for '<query>'"` fallback row using `search-ms:query=...` when File Explorer is selected.

### Power Commands, Event-Driven Clipboard & Dev Utilities
- **Inline calculator & converters** — Evaluate math (`24 * (3 + 7)`, `sqrt(144)`), unit conversions (`16px to rem`, `10km to mi`, `72f to c`, `2gb to mb`), and color conversions (`#ff8a3d` → `rgb(...)`); press `Enter` to copy.
- **Event-driven clipboard history (`cb` / `Alt+V`)** — Powered by native Win32 `AddClipboardFormatListener` (`WM_CLIPBOARDUPDATE`) with zero background polling, automatic password-manager exclusion (`ExcludeClipboardContentFromMonitorProcessing`), pause capture toggle, and one-click clear.
- **System actions** — `Lock Screen`, `Sleep`, `Empty Recycle Bin`, `Restart PC` & `Shut Down PC` (with 2-step confirmation), plus quick shortcuts for `Settings`, `Task Manager`, `Control Panel`, `Windows Security`, and `Cenrust Settings`.
- **Command prefixes:**
  - `f <query>` / `file <query>` — Debounced async file search (Everything `es.exe` if installed, else Desktop / Documents / Downloads + extra configured folders)
  - `cb` / `cb <filter>` (or **`Alt+V`**) — In-memory clipboard history (up to 25 deduplicated snippets)
  - `w <query>` — Open Window Switcher (`EnumWindows` + focus/restore)
  - `port <n>` / `kill <n>` — Inspect & terminate active TCP listeners (`GetExtendedTcpTable`, 2-step confirm)
  - `> <command>` — Run in Windows Terminal / PowerShell
  - `? <query>` — Search Google in your default browser
  - `reload` / `reindex` — Rescan installed apps and reload `config.toml`
- **Dev utilities:** `uuid` (UUID v4), `now` / `ts` (Unix & ISO-8601 time), `b64 <text>` (Base64 encode), `b64d <text>` (Base64 decode), `hex` / `color` (pixel eyedropper).
- **Custom bangs, snippets & pinned favorites** — Auto-created in `%AppData%\cenrust\config.toml` (`!gh`, `!yt`, `!g`, `!crates`, `[snippets]`, `pinned`, and custom aliases).

### Dedicated Settings Window
- Open from the tray menu or by typing `cenrust settings` (or right-click → `Cenrust Settings...`).
- Live-themed card layout with keyboard-accessible toggle switches, sliders, and 4 scrollable tabs: **General**, **Shortcuts**, **Search and index**, and **About**.
- Keeps Settings responsive via off-screen host parking (`park_hwnd`) when opened from search or the tray.

---

## Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Alt+Space` | Toggle Cenrust launcher |
| `Alt+V` | Open Clipboard History |
| `ArrowDown` / `Ctrl+N` | Select next result |
| `ArrowUp` / `Ctrl+P` | Select previous result |
| `Ctrl+K` | Open / close actions menu for selected row |
| `Enter` | Launch / execute / copy result |
| `Ctrl+Enter` | Reveal selected file in preferred file manager |
| `Escape` | Close menu, disarm confirm, clear query, or hide launcher |

---

## Project Structure

```text
cenrust/
├── .github/workflows/
│   ├── ci.yml                  # fmt, clippy (-D warnings), unit tests & <5 MB binary gate
│   └── release.yml             # Automated Windows release builds & SHA-256 checksums on v* tags
├── app-icon.png                # Custom application & tray icon (embedded into .exe)
├── build.rs                    # Converts app-icon.png to ICO & embeds Windows resources
├── Cargo.toml
└── src/
    ├── main.rs                 # Window loop, Win32 chrome, multi-monitor positioning, tray, hotkeys
    ├── theme.rs                # CenRust Theme Engine (6 presets), accents, Windows fonts & visuals
    ├── search.rs               # Priority fuzzy ranking, aliases, snippets, pinned boosts & prefixes
    ├── indexer.rs              # Background Start Menu, App Paths & UWP app indexer
    ├── icons.rs                # Win32 icon extraction, RAII cleanup & PNG disk cache
    ├── action_icons.rs         # Crisp monochrome outline vector icons (egui::Painter)
    ├── files.rs                # Async file search, Explorer/rustyfiles routing & Browse dialog
    ├── system_actions.rs       # Built-in Windows power & system shortcut actions
    ├── elevation.rs            # UAC elevation checks & ShellExecuteW "runas" helpers
    ├── clipboard_history.rs    # Event-driven Win32 WM_CLIPBOARDUPDATE watcher (25 items)
    ├── window_switcher.rs      # Win32 EnumWindows switcher
    ├── port_killer.rs          # Windows IP Helper TCP port inspector & terminator
    ├── dev_utils.rs            # UUID, timestamp, Base64 encode/decode, unit/color converters & eyedropper
    ├── bangs.rs                # %AppData%\cenrust\config.toml custom bangs, snippets & aliases
    ├── settings.rs             # %AppData%\cenrust\config.json persistence & autostart
    ├── settings_ui.rs          # 4-tab Cenrust Settings window (live theme preview, cards & switches)
    ├── win_util.rs             # Consolidated Win32 RAII guards (HandleGuard, RegKeyGuard, ScreenDcGuard)
    └── usage.rs                # %LocalAppData%\Cenrust\usage.json frequency tracker
```

---

## Configuration & Data Paths

| Purpose | Path |
| --- | --- |
| Settings | `%APPDATA%\cenrust\config.json` |
| Custom bangs, snippets & aliases | `%APPDATA%\cenrust\config.toml` |
| Saved window position (fractions) | `%APPDATA%\cenrust\position.txt` |
| Icon cache (48×48 PNGs) | `%LOCALAPPDATA%\Cenrust\icon-cache\` |
| Launch frequency stats | `%LOCALAPPDATA%\Cenrust\usage.json` |

---

## Building from Source & Releases

### Prerequisites
- **Windows 11** (`x86_64-pc-windows-msvc`)
- **Rust** stable toolchain with Visual Studio C++ Build Tools & Windows SDK

### Commands

```powershell
# Type-check, lint & run unit tests
cargo clippy --all-targets -- -D warnings
cargo test

# Run in development mode
cargo run

# Build optimized standalone release executable
cargo build --release
```

The stripped release executable is generated at `target\release\cenrust.exe` (3.06 MB).

### Creating a Release

Releases are automated via `.github/workflows/release.yml`:

1. Update version in `Cargo.toml` if needed.
2. Push a version tag (`v*`):

```powershell
git tag -a v0.2.0 -m "Cenrust v0.2.0"
git push origin main --tags
```

GitHub Actions automatically verifies the `< 5 MB` binary gate, builds `cenrust.exe`, generates `cenrust.exe.sha256`, and attaches both to the GitHub Release.

---

## Contributing, Security & License

- **Contributing:** See `CONTRIBUTING.md` and `CODE_OF_CONDUCT.md`
- **Changelog:** See `CHANGELOG.md`
- **Security:** See `SECURITY.md`
- **License:** MIT License © 2026 Dsp023
