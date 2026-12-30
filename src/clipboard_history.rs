use crate::indexer::AppEntry;
use arboard::Clipboard;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
#[cfg(not(windows))]
use std::time::Duration;

const MAX_CLIPBOARD_ITEMS: usize = 25;
const MAX_PREVIEW_CHARS: usize = 72;

#[derive(Clone, Default)]
pub struct ClipboardHistory {
    items: Arc<RwLock<Vec<String>>>,
    paused: Arc<AtomicBool>,
}

impl ClipboardHistory {
    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::SeqCst);
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst)
    }

    pub fn clear(&self) {
        if let Ok(mut guard) = self.items.write() {
            guard.clear();
        }
    }

    pub fn record(&self, raw: String) {
        if self.is_paused() || raw.trim().is_empty() {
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
                    if self.is_paused() {
                        "Clipboard capture is paused".to_string()
                    } else {
                        "No clipboard history yet".to_string()
                    }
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
    let cloud_fmt = unsafe { RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory")) };
    if cloud_fmt != 0 && unsafe { IsClipboardFormatAvailable(cloud_fmt) }.is_ok() {
        // Presence alone does not mean false; leave to default capture when unset.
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
        // SAFETY: forwarded directly to Win32 DefWindowProcW with matching parameters.
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    // SAFETY: module handle for current process; class name is a static wide literal.
    let hinstance = unsafe { GetModuleHandleW(None) }.unwrap_or_default();
    let class_name = w!("CenRustClipboardListener");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(wnd_proc),
        hInstance: hinstance.into(),
        lpszClassName: class_name,
        ..Default::default()
    };
    // SAFETY: `wc` holds valid static pointers for the call.
    unsafe {
        let _ = RegisterClassW(&wc);
    }

    // SAFETY: creating a message-only window (`HWND_MESSAGE`) with no menu or extra state.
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

    // SAFETY: `hwnd` is a valid window owned by this thread.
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
        // SAFETY: `msg` is valid writable memory; blocks with zero CPU until a message arrives.
        let ret = unsafe { GetMessageW(&mut msg, hwnd, 0, 0) };
        if ret.0 <= 0 {
            break;
        }
        if msg.message == WM_CLIPBOARDUPDATE {
            if !history.is_paused() && !clipboard_is_excluded() {
                if let Some(ref mut cb) = clipboard {
                    if let Ok(text) = cb.get_text() {
                        history.record(text);
                    }
                } else {
                    clipboard = Clipboard::new().ok();
                    if let Some(ref mut cb) = clipboard
                        && let Ok(text) = cb.get_text()
                    {
                        history.record(text);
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

    // SAFETY: balanced cleanup of listener and window created on this thread.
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
}
