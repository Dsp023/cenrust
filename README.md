# Cenrust

A fast, lightweight, Spotlight-style application launcher for Windows 11 built with **Rust**, **Tauri v2**, **React**, **TypeScript**, and **Tailwind CSS**.

## Features

- **Global hotkey & system tray** — Press `Alt+Space` anywhere (or left-click the tray icon) to toggle the frameless, always-on-top floating bar with reliable Win32 foreground focus handling.
- **Background app discovery** — Indexes Start Menu shortcuts (`.lnk`) and Microsoft Store / UWP apps (`Get-StartApps`) off the main thread, deduplicates entries, and filters out uninstallers and documentation links.
- **Fuzzy search** — Fast ranking via `SkimMatcherV2` with boosts for exact, prefix, and word-boundary matches.
- **Native Windows icons** — Extracts real `.lnk`/`.exe` icons via `SHGetFileInfoW` and UWP/Store icons via `IShellItemImageFactory`, caches them as PNGs in `%LocalAppData%\Cenrust\icon-cache\`, and manages all GDI/COM handles with RAII guards.
- **Inline calculator** — Evaluates math expressions (e.g., `24 * (3 + 7)`, `sqrt(144)`) via `meval` and copies the result to the clipboard on `Enter`.
- **Quick command prefixes**
  - `> <command>` — Runs a command in Windows Terminal (falls back to PowerShell).
  - `? <query>` — Searches Google in your default browser (also available as a fallback row for non-empty queries).
  - `reload` / `reindex` — Refreshes the installed app index in the background.
- **Keyboard-first UI** — Dynamic window sizing based on result count with full keyboard and mouse navigation.

## Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Alt+Space` | Toggle Cenrust window |
| `ArrowDown` / `Ctrl+N` | Select next result |
| `ArrowUp` / `Ctrl+P` | Select previous result |
| `Enter` | Launch app, copy math result, run command, or open search |
| `Escape` | Clear query, or hide window when empty |

## Tech Stack

- **Desktop shell & OS integration:** Tauri v2, Rust, `windows` (v0.58)
- **Plugins:** `tauri-plugin-global-shortcut`, `tauri-plugin-clipboard-manager`, `tauri-plugin-opener`
- **Search, math & icons:** `fuzzy-matcher`, `meval`, `image`
- **Frontend:** React 19, TypeScript, Vite, Tailwind CSS v4

## Project Structure

```text
cenrust/
├── src/
│   ├── App.tsx          # Spotlight UI, keyboard navigation, dynamic resizing
│   ├── index.css        # Tailwind v4 & transparent window styles
│   └── main.tsx         # React entry point
└── src-tauri/
    ├── src/
    │   ├── commands.rs  # Search, launch, clipboard, shell & reindex commands
    │   ├── icons.rs     # Win32 icon extraction, RAII cleanup & PNG cache
    │   ├── indexer.rs   # Background Start Menu & UWP app indexer
    │   ├── lib.rs       # Tauri builder, tray, global hotkey & Win32 focus
    │   └── main.rs      # Application entry point
    ├── capabilities/    # Tauri v2 capability permissions
    ├── Cargo.toml
    └── tauri.conf.json
```

## Development

### Prerequisites

- **Windows 11** (primary target)
- **Rust** (`x86_64-pc-windows-msvc` toolchain) with Visual Studio C++ Build Tools and Windows SDK
- **Node.js** 18+ and npm
- **WebView2 Runtime** (pre-installed on Windows 11)

### Setup & Run

```powershell
npm install
npm run tauri dev
```

### Build

```powershell
npm run build
npm run tauri build
```

## Verification

```powershell
# Frontend typecheck & bundle
npm run build

# Rust backend check
cd src-tauri
cargo check
```
