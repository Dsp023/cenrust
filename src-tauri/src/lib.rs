pub mod clipboard_history;
pub mod commands;
pub mod files;
pub mod icons;
pub mod indexer;
pub mod settings;
pub mod system_actions;
pub mod usage;

use clipboard_history::ClipboardHistory;
use indexer::{spawn_background_index, AppState};
use settings::{
    load_settings, parse_shortcut, save_settings_to_disk, ActiveShortcuts, TrayAutostartItem,
    DEFAULT_CLIPBOARD_HOTKEY, DEFAULT_TOGGLE_HOTKEY,
};
use std::sync::{Arc, RwLock};
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, Position, WebviewWindow,
    WindowEvent,
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use usage::UsageTracker;

/// Forces the launcher window to become the Windows foreground window so the
/// search input receives keystrokes immediately after the global hotkey fires.
#[cfg(windows)]
fn force_foreground_window(window: &WebviewWindow) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, GetForegroundWindow, GetWindowThreadProcessId, SetForegroundWindow,
    };

    let Ok(raw_hwnd) = window.hwnd() else {
        return;
    };
    let target_hwnd = HWND(raw_hwnd.0);

    unsafe {
        let fg_hwnd = GetForegroundWindow();
        let current_thread_id = GetCurrentThreadId();
        let fg_thread_id = GetWindowThreadProcessId(fg_hwnd, None);

        let attached = fg_thread_id != 0
            && fg_thread_id != current_thread_id
            && AttachThreadInput(fg_thread_id, current_thread_id, true).as_bool();

        let _ = BringWindowToTop(target_hwnd);
        let _ = SetForegroundWindow(target_hwnd);

        if attached {
            let _ = AttachThreadInput(fg_thread_id, current_thread_id, false);
        }
    }
}

#[cfg(not(windows))]
fn force_foreground_window(_window: &WebviewWindow) {}

/// Positions the window horizontally centered at ~22% from the top of the primary monitor.
fn position_window_spotlight(window: &WebviewWindow) {
    let monitor = window
        .primary_monitor()
        .ok()
        .flatten()
        .or_else(|| window.current_monitor().ok().flatten());

    if let Some(monitor) = monitor {
        let scale = monitor.scale_factor();
        let mon_pos = monitor.position();
        let mon_size = monitor.size();
        let win_size = window.outer_size().unwrap_or(PhysicalSize::new(
            (680.0 * scale) as u32,
            (440.0 * scale) as u32,
        ));

        let x = mon_pos.x + ((mon_size.width as i32 - win_size.width as i32) / 2);
        let y = mon_pos.y + ((mon_size.height as f64) * 0.22) as i32;

        let _ = window.set_position(Position::Physical(PhysicalPosition::new(x, y)));
    }
}

fn show_launcher(app: &AppHandle, event_name: &str) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };

    if !window.is_visible().unwrap_or(false) {
        position_window_spotlight(&window);
        let _ = window.unminimize();
        let _ = window.show();
    }
    let _ = window.set_focus();
    force_foreground_window(&window);

    let _ = app.emit(event_name, ());
}

/// Toggles the Cenrust floating launcher window visibility and focus.
pub fn toggle_launcher(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };

    if window.is_visible().unwrap_or(false) {
        let _ = window.hide();
        return;
    }

    show_launcher(app, "cenrust://opened");
}

