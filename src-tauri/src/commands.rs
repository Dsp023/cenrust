use crate::files::{reveal_in_explorer as reveal_path_in_explorer, search_files_sync};
use crate::icons::{clear_cached_icons, count_cached_icons};
use crate::indexer::{spawn_background_index, AppEntry, AppState};
use crate::settings::{
    config_dir, config_file_path, local_cache_dir, parse_shortcut, save_settings_to_disk,
    CenrustSettings,
};
use crate::system_actions::{execute_system_action, BUILTIN_ACTIONS};
use fuzzy_matcher::skim::SkimMatcherV2;
use fuzzy_matcher::FuzzyMatcher;
use serde::Serialize;
use std::collections::HashSet;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt as AutostartExt;
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_global_shortcut::GlobalShortcutExt;

#[derive(Debug, Clone, Serialize)]
pub struct AppInfo {
    pub version: String,
    pub config_dir: String,
    pub config_path: String,
    pub cache_dir: String,
    pub app_count: usize,
    pub icon_cache_count: usize,
}

fn is_word_boundary_prefix(text_lower: &str, query_lower: &str) -> bool {
    text_lower
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| !word.is_empty() && word.starts_with(query_lower))
}

fn usage_boost(count: u32) -> i64 {
    if count == 0 {
        0
    } else {
        ((f64::from(count)).ln_1p() * 140.0).min(400.0) as i64
    }
}

fn score_text_match(
    matcher: &SkimMatcherV2,
    name: &str,
    subtitle: &str,
    query: &str,
    query_lower: &str,
) -> Option<i64> {
    let name_lower = name.to_lowercase();

    // Strongly prioritize matches against the app's display name.
    if let Some(fuzzy_name) = matcher.fuzzy_match(name, query) {
        let mut score = fuzzy_name;

        if name_lower == query_lower {
            score += 2000;
        } else if name_lower.starts_with(query_lower) {
            score += 1200;
        } else if is_word_boundary_prefix(&name_lower, query_lower) {
            score += 750;
        } else if name_lower.contains(query_lower) {
            score += 350;
        }

        // Small tie-breaker preferring shorter, cleaner display names.
        score -= (name.len() as i64).min(40);
        return Some(score);
    }

    // Use subtitle / folder path strictly as a low-priority secondary fallback so
    // subfolder items (e.g., "Chrome Apps") never outrank real name matches ("Google Chrome").
    let sub_score = matcher.fuzzy_match(subtitle, query)?;
    Some((sub_score / 4).clamp(1, 80) - 200)
}

fn score_builtin_action(
    matcher: &SkimMatcherV2,
    name: &str,
    subtitle: &str,
    keywords: &[&str],
    query: &str,
    query_lower: &str,
) -> Option<i64> {
    let mut best = score_text_match(matcher, name, subtitle, query, query_lower);

    for kw in keywords {
        if *kw == query_lower {
            best = Some(best.map_or(650, |s| s.max(650)));
        } else if kw.starts_with(query_lower) {
            best = Some(best.map_or(320, |s| s.max(320)));
        } else if kw.contains(query_lower) {
            best = Some(best.map_or(160, |s| s.max(160)));
        }
    }

    best
}

fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn format_math_result(value: f64) -> String {
    if value == 0.0 {
        return "0".to_string();
    }

    if (value - value.round()).abs() < 1e-10 && value.abs() < 1e15 {
        return format!("{:.0}", value.round());
    }

    let formatted = format!("{value:.10}");
    formatted
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

fn try_evaluate_math(trimmed: &str) -> Option<String> {
    if trimmed.len() < 2 {
        return None;
    }

    let has_digit = trimmed.chars().any(|c| c.is_ascii_digit());
    let has_operator = trimmed
        .chars()
        .any(|c| matches!(c, '+' | '-' | '*' | '/' | '%' | '^' | '(' | ')'));
    let all_allowed = trimmed.chars().all(|c| {
        c.is_ascii_alphanumeric()
            || c.is_whitespace()
            || matches!(c, '.' | '+' | '-' | '*' | '/' | '%' | '^' | '(' | ')' | ',')
    });

    if !has_digit || !has_operator || !all_allowed {
        return None;
    }

    let value = meval::eval_str(trimmed).ok()?;
    if !value.is_finite() {
        return None;
    }

    Some(format_math_result(value))
}

fn make_web_search_entry(query: &str) -> AppEntry {
    let encoded = url_encode(query);
    AppEntry {
        id: format!("web:{encoded}"),
        name: format!("Search Google for '{query}'"),
        subtitle: "Open in default browser".to_string(),
        launch_target: format!("https://www.google.com/search?q={encoded}"),
        entry_type: "web".to_string(),
        icon_base64: None,
    }
}

fn hide_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

fn strip_file_prefix(trimmed: &str) -> Option<&str> {
    let lower = trimmed.to_lowercase();
    if lower == "f" || lower == "file" {
        return Some("");
    }
    if lower.starts_with("file ") {
        return Some(trimmed[5..].trim());
    }
    if lower.starts_with("f ") {
        return Some(trimmed[2..].trim());
    }
    None
}

fn strip_clipboard_prefix(trimmed: &str) -> Option<&str> {
    let lower = trimmed.to_lowercase();
    if lower == "cb" {
        return Some("");
    }
    if lower.starts_with("cb ") {
        return Some(trimmed[3..].trim());
    }
    None
}

fn current_settings(state: &State<'_, AppState>) -> CenrustSettings {
    state
        .settings
        .read()
        .map(|g| g.clone())
        .unwrap_or_default()
}

#[tauri::command]
pub async fn search_apps(query: String, state: State<'_, AppState>) -> Result<Vec<AppEntry>, String> {
    let trimmed = query.trim().to_string();
    let cfg = current_settings(&state);
    let max_results = cfg.max_results.clamp(3, 15);

    // `> <command>` prefix: run in Windows Terminal / PowerShell.
    if let Some(rest) = trimmed.strip_prefix('>') {
        let command = rest.trim();
        if command.is_empty() {
            return Ok(vec![AppEntry {
                id: "command:placeholder".to_string(),
                name: "Run in Windows Terminal / PowerShell...".to_string(),
                subtitle: "Type a shell command after '>'".to_string(),
                launch_target: String::new(),
                entry_type: "command".to_string(),
                icon_base64: None,
            }]);
        }
        return Ok(vec![AppEntry {
            id: format!("command:{command}"),
            name: format!("Run in Windows Terminal / PowerShell: {command}"),
            subtitle: "Press Enter to execute command".to_string(),
            launch_target: command.to_string(),
            entry_type: "command".to_string(),
            icon_base64: None,
        }]);
    }

    // `? <query>` prefix: direct Google web search.
    if let Some(rest) = trimmed.strip_prefix('?') {
        let web_query = rest.trim();
        if web_query.is_empty() {
            return Ok(vec![AppEntry {
                id: "web:placeholder".to_string(),
                name: "Search Google...".to_string(),
                subtitle: "Type your search query after '?'".to_string(),
                launch_target: String::new(),
                entry_type: "web".to_string(),
                icon_base64: None,
            }]);
        }
        return Ok(vec![make_web_search_entry(web_query)]);
    }

    // `cb` / `cb <filter>` prefix: clipboard history.
    if let Some(filter) = strip_clipboard_prefix(&trimmed) {
        return Ok(state.clipboard.search(filter, max_results));
    }

    // `f <query>` / `file <query>` prefix: quick file search (run off main thread).
    if let Some(file_query) = strip_file_prefix(&trimmed) {
        let q = file_query.to_string();
        let extra = cfg.extra_search_dirs;
        let excluded = cfg.excluded_dirs;
        return tauri::async_runtime::spawn_blocking(move || {
            search_files_sync(&q, &extra, &excluded, max_results)
        })
        .await
        .map_err(|err| format!("File search task failed: {err}"));
    }

    let apps_snapshot = state
        .apps
        .read()
        .map(|guard| guard.clone())
        .unwrap_or_default();

    if trimmed.is_empty() {
        let mut indexed: Vec<(u32, usize, AppEntry)> = apps_snapshot
            .into_iter()
            .enumerate()
            .map(|(orig_idx, entry)| {
                let count = state.usage.get_count(&entry.launch_target);
                (count, orig_idx, entry)
            })
            .collect();

        indexed.sort_by(|(ca, ia, _), (cb, ib, _)| cb.cmp(ca).then_with(|| ia.cmp(ib)));

        return Ok(indexed
            .into_iter()
            .take(max_results)
            .map(|(_, _, entry)| entry)
            .collect());
    }

    let query_lower = trimmed.to_lowercase();
    let mut fixed_top: Vec<AppEntry> = Vec::new();

    // Instant inline calculator.
    if let Some(formatted) = try_evaluate_math(&trimmed) {
        fixed_top.push(AppEntry {
            id: "calculator:result".to_string(),
            name: format!("= {formatted}"),
            subtitle: "Press Enter to copy result to clipboard".to_string(),
            launch_target: formatted,
            entry_type: "calculator".to_string(),
            icon_base64: None,
        });
    }

    // Built-in reindex action.
    if query_lower == "reload" || query_lower == "reindex" {
        fixed_top.push(AppEntry {
            id: "action:reindex".to_string(),
            name: "Reindex Windows Applications".to_string(),
            subtitle: "Refresh Start Menu and Microsoft Store app cache".to_string(),
            launch_target: "reindex".to_string(),
            entry_type: "action".to_string(),
            icon_base64: None,
        });
    }

    // Reserve one slot at the bottom for the Google fallback item.
    let match_slots = max_results.saturating_sub(fixed_top.len() + 1);

    let matcher = SkimMatcherV2::default();
    let mut scored: Vec<(i64, AppEntry)> = Vec::new();
    let mut seen_names: HashSet<String> = HashSet::new();

    // Score built-in Windows system actions & quick shortcuts first so they override duplicates with crisp SVG icons.
    for action in BUILTIN_ACTIONS {
        if let Some(base_score) = score_builtin_action(
            &matcher,
            action.name,
            action.subtitle,
            action.keywords,
            &trimmed,
            &query_lower,
        ) {
            let entry = action.to_app_entry();
            let boost = usage_boost(state.usage.get_count(&entry.launch_target));
            seen_names.insert(entry.name.to_lowercase());
            scored.push((base_score + boost, entry));
        }
    }

    // Score indexed Start Menu, App Paths & UWP applications with usage-frequency boost.
    for entry in apps_snapshot {
        let lower_name = entry.name.to_lowercase();
        if seen_names.contains(&lower_name) {
            continue;
        }
        if let Some(base_score) =
            score_text_match(&matcher, &entry.name, &entry.subtitle, &trimmed, &query_lower)
        {
            let boost = usage_boost(state.usage.get_count(&entry.launch_target));
            scored.push((base_score + boost, entry));
        }
    }

    scored.sort_by(|(score_a, a), (score_b, b)| {
        score_b
            .cmp(score_a)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    let mut results = fixed_top;
    results.extend(
        scored
            .into_iter()
            .take(match_slots)
            .map(|(_, entry)| entry),
    );
    results.push(make_web_search_entry(&trimmed));

    Ok(results)
}

#[cfg(windows)]
fn launch_detached(target: &str) -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    if target.starts_with("shell:") {
        Command::new("explorer.exe")
            .arg(target)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|err| format!("Failed to launch shell target '{target}': {err}"))?;
        return Ok(());
    }

    let operation: Vec<u16> = OsStr::new("open").encode_wide().chain(Some(0)).collect();
    let file: Vec<u16> = OsStr::new(target).encode_wide().chain(Some(0)).collect();

    let result = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(operation.as_ptr()),
            PCWSTR(file.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };

    if (result.0 as isize) <= 32 {
        return Err(format!(
            "ShellExecuteW failed for '{target}' with code {}",
            result.0 as isize
        ));
    }

    Ok(())
}

#[cfg(not(windows))]
fn launch_detached(target: &str) -> Result<(), String> {
    Err(format!("Launching '{target}' is only supported on Windows"))
}

#[tauri::command]
pub fn launch_entry(target: String, state: State<'_, AppState>, app: AppHandle) -> Result<(), String> {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return Err("Launch target cannot be empty".to_string());
    }

    launch_detached(trimmed)?;
    state.usage.record_launch(trimmed);
    hide_main_window(&app);

    Ok(())
}

