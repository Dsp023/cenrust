<div align="center">
  <img src="app-icon.png" alt="Cenrust Icon" width="112" />
  <h1>Cenrust</h1>
  <p><strong>A fast, minimal, 100% pure Rust application launcher for Windows 11.</strong></p>
  <p>Built with <code>eframe</code> / <code>egui</code> (<code>glow</code>) and native Win32 APIs — no WebView2, no Electron, no Node.js, no JavaScript.</p>
  <p>
    <img alt="Pure Rust" src="https://img.shields.io/badge/Rust-100%25-FF8A3D?style=flat-square&logo=rust&logoColor=white" />
    <img alt="Platform" src="https://img.shields.io/badge/Windows-11%20x64-1D1D1F?style=flat-square&logo=windows11&logoColor=white" />
    <img alt="Binary Size" src="https://img.shields.io/badge/release-.exe%204.43%20MB-29292C?style=flat-square" />
    <img alt="Version" src="https://img.shields.io/badge/version-v0.1.0-B84700?style=flat-square" />
  </p>
</div>

---

## Why Cenrust is Fast & Lightweight

Measured on Windows 11 (`x86_64-pc-windows-msvc`, `cargo build --release` with `lto = true`, `codegen-units = 1`, `opt-level = 3`, `strip = true`):

| Metric | Cenrust (`v0.1.0` Release) |
| --- | --- |
| Standalone executable | **4.43 MB** (`4,648,448` bytes) |
| Idle private memory | **~52 MB** *(working set ~93 MB with GPU OpenGL context)* |
| Runtime dependencies | **None** — single self-contained `.exe` |
| UI stack | Native OpenGL (`eframe` / `egui` / `glow`) + Win32 |
| Indexing & file search | Background worker threads (UI thread never blocks) |

- **No browser engine** — Skips WebView2/Chromium startup and per-process memory overhead.
- **Zero-clutter startup** — Opens as a clean `640px` search bar; apps and results appear only while typing.
- **Stale-query cancellation** — Background file searches carry a monotonic sequence ID so slow older scans never overwrite newer results.
- **Cached arrow-free icons** — Native Windows icons are extracted once as 48×48 PNGs with RAII GDI/COM handle cleanup and reused from disk.

---

## Features

### Minimal Native UI & Multi-Monitor Support
- **Dark & Light themes** — Follows Windows by default (`System`, `Dark`, `Light`) with crisp neutral surfaces and a single unified orange accent (`#FF8A3D` dark / `#B84700` light).
- **Clean typography** — Loads Windows system fonts (`Segoe UI Variable` / `Segoe UI` and `Cascadia Mono` / `Consolas`).
- **Match highlighting** — Highlights matched characters directly inside result titles using character-level (UTF-8-safe) fuzzy indices.
- **Grouped results** — Organizes hits into `Apps`, `Files`, `Commands`, and `Other` ordered by each group's top match while keeping keyboard selection synchronized.
- **File rows & empty state** — Shows two-line file entries with middle-shortened parent paths, a `2px` loading line after `150ms` of background file search, and a clean empty-state web search fallback.
- **Multi-monitor & DPI aware** — Opens on the monitor under your cursor using `rcWork` (excluding the taskbar) and `GetDpiForMonitor`. Drag the search bar padding to reposition; the location is saved as monitor-relative fractions so it adapts cleanly across scaling and unplugged monitors.
- **Focus & single instance** — Enforced via Win32 `CreateMutexW` and a named wake event; relaunching `cenrust.exe` focuses the existing bar. Automatically hides when switching apps/tabs (`hide_on_blur`).

### Smart Windows Search Ranking
- Prioritizes **exact name** → **executable stem** (`cmd.exe`, `wt.exe`, `code.exe`, `calc.exe`, `chrome.exe`) → **Windows shorthand aliases** → **name prefix** → **word-boundary prefix** → **acronyms** → **substring**, while suppressing noisy scattered or subtitle-only matches.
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
- System tray includes `Toggle Cenrust`, `Settings...`, `Restart as Administrator` (shows `(Admin)` when elevated), `Open Terminal (Admin)`, `Launch at Windows Startup`, and `Quit`.

### Preferred File Manager (`File Explorer` or `rustyfiles`)
- Choose between **File Explorer** (default) and **rustyfiles** in **Settings → General → Files**.
- Supports opening folders, `Ctrl+Enter` reveal, `Open File Location`, and `Open folder` from Settings (`rustyfiles.exe --select <file>` verified against `rustyfiles` source).
- Auto-detects indexed `rustyfiles`, includes a native **Browse** picker / paste field, and falls back to File Explorer with a toast if the executable is missing.
- Adds a `"Search files for '<query>'"` fallback row using `search-ms:query=...` when File Explorer is selected.

