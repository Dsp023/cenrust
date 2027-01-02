<div align="center">
  <img src="app-icon.png" alt="Cenrust Icon" width="112" />
  <h1>Cenrust</h1>
  <p><strong>A fast, minimal, 100% pure Rust application launcher for Windows 11.</strong></p>
  <p>Built with <code>eframe</code> / <code>egui</code> (<code>glow</code>) and native Win32 APIs — no WebView2, no Electron, no Node.js, no JavaScript.</p>
  <p>
    <img alt="Pure Rust" src="https://img.shields.io/badge/Rust-100%25%20Pure-b7410e?logo=rust" />
    <img alt="Platform" src="https://img.shields.io/badge/Platform-Windows%2011-0078D6?logo=windows11" />
    <img alt="Binary Gate" src="https://img.shields.io/badge/Binary%20Gate-%3C%2010%20MB-2ea44f" />
    <img alt="MCP Ready" src="https://img.shields.io/badge/MCP-JSON--RPC%202.0-purple" />
  </p>
</div>

---

## Why Cenrust is Fast & Lightweight

Built with `cargo build --release` (`lto = true`, `codegen-units = 1`, `opt-level = 3`, `panic = "abort"`, `strip = true`):

| Metric | Cenrust |
| --- | --- |
| Binary size gate (CI/Release) | **< 10 MB** stripped standalone executable (`5.7 MB` on Linux release build with `ureq` + `rustls`) |
| Idle private memory | **~50 MB** *(zero idle repaint wakeups when hidden)* |
| Runtime dependencies | **None** — single self-contained `.exe` (no `tokio`, `reqwest`, `wasmtime`, or WebView) |
| UI stack | Native OpenGL (`eframe` / `egui` / `glow`) + Win32 |
| Indexing, scans & HTTP | Background worker threads with `AtomicU64` stale-query cancellation |

- **No browser engine** — Skips WebView2/Chromium startup and per-process memory overhead.
- **Zero-clutter startup** — Opens as a compact matte dark search bar; expands smoothly into a **40% / 60% split-pane** only for rich views (`ClipboardSplit`, `StorageExplorer`, `WeatherCard`, `EmojiPicker`).
- **Zero-copy hot paths** — Uses `Arc<AppEntry>` / `Arc<[u8]>` icons, a reused `SkimMatcherV2`, and cached highlight indices to avoid per-frame allocations.
- **Stale-query cancellation** — Background file searches, storage walks, and weather requests carry monotonic sequence IDs so slow older work never overwrites newer state.
- **RAII Win32 safety** — All handles, DCs, and registry keys are wrapped in RAII guards (`src/win_util.rs`).

---

## Features

### Switchblade-Inspired Matte Dark UI & Split-Pane Engine
- **Minimal Surface** — Deep matte dark (`#121212`) with `12px` outer rounding and a subtle `1px` `#262626` border across 6 theme presets (`SystemAuto`, `Obsidian`, `MicaGlass`, `Ferrite`, `PaperLight`, `Frost`).
- **Borderless Search Bar** — `19px` font, muted placeholder (`#7A7A7A`), and a `2px` accent-colored text cursor caret.
- **Uniform Rows & Soft Selection Pill** — `44px` compact rows with `24×24` left icons, inline muted subtitles to the right of titles, low-contrast `12px` section headers (`#888888`), and a soft elevated selection pill (`#242426`, `8px` radius, `1px` `#333336` stroke).
- **Tactile Keycap Footer** — Slim bottom bar with a top hairline, monochrome Cenrust emblem + active timer/queue status on the left, and rounded dark keycap badges (`Open [↵]`, `Actions [Ctrl] [K]`) on the right.
- **40% / 60% Split-Pane Modes** — Automatically expands to show live full-text clipboard previews, Storage Explorer horizontal bar charts, Open-Meteo weather cards, and large emoji previews.
- **Multi-monitor & DPI aware** — Opens on the monitor under your cursor using `rcWork` (excluding the taskbar) and `GetDpiForMonitor`.

### Smart Windows Search Ranking
- Prioritizes **pinned favorites** → **exact name** → **executable stem** (`cmd.exe`, `wt.exe`, `code.exe`, `calc.exe`, `chrome.exe`) → **Windows shorthand aliases** → **name prefix** → **word-boundary prefix** → **acronyms** → **substring**.
- Built-in shorthand examples: `cmd`, `wt`/`term`, `ps`/`pwsh`, `vsc`/`vscode`/`code`, `exp`, `tm`/`taskmgr`, `cp`/`control`, `calc`, `np`, `snip`, `mspaint`, `regedit`, `devmgmt`, `rdp`, `edge`, `ff`, `wsl`, `settings`.
- Learns launch frequency over time (`%LocalAppData%\Cenrust\usage.json`).

