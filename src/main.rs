#![windows_subsystem = "windows"]

mod action_icons;
mod bangs;
mod clipboard_history;
mod dev_utils;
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

use action_icons::{draw_action_icon, draw_magnifying_glass};
use bangs::{load_or_create_bangs_config, BangsConfig};
use clipboard_history::{write_clipboard_text, ClipboardHistory};
use dev_utils::run_eyedropper;
use eframe::egui::{
    self, Align2, Color32, ColorImage, CornerRadius, FontId, Id, Key, Margin, Pos2, Rect,
    RichText, Stroke, TextureHandle, TextureOptions, Vec2, ViewportBuilder, ViewportCommand,
    ViewportId,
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
    apply_clean_visuals, install_windows_fonts, palette_for, DANGER, TEXT_MUTED,
    TEXT_PLACEHOLDER, TEXT_PRIMARY, TEXT_SECONDARY,
};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{
    Icon as TrayIconImage, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};
use usage::UsageTracker;
use window_switcher::focus_window;

const WINDOW_WIDTH: f32 = 680.0;
const HEADER_PAD_TOP: f32 = 14.0;
const SEARCH_PILL_HEIGHT: f32 = 42.0;
const CHIPS_ROW_HEIGHT: f32 = 34.0;
const ROW_HEIGHT: f32 = 48.0;
const ROW_GAP: f32 = 3.0;
const LIST_PAD_BOTTOM: f32 = 12.0;
const TOAST_HEIGHT: f32 = 26.0;
const MAX_VISIBLE_HEIGHT: f32 = 580.0;

const MODE_CHIPS: &[(&str, &str)] = &[
    ("Apps", ""),
    ("Files", "f "),
    ("Windows", "w "),
    ("Ports", "port "),
    ("Clipboard", "cb "),
    ("GitHub", "!gh "),
    ("Settings", "cenrust settings"),
];

#[derive(Debug, Clone)]
enum AppEvent {
    ShowLauncher,
    HideLauncher,
    OpenClipboard,
    OpenSettings,
    ToggleAutostart,
    Quit,
    AppsUpdated,
    ColorPicked(Option<String>),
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

