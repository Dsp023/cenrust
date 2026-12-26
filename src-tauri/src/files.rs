use crate::indexer::AppEntry;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

const MAX_FILE_RESULTS: usize = 8;
const MAX_SCANNED_ENTRIES: usize = 8_000;
const SKIP_DIRS: &[&str] = &["node_modules", ".git", "target", ".next", "dist", "build", "__pycache__"];

fn user_search_roots() -> Vec<PathBuf> {
    let Some(profile) = std::env::var_os("USERPROFILE") else {
        return Vec::new();
    };
    let base = PathBuf::from(profile);
    ["Desktop", "Documents", "Downloads"]
        .iter()
        .map(|folder| base.join(folder))
        .filter(|path| path.exists())
        .collect()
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
        icon_base64: None,
    })
}

#[cfg(windows)]
fn search_with_everything(query: &str) -> Option<Vec<AppEntry>> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let output = Command::new("es.exe")
        .args(["-n", &MAX_FILE_RESULTS.to_string(), query])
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
        .take(MAX_FILE_RESULTS)
        .collect();

    if entries.is_empty() {
        None
    } else {
        Some(entries)
    }
}

#[cfg(not(windows))]
fn search_with_everything(_query: &str) -> Option<Vec<AppEntry>> {
    None
}

fn should_skip_dir(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|name| SKIP_DIRS.iter().any(|skip| name.eq_ignore_ascii_case(skip)))
}

fn search_user_folders(query: &str) -> Vec<AppEntry> {
    let query_lower = query.to_lowercase();
    let mut matches: Vec<(i32, PathBuf)> = Vec::new();
    let mut scanned = 0usize;

    for root in user_search_roots() {
        let walker = WalkDir::new(&root)
            .max_depth(5)
            .follow_links(false)
            .into_iter()
            .filter_entry(|entry| {
                if entry.depth() > 0 && entry.file_type().is_dir() && should_skip_dir(entry.path()) {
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
        .take(MAX_FILE_RESULTS)
        .collect()
}

pub fn search_files_sync(query: &str) -> Vec<AppEntry> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return vec![AppEntry {
            id: "file:placeholder".to_string(),
            name: "Search files in Desktop, Documents & Downloads...".to_string(),
            subtitle: "Type a filename after 'f ' (uses Everything es.exe if installed)".to_string(),
            launch_target: String::new(),
            entry_type: "file".to_string(),
            icon_base64: None,
        }];
    }

    if let Some(es_results) = search_with_everything(trimmed) {
        return es_results;
    }

    search_user_folders(trimmed)
}

#[cfg(windows)]
pub fn reveal_in_explorer(target: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    Command::new("explorer.exe")
        .arg(format!("/select,{target}"))
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|err| format!("Failed to reveal '{target}' in Explorer: {err}"))?;

    Ok(())
}

#[cfg(not(windows))]
pub fn reveal_in_explorer(target: &str) -> Result<(), String> {
    Err(format!("Revealing '{target}' is only supported on Windows"))
}
