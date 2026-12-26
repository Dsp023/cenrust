#![windows_subsystem = "windows"]

mod action_icons;
mod bangs;
mod clipboard_history;
mod dev_utils;
mod elevation;
mod files;
mod icons;
mod indexer;
mod port_killer;
mod search;
mod settings;
mod settings_ui;
mod system_actions;
mod theme;
mod usage;
mod window_switcher;

use action_icons::{draw_action_icon, draw_doc_icon, draw_magnifying_glass};
use bangs::{load_or_create_bangs_config, BangsConfig};
use clipboard_history::{write_clipboard_text, ClipboardHistory};
use dev_utils::run_eyedropper;
use eframe::egui::{
    self, Align2, Color32, ColorImage, CornerRadius, FontId, Id, Key, Margin, Pos2, Rect,
    RichText, Stroke, TextureHandle, TextureOptions, Vec2, ViewportBuilder, ViewportCommand,
    ViewportId,
};
use elevation::{
    has_filesystem_path, is_process_elevated, launch_elevated, open_terminal_admin,
    restart_as_admin,
};
use files::reveal_in_explorer;
use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use icons::{clear_cached_icons, decode_png_rgba};
use indexer::{spawn_background_index, AppEntry};
use port_killer::terminate_port_process;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use search::{launch_detached, run_shell_command, search_items};
use settings::{
    config_dir, is_autostart_enabled, load_settings, parse_hotkey, save_settings_to_disk,
    set_autostart_enabled, CenrustSettings, DEFAULT_CLIPBOARD_HOTKEY, DEFAULT_TOGGLE_HOTKEY,
};
use settings_ui::{render_settings_ui, SettingsAction, SettingsViewState};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use system_actions::execute_system_action;
use theme::{
    apply_clean_visuals, draw_return_glyph, install_windows_fonts, paint_crystal_lens_row,
    paint_optical_glass_shell, paint_rounded_vgradient, resolve_palette, Palette,
};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{
    Icon as TrayIconImage, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};
use usage::UsageTracker;
use window_switcher::focus_window;

const WINDOW_WIDTH: f32 = 680.0;
const SEARCH_ROW_HEIGHT: f32 = 54.0;
const ROW_HEIGHT: f32 = 42.0;
const LIST_PAD_Y: f32 = 6.0;
const FOOTER_HEIGHT: f32 = 38.0;
const TOAST_HEIGHT: f32 = 24.0;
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
    ColorPicked(Option<String>),
}

#[derive(Debug, Clone)]
struct ContextMenuState {
    entry: AppEntry,
    pos: Pos2,
}

