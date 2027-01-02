#![windows_subsystem = "windows"]

mod action_icons;
mod bangs;
mod cli;
mod clipboard_history;
mod dev_utils;
mod elevation;
mod emoji;
mod files;
mod icons;
mod indexer;
mod mcp;
mod port_killer;
mod search;
mod settings;
mod settings_ui;
mod storage;
mod system_actions;
mod theme;
mod timers;
mod uninstaller;
mod usage;
mod view_mode;
mod weather;
mod win_util;
mod window_switcher;

use action_icons::draw_action_icon;
use bangs::{BangsConfig, load_or_create_bangs_config};
use clipboard_history::{ClipboardHistory, write_clipboard_text};
use dev_utils::run_eyedropper;
use eframe::egui::{
    self, Align2, Color32, ColorImage, CornerRadius, FontId, Id, Key, Margin, Pos2, Rect, RichText,
    Stroke, TextureHandle, TextureOptions, Vec2, ViewportBuilder, ViewportCommand, ViewportId,
};
use elevation::{
    has_filesystem_path, is_process_elevated, launch_elevated, open_terminal_admin,
    restart_as_admin,
};
use files::open_in_file_manager;
use fuzzy_matcher::FuzzyMatcher;
use fuzzy_matcher::skim::SkimMatcherV2;
use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use icons::{clear_cached_icons, decode_png_rgba};
use indexer::{AppEntry, spawn_background_index};
use port_killer::terminate_port_process;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use search::{launch_detached, run_shell_command, search_items};
use settings::{
    CenrustSettings, DEFAULT_CLIPBOARD_HOTKEY, DEFAULT_TOGGLE_HOTKEY, config_dir,
    is_autostart_enabled, load_settings, parse_hotkey, save_settings_to_disk,
    set_autostart_enabled,
};
use settings_ui::{SettingsAction, SettingsViewState, render_settings_ui};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use system_actions::execute_system_action;
use theme::{Palette, apply_clean_visuals, install_windows_fonts, resolve_theme_palette};
use timers::{TimerManager, format_duration, notify_timer_done};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{
    Icon as TrayIconImage, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};
use usage::UsageTracker;
use view_mode::{SPLIT_PANE_HEIGHT, ViewMode, draw_keycap_footer};
use window_switcher::{focus_window, snap_foreground_window};

const WINDOW_WIDTH: f32 = 640.0;
const SEARCH_ROW_HEIGHT: f32 = 58.0; // 8px inset + 50px field
const FOOTER_HEIGHT: f32 = 34.0;
const LIST_PAD_Y: f32 = 8.0;
const TOAST_HEIGHT: f32 = 24.0;
const EMPTY_HEADER_HEIGHT: f32 = 26.0;
const SECTION_LABEL_HEIGHT: f32 = 28.0;
const MENU_WIDTH: f32 = 250.0;
const MENU_ITEM_HEIGHT: f32 = 30.0;
const MENU_PAD: f32 = 6.0;
const MENU_ITEM_COUNT: usize = 5;
const MENU_HEIGHT: f32 = (MENU_ITEM_COUNT as f32) * MENU_ITEM_HEIGHT + MENU_PAD * 2.0;
const MAX_VISIBLE_HEIGHT: f32 = 560.0;

#[derive(Debug, Clone)]
enum AppEvent {
    ShowLauncher,
    HideLauncher,
    OpenClipboard,
    OpenSettings,
    RestartAsAdmin,
    OpenTerminalAdmin,
    ToggleAutostart,
    Quit,
    AppsUpdated,
    FileSearchDone {
        seq: u64,
        results: Vec<Arc<AppEntry>>,
    },
    StorageScanDone {
        seq: u64,
        snapshot: storage::StorageSnapshot,
    },
    WeatherDone {
        seq: u64,
        result: Result<weather::WeatherForecast, String>,
    },
    ScriptDone {
        result: Result<Vec<AppEntry>, String>,
    },
    ColorPicked(Option<String>),
}

#[derive(Debug, Clone)]
struct ContextMenuState {
    entry: Arc<AppEntry>,
    pos: Pos2,
    selected: usize,
    anchor_bottom_right: bool,
    pending_confirm: bool,
}

#[cfg(windows)]
mod win_native {
    use crate::settings::config_dir;
    use std::sync::atomic::{AtomicBool, Ordering};
    use windows::Win32::Foundation::{
        CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM, POINT, RECT, WPARAM,
    };
    use windows::Win32::Graphics::Dwm::{
        DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
        DwmSetWindowAttribute,
    };
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, MONITORINFO,
        MonitorFromPoint,
    };
    use windows::Win32::System::Threading::{
        AttachThreadInput, CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, GetCurrentThreadId,
        OpenEventW, SetEvent, WaitForSingleObject,
    };
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    use windows::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, GetCursorPos, GetForegroundWindow, GetSystemMetrics, GetWindowRect,
        GetWindowThreadProcessId, HWND_TOPMOST, IsWindowVisible, PostMessageW, SM_CXSCREEN,
        SM_CYSCREEN, SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOSIZE,
        SetForegroundWindow, SetWindowPos, ShowWindow, WM_NULL,
    };
    use windows::core::w;

    static PARKED: AtomicBool = AtomicBool::new(false);
    static SETTINGS_OPEN: AtomicBool = AtomicBool::new(false);

    pub fn is_parked() -> bool {
        PARKED.load(Ordering::SeqCst)
    }

    pub fn clear_parked() {
        PARKED.store(false, Ordering::SeqCst);
    }

    pub fn set_settings_open(open: bool) {
        SETTINGS_OPEN.store(open, Ordering::SeqCst);
    }

    pub fn is_settings_open() -> bool {
        SETTINGS_OPEN.load(Ordering::SeqCst)
    }

    pub struct SingleInstanceGuard(
        #[allow(dead_code)] HANDLE,
        #[allow(dead_code)] Option<HANDLE>,
    );

    const SHOW_EVENT_NAME: windows::core::PCWSTR = w!("Global\\CenrustShowEvent");

    pub fn apply_dwm_chrome(hwnd_raw: isize, is_dark: bool) {
        let target = HWND(hwnd_raw as *mut _);
        unsafe {
            let corner = DWMWCP_ROUND.0 as u32;
            let _ = DwmSetWindowAttribute(
                target,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner as *const _ as *const _,
                std::mem::size_of::<u32>() as u32,
            );
            let dark: u32 = if is_dark { 1 } else { 0 };
            let _ = DwmSetWindowAttribute(
                target,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark as *const _ as *const _,
                std::mem::size_of::<u32>() as u32,
            );
        }
    }

    pub fn acquire_single_instance() -> Option<(SingleInstanceGuard, Option<isize>)> {
        let mutex =
            unsafe { CreateMutexW(None, true, w!("Global\\CenrustSingleInstanceMutex")) }.ok()?;
        let last_err = unsafe { GetLastError() };
        if last_err == ERROR_ALREADY_EXISTS {
            unsafe {
                let _ = CloseHandle(mutex);
                if let Ok(ev) = OpenEventW(EVENT_MODIFY_STATE, false, SHOW_EVENT_NAME) {
                    let _ = SetEvent(ev);
                    let _ = CloseHandle(ev);
                }
            }
            return None;
        }

        let show_ev = unsafe { CreateEventW(None, false, false, SHOW_EVENT_NAME) }.ok();
        let show_ev_raw = show_ev.map(|h| h.0 as isize);
        Some((SingleInstanceGuard(mutex, show_ev), show_ev_raw))
    }

    pub fn poll_show_event(event_raw: isize) -> bool {
        let handle = HANDLE(event_raw as *mut _);
        unsafe { WaitForSingleObject(handle, 0).0 == 0 }
    }

    pub fn wake_window_loop(hwnd_raw: isize) {
        let target = HWND(hwnd_raw as *mut _);
        unsafe {
            let _ = PostMessageW(target, WM_NULL, WPARAM(0), LPARAM(0));
        }
    }

    fn monitor_work_and_scale(monitor: HMONITOR) -> Option<(RECT, f32)> {
        if monitor.is_invalid() {
            return None;
        }
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !unsafe { GetMonitorInfoW(monitor, &mut info).as_bool() } {
            return None;
        }
        let mut dpi_x = 96u32;
        let mut dpi_y = 96u32;
        let scale = if unsafe {
            GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y).is_ok()
        } && dpi_x > 0
        {
            dpi_x as f32 / 96.0
        } else {
            1.0
        };
        Some((info.rcWork, scale))
    }

    fn active_monitor_work_and_scale() -> (RECT, f32) {
        let mut pt = POINT::default();
        let _ = unsafe { GetCursorPos(&mut pt) };
        let monitor = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
        if let Some(pair) = monitor_work_and_scale(monitor) {
            return pair;
        }
        let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        (
            RECT {
                left: 0,
                top: 0,
                right: w,
                bottom: h,
            },
            1.0,
        )
    }

    pub fn window_dpi_scale(_hwnd_raw: isize) -> f32 {
        active_monitor_work_and_scale().1
    }

    pub fn is_hwnd_visible(hwnd_raw: isize) -> bool {
        if is_parked() {
            return false;
        }
        let target = HWND(hwnd_raw as *mut _);
        unsafe { IsWindowVisible(target).as_bool() }
    }

    pub fn is_hwnd_foreground(hwnd_raw: isize) -> bool {
        let target = HWND(hwnd_raw as *mut _);
        unsafe { GetForegroundWindow() == target }
    }

    pub fn force_foreground(hwnd_raw: isize) {
        let target = HWND(hwnd_raw as *mut _);
        unsafe {
            let fg = GetForegroundWindow();
            let cur_tid = GetCurrentThreadId();
            let fg_tid = GetWindowThreadProcessId(fg, None);
            let attached = fg_tid != 0
                && fg_tid != cur_tid
                && AttachThreadInput(fg_tid, cur_tid, true).as_bool();
            let _ = BringWindowToTop(target);
            let _ = SetForegroundWindow(target);
            if attached {
                let _ = AttachThreadInput(fg_tid, cur_tid, false);
            }
        }
    }

    fn load_saved_fractions() -> Option<(f32, f32)> {
        let path = config_dir()?.join("position.txt");
        let content = std::fs::read_to_string(path).ok()?;
        let (fx_s, fy_s) = content.trim().split_once(',')?;
        let fx = fx_s.trim().parse::<f32>().ok()?;
        let fy = fy_s.trim().parse::<f32>().ok()?;
        // Reject legacy pixel coordinates outside [0.0, 1.0].
        if fx.is_finite()
            && fy.is_finite()
            && (0.0..=1.0).contains(&fx)
            && (0.0..=1.0).contains(&fy)
        {
            Some((fx, fy))
        } else {
            None
        }
    }

    fn save_position(left: i32, top: i32) {
        if left <= -30000 || top <= -30000 {
            return;
        }
        let monitor = unsafe { MonitorFromPoint(POINT { x: left, y: top }, MONITOR_DEFAULTTONULL) };
        let Some((work, _)) = monitor_work_and_scale(monitor) else {
            return;
        };
        let work_w = (work.right - work.left) as f32;
        let work_h = (work.bottom - work.top) as f32;
        if work_w <= 1.0 || work_h <= 1.0 {
            return;
        }
        let fx = ((left - work.left) as f32 / work_w).clamp(0.0, 1.0);
        let fy = ((top - work.top) as f32 / work_h).clamp(0.0, 1.0);
        if let Some(dir) = config_dir()
            && std::fs::create_dir_all(&dir).is_ok()
        {
            let _ = std::fs::write(dir.join("position.txt"), format!("{fx:.6},{fy:.6}"));
        }
    }

    pub fn park_hwnd(hwnd_raw: isize) {
        let target = HWND(hwnd_raw as *mut _);
        unsafe {
            if !is_parked() && IsWindowVisible(target).as_bool() {
                let mut rect = RECT::default();
                if GetWindowRect(target, &mut rect).is_ok() {
                    save_position(rect.left, rect.top);
                }
            }
            PARKED.store(true, Ordering::SeqCst);
            let _ = SetWindowPos(
                target,
                HWND_TOPMOST,
                -32000,
                -32000,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE,
            );
            let _ = ShowWindow(target, SW_SHOWNOACTIVATE);
        }
    }

    pub fn hide_hwnd(hwnd_raw: isize) {
        let target = HWND(hwnd_raw as *mut _);
        unsafe {
            if !is_parked() && IsWindowVisible(target).as_bool() {
                let mut rect = RECT::default();
                if GetWindowRect(target, &mut rect).is_ok() {
                    save_position(rect.left, rect.top);
                }
            }
            let _ = ShowWindow(target, SW_HIDE);
        }
    }

    pub fn show_and_center_hwnd(hwnd_raw: isize, logical_width: f32, _pixels_per_point: f32) {
        clear_parked();
        let target = HWND(hwnd_raw as *mut _);
        let (work, scale) = active_monitor_work_and_scale();
        let work_w = (work.right - work.left) as f32;
        let work_h = (work.bottom - work.top) as f32;
        let phys_w = logical_width * scale;
        let mut rect = RECT::default();
        let phys_h =
            if unsafe { GetWindowRect(target, &mut rect).is_ok() } && rect.bottom > rect.top {
                (rect.bottom - rect.top) as f32
            } else {
                (crate::SEARCH_ROW_HEIGHT + crate::LIST_PAD_Y) * scale
            };

        let (raw_x, raw_y) = if let Some((fx, fy)) = load_saved_fractions() {
            (
                work.left as f32 + fx * work_w,
                work.top as f32 + fy * work_h,
            )
        } else {
            (
                work.left as f32 + (work_w - phys_w) * 0.5,
                work.top as f32 + work_h * 0.22,
            )
        };

        let max_x = (work.right as f32 - phys_w).max(work.left as f32);
        let max_y = (work.bottom as f32 - phys_h).max(work.top as f32);
        let x = raw_x.clamp(work.left as f32, max_x).round() as i32;
        let y = raw_y.clamp(work.top as f32, max_y).round() as i32;

        unsafe {
            let _ = SetWindowPos(
                target,
                HWND_TOPMOST,
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE,
            );
            let _ = ShowWindow(target, SW_SHOW);
        }
        force_foreground(hwnd_raw);
    }
}