#[tauri::command]
pub fn run_system_action(
    action: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<(), String> {
    let trimmed = action.trim();
    execute_system_action(trimmed)?;
    state.usage.record_launch(trimmed);
    hide_main_window(&app);
    Ok(())
}

#[tauri::command]
pub fn reveal_in_explorer(path: String, app: AppHandle) -> Result<(), String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("Path cannot be empty".to_string());
    }

    reveal_path_in_explorer(trimmed)?;
    hide_main_window(&app);
    Ok(())
}

#[tauri::command]
pub fn copy_to_clipboard(
    text: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<(), String> {
    app.clipboard()
        .write_text(text.clone())
        .map_err(|err| format!("Failed to copy to clipboard: {err}"))?;
    state.clipboard.record(text);
    hide_main_window(&app);
    Ok(())
}

#[tauri::command]
pub fn run_shell_command(command: String, app: AppHandle) -> Result<(), String> {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return Err("Command cannot be empty".to_string());
    }

    #[cfg(windows)]
    {
        use std::process::Command;

        let launched = Command::new("wt.exe")
            .args(["powershell.exe", "-NoExit", "-Command", trimmed])
            .spawn()
            .or_else(|_| {
                Command::new("powershell.exe")
                    .args(["-NoExit", "-Command", trimmed])
                    .spawn()
            });

        launched.map_err(|err| format!("Failed to launch command '{trimmed}': {err}"))?;
    }

    #[cfg(not(windows))]
    {
        return Err(format!("Running '{trimmed}' is only supported on Windows"));
    }

    hide_main_window(&app);
    Ok(())
}