#[cfg(windows)]
mod win_native {
    use windows::core::w;
    use windows::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM, WPARAM,
    };
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWCP_ROUND, DWMWA_USE_IMMERSIVE_DARK_MODE,
        DWMWA_WINDOW_CORNER_PREFERENCE,
    };
    use windows::Win32::System::Threading::{
        AttachThreadInput, CreateEventW, CreateMutexW, GetCurrentThreadId, OpenEventW, SetEvent,
        WaitForSingleObject, EVENT_MODIFY_STATE,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, GetForegroundWindow, GetSystemMetrics, GetWindowThreadProcessId,
        IsWindowVisible, PostMessageW, SetForegroundWindow, SetWindowPos, ShowWindow,
        HWND_TOPMOST, SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE, SWP_NOSIZE, SW_HIDE, SW_SHOW,
        WM_NULL,
    };

    pub struct SingleInstanceGuard(#[allow(dead_code)] HANDLE, #[allow(dead_code)] Option<HANDLE>);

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

    pub fn window_dpi_scale(_hwnd_raw: isize) -> f32 {
        use windows::Win32::Graphics::Gdi::{GetDC, GetDeviceCaps, ReleaseDC, LOGPIXELSX};
        unsafe {
            let hdc = GetDC(None);
            if hdc.is_invalid() {
                return 1.0;
            }
            let dpi = GetDeviceCaps(hdc, LOGPIXELSX);
            ReleaseDC(None, hdc);
            if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 }
        }
    }

    pub fn is_hwnd_visible(hwnd_raw: isize) -> bool {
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

    pub fn hide_hwnd(hwnd_raw: isize) {
        let target = HWND(hwnd_raw as *mut _);
        unsafe {
            let _ = ShowWindow(target, SW_HIDE);
        }
    }

    pub fn show_and_center_hwnd(hwnd_raw: isize, logical_width: f32, pixels_per_point: f32) {
        let target = HWND(hwnd_raw as *mut _);
        let phys_w = (logical_width * pixels_per_point) as i32;
        unsafe {
            let screen_w = GetSystemMetrics(SM_CXSCREEN);
            let screen_h = GetSystemMetrics(SM_CYSCREEN);
            let x = (screen_w - phys_w) / 2;
            let y = ((screen_h as f64) * 0.22) as i32;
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
    pub fn hide_hwnd(_hwnd_raw: isize) {}
    pub fn show_and_center_hwnd(_hwnd_raw: isize, _logical_width: f32, _ppp: f32) {}
}

fn row_type_label(entry: &AppEntry, is_confirming: bool) -> &'static str {
    if is_confirming {
        return "Confirm";
    }
    match entry.entry_type.as_str() {
        "file" => "File",
        "window" => "Window",
        "command" | "system_action" | "system_action_confirm" | "action" | "port_kill" => {
            "Command"
        }
        "calculator" | "clipboard" | "dev_copy" | "color_picker" | "web" => "Utility",
        _ => "Application",
    }
}

fn primary_action_label(entry: &AppEntry, is_confirming: bool) -> &'static str {
    if is_confirming {
        return "Confirm";
    }
    match entry.entry_type.as_str() {
        "calculator" | "clipboard" | "dev_copy" => "Copy Result",
        "color_picker" => "Pick Color",
        "window" => "Focus Window",
        "port_kill" => "Kill Process",
        "command" | "system_action" | "system_action_confirm" => "Run Command",
        "web" => "Search Web",
        "file" => "Open File",
        "action" if entry.launch_target == "settings" => "Open Settings",
        "action" => "Reload Index",
        _ => "Open Application",
    }
}

/// Draws a rounded translucent keycap chip with an optional vector Return glyph (`↵`).
fn draw_keycap_text(
    painter: &egui::Painter,
    right_x: f32,
    center_y: f32,
    text: &str,
    p: Palette,
) -> f32 {
    let font = FontId::proportional(11.0);
    let galley = painter.layout_no_wrap(text.to_string(), font.clone(), p.text_muted);
    let pad_x = 6.0_f32;
    let w = (galley.rect.width() + pad_x * 2.0).max(22.0);
    let h = 20.0_f32;
    let rect = Rect::from_min_size(Pos2::new(right_x - w, center_y - h * 0.5), Vec2::new(w, h));
    painter.rect_filled(rect, CornerRadius::same(5), p.keycap_bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(5),
        Stroke::new(1.0_f32, p.keycap_border),
        egui::StrokeKind::Inside,
    );
    painter.text(rect.center(), Align2::CENTER_CENTER, text, font, p.text_muted);
    rect.left()
}

fn draw_keycap_return(painter: &egui::Painter, right_x: f32, center_y: f32, p: Palette) -> f32 {
    let w = 22.0_f32;
    let h = 20.0_f32;
    let rect = Rect::from_min_size(Pos2::new(right_x - w, center_y - h * 0.5), Vec2::new(w, h));
    painter.rect_filled(rect, CornerRadius::same(5), p.keycap_bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(5),
        Stroke::new(1.0_f32, p.keycap_border),
        egui::StrokeKind::Inside,
    );
    draw_return_glyph(painter, rect.center(), p.text_muted);
    rect.left()
}

fn run_entry_as_admin(entry: &AppEntry) -> Result<bool, String> {
    let target = entry.launch_target.trim();
    if target.is_empty() {
        return Err("No target to run as Administrator.".to_string());
    }
    if entry.entry_type == "command" {
        return launch_elevated("powershell.exe", Some(&format!("-NoExit -Command {target}")));
    }
    if target.starts_with("shell:") {
        return launch_elevated("explorer.exe", Some(target));
    }
    launch_elevated(target, None)
}

struct CenrustApp {
    apps: Arc<RwLock<Vec<AppEntry>>>,
    usage: UsageTracker,
    clipboard: ClipboardHistory,
    settings: CenrustSettings,
    bangs: BangsConfig,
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
    settings_open: Arc<AtomicBool>,
    opened_at: Instant,
    was_focused: bool,
    need_focus_input: bool,
    select_all_on_focus: bool,