#[cfg(not(windows))]
mod win_native {
    pub struct SingleInstanceGuard;
    pub fn apply_dwm_chrome(_hwnd_raw: isize, _is_dark: bool) {}
    pub fn acquire_single_instance() -> Option<(SingleInstanceGuard, Option<isize>)> {
        Some((SingleInstanceGuard, None))
    }
    pub fn poll_show_event(_event_raw: isize) -> bool {
        false
    }
    pub fn wake_window_loop(_hwnd_raw: isize) {}
    pub fn window_dpi_scale(_hwnd_raw: isize) -> f32 {
        1.0
    }
    pub fn is_hwnd_visible(_hwnd_raw: isize) -> bool {
        true
    }
    pub fn is_hwnd_foreground(_hwnd_raw: isize) -> bool {
        true
    }
    pub fn force_foreground(_hwnd_raw: isize) {}
    pub fn is_parked() -> bool {
        false
    }
    pub fn clear_parked() {}
    pub fn set_settings_open(_open: bool) {}
    pub fn is_settings_open() -> bool {
        false
    }
    pub fn park_hwnd(_hwnd_raw: isize) {}
    pub fn hide_hwnd(_hwnd_raw: isize) {}
    pub fn show_and_center_hwnd(_hwnd_raw: isize, _logical_width: f32, _ppp: f32) {}
}

fn run_entry_as_admin(entry: &AppEntry) -> Result<bool, String> {
    let target = entry.launch_target.trim();
    if target.is_empty() {
        return Err("No target to run as Administrator.".to_string());
    }
    if entry.entry_type == "command" {
        return launch_elevated(
            "powershell.exe",
            Some(&format!("-NoExit -Command {target}")),
        );
    }
    if target.starts_with("shell:") {
        return launch_elevated("explorer.exe", Some(target));
    }
    launch_elevated(target, None)
}

struct CenrustApp {
    apps: Arc<RwLock<Vec<Arc<AppEntry>>>>,
    usage: UsageTracker,
    clipboard: ClipboardHistory,
    settings: CenrustSettings,
    bangs: BangsConfig,
    matcher: SkimMatcherV2,
    settings_view: Arc<Mutex<SettingsViewState>>,
    pending_settings_actions: Arc<Mutex<Vec<SettingsAction>>>,

    hotkey_manager: Option<GlobalHotKeyManager>,
    toggle_hk: Option<HotKey>,
    clipboard_hk: Option<HotKey>,
    active_toggle_id: Arc<Mutex<Option<u32>>>,
    active_clip_id: Arc<Mutex<Option<u32>>>,
    tray_autostart_item: CheckMenuItem,
    _tray_icon: Option<TrayIcon>,

    rx: Receiver<AppEvent>,
    tx: mpsc::Sender<AppEvent>,
    ctx_slot: Arc<Mutex<Option<egui::Context>>>,
    shared_hwnd: Arc<AtomicIsize>,

    main_hwnd: Option<isize>,
    last_is_dark: Option<bool>,
    visible: bool,
    start_hidden: bool,
    settings_open: Arc<AtomicBool>,
    opened_at: Instant,
    was_focused: bool,
    need_focus_input: bool,
    select_all_on_focus: bool,

    query: String,
    results: Vec<Arc<AppEntry>>,
    result_highlights: Vec<Vec<usize>>,
    section_headers: Vec<(usize, &'static str)>,
    scroll_to_selected: bool,
    selected_index: usize,
    file_search_gen: Arc<AtomicU64>,
    file_search_started: Option<Instant>,
    confirm_action_id: Option<String>,
    context_menu: Option<ContextMenuState>,
    toast: Option<(bool, String, Instant)>,
    last_height: f32,
    icon_textures: HashMap<String, TextureHandle>,
    view_mode: ViewMode,
    timers: TimerManager,
    storage_scan_gen: Arc<AtomicU64>,
    storage_snapshot: Option<storage::StorageSnapshot>,
    storage_loading: bool,
    weather_gen: Arc<AtomicU64>,
    weather_forecast: Option<weather::WeatherForecast>,
    weather_loading: bool,
    weather_error: Option<String>,
}

impl CenrustApp {
    #[allow(clippy::too_many_arguments)]
    fn new(
        cc: &eframe::CreationContext<'_>,
        initial_settings: CenrustSettings,
        hotkey_manager: Option<GlobalHotKeyManager>,
        toggle_hk: Option<HotKey>,
        clipboard_hk: Option<HotKey>,
        active_toggle_id: Arc<Mutex<Option<u32>>>,
        active_clip_id: Arc<Mutex<Option<u32>>>,
        tray_autostart_item: CheckMenuItem,
        tray_icon: Option<TrayIcon>,
        rx: Receiver<AppEvent>,
        tx: mpsc::Sender<AppEvent>,
        ctx_slot: Arc<Mutex<Option<egui::Context>>>,
        shared_hwnd: Arc<AtomicIsize>,
        startup_warning: Option<String>,
        start_hidden: bool,
    ) -> Self {
        let apps = Arc::new(RwLock::new(Vec::new()));
        let usage = UsageTracker::load();
        let clipboard = ClipboardHistory::load();
        clipboard.set_paused(initial_settings.pause_clipboard_capture);
        clipboard.start_watcher();
        let bangs = load_or_create_bangs_config();

        if let Ok(mut slot) = ctx_slot.lock() {
            *slot = Some(cc.egui_ctx.clone());
        }

        install_windows_fonts(&cc.egui_ctx);
        let p = resolve_theme_palette(
            initial_settings.effective_theme_preset(),
            initial_settings.custom_accent_hex.as_deref(),
        );
        apply_clean_visuals(&cc.egui_ctx, p, true);

        let notify_tx = tx.clone();
        let notify_ctx = cc.egui_ctx.clone();
        spawn_background_index(apps.clone(), move || {
            let _ = notify_tx.send(AppEvent::AppsUpdated);
            notify_ctx.request_repaint();
        });

        let settings_view = Arc::new(Mutex::new(SettingsViewState::new(initial_settings.clone())));

        let mut this = Self {
            apps,
            usage,
            clipboard,
            settings: initial_settings,
            bangs,
            matcher: SkimMatcherV2::default(),
            settings_view,
            pending_settings_actions: Arc::new(Mutex::new(Vec::new())),
            hotkey_manager,
            toggle_hk,
            clipboard_hk,
            active_toggle_id,
            active_clip_id,
            tray_autostart_item,
            _tray_icon: tray_icon,
            rx,
            tx,
            ctx_slot,
            shared_hwnd,
            main_hwnd: None,
            last_is_dark: None,
            visible: !start_hidden,
            start_hidden,
            settings_open: Arc::new(AtomicBool::new(false)),
            opened_at: Instant::now(),
            was_focused: false,
            need_focus_input: !start_hidden,
            select_all_on_focus: true,
            query: String::new(),
            results: Vec::new(),
            result_highlights: Vec::new(),
            section_headers: Vec::new(),
            scroll_to_selected: false,
            selected_index: 0,
            file_search_gen: Arc::new(AtomicU64::new(0)),
            file_search_started: None,
            confirm_action_id: None,
            context_menu: None,
            toast: startup_warning.map(|msg| (true, msg, Instant::now() + Duration::from_secs(8))),
            last_height: 0.0,
            icon_textures: HashMap::new(),
            view_mode: ViewMode::Search,
            timers: TimerManager::default(),
            storage_scan_gen: Arc::new(AtomicU64::new(0)),
            storage_snapshot: None,
            storage_loading: false,
            weather_gen: Arc::new(AtomicU64::new(0)),
            weather_forecast: None,
            weather_loading: false,
            weather_error: None,
        };

        this.refresh_search(false);
        this
    }

    fn start_weather_fetch(&mut self, city: String, ctx: &egui::Context) {
        let seq = self
            .weather_gen
            .fetch_add(1, Ordering::Relaxed)
            .wrapping_add(1);
        self.view_mode = ViewMode::WeatherCard;
        self.weather_forecast = None;
        self.weather_error = None;
        self.weather_loading = true;
        let tx = self.tx.clone();
        let repaint_ctx = ctx.clone();
        let weather_gen = self.weather_gen.clone();
        weather::spawn_weather_fetch(city, weather_gen, seq, move |done_seq, result| {
            let _ = tx.send(AppEvent::WeatherDone {
                seq: done_seq,
                result,
            });
            repaint_ctx.request_repaint();
        });
    }

    fn start_storage_scan(&mut self, root: std::path::PathBuf, ctx: &egui::Context) {
        let seq = self
            .storage_scan_gen
            .fetch_add(1, Ordering::Relaxed)
            .wrapping_add(1);
        self.view_mode = ViewMode::StorageExplorer(root.clone());
        self.storage_snapshot = None;
        self.storage_loading = true;
        let tx = self.tx.clone();
        let repaint_ctx = ctx.clone();
        let scan_gen = self.storage_scan_gen.clone();
        storage::spawn_storage_scan(root, scan_gen, seq, move |done_seq, snapshot| {
            let _ = tx.send(AppEvent::StorageScanDone {
                seq: done_seq,
                snapshot,
            });
            repaint_ctx.request_repaint();
        });
    }

    fn set_toast(&mut self, is_err: bool, text: String, secs: u64) {
        self.toast = Some((is_err, text, Instant::now() + Duration::from_secs(secs)));
    }

    fn sync_hwnd_and_vibrancy(&mut self, frame: &eframe::Frame, ctx: &egui::Context, p: Palette) {
        if let Ok(wh) = frame.window_handle()
            && let RawWindowHandle::Win32(win32) = wh.as_raw()
        {
            let raw_hwnd = win32.hwnd.get();
            if self.main_hwnd.is_none() {
                self.main_hwnd = Some(raw_hwnd);
                self.shared_hwnd.store(raw_hwnd, Ordering::SeqCst);
                self.opened_at = Instant::now();
                if self.start_hidden {
                    self.start_hidden = false;
                    self.visible = false;
                    win_native::hide_hwnd(raw_hwnd);
                } else {
                    win_native::show_and_center_hwnd(
                        raw_hwnd,
                        f32::from(self.settings.window_width),
                        ctx.pixels_per_point(),
                    );
                }
            }

            if self.last_is_dark != Some(p.is_dark) {
                win_native::apply_dwm_chrome(raw_hwnd, p.is_dark);
                self.last_is_dark = Some(p.is_dark);
            }
            apply_clean_visuals(ctx, p, true);
        }
    }

