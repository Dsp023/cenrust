//! Windows installed-app enumerator (`HKLM`/`HKCU\...\Uninstall`) and leftover folder finder.

use crate::indexer::AppEntry;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct InstalledApp {
    pub display_name: String,
    pub publisher: String,
    pub version: String,
    pub uninstall_string: String,
}

/// Searches `%APPDATA%` and `%LOCALAPPDATA%` for top-level folders whose names match the app.
/// Never deletes anything automatically — only surfaces candidates for user-confirmed cleanup.
pub fn find_leftover_folders(app_name: &str) -> Vec<PathBuf> {
    let needle = app_name.trim().to_lowercase();
    if needle.len() < 3 {
        return Vec::new();
    }
    let first_word = needle.split_whitespace().next().unwrap_or(&needle);
    if first_word.len() < 3 {
        return Vec::new();
    }

    let mut matches = Vec::new();
    for env_key in ["APPDATA", "LOCALAPPDATA"] {
        let Some(base) = std::env::var_os(env_key) else {
            continue;
        };
        let Ok(rd) = std::fs::read_dir(base) else {
            continue;
        };
        for entry in rd.filter_map(Result::ok) {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let dir_name = entry.file_name().to_string_lossy().to_lowercase();
            if dir_name == needle || (first_word.len() >= 4 && dir_name.contains(first_word)) {
                matches.push(path);
            }
        }
    }
    matches
}

#[cfg(windows)]
fn read_reg_string(hkey: windows::Win32::System::Registry::HKEY, name: &str) -> Option<String> {
    use crate::win_util::wide_null;
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{REG_SZ, REG_VALUE_TYPE, RegQueryValueExW};
    use windows::core::PCWSTR;

    let name_w = wide_null(name);
    let mut val_type = REG_VALUE_TYPE::default();
    let mut len = 0u32;
    let status = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(name_w.as_ptr()),
            None,
            Some(&mut val_type),
            None,
            Some(&mut len),
        )
    };
    if status != ERROR_SUCCESS || val_type != REG_SZ || len < 2 {
        return None;
    }

    let mut buf = vec![0u16; (len as usize).div_ceil(2)];
    let status2 = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(name_w.as_ptr()),
            None,
            Some(&mut val_type),
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut len),
        )
    };
    if status2 != ERROR_SUCCESS {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let s = String::from_utf16_lossy(&buf[..end]).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

#[cfg(windows)]
pub fn enumerate_installed_apps() -> Vec<InstalledApp> {
    use crate::win_util::{RegKeyGuard, wide_null};
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RegEnumKeyExW, RegOpenKeyExW,
    };
    use windows::core::{PCWSTR, PWSTR};

    let roots: &[(HKEY, &str)] = &[
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            HKEY_CURRENT_USER,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
    ];

    let mut apps = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for &(root, subkey) in roots {
        let subkey_w = wide_null(subkey);
        let mut hkey = HKEY::default();
        if unsafe { RegOpenKeyExW(root, PCWSTR(subkey_w.as_ptr()), 0, KEY_READ, &mut hkey) }
            != ERROR_SUCCESS
        {
            continue;
        }
        let parent_guard = RegKeyGuard(hkey);

        let mut idx = 0u32;
        loop {
            let mut name_buf = vec![0u16; 256];
            let mut name_len = name_buf.len() as u32;
            let status = unsafe {
                RegEnumKeyExW(
                    parent_guard.0,
                    idx,
                    PWSTR(name_buf.as_mut_ptr()),
                    &mut name_len,
                    None,
                    PWSTR::null(),
                    None,
                    None,
                )
            };
            idx += 1;
            if status != ERROR_SUCCESS {
                break;
            }
            let child_name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
            let child_w = wide_null(&child_name);
            let mut child_key = HKEY::default();
            if unsafe {
                RegOpenKeyExW(
                    parent_guard.0,
                    PCWSTR(child_w.as_ptr()),
                    0,
                    KEY_READ,
                    &mut child_key,
                )
            } != ERROR_SUCCESS
            {
                continue;
            }
            let child_guard = RegKeyGuard(child_key);

            let Some(display_name) = read_reg_string(child_guard.0, "DisplayName") else {
                continue;
            };
            let Some(uninstall_string) = read_reg_string(child_guard.0, "UninstallString") else {
                continue;
            };
            if !seen.insert(display_name.to_lowercase()) {
                continue;
            }

            let publisher = read_reg_string(child_guard.0, "Publisher").unwrap_or_default();
            let version = read_reg_string(child_guard.0, "DisplayVersion").unwrap_or_default();
            apps.push(InstalledApp {
                display_name,
                publisher,
                version,
                uninstall_string,
            });
        }
    }

    apps.sort_by(|a, b| {
        a.display_name
            .to_lowercase()
            .cmp(&b.display_name.to_lowercase())
    });
    apps
}

