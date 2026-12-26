# Changelog

All notable changes to Cenrust will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Fixed
- Fixed Windows sign-in startup by switching `auto-launch` to `WindowsEnableMode::CurrentUser`, adding silent `--startup` / `--hidden` tray launch, and surfacing tray autostart errors instead of silently ignoring them.
- Consumed `Ctrl+K` / `Command+K` before `egui::TextEdit` so pressing it toggles the actions menu without deleting text after the cursor (`4900390`).
- Made the `Ctrl K` label on the selected row clickable (`4900390`).

## [0.1.0] - 2026-12-26

### Added
- 100% pure Rust Windows 11 launcher built with `eframe` / `egui` (`glow`) and Win32 APIs (no WebView2, Node.js, or JS runtime).
- Standalone stripped release binary (`4.43 MB`, `~52 MB` idle private RAM).
- Minimal Dark/Light UI with unified orange accent (`#FF8A3D` dark / `#B84700` light), Segoe UI Variable & Cascadia Mono fonts, and match highlighting.
- Clean empty-on-open search bar (apps and results appear only while typing).
- Grouped section labels (`Apps`, `Files`, `Commands`, `Other`), empty-state web search fallback, two-line file rows with middle-shortened parent paths, and `2px` loading line for async background file search.
- Smart Windows search ranking with exe-stem, acronym, and shorthand alias priority (`cmd` → Command Prompt, `wt`, `ps`, `vsc`, `tm`, `cp`, `calc`, `snip`, etc.) and noise filtering.
- Unified `Ctrl+K` / right-click actions menu with `Open`, `Run as Administrator`, `Open File Location`, `Copy Path`, and `Cenrust Settings...`.
- Preferred file manager setting (`File Explorer` or `rustyfiles` with `--select` support and native Browse dialog).
- Multi-monitor work-area positioning (`rcWork`), per-monitor DPI scaling (`GetDpiForMonitor`), and monitor-relative fractional position persistence.
- System tray integration, single-instance protection (`CreateMutexW` + wake event), global hotkeys (`Alt+Space`, `Alt+V`), and Administrator tray tools.
- Dedicated 4-tab `Cenrust Settings` window (`General`, `Shortcuts`, `Search and index`, `About`) with card layout, keyboard-accessible switches, and off-screen host parking (`park_hwnd`).
- Built-in power commands & dev utilities: inline calculator, Windows system actions (2-step confirm for Restart/Shut Down), clipboard history (`Alt+V`), window switcher (`w`), TCP port killer (`port`/`kill`), `uuid`, `now`/`ts`, `b64`, eyedropper (`hex`/`color`), and custom `!bangs`/aliases in `config.toml`.
- Arrow-free 48×48 native Windows icon caching under `%LOCALAPPDATA%\Cenrust\icon-cache\`.

[Unreleased]: https://github.com/Dsp023/cenrust/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/Dsp023/cenrust/releases/tag/v0.1.0