### Power Commands, Window Switcher & Dev Utilities
- **Inline calculator** — Type math expressions (e.g., `24 * (3 + 7)`, `sqrt(144)`) via `meval`; `Enter` copies the result.
- **System actions** — `Lock Screen`, `Sleep`, `Empty Recycle Bin`, `Restart PC` & `Shut Down PC` (with 2-step confirmation), plus quick shortcuts for `Settings`, `Task Manager`, `Control Panel`, `Windows Security`, and `Cenrust Settings`.
- **Command prefixes:**
  - `f <query>` / `file <query>` — Async file search (Everything `es.exe` if installed, else Desktop / Documents / Downloads + extra configured folders)
  - `cb` / `cb <filter>` (or **`Alt+V`**) — In-memory clipboard history (up to 25 deduplicated snippets)
  - `w <query>` — Open Window Switcher (`EnumWindows` + focus/restore)
  - `port <n>` / `kill <n>` — Inspect & terminate active TCP listeners (`GetExtendedTcpTable`, 2-step confirm)
  - `> <command>` — Run in Windows Terminal / PowerShell
  - `? <query>` — Search Google in your default browser
  - `reload` / `reindex` — Rescan installed apps and reload `config.toml`
- **Dev generators:** `uuid` (UUID v4), `now` / `ts` (Unix & ISO-8601 time), `b64 <text>` (Base64 encode), `hex` / `color` (pixel eyedropper).
- **Custom bangs & aliases** — Auto-created in `%AppData%\cenrust\config.toml` (`!gh`, `!yt`, `!g`, `!crates`, plus custom aliases).

### Dedicated Settings Window
- Open from the tray menu or by typing `cenrust settings` (or right-click → `Cenrust Settings...`).
- Clean opaque dark/light card layout with keyboard-accessible toggle switches, orange-trailing slider, and 4 scrollable tabs: **General**, **Shortcuts**, **Search and index**, and **About**.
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
├── app-icon.png             # Custom application & tray icon (embedded into .exe)
├── build.rs                 # Converts app-icon.png to ICO & embeds Windows resources
├── Cargo.toml
└── src/
    ├── main.rs              # Window loop, Win32 chrome, multi-monitor positioning, tray, hotkeys
    ├── theme.rs             # Dark/light palettes, Windows font loading & visuals
    ├── search.rs            # Priority fuzzy ranking, aliases, calculator & prefixes
    ├── indexer.rs           # Background Start Menu, App Paths & UWP app indexer
    ├── icons.rs             # Win32 icon extraction, RAII cleanup & PNG disk cache
    ├── action_icons.rs      # Crisp monochrome outline vector icons (egui::Painter)
    ├── files.rs             # Async file search, Explorer/rustyfiles routing & Browse dialog
    ├── system_actions.rs    # Built-in Windows power & system shortcut actions
    ├── elevation.rs         # UAC elevation checks & ShellExecuteW "runas" helpers
    ├── clipboard_history.rs # Background arboard clipboard watcher (25 items)
    ├── window_switcher.rs   # Win32 EnumWindows switcher
    ├── port_killer.rs       # Windows IP Helper TCP port inspector & terminator
    ├── dev_utils.rs         # UUID, timestamp, Base64 & eyedropper utilities
    ├── bangs.rs             # %AppData%\cenrust\config.toml custom bangs & aliases
    ├── settings.rs          # %AppData%\cenrust\config.json persistence & autostart
    ├── settings_ui.rs       # 4-tab Cenrust Settings window (card layout & switches)
    └── usage.rs             # %LocalAppData%\Cenrust\usage.json frequency tracker
```

---

## Configuration & Data Paths

| Purpose | Path |
| --- | --- |
| Settings | `%APPDATA%\cenrust\config.json` |
| Custom bangs & aliases | `%APPDATA%\cenrust\config.toml` |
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
# Type-check & verify
cargo check

# Run in development mode
cargo run

# Build optimized standalone release executable
cargo build --release
```

The stripped release executable is generated at `target\release\cenrust.exe` (**4.43 MB**).

### Creating a Release
1. Update `version` in `Cargo.toml` if needed.
2. Run `cargo build --release`.
3. Tag and push:
   ```powershell
   git tag -a v0.1.0 -m "Cenrust v0.1.0"
   git push origin main --tags
   ```
4. Attach `target\release\cenrust.exe` as the release asset on GitHub Releases.

---

## Contributing, Security & License

- **Contributing:** See [CONTRIBUTING.md](CONTRIBUTING.md) and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)
- **Changelog:** See [CHANGELOG.md](CHANGELOG.md)
- **Security:** See [SECURITY.md](SECURITY.md)
- **License:** [MIT License](LICENSE) © 2026 Dsp023