#[tauri::command]
pub fn reindex_apps(state: State<'_, AppState>, app: AppHandle) {
    spawn_background_index(state.apps.clone(), Some(app));
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>, app: AppHandle) -> CenrustSettings {
    let mut cfg = current_settings(&state);
    if let Ok(enabled) = app.autolaunch().is_enabled() {
        cfg.launch_at_startup = enabled;
    }
    cfg
}

fn apply_settings(
    mut next: CenrustSettings,
    state: &State<'_, AppState>,
    app: &AppHandle,
) -> Result<CenrustSettings, String> {
    next.sanitize();

    let new_toggle = parse_shortcut(&next.toggle_hotkey, "Toggle hotkey")?;
    let new_clipboard = parse_shortcut(&next.clipboard_hotkey, "Clipboard hotkey")?;

    if new_toggle == new_clipboard {
        return Err("Toggle hotkey and Clipboard hotkey must be different.".to_string());
    }

    // Re-register global shortcuts safely with rollback if a key is already taken.
    let (old_toggle, old_clipboard) = {
        let guard = state
            .active_shortcuts
            .read()
            .map_err(|_| "Internal shortcut state error".to_string())?;
        (guard.toggle, guard.clipboard)
    };

    let gs = app.global_shortcut();

    let toggle_changed = old_toggle != Some(new_toggle);
    let clipboard_changed = old_clipboard != Some(new_clipboard);

    if toggle_changed {
        if let Some(prev) = old_toggle {
            let _ = gs.unregister(prev);
        }
        if let Err(err) = gs.register(new_toggle) {
            if let Some(prev) = old_toggle {
                let _ = gs.register(prev);
            }
            return Err(format!(
                "Could not register Toggle hotkey '{}' — it may already be in use by another app. ({err})",
                next.toggle_hotkey
            ));
        }
    }

    if clipboard_changed {
        if let Some(prev) = old_clipboard {
            let _ = gs.unregister(prev);
        }
        if let Err(err) = gs.register(new_clipboard) {
            // Roll back both shortcuts so state stays consistent.
            if let Some(prev) = old_clipboard {
                let _ = gs.register(prev);
            }
            if toggle_changed {
                let _ = gs.unregister(new_toggle);
                if let Some(prev) = old_toggle {
                    let _ = gs.register(prev);
                }
            }
            return Err(format!(
                "Could not register Clipboard hotkey '{}' — it may already be in use by another app. ({err})",
                next.clipboard_hotkey
            ));
        }
    }

    // Sync autostart with Windows login registry.
    let autolaunch = app.autolaunch();
    let autostart_res = if next.launch_at_startup {
        autolaunch.enable()
    } else {
        autolaunch.disable()
    };
    if let Err(err) = autostart_res {
        return Err(format!("Failed to update Windows startup setting: {err}"));
    }

    // Update tray checkmark.
    if let Ok(guard) = state.tray_autostart.0.read() {
        if let Some(ref item) = *guard {
            let _ = item.set_checked(next.launch_at_startup);
        }
    }

    save_settings_to_disk(&next)?;

    if let Ok(mut guard) = state.active_shortcuts.write() {
        guard.toggle = Some(new_toggle);
        guard.clipboard = Some(new_clipboard);
    }

    if let Ok(mut guard) = state.settings.write() {
        *guard = next.clone();
    }

    let _ = app.emit("cenrust://settings-changed", next.clone());
    Ok(next)
}

