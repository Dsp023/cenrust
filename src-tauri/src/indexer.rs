use crate::clipboard_history::ClipboardHistory;
use crate::icons::{get_or_extract_icon, ComGuard};
use crate::settings::{ActiveShortcuts, CenrustSettings, TrayAutostartItem};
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
    pub settings: Arc<RwLock<CenrustSettings>>,
    pub active_shortcuts: Arc<RwLock<ActiveShortcuts>>,
    pub tray_autostart: TrayAutostartItem,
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

const KNOWN_EXE_DISPLAY_NAMES: &[(&str, &str)] = &[
    ("chrome.exe", "Google Chrome"),
    ("msedge.exe", "Microsoft Edge"),
    ("firefox.exe", "Firefox"),
    ("brave.exe", "Brave"),
    ("opera.exe", "Opera"),
    ("vivaldi.exe", "Vivaldi"),
    ("code.exe", "Visual Studio Code"),
    ("code - insiders.exe", "Visual Studio Code - Insiders"),
    ("devenv.exe", "Visual Studio"),
    ("notepad++.exe", "Notepad++"),
    ("sublime_text.exe", "Sublime Text"),
    ("wt.exe", "Windows Terminal"),
    ("vlc.exe", "VLC media player"),
    ("spotify.exe", "Spotify"),
    ("discord.exe", "Discord"),
    ("slack.exe", "Slack"),
    ("obsidian.exe", "Obsidian"),
    ("winrar.exe", "WinRAR"),
    ("7zfm.exe", "7-Zip File Manager"),
    ("steam.exe", "Steam"),
    ("gimp-2.10.exe", "GIMP"),
    ("inkscape.exe", "Inkscape"),
    ("blender.exe", "Blender"),
    ("obs64.exe", "OBS Studio"),
    ("postman.exe", "Postman"),
    ("git-bash.exe", "Git Bash"),
];

const IGNORED_APP_PATH_EXES: &[&str] = &[
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "explorer.exe",
    "iexplore.exe",
    "wmplayer.exe",
    "wordpad.exe",
    "write.exe",
    "wab.exe",
    "wabmig.exe",
    "dialer.exe",
    "mstsc.exe",
    "table30.exe",
    "cmmgr32.exe",
    "pbrush.exe",
];

fn expand_env_vars(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after_start = &rest[start + 1..];
        if let Some(end) = after_start.find('%') {
            let var_name = &after_start[..end];
            if let Ok(val) = std::env::var(var_name) {
                out.push_str(&val);
            } else {
                out.push('%');
                out.push_str(var_name);
                out.push('%');
            }
            rest = &after_start[end + 1..];
        } else {
            out.push_str(&rest[start..]);
            rest = "";
        }
    }
    out.push_str(rest);
    out
}