### Window Management & Productivity
- **Window Snapping** — `snap left`, `snap right`, `snap top`, `snap bottom`, `snap center`, `snap max` via Win32 `GetForegroundWindow()`, `MonitorFromWindow()` (`rcWork`), and `SetWindowPos()`.
- **Open Window Switcher** — `w` / `w <query>` (`EnumWindows` + focus/restore).
- **Background Timers** — `timer 5m tea` runs a lightweight `Instant` timer that displays remaining time in the footer and fires a native Windows toast notification when done.
- **Emoji Picker** — `emoji [query]` or `:<query>` searches an embedded static emoji dataset with instant fuzzy matching, split-pane preview, and `Enter`-to-copy.

### Clipboard Pro (`cb` / `Alt+V`)
- **Persistent history** — Saves up to **50** deduplicated entries to `%LOCALAPPDATA%\Cenrust\clipboard.json`.
- **Event-driven & private** — Uses Win32 `WM_CLIPBOARDUPDATE` (`AddClipboardFormatListener`) with zero polling and still honors `ExcludeClipboardContentFromMonitorProcessing` for password managers.
- **Source app tracking & filtering** — Captures the foreground app name on copy; filter by text, app name, or `today`.
- **Queue & Paste** — Press **`Ctrl+Shift+Enter`** to toggle items in the paste queue, then **`Enter`** to copy them joined with newlines.
- **Split-pane preview** — Full monospace preview + metadata (source app, age, character count).

### Storage Explorer & Windows Uninstaller
- **Storage Explorer (`storage [path]`)** — Async directory size walker with horizontal size bars drawn via `egui::Painter` in the split-pane, plus click-to-drill-down and `.. Up` navigation.
- **Windows Uninstaller (`uninstall [app]`)** — Enumerates installed apps from `HKLM`, `WOW6432Node`, and `HKCU` `\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall`, uses 2-step confirmation to launch `UninstallString`, and surfaces matching leftover folders in `%APPDATA%` / `%LOCALAPPDATA%` for safe user-confirmed cleanup.