    pub fn apply_dwm_rounded_dark(hwnd_raw: isize) {
        let target = HWND(hwnd_raw as *mut _);
        unsafe {
            let corner = DWMWCP_ROUND.0 as u32;
            let _ = DwmSetWindowAttribute(
                target,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner as *const _ as *const _,
                std::mem::size_of::<u32>() as u32,
            );
            let dark: u32 = 1;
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
    pub fn apply_dwm_rounded_dark(_hwnd_raw: isize) {}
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

fn row_right_hint(entry: &AppEntry, is_confirming: bool) -> &'static str {
    if is_confirming {
        return "Confirm ↵";
    }
    match entry.entry_type.as_str() {
        "calculator" | "clipboard" | "dev_copy" => "Copy ↵",
        "color_picker" => "Pick ↵",
        "window" => "Focus ↵",
        "port_kill" => "Kill ↵",
        "command" | "system_action" | "system_action_confirm" => "Run ↵",
        "web" => "Search ↵",
        "file" => "Open ↵ · ^↵ Reveal",
        "action" if entry.launch_target == "settings" => "Settings ↵",
        "action" => "Reload ↵",
        _ => "Open ↵",
    }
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
    applied_theme: String,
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
        let p = palette_for(&initial_settings.theme);
        apply_clean_visuals(&cc.egui_ctx, Color32::TRANSPARENT, p.caret);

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
            applied_theme: String::new(),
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

    fn init_hwnd_and_vibrancy(&mut self, frame: &eframe::Frame, ctx: &egui::Context) {
        if let Ok(wh) = frame.window_handle() {
            if let RawWindowHandle::Win32(win32) = wh.as_raw() {
                let raw_hwnd = win32.hwnd.get();
                let first_init = self.main_hwnd.is_none();
                if first_init {
                    self.main_hwnd = Some(raw_hwnd);
                    self.shared_hwnd.store(raw_hwnd, Ordering::SeqCst);
                    win_native::apply_dwm_rounded_dark(raw_hwnd);
                    self.opened_at = Instant::now();
                    win_native::show_and_center_hwnd(raw_hwnd, WINDOW_WIDTH, ctx.pixels_per_point());
                }

                // Apply (or live-update) Windows 11 Acrylic blur tint when theme changes.
                if self.applied_theme != self.settings.theme {
                    let p = palette_for(&self.settings.theme);
                    let _ = window_vibrancy::clear_acrylic(wh);
                    let _ = window_vibrancy::apply_acrylic(wh, Some(p.acrylic_tint));
                    self.applied_theme = self.settings.theme.clone();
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
        }
    }

    fn show_main(&mut self, ctx: &egui::Context, clipboard_mode: bool) {
        if clipboard_mode {
            self.query = "cb ".to_string();
            self.select_all_on_focus = false;
        } else {
            self.select_all_on_focus = true;
        }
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
            (count as f32) * (ROW_HEIGHT + ROW_GAP) + 8.0
        };
        let target_h = (HEADER_PAD_TOP + SEARCH_PILL_HEIGHT + 10.0 + CHIPS_ROW_HEIGHT + toast_h + list_h + LIST_PAD_BOTTOM)
            .min(MAX_VISIBLE_HEIGHT);
        if (self.last_height - target_h).abs() > 0.5 {
            self.last_height = target_h;
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(WINDOW_WIDTH, target_h)));
        }
    }

    fn activate_selected(&mut self, ctx: &egui::Context, ctrl_pressed: bool) {
        let Some(entry) = self.results.get(self.selected_index).cloned() else {
            return;
        };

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

    fn trigger_reindex(&mut self, ctx: &egui::Context) {
        let notify_tx = self.tx.clone();
        let notify_ctx = ctx.clone();
        spawn_background_index(self.apps.clone(), move || {
            let _ = notify_tx.send(AppEvent::AppsUpdated);
            notify_ctx.request_repaint();
        });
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

        self.init_hwnd_and_vibrancy(frame, ctx);
        self.drain_events(ctx);
        self.draw_settings_viewport(ctx);

        if !self.visible {
            ctx.request_repaint_after(Duration::from_millis(60));
        }

        if self.visible && self.settings.hide_on_blur && !self.settings_open.load(Ordering::SeqCst) {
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

        self.resize_for_results(ctx);

        let p = palette_for(&self.settings.theme);

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::TRANSPARENT).inner_margin(Margin::ZERO))
            .show(ctx, |ui| {
                let full_rect = ui.available_rect_before_wrap();
                let painter = ui.painter().clone();
                let outer_radius = CornerRadius::same(14);

                // Translucent frosted tint letting Windows 11 Acrylic desktop blur shine through
                painter.rect_filled(full_rect, outer_radius, p.shell_bg);
                painter.rect_stroke(
                    full_rect,
                    outer_radius,
                    Stroke::new(1.0_f32, p.shell_stroke),
                    egui::StrokeKind::Inside,
                );

                // Soft frosted top glass sheen
                let sheen = Rect::from_min_max(
                    Pos2::new(full_rect.left() + 18.0, full_rect.top() + 1.0),
                    Pos2::new(full_rect.right() - 18.0, full_rect.top() + 2.2),
                );
                painter.rect_filled(sheen, CornerRadius::same(1), p.top_sheen);

                // Full rounded frosted search pill (matching reference screenshot)
                let pill_rect = Rect::from_min_size(
                    Pos2::new(full_rect.left() + 16.0, full_rect.top() + HEADER_PAD_TOP),
                    Vec2::new(full_rect.width() - 32.0, SEARCH_PILL_HEIGHT),
                );
                let pill_radius = CornerRadius::same(21);
                painter.rect_filled(pill_rect, pill_radius, p.pill_bg);
                painter.rect_stroke(
                    pill_rect,
                    pill_radius,
                    Stroke::new(1.0_f32, p.pill_stroke),
                    egui::StrokeKind::Inside,
                );

                draw_magnifying_glass(
                    &painter,
                    Pos2::new(pill_rect.left() + 21.0, pill_rect.center().y),
                    15.5,
                    TEXT_SECONDARY,
                );

                let input_rect = Rect::from_min_max(
                    Pos2::new(pill_rect.left() + 40.0, pill_rect.top() + 9.0),
                    Pos2::new(pill_rect.right() - 62.0, pill_rect.bottom() - 9.0),
                );
                let input_id = Id::new("cenrust-search-input");
                let mut query_changed = false;
                ui.scope_builder(egui::UiBuilder::new().max_rect(input_rect), |ui| {
                    let edit = egui::TextEdit::singleline(&mut self.query)
                        .id(input_id)
                        .frame(false)
                        .font(FontId::proportional(15.0))
                        .text_color(TEXT_PRIMARY)
                        .hint_text(
                            RichText::new("Search apps, files, commands, or math")
                                .color(TEXT_PLACEHOLDER),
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

                // Subtle Esc label inside pill right edge
                painter.text(
                    Pos2::new(pill_rect.right() - 18.0, pill_rect.center().y),
                    Align2::RIGHT_CENTER,
                    if self.query.is_empty() { "Alt+Space" } else { "Esc" },
                    FontId::proportional(10.5),
                    TEXT_MUTED,
                );

                // Clickable frosted mode chips row (matching reference screenshot pills)
                let chips_top = pill_rect.bottom() + 10.0;
                let chips_rect = Rect::from_min_size(
                    Pos2::new(full_rect.left() + 16.0, chips_top),
                    Vec2::new(full_rect.width() - 32.0, CHIPS_ROW_HEIGHT),
                );
                let mut chip_clicked: Option<&str> = None;
                ui.scope_builder(egui::UiBuilder::new().max_rect(chips_rect), |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 7.0;
                        let q_lower = self.query.to_lowercase();
                        for (label, prefix) in MODE_CHIPS {
                            let is_active = if prefix.is_empty() {
                                !MODE_CHIPS
                                    .iter()
                                    .skip(1)
                                    .any(|(_, p)| !p.is_empty() && q_lower.starts_with(p))
                            } else {
                                q_lower.starts_with(prefix)
                            };
                            let fill = if is_active {
                                p.pill_active_bg
                            } else {
                                p.pill_bg
                            };
                            let btn = egui::Button::new(
                                RichText::new(*label)
                                    .color(if is_active { TEXT_PRIMARY } else { TEXT_SECONDARY })
                                    .size(11.5),
                            )
                            .fill(fill)
                            .stroke(Stroke::new(
                                1.0_f32,
                                if is_active {
                                    p.row_selected_stroke
                                } else {
                                    p.pill_stroke
                                },
                            ))
                            .corner_radius(CornerRadius::same(10))
                            .min_size(Vec2::new(0.0, 24.0));

                            if ui.add(btn).clicked() {
                                chip_clicked = Some(prefix);
                            }
                        }
                    });
                });

                if let Some(prefix) = chip_clicked {
                    if prefix == "cenrust settings" {
                        self.open_settings(ctx);
                    } else {
                        self.query = prefix.to_string();
                        self.need_focus_input = true;
                        self.select_all_on_focus = false;
                        query_changed = true;
                    }
                }

                if query_changed {
                    self.refresh_search(false);
                }

                let mut cursor_y = chips_rect.bottom();

                // Inline toast if present
                if let Some((is_err, ref msg, _)) = self.toast {
                    let color = if is_err { DANGER } else { TEXT_PRIMARY };
                    painter.text(
                        Pos2::new(full_rect.left() + 20.0, cursor_y + TOAST_HEIGHT * 0.5),
                        Align2::LEFT_CENTER,
                        msg,
                        FontId::proportional(11.5),
                        color,
                    );
                    cursor_y += TOAST_HEIGHT;
                }

                // Airy translucent result rows
                if !self.results.is_empty() {
                    let list_rect = Rect::from_min_max(
                        Pos2::new(full_rect.left() + 12.0, cursor_y + 2.0),
                        Pos2::new(full_rect.right() - 12.0, full_rect.bottom() - LIST_PAD_BOTTOM),
                    );

                    let mut clicked_index: Option<usize> = None;

                    ui.scope_builder(egui::UiBuilder::new().max_rect(list_rect), |ui| {
                        ui.spacing_mut().item_spacing.y = ROW_GAP;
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

                                    if resp.hovered() && idx != self.selected_index {
                                        self.selected_index = idx;
                                        self.confirm_action_id = None;
                                    }
                                    if resp.clicked() {
                                        clicked_index = Some(idx);
                                    }

                                    let rp = ui.painter();
                                    if is_confirming {
                                        rp.rect_filled(
                                            row_rect,
                                            CornerRadius::same(12),
                                            Color32::from_rgba_unmultiplied(239, 68, 68, 56),
                                        );
                                        rp.rect_stroke(
                                            row_rect,
                                            CornerRadius::same(12),
                                            Stroke::new(
                                                1.0_f32,
                                                Color32::from_rgba_unmultiplied(255, 130, 130, 96),
                                            ),
                                            egui::StrokeKind::Inside,
                                        );
                                    } else if is_selected {
                                        rp.rect_filled(
                                            row_rect,
                                            CornerRadius::same(12),
                                            p.row_selected_bg,
                                        );
                                        rp.rect_stroke(
                                            row_rect,
                                            CornerRadius::same(12),
                                            Stroke::new(1.0_f32, p.row_selected_stroke),
                                            egui::StrokeKind::Inside,
                                        );
                                    }

                                    // 30×30 rounded icon tile (native PNG or frosted glass glyph)
                                    let icon_rect = Rect::from_center_size(
                                        Pos2::new(row_rect.left() + 24.0, row_rect.center().y),
                                        Vec2::splat(30.0),
                                    );
                                    if let Some(tex) = self.get_or_upload_texture(ctx, entry) {
                                        rp.image(
                                            tex.id(),
                                            icon_rect,
                                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                            Color32::WHITE,
                                        );
                                    } else {
                                        draw_action_icon(rp, icon_rect, entry, is_selected);
                                    }

                                    let right_hint = if is_selected || is_confirming {
                                        row_right_hint(entry, is_confirming)
                                    } else {
                                        ""
                                    };
                                    let right_left = if !right_hint.is_empty() {
                                        rp.text(
                                            Pos2::new(row_rect.right() - 14.0, row_rect.center().y),
                                            Align2::RIGHT_CENTER,
                                            right_hint,
                                            FontId::proportional(11.0),
                                            if is_confirming { DANGER } else { TEXT_MUTED },
                                        )
                                        .left()
                                    } else {
                                        row_rect.right() - 14.0
                                    };

                                    let title = if is_confirming {
                                        if entry.entry_type == "port_kill" {
                                            format!("Confirm Kill {}?", entry.name)
                                        } else {
                                            format!("Confirm {}?", entry.name)
                                        }
                                    } else {
                                        entry.name.clone()
                                    };
                                    let subtitle = if is_confirming {
                                        "Press Enter again to execute · Esc to cancel".to_string()
                                    } else {
                                        entry.subtitle.clone()
                                    };

                                    let max_w = (right_left - (row_rect.left() + 48.0) - 10.0)
                                        .max(60.0);
                                    let title_font = if entry.entry_type == "calculator"
                                        || entry.entry_type == "dev_copy"
                                    {
                                        FontId::monospace(13.5)
                                    } else {
                                        FontId::proportional(13.5)
                                    };
                                    let title_tr = truncate_text(rp, &title, title_font.clone(), max_w);
                                    let sub_tr =
                                        truncate_text(rp, &subtitle, FontId::proportional(11.0), max_w);

                                    rp.text(
                                        Pos2::new(row_rect.left() + 48.0, row_rect.center().y - 8.0),
                                        Align2::LEFT_CENTER,
                                        title_tr,
                                        title_font,
                                        if is_confirming {
                                            DANGER
                                        } else {
                                            TEXT_PRIMARY
                                        },
                                    );
                                    rp.text(
                                        Pos2::new(row_rect.left() + 48.0, row_rect.center().y + 8.5),
                                        Align2::LEFT_CENTER,
                                        sub_tr,
                                        FontId::proportional(11.0),
                                        if is_confirming { DANGER } else { TEXT_SECONDARY },
                                    );
                                }
                            });
                    });

                    if let Some(idx) = clicked_index {
                        self.selected_index = idx;
                        let ctrl = ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);
                        self.activate_selected(ctx, ctrl);
                    }
                }
            });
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
        &autostart_item,
        &sep,
        &quit_item,
    ]);

    let mut tray_builder = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("Cenrust")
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
        .with_inner_size([WINDOW_WIDTH, HEADER_PAD_TOP + SEARCH_PILL_HEIGHT + 10.0 + CHIPS_ROW_HEIGHT + LIST_PAD_BOTTOM])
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
