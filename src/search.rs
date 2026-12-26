use crate::bangs::{match_aliases, match_bang, url_encode, BangsConfig};
use crate::clipboard_history::ClipboardHistory;
use crate::dev_utils::match_dev_utilities;
use crate::files::search_files_sync;
use crate::indexer::AppEntry;
use crate::port_killer::search_listening_ports;
use crate::settings::CenrustSettings;
use crate::system_actions::BUILTIN_ACTIONS;
use crate::usage::UsageTracker;
use crate::window_switcher::list_open_windows;
use fuzzy_matcher::skim::SkimMatcherV2;
use fuzzy_matcher::FuzzyMatcher;
use std::collections::HashSet;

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

        score -= (name.len() as i64).min(40);
        return Some(score);
    }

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
    apps: &[AppEntry],
    usage: &UsageTracker,
    clipboard: &ClipboardHistory,
    cfg: &CenrustSettings,
    bangs: &BangsConfig,
) -> Vec<AppEntry> {
    let trimmed = query.trim();
    let max_results = cfg.max_results.clamp(3, 15);

    // Custom bangs (!gh, !yt, !g, !crates, or user-defined in config.toml)
    if let Some(entry) = match_bang(trimmed, bangs) {
        return vec![entry];
    }

    // Built-in dev/utility generators (uuid, now/ts, b64 <text>, hex/color)
    if let Some(dev_entries) = match_dev_utilities(trimmed) {
        return dev_entries;
    }

    // Open Window Switcher (`w` / `w <query>`)
    if let Some(win_query) = strip_window_prefix(trimmed) {
        return list_open_windows(win_query, max_results);
    }

    // Dev Port Killer (`port <n>` / `kill <n>`)
    if let Some(port_query) = strip_port_prefix(trimmed) {
        return search_listening_ports(port_query, max_results);
    }

    // Shell runner (`> <command>`)
    if let Some(rest) = trimmed.strip_prefix('>') {
        let command = rest.trim();
        if command.is_empty() {
            return vec![AppEntry {
                id: "command:placeholder".to_string(),
                name: "Run in Windows Terminal / PowerShell...".to_string(),
                subtitle: "Type a shell command after '>'".to_string(),
                launch_target: String::new(),
                entry_type: "command".to_string(),
                icon_png: None,
            }];
        }
        return vec![AppEntry {
            id: format!("command:{command}"),
            name: format!("Run in Windows Terminal / PowerShell: {command}"),
            subtitle: "Press Enter to execute command".to_string(),
            launch_target: command.to_string(),
            entry_type: "command".to_string(),
            icon_png: None,
        }];
    }

    // Web search (`? <query>`)
    if let Some(rest) = trimmed.strip_prefix('?') {
        let web_query = rest.trim();
        if web_query.is_empty() {
            return vec![AppEntry {
                id: "web:placeholder".to_string(),
                name: "Search Google...".to_string(),
                subtitle: "Type your search query after '?'".to_string(),
                launch_target: String::new(),
                entry_type: "web".to_string(),
                icon_png: None,
            }];
        }
        return vec![make_web_search_entry(web_query)];
    }

    // Clipboard history (`cb` / `cb <filter>`)
    if let Some(filter) = strip_clipboard_prefix(trimmed) {
        return clipboard.search(filter, max_results);
    }

    // Quick file search (`f <query>` / `file <query>`)
    if let Some(file_query) = strip_file_prefix(trimmed) {
        return search_files_sync(
            file_query,
            &cfg.extra_search_dirs,
            &cfg.excluded_dirs,
            max_results,
        );
    }

    if trimmed.is_empty() {
        let mut indexed: Vec<(u32, usize, &AppEntry)> = apps
            .iter()
            .enumerate()
            .map(|(orig_idx, entry)| (usage.get_count(&entry.launch_target), orig_idx, entry))
            .collect();

        indexed.sort_by(|(ca, ia, _), (cb, ib, _)| cb.cmp(ca).then_with(|| ia.cmp(ib)));
        return indexed
            .into_iter()
            .take(max_results)
            .map(|(_, _, entry)| entry.clone())
            .collect();
    }

    let query_lower = trimmed.to_lowercase();
    let mut fixed_top: Vec<AppEntry> = Vec::new();

    if let Some(formatted) = try_evaluate_math(trimmed) {
        fixed_top.push(AppEntry {
            id: "calculator:result".to_string(),
            name: format!("= {formatted}"),
            subtitle: "Press Enter to copy result to clipboard".to_string(),
            launch_target: formatted,
            entry_type: "calculator".to_string(),
            icon_png: None,
        });
    }

    if query_lower == "reload" || query_lower == "reindex" {
        fixed_top.push(AppEntry {
            id: "action:reindex".to_string(),
            name: "Reindex Windows Applications & Reload Config".to_string(),
            subtitle: "Refresh app index, icons, and config.toml bangs/aliases".to_string(),
            launch_target: "reindex".to_string(),
            entry_type: "action".to_string(),
            icon_png: None,
        });
    }

    // Custom quick-launch aliases from %AppData%\cenrust\config.toml
    fixed_top.extend(match_aliases(&query_lower, bangs).into_iter().take(2));

    let match_slots = max_results.saturating_sub(fixed_top.len() + 1);
    let matcher = SkimMatcherV2::default();
    let mut scored: Vec<(i64, AppEntry)> = Vec::new();
    let mut seen_names: HashSet<String> = HashSet::new();

    for action in BUILTIN_ACTIONS {
        if let Some(base_score) = score_builtin_action(
            &matcher,
            action.name,
            action.subtitle,
            action.keywords,
            trimmed,
            &query_lower,
        ) {
            let entry = action.to_app_entry();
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
        if let Some(base_score) =
            score_text_match(&matcher, &entry.name, &entry.subtitle, trimmed, &query_lower)
        {
            let boost = usage_boost(usage.get_count(&entry.launch_target));
            scored.push((base_score + boost, entry.clone()));
        }
    }

    scored.sort_by(|(score_a, a), (score_b, b)| {
        score_b
            .cmp(score_a)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    let mut results = fixed_top;
    results.extend(scored.into_iter().take(match_slots).map(|(_, entry)| entry));
    results.push(make_web_search_entry(trimmed));
    results
}

#[cfg(windows)]
pub fn launch_detached(target: &str) -> Result<(), String> {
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