    fn refresh_search(&mut self, preserve_selection: bool) {
        let trimmed_q = self.query.trim();
        if search::strip_clipboard_prefix(trimmed_q).is_some() {
            self.view_mode = ViewMode::ClipboardSplit;
        } else if emoji::strip_emoji_prefix(trimmed_q).is_some() {
            self.view_mode = ViewMode::EmojiPicker;
        } else if matches!(self.view_mode, ViewMode::StorageExplorer(_))
            && trimmed_q.to_lowercase().starts_with("storage")
        {
            // Keep active StorageExplorer split-pane open while query stays on `storage`.
        } else if matches!(self.view_mode, ViewMode::WeatherCard)
            && trimmed_q.to_lowercase().starts_with("weather")
        {
            // Keep active WeatherCard split-pane open while query stays on `weather`.
        } else if matches!(
            self.view_mode,
            ViewMode::ClipboardSplit
                | ViewMode::EmojiPicker
                | ViewMode::StorageExplorer(_)
                | ViewMode::WeatherCard
        ) {
            self.view_mode = ViewMode::Search;
            self.storage_loading = false;
            self.weather_loading = false;
        }

        let seq = self
            .file_search_gen
            .fetch_add(1, Ordering::Relaxed)
            .wrapping_add(1);
        self.file_search_started = None;

        if let Some(file_query) = search::strip_file_prefix(trimmed_q)
            && !file_query.is_empty()
        {
            let fq = file_query.to_string();
            let extra = self.settings.extra_search_dirs.clone();
            let excl = self.settings.excluded_dirs.clone();
            let max = self.settings.max_results.clamp(3, 15);
            let tx = self.tx.clone();
            let ctx_slot = self.ctx_slot.clone();
            let search_gen = self.file_search_gen.clone();
            self.file_search_started = Some(Instant::now());
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(120));
                if search_gen.load(Ordering::Relaxed) != seq {
                    return;
                }
                let results = files::search_files_sync(&fq, &extra, &excl, max)
                    .into_iter()
                    .map(Arc::new)
                    .collect();
                if search_gen.load(Ordering::Relaxed) != seq {
                    return;
                }
                let _ = tx.send(AppEvent::FileSearchDone { seq, results });
                if let Ok(slot) = ctx_slot.lock()
                    && let Some(ref c) = *slot
                {
                    c.request_repaint();
                }
            });
            return;
        }

        let snapshot = self.apps.read().map(|g| g.clone()).unwrap_or_default();
        let raw = search_items(
            &self.query,
            &snapshot,
            &self.usage,
            &self.clipboard,
            &self.settings,
            &self.bangs,
            &self.matcher,
        );
        self.apply_results(raw, preserve_selection);
    }

    fn apply_results(&mut self, mut raw: Vec<Arc<AppEntry>>, preserve_selection: bool) {
        let trimmed = self.query.trim();
        if !trimmed.is_empty() && raw.is_empty() {
            let encoded = crate::bangs::url_encode(trimmed);
            raw.push(Arc::new(AppEntry {
                id: format!("web:{encoded}"),
                name: format!("Search the web for \"{trimmed}\""),
                subtitle: "Open in default browser".to_string(),
                launch_target: format!("https://www.google.com/search?q={encoded}"),
                entry_type: "web".to_string(),
                icon_png: None,
            }));
        }

        let only_fallbacks = raw
            .iter()
            .all(|e| e.entry_type == "web" || e.entry_type == "file_search");
        if !trimmed.is_empty() && !raw.is_empty() && !only_fallbacks {
            let (grouped, headers) = group_results_for_query(raw);
            self.results = grouped;
            self.section_headers = headers;
        } else {
            self.results = raw;
            self.section_headers.clear();
        }

        // Precompute fuzzy match character indices once per query update instead of every frame.
        self.result_highlights = self
            .results
            .iter()
            .map(|entry| {
                if trimmed.is_empty()
                    || matches!(
                        entry.entry_type.as_str(),
                        "calculator" | "dev_copy" | "web" | "file_search"
                    )
                {
                    Vec::new()
                } else {
                    self.matcher
                        .fuzzy_indices(&entry.name, trimmed)
                        .map(|(_, idxs)| idxs)
                        .unwrap_or_default()
                }
            })
            .collect();

        if preserve_selection {
            if self.results.is_empty() {
                self.selected_index = 0;
            } else {
                self.selected_index = self.selected_index.min(self.results.len() - 1);
            }
        } else {
            self.selected_index = 0;
            self.scroll_to_selected = true;
            self.confirm_action_id = None;
            self.context_menu = None;
        }
    }

    fn show_main(&mut self, ctx: &egui::Context, clipboard_mode: bool) {
        if clipboard_mode {
            self.query = "cb ".to_string();
            self.select_all_on_focus = false;
        } else {
            self.select_all_on_focus = true;
        }
        self.context_menu = None;
        self.refresh_search(false);
        self.visible = true;
        self.opened_at = Instant::now();
        self.need_focus_input = true;
        self.confirm_action_id = None;
        self.resize_for_results(ctx);

        if let Some(hwnd) = self.main_hwnd {
            win_native::show_and_center_hwnd(
                hwnd,
                f32::from(self.settings.window_width),
                ctx.pixels_per_point(),
            );
        } else {
            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
        ctx.request_repaint();
    }

    fn hide_main(&mut self, ctx: &egui::Context) {
        self.visible = false;
        self.confirm_action_id = None;
        self.context_menu = None;
        self.was_focused = false;
        if self.settings.clear_query_on_hide && !self.query.is_empty() {
            self.query.clear();
            self.refresh_search(false);
        }
        if let Some(hwnd) = self.main_hwnd {
            if self.settings_open.load(Ordering::SeqCst) {
                win_native::park_hwnd(hwnd);
            } else {
                win_native::hide_hwnd(hwnd);
            }
        } else {
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }
    }

    fn open_settings(&mut self, ctx: &egui::Context) {
        self.visible = false;
        self.confirm_action_id = None;
        self.context_menu = None;
        self.was_focused = false;
        if let Some(hwnd) = self.main_hwnd {
            win_native::park_hwnd(hwnd);
        }
        let actual_autostart = is_autostart_enabled();
        self.settings.launch_at_startup = actual_autostart;
        self.tray_autostart_item.set_checked(actual_autostart);
        if let Ok(mut sv) = self.settings_view.lock() {
            sv.draft = self.settings.clone();
            sv.status_msg = None;
            let snapshot = self.apps.read().map(|g| g.clone()).unwrap_or_default();
            sv.sync_stats(&snapshot);
        }
        self.settings_open.store(true, Ordering::SeqCst);
        win_native::set_settings_open(true);
        ctx.request_repaint();
    }

    fn is_empty_search_state(&self) -> bool {
        if self.file_search_started.is_some() {
            return false;
        }
        let trimmed = self.query.trim();
        if trimmed.is_empty() {
            return false;
        }
        self.results.is_empty()
            || self
                .results
                .iter()
                .all(|e| e.entry_type == "web" || e.entry_type == "file_search")
    }

    fn resize_for_results(&mut self, ctx: &egui::Context) {
        let empty_state = self.is_empty_search_state();
        let count = if empty_state && self.results.is_empty() {
            1
        } else {
            self.results.len()
        };
        let toast_h = if self.toast.is_some() {
            TOAST_HEIGHT
        } else {
            0.0
        };
        let empty_h = if empty_state {
            EMPTY_HEADER_HEIGHT
        } else {
            0.0
        };
        let row_h = self.settings.row_density.row_height();
        let footer_h = if self.settings.show_footer_hints {
            FOOTER_HEIGHT
        } else {
            0.0
        };
        let win_w = f32::from(self.settings.window_width);
        let headers_h = (self.section_headers.len() as f32) * SECTION_LABEL_HEIGHT;
        let list_h = if count == 0 {
            LIST_PAD_Y
        } else {
            (count as f32) * row_h + headers_h + LIST_PAD_Y * 2.0
        };
        let min_for_menu = match &self.context_menu {
            Some(menu) if menu.anchor_bottom_right => MENU_HEIGHT + 24.0,
            Some(menu) => (menu.pos.y + MENU_HEIGHT + 12.0).max(MENU_HEIGHT + 24.0),
            None => 0.0,
        };
        let target_h = if self.view_mode.is_split() {
            SPLIT_PANE_HEIGHT
        } else {
            (SEARCH_ROW_HEIGHT + list_h + toast_h + empty_h + footer_h)
                .min(MAX_VISIBLE_HEIGHT)
                .max(min_for_menu)
        };
        if (self.last_height - target_h).abs() > 0.5 {
            self.last_height = target_h;
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(win_w, target_h)));
        }
    }

    fn activate_entry(&mut self, entry: Arc<AppEntry>, ctx: &egui::Context, ctrl_pressed: bool) {
        match entry.entry_type.as_str() {
            "clipboard" => {
                let text = self
                    .clipboard
                    .drain_queue_joined("\n")
                    .unwrap_or_else(|| entry.launch_target.clone());
                if text.is_empty() {
                    return;
                }
                match write_clipboard_text(&text) {
                    Ok(()) => {
                        self.clipboard.record(text);
                        self.hide_main(ctx);
                    }
                    Err(err) => self.set_toast(true, err, 4),
                }
            }
            "calculator" | "dev_copy" | "emoji" => {
                if entry.launch_target.is_empty() {
                    return;
                }
                match write_clipboard_text(&entry.launch_target) {
                    Ok(()) => {
                        self.clipboard.record(entry.launch_target.clone());
                        self.hide_main(ctx);
                    }
                    Err(err) => self.set_toast(true, err, 4),
                }
            }
            "storage" => {
                let target = if entry.launch_target.is_empty() {
                    storage::default_storage_root()
                } else {
                    std::path::PathBuf::from(&entry.launch_target)
                };
                self.start_storage_scan(target, ctx);
            }
            "weather" => {
                if entry.launch_target.is_empty() {
                    return;
                }
                self.start_weather_fetch(entry.launch_target.clone(), ctx);
            }
            "script" => {
                let Some(def) = self.bangs.scripts.get(&entry.launch_target).cloned() else {
                    return;
                };
                let tx = self.tx.clone();
                let repaint_ctx = ctx.clone();
                self.set_toast(false, format!("Running script '{}'...", def.name), 3);
                std::thread::spawn(move || {
                    let result = bangs::run_script_lines(&def);
                    let _ = tx.send(AppEvent::ScriptDone { result });
                    repaint_ctx.request_repaint();
                });
            }
            "uninstall" => {
                if entry.launch_target.is_empty() {
                    return;
                }
                if self.confirm_action_id.as_deref() != Some(entry.id.as_str()) {
                    self.confirm_action_id = Some(entry.id.clone());
                    let leftovers = uninstaller::find_leftover_folders(&entry.name);
                    let note = if leftovers.is_empty() {
                        "Press Enter again to uninstall".to_string()
                    } else {
                        format!(
                            "Press Enter again to uninstall ({} leftover folder(s) found)",
                            leftovers.len()
                        )
                    };
                    self.set_toast(false, note, 5);
                    return;
                }
                self.confirm_action_id = None;
                match uninstaller::run_uninstaller(&entry.launch_target) {
                    Ok(()) => self.hide_main(ctx),
                    Err(err) => self.set_toast(true, err, 5),
                }
            }
            "snap" => {
                self.hide_main(ctx);
                match snap_foreground_window(&entry.launch_target) {
                    Ok(msg) => self.set_toast(false, msg, 3),
                    Err(err) => self.set_toast(true, err, 4),
                }
            }
            "timer" => {
                let Some((secs_s, label)) = entry.launch_target.split_once('|') else {
                    return;
                };
                if let Ok(secs) = secs_s.parse::<u64>() {
                    let dur = Duration::from_secs(secs);
                    self.timers.start(dur, label.to_string());
                    self.set_toast(
                        false,
                        format!("Timer started: {} ({label})", format_duration(dur)),
                        3,
                    );
                }
            }
            "color_picker" => {
                self.hide_main(ctx);
                let tx = self.tx.clone();
                let repaint_ctx = ctx.clone();
                run_eyedropper(move |picked| {
                    let _ = tx.send(AppEvent::ColorPicked(picked));
                    repaint_ctx.request_repaint();
                });
            }
            "window" => {
                if entry.launch_target.is_empty() {
                    return;
                }
                match focus_window(&entry.launch_target) {
                    Ok(()) => self.hide_main(ctx),
                    Err(err) => self.set_toast(true, err, 4),
                }
            }
            "port_kill" => {
                if entry.launch_target.is_empty() {
                    return;
                }
                if self.confirm_action_id.as_deref() != Some(entry.id.as_str()) {
                    self.confirm_action_id = Some(entry.id.clone());
                    return;
                }
                self.confirm_action_id = None;
                match terminate_port_process(&entry.launch_target) {
                    Ok(msg) => {
                        self.set_toast(false, msg, 4);
                        self.refresh_search(false);
                    }
                    Err(err) => self.set_toast(true, err, 5),
                }
            }
            "command" => {
                if entry.launch_target.is_empty() {
                    return;
                }
                match run_shell_command(&entry.launch_target) {
                    Ok(()) => self.hide_main(ctx),
                    Err(err) => self.set_toast(true, format!("Command failed: {err}"), 5),
                }
            }
            "web" => {
                if entry.launch_target.is_empty() {
                    return;
                }
                match launch_detached(&entry.launch_target) {
                    Ok(()) => self.hide_main(ctx),
                    Err(err) => self.set_toast(true, format!("Failed to open URL: {err}"), 5),
                }
            }
            "file" => {
                if entry.launch_target.is_empty() {
                    return;
                }
                let is_dir = std::path::Path::new(&entry.launch_target).is_dir();
                if ctrl_pressed || is_dir {
                    let apps_snap = self.apps.read().map(|g| g.clone()).unwrap_or_default();
                    match open_in_file_manager(
                        &entry.launch_target,
                        ctrl_pressed,
                        &self.settings,
                        &apps_snap,
                    ) {
                        Ok(Some(msg)) => {
                            self.set_toast(false, msg, 4);
                        }
                        Ok(None) => self.hide_main(ctx),
                        Err(err) => self.set_toast(true, err, 4),
                    }
                } else {
                    match launch_detached(&entry.launch_target) {
                        Ok(()) => self.hide_main(ctx),
                        Err(err) => self.set_toast(true, format!("Failed to open file: {err}"), 5),
                    }
                }
            }
            "file_search" => {
                if entry.launch_target.is_empty() {
                    return;
                }
                match launch_detached(&entry.launch_target) {
                    Ok(()) => self.hide_main(ctx),
                    Err(err) => self.set_toast(true, format!("File search failed: {err}"), 5),
                }
            }
            "system_action" => match execute_system_action(&entry.launch_target) {
                Ok(()) => {
                    self.usage.record_launch(&entry.launch_target);
                    self.hide_main(ctx);
                }
                Err(err) => self.set_toast(true, format!("Action failed: {err}"), 5),
            },
            "system_action_confirm" => {
                if self.confirm_action_id.as_deref() != Some(entry.id.as_str()) {
                    self.confirm_action_id = Some(entry.id.clone());
                    return;
                }
                self.confirm_action_id = None;
                match execute_system_action(&entry.launch_target) {
                    Ok(()) => {
                        self.usage.record_launch(&entry.launch_target);
                        self.hide_main(ctx);
                    }
                    Err(err) => self.set_toast(true, format!("Action failed: {err}"), 5),
                }
            }
            "action" => {
                if entry.launch_target == "reindex" {
                    self.bangs = load_or_create_bangs_config();
                    self.trigger_reindex(ctx);
                    self.hide_main(ctx);
                } else if entry.launch_target == "settings" {
                    self.open_settings(ctx);
                } else if entry.launch_target == "clear_clipboard" {
                    self.clipboard.clear();
                    self.set_toast(false, "Clipboard history cleared.".to_string(), 3);
                    self.refresh_search(false);
                }
            }
            _ => match launch_detached(&entry.launch_target) {
                Ok(()) => {
                    self.usage.record_launch(&entry.launch_target);
                    self.hide_main(ctx);
                }
                Err(err) => {
                    self.set_toast(true, format!("Failed to launch {}: {err}", entry.name), 5);
                }
            },
        }
    }

    fn activate_selected(&mut self, ctx: &egui::Context, ctrl_pressed: bool) {
        if let Some(entry) = self.results.get(self.selected_index).cloned() {
            self.activate_entry(entry, ctx, ctrl_pressed);
        }
    }

    fn trigger_reindex(&mut self, ctx: &egui::Context) {
        let notify_tx = self.tx.clone();
        let notify_ctx = ctx.clone();
        spawn_background_index(self.apps.clone(), move || {
            let _ = notify_tx.send(AppEvent::AppsUpdated);
            notify_ctx.request_repaint();
        });
    }

    fn try_restart_as_admin(&mut self) {
        match restart_as_admin() {
            Ok(true) => std::process::exit(0),
            Ok(false) => self.set_toast(false, "Elevation canceled (UAC).".to_string(), 3),
            Err(err) => self.set_toast(true, err, 5),
        }
    }

    fn apply_settings(&mut self, mut next: CenrustSettings) -> Result<(), String> {
        next.sanitize();

        let new_toggle = parse_hotkey(&next.toggle_hotkey, "Toggle hotkey")?;
        let new_clip = parse_hotkey(&next.clipboard_hotkey, "Clipboard hotkey")?;
        if new_toggle == new_clip {
            return Err("Toggle hotkey and Clipboard hotkey must be different.".to_string());
        }

        if let Some(ref mgr) = self.hotkey_manager {
            let toggle_changed = self.toggle_hk != Some(new_toggle);
            let clip_changed = self.clipboard_hk != Some(new_clip);

            if toggle_changed {
                if let Some(old) = self.toggle_hk {
                    let _ = mgr.unregister(old);
                }
                if let Err(err) = mgr.register(new_toggle) {
                    if let Some(old) = self.toggle_hk {
                        let _ = mgr.register(old);
                    }
                    return Err(format!(
                        "Could not register '{}' — already in use. ({err})",
                        next.toggle_hotkey
                    ));
                }
            }

            if clip_changed {
                if let Some(old) = self.clipboard_hk {
                    let _ = mgr.unregister(old);
                }
                if let Err(err) = mgr.register(new_clip) {
                    if let Some(old) = self.clipboard_hk {
                        let _ = mgr.register(old);
                    }
                    if toggle_changed {
                        let _ = mgr.unregister(new_toggle);
                        if let Some(old) = self.toggle_hk {
                            let _ = mgr.register(old);
                        }
                    }
                    return Err(format!(
                        "Could not register '{}' — already in use. ({err})",
                        next.clipboard_hotkey
                    ));
                }
            }

            self.toggle_hk = Some(new_toggle);
            self.clipboard_hk = Some(new_clip);
            if let Ok(mut g) = self.active_toggle_id.lock() {
                *g = Some(new_toggle.id());
            }
            if let Ok(mut g) = self.active_clip_id.lock() {
                *g = Some(new_clip.id());
            }
        }

        set_autostart_enabled(next.launch_at_startup)?;
        self.tray_autostart_item.set_checked(next.launch_at_startup);

        save_settings_to_disk(&next)?;
        self.clipboard.set_paused(next.pause_clipboard_capture);
        self.settings = next;
        self.bangs = load_or_create_bangs_config();
        self.refresh_search(true);
        Ok(())
    }

    fn drain_events(&mut self, ctx: &egui::Context) {
        for finished in self.timers.drain_finished() {
            notify_timer_done(&finished.label);
            self.set_toast(false, format!("Timer done: {}", finished.label), 6);
        }

        if let Some((_, _, expires)) = self.toast
            && Instant::now() >= expires
        {
            self.toast = None;
        }

        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                AppEvent::ShowLauncher => self.show_main(ctx, false),
                AppEvent::HideLauncher => self.hide_main(ctx),
                AppEvent::OpenClipboard => self.show_main(ctx, true),
                AppEvent::OpenSettings => self.open_settings(ctx),
                AppEvent::RestartAsAdmin => self.try_restart_as_admin(),
                AppEvent::OpenTerminalAdmin => match open_terminal_admin() {
                    Ok(true) => {}
                    Ok(false) => self.set_toast(false, "Elevation canceled (UAC).".to_string(), 3),
                    Err(err) => self.set_toast(true, err, 5),
                },
                AppEvent::ToggleAutostart => {
                    let next_val = !is_autostart_enabled();
                    match set_autostart_enabled(next_val) {
                        Ok(()) => {
                            self.tray_autostart_item.set_checked(next_val);
                            self.settings.launch_at_startup = next_val;
                            let _ = save_settings_to_disk(&self.settings);
                            if let Ok(mut sv) = self.settings_view.lock() {
                                sv.draft.launch_at_startup = next_val;
                                sv.status_msg = None;
                            }
                        }
                        Err(err) => {
                            self.set_toast(true, err.clone(), 5);
                            if let Ok(mut sv) = self.settings_view.lock() {
                                sv.status_msg = Some((true, err));
                            }
                        }
                    }
                }
                AppEvent::AppsUpdated => {
                    self.refresh_search(true);
                    if let Ok(mut sv) = self.settings_view.lock() {
                        let snapshot = self.apps.read().map(|g| g.clone()).unwrap_or_default();
                        sv.sync_stats(&snapshot);
                    }
                }
                AppEvent::FileSearchDone { seq, results } => {
                    if seq == self.file_search_gen.load(Ordering::Relaxed) {
                        self.file_search_started = None;
                        self.apply_results(results, false);
                    }
                }
                AppEvent::StorageScanDone { seq, snapshot } => {
                    if seq == self.storage_scan_gen.load(Ordering::Relaxed) {
                        self.storage_loading = false;
                        self.storage_snapshot = Some(snapshot);
                    }
                }
                AppEvent::WeatherDone { seq, result } => {
                    if seq == self.weather_gen.load(Ordering::Relaxed) {
                        self.weather_loading = false;
                        match result {
                            Ok(forecast) => {
                                self.weather_forecast = Some(forecast);
                                self.weather_error = None;
                            }
                            Err(err) => {
                                self.weather_forecast = None;
                                self.weather_error = Some(err);
                            }
                        }
                    }
                }
                AppEvent::ScriptDone { result } => match result {
                    Ok(rows) if rows.is_empty() => {
                        self.set_toast(false, "Script completed (no output)".to_string(), 3);
                    }
                    Ok(rows) => {
                        self.apply_results(rows.into_iter().map(Arc::new).collect(), false);
                    }
                    Err(err) => self.set_toast(true, err, 5),
                },
                AppEvent::ColorPicked(Some(hex)) => {
                    let _ = write_clipboard_text(&hex);
                    self.clipboard.record(hex.clone());
                    self.set_toast(false, format!("Copied {hex}"), 4);
                    self.show_main(ctx, false);
                }
                AppEvent::ColorPicked(None) => {}
                AppEvent::Quit => std::process::exit(0),
            }
        }

        let actions: Vec<SettingsAction> = self
            .pending_settings_actions
            .lock()
            .map(|mut q| q.drain(..).collect())
            .unwrap_or_default();

        for action in actions {
            match action {
                SettingsAction::Save(next) => {
                    let res = self.apply_settings(next);
                    if let Ok(mut sv) = self.settings_view.lock() {
                        match res {
                            Ok(()) => {
                                sv.draft = self.settings.clone();
                                sv.status_msg = Some((false, "Saved.".to_string()));
                            }
                            Err(err) => sv.status_msg = Some((true, err)),
                        }
                    }
                }
                SettingsAction::Reset => {
                    let res = self.apply_settings(CenrustSettings::default());
                    if let Ok(mut sv) = self.settings_view.lock() {
                        match res {
                            Ok(()) => {
                                sv.draft = self.settings.clone();
                                sv.status_msg = Some((false, "Restored defaults.".to_string()));
                            }
                            Err(err) => sv.status_msg = Some((true, err)),
                        }
                    }
                }
                SettingsAction::Reindex => {
                    self.bangs = load_or_create_bangs_config();
                    self.trigger_reindex(ctx);
                    if let Ok(mut sv) = self.settings_view.lock() {
                        sv.status_msg = Some((false, "Reindexing...".to_string()));
                    }
                }
                SettingsAction::ClearIcons => {
                    let res = clear_cached_icons();
                    self.icon_textures.clear();
                    if let Ok(mut guard) = self.apps.write() {
                        for slot in guard.iter_mut() {
                            if slot.icon_png.is_some() {
                                let mut updated = (**slot).clone();
                                updated.icon_png = None;
                                *slot = Arc::new(updated);
                            }
                        }
                    }
                    self.trigger_reindex(ctx);
                    if let Ok(mut sv) = self.settings_view.lock() {
                        match res {
                            Ok(n) => sv.status_msg = Some((false, format!("Cleared {n} icons."))),
                            Err(err) => sv.status_msg = Some((true, err)),
                        }
                    }
                }
                SettingsAction::ClearUsage => {
                    self.usage.clear();
                    self.refresh_search(true);
                    if let Ok(mut sv) = self.settings_view.lock() {
                        sv.status_msg = Some((false, "Usage cleared.".to_string()));
                    }
                }
                SettingsAction::OpenConfigFolder => {
                    if let Some(dir) = config_dir() {
                        let apps_snap = self.apps.read().map(|g| g.clone()).unwrap_or_default();
                        let dir_s = dir.to_string_lossy().to_string();
                        match open_in_file_manager(&dir_s, false, &self.settings, &apps_snap) {
                            Ok(Some(msg)) => {
                                if let Ok(mut sv) = self.settings_view.lock() {
                                    sv.status_msg = Some((false, msg));
                                }
                            }
                            Ok(None) => {}
                            Err(err) => {
                                if let Ok(mut sv) = self.settings_view.lock() {
                                    sv.status_msg = Some((true, err));
                                }
                            }
                        }
                    }
                }
                SettingsAction::RestartAsAdmin => match restart_as_admin() {
                    Ok(true) => std::process::exit(0),
                    Ok(false) => {
                        if let Ok(mut sv) = self.settings_view.lock() {
                            sv.status_msg = Some((false, "Elevation canceled.".to_string()));
                        }
                    }
                    Err(err) => {
                        if let Ok(mut sv) = self.settings_view.lock() {
                            sv.status_msg = Some((true, err));
                        }
                    }
                },
            }
        }
    }
}

