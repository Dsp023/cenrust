use crate::bangs::{
    BangsConfig, match_aliases, match_bang, match_scripts, match_snippets, url_encode,
};
use crate::clipboard_history::ClipboardHistory;
use crate::dev_utils::match_dev_utilities;
use crate::emoji::{search_emojis, strip_emoji_prefix};
use crate::files::search_files_sync;
use crate::indexer::AppEntry;
use crate::port_killer::search_listening_ports;
use crate::settings::{CenrustSettings, FileManager};
use crate::storage::match_storage_command;
use crate::system_actions::BUILTIN_ACTIONS;
use crate::timers::match_timer_command;
use crate::uninstaller::match_uninstall_command;
use crate::usage::UsageTracker;
use crate::weather::match_weather_command;
use crate::window_switcher::{list_open_windows, match_snap_commands};
use fuzzy_matcher::FuzzyMatcher;
use fuzzy_matcher::skim::SkimMatcherV2;
use std::collections::HashSet;
use std::path::Path;

fn is_word_boundary_prefix(text_lower: &str, query_lower: &str) -> bool {
    text_lower
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| !word.is_empty() && word.starts_with(query_lower))
}

fn acronym_match_bonus(name_lower: &str, query_lower: &str) -> i64 {
    if query_lower.len() < 2
        || query_lower.len() > 6
        || !query_lower.chars().all(|c| c.is_ascii_alphanumeric())
    {
        return 0;
    }
    let initials: String = name_lower
        .split(|c: char| !c.is_alphanumeric())
        .filter_map(|w| w.chars().next())
        .collect();
    if initials == query_lower {
        900
    } else if initials.len() >= query_lower.len() && initials.starts_with(query_lower) {
        500
    } else {
        0
    }
}

/// Exact shorthand aliases expected in Windows launchers (e.g. `cmd` -> Command Prompt).
fn builtin_alias_bonus(name_lower: &str, query_lower: &str) -> i64 {
    let aliases: &[(&str, &[&str])] = &[
        ("command prompt", &["cmd", "prompt", "dos"]),
        ("windows terminal", &["wt", "term", "terminal"]),
        ("terminal", &["wt", "term"]),
        ("windows powershell", &["ps", "ps1", "powershell", "pwsh"]),
        ("powershell", &["ps", "pwsh"]),
        ("visual studio code", &["code", "vsc", "vscode"]),
        (
            "file explorer",
            &["explorer", "exp", "files", "my computer"],
        ),
        ("task manager", &["taskmgr", "tm", "task"]),
        ("control panel", &["control", "cp", "cpl"]),
        ("registry editor", &["regedit", "reg"]),
        ("device manager", &["devmgmt", "dev", "device"]),
        ("services", &["services", "msc"]),
        ("remote desktop connection", &["mstsc", "rdp"]),
        ("snipping tool", &["snip", "screenshot", "snipping"]),
        ("calculator", &["calc"]),
        ("notepad", &["np", "notepad"]),
        ("paint", &["mspaint", "paint"]),
        ("wordpad", &["wordpad", "write"]),
        ("microsoft edge", &["edge", "msedge"]),
        ("google chrome", &["chrome"]),
        ("mozilla firefox", &["firefox", "ff"]),
        ("firefox", &["ff"]),
        ("disk cleanup", &["cleanmgr", "cleanup"]),
        ("about windows", &["winver"]),
        ("windows security", &["defender", "security", "av"]),
        ("settings", &["settings", "ms-settings"]),
        ("windows subsystem for linux", &["wsl", "bash"]),
        ("wsl", &["bash"]),
    ];

    for (target, keys) in aliases {
        if name_lower == *target {
            if keys.contains(&query_lower) {
                return 2500;
            }
            if query_lower.len() >= 2 && keys.iter().any(|k| k.starts_with(query_lower)) {
                return 700;
            }
        }
    }
    0
}