    query: String,
    results: Vec<AppEntry>,
    selected_index: usize,
    confirm_action_id: Option<String>,
    context_menu: Option<ContextMenuState>,
    toast: Option<(bool, String, Instant)>,
    last_height: f32,
    icon_textures: HashMap<String, TextureHandle>,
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
    ) -> Self {
        let apps = Arc::new(RwLock::new(Vec::new()));
        let usage = UsageTracker::load();
        let clipboard = ClipboardHistory::default();
        clipboard.start_watcher();
        let bangs = load_or_create_bangs_config();

        if let Ok(mut slot) = ctx_slot.lock() {
            *slot = Some(cc.egui_ctx.clone());
        }

        install_windows_fonts(&cc.egui_ctx);
        let p = resolve_palette(initial_settings.appearance);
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
            visible: true,
            settings_open: Arc::new(AtomicBool::new(false)),
            opened_at: Instant::now(),
            was_focused: false,
            need_focus_input: true,
            select_all_on_focus: true,
            query: String::new(),
            results: Vec::new(),
            selected_index: 0,
            confirm_action_id: None,
            context_menu: None,
            toast: startup_warning.map(|msg| (true, msg, Instant::now() + Duration::from_secs(8))),
            last_height: 0.0,
            icon_textures: HashMap::new(),
        };

        this.refresh_search(false);
        this
    }

    fn set_toast(&mut self, is_err: bool, text: String, secs: u64) {
        self.toast = Some((is_err, text, Instant::now() + Duration::from_secs(secs)));
    }

    fn sync_hwnd_and_vibrancy(&mut self, frame: &eframe::Frame, ctx: &egui::Context, p: Palette) {
        if let Ok(wh) = frame.window_handle() {
            if let RawWindowHandle::Win32(win32) = wh.as_raw() {
                let raw_hwnd = win32.hwnd.get();
                if self.main_hwnd.is_none() {
                    self.main_hwnd = Some(raw_hwnd);
                    self.shared_hwnd.store(raw_hwnd, Ordering::SeqCst);
                    self.opened_at = Instant::now();
                    win_native::show_and_center_hwnd(raw_hwnd, WINDOW_WIDTH, ctx.pixels_per_point());
                }

                if self.last_is_dark != Some(p.is_dark) {
                    win_native::apply_dwm_chrome(raw_hwnd, p.is_dark);
                    let _ = window_vibrancy::clear_acrylic(wh);
                    let _ = window_vibrancy::apply_acrylic(wh, Some(p.acrylic_tint));
                    apply_clean_visuals(ctx, p, true);
                    self.last_is_dark = Some(p.is_dark);
                }
            }
        }
    }

    fn refresh_search(&mut self, preserve_selection: bool) {
        let snapshot = self.apps.read().map(|g| g.clone()).unwrap_or_default();
        self.results = search_items(
            &self.query,
            &snapshot,
            &self.usage,
            &self.clipboard,
            &self.settings,
            &self.bangs,
        );
        if preserve_selection {
            if self.results.is_empty() {
                self.selected_index = 0;
            } else {
                self.selected_index = self.selected_index.min(self.results.len() - 1);
            }
        } else {
            self.selected_index = 0;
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
            win_native::show_and_center_hwnd(hwnd, WINDOW_WIDTH, ctx.pixels_per_point());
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
        if let Some(hwnd) = self.main_hwnd {
            win_native::hide_hwnd(hwnd);
        } else {
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }
    }

    fn open_settings(&mut self, ctx: &egui::Context) {
        self.hide_main(ctx);
        if let Ok(mut sv) = self.settings_view.lock() {
            sv.draft = self.settings.clone();
            sv.status_msg = None;
            let count = self.apps.read().map(|g| g.len()).unwrap_or(0);
            sv.sync_stats(count);
        }
        self.settings_open.store(true, Ordering::SeqCst);
        ctx.request_repaint();
    }

    fn resize_for_results(&mut self, ctx: &egui::Context) {
        let count = self.results.len();
        let toast_h = if self.toast.is_some() {
            TOAST_HEIGHT
        } else {
            0.0
        };
        let list_h = if count == 0 {
            0.0
        } else {
            (count as f32) * ROW_HEIGHT + LIST_PAD_Y * 2.0
        };
        let min_for_menu = if self.context_menu.is_some() { 248.0 } else { 0.0 };
        let target_h = ((SEARCH_ROW_HEIGHT + list_h + FOOTER_HEIGHT + toast_h).max(min_for_menu))
            .min(MAX_VISIBLE_HEIGHT);
        if (self.last_height - target_h).abs() > 0.5 {
            self.last_height = target_h;
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(WINDOW_WIDTH, target_h)));
        }
    }

    fn activate_entry(&mut self, entry: AppEntry, ctx: &egui::Context, ctrl_pressed: bool) {
        match entry.entry_type.as_str() {
            "calculator" | "clipboard" | "dev_copy" => {
                if entry.launch_target.is_empty() {
                    return;
                }
                match write_clipboard_text(&entry.launch_target) {
                    Ok(()) => {
                        self.clipboard.record(entry.launch_target);
                        self.hide_main(ctx);
                    }
                    Err(err) => self.set_toast(true, err, 4),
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
                    self.confirm_action_id = Some(entry.id);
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
                if run_shell_command(&entry.launch_target).is_ok() {
                    self.hide_main(ctx);
                }
            }
            "web" => {
                if entry.launch_target.is_empty() {
                    return;
                }
                if launch_detached(&entry.launch_target).is_ok() {
                    self.hide_main(ctx);
                }
            }
            "file" => {
                if entry.launch_target.is_empty() {
                    return;
                }
                let ok = if ctrl_pressed {
                    reveal_in_explorer(&entry.launch_target).is_ok()
                } else {
                    launch_detached(&entry.launch_target).is_ok()
                };
                if ok {
                    self.hide_main(ctx);
                }
            }
            "system_action" => {
                if execute_system_action(&entry.launch_target).is_ok() {
                    self.usage.record_launch(&entry.launch_target);
                    self.hide_main(ctx);
                }
            }
            "system_action_confirm" => {
                if self.confirm_action_id.as_deref() != Some(entry.id.as_str()) {
                    self.confirm_action_id = Some(entry.id);
                    return;
                }
                self.confirm_action_id = None;
                if execute_system_action(&entry.launch_target).is_ok() {
                    self.usage.record_launch(&entry.launch_target);
                    self.hide_main(ctx);
                }
            }
            "action" => {
                if entry.launch_target == "reindex" {
                    self.bangs = load_or_create_bangs_config();
                    self.trigger_reindex(ctx);
                    self.hide_main(ctx);
                } else if entry.launch_target == "settings" {
                    self.open_settings(ctx);
                }
            }
            _ => {
                if launch_detached(&entry.launch_target).is_ok() {
                    self.usage.record_launch(&entry.launch_target);
                    self.hide_main(ctx);
                }
            }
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
        self.settings = next;
        self.bangs = load_or_create_bangs_config();
        self.refresh_search(true);
        Ok(())
    }

    fn drain_events(&mut self, ctx: &egui::Context) {
        if let Some((_, _, expires)) = self.toast {
            if Instant::now() >= expires {
                self.toast = None;
            }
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
                    if set_autostart_enabled(next_val).is_ok() {
                        self.tray_autostart_item.set_checked(next_val);
                        self.settings.launch_at_startup = next_val;
                        let _ = save_settings_to_disk(&self.settings);
                        if let Ok(mut sv) = self.settings_view.lock() {
                            sv.draft.launch_at_startup = next_val;
                        }
                    }
                }
                AppEvent::AppsUpdated => {
                    self.refresh_search(true);
                    if let Ok(mut sv) = self.settings_view.lock() {
                        let count = self.apps.read().map(|g| g.len()).unwrap_or(0);
                        sv.sync_stats(count);
                    }
                }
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
                        for entry in guard.iter_mut() {
                            entry.icon_png = None;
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
                        let _ = launch_detached(&dir.to_string_lossy());
                    }
                }
                SettingsAction::RestartAsAdmin => {
                    match restart_as_admin() {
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
                    }
                }
            }
        }
    }

    fn get_or_upload_texture(
        &mut self,
        ctx: &egui::Context,
        entry: &AppEntry,
    ) -> Option<TextureHandle> {
        if let Some(tex) = self.icon_textures.get(&entry.id) {
            return Some(tex.clone());
        }
        let png = entry.icon_png.as_ref()?;
        let (w, h, rgba) = decode_png_rgba(png)?;
        let img = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
        let tex = ctx.load_texture(entry.id.clone(), img, TextureOptions::LINEAR);
        self.icon_textures.insert(entry.id.clone(), tex.clone());
        Some(tex)
    }

    fn draw_context_menu(&mut self, ctx: &egui::Context, full_rect: Rect, p: Palette) {
        let Some(menu) = self.context_menu.clone() else {
            return;
        };

        let menu_w = 240.0_f32;
        let has_path = has_filesystem_path(&menu.entry.launch_target);
        let items: Vec<(&str, &str, bool)> = vec![
            ("open", "Open", true),
            ("admin", "Run as Administrator", !menu.entry.launch_target.is_empty()),
            ("reveal", "Open File Location", has_path),
            ("copy", "Copy Path", !menu.entry.launch_target.is_empty()),
            ("settings", "Cenrust Settings...", true),
        ];

        let item_h = 32.0_f32;
        let pad_y = 6.0_f32;
        let menu_h = (items.len() as f32) * item_h + pad_y * 2.0;

        let x = menu.pos.x.clamp(full_rect.left() + 8.0, full_rect.right() - menu_w - 8.0);
        let y = menu.pos.y.clamp(full_rect.top() + 8.0, full_rect.bottom() - menu_h - 8.0);
        let menu_rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(menu_w, menu_h));

        let mut chosen: Option<&str> = None;
        let mut close_menu = false;

        egui::Area::new(Id::new("cenrust-context-menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(menu_rect.min)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(menu_rect.size(), egui::Sense::hover());
                let painter = ui.painter();
                paint_rounded_vgradient(painter, rect, 12.0, p.popover_top, None, p.popover_bottom);
                painter.rect_stroke(
                    rect,
                    CornerRadius::same(12),
                    Stroke::new(1.0_f32, p.outer_rim),
                    egui::StrokeKind::Inside,
                );

                let inner = Rect::from_min_max(
                    Pos2::new(rect.left() + 6.0, rect.top() + pad_y),
                    Pos2::new(rect.right() - 6.0, rect.bottom() - pad_y),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    for (id, label, enabled) in &items {
                        let (r, resp) = ui.allocate_exact_size(
                            Vec2::new(inner.width(), item_h),
                            if *enabled {
                                egui::Sense::click()
                            } else {
                                egui::Sense::hover()
                            },
                        );
                        if *enabled && resp.hovered() {
                            ui.painter().rect_filled(r, CornerRadius::same(7), p.selection_bg);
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
                        if *enabled && resp.clicked() {
                            chosen = Some(*id);
                            close_menu = true;
                        }
                    }
                });
            });

        // Close when clicking outside the menu.
        if ctx.input(|i| i.pointer.any_pressed()) {
            if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                if !menu_rect.contains(pos) {
                    close_menu = true;
                }
            }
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
                    if let Err(err) = reveal_in_explorer(&menu.entry.launch_target) {
                        self.set_toast(true, err, 4);
                    } else {
                        self.hide_main(ctx);
                    }
                }
                "copy" => match write_clipboard_text(&menu.entry.launch_target) {
                    Ok(()) => {
                        self.clipboard.record(menu.entry.launch_target);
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
            .with_inner_size([640.0, 500.0])
            .with_min_inner_size([560.0, 420.0])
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

        let p = resolve_palette(self.settings.appearance);
        self.sync_hwnd_and_vibrancy(frame, ctx, p);
        self.drain_events(ctx);
        self.draw_settings_viewport(ctx);

        if !self.visible {
            ctx.request_repaint_after(Duration::from_millis(60));
        }

        if self.visible
            && self.settings.hide_on_blur
            && !self.settings_open.load(Ordering::SeqCst)
            && self.context_menu.is_none()
        {
            let focused = self
                .main_hwnd
                .map(win_native::is_hwnd_foreground)
                .unwrap_or_else(|| ctx.input(|i| i.focused));
            if focused {
                self.was_focused = true;
            } else if self.was_focused && self.opened_at.elapsed() > Duration::from_millis(220) {
                self.hide_main(ctx);
            }
        }

        if self.visible {
            let (down, up, enter, ctrl_enter, escape) = ctx.input(|i| {
                let ctrl = i.modifiers.ctrl || i.modifiers.command;
                (
                    i.key_pressed(Key::ArrowDown) || (ctrl && i.key_pressed(Key::N)),
                    i.key_pressed(Key::ArrowUp) || (ctrl && i.key_pressed(Key::P)),
                    i.key_pressed(Key::Enter) && !ctrl,
                    i.key_pressed(Key::Enter) && ctrl,
                    i.key_pressed(Key::Escape),
                )
            });

            if escape && self.context_menu.is_some() {
                self.context_menu = None;
            } else if self.context_menu.is_none() {
                if down && !self.results.is_empty() {
                    self.confirm_action_id = None;
                    self.selected_index = (self.selected_index + 1) % self.results.len();
                } else if up && !self.results.is_empty() {
                    self.confirm_action_id = None;
                    self.selected_index =
                        (self.selected_index + self.results.len() - 1) % self.results.len();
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
        }

        self.resize_for_results(ctx);

        let mut full_rect_capture = Rect::NOTHING;

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::TRANSPARENT).inner_margin(Margin::ZERO))
            .show(ctx, |ui| {
                let full_rect = ui.available_rect_before_wrap();
                full_rect_capture = full_rect;
                let painter = ui.painter().clone();

                // True multi-layer optical liquid-glass shell
                paint_optical_glass_shell(&painter, full_rect, 16.0, p);

                // Top search row (54px tall, 18px horizontal padding)
                let bar_rect = Rect::from_min_size(
                    full_rect.min,
                    Vec2::new(full_rect.width(), SEARCH_ROW_HEIGHT),
                );

                draw_magnifying_glass(
                    &painter,
                    Pos2::new(bar_rect.left() + 26.0, bar_rect.center().y),
                    16.0,
                    p.icon_stroke,
                );

                let hint_text = if self.query.is_empty() {
                    "Alt+Space"
                } else {
                    "Esc · Clear"
                };
                let hint_rect = painter.text(
                    Pos2::new(bar_rect.right() - 18.0, bar_rect.center().y),
                    Align2::RIGHT_CENTER,
                    hint_text,
                    FontId::proportional(12.5),
                    p.text_muted,
                );

                let input_rect = Rect::from_min_max(
                    Pos2::new(bar_rect.left() + 48.0, bar_rect.top() + 12.0),
                    Pos2::new(hint_rect.left() - 12.0, bar_rect.bottom() - 12.0),
                );
                let input_id = Id::new("cenrust-search-input");
                let mut query_changed = false;
                ui.scope_builder(egui::UiBuilder::new().max_rect(input_rect), |ui| {
                    let edit = egui::TextEdit::singleline(&mut self.query)
                        .id(input_id)
                        .frame(false)
                        .font(FontId::proportional(18.0))
                        .text_color(p.text_primary)
                        .hint_text(
                            RichText::new("Search apps, files, or commands").color(p.text_muted),
                        )
                        .desired_width(input_rect.width());

                    let resp = ui.add(edit);
                    if self.need_focus_input {
                        resp.request_focus();
                        if self.select_all_on_focus {
                            if let Some(mut state) = egui::TextEdit::load_state(ctx, input_id) {
                                let ccursor = egui::text::CCursor::new(self.query.chars().count());
                                state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                                    egui::text::CCursor::new(0),
                                    ccursor,
                                )));
                                state.store(ctx, input_id);
                            }
                        }
                        self.need_focus_input = false;
                    }
                    if resp.changed() {
                        query_changed = true;
                    }
                });

                if query_changed {
                    self.refresh_search(false);
                }

                // Inset 1.0px horizontal divider (16px left/right margin)
                let mut cursor_y = bar_rect.bottom();
                painter.line_segment(
                    [
                        Pos2::new(full_rect.left() + 16.0, cursor_y),
                        Pos2::new(full_rect.right() - 16.0, cursor_y),
                    ],
                    Stroke::new(1.0_f32, p.divider),
                );

                // Optional inline toast strip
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

                // Footer (38px tall) with inset 1.0px divider and vector Return arrow keycap
                let footer_rect = Rect::from_min_max(
                    Pos2::new(full_rect.left(), full_rect.bottom() - FOOTER_HEIGHT),
                    full_rect.max,
                );
                painter.line_segment(
                    [
                        Pos2::new(full_rect.left() + 16.0, footer_rect.top()),
                        Pos2::new(full_rect.right() - 16.0, footer_rect.top()),
                    ],
                    Stroke::new(1.0_f32, p.divider),
                );

                let selected_entry = self.results.get(self.selected_index).cloned();
                let is_sel_confirming = selected_entry
                    .as_ref()
                    .is_some_and(|e| self.confirm_action_id.as_deref() == Some(e.id.as_str()));

                if let Some(ref sel) = selected_entry {
                    let f_icon_center = Pos2::new(footer_rect.left() + 24.0, footer_rect.center().y);
                    if let Some(tex) = self.get_or_upload_texture(ctx, sel) {
                        painter.image(
                            tex.id(),
                            Rect::from_center_size(f_icon_center, Vec2::splat(16.0)),
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        draw_doc_icon(
                            &painter,
                            f_icon_center,
                            7.0,
                            Stroke::new(1.3_f32, p.icon_stroke),
                        );
                    }
                    let short_name =
                        truncate_text(&painter, &sel.name, FontId::proportional(12.5), 240.0);
                    painter.text(
                        Pos2::new(footer_rect.left() + 40.0, footer_rect.center().y),
                        Align2::LEFT_CENTER,
                        short_name,
                        FontId::proportional(12.5),
                        p.text_muted,
                    );
                }

                let mut rx = footer_rect.right() - 18.0;
                let fy = footer_rect.center().y;
                if let Some(ref sel) = selected_entry {
                    if sel.entry_type == "file" {
                        rx = draw_keycap_return(&painter, rx, fy, p) - 4.0;
                        rx = draw_keycap_text(&painter, rx, fy, "Ctrl", p) - 7.0;
                        let rg = painter.text(
                            Pos2::new(rx, fy),
                            Align2::RIGHT_CENTER,
                            "Reveal",
                            FontId::proportional(12.0),
                            p.text_muted,
                        );
                        rx = rg.left() - 12.0;
                        painter.line_segment(
                            [Pos2::new(rx, fy - 8.0), Pos2::new(rx, fy + 8.0)],
                            Stroke::new(1.0_f32, p.divider),
                        );
                        rx -= 12.0;
                    }

                    // Vector Return glyph (`↵`) — never renders as tofu `□`!
                    rx = draw_keycap_return(&painter, rx, fy, p) - 8.0;
                    let action_text = primary_action_label(sel, is_sel_confirming);
                    painter.text(
                        Pos2::new(rx, fy),
                        Align2::RIGHT_CENTER,
                        action_text,
                        FontId::proportional(12.0),
                        if is_sel_confirming {
                            p.danger
                        } else {
                            p.text_primary
                        },
                    );
                }

                // Result rows (42px tall, 10px side inset, 10.0 radius)
                if !self.results.is_empty() {
                    let list_rect = Rect::from_min_max(
                        Pos2::new(full_rect.left() + 10.0, cursor_y + LIST_PAD_Y),
                        Pos2::new(full_rect.right() - 10.0, footer_rect.top() - LIST_PAD_Y),
                    );

                    let mut clicked_index: Option<usize> = None;
                    let mut right_clicked: Option<(usize, Pos2)> = None;

                    ui.scope_builder(egui::UiBuilder::new().max_rect(list_rect), |ui| {
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let entries = self.results.clone();
                                for (idx, entry) in entries.iter().enumerate() {
                                    let is_selected = idx == self.selected_index;
                                    let is_confirming = self.confirm_action_id.as_deref()
                                        == Some(entry.id.as_str());

                                    let (row_rect, resp) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), ROW_HEIGHT),
                                        egui::Sense::click(),
                                    );

                                    if self.context_menu.is_none()
                                        && resp.hovered()
                                        && idx != self.selected_index
                                    {
                                        self.selected_index = idx;
                                        self.confirm_action_id = None;
                                    }
                                    if resp.clicked() && self.context_menu.is_none() {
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
                                        if is_confirming {
                                            rp.rect_filled(
                                                row_rect,
                                                CornerRadius::same(10),
                                                Color32::from_rgba_unmultiplied(239, 68, 68, 46),
                                            );
                                            rp.rect_stroke(
                                                row_rect,
                                                CornerRadius::same(10),
                                                Stroke::new(1.0_f32, p.danger),
                                                egui::StrokeKind::Inside,
                                            );
                                        } else {
                                            paint_crystal_lens_row(rp, row_rect, 10.0, p);
                                        }
                                    }

                                    // 20×20 icon slot (native Windows icon untouched OR bare 1.5px outline)
                                    let icon_center =
                                        Pos2::new(row_rect.left() + 24.0, row_rect.center().y);
                                    if let Some(tex) = self.get_or_upload_texture(ctx, entry) {
                                        rp.image(
                                            tex.id(),
                                            Rect::from_center_size(icon_center, Vec2::splat(20.0)),
                                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                            Color32::WHITE,
                                        );
                                    } else {
                                        draw_action_icon(
                                            rp,
                                            icon_center,
                                            18.0,
                                            entry,
                                            if is_confirming { p.danger } else { p.icon_stroke },
                                        );
                                    }

                                    let type_lbl = row_type_label(entry, is_confirming);
                                    let right_galley = rp.text(
                                        Pos2::new(row_rect.right() - 12.0, row_rect.center().y),
                                        Align2::RIGHT_CENTER,
                                        type_lbl,
                                        FontId::proportional(12.5),
                                        if is_confirming { p.danger } else { p.text_muted },
                                    );

                                    let title = if is_confirming {
                                        if entry.entry_type == "port_kill" {
                                            format!("Kill {}?", entry.name)
                                        } else {
                                            format!("Confirm {}?", entry.name)
                                        }
                                    } else {
                                        entry.name.clone()
                                    };
                                    let title_font = if entry.entry_type == "calculator"
                                        || entry.entry_type == "dev_copy"
                                    {
                                        FontId::monospace(13.5)
                                    } else {
                                        FontId::proportional(13.5)
                                    };
                                    let max_w =
                                        (right_galley.left() - (row_rect.left() + 44.0) - 12.0)
                                            .max(40.0);
                                    let truncated =
                                        truncate_text(rp, &title, title_font.clone(), max_w);
                                    rp.text(
                                        Pos2::new(row_rect.left() + 44.0, row_rect.center().y),
                                        Align2::LEFT_CENTER,
                                        truncated,
                                        title_font,
                                        if is_confirming { p.danger } else { p.text_primary },
                                    );
                                }
                            });
                    });

                    if let Some((idx, pos)) = right_clicked {
                        self.selected_index = idx;
                        if let Some(entry) = self.results.get(idx).cloned() {
                            self.context_menu = Some(ContextMenuState { entry, pos });
                        }
                    } else if let Some(idx) = clicked_index {
                        self.selected_index = idx;
                        let ctrl = ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);
                        self.activate_selected(ctx, ctrl);
                    }
                }
            });

        if self.context_menu.is_some() {
            self.draw_context_menu(ctx, full_rect_capture, p);
        }
    }
}

