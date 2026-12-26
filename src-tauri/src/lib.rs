pub mod clipboard_history;
pub mod commands;
pub mod files;
pub mod icons;
pub mod indexer;
pub mod system_actions;
pub mod usage;

use clipboard_history::ClipboardHistory;
use indexer::{spawn_background_index, AppState};
use std::sync::{Arc, RwLock};
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, Position, WebviewWindow,
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let alt_space = Shortcut::new(Some(Modifiers::ALT), Code::Space);
    let alt_v = Shortcut::new(Some(Modifiers::ALT), Code::KeyV);

    let app_state = AppState {
        apps: Arc::new(RwLock::new(Vec::new())),
        usage: UsageTracker::load(),
        clipboard: ClipboardHistory::default(),
    };

    tauri::Builder::default()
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
                    if shortcut == &alt_space {
                        toggle_launcher(app);
                    } else if shortcut == &alt_v {
                        show_launcher(app, "cenrust://open-clipboard");
                    }
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            commands::search_apps,
            commands::launch_entry,
            commands::run_system_action,
            commands::reveal_in_explorer,
            commands::copy_to_clipboard,
            commands::run_shell_command,
            commands::reindex_apps,
        ])
        .setup(move |app| {
            // Index installed Windows applications and extract native icons in the background.
            spawn_background_index(app_state.apps.clone(), Some(app.handle().clone()));

            // Track recent clipboard text snippets in memory (up to 25 items).
            app_state.clipboard.start_watcher(app.handle().clone());

            // Check current autostart state.
            let autostart_enabled = app.autolaunch().is_enabled().unwrap_or(false);

            // System tray menu
            let toggle_item =
                MenuItem::with_id(app, "toggle", "Toggle Cenrust (Alt+Space)", true, None::<&str>)?;
            let clipboard_item =
                MenuItem::with_id(app, "clipboard", "Clipboard History (Alt+V)", true, None::<&str>)?;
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
                &[&toggle_item, &clipboard_item, &autostart_item, &sep, &quit_item],
            )?;

            let autostart_item_handle = autostart_item.clone();

            let mut tray_builder = TrayIconBuilder::with_id("cenrust-tray")
                .menu(&menu)
                .tooltip("Cenrust")
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| match event.id().as_ref() {
                    "toggle" => toggle_launcher(app),
                    "clipboard" => show_launcher(app, "cenrust://open-clipboard"),
                    "autostart" => {
                        let autolaunch = app.autolaunch();
                        let currently_enabled = autolaunch.is_enabled().unwrap_or(false);
                        let res = if currently_enabled {
                            autolaunch.disable()
                        } else {
                            autolaunch.enable()
                        };
                        if res.is_ok() {
                            let _ = autostart_item_handle.set_checked(!currently_enabled);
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

            // Register global Alt+Space and Alt+V shortcuts.
            if let Err(err) = app.global_shortcut().register(alt_space) {
                eprintln!("Warning: Failed to register global shortcut Alt+Space: {err}");
            }
            if let Err(err) = app.global_shortcut().register(alt_v) {
                eprintln!("Warning: Failed to register global shortcut Alt+V: {err}");
            }

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