#[cfg(not(windows))]
pub fn enumerate_installed_apps() -> Vec<InstalledApp> {
    Vec::new()
}

pub fn match_uninstall_command(trimmed: &str, max_results: usize) -> Option<Vec<AppEntry>> {
    let lower = trimmed.to_lowercase();
    if lower != "uninstall" && !lower.starts_with("uninstall ") {
        return None;
    }

    let filter = if trimmed.len() > 9 {
        trimmed[10..].trim().to_lowercase()
    } else {
        String::new()
    };

    let entries: Vec<AppEntry> = enumerate_installed_apps()
        .into_iter()
        .filter(|app| {
            filter.is_empty()
                || app.display_name.to_lowercase().contains(&filter)
                || app.publisher.to_lowercase().contains(&filter)
        })
        .take(max_results)
        .map(|app| {
            let leftovers = find_leftover_folders(&app.display_name);
            let leftover_note = if leftovers.is_empty() {
                String::new()
            } else {
                format!(" · {} leftover folder(s)", leftovers.len())
            };
            let ver = if app.version.is_empty() {
                String::new()
            } else {
                format!(" v{}", app.version)
            };
            let pub_str = if app.publisher.is_empty() {
                "Installed app".to_string()
            } else {
                app.publisher
            };
            AppEntry {
                id: format!("uninstall:{}", app.display_name.to_lowercase()),
                name: format!("{}{ver}", app.display_name),
                subtitle: format!("{pub_str}{leftover_note} · Enter twice to uninstall"),
                launch_target: app.uninstall_string,
                entry_type: "uninstall".to_string(),
                icon_png: None,
            }
        })
        .collect();

    if entries.is_empty() {
        return Some(vec![AppEntry {
            id: "uninstall:empty".to_string(),
            name: if filter.is_empty() {
                "No uninstallable apps found".to_string()
            } else {
                format!("No installed apps matching '{filter}'")
            },
            subtitle: "Try typing 'uninstall <app name>' (Windows only)".to_string(),
            launch_target: String::new(),
            entry_type: "uninstall".to_string(),
            icon_png: None,
        }]);
    }

    Some(entries)
}

#[cfg(windows)]
pub fn run_uninstaller(uninstall_string: &str) -> Result<(), String> {
    use std::process::Command;
    Command::new("cmd.exe")
        .args(["/C", uninstall_string])
        .spawn()
        .map_err(|err| format!("Failed to start uninstaller: {err}"))?;
    Ok(())
}

#[cfg(not(windows))]
pub fn run_uninstaller(_uninstall_string: &str) -> Result<(), String> {
    Err("Uninstaller is only supported on Windows".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn match_uninstall_command_ignores_unrelated_queries() {
        assert!(match_uninstall_command("chrome", 10).is_none());
        let res = match_uninstall_command("uninstall", 10).expect("matches uninstall prefix");
        assert!(!res.is_empty());
    }

    #[test]
    fn find_leftover_folders_skips_short_names() {
        assert!(find_leftover_folders("ab").is_empty());
    }
}