fn exe_stem_bonus(launch_target: &str, query_lower: &str) -> i64 {
    let trimmed = launch_target.trim().trim_matches('"');
    if trimmed.is_empty() || trimmed.starts_with("http") || trimmed.starts_with("shell:") {
        return 0;
    }
    let ext = Path::new(trimmed)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase());
    if !matches!(ext.as_deref(), Some("exe" | "lnk" | "msc" | "bat" | "cmd")) {
        return 0;
    }
    let Some(stem) = Path::new(trimmed)
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.to_lowercase())
    else {
        return 0;
    };
    if stem == query_lower {
        2600
    } else if query_lower.len() >= 2 && stem.starts_with(query_lower) {
        950
    } else {
        0
    }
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
    launch_target: &str,
    query: &str,
    query_lower: &str,
) -> Option<i64> {
    let name_lower = name.to_lowercase();
    let alias_bonus = builtin_alias_bonus(&name_lower, query_lower);
    let stem_bonus = exe_stem_bonus(launch_target, query_lower);
    let acr_bonus = acronym_match_bonus(&name_lower, query_lower);

    if name_lower == query_lower {
        return Some(3000 + alias_bonus.max(stem_bonus) / 4);
    }

    if alias_bonus >= 2500 || stem_bonus >= 2600 {
        return Some(alias_bonus.max(stem_bonus) + acr_bonus / 4 - (name.len() as i64).min(40));
    }

    if let Some(fuzzy_name) = matcher.fuzzy_match(name, query) {
        let is_prefix = name_lower.starts_with(query_lower);
        let is_word_prefix = is_word_boundary_prefix(&name_lower, query_lower);
        let is_substring = name_lower.contains(query_lower);

        let structural_bonus = if is_prefix {
            1600
        } else if is_word_prefix {
            1100
        } else if alias_bonus > 0 || stem_bonus > 0 || acr_bonus > 0 {
            alias_bonus.max(stem_bonus).max(acr_bonus)
        } else if is_substring {
            300
        } else {
            // Suppress noisy scattered multi-word fuzzy matches (e.g. "VLC media player" for "cmd").
            if query_lower.len() <= 4 || fuzzy_name < 55 {
                return None;
            }
            0
        };

        let score = fuzzy_name + structural_bonus - (name.len() as i64).min(40);
        return Some(score);
    }

    if alias_bonus > 0 || stem_bonus > 0 || acr_bonus > 0 {
        return Some(alias_bonus.max(stem_bonus).max(acr_bonus) - (name.len() as i64).min(40));
    }

    // Only allow subtitle fallback for explicit longer contiguous matches (never noisy fuzzy hits like "cmd" -> "Cenrust Settings").
    if query_lower.len() >= 4 && subtitle.to_lowercase().contains(query_lower) {
        let sub_score = matcher.fuzzy_match(subtitle, query).unwrap_or(20);
        return Some((sub_score / 4).clamp(1, 60) - 200);
    }

    None
}

