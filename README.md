# Cenrust

A fast, lightweight, Spotlight-style application launcher for Windows 11 written in **100% pure Rust** using **`eframe` / `egui` (`glow`)** — no WebView2, Node.js, or JavaScript runtime required.

## Features

- **Pure Rust native shell** — Frameless, transparent, always-on-top floating bar with Windows Acrylic vibrancy (`window-vibrancy`) and a liquid-glass Rust-orange rim rendered directly with `egui::Painter`.
- **Global hotkeys & system tray** — Toggle with `Alt+Space` (or left-click the tray icon), open clipboard history with `Alt+V`, and launch or configure Cenrust from the system tray (`Toggle Cenrust`, `Settings...`, `Launch at Windows Startup`, `Quit`).
- **Single-instance protection** — Enforced via Win32 `CreateMutexW`; launching a second `cenrust.exe` brings the existing launcher forward instead of duplicating processes.
- **Background app discovery** — Indexes Start Menu shortcuts (`.lnk`), Windows Registry `App Paths` (`HKLM`/`HKCU`), and Microsoft Store / UWP apps (`Get-StartApps`) off the UI thread.
- **Name-first fuzzy search** — Ranks results via `SkimMatcherV2` with strong display-name bonuses, low-priority subfolder fallbacks, and usage-frequency learning (`%LocalAppData%\Cenrust\usage.json`).
- **Arrow-free native Windows icons** — Extracts crisp 48×48 icons via `IShellItemImageFactory` (falling back to `SHGetFileInfoW`), caches PNGs in `%LocalAppData%\Cenrust\icon-cache\`, manages GDI/COM handles with RAII guards, and paints matching smoked-glass orange vector icons for built-in actions.
- **Built-in Windows system actions**
  - `Lock Screen`, `Sleep`, `Empty Recycle Bin` (`SHEmptyRecycleBinW`)
  - `Restart PC` & `Shut Down PC` (with 2-step in-row confirmation)
  - Quick shortcuts for `Settings`, `Task Manager`, `Control Panel`, `Windows Security`, and `Cenrust Settings`
- **Power commands & prefixes**
  - Inline math calculator (e.g., `24 * (3 + 7)`, `sqrt(144)`) via `meval` — press `Enter` to copy result
  - `> <command>` — Run a command in Windows Terminal (falls back to PowerShell)
  - `? <query>` — Search Google in your default browser (also shown as a fallback row)
  - `f <query>` / `file <query>` — Quick file search (Everything `es.exe` if available, else Desktop/Documents/Downloads + extra configured folders); `Ctrl+Enter` reveals in Explorer
  - `cb` / `cb <filter>` (or `Alt+V`) — In-memory clipboard history (up to 25 deduplicated text snippets)
  - `reload` / `reindex` — Refresh installed app index
- **Dedicated Settings window** — Deferred secondary viewport (`Cenrust Settings`) with **General**, **Shortcuts**, **Search & Index**, and **About** tabs:
  - Live theme switching (`Liquid Glass`, `Obsidian`, `Rust`)
  - Dynamic global hotkey re-registration with conflict detection & rollback
  - Startup and hide-on-blur toggles, max result limit (`3–15`)
  - Extra file search folders, excluded folder names, index rebuild, cache/usage cleanup, and reset defaults

## Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Alt+Space` | Toggle Cenrust launcher |
| `Alt+V` | Open Clipboard History |
| `ArrowDown` / `Ctrl+N` | Select next result |
| `ArrowUp` / `Ctrl+P` | Select previous result |
| `Enter` | Launch app, copy math/clipboard item, run action, or open search |
| `Ctrl+Enter` | Reveal selected file in Explorer |
| `Escape` | Disarm confirmation, clear query, or hide window |

## Project Structure

```text
cenrust/
├── app-icon.png             # Application & tray icon (embedded into .exe by build.rs)
├── build.rs                 # Converts app-icon.png to ICO & embeds Windows resources
├── Cargo.toml
└── src/
    ├── main.rs              # Single-instance lock, eframe/egui app, tray, hotkeys, Win32 focus
    ├── search.rs            # Name-first fuzzy search, calculator, prefixes & launcher
    ├── indexer.rs           # Background Start Menu, App Paths & UWP app indexer
    ├── icons.rs             # Win32 icon extraction, RAII cleanup & PNG disk cache
    ├── ui_icons.rs          # Smoked-glass & orange stroke vector icons (egui::Painter)
    ├── system_actions.rs    # Built-in Windows power & system shortcut actions
    ├── files.rs             # Everything es.exe + folder search & Explorer reveal
    ├── clipboard_history.rs # Background arboard clipboard watcher (25 items)
    ├── settings.rs          # %APPDATA%\cenrust\config.json persistence & autostart
    ├── settings_ui.rs       # 4-tab Cenrust Settings viewport
    └── usage.rs             # %LOCALAPPDATA%\Cenrust\usage.json launch frequency tracker
```

## Configuration & Data Paths

- **Settings:** `%APPDATA%\cenrust\config.json`
- **Icon cache:** `%LOCALAPPDATA%\Cenrust\icon-cache\`
- **Usage stats:** `%LOCALAPPDATA%\Cenrust\usage.json`

## Building from Source

### Prerequisites

- **Windows 11** (`x86_64-pc-windows-msvc`)
- **Rust** stable toolchain with Visual Studio C++ Build Tools and Windows SDK

### Build & Run

```powershell
# Type-check & verify
cargo check

# Run in development mode
cargo run

# Build optimized release binary
cargo build --release
```

The standalone executable is output to `target\release\cenrust.exe`.