fn truncate_text(painter: &egui::Painter, text: &str, font: FontId, max_width: f32) -> String {
    let galley = painter.layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE);
    if galley.rect.width() <= max_width {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut lo = 0usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let candidate = format!("{}…", chars[..mid].iter().collect::<String>());
        let w = painter
            .layout_no_wrap(candidate, font.clone(), Color32::WHITE)
            .rect
            .width();
        if w <= max_width {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    format!("{}…", chars[..lo].iter().collect::<String>())
}

fn load_embedded_icon() -> Option<(Vec<u8>, u32, u32)> {
    let bytes = include_bytes!("../app-icon.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some((img.into_raw(), w, h))
}

fn main() -> eframe::Result<()> {
    let (_instance_guard, show_event_raw) = match win_native::acquire_single_instance() {
        Some(pair) => pair,
        None => return Ok(()),
    };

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
                if let Ok(slot) = ev_ctx.lock() {
                    if let Some(ref c) = *slot {
                        c.request_repaint();
                    }
                }
            };

            let toggle_now = || {
                let hwnd = ev_hwnd.load(Ordering::SeqCst);
                if hwnd != 0 {
                    let scale = win_native::window_dpi_scale(hwnd);
                    if win_native::is_hwnd_visible(hwnd) {
                        let _ = ev_tx.send(AppEvent::HideLauncher);
                        win_native::hide_hwnd(hwnd);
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
                    let scale = win_native::window_dpi_scale(hwnd);
                    win_native::show_and_center_hwnd(hwnd, WINDOW_WIDTH, scale);
                }
                wake();
            };

            loop {
                if let Some(ev_raw) = show_event_raw {
                    if win_native::poll_show_event(ev_raw) {
                        toggle_now();
                    }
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
        .with_inner_size([WINDOW_WIDTH, SEARCH_ROW_HEIGHT + FOOTER_HEIGHT])
        .with_transparent(true)
        .with_decorations(false)
        .with_always_on_top()
        .with_taskbar(false)
        .with_resizable(false);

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
            )))
        }),
    )
}
