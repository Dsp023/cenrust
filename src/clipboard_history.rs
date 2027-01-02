use crate::indexer::AppEntry;
use crate::settings::local_cache_dir;
use arboard::Clipboard;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MAX_CLIPBOARD_ITEMS: usize = 50;
const MAX_PREVIEW_CHARS: usize = 72;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ClipboardItem {
    pub text: String,
    #[serde(default)]
    pub source_app: String,
    #[serde(default)]
    pub timestamp_unix: u64,
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn format_age(timestamp_unix: u64) -> String {
    if timestamp_unix == 0 {
        return "earlier".to_string();
    }
    let now = now_unix_secs();
    let delta = now.saturating_sub(timestamp_unix);
    if delta < 60 {
        "just now".to_string()
    } else if delta < 3600 {
        format!("{}m ago", delta / 60)
    } else if delta < 86_400 {
        format!("{}h ago", delta / 3600)
    } else {
        format!("{}d ago", delta / 86_400)
    }
}

fn history_file_path() -> Option<PathBuf> {
    Some(local_cache_dir()?.join("clipboard.json"))
}

fn load_persisted_items() -> Vec<ClipboardItem> {
    let Some(path) = history_file_path() else {
        return Vec::new();
    };
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<Vec<ClipboardItem>>(&raw).ok())
        .unwrap_or_default()
}

fn save_persisted_items(items: &[ClipboardItem]) {
    let Some(path) = history_file_path() else {
        return;
    };
    if let Ok(json) = serde_json::to_string(items) {
        let tmp = path.with_extension("json.tmp");
        if fs::write(&tmp, json).is_ok() {
            let _ = fs::rename(&tmp, &path);
        }
    }
}

#[derive(Clone)]
pub struct ClipboardHistory {
    items: Arc<RwLock<Vec<ClipboardItem>>>,
    paused: Arc<AtomicBool>,
    queue: Arc<RwLock<Vec<String>>>,
}

impl Default for ClipboardHistory {
    fn default() -> Self {
        Self {
            items: Arc::new(RwLock::new(Vec::new())),
            paused: Arc::new(AtomicBool::new(false)),
            queue: Arc::new(RwLock::new(Vec::new())),
        }
    }
}