fn get_or_upload_texture_in_map(
    icon_textures: &mut HashMap<String, TextureHandle>,
    ctx: &egui::Context,
    entry: &AppEntry,
) -> Option<TextureHandle> {
    if let Some(tex) = icon_textures.get(&entry.id) {
        return Some(tex.clone());
    }
    let png = entry.icon_png.as_ref()?;
    let (w, h, rgba) = decode_png_rgba(png)?;
    let img = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
    let tex = ctx.load_texture(entry.id.clone(), img, TextureOptions::LINEAR);
    icon_textures.insert(entry.id.clone(), tex.clone());
    Some(tex)
}

impl CenrustApp {
    fn draw_context_menu(&mut self, ctx: &egui::Context, full_rect: Rect, p: Palette) {
        let Some(menu) = self.context_menu.clone() else {
            return;
        };

        let menu_w = MENU_WIDTH;
        let has_path = has_filesystem_path(&menu.entry.launch_target);
        let items: Vec<(&str, &str, &str, bool)> = vec![
            ("open", "Open", "Enter", true),
            (
                "admin",
                "Run as Administrator",
                "",
                !menu.entry.launch_target.is_empty(),
            ),
            ("reveal", "Open File Location", "Ctrl+Enter", has_path),
            (
                "copy",
                "Copy Path",
                "",
                !menu.entry.launch_target.is_empty(),
            ),
            ("settings", "Cenrust Settings...", "", true),
        ];

        let item_h = MENU_ITEM_HEIGHT;
        let pad_y = MENU_PAD;
        let menu_h = MENU_HEIGHT;

        let x = if menu.anchor_bottom_right {
            (full_rect.right() - menu_w - 12.0).max(full_rect.left() + 8.0)
        } else {
            menu.pos
                .x
                .clamp(full_rect.left() + 8.0, full_rect.right() - menu_w - 8.0)
        };
        let y = if menu.anchor_bottom_right {
            (full_rect.bottom() - menu_h - 12.0).max(full_rect.top() + 8.0)
        } else {
            menu.pos
                .y
                .clamp(full_rect.top() + 8.0, full_rect.bottom() - menu_h - 8.0)
        };
        let menu_rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(menu_w, menu_h));

