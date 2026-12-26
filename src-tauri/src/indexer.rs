use crate::clipboard_history::ClipboardHistory;
use crate::icons::{get_or_extract_icon, ComGuard};
use crate::usage::UsageTracker;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use tauri::{AppHandle, Emitter};
use walkdir::WalkDir;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub subtitle: String,
    pub launch_target: String,
    pub entry_type: String,
    pub icon_base64: Option<String>,
}

#[derive(Clone, Default)]
pub struct AppState {
    pub apps: Arc<RwLock<Vec<AppEntry>>>,
    pub usage: UsageTracker,
    pub clipboard: ClipboardHistory,
}

const EXCLUDED_KEYWORDS: &[&str] = &[
    "uninstall",
    "remove",
    "help",
    "readme",
    "documentation",
];

const SYSTEM_APP_NAMES: &[&str] = &[
    "settings",
    "control panel",
    "task manager",
    "command prompt",
    "windows powershell",
    "powershell",
    "terminal",
    "windows terminal",
    "registry editor",
    "device manager",
    "event viewer",
    "disk cleanup",
    "disk management",
    "computer management",
    "services",
    "system information",
    "system configuration",
    "resource monitor",
    "performance monitor",
    "windows security",
    "windows defender",
    "run",
    "file explorer",
];

const COMMON_PRIORITY: &[&str] = &[
    "file explorer",
    "settings",
    "terminal",
    "windows terminal",
    "calculator",
    "notepad",
    "task manager",
    "command prompt",
    "visual studio code",
    "google chrome",
    "microsoft edge",
    "firefox",
];

fn should_exclude(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.is_empty() || EXCLUDED_KEYWORDS.iter().any(|kw| lower.contains(kw))
}

fn clean_display_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(stripped) = trimmed
        .strip_suffix(".lnk")
        .or_else(|| trimmed.strip_suffix(".LNK"))
        .or_else(|| trimmed.strip_suffix(".exe"))
        .or_else(|| trimmed.strip_suffix(".EXE"))
    {
        stripped.trim().to_string()
    } else {
        trimmed.to_string()
    }
}

fn classify_entry_type(name: &str) -> String {
    let lower = name.to_lowercase();
    if SYSTEM_APP_NAMES.iter().any(|sys| lower == *sys) {
        "system".to_string()
    } else {
        "app".to_string()
    }
}

fn make_id(kind: &str, target: &str) -> String {
    format!("{kind}:{}", target.to_lowercase())
}

fn start_menu_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();

    if let Some(program_data) = std::env::var_os("ProgramData") {
        roots.push(
            PathBuf::from(program_data)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        );
    }

    if let Some(app_data) = std::env::var_os("APPDATA") {
        roots.push(
            PathBuf::from(app_data)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        );
    }

    roots
}

fn folder_subtitle(root: &Path, shortcut_path: &Path) -> String {
    shortcut_path
        .parent()
        .and_then(|parent| parent.strip_prefix(root).ok())
        .map(|rel| rel.to_string_lossy().replace('\\', " / "))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Application".to_string())
}

fn scan_start_menu_shortcuts(entries: &mut Vec<AppEntry>, seen_names: &mut HashSet<String>) {
    for root in start_menu_roots() {
        if !root.exists() {
            continue;
        }

        for item in WalkDir::new(&root)
            .follow_links(false)
            .into_iter()
            .filter_map(Result::ok)
        {
            if !item.file_type().is_file() {
                continue;
            }

            let path = item.path();
            let is_lnk = path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"));

            if !is_lnk {
                continue;
            }

            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };

            let name = clean_display_name(stem);
            if should_exclude(&name) {
                continue;
            }

            let dedup_key = name.to_lowercase();
            if !seen_names.insert(dedup_key) {
                continue;
            }

            let launch_target = path.to_string_lossy().to_string();
            let subtitle = folder_subtitle(&root, path);
            let entry_type = classify_entry_type(&name);

            entries.push(AppEntry {
                id: make_id("lnk", &launch_target),
                name,
                subtitle,
                launch_target,
                entry_type,
                icon_base64: None,
            });
        }
    }
}

#[derive(Debug, Deserialize)]
struct StartAppRecord {
    #[serde(rename = "Name")]
    name: Option<String>,
    #[serde(rename = "AppID")]
    app_id: Option<String>,
}

