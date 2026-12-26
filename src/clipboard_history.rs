use crate::indexer::AppEntry;
use arboard::Clipboard;
use std::sync::{Arc, RwLock};
use std::time::Duration;

const MAX_CLIPBOARD_ITEMS: usize = 25;
const MAX_PREVIEW_CHARS: usize = 72;

#[derive(Clone, Default)]
pub struct ClipboardHistory {
    items: Arc<RwLock<Vec<String>>>,
}

impl ClipboardHistory {
    pub fn record(&self, raw: String) {
        if raw.trim().is_empty() {
            return;
        }
        let Ok(mut guard) = self.items.write() else {
            return;
        };
        if guard.first().is_some_and(|head| head == &raw) {
            return;
        }
        guard.retain(|existing| existing != &raw);
        guard.insert(0, raw);
        guard.truncate(MAX_CLIPBOARD_ITEMS);
    }

    pub fn search(&self, filter: &str, max_items: usize) -> Vec<AppEntry> {
        let Ok(guard) = self.items.read() else {
            return Vec::new();
        };

        let filter_lower = filter.trim().to_lowercase();
        let entries: Vec<AppEntry> = guard
            .iter()
            .enumerate()
            .filter(|(_, text)| {
                filter_lower.is_empty() || text.to_lowercase().contains(&filter_lower)
            })
            .take(max_items)
            .map(|(idx, text)| {
                let single_line = text
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ");
                let preview = if single_line.chars().count() > MAX_PREVIEW_CHARS {
                    let truncated: String = single_line.chars().take(MAX_PREVIEW_CHARS).collect();
                    format!("{truncated}…")
                } else {
                    single_line
                };
                let char_count = text.chars().count();
                AppEntry {
                    id: format!("cb:{idx}:{char_count}"),
                    name: preview,
                    subtitle: format!("Clipboard · {char_count} chars · Press Enter to copy"),
                    launch_target: text.clone(),
                    entry_type: "clipboard".to_string(),
                    icon_png: None,
                }
            })
            .collect();

        if entries.is_empty() {
            return vec![AppEntry {
                id: "cb:empty".to_string(),
                name: if filter_lower.is_empty() {
                    "No clipboard history yet".to_string()
                } else {
                    format!("No clipboard items matching '{filter}'")
                },
                subtitle: "Copy text anywhere to capture it (up to 25 snippets)".to_string(),
                launch_target: String::new(),
                entry_type: "clipboard".to_string(),
                icon_png: None,
            }];
        }

        entries
    }

    pub fn start_watcher(&self) {
        let history = self.clone();
        std::thread::spawn(move || {
            let mut clipboard = Clipboard::new().ok();
            loop {
                if let Some(ref mut cb) = clipboard {
                    if let Ok(text) = cb.get_text() {
                        history.record(text);
                    }
                } else {
                    clipboard = Clipboard::new().ok();
                }
                std::thread::sleep(Duration::from_millis(650));
            }
        });
    }
}

pub fn write_clipboard_text(text: &str) -> Result<(), String> {
    let mut clipboard =
        Clipboard::new().map_err(|err| format!("Failed to access clipboard: {err}"))?;
    clipboard
        .set_text(text.to_string())
        .map_err(|err| format!("Failed to copy to clipboard: {err}"))
}