        let mut chosen: Option<&str> = None;
        let mut close_menu = false;
        let mut selected = menu.selected.min(items.len().saturating_sub(1));

        if menu.pending_confirm
            && let Some((id, _, _, true)) = items.get(selected)
        {
            chosen = Some(*id);
            close_menu = true;
        }

        egui::Area::new(Id::new("cenrust-context-menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(menu_rect.min)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(menu_rect.size(), egui::Sense::hover());
                let painter = ui.painter();
                let cr = CornerRadius::same(8);
                painter.rect_filled(rect, cr, p.bg);
                painter.rect_stroke(
                    rect,
                    cr,
                    Stroke::new(1.0_f32, p.line),
                    egui::StrokeKind::Inside,
                );

                let inner = Rect::from_min_max(
                    Pos2::new(rect.left() + MENU_PAD, rect.top() + pad_y),
                    Pos2::new(rect.right() - MENU_PAD, rect.bottom() - pad_y),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    for (idx, (id, label, shortcut, enabled)) in items.iter().enumerate() {
                        let (r, resp) = ui.allocate_exact_size(
                            Vec2::new(inner.width(), item_h),
                            if *enabled {
                                egui::Sense::click()
                            } else {
                                egui::Sense::hover()
                            },
                        );
                        if *enabled && resp.hovered() {
                            selected = idx;
                        }
                        if *enabled && (resp.hovered() || idx == selected) {
                            ui.painter().rect_filled(r, CornerRadius::same(6), p.sel);
                        }
                        let col = if *enabled {
                            p.text_primary
                        } else {
                            Color32::from_rgba_unmultiplied(
                                p.text_muted.r(),
                                p.text_muted.g(),
                                p.text_muted.b(),
                                100,
                            )
                        };
                        ui.painter().text(
                            Pos2::new(r.left() + 10.0, r.center().y),
                            Align2::LEFT_CENTER,
                            *label,
                            FontId::proportional(12.5),
                            col,
                        );
                        if !shortcut.is_empty() {
                            let s_col = if *enabled {
                                p.text_muted
                            } else {
                                Color32::from_rgba_unmultiplied(
                                    p.text_muted.r(),
                                    p.text_muted.g(),
                                    p.text_muted.b(),
                                    85,
                                )
                            };
                            ui.painter().text(
                                Pos2::new(r.right() - 10.0, r.center().y),
                                Align2::RIGHT_CENTER,
                                *shortcut,
                                FontId::proportional(11.0),
                                s_col,
                            );
                        }
                        if *enabled && resp.clicked() {
                            chosen = Some(*id);
                            close_menu = true;
                        }
                    }
                });
            });

        if let Some(ref mut live) = self.context_menu {
            live.selected = selected;
            live.pending_confirm = false;
        }

        // Close when clicking outside the menu.
        if ctx.input(|i| i.pointer.any_pressed())
            && let Some(pos) = ctx.input(|i| i.pointer.interact_pos())
            && !menu_rect.contains(pos)
        {
            close_menu = true;
        }

        if let Some(action) = chosen {
            match action {
                "open" => self.activate_entry(menu.entry, ctx, false),
                "admin" => match run_entry_as_admin(&menu.entry) {
                    Ok(true) => self.hide_main(ctx),
                    Ok(false) => self.set_toast(false, "Elevation canceled (UAC).".to_string(), 3),
                    Err(err) => self.set_toast(true, err, 5),
                },
                "reveal" => {
                    let apps_snap = self.apps.read().map(|g| g.clone()).unwrap_or_default();
                    match open_in_file_manager(
                        &menu.entry.launch_target,
                        true,
                        &self.settings,
                        &apps_snap,
                    ) {
                        Ok(Some(msg)) => self.set_toast(false, msg, 4),
                        Ok(None) => self.hide_main(ctx),
                        Err(err) => self.set_toast(true, err, 4),
                    }
                }
                "copy" => match write_clipboard_text(&menu.entry.launch_target) {
                    Ok(()) => {
                        self.clipboard.record(menu.entry.launch_target.clone());
                        self.set_toast(false, "Copied path to clipboard".to_string(), 3);
                    }
                    Err(err) => self.set_toast(true, err, 4),
                },
                "settings" => self.open_settings(ctx),
                _ => {}
            }
        }

        if close_menu {
            self.context_menu = None;
        }
    }

    fn draw_settings_viewport(&self, ctx: &egui::Context) {
        if !self.settings_open.load(Ordering::SeqCst) {
            return;
        }

        let open_flag = self.settings_open.clone();
        let view_state = self.settings_view.clone();
        let pending = self.pending_settings_actions.clone();
        let main_ctx = ctx.clone();

        let builder = ViewportBuilder::default()
            .with_title("Cenrust Settings")
            .with_inner_size([800.0, 640.0])
            .with_min_inner_size([680.0, 520.0])
            .with_resizable(true)
            .with_decorations(true)
            .with_taskbar(true);

        ctx.show_viewport_deferred(
            ViewportId::from_hash_of("cenrust-settings-viewport"),
            builder,
            move |vp_ctx, _class| {
                if vp_ctx.input(|i| i.viewport().close_requested()) {
                    vp_ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                    open_flag.store(false, Ordering::SeqCst);
                    win_native::set_settings_open(false);
                    main_ctx.request_repaint();
                    return;
                }

                if let Ok(mut sv) = view_state.lock() {
                    let actions = render_settings_ui(vp_ctx, &mut sv);
                    if !actions.is_empty() {
                        if let Ok(mut q) = pending.lock() {
                            q.extend(actions);
                        }
                        main_ctx.request_repaint();
                    }
                }
            },
        );
    }
}

