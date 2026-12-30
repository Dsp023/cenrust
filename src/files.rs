use crate::indexer::AppEntry;
use crate::settings::{CenrustSettings, FileManager};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

const MAX_SCANNED_ENTRIES: usize = 10_000;

fn user_search_roots(extra_dirs: &[String]) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        let base = PathBuf::from(profile);
        for folder in ["Desktop", "Documents", "Downloads"] {
            let p = base.join(folder);
            if p.exists() {
                roots.push(p);
            }
        }
    }
    for extra in extra_dirs {
        let p = PathBuf::from(extra);
        if p.exists() && !roots.iter().any(|existing| existing == &p) {
            roots.push(p);
        }
    }
    roots
}

fn path_to_entry(path: &Path) -> Option<AppEntry> {
    let name = path.file_name()?.to_string_lossy().to_string();
    let full = path.to_string_lossy().to_string();
    let subtitle = path
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| full.clone());

    Some(AppEntry {
        id: format!("file:{}", full.to_lowercase()),
        name,
        subtitle,
        launch_target: full,
        entry_type: "file".to_string(),
        icon_png: None,
    })
}

#[cfg(windows)]
fn search_with_everything(query: &str, max_results: usize) -> Option<Vec<AppEntry>> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let output = Command::new("es.exe")
        .args(["-n", &max_results.to_string(), query])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let entries: Vec<AppEntry> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .filter_map(|line| path_to_entry(Path::new(line)))
        .take(max_results)
        .collect();

    if entries.is_empty() {
        None
    } else {
        Some(entries)
    }
}

#[cfg(not(windows))]
fn search_with_everything(_query: &str, _max_results: usize) -> Option<Vec<AppEntry>> {
    None
}

fn should_skip_dir(path: &Path, excluded_dirs: &[String]) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|name| {
            excluded_dirs
                .iter()
                .any(|skip| name.eq_ignore_ascii_case(skip))
        })
}

fn search_user_folders(
    query: &str,
    extra_dirs: &[String],
    excluded_dirs: &[String],
    max_results: usize,
) -> Vec<AppEntry> {
    let query_lower = query.to_lowercase();
    let mut matches: Vec<(i32, PathBuf)> = Vec::new();
    let mut scanned = 0usize;

    for root in user_search_roots(extra_dirs) {
        let walker = WalkDir::new(&root)
            .max_depth(5)
            .follow_links(false)
            .into_iter()
            .filter_entry(|entry| {
                if entry.depth() > 0
                    && entry.file_type().is_dir()
                    && should_skip_dir(entry.path(), excluded_dirs)
                {
                    return false;
                }
                true
            });

        for item in walker.filter_map(Result::ok) {
            if item.depth() == 0 {
                continue;
            }
            scanned += 1;
            if scanned > MAX_SCANNED_ENTRIES {
                break;
            }

            let Some(file_name) = item.path().file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let name_lower = file_name.to_lowercase();

            if !name_lower.contains(&query_lower) {
                continue;
            }

            let mut score = if name_lower == query_lower {
                1000
            } else if name_lower.starts_with(&query_lower) {
                500
            } else {
                200
            };

            if item.file_type().is_file() {
                score += 20;
            }
            score -= (file_name.len() as i32).min(60);
            score -= (item.depth() as i32) * 5;

            matches.push((score, item.into_path()));
        }

        if scanned > MAX_SCANNED_ENTRIES {
            break;
        }
    }

    matches.sort_by(|(sa, pa), (sb, pb)| {
        sb.cmp(sa)
            .then_with(|| pa.to_string_lossy().cmp(&pb.to_string_lossy()))
    });

    matches
        .into_iter()
        .filter_map(|(_, path)| path_to_entry(&path))
        .take(max_results)
        .collect()
}

pub fn search_files_sync(
    query: &str,
    extra_dirs: &[String],
    excluded_dirs: &[String],
    max_results: usize,
) -> Vec<AppEntry> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return vec![AppEntry {
            id: "file:placeholder".to_string(),
            name: "Search files in Desktop, Documents & Downloads...".to_string(),
            subtitle: "Type a filename after 'f ' (uses Everything es.exe if installed)"
                .to_string(),
            launch_target: String::new(),
            entry_type: "file".to_string(),
            icon_png: None,
        }];
    }

    if let Some(es_results) = search_with_everything(trimmed, max_results) {
        return es_results;
    }

    search_user_folders(trimmed, extra_dirs, excluded_dirs, max_results)
}

