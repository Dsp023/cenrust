//! Async directory size walker and `egui::Painter` horizontal bar renderer for Storage Explorer.

use crate::indexer::AppEntry;
use crate::theme::Palette;
use eframe::egui::{self, Align2, CornerRadius, FontId, Pos2, Rect, RichText, Stroke, Vec2};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use walkdir::WalkDir;

const MAX_WALK_ENTRIES: usize = 25_000;

#[derive(Debug, Clone)]
pub struct StorageEntry {
    pub name: String,
    pub path: PathBuf,
    pub size_bytes: u64,
    pub is_dir: bool,
}

#[derive(Debug, Clone)]
pub struct StorageSnapshot {
    pub root: PathBuf,
    pub total_bytes: u64,
    pub entries: Vec<StorageEntry>,
    pub truncated: bool,
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    const TB: f64 = GB * 1024.0;
    let b = bytes as f64;
    if b >= TB {
        format!("{:.2} TB", b / TB)
    } else if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

pub fn default_storage_root() -> PathBuf {
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        let p = PathBuf::from(profile);
        if p.exists() {
            return p;
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        let p = PathBuf::from(home);
        if p.exists() {
            return p;
        }
    }
    PathBuf::from(".")
}

/// Scans immediate children of `root`, computing bounded directory sizes.
/// Periodically checks `cancel_gen == expected_seq` for stale-query cancellation.
pub fn scan_directory_sizes(
    root: &Path,
    cancel_gen: &AtomicU64,
    expected_seq: u64,
) -> Option<StorageSnapshot> {
    let read_dir = fs::read_dir(root).ok()?;
    let mut entries = Vec::new();
    let mut total_walked = 0usize;
    let mut truncated = false;

    for item in read_dir.filter_map(Result::ok) {
        if cancel_gen.load(Ordering::Relaxed) != expected_seq {
            return None;
        }
        let path = item.path();
        let name = item.file_name().to_string_lossy().to_string();
        let meta = match item.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        let is_dir = meta.is_dir();
        let size_bytes = if is_dir {
            let mut sum = 0u64;
            for child in WalkDir::new(&path)
                .follow_links(false)
                .into_iter()
                .filter_map(Result::ok)
            {
                total_walked += 1;
                if total_walked > MAX_WALK_ENTRIES {
                    truncated = true;
                    break;
                }
                if total_walked.is_multiple_of(256)
                    && cancel_gen.load(Ordering::Relaxed) != expected_seq
                {
                    return None;
                }
                if child.file_type().is_file()
                    && let Ok(cm) = child.metadata()
                {
                    sum = sum.saturating_add(cm.len());
                }
            }
            sum
        } else {
            meta.len()
        };

        entries.push(StorageEntry {
            name,
            path,
            size_bytes,
            is_dir,
        });

        if truncated {
            break;
        }
    }

    entries.sort_by_key(|a| std::cmp::Reverse(a.size_bytes));
    let total_bytes = entries
        .iter()
        .fold(0u64, |acc, e| acc.saturating_add(e.size_bytes));

    Some(StorageSnapshot {
        root: root.to_path_buf(),
        total_bytes,
        entries,
        truncated,
    })
}

/// Spawns a background scan reusing the `AtomicU64` stale-query cancellation pattern.
pub fn spawn_storage_scan<F>(root: PathBuf, cancel_gen: Arc<AtomicU64>, seq: u64, on_done: F)
where
    F: FnOnce(u64, StorageSnapshot) + Send + 'static,
{
    std::thread::spawn(move || {
        if let Some(snapshot) = scan_directory_sizes(&root, &cancel_gen, seq)
            && cancel_gen.load(Ordering::Relaxed) == seq
        {
            on_done(seq, snapshot);
        }
    });
}

/// Matches `storage` or `storage <path>` command.
pub fn match_storage_command(trimmed: &str) -> Option<Vec<AppEntry>> {
    let lower = trimmed.to_lowercase();
    if lower != "storage" && !lower.starts_with("storage ") {
        return None;
    }

    let arg = if trimmed.len() > 7 {
        trimmed[8..].trim().trim_matches('"')
    } else {
        ""
    };
    let target = if arg.is_empty() {
        default_storage_root()
    } else {
        PathBuf::from(arg)
    };
    let target_s = target.to_string_lossy().to_string();

    Some(vec![AppEntry {
        id: format!("storage:{target_s}"),
        name: format!("Storage Explorer: {target_s}"),
        subtitle: "Analyze folder sizes with visual bars · Press Enter".to_string(),
        launch_target: target_s,
        entry_type: "storage".to_string(),
        icon_png: None,
    }])
}

/// Renders horizontal size bars in the 60% right split-pane and returns a folder to drill into
/// if the user clicks a directory row or the `..` parent button.
pub fn render_storage_detail_pane(
    ui: &mut egui::Ui,
    snapshot: Option<&StorageSnapshot>,
    loading: bool,
    p: Palette,
) -> Option<PathBuf> {
    let mut drill_target = None;

    ui.label(
        RichText::new("STORAGE EXPLORER")
            .size(11.0)
            .color(p.section_header),
    );
    ui.add_space(4.0);

    let Some(snap) = snapshot else {
        let msg = if loading {
            "Scanning directory sizes..."
        } else {
            "Select a folder to inspect"
        };
        ui.label(RichText::new(msg).size(12.5).color(p.text_muted));
        return None;
    };

    ui.horizontal(|ui| {
        if let Some(parent) = snap.root.parent()
            && ui
                .small_button(".. Up")
                .on_hover_text(parent.to_string_lossy())
                .clicked()
        {
            drill_target = Some(parent.to_path_buf());
        }
        ui.label(
            RichText::new(snap.root.to_string_lossy())
                .size(11.5)
                .color(p.text_muted),
        );
    });

    let total_label = if snap.truncated {
        format!("{} (partial scan)", format_bytes(snap.total_bytes))
    } else {
        format_bytes(snap.total_bytes)
    };
    ui.label(
        RichText::new(format!("Total: {total_label}"))
            .size(12.0)
            .color(p.text_primary),
    );
    ui.add_space(8.0);

    let max_bytes = snap
        .entries
        .first()
        .map(|e| e.size_bytes)
        .unwrap_or(1)
        .max(1);

    egui::ScrollArea::vertical().show(ui, |ui| {
        for item in snap.entries.iter().take(40) {
            let ratio = (item.size_bytes as f32 / max_bytes as f32).clamp(0.0, 1.0);
            let row_w = ui.available_width();
            let (rect, resp) = ui.allocate_exact_size(
                Vec2::new(row_w, 28.0),
                if item.is_dir {
                    egui::Sense::click()
                } else {
                    egui::Sense::hover()
                },
            );

            let painter = ui.painter();
            let cr = CornerRadius::same(4);
            let bg = if resp.hovered() && item.is_dir {
                p.sel
            } else {
                p.keycap_bg
            };
            painter.rect_filled(rect, cr, bg);

            if ratio > 0.005 {
                let bar_rect = Rect::from_min_size(
                    rect.min,
                    Vec2::new((rect.width() * ratio).max(4.0), rect.height()),
                );
                let fill = if item.is_dir {
                    egui::Color32::from_rgba_unmultiplied(
                        p.accent.r(),
                        p.accent.g(),
                        p.accent.b(),
                        56,
                    )
                } else {
                    egui::Color32::from_rgba_unmultiplied(
                        p.text_muted.r(),
                        p.text_muted.g(),
                        p.text_muted.b(),
                        40,
                    )
                };
                painter.rect_filled(bar_rect, cr, fill);
            }

            if resp.hovered() && item.is_dir {
                painter.rect_stroke(
                    rect,
                    cr,
                    Stroke::new(1.0_f32, p.sel_border),
                    egui::StrokeKind::Inside,
                );
            }

            let prefix = if item.is_dir { "▸ " } else { "  " };
            painter.text(
                Pos2::new(rect.left() + 8.0, rect.center().y),
                Align2::LEFT_CENTER,
                format!("{prefix}{}", item.name),
                FontId::proportional(12.0),
                p.text_primary,
            );
            painter.text(
                Pos2::new(rect.right() - 8.0, rect.center().y),
                Align2::RIGHT_CENTER,
                format_bytes(item.size_bytes),
                FontId::monospace(11.0),
                p.text_muted,
            );

            if item.is_dir && resp.clicked() {
                drill_target = Some(item.path.clone());
            }
        }
    });

    drill_target
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_human_readable_bytes() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(1024 * 1024 * 5), "5.0 MB");
        assert_eq!(format_bytes(1024 * 1024 * 1024 * 2), "2.00 GB");
    }

    #[test]
    fn match_storage_command_handles_default_and_path() {
        let def = match_storage_command("storage").expect("default storage entry");
        assert_eq!(def[0].entry_type, "storage");
        let custom = match_storage_command("storage C:\\Temp").expect("custom storage entry");
        assert_eq!(custom[0].launch_target, "C:\\Temp");
        assert!(match_storage_command("notepad").is_none());
    }
}