#[tauri::command]
pub fn save_settings(
    new_settings: CenrustSettings,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<CenrustSettings, String> {
    apply_settings(new_settings, &state, &app)
}

#[tauri::command]
pub fn reset_settings(
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<CenrustSettings, String> {
    apply_settings(CenrustSettings::default(), &state, &app)
}

#[tauri::command]
pub fn clear_icon_cache(state: State<'_, AppState>, app: AppHandle) -> Result<usize, String> {
    let removed = clear_cached_icons()?;
    if let Ok(mut guard) = state.apps.write() {
        for entry in guard.iter_mut() {
            entry.icon_base64 = None;
        }
    }
    spawn_background_index(state.apps.clone(), Some(app));
    Ok(removed)
}

#[tauri::command]
pub fn clear_usage_stats(state: State<'_, AppState>) -> Result<(), String> {
    state.usage.clear();
    Ok(())
}

#[tauri::command]
pub fn open_settings_window(app: AppHandle) {
    crate::open_settings_window(&app);
}

#[tauri::command]
pub fn open_data_folder() -> Result<(), String> {
    let dir = config_dir().ok_or_else(|| "Could not resolve %APPDATA%\\cenrust".to_string())?;
    launch_detached(&dir.to_string_lossy())
}

#[tauri::command]
pub fn get_app_info(state: State<'_, AppState>, app: AppHandle) -> AppInfo {
    let app_count = state.apps.read().map(|g| g.len()).unwrap_or(0);
    AppInfo {
        version: app.package_info().version.to_string(),
        config_dir: config_dir()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default(),
        config_path: config_file_path()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default(),
        cache_dir: local_cache_dir()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default(),
        app_count,
        icon_cache_count: count_cached_icons(),
    }
}