pub fn resolve_rustyfiles_exe(
    saved_path: Option<&str>,
    apps: &[std::sync::Arc<AppEntry>],
) -> Option<PathBuf> {
    if let Some(raw) = saved_path {
        let trimmed = raw.trim().trim_matches('"');
        if !trimmed.is_empty() {
            let path = PathBuf::from(trimmed);
            if path.is_file() {
                return Some(path);
            }
        }
    }

    for entry in apps {
        if entry.name.eq_ignore_ascii_case("rustyfiles") {
            let target = entry.launch_target.trim().trim_matches('"');
            if target.to_lowercase().ends_with(".exe") {
                let path = PathBuf::from(target);
                if path.is_file() {
                    return Some(path);
                }
            }
        }
    }

    None
}

#[cfg(windows)]
fn open_in_explorer(target: &str, select_file: bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let mut cmd = Command::new("explorer.exe");
    if select_file {
        cmd.arg(format!("/select,{target}"));
    } else {
        cmd.arg(target);
    }
    cmd.creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|err| format!("Failed to open '{target}' in File Explorer: {err}"))?;

    Ok(())
}

#[cfg(not(windows))]
fn open_in_explorer(target: &str, _select_file: bool) -> Result<(), String> {
    Err(format!("Opening '{target}' is only supported on Windows"))
}

/// Opens a folder or reveals a file using the user's preferred file manager.
/// Returns `Ok(Some(warning))` if rustyfiles was selected but missing and we fell back to Explorer.
#[cfg(windows)]
pub fn open_in_file_manager(
    target: &str,
    select_file: bool,
    settings: &CenrustSettings,
    apps: &[std::sync::Arc<AppEntry>],
) -> Result<Option<String>, String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    if settings.file_manager == FileManager::Rustyfiles {
        if let Some(exe) = resolve_rustyfiles_exe(settings.rustyfiles_path.as_deref(), apps) {
            let mut cmd = Command::new(&exe);
            if select_file {
                // Verified from gelenmedya/rustyfiles crates/rf-app/src/lib.rs: `--select <file>`
                cmd.args(["--select", target]);
            } else {
                cmd.arg(target);
            }
            cmd.creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|err| format!("Failed to open '{target}' in rustyfiles: {err}"))?;
            return Ok(None);
        }

        open_in_explorer(target, select_file)?;
        return Ok(Some(
            "rustyfiles.exe not found — opened in File Explorer.".to_string(),
        ));
    }

    open_in_explorer(target, select_file)?;
    Ok(None)
}

#[cfg(not(windows))]
pub fn open_in_file_manager(
    target: &str,
    _select_file: bool,
    _settings: &CenrustSettings,
    _apps: &[std::sync::Arc<AppEntry>],
) -> Result<Option<String>, String> {
    Err(format!("Opening '{target}' is only supported on Windows"))
}

#[cfg(windows)]
pub fn browse_for_exe() -> Option<String> {
    use std::ffi::OsString;
    use std::mem::size_of;
    use std::os::windows::ffi::OsStringExt;
    use windows::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };
    use windows::core::{PWSTR, w};

    let mut buffer = vec![0u16; 520];
    let mut ofn = OPENFILENAMEW::default();
    ofn.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    ofn.lpstrFilter = w!("Executable files (*.exe)\0*.exe\0All files (*.*)\0*.*\0\0");
    ofn.lpstrFile = PWSTR(buffer.as_mut_ptr());
    ofn.nMaxFile = buffer.len() as u32;
    ofn.lpstrTitle = w!("Select rustyfiles.exe");
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;

    let ok = unsafe { GetOpenFileNameW(&mut ofn).as_bool() };
    if !ok {
        return None;
    }
    let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    let path = OsString::from_wide(&buffer[..len])
        .to_string_lossy()
        .to_string();
    if path.is_empty() { None } else { Some(path) }
}

#[cfg(not(windows))]
pub fn browse_for_exe() -> Option<String> {
    None
}
