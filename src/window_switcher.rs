use crate::icons::get_or_extract_icon_png;
use crate::indexer::AppEntry;

#[cfg(windows)]
pub fn list_open_windows(query: &str, max_results: usize) -> Vec<AppEntry> {
    use std::path::Path;
    use windows::Win32::Foundation::{BOOL, CloseHandle, HANDLE, HWND, LPARAM};
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GWL_EXSTYLE, GetWindowLongW, GetWindowTextLengthW, GetWindowTextW,
        GetWindowThreadProcessId, IsWindowVisible, WS_EX_TOOLWINDOW,
    };
    use windows::core::PWSTR;

    struct ProcessGuard(HANDLE);
    impl Drop for ProcessGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    struct EnumContext {
        items: Vec<(isize, String, Option<String>)>,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() {
                return BOOL(1);
            }

            let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            if (ex_style & WS_EX_TOOLWINDOW.0) != 0 {
                return BOOL(1);
            }

            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return BOOL(1);
            }

            let mut buf = vec![0u16; (len + 1) as usize];
            let read = GetWindowTextW(hwnd, &mut buf);
            if read <= 0 {
                return BOOL(1);
            }

            let title = String::from_utf16_lossy(&buf[..read as usize])
                .trim()
                .to_string();
            if title.is_empty()
                || title.eq_ignore_ascii_case("Program Manager")
                || title.eq_ignore_ascii_case("Cenrust")
                || title.eq_ignore_ascii_case("Cenrust Settings")
                || title.eq_ignore_ascii_case("Windows Input Experience")
            {
                return BOOL(1);
            }

            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let exe_path = if pid != 0 {
                OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)
                    .ok()
                    .and_then(|handle| {
                        let guard = ProcessGuard(handle);
                        let mut pbuf = vec![0u16; 512];
                        let mut plen = pbuf.len() as u32;
                        QueryFullProcessImageNameW(
                            guard.0,
                            PROCESS_NAME_WIN32,
                            PWSTR(pbuf.as_mut_ptr()),
                            &mut plen,
                        )
                        .ok()
                        .map(|()| String::from_utf16_lossy(&pbuf[..plen as usize]))
                    })
            } else {
                None
            };

            let ctx = &mut *(lparam.0 as *mut EnumContext);
            ctx.items.push((hwnd.0 as isize, title, exe_path));
            BOOL(1)
        }
    }

    let mut ctx = EnumContext { items: Vec::new() };
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut ctx as *mut _ as isize));
    }

    let q_lower = query.trim().to_lowercase();
    let mut results = Vec::new();

    for (hwnd_val, title, exe_path) in ctx.items {
        let app_name = exe_path
            .as_deref()
            .and_then(|p| Path::new(p).file_stem())
            .and_then(|s| s.to_str())
            .unwrap_or("Window");

        if !q_lower.is_empty()
            && !title.to_lowercase().contains(&q_lower)
            && !app_name.to_lowercase().contains(&q_lower)
        {
            continue;
        }

        let icon_png = exe_path.as_deref().and_then(get_or_extract_icon_png);
        results.push(AppEntry {
            id: format!("win:{hwnd_val}"),
            name: title,
            subtitle: format!("Open Window · {app_name} · Press Enter to focus"),
            launch_target: hwnd_val.to_string(),
            entry_type: "window".to_string(),
            icon_png,
        });

        if results.len() >= max_results {
            break;
        }
    }

    if results.is_empty() {
        results.push(AppEntry {
            id: "win:empty".to_string(),
            name: if q_lower.is_empty() {
                "No open windows found".to_string()
            } else {
                format!("No windows matching '{}'", query.trim())
            },
            subtitle: "Try typing part of a window title after 'w '".to_string(),
            launch_target: String::new(),
            entry_type: "window".to_string(),
            icon_png: None,
        });
    }

    results
}

#[cfg(not(windows))]
pub fn list_open_windows(_query: &str, _max_results: usize) -> Vec<AppEntry> {
    Vec::new()
}

#[cfg(windows)]
pub fn focus_window(hwnd_str: &str) -> Result<(), String> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, GetForegroundWindow, GetWindowThreadProcessId, IsIconic, SW_RESTORE,
        SetForegroundWindow, ShowWindow,
    };

    let hwnd_raw: isize = hwnd_str
        .trim()
        .parse()
        .map_err(|_| format!("Invalid window handle '{hwnd_str}'"))?;
    let target = HWND(hwnd_raw as *mut _);

    unsafe {
        if IsIconic(target).as_bool() {
            let _ = ShowWindow(target, SW_RESTORE);
        }
        let fg = GetForegroundWindow();
        let cur_tid = GetCurrentThreadId();
        let fg_tid = GetWindowThreadProcessId(fg, None);
        let attached =
            fg_tid != 0 && fg_tid != cur_tid && AttachThreadInput(fg_tid, cur_tid, true).as_bool();
        let _ = BringWindowToTop(target);
        let _ = SetForegroundWindow(target);
        if attached {
            let _ = AttachThreadInput(fg_tid, cur_tid, false);
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn focus_window(_hwnd_str: &str) -> Result<(), String> {
    Err("Window switching is only supported on Windows".to_string())
}
