# Contributing to Cenrust

Thanks for helping improve **Cenrust**! Bug reports, ranking tweaks, UI polish, and pull requests are all welcome.

## Development Setup

### Prerequisites
- **Windows 11** (`x86_64-pc-windows-msvc`)
- **Rust** stable toolchain (with `rustfmt` and `clippy`)
- **Visual Studio C++ Build Tools** (MSVC) and the **Windows SDK**

### Build & Verify

```powershell
# Type-check quickly
cargo check

# Build & run debug binary
cargo build
cargo run

# Build optimized release binary
cargo build --release
```

> If `link.exe` is not found in your shell, initialize the MSVC environment first using `vcvars64.bat` from your Visual Studio Build Tools installation.

## Project Architecture

Cenrust is intentionally **100% pure Rust** (`eframe` / `egui` / `glow` + native Win32 via `windows`). Keep pull requests free of Node.js, WebView2, or JS/TS/HTML/CSS dependencies.

- `src/main.rs` — Window loop, Win32 focus/multi-monitor positioning, tray icon, global hotkeys, and UI rendering
- `src/theme.rs` — Dark/light palettes, system font loading, and `egui::Visuals`
- `src/search.rs` — Fuzzy ranking, shorthand aliases, inline calculator, and command prefixes
- `src/indexer.rs` — Background Start Menu, Registry `App Paths`, and UWP app indexing
- `src/icons.rs` — Native Windows icon extraction and PNG disk caching
- `src/files.rs` — File search, `File Explorer` / `rustyfiles` launcher routing, and native browse dialog
- `src/settings.rs` / `src/settings_ui.rs` — Configuration persistence and the 4-tab Settings window

## Engineering Guidelines

1. **Never block the UI thread** — Run filesystem scanning, icon extraction, and slow OS queries on background threads.
2. **Clean up Win32 handles** — Close every `HANDLE`, `HKEY`, `HDC`, `HICON`, or `HBITMAP` you acquire using RAII drop guards.
3. **Zero compiler errors & minimal warnings** — Run `cargo check` before submitting a PR and avoid adding unnecessary `#[allow(...)]` attributes.
4. **Stay minimal & fast** — Prefer small, focused dependencies and flat native styling consistent with the existing dark/light palettes (`#FF8A3D` dark / `#B84700` light accent).
5. **No secrets or personal paths** — Keep config examples generic (`%APPDATA%\cenrust`, `%LOCALAPPDATA%\Cenrust`).

## Pull Request Process

1. Fork the repository and create a branch from `main` (e.g., `fix/alias-ranking` or `feat/new-bang`).
2. Keep each PR focused on a single bug fix or feature.
3. Run `cargo check` and `cargo build` and note what you tested manually (e.g., Dark/Light mode, `Alt+Space`, `Ctrl+K`, multi-monitor DPI if relevant).
4. Write a clear PR description explaining **why** the change is needed and include screenshots for visual changes.

## Reporting Bugs & Requesting Features

- Open a [Bug Report](https://github.com/Dsp023/cenrust/issues/new?template=bug_report.yml) or [Feature Request](https://github.com/Dsp023/cenrust/issues/new?template=feature_request.yml).
- Include your Windows build (`winver`), Cenrust version, and steps to reproduce.

By contributing to Cenrust, you agree that your contributions will be licensed under the [MIT License](LICENSE).