impl eframe::App for CenrustApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if let Ok(mut slot) = self.ctx_slot.lock() {
            *slot = Some(ctx.clone());
        }

        let p = resolve_theme_palette(
            self.settings.effective_theme_preset(),
            self.settings.custom_accent_hex.as_deref(),
        );
        self.sync_hwnd_and_vibrancy(frame, ctx, p);
        self.drain_events(ctx);
        self.draw_settings_viewport(ctx);

        if win_native::is_parked() && !self.settings_open.load(Ordering::SeqCst) {
            win_native::clear_parked();
            if let Some(hwnd) = self.main_hwnd {
                win_native::hide_hwnd(hwnd);
            }
        }

        if self.visible {
            ctx.request_repaint_after(Duration::from_millis(60));
        } else if let Some((_, _, expires)) = self.toast {
            let remaining = expires.saturating_duration_since(Instant::now());
            ctx.request_repaint_after(remaining.max(Duration::from_millis(16)));
        } else if self.file_search_started.is_some() {
            ctx.request_repaint_after(Duration::from_millis(40));
        } else if let Some(next_timer) = self.timers.next_wake() {
            ctx.request_repaint_after(next_timer.max(Duration::from_millis(200)));
        }

        if self.visible && self.settings.hide_on_blur && self.context_menu.is_none() {
            let focused = self
                .main_hwnd
                .map(win_native::is_hwnd_foreground)
                .unwrap_or_else(|| ctx.input(|i| i.focused));
            let pointer_down = ctx.input(|i| i.pointer.any_down());
            if focused {
                self.was_focused = true;
            } else if !pointer_down
                && ((self.was_focused && self.opened_at.elapsed() > Duration::from_millis(220))
                    || self.opened_at.elapsed() > Duration::from_millis(450))
            {
                self.hide_main(ctx);
            }
        }

        if self.visible {
            let (down, up, enter, ctrl_enter, ctrl_shift_enter, escape, ctrl_k) =
                ctx.input_mut(|i| {
                    let ctrl = i.modifiers.ctrl || i.modifiers.command;
                    let shift = i.modifiers.shift;
                    let ctrl_k = i.consume_key(egui::Modifiers::CTRL, Key::K)
                        || i.consume_key(egui::Modifiers::COMMAND, Key::K);
                    (
                        i.key_pressed(Key::ArrowDown) || (ctrl && i.key_pressed(Key::N)),
                        i.key_pressed(Key::ArrowUp) || (ctrl && i.key_pressed(Key::P)),
                        i.key_pressed(Key::Enter) && !ctrl,
                        i.key_pressed(Key::Enter) && ctrl && !shift,
                        i.key_pressed(Key::Enter) && ctrl && shift,
                        i.key_pressed(Key::Escape),
                        ctrl_k,
                    )
                });

            if ctrl_k {
                if self.context_menu.is_some() {
                    self.context_menu = None;
                } else if let Some(entry) = self.results.get(self.selected_index).cloned() {
                    self.context_menu = Some(ContextMenuState {
                        entry,
                        pos: Pos2::ZERO,
                        selected: 0,
                        anchor_bottom_right: true,
                        pending_confirm: false,
                    });
                }
            } else if let Some(ref mut menu) = self.context_menu {
                if escape {
                    self.context_menu = None;
                } else if down {
                    let count = 5usize;
                    for _ in 0..count {
                        menu.selected = (menu.selected + 1) % count;
                        let enabled = match menu.selected {
                            0 | 4 => true,
                            1 | 3 => !menu.entry.launch_target.is_empty(),
                            2 => has_filesystem_path(&menu.entry.launch_target),
                            _ => false,
                        };
                        if enabled {
                            break;
                        }
                    }
                } else if up {
                    let count = 5usize;
                    for _ in 0..count {
                        menu.selected = (menu.selected + count - 1) % count;
                        let enabled = match menu.selected {
                            0 | 4 => true,
                            1 | 3 => !menu.entry.launch_target.is_empty(),
                            2 => has_filesystem_path(&menu.entry.launch_target),
                            _ => false,
                        };
                        if enabled {
                            break;
                        }
                    }
                } else if enter {
                    menu.pending_confirm = true;
                }
            } else if down && !self.results.is_empty() {
                self.confirm_action_id = None;
                self.selected_index = (self.selected_index + 1) % self.results.len();
                self.scroll_to_selected = true;
            } else if up && !self.results.is_empty() {
                self.confirm_action_id = None;
                self.selected_index =
                    (self.selected_index + self.results.len() - 1) % self.results.len();
                self.scroll_to_selected = true;
            } else if ctrl_shift_enter {
                if self.view_mode == ViewMode::ClipboardSplit
                    && let Some(entry) = self.results.get(self.selected_index)
                    && !entry.launch_target.is_empty()
                {
                    let count = self.clipboard.queue_toggle(entry.launch_target.clone());
                    self.set_toast(
                        false,
                        format!("Clipboard queue: {count} item(s) · Enter to copy joined"),
                        4,
                    );
                }
            } else if ctrl_enter {
                self.activate_selected(ctx, true);
            } else if enter {
                self.activate_selected(ctx, false);
            } else if escape {
                if self.confirm_action_id.is_some() {
                    self.confirm_action_id = None;
                } else if !self.query.is_empty() {
                    self.query.clear();
                    self.refresh_search(false);
                } else {
                    self.hide_main(ctx);
                }
            }
        }

        self.resize_for_results(ctx);

        let mut full_rect_capture = Rect::NOTHING;

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(Margin::ZERO),
            )
            .show(ctx, |ui| {
                let full_rect = ui.available_rect_before_wrap();
                full_rect_capture = full_rect;
                let painter = ui.painter().clone();

                // Flat outer shell (G dark / H light)
                let cr = CornerRadius::same(self.settings.corner_radius);
                painter.rect_filled(full_rect, cr, p.bg);
                painter.rect_stroke(
                    full_rect,
                    cr,
                    Stroke::new(1.0_f32, p.line),
                    egui::StrokeKind::Inside,
                );

                // Borderless search field (8px inset, 50px tall) with drag handle
                let field = Rect::from_min_max(
                    Pos2::new(full_rect.left() + 8.0, full_rect.top() + 8.0),
                    Pos2::new(full_rect.right() - 8.0, full_rect.top() + 58.0),
                );
                let drag = ui.interact(field, Id::new("cenrust-drag"), egui::Sense::drag());
                if drag.drag_started() {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }

                // TextEdit: text starts about 22px from the window edge
                let input_rect = field.shrink2(Vec2::new(10.0, 10.0));
                let input_id = Id::new("cenrust-search-input");
                let mut query_changed = false;
                ui.scope_builder(egui::UiBuilder::new().max_rect(input_rect), |ui| {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let edit = egui::TextEdit::singleline(&mut self.query)
                            .id(input_id)
                            .frame(false)
                            .font(FontId::proportional(22.0))
                            .text_color(p.text_primary)
                            .hint_text(RichText::new("Search").color(p.text_muted))
                            .desired_width(input_rect.width());

                        let resp = ui.add(edit);
                        if self.need_focus_input {
                            resp.request_focus();
                            if self.select_all_on_focus
                                && let Some(mut state) = egui::TextEdit::load_state(ctx, input_id)
                            {
                                let ccursor = egui::text::CCursor::new(self.query.chars().count());
                                state
                                    .cursor
                                    .set_char_range(Some(egui::text::CCursorRange::two(
                                        egui::text::CCursor::new(0),
                                        ccursor,
                                    )));
                                state.store(ctx, input_id);
                            }
                            self.need_focus_input = false;
                        }
                        if resp.changed() {
                            query_changed = true;
                        }
                    });
                });

                if query_changed {
                    self.refresh_search(false);
                }

                // Optional 2px accent loading line after 150ms of background file search
                if let Some(started) = self.file_search_started {
                    if started.elapsed() >= Duration::from_millis(150) {
                        let line_rect = Rect::from_min_size(
                            Pos2::new(full_rect.left() + 8.0, SEARCH_ROW_HEIGHT - 1.0),
                            Vec2::new((full_rect.width() - 16.0).max(0.0), 2.0),
                        );
                        painter.rect_filled(line_rect, CornerRadius::same(1), p.accent);
                    } else {
                        ctx.request_repaint_after(Duration::from_millis(40));
                    }
                }

                // Optional inline toast strip directly under the field
                let mut cursor_y = SEARCH_ROW_HEIGHT;
                if let Some((is_err, ref msg, _)) = self.toast {
                    painter.text(
                        Pos2::new(full_rect.left() + 18.0, cursor_y + TOAST_HEIGHT * 0.5),
                        Align2::LEFT_CENTER,
                        msg,
                        FontId::proportional(11.5),
                        if is_err { p.danger } else { p.ok },
                    );
                    cursor_y += TOAST_HEIGHT;
                }

                // Empty-state message when only web/file_search fallbacks exist
                let empty_state = self.is_empty_search_state();
                if empty_state {
                    painter.text(
                        Pos2::new(
                            full_rect.left() + 18.0,
                            cursor_y + EMPTY_HEADER_HEIGHT * 0.5,
                        ),
                        Align2::LEFT_CENTER,
                        format!("No results for \"{}\"", self.query.trim()),
                        FontId::proportional(13.0),
                        p.text_muted,
                    );
                    cursor_y += EMPTY_HEADER_HEIGHT;
                }

                // Result rows (44px tall, 8px side inset, 8px selection pill) + optional 40/60 split pane
                if !self.results.is_empty() || self.view_mode.is_split() {
                    let footer_h = if self.settings.show_footer_hints {
                        FOOTER_HEIGHT
                    } else {
                        0.0
                    };
                    let content_top = cursor_y + LIST_PAD_Y;
                    let content_bottom = full_rect.bottom() - LIST_PAD_Y - footer_h;
                    let is_split = self.view_mode.is_split();
                    let right_w = if is_split {
                        self.view_mode.right_pane_width(full_rect.width() - 16.0)
                    } else {
                        0.0
                    };
                    let list_right = if is_split {
                        (full_rect.right() - 8.0 - right_w - 1.0).max(full_rect.left() + 180.0)
                    } else {
                        full_rect.right() - 8.0
                    };
                    let list_rect = Rect::from_min_max(
                        Pos2::new(full_rect.left() + 8.0, content_top),
                        Pos2::new(list_right, content_bottom),
                    );

                    if is_split {
                        let divider_x = list_right + 0.5;
                        painter.line_segment(
                            [
                                Pos2::new(divider_x, content_top),
                                Pos2::new(divider_x, content_bottom),
                            ],
                            Stroke::new(1.0_f32, p.line),
                        );
                        let detail_rect = Rect::from_min_max(
                            Pos2::new(list_right + 1.0, content_top),
                            Pos2::new(full_rect.right() - 8.0, content_bottom),
                        );
                        let mut drill_storage_target: Option<std::path::PathBuf> = None;
                        ui.scope_builder(egui::UiBuilder::new().max_rect(detail_rect), |ui| {
                            ui.add_space(10.0);
                            egui::Frame::new()
                                .inner_margin(Margin::symmetric(14, 4))
                                .show(ui, |ui| {
                                    if matches!(self.view_mode, ViewMode::StorageExplorer(_)) {
                                        drill_storage_target = storage::render_storage_detail_pane(
                                            ui,
                                            self.storage_snapshot.as_ref(),
                                            self.storage_loading,
                                            p,
                                        );
                                    } else if self.view_mode == ViewMode::WeatherCard {
                                        weather::render_weather_card(
                                            ui,
                                            self.weather_forecast.as_ref(),
                                            self.weather_loading,
                                            self.weather_error.as_deref(),
                                            p,
                                        );
                                    } else if let Some(entry) =
                                        self.results.get(self.selected_index)
                                    {
                                        match self.view_mode {
                                            ViewMode::ClipboardSplit => {
                                                let queued = self.clipboard.queue_len();
                                                let heading = if queued > 0 {
                                                    format!("CLIPBOARD PREVIEW · {queued} QUEUED")
                                                } else {
                                                    "CLIPBOARD PREVIEW".to_string()
                                                };
                                                ui.label(
                                                    RichText::new(heading)
                                                        .size(11.0)
                                                        .color(p.section_header),
                                                );
                                                ui.add_space(6.0);
                                                ui.label(
                                                    RichText::new(&entry.subtitle)
                                                        .size(11.5)
                                                        .color(p.text_muted),
                                                );
                                                ui.add_space(8.0);
                                                egui::ScrollArea::vertical().show(ui, |ui| {
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(&entry.launch_target)
                                                                .monospace()
                                                                .size(12.5)
                                                                .color(p.text_primary),
                                                        )
                                                        .wrap(),
                                                    );
                                                });
                                            }
                                            ViewMode::EmojiPicker => {
                                                ui.vertical_centered(|ui| {
                                                    ui.add_space(48.0);
                                                    ui.label(
                                                        RichText::new(&entry.launch_target)
                                                            .size(72.0),
                                                    );
                                                    ui.add_space(16.0);
                                                    let clean_name = entry
                                                        .name
                                                        .trim_start_matches(&entry.launch_target)
                                                        .trim();
                                                    ui.label(
                                                        RichText::new(clean_name)
                                                            .size(16.0)
                                                            .color(p.text_primary),
                                                    );
                                                    ui.add_space(6.0);
                                                    ui.label(
                                                        RichText::new(&entry.subtitle)
                                                            .size(12.0)
                                                            .color(p.text_muted),
                                                    );
                                                });
                                            }
                                            _ => {
                                                ui.label(
                                                    RichText::new(&entry.name)
                                                        .size(15.0)
                                                        .color(p.text_primary),
                                                );
                                                ui.add_space(6.0);
                                                ui.label(
                                                    RichText::new(&entry.subtitle)
                                                        .size(12.0)
                                                        .color(p.text_muted),
                                                );
                                            }
                                        }
                                    } else {
                                        ui.label(
                                            RichText::new("Select an item to preview")
                                                .size(12.5)
                                                .color(p.text_muted),
                                        );
                                    }
                                });
                        });
                        if let Some(target) = drill_storage_target {
                            self.start_storage_scan(target, ctx);
                        }
                    }

                    let mut clicked_index: Option<usize> = None;
                    let mut right_clicked: Option<(usize, Pos2)> = None;
                    let mut menu_hint_clicked: Option<usize> = None;

                    ui.scope_builder(egui::UiBuilder::new().max_rect(list_rect), |ui| {
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let scroll_selected = self.scroll_to_selected;
                                self.scroll_to_selected = false;
                                let mut header_cursor = 0usize;
                                let results = &self.results;
                                let highlights = &self.result_highlights;
                                let headers = &self.section_headers;
                                let icon_textures = &mut self.icon_textures;
                                let context_menu_open = self.context_menu.is_some();
                                let mut selected_index = self.selected_index;
                                let mut confirm_action_id = self.confirm_action_id.take();
                                let trimmed_query = self.query.trim();
                                let row_h = self.settings.row_density.row_height();
                                let show_row_badges = self.settings.show_row_badges;

                                for (idx, entry) in results.iter().enumerate() {
                                    if let Some(&(hdr_idx, label)) = headers.get(header_cursor)
                                        && hdr_idx == idx
                                    {
                                        let (hdr_rect, _) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), SECTION_LABEL_HEIGHT),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().text(
                                            Pos2::new(
                                                hdr_rect.left() + 10.0,
                                                hdr_rect.center().y + 2.0,
                                            ),
                                            Align2::LEFT_CENTER,
                                            label,
                                            FontId::proportional(12.0),
                                            p.section_header,
                                        );
                                        header_cursor += 1;
                                    }

                                    let is_selected = idx == selected_index;
                                    let is_confirming =
                                        confirm_action_id.as_deref() == Some(entry.id.as_str());

                                    let (row_rect, resp) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), row_h),
                                        egui::Sense::click(),
                                    );
                                    if is_selected && scroll_selected {
                                        resp.scroll_to_me(Some(egui::Align::Center));
                                    }

                                    if !context_menu_open && resp.hovered() && idx != selected_index
                                    {
                                        selected_index = idx;
                                        confirm_action_id = None;
                                    }
                                    if resp.clicked() && !context_menu_open {
                                        clicked_index = Some(idx);
                                    }
                                    if resp.secondary_clicked() {
                                        let pos = resp
                                            .interact_pointer_pos()
                                            .unwrap_or(row_rect.center());
                                        right_clicked = Some((idx, pos));
                                    }

                                    let rp = ui.painter();
                                    if is_selected {
                                        let pill_cr = CornerRadius::same(8);
                                        if is_confirming {
                                            rp.rect_filled(
                                                row_rect,
                                                pill_cr,
                                                Color32::from_rgba_unmultiplied(239, 68, 68, 46),
                                            );
                                            rp.rect_stroke(
                                                row_rect,
                                                pill_cr,
                                                Stroke::new(1.0_f32, p.danger),
                                                egui::StrokeKind::Inside,
                                            );
                                        } else {
                                            rp.rect_filled(row_rect, pill_cr, p.sel);
                                            rp.rect_stroke(
                                                row_rect,
                                                pill_cr,
                                                Stroke::new(1.0_f32, p.sel_border),
                                                egui::StrokeKind::Inside,
                                            );
                                        }
                                    }

                                    // 24×24 icon slot centered at left + 22
                                    let icon_center =
                                        Pos2::new(row_rect.left() + 22.0, row_rect.center().y);
                                    if let Some(tex) =
                                        get_or_upload_texture_in_map(icon_textures, ctx, entry)
                                    {
                                        rp.image(
                                            tex.id(),
                                            Rect::from_center_size(icon_center, Vec2::splat(24.0)),
                                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                            Color32::WHITE,
                                        );
                                    } else {
                                        draw_action_icon(
                                            rp,
                                            icon_center,
                                            20.0,
                                            entry,
                                            if is_confirming {
                                                p.danger
                                            } else {
                                                p.icon_stroke
                                            },
                                        );
                                    }

                                    let title = if is_confirming {
                                        if entry.entry_type == "port_kill" {
                                            format!("Kill {}?", entry.name)
                                        } else {
                                            format!("Confirm {}?", entry.name)
                                        }
                                    } else if empty_state && entry.entry_type == "web" {
                                        format!("Search the web for \"{trimmed_query}\"")
                                    } else {
                                        entry.name.clone()
                                    };
                                    let title_font = if entry.entry_type == "calculator"
                                        || entry.entry_type == "dev_copy"
                                    {
                                        FontId::monospace(14.5)
                                    } else {
                                        FontId::proportional(14.5)
                                    };
                                    let hint_w = if is_selected
                                        && !is_confirming
                                        && show_row_badges
                                        && !is_split
                                    {
                                        let hit_rect = Rect::from_min_max(
                                            Pos2::new(row_rect.right() - 56.0, row_rect.top()),
                                            row_rect.max,
                                        );
                                        let hint_hovered = ctx.input(|i| {
                                            i.pointer
                                                .hover_pos()
                                                .is_some_and(|pos| hit_rect.contains(pos))
                                        });
                                        if hint_hovered && !context_menu_open {
                                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                            if resp.clicked() {
                                                menu_hint_clicked = Some(idx);
                                                clicked_index = None;
                                            }
                                        }
                                        let type_label = match entry.entry_type.as_str() {
                                            "app" => "Application",
                                            "file" => "File",
                                            "window" => "Window",
                                            "clipboard" => "Clipboard",
                                            "timer" => "Timer",
                                            "snap" => "Window",
                                            "emoji" => "Emoji",
                                            _ => "",
                                        };
                                        if !type_label.is_empty() {
                                            let r = rp.text(
                                                Pos2::new(
                                                    row_rect.right() - 12.0,
                                                    row_rect.center().y,
                                                ),
                                                Align2::RIGHT_CENTER,
                                                type_label,
                                                FontId::proportional(11.5),
                                                if hint_hovered {
                                                    p.text_primary
                                                } else {
                                                    p.text_muted
                                                },
                                            );
                                            r.width() + 14.0
                                        } else {
                                            0.0
                                        }
                                    } else {
                                        0.0
                                    };
                                    let text_left = row_rect.left() + 44.0;
                                    let max_w =
                                        ((row_rect.right() - 12.0 - hint_w) - text_left).max(40.0);
                                    let base_col = if is_confirming {
                                        p.danger
                                    } else {
                                        p.text_primary
                                    };
                                    let highlight_indices: &[usize] = if is_confirming {
                                        &[]
                                    } else {
                                        highlights.get(idx).map(Vec::as_slice).unwrap_or(&[])
                                    };
                                    let job = build_highlighted_title_job(
                                        rp,
                                        &title,
                                        highlight_indices,
                                        title_font,
                                        base_col,
                                        p.accent,
                                        max_w,
                                    );
                                    let galley = rp.layout_job(job);
                                    let title_w = galley.size().x;
                                    let text_pos = Pos2::new(
                                        text_left,
                                        row_rect.center().y - galley.size().y * 0.5,
                                    );
                                    rp.galley(text_pos, galley, base_col);

                                    // Inline muted subtitle to the right of title (uniform compact height)
                                    let rem_w = (max_w - title_w - 10.0).max(0.0);
                                    if !is_split
                                        && !is_confirming
                                        && rem_w > 60.0
                                        && !entry.subtitle.is_empty()
                                    {
                                        let sub_font = FontId::proportional(12.0);
                                        let sub_text = truncate_middle(
                                            rp,
                                            &entry.subtitle,
                                            sub_font.clone(),
                                            rem_w,
                                        );
                                        rp.text(
                                            Pos2::new(
                                                text_left + title_w + 10.0,
                                                row_rect.center().y,
                                            ),
                                            Align2::LEFT_CENTER,
                                            sub_text,
                                            sub_font,
                                            p.text_muted,
                                        );
                                    }
                                }
                                self.selected_index = selected_index;
                                self.confirm_action_id = confirm_action_id;
                            });
                    });

                    if let Some(idx) = menu_hint_clicked {
                        self.selected_index = idx;
                        if let Some(entry) = self.results.get(idx).cloned() {
                            self.context_menu = Some(ContextMenuState {
                                entry,
                                pos: Pos2::ZERO,
                                selected: 0,
                                anchor_bottom_right: true,
                                pending_confirm: false,
                            });
                        }
                    } else if let Some((idx, pos)) = right_clicked {
                        self.selected_index = idx;
                        if let Some(entry) = self.results.get(idx).cloned() {
                            self.context_menu = Some(ContextMenuState {
                                entry,
                                pos,
                                selected: 0,
                                anchor_bottom_right: false,
                                pending_confirm: false,
                            });
                        }
                    } else if let Some(idx) = clicked_index {
                        self.selected_index = idx;
                        let ctrl = ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);
                        self.activate_selected(ctx, ctrl);
                    }
                }
            });

        if self.settings.show_footer_hints {
            let footer_top = full_rect_capture.bottom() - FOOTER_HEIGHT;
            let footer_rect = Rect::from_min_max(
                Pos2::new(full_rect_capture.left(), footer_top),
                full_rect_capture.max,
            );
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Middle,
                Id::new("cenrust-footer-hints"),
            ));
            let queued_cb = if self.view_mode == ViewMode::ClipboardSplit {
                self.clipboard.queue_len()
            } else {
                0
            };
            let left_status_text = if queued_cb > 0 {
                Some(format!("{queued_cb} queued · Ctrl+Shift+Enter"))
            } else {
                self.timers
                    .active()
                    .first()
                    .map(|t| format!("{} · {}", t.label, format_duration(t.remaining())))
            };
            let primary_label = match self.view_mode {
                ViewMode::ClipboardSplit if queued_cb > 0 => "Copy Joined",
                ViewMode::ClipboardSplit | ViewMode::EmojiPicker => "Copy",
                ViewMode::StorageExplorer(_) => "Scan",
                _ => "Open",
            };
            draw_keycap_footer(
                &painter,
                footer_rect,
                p,
                primary_label,
                left_status_text.as_deref(),
                true,
            );
        }

        if self.context_menu.is_some() {
            self.draw_context_menu(ctx, full_rect_capture, p);
        }
    }
}