/// Shows and focuses the dedicated Settings window.
pub fn open_settings_window(app: &AppHandle) {
    if let Some(main_win) = app.get_webview_window("main") {
        let _ = main_win.hide();
    }

    if let Some(settings_win) = app.get_webview_window("settings") {
        let _ = settings_win.unminimize();
        let _ = settings_win.show();
        let _ = settings_win.set_focus();
        force_foreground_window(&settings_win);
        let _ = app.emit("cenrust://settings-opened", ());
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let initial_settings = load_settings();
    let app_state = AppState {
        apps: Arc::new(RwLock::new(Vec::new())),
        usage: UsageTracker::load(),
        clipboard: ClipboardHistory::default(),
        settings: Arc::new(RwLock::new(initial_settings.clone())),
        active_shortcuts: Arc::new(RwLock::new(ActiveShortcuts::default())),
        tray_autostart: TrayAutostartItem::default(),
    };

    let handler_shortcuts = app_state.active_shortcuts.clone();

    tauri::Builder::default()
        // Single-instance MUST be registered first so duplicate launches toggle the running instance.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            toggle_launcher(app);
        }))
        .manage(app_state.clone())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![]),
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app, shortcut, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    let (toggle, clipboard) = handler_shortcuts
                        .read()
                        .map(|g| (g.toggle, g.clipboard))
                        .unwrap_or((None, None));

                    if toggle == Some(*shortcut) {
                        toggle_launcher(app);
                    } else if clipboard == Some(*shortcut) {
                        show_launcher(app, "cenrust://open-clipboard");
                    }
                })
                .build(),
        )
        .on_window_event(|window, event| {
            // Keep Cenrust running in the tray when closing the Settings window.
            if window.label() == "settings" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::search_apps,
            commands::launch_entry,
            commands::run_system_action,
            commands::reveal_in_explorer,
            commands::copy_to_clipboard,
            commands::run_shell_command,
            commands::reindex_apps,
            commands::get_settings,
            commands::save_settings,
            commands::reset_settings,
            commands::clear_icon_cache,
            commands::clear_usage_stats,
            commands::open_settings_window,
            commands::open_data_folder,
            commands::get_app_info,
        ])
        .setup(move |app| {
            // Index installed Windows applications and extract native icons in the background.
            spawn_background_index(app_state.apps.clone(), Some(app.handle().clone()));

            // Track recent clipboard text snippets in memory (up to 25 items).
            app_state.clipboard.start_watcher(app.handle().clone());

            // Sync autostart state between OS registry and config.json.
            let autostart_enabled = app.autolaunch().is_enabled().unwrap_or(false);
            if let Ok(mut guard) = app_state.settings.write() {
                guard.launch_at_startup = autostart_enabled;
            }

            // System tray menu
            let toggle_item =
                MenuItem::with_id(app, "toggle", "Toggle Cenrust", true, None::<&str>)?;
            let clipboard_item =
                MenuItem::with_id(app, "clipboard", "Clipboard History", true, None::<&str>)?;
            let settings_item =
                MenuItem::with_id(app, "settings", "Settings...", true, None::<&str>)?;
            let autostart_item = CheckMenuItem::with_id(
                app,
                "autostart",
                "Launch at Windows Startup",
                true,
                autostart_enabled,
                None::<&str>,
            )?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(
                app,
                &[
                    &toggle_item,
                    &clipboard_item,
                    &settings_item,
                    &autostart_item,
                    &sep,
                    &quit_item,
                ],
            )?;

            if let Ok(mut guard) = app_state.tray_autostart.0.write() {
                *guard = Some(autostart_item.clone());
            }

            let autostart_item_handle = autostart_item.clone();
            let tray_settings_state = app_state.settings.clone();

            let mut tray_builder = TrayIconBuilder::with_id("cenrust-tray")
                .menu(&menu)
                .tooltip("Cenrust")
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| match event.id().as_ref() {
                    "toggle" => toggle_launcher(app),
                    "clipboard" => show_launcher(app, "cenrust://open-clipboard"),
                    "settings" => open_settings_window(app),
                    "autostart" => {
                        let autolaunch = app.autolaunch();
                        let currently_enabled = autolaunch.is_enabled().unwrap_or(false);
                        let res = if currently_enabled {
                            autolaunch.disable()
                        } else {
                            autolaunch.enable()
                        };
                        if res.is_ok() {
                            let new_val = !currently_enabled;
                            let _ = autostart_item_handle.set_checked(new_val);
                            if let Ok(mut guard) = tray_settings_state.write() {
                                guard.launch_at_startup = new_val;
                                let _ = save_settings_to_disk(&guard);
                                let _ = app.emit("cenrust://settings-changed", guard.clone());
                            }
                        } else if let Err(err) = res {
                            eprintln!("Warning: Failed to toggle autostart: {err}");
                        }
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        toggle_launcher(tray.app_handle());
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }

            tray_builder.build(app)?;

            // Register configured global shortcuts (falling back to defaults if invalid).
            let toggle_sc = parse_shortcut(&initial_settings.toggle_hotkey, "Toggle hotkey")
                .or_else(|_| parse_shortcut(DEFAULT_TOGGLE_HOTKEY, "Toggle hotkey"))
                .ok();
            let clip_sc = parse_shortcut(&initial_settings.clipboard_hotkey, "Clipboard hotkey")
                .or_else(|_| parse_shortcut(DEFAULT_CLIPBOARD_HOTKEY, "Clipboard hotkey"))
                .ok();

            let mut active = ActiveShortcuts::default();
            if let Some(sc) = toggle_sc {
                if app.global_shortcut().register(sc).is_ok() {
                    active.toggle = Some(sc);
                } else {
                    eprintln!(
                        "Warning: Failed to register toggle hotkey '{}'",
                        initial_settings.toggle_hotkey
                    );
                }
            }
            if let Some(sc) = clip_sc {
                if app.global_shortcut().register(sc).is_ok() {
                    active.clipboard = Some(sc);
                } else {
                    eprintln!(
                        "Warning: Failed to register clipboard hotkey '{}'",
                        initial_settings.clipboard_hotkey
                    );
                }
            }

            if let Ok(mut guard) = app_state.active_shortcuts.write() {
                *guard = active;
            }

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