#[cfg(windows)]
fn scan_uwp_apps(entries: &mut Vec<AppEntry>, seen_names: &mut HashSet<String>) {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let output = match Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; Get-StartApps | ConvertTo-Json -Compress",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        Ok(out) if out.status.success() => out,
        Ok(out) => {
            eprintln!(
                "Warning: Get-StartApps exited with status {}: {}",
                out.status,
                String::from_utf8_lossy(&out.stderr)
            );
            return;
        }
        Err(err) => {
            eprintln!("Warning: Failed to invoke PowerShell for Get-StartApps: {err}");
            return;
        }
    };

    let json = String::from_utf8_lossy(&output.stdout);
    let trimmed = json.trim();
    if trimmed.is_empty() {
        return;
    }

    let records: Vec<StartAppRecord> = if trimmed.starts_with('[') {
        serde_json::from_str(trimmed).unwrap_or_default()
    } else if let Ok(single) = serde_json::from_str::<StartAppRecord>(trimmed) {
        vec![single]
    } else {
        Vec::new()
    };

    for record in records {
        let (Some(raw_name), Some(app_id)) = (record.name, record.app_id) else {
            continue;
        };

        let app_id = app_id.trim();
        let name = clean_display_name(&raw_name);
        if app_id.is_empty() || should_exclude(&name) {
            continue;
        }

        // Skip URL-like entries that aren't real apps.
        let lower_id = app_id.to_lowercase();
        if lower_id.starts_with("http://") || lower_id.starts_with("https://") {
            continue;
        }

        let dedup_key = name.to_lowercase();
        if !seen_names.insert(dedup_key) {
            continue;
        }

        let launch_target = format!("shell:AppsFolder\\{app_id}");
        let entry_type = classify_entry_type(&name);
        let subtitle = if entry_type == "system" {
            "System".to_string()
        } else {
            "Microsoft Store / App".to_string()
        };

        entries.push(AppEntry {
            id: make_id("uwp", app_id),
            name,
            subtitle,
            launch_target,
            entry_type,
            icon_base64: None,
        });
    }
}

#[cfg(not(windows))]
fn scan_uwp_apps(_entries: &mut Vec<AppEntry>, _seen_names: &mut HashSet<String>) {}

fn priority_rank(name: &str) -> usize {
    let lower = name.to_lowercase();
    COMMON_PRIORITY
        .iter()
        .position(|p| *p == lower)
        .unwrap_or(COMMON_PRIORITY.len())
}

/// Scans Start Menu `.lnk` shortcuts and UWP/Store apps, deduplicates, filters,
/// and returns them ordered with common Windows apps first, then alphabetically.
pub fn scan_installed_apps() -> Vec<AppEntry> {
    let mut entries = Vec::new();
    let mut seen_names = HashSet::new();

    scan_start_menu_shortcuts(&mut entries, &mut seen_names);
    scan_uwp_apps(&mut entries, &mut seen_names);

    entries.sort_by(|a, b| {
        priority_rank(&a.name)
            .cmp(&priority_rank(&b.name))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    entries
}

/// Runs app discovery on a background thread, publishes apps immediately for fast search,
/// and then extracts/caches native Windows icons in batches without blocking the UI thread.
pub fn spawn_background_index(apps: Arc<RwLock<Vec<AppEntry>>>, app_handle: Option<AppHandle>) {
    std::thread::spawn(move || {
        let mut discovered = scan_installed_apps();

        // Publish app list right away so search works before icon extraction completes.
        if let Ok(mut guard) = apps.write() {
            *guard = discovered.clone();
        }
        if let Some(ref handle) = app_handle {
            let _ = handle.emit("cenrust://icons-updated", ());
        }

        // Initialize STA COM on this worker thread for SHGetFileInfoW / IShellItemImageFactory.
        let _com = ComGuard::init_sta();

        const FLUSH_BATCH: usize = 12;
        let mut updated_since_flush = 0usize;

        for idx in 0..discovered.len() {
            let icon = get_or_extract_icon(&discovered[idx].launch_target);
            if let Some(icon) = icon {
                discovered[idx].icon_base64 = Some(icon);
                updated_since_flush += 1;

                if updated_since_flush >= FLUSH_BATCH {
                    if let Ok(mut guard) = apps.write() {
                        *guard = discovered.clone();
                    }
                    if let Some(ref handle) = app_handle {
                        let _ = handle.emit("cenrust://icons-updated", ());
                    }
                    updated_since_flush = 0;
                }
            }
        }

        if updated_since_flush > 0 {
            if let Ok(mut guard) = apps.write() {
                *guard = discovered;
            }
            if let Some(ref handle) = app_handle {
                let _ = handle.emit("cenrust://icons-updated", ());
            }
        }
    });
}
