use crate::indexer::{spawn_background_index, AppEntry, AppState};
use fuzzy_matcher::skim::SkimMatcherV2;
use fuzzy_matcher::FuzzyMatcher;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_clipboard_manager::ClipboardExt;

const MAX_RESULTS: usize = 8;

fn is_word_boundary_prefix(text_lower: &str, query_lower: &str) -> bool {
    text_lower
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| !word.is_empty() && word.starts_with(query_lower))
}

fn score_entry(matcher: &SkimMatcherV2, entry: &AppEntry, query: &str, query_lower: &str) -> Option<i64> {
    let name_lower = entry.name.to_lowercase();

    let mut best_score = matcher.fuzzy_match(&entry.name, query);

    if let Some(sub_score) = matcher.fuzzy_match(&entry.subtitle, query) {
        let weighted = sub_score / 2;
        best_score = Some(best_score.map_or(weighted, |s| s.max(weighted)));
    }

    let mut score = best_score?;

    if name_lower == query_lower {
        score += 1000;
    } else if name_lower.starts_with(query_lower) {
        score += 400;
    } else if is_word_boundary_prefix(&name_lower, query_lower) {
        score += 200;
    }

    score -= (entry.name.len() as i64).min(60);

    Some(score)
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

#[tauri::command]
pub fn search_apps(query: String, state: State<'_, AppState>) -> Vec<AppEntry> {
    let trimmed = query.trim();

    // `> <command>` prefix: run in Windows Terminal / PowerShell.
    if let Some(rest) = trimmed.strip_prefix('>') {
        let command = rest.trim();
        if command.is_empty() {
            return vec![AppEntry {
                id: "command:placeholder".to_string(),
                name: "Run in Windows Terminal / PowerShell...".to_string(),
                subtitle: "Type a shell command after '>'".to_string(),
                launch_target: String::new(),
                entry_type: "command".to_string(),
                icon_base64: None,
            }];
        }
        return vec![AppEntry {
            id: format!("command:{command}"),
            name: format!("Run in Windows Terminal / PowerShell: {command}"),
            subtitle: "Press Enter to execute command".to_string(),
            launch_target: command.to_string(),
            entry_type: "command".to_string(),
            icon_base64: None,
        }];
    }

    // `? <query>` prefix: direct Google web search.
    if let Some(rest) = trimmed.strip_prefix('?') {
        let web_query = rest.trim();
        if web_query.is_empty() {
            return vec![AppEntry {
                id: "web:placeholder".to_string(),
                name: "Search Google...".to_string(),
                subtitle: "Type your search query after '?'".to_string(),
                launch_target: String::new(),
                entry_type: "web".to_string(),
                icon_base64: None,
            }];
        }
        return vec![make_web_search_entry(web_query)];
    }

    let apps_guard = match state.apps.read() {
        Ok(guard) => guard,
        Err(_) => return Vec::new(),
    };

    if trimmed.is_empty() {
        return apps_guard.iter().take(MAX_RESULTS).cloned().collect();
    }

    let query_lower = trimmed.to_lowercase();
    let mut results: Vec<AppEntry> = Vec::new();

    // Instant inline calculator.
    if let Some(formatted) = try_evaluate_math(trimmed) {
        results.push(AppEntry {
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
        results.push(AppEntry {
            id: "action:reindex".to_string(),
            name: "Reindex Windows Applications".to_string(),
            subtitle: "Refresh Start Menu and Microsoft Store app cache".to_string(),
            launch_target: "reindex".to_string(),
            entry_type: "action".to_string(),
            icon_base64: None,
        });
    }

    // Reserve one slot at the bottom for the Google fallback item.
    let app_slots = MAX_RESULTS.saturating_sub(results.len() + 1);

    let matcher = SkimMatcherV2::default();
    let mut scored: Vec<(i64, &AppEntry)> = apps_guard
        .iter()
        .filter_map(|entry| {
            score_entry(&matcher, entry, trimmed, &query_lower).map(|score| (score, entry))
        })
        .collect();

    scored.sort_by(|(score_a, a), (score_b, b)| {
        score_b
            .cmp(score_a)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    results.extend(
        scored
            .into_iter()
            .take(app_slots)
            .map(|(_, entry)| entry.clone()),
    );

    results.push(make_web_search_entry(trimmed));

    results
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
pub fn launch_entry(target: String, app: AppHandle) -> Result<(), String> {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return Err("Launch target cannot be empty".to_string());
    }

    launch_detached(trimmed)?;
    hide_main_window(&app);

    Ok(())
}

#[tauri::command]
pub fn copy_to_clipboard(text: String, app: AppHandle) -> Result<(), String> {
    app.clipboard()
        .write_text(text)
        .map_err(|err| format!("Failed to copy to clipboard: {err}"))?;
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

        // Prefer Windows Terminal if available, otherwise fall back to PowerShell.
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