fn friendly_exe_name(exe_key: &str, exe_path: &Path) -> String {
    let lower_key = exe_key.to_lowercase();
    if let Some((_, display)) = KNOWN_EXE_DISPLAY_NAMES
        .iter()
        .find(|(key, _)| *key == lower_key)
    {
        return (*display).to_string();
    }

    let stem = exe_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(exe_key);
    let cleaned = clean_display_name(stem)
        .replace(['_', '-'], " ");

    // Title-case all-lowercase executable stems so they read naturally.
    if !cleaned.is_empty() && cleaned.chars().all(|c| !c.is_ascii_uppercase()) {
        cleaned
            .split_whitespace()
            .map(|word| {
                let mut chars = word.chars();
                match chars.next() {
                    Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        cleaned
    }
}

#[cfg(windows)]
fn scan_registry_app_paths(entries: &mut Vec<AppEntry>, seen_names: &mut HashSet<String>) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER,
        HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY, REG_EXPAND_SZ, REG_SZ, REG_VALUE_TYPE,
    };

    struct RegKeyGuard(HKEY);

    impl Drop for RegKeyGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }

    fn wide_null(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    let subkey_path = wide_null(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths");

    for root in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        let mut hkey = HKEY::default();
        let status = unsafe {
            RegOpenKeyExW(
                root,
                PCWSTR(subkey_path.as_ptr()),
                0,
                KEY_READ | KEY_WOW64_64KEY,
                &mut hkey,
            )
        };
        if status != ERROR_SUCCESS {
            continue;
        }
        let key_guard = RegKeyGuard(hkey);

        let mut index = 0u32;
        loop {
            let mut name_buf = [0u16; 256];
            let mut name_len = name_buf.len() as u32;
            let enum_status = unsafe {
                RegEnumKeyExW(
                    key_guard.0,
                    index,
                    PWSTR(name_buf.as_mut_ptr()),
                    &mut name_len,
                    None,
                    PWSTR::null(),
                    None,
                    None,
                )
            };
            index += 1;

            if enum_status != ERROR_SUCCESS {
                break;
            }

            let exe_key = String::from_utf16_lossy(&name_buf[..name_len as usize]);
            let exe_key_lower = exe_key.to_lowercase();
            if IGNORED_APP_PATH_EXES.iter().any(|ignored| *ignored == exe_key_lower) {
                continue;
            }

            let app_subkey_w = wide_null(&exe_key);
            let mut app_hkey = HKEY::default();
            let open_status = unsafe {
                RegOpenKeyExW(
                    key_guard.0,
                    PCWSTR(app_subkey_w.as_ptr()),
                    0,
                    KEY_READ | KEY_WOW64_64KEY,
                    &mut app_hkey,
                )
            };
            if open_status != ERROR_SUCCESS {
                continue;
            }
            let app_key_guard = RegKeyGuard(app_hkey);

            let mut val_type = REG_VALUE_TYPE::default();
            let mut data_len = 0u32;
            let size_status = unsafe {
                RegQueryValueExW(
                    app_key_guard.0,
                    PCWSTR::null(),
                    None,
                    Some(&mut val_type),
                    None,
                    Some(&mut data_len),
                )
            };
            if size_status != ERROR_SUCCESS
                || data_len == 0
                || (val_type != REG_SZ && val_type != REG_EXPAND_SZ)
            {
                continue;
            }

            let mut data_buf = vec![0u8; data_len as usize];
            let read_status = unsafe {
                RegQueryValueExW(
                    app_key_guard.0,
                    PCWSTR::null(),
                    None,
                    Some(&mut val_type),
                    Some(data_buf.as_mut_ptr()),
                    Some(&mut data_len),
                )
            };
            if read_status != ERROR_SUCCESS {
                continue;
            }

            let u16_slice: Vec<u16> = data_buf
                .chunks_exact(2)
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .collect();
            let raw_path = String::from_utf16_lossy(&u16_slice)
                .trim_end_matches('\0')
                .trim()
                .trim_matches('"')
                .to_string();

            if raw_path.is_empty() {
                continue;
            }

            let expanded = expand_env_vars(&raw_path);
            let exe_path = PathBuf::from(&expanded);
            if !exe_path.is_file() {
                continue;
            }

            let name = friendly_exe_name(&exe_key, &exe_path);
            if should_exclude(&name) {
                continue;
            }

            let dedup_key = name.to_lowercase();
            if !seen_names.insert(dedup_key) {
                continue;
            }

            let launch_target = exe_path.to_string_lossy().to_string();
            let entry_type = classify_entry_type(&name);

            entries.push(AppEntry {
                id: make_id("reg", &launch_target),
                name,
                subtitle: "Desktop App".to_string(),
                launch_target,
                entry_type,
                icon_base64: None,
            });
        }
    }
}

#[cfg(not(windows))]
fn scan_registry_app_paths(_entries: &mut Vec<AppEntry>, _seen_names: &mut HashSet<String>) {}

/// Scans Start Menu `.lnk` shortcuts, Windows Registry `App Paths`, and UWP/Store apps,
/// deduplicates, filters, and orders them with common Windows apps first, then alphabetically.
pub fn scan_installed_apps() -> Vec<AppEntry> {
    let mut entries = Vec::new();
    let mut seen_names = HashSet::new();

    scan_start_menu_shortcuts(&mut entries, &mut seen_names);
    scan_registry_app_paths(&mut entries, &mut seen_names);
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