fn score_builtin_action(
    matcher: &SkimMatcherV2,
    name: &str,
    subtitle: &str,
    launch_target: &str,
    keywords: &[&str],
    query: &str,
    query_lower: &str,
) -> Option<i64> {
    let mut best = score_text_match(matcher, name, subtitle, launch_target, query, query_lower);

    for kw in keywords {
        if *kw == query_lower {
            best = Some(best.map_or(1400, |s| s.max(1400)));
        } else if query_lower.len() >= 2 && kw.starts_with(query_lower) {
            best = Some(best.map_or(650, |s| s.max(650)));
        } else if query_lower.len() >= 3 && kw.contains(query_lower) {
            best = Some(best.map_or(200, |s| s.max(200)));
        }
    }

    best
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

fn make_explorer_file_search_entry(query: &str) -> AppEntry {
    let encoded = crate::bangs::url_encode(query);
    AppEntry {
        id: format!("file_search:{encoded}"),
        name: format!("Search files for '{query}'"),
        subtitle: "Open in File Explorer search".to_string(),
        launch_target: format!("search-ms:query={encoded}"),
        entry_type: "file_search".to_string(),
        icon_png: None,
    }
}

fn make_web_search_entry(query: &str) -> AppEntry {
    let encoded = url_encode(query);
    AppEntry {
        id: format!("web:{encoded}"),
        name: format!("Search Google for '{query}'"),
        subtitle: "Open in default browser".to_string(),
        launch_target: format!("https://www.google.com/search?q={encoded}"),
        entry_type: "web".to_string(),
        icon_png: None,
    }
}

pub fn strip_file_prefix(trimmed: &str) -> Option<&str> {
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

pub fn strip_clipboard_prefix(trimmed: &str) -> Option<&str> {
    let lower = trimmed.to_lowercase();
    if lower == "cb" {
        return Some("");
    }
    if lower.starts_with("cb ") {
        return Some(trimmed[3..].trim());
    }
    None
}

fn strip_window_prefix(trimmed: &str) -> Option<&str> {
    let lower = trimmed.to_lowercase();
    if lower == "w" {
        return Some("");
    }
    if lower.starts_with("w ") {
        return Some(trimmed[2..].trim());
    }
    None
}

fn strip_port_prefix(trimmed: &str) -> Option<&str> {
    let lower = trimmed.to_lowercase();
    if lower == "port" || lower == "kill" {
        return Some("");
    }
    if lower.starts_with("port ") {
        return Some(trimmed[5..].trim());
    }
    if lower.starts_with("kill ") {
        return Some(trimmed[5..].trim());
    }
    None
}

pub fn search_items(
    query: &str,
    apps: &[std::sync::Arc<AppEntry>],
    usage: &UsageTracker,
    clipboard: &ClipboardHistory,
    cfg: &CenrustSettings,
    bangs: &BangsConfig,
    matcher: &SkimMatcherV2,
) -> Vec<std::sync::Arc<AppEntry>> {
    use std::sync::Arc;

    let trimmed = query.trim();
    let max_results = cfg.max_results.clamp(3, 15);

    // Custom bangs (!gh, !yt, !g, !crates, or user-defined in config.toml)
    if let Some(entry) = match_bang(trimmed, bangs) {
        return vec![Arc::new(entry)];
    }

    // Built-in dev/utility generators (uuid, now/ts, b64 <text>, hex/color)
    if let Some(dev_entries) = match_dev_utilities(trimmed) {
        return dev_entries.into_iter().map(Arc::new).collect();
    }

    // Window Snapping (`snap left/right/top/bottom/center/max`)
    if let Some(snap_entries) = match_snap_commands(trimmed) {
        return snap_entries.into_iter().map(Arc::new).collect();
    }

    // Background Timers (`timer 5m tea`)
    if let Some(timer_entries) = match_timer_command(trimmed) {
        return timer_entries.into_iter().map(Arc::new).collect();
    }

    // Emoji Picker (`emoji [query]` or `:<query>`)
    if let Some(emoji_query) = strip_emoji_prefix(trimmed) {
        return search_emojis(emoji_query, 24, matcher)
            .into_iter()
            .map(Arc::new)
            .collect();
    }

    // Storage Explorer (`storage` / `storage <path>`)
    if let Some(storage_entries) = match_storage_command(trimmed) {
        return storage_entries.into_iter().map(Arc::new).collect();
    }

    // Windows Uninstaller (`uninstall` / `uninstall <app>`)
    if let Some(uninstall_entries) = match_uninstall_command(trimmed, max_results) {
        return uninstall_entries.into_iter().map(Arc::new).collect();
    }

    // Weather Forecast (`weather <city>`)
    if let Some(weather_entries) = match_weather_command(trimmed) {
        return weather_entries.into_iter().map(Arc::new).collect();
    }

    // Custom Script Extensions (`[scripts.<name>]` in config.toml)
    let script_entries = match_scripts(&trimmed.to_lowercase(), bangs);
    if !script_entries.is_empty() && bangs.scripts.contains_key(&trimmed.to_lowercase()) {
        return script_entries.into_iter().map(Arc::new).collect();
    }

    // Open Window Switcher (`w` / `w <query>`)
    if let Some(win_query) = strip_window_prefix(trimmed) {
        return list_open_windows(win_query, max_results)
            .into_iter()
            .map(Arc::new)
            .collect();
    }

    // Dev Port Killer (`port <n>` / `kill <n>`)
    if let Some(port_query) = strip_port_prefix(trimmed) {
        return search_listening_ports(port_query, max_results)
            .into_iter()
            .map(Arc::new)
            .collect();
    }

    // Shell runner (`> <command>`)
    if let Some(rest) = trimmed.strip_prefix('>') {
        let command = rest.trim();
        if command.is_empty() {
            return vec![Arc::new(AppEntry {
                id: "command:placeholder".to_string(),
                name: "Run in Windows Terminal / PowerShell...".to_string(),
                subtitle: "Type a shell command after '>'".to_string(),
                launch_target: String::new(),
                entry_type: "command".to_string(),
                icon_png: None,
            })];
        }
        return vec![Arc::new(AppEntry {
            id: format!("command:{command}"),
            name: format!("Run in Windows Terminal / PowerShell: {command}"),
            subtitle: "Press Enter to execute command".to_string(),
            launch_target: command.to_string(),
            entry_type: "command".to_string(),
            icon_png: None,
        })];
    }

    // Web search (`? <query>`)
    if let Some(rest) = trimmed.strip_prefix('?') {
        let web_query = rest.trim();
        if web_query.is_empty() {
            return vec![Arc::new(AppEntry {
                id: "web:placeholder".to_string(),
                name: "Search Google...".to_string(),
                subtitle: "Type your search query after '?'".to_string(),
                launch_target: String::new(),
                entry_type: "web".to_string(),
                icon_png: None,
            })];
        }
        return vec![Arc::new(make_web_search_entry(web_query))];
    }

    // Clipboard history (`cb` / `cb <filter>`)
    if let Some(filter) = strip_clipboard_prefix(trimmed) {
        return clipboard
            .search(filter, max_results)
            .into_iter()
            .map(Arc::new)
            .collect();
    }

    // Quick file search (`f <query>` / `file <query>`)
    if let Some(file_query) = strip_file_prefix(trimmed) {
        return search_files_sync(
            file_query,
            &cfg.extra_search_dirs,
            &cfg.excluded_dirs,
            max_results,
        )
        .into_iter()
        .map(Arc::new)
        .collect();
    }

    if trimmed.is_empty() {
        return Vec::new();
    }

    let query_lower = trimmed.to_lowercase();
    let mut fixed_top: Vec<Arc<AppEntry>> = Vec::new();

    if let Some(formatted) = try_evaluate_math(trimmed) {
        fixed_top.push(Arc::new(AppEntry {
            id: "calculator:result".to_string(),
            name: format!("= {formatted}"),
            subtitle: "Press Enter to copy result to clipboard".to_string(),
            launch_target: formatted,
            entry_type: "calculator".to_string(),
            icon_png: None,
        }));
    }

    if query_lower == "reload" || query_lower == "reindex" {
        fixed_top.push(Arc::new(AppEntry {
            id: "action:reindex".to_string(),
            name: "Reindex Windows Applications & Reload Config".to_string(),
            subtitle: "Refresh app index, icons, and config.toml bangs/aliases".to_string(),
            launch_target: "reindex".to_string(),
            entry_type: "action".to_string(),
            icon_png: None,
        }));
    }

    // Custom quick-launch aliases and snippets from %AppData%\cenrust\config.toml
    fixed_top.extend(
        match_aliases(&query_lower, bangs)
            .into_iter()
            .take(2)
            .map(Arc::new),
    );
    fixed_top.extend(
        match_snippets(&query_lower, bangs)
            .into_iter()
            .take(2)
            .map(Arc::new),
    );

    let show_file_search = cfg.file_manager == FileManager::Explorer;
    let tail_count = 1 + usize::from(show_file_search);
    let match_slots = max_results.saturating_sub(fixed_top.len() + tail_count);
    let mut scored: Vec<(i64, Arc<AppEntry>)> = Vec::new();
    let mut seen_names: HashSet<String> = HashSet::new();

    for action in BUILTIN_ACTIONS {
        if let Some(base_score) = score_builtin_action(
            matcher,
            action.name,
            action.subtitle,
            action.launch_target,
            action.keywords,
            trimmed,
            &query_lower,
        ) {
            let entry = Arc::new(action.to_app_entry());
            let boost = usage_boost(usage.get_count(&entry.launch_target));
            seen_names.insert(entry.name.to_lowercase());
            scored.push((base_score + boost, entry));
        }
    }

    for entry in apps {
        let lower_name = entry.name.to_lowercase();
        if seen_names.contains(&lower_name) {
            continue;
        }
        if let Some(base_score) = score_text_match(
            matcher,
            &entry.name,
            &entry.subtitle,
            &entry.launch_target,
            trimmed,
            &query_lower,
        ) {
            let boost = usage_boost(usage.get_count(&entry.launch_target));
            let pinned_boost = if bangs.pinned.iter().any(|p| {
                p.eq_ignore_ascii_case(&entry.name) || p.eq_ignore_ascii_case(&entry.launch_target)
            }) {
                5000
            } else {
                0
            };
            scored.push((base_score + boost + pinned_boost, Arc::clone(entry)));
        }
    }

    scored.sort_by(|(score_a, a), (score_b, b)| {
        score_b
            .cmp(score_a)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    let mut results = fixed_top;
    results.extend(scored.into_iter().take(match_slots).map(|(_, entry)| entry));
    results.push(Arc::new(make_web_search_entry(trimmed)));
    if show_file_search {
        results.push(Arc::new(make_explorer_file_search_entry(trimmed)));
    }
    results
}

#[cfg(windows)]
pub fn launch_detached(target: &str) -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::PCWSTR;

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
pub fn launch_detached(target: &str) -> Result<(), String> {
    Err(format!("Launching '{target}' is only supported on Windows"))
}

#[cfg(windows)]
pub fn run_shell_command(command: &str) -> Result<(), String> {
    use std::process::Command;

    Command::new("wt.exe")
        .args(["powershell.exe", "-NoExit", "-Command", command])
        .spawn()
        .or_else(|_| {
            Command::new("powershell.exe")
                .args(["-NoExit", "-Command", command])
                .spawn()
        })
        .map_err(|err| format!("Failed to launch command '{command}': {err}"))?;

    Ok(())
}

#[cfg(not(windows))]
pub fn run_shell_command(command: &str) -> Result<(), String> {
    Err(format!("Running '{command}' is only supported on Windows"))
}