impl ClipboardHistory {
    /// Loads persisted history from `%LOCALAPPDATA%\Cenrust\clipboard.json`.
    pub fn load() -> Self {
        let mut items = load_persisted_items();
        items.truncate(MAX_CLIPBOARD_ITEMS);
        Self {
            items: Arc::new(RwLock::new(items)),
            paused: Arc::new(AtomicBool::new(false)),
            queue: Arc::new(RwLock::new(Vec::new())),
        }
    }

    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::SeqCst);
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst)
    }

    pub fn clear(&self) {
        if let Ok(mut guard) = self.items.write() {
            guard.clear();
            save_persisted_items(&guard);
        }
        if let Ok(mut q) = self.queue.write() {
            q.clear();
        }
    }

    pub fn record(&self, raw: String) {
        self.record_with_source(raw, String::new());
    }

    pub fn record_with_source(&self, raw: String, source_app: String) {
        if self.is_paused() || raw.trim().is_empty() {
            return;
        }
        let Ok(mut guard) = self.items.write() else {
            return;
        };
        if guard.first().is_some_and(|head| head.text == raw) {
            return;
        }
        guard.retain(|existing| existing.text != raw);
        guard.insert(
            0,
            ClipboardItem {
                text: raw,
                source_app,
                timestamp_unix: now_unix_secs(),
            },
        );
        guard.truncate(MAX_CLIPBOARD_ITEMS);
        save_persisted_items(&guard);
    }

    pub fn queue_toggle(&self, text: String) -> usize {
        let Ok(mut q) = self.queue.write() else {
            return 0;
        };
        if let Some(pos) = q.iter().position(|existing| existing == &text) {
            q.remove(pos);
        } else {
            q.push(text);
        }
        q.len()
    }

    pub fn queue_len(&self) -> usize {
        self.queue.read().map(|q| q.len()).unwrap_or(0)
    }

    pub fn drain_queue_joined(&self, separator: &str) -> Option<String> {
        let Ok(mut q) = self.queue.write() else {
            return None;
        };
        if q.is_empty() {
            return None;
        }
        let joined = q.join(separator);
        q.clear();
        Some(joined)
    }

    pub fn snapshot(&self, max_items: usize) -> Vec<ClipboardItem> {
        self.items
            .read()
            .map(|g| g.iter().take(max_items).cloned().collect())
            .unwrap_or_default()
    }

    pub fn search(&self, filter: &str, max_items: usize) -> Vec<AppEntry> {
        let Ok(guard) = self.items.read() else {
            return Vec::new();
        };

        let filter_lower = filter.trim().to_lowercase();
        let now = now_unix_secs();
        let entries: Vec<AppEntry> = guard
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                if filter_lower.is_empty() {
                    return true;
                }
                if filter_lower == "today" {
                    return now.saturating_sub(item.timestamp_unix) < 86_400;
                }
                item.text.to_lowercase().contains(&filter_lower)
                    || item.source_app.to_lowercase().contains(&filter_lower)
            })
            .take(max_items)
            .map(|(idx, item)| {
                let single_line = item
                    .text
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
                let char_count = item.text.chars().count();
                let app_tag = if item.source_app.is_empty() {
                    "Clipboard".to_string()
                } else {
                    item.source_app.clone()
                };
                let age = format_age(item.timestamp_unix);
                AppEntry {
                    id: format!("cb:{idx}:{char_count}"),
                    name: preview,
                    subtitle: format!("{app_tag} · {age} · {char_count} chars"),
                    launch_target: item.text.clone(),
                    entry_type: "clipboard".to_string(),
                    icon_png: None,
                }
            })
            .collect();

        if entries.is_empty() {
            return vec![AppEntry {
                id: "cb:empty".to_string(),
                name: if filter_lower.is_empty() {
                    if self.is_paused() {
                        "Clipboard capture is paused".to_string()
                    } else {
                        "No clipboard history yet".to_string()
                    }
                } else {
                    format!("No clipboard items matching '{filter}'")
                },
                subtitle: "Copy text anywhere to capture it (up to 50 snippets)".to_string(),
                launch_target: String::new(),
                entry_type: "clipboard".to_string(),
                icon_png: None,
            }];
        }

        entries
    }

    #[cfg(windows)]
    pub fn start_watcher(&self) {
        let history = self.clone();
        std::thread::spawn(move || {
            run_win32_clipboard_listener(history);
        });
    }

    #[cfg(not(windows))]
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

#[cfg(windows)]
fn foreground_app_name() -> String {
    use crate::win_util::HandleGuard;
    use std::path::Path;
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    use windows::core::PWSTR;

    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return String::new();
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return String::new();
        }
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let guard = HandleGuard(handle);
        let mut buf = vec![0u16; 512];
        let mut len = buf.len() as u32;
        if QueryFullProcessImageNameW(
            guard.0,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok()
        {
            let full = String::from_utf16_lossy(&buf[..len as usize]);
            if let Some(stem) = Path::new(&full).file_stem().and_then(|s| s.to_str()) {
                return stem.to_string();
            }
        }
    }
    String::new()
}