fn result_group_label(entry: &AppEntry) -> &'static str {
    match entry.entry_type.as_str() {
        "file" | "file_search" => "Files",
        "command"
        | "system_action"
        | "system_action_confirm"
        | "action"
        | "port_kill"
        | "system_shortcut"
        | "system" => "Commands",
        "web" | "calculator" | "clipboard" | "dev_copy" | "color_picker" | "window" => "Other",
        _ => "Apps",
    }
}

fn group_results_for_query(
    entries: Vec<Arc<AppEntry>>,
) -> (Vec<Arc<AppEntry>>, Vec<(usize, &'static str)>) {
    let mut group_order: Vec<&'static str> = Vec::new();
    let mut buckets: HashMap<&'static str, Vec<Arc<AppEntry>>> = HashMap::new();

    for entry in entries {
        let label = result_group_label(&entry);
        if !buckets.contains_key(label) {
            group_order.push(label);
        }
        buckets.entry(label).or_default().push(entry);
    }

    let mut reordered = Vec::new();
    let mut headers = Vec::new();
    for label in group_order {
        if let Some(items) = buckets.remove(label)
            && !items.is_empty()
        {
            headers.push((reordered.len(), label));
            reordered.extend(items);
        }
    }
    (reordered, headers)
}

fn build_highlighted_title_job(
    painter: &egui::Painter,
    text: &str,
    highlight_indices: &[usize],
    font: FontId,
    base_color: Color32,
    accent_color: Color32,
    max_width: f32,
) -> egui::text::LayoutJob {
    use egui::text::{LayoutJob, TextFormat};

    let chars: Vec<char> = text.chars().collect();
    let full_w = painter
        .layout_no_wrap(text.to_string(), font.clone(), base_color)
        .rect
        .width();

    let (display_len, truncated) = if full_w <= max_width {
        (chars.len(), false)
    } else {
        let mut lo = 0usize;
        let mut hi = chars.len();
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            let candidate = format!("{}…", chars[..mid].iter().collect::<String>());
            let w = painter
                .layout_no_wrap(candidate, font.clone(), base_color)
                .rect
                .width();
            if w <= max_width {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        (lo, true)
    };

    let mut matched = vec![false; display_len];
    for &idx in highlight_indices {
        if idx < display_len {
            matched[idx] = true;
        }
    }

    let mut job = LayoutJob::default();
    let normal_fmt = TextFormat {
        font_id: font.clone(),
        color: base_color,
        ..Default::default()
    };
    let accent_fmt = TextFormat {
        font_id: font,
        color: accent_color,
        ..Default::default()
    };

    let mut i = 0usize;
    while i < display_len {
        let is_hi = matched[i];
        let start = i;
        while i < display_len && matched[i] == is_hi {
            i += 1;
        }
        let seg: String = chars[start..i].iter().collect();
        job.append(
            &seg,
            0.0,
            if is_hi {
                accent_fmt.clone()
            } else {
                normal_fmt.clone()
            },
        );
    }
    if truncated {
        job.append("…", 0.0, normal_fmt);
    }
    job
}

fn truncate_middle(painter: &egui::Painter, text: &str, font: FontId, max_width: f32) -> String {
    let full_w = painter
        .layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE)
        .rect
        .width();
    if full_w <= max_width {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= 3 {
        return "…".to_string();
    }
    let mut lo = 2usize;
    let mut hi = chars.len() - 1;
    let mut best = "…".to_string();
    while lo <= hi {
        let mid = (lo + hi) / 2;
        let head = (mid / 2).max(1);
        let tail = mid - head;
        let candidate = format!(
            "{}…{}",
            chars[..head].iter().collect::<String>(),
            chars[chars.len() - tail..].iter().collect::<String>()
        );
        let w = painter
            .layout_no_wrap(candidate.clone(), font.clone(), Color32::WHITE)
            .rect
            .width();
        if w <= max_width {
            best = candidate;
            lo = mid + 1;
        } else {
            if mid == 0 {
                break;
            }
            hi = mid - 1;
        }
    }
    best
}

fn load_embedded_icon() -> Option<(Vec<u8>, u32, u32)> {
    let bytes = include_bytes!(concat!(env!("OUT_DIR"), "/app-icon-runtime.png"));
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some((img.into_raw(), w, h))
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = cli::maybe_run_cli(&args) {
        std::process::exit(code);
    }

    let (_instance_guard, show_event_raw) = match win_native::acquire_single_instance() {
        Some(pair) => pair,
        None => return Ok(()),
    };

    let start_hidden = std::env::args().any(|a| a == "--startup" || a == "--hidden");
    let mut initial_settings = load_settings();
    initial_settings.launch_at_startup = is_autostart_enabled();
    let elevated = is_process_elevated();

    let embedded_icon = load_embedded_icon();
    let viewport_icon = embedded_icon.as_ref().map(|(rgba, w, h)| {
        Arc::new(egui::IconData {
            rgba: rgba.clone(),
            width: *w,
            height: *h,
        })
    });
    let tray_icon_img = embedded_icon
        .as_ref()
        .and_then(|(rgba, w, h)| TrayIconImage::from_rgba(rgba.clone(), *w, *h).ok());

    let menu = Menu::new();
    let toggle_item = MenuItem::with_id("toggle", "Toggle Cenrust", true, None);
    let settings_item = MenuItem::with_id("settings", "Settings...", true, None);
    let admin_label = if elevated {
        "Restart as Administrator (Admin)"
    } else {
        "Restart as Administrator"
    };
    let restart_admin_item = MenuItem::with_id("restart_admin", admin_label, !elevated, None);
    let term_admin_item = MenuItem::with_id("terminal_admin", "Open Terminal (Admin)", true, None);
    let autostart_item = CheckMenuItem::with_id(
        "autostart",
        "Launch at Windows Startup",
        true,
        initial_settings.launch_at_startup,
        None,
    );
    let sep = PredefinedMenuItem::separator();
    let quit_item = MenuItem::with_id("quit", "Quit", true, None);
    let _ = menu.append_items(&[
        &toggle_item,
        &settings_item,
        &sep,
        &restart_admin_item,
        &term_admin_item,
        &autostart_item,
        &sep,
        &quit_item,
    ]);

    let mut tray_builder = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip(if elevated {
            "Cenrust (Admin)"
        } else {
            "Cenrust"
        })
        .with_menu_on_left_click(false);
    if let Some(icon) = tray_icon_img {
        tray_builder = tray_builder.with_icon(icon);
    }
    let tray_icon = tray_builder.build().ok();

    let hotkey_manager = GlobalHotKeyManager::new().ok();
    let toggle_hk = parse_hotkey(&initial_settings.toggle_hotkey, "Toggle hotkey")
        .or_else(|_| parse_hotkey(DEFAULT_TOGGLE_HOTKEY, "Toggle hotkey"))
        .ok();
    let clipboard_hk = parse_hotkey(&initial_settings.clipboard_hotkey, "Clipboard hotkey")
        .or_else(|_| parse_hotkey(DEFAULT_CLIPBOARD_HOTKEY, "Clipboard hotkey"))
        .ok();

    let active_toggle_id = Arc::new(Mutex::new(None::<u32>));
    let active_clip_id = Arc::new(Mutex::new(None::<u32>));

    let registered_toggle = toggle_hk.filter(|hk| {
        hotkey_manager
            .as_ref()
            .is_some_and(|mgr| mgr.register(*hk).is_ok())
    });
    let startup_warning = if registered_toggle.is_none() {
        Some(format!(
            "Hotkey '{}' is already in use. Change it in Settings.",
            initial_settings.toggle_hotkey
        ))
    } else {
        None
    };

    let registered_clip = clipboard_hk.filter(|hk| {
        hotkey_manager
            .as_ref()
            .is_some_and(|mgr| mgr.register(*hk).is_ok())
    });

    if let Ok(mut g) = active_toggle_id.lock() {
        *g = registered_toggle.map(|h| h.id());
    }
    if let Ok(mut g) = active_clip_id.lock() {
        *g = registered_clip.map(|h| h.id());
    }

    let (tx, rx) = mpsc::channel::<AppEvent>();
    let ctx_slot: Arc<Mutex<Option<egui::Context>>> = Arc::new(Mutex::new(None));
    let shared_hwnd = Arc::new(AtomicIsize::new(0));

    {
        let ev_tx = tx.clone();
        let ev_ctx = ctx_slot.clone();
        let ev_hwnd = shared_hwnd.clone();
        let toggle_id_ref = active_toggle_id.clone();
        let clip_id_ref = active_clip_id.clone();
        let toggle_menu_id = toggle_item.id().clone();
        let settings_menu_id = settings_item.id().clone();
        let restart_admin_id = restart_admin_item.id().clone();
        let term_admin_id = term_admin_item.id().clone();
        let autostart_menu_id = autostart_item.id().clone();
        let quit_menu_id = quit_item.id().clone();

        std::thread::spawn(move || {
            let menu_rx = MenuEvent::receiver();
            let tray_rx = TrayIconEvent::receiver();
            let hk_rx = GlobalHotKeyEvent::receiver();

            let wake = || {
                let hwnd = ev_hwnd.load(Ordering::SeqCst);
                if hwnd != 0 {
                    win_native::wake_window_loop(hwnd);
                }
                if let Ok(slot) = ev_ctx.lock()
                    && let Some(ref c) = *slot
                {
                    c.request_repaint();
                }
            };

            let toggle_now = || {
                let hwnd = ev_hwnd.load(Ordering::SeqCst);
                if hwnd != 0 {
                    let scale = win_native::window_dpi_scale(hwnd);
                    if win_native::is_hwnd_visible(hwnd) {
                        let _ = ev_tx.send(AppEvent::HideLauncher);
                        if win_native::is_settings_open() {
                            win_native::park_hwnd(hwnd);
                        } else {
                            win_native::hide_hwnd(hwnd);
                        }
                    } else {
                        let _ = ev_tx.send(AppEvent::ShowLauncher);
                        win_native::show_and_center_hwnd(hwnd, WINDOW_WIDTH, scale);
                    }
                } else {
                    let _ = ev_tx.send(AppEvent::ShowLauncher);
                }
                wake();
            };

            let show_clipboard_now = || {
                let hwnd = ev_hwnd.load(Ordering::SeqCst);
                let _ = ev_tx.send(AppEvent::OpenClipboard);
                if hwnd != 0 {
                    let scale = win_native::window_dpi_scale(hwnd);
                    win_native::show_and_center_hwnd(hwnd, WINDOW_WIDTH, scale);
                }
                wake();
            };

            let open_settings_now = || {
                let hwnd = ev_hwnd.load(Ordering::SeqCst);
                let _ = ev_tx.send(AppEvent::OpenSettings);
                if hwnd != 0 && !win_native::is_hwnd_visible(hwnd) {
                    win_native::park_hwnd(hwnd);
                }
                wake();
            };

            loop {
                if let Some(ev_raw) = show_event_raw
                    && win_native::poll_show_event(ev_raw)
                {
                    toggle_now();
                }

                while let Ok(ev) = menu_rx.try_recv() {
                    if ev.id == toggle_menu_id {
                        toggle_now();
                    } else if ev.id == settings_menu_id {
                        open_settings_now();
                    } else if ev.id == restart_admin_id {
                        let _ = ev_tx.send(AppEvent::RestartAsAdmin);
                        wake();
                    } else if ev.id == term_admin_id {
                        let _ = ev_tx.send(AppEvent::OpenTerminalAdmin);
                        wake();
                    } else if ev.id == autostart_menu_id {
                        let _ = ev_tx.send(AppEvent::ToggleAutostart);
                        wake();
                    } else if ev.id == quit_menu_id {
                        let _ = ev_tx.send(AppEvent::Quit);
                        wake();
                    }
                }

                while let Ok(ev) = tray_rx.try_recv() {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = ev
                    {
                        toggle_now();
                    }
                }

                while let Ok(ev) = hk_rx.try_recv() {
                    if ev.state == HotKeyState::Pressed {
                        let tid = toggle_id_ref.lock().ok().and_then(|g| *g);
                        let cid = clip_id_ref.lock().ok().and_then(|g| *g);
                        if tid == Some(ev.id) {
                            toggle_now();
                        } else if cid == Some(ev.id) {
                            show_clipboard_now();
                        }
                    }
                }

                std::thread::sleep(Duration::from_millis(20));
            }
        });
    }

    let mut viewport = ViewportBuilder::default()
        .with_title("Cenrust")
        .with_inner_size([WINDOW_WIDTH, SEARCH_ROW_HEIGHT + LIST_PAD_Y])
        .with_transparent(true)
        .with_decorations(false)
        .with_always_on_top()
        .with_taskbar(false)
        .with_resizable(false);

    if start_hidden {
        viewport = viewport.with_position([-32000.0, -32000.0]);
    }

    if let Some(icon) = viewport_icon {
        viewport = viewport.with_icon(icon);
    }

    let native_options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "Cenrust",
        native_options,
        Box::new(move |cc| {
            Ok(Box::new(CenrustApp::new(
                cc,
                initial_settings,
                hotkey_manager,
                registered_toggle,
                registered_clip,
                active_toggle_id,
                active_clip_id,
                autostart_item,
                tray_icon,
                rx,
                tx,
                ctx_slot,
                shared_hwnd,
                startup_warning,
                start_hidden,
            )))
        }),
    )
}