### Weather & Custom Script Extensions
- **Weather (`weather <city>`)** — Fetches live forecasts from [Open-Meteo](https://open-meteo.com/) (no API key required) on a background thread using lean `ureq` and renders a clean card in `ViewMode::WeatherCard`.
- **Script Extensions (`[scripts.<name>]`)** — Define custom `.ps1`, `.bat`, or `.exe` commands in `%APPDATA%\cenrust\config.toml`; their stdout lines appear as actionable copyable rows.

```toml
[scripts.ip]
name = "Show Local IP"
command = "ipconfig.exe"
args = []
```

### Inline Answers, Dev Utilities & Power Commands
- **Natural-language math & timezones** — Percentage math (`20% off 150`, `15% of 800`, `150 + 20%`), offline timezone conversions (`3pm pst in ist`, `10am utc in est`, `14:30 cet to jst`), standard math (`24 * (3 + 7)`, `sqrt(144)`), unit conversions (`16px to rem`, `10km to mi`, `72f to c`, `2gb to mb`), and hex-to-RGB (`#ff8a3d`).
- **Dev utilities** — `uuid` (UUID v4), `now` / `ts` (Unix & ISO-8601 time), `b64 <text>`, `b64d <text>`, `hex` / `color` (pixel eyedropper).
- **Command prefixes:**
  - `f <query>` / `file <query>` — Debounced async file search (Everything `es.exe` or folder walk)
  - `port <n>` / `kill <n>` — Inspect & terminate active TCP listeners (2-step confirm)
  - `> <command>` — Run in Windows Terminal / PowerShell
  - `? <query>` — Search Google in your default browser
  - `!gh`, `!yt`, `!g`, `!crates` — Custom bangs from `%APPDATA%\cenrust\config.toml`
  - `reload` / `reindex` — Rescan installed apps and reload `config.toml`
- **Unified Actions Menu (`Ctrl+K` / right-click)** — `Open`, `Run as Administrator`, `Open File Location` (`Ctrl+Enter`), `Copy Path`, and `Cenrust Settings...`.
- **Preferred File Manager** — Supports **File Explorer** (default) or **rustyfiles** (`Settings → General → Files`).
- **System actions** — `Lock Screen`, `Sleep`, `Empty Recycle Bin`, `Restart PC`, `Shut Down PC`, and quick Windows settings shortcuts.

---

## Headless CLI & MCP Server

Cenrust inspects `std::env::args()` *before* acquiring the single-instance mutex or initializing `eframe`/OpenGL, so automation commands run headlessly and exit immediately:

```powershell
cenrust search "vs code"   # Print ranked search results as JSON
cenrust clip               # Print persisted clipboard history as JSON
cenrust ports              # Print listening TCP ports as JSON
cenrust mcp                # Start JSON-RPC 2.0 MCP server over stdin/stdout
```

### Exposed MCP Tools
| Tool | Description |
| --- | --- |
| `search_apps` | Search indexed Windows applications and built-in Cenrust actions |
| `list_windows` | List open desktop windows matching an optional filter |
| `get_clipboard_history` | Return recent deduplicated clipboard history entries |
| `list_tcp_ports` | List listening TCP ports and owning processes |
| `search_files` | Search user files matching a query string |

---

## Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Alt+Space` | Toggle Cenrust launcher |
| `Alt+V` | Open Clipboard History split-pane |
| `ArrowDown` / `Ctrl+N` | Select next result |
| `ArrowUp` / `Ctrl+P` | Select previous result |
| `Ctrl+K` | Open / close actions menu for selected row |
| `Enter` | Launch / execute / copy result (or copy joined queue in `cb`) |
| `Ctrl+Enter` | Reveal selected file in preferred file manager |
| `Ctrl+Shift+Enter` | Toggle selected clipboard snippet in **Queue & Paste** |
| `Escape` | Close menu, disarm confirm, clear query, or hide launcher |

---

## Project Structure

```text
cenrust/
├── .github/workflows/
│   ├── ci.yml                  # fmt, clippy (-D warnings), unit tests & <10 MB binary gate
│   └── release.yml             # Automated Windows release builds & SHA-256 checksums on v* tags
├── app-icon.png                # Custom application & tray icon (embedded into .exe)
├── build.rs                    # Converts app-icon.png to ICO & embeds Windows resources
├── Cargo.toml
└── src/
    ├── main.rs                 # Window loop, Win32 chrome, split-pane layout, tray, hotkeys
    ├── view_mode.rs            # ViewMode state machine & Switchblade keycap footer helpers
    ├── theme.rs                # Theme engine (6 presets), matte dark tokens & Windows fonts
    ├── search.rs               # Priority fuzzy ranking, aliases, snippets & command routing
    ├── indexer.rs              # Background Start Menu, App Paths & UWP app indexer
    ├── icons.rs                # Win32 icon extraction, RAII cleanup & PNG disk cache
    ├── action_icons.rs         # Monochrome outline vector icons (egui::Painter)
    ├── files.rs                # Async file search, Explorer/rustyfiles routing & Browse dialog
    ├── system_actions.rs       # Built-in Windows power & system shortcut actions
    ├── elevation.rs            # UAC elevation checks & ShellExecuteW "runas" helpers
    ├── clipboard_history.rs    # Clipboard Pro: JSON persistence, source app & queue paste
    ├── window_switcher.rs      # EnumWindows switcher & Win32 window snapping
    ├── port_killer.rs          # Windows IP Helper TCP port inspector & terminator
    ├── dev_utils.rs            # UUID, timestamp, Base64, unit/color, % math & offline TZ
    ├── timers.rs               # Lightweight background Instant timers & Windows toast
    ├── emoji.rs                # Embedded static emoji dataset & fuzzy picker
    ├── storage.rs              # Async directory size walker & egui::Painter size bars
    ├── uninstaller.rs          # Registry app enumerator & leftover folder detector
    ├── weather.rs              # Open-Meteo background fetcher (ureq) & forecast card
    ├── bangs.rs                # config.toml custom bangs, aliases, snippets & scripts
    ├── cli.rs                  # Headless CLI subcommands (search, clip, ports, mcp)
    ├── mcp.rs                  # Minimal JSON-RPC 2.0 MCP server over stdin/stdout
    ├── settings.rs             # %AppData%\cenrust\config.json persistence & autostart
    ├── settings_ui.rs          # 4-tab Cenrust Settings window
    ├── win_util.rs             # Consolidated Win32 RAII guards
    └── usage.rs                # %LocalAppData%\Cenrust\usage.json frequency tracker
```

---

## Configuration & Data Paths

| Purpose | Path |
| --- | --- |
| Settings | `%APPDATA%\cenrust\config.json` |
| Custom bangs, aliases, snippets & scripts | `%APPDATA%\cenrust\config.toml` |
| Saved window position (fractions) | `%APPDATA%\cenrust\position.txt` |
| Persisted clipboard history | `%LOCALAPPDATA%\Cenrust\clipboard.json` |
| Icon cache (48×48 PNGs) | `%LOCALAPPDATA%\Cenrust\icon-cache\` |
| Launch frequency stats | `%LOCALAPPDATA%\Cenrust\usage.json` |

---

## Building from Source & Releases

### Prerequisites
- **Windows 11** (`x86_64-pc-windows-msvc`)
- **Rust** stable toolchain with Visual Studio C++ Build Tools & Windows SDK

### Commands

```powershell
# Format, lint & run unit tests
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test

# Run in development mode
cargo run

# Build optimized standalone release executable
cargo build --release
```

The stripped release executable is generated at `target\release\cenrust.exe` (enforced `< 10 MB` by CI).

### Creating a Release

Releases are automated via `.github/workflows/release.yml`:

1. Update version in `Cargo.toml` if needed.
2. Push a version tag (`v*`):

```powershell
git tag -a v0.2.5 -m "Cenrust v0.2.5"
git push origin main --tags
```

GitHub Actions automatically verifies the `< 10 MB` binary gate, builds `cenrust.exe`, generates `cenrust.exe.sha256`, and attaches both to the GitHub Release.

---

## Contributing, Security & License

- **Contributing:** See `CONTRIBUTING.md` and `CODE_OF_CONDUCT.md`
- **Changelog:** See `CHANGELOG.md`
- **Security:** See `SECURITY.md`
- **License:** MIT License © 2026 Dsp023