#[cfg(windows)]
fn clipboard_is_excluded() -> bool {
    use windows::Win32::System::DataExchange::{
        IsClipboardFormatAvailable, RegisterClipboardFormatW,
    };
    use windows::core::w;

    // SAFETY: static wide string literal is valid for the duration of the call.
    let exclude_fmt =
        unsafe { RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing")) };
    if exclude_fmt != 0 && unsafe { IsClipboardFormatAvailable(exclude_fmt) }.is_ok() {
        return true;
    }
    false
}

#[cfg(windows)]
fn run_win32_clipboard_listener(history: ClipboardHistory) {
    use std::ptr::null_mut;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::DataExchange::{
        AddClipboardFormatListener, RemoveClipboardFormatListener,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        HWND_MESSAGE, MSG, RegisterClassW, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE,
        WM_CLIPBOARDUPDATE, WNDCLASSW,
    };
    use windows::core::w;

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    let hinstance = unsafe { GetModuleHandleW(None) }.unwrap_or_default();
    let class_name = w!("CenRustClipboardListener");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(wnd_proc),
        hInstance: hinstance.into(),
        lpszClassName: class_name,
        ..Default::default()
    };
    unsafe {
        let _ = RegisterClassW(&wc);
    }

    let hwnd = match unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class_name,
            w!("CenRustClipboard"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            None,
            hinstance,
            Some(null_mut()),
        )
    } {
        Ok(h) if !h.is_invalid() => h,
        _ => return,
    };

    let listening = unsafe { AddClipboardFormatListener(hwnd) }.is_ok();
    if !listening {
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
        return;
    }

    let mut clipboard = Clipboard::new().ok();
    let mut msg = MSG::default();
    loop {
        let ret = unsafe { GetMessageW(&mut msg, hwnd, 0, 0) };
        if ret.0 <= 0 {
            break;
        }
        if msg.message == WM_CLIPBOARDUPDATE {
            if !history.is_paused() && !clipboard_is_excluded() {
                let source_app = foreground_app_name();
                if let Some(ref mut cb) = clipboard {
                    if let Ok(text) = cb.get_text() {
                        history.record_with_source(text, source_app);
                    }
                } else {
                    clipboard = Clipboard::new().ok();
                    if let Some(ref mut cb) = clipboard
                        && let Ok(text) = cb.get_text()
                    {
                        history.record_with_source(text, source_app);
                    }
                }
            }
            continue;
        }
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    unsafe {
        let _ = RemoveClipboardFormatListener(hwnd);
        let _ = DestroyWindow(hwnd);
    }
}

pub fn write_clipboard_text(text: &str) -> Result<(), String> {
    let mut clipboard =
        Clipboard::new().map_err(|err| format!("Failed to access clipboard: {err}"))?;
    clipboard
        .set_text(text.to_string())
        .map_err(|err| format!("Failed to copy to clipboard: {err}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_deduplicates_and_moves_to_front() {
        let h = ClipboardHistory::default();
        h.record("first".to_string());
        h.record("second".to_string());
        h.record("first".to_string());
        let results = h.search("", 10);
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].launch_target, "first");
        assert_eq!(results[1].launch_target, "second");
    }

    #[test]
    fn paused_history_ignores_new_items_and_clear_empties() {
        let h = ClipboardHistory::default();
        h.set_paused(true);
        h.record("secret".to_string());
        let empty = h.search("", 10);
        assert_eq!(empty[0].id, "cb:empty");
        assert!(empty[0].name.contains("paused"));

        h.set_paused(false);
        h.record("alpha".to_string());
        h.clear();
        assert_eq!(h.search("", 10)[0].id, "cb:empty");
    }

    #[test]
    fn caps_history_at_max_items() {
        let h = ClipboardHistory::default();
        for i in 0..(MAX_CLIPBOARD_ITEMS + 10) {
            h.record(format!("item-{i}"));
        }
        assert_eq!(h.search("", 100).len(), MAX_CLIPBOARD_ITEMS);
    }

    #[test]
    fn filters_by_source_app_and_queues_paste() {
        let h = ClipboardHistory::default();
        h.record_with_source("hello rust".to_string(), "Code".to_string());
        h.record_with_source("meeting notes".to_string(), "Notion".to_string());
        let code_hits = h.search("code", 10);
        assert_eq!(code_hits.len(), 1);
        assert_eq!(code_hits[0].launch_target, "hello rust");

        assert_eq!(h.queue_toggle("a".to_string()), 1);
        assert_eq!(h.queue_toggle("b".to_string()), 2);
        assert_eq!(h.queue_len(), 2);
        assert_eq!(h.drain_queue_joined("\n"), Some("a\nb".to_string()));
        assert_eq!(h.queue_len(), 0);
    }
}
