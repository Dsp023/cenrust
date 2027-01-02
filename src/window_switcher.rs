#[cfg(windows)]
use crate::icons::get_or_extract_icon_png;
use crate::indexer::AppEntry;

#[cfg(windows)]
pub fn list_open_windows(query: &str, max_results: usize) -> Vec<AppEntry> {
    use crate::win_util::HandleGuard;
    use std::path::Path;
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GWL_EXSTYLE, GetWindowLongW, GetWindowTextLengthW, GetWindowTextW,
        GetWindowThreadProcessId, IsWindowVisible, WS_EX_TOOLWINDOW,
    };
    use windows::core::PWSTR;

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
                        let guard = HandleGuard(handle);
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapDirection {
    Left,
    Right,
    Top,
    Bottom,
    Center,
    Max,
}

impl SnapDirection {
    pub fn from_keyword(raw: &str) -> Option<Self> {
        match raw.trim().to_lowercase().as_str() {
            "left" | "l" => Some(Self::Left),
            "right" | "r" => Some(Self::Right),
            "top" | "up" | "t" => Some(Self::Top),
            "bottom" | "down" | "b" => Some(Self::Bottom),
            "center" | "c" => Some(Self::Center),
            "max" | "maximize" | "full" | "m" => Some(Self::Max),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Top => "top",
            Self::Bottom => "bottom",
            Self::Center => "center",
            Self::Max => "max",
        }
    }

    /// Computes `(x, y, width, height)` inside the monitor work area `(left, top, right, bottom)`.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn target_rect(self, work: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
        let (wl, wt, wr, wb) = work;
        let ww = (wr - wl).max(100);
        let wh = (wb - wt).max(100);
        match self {
            Self::Left => (wl, wt, ww / 2, wh),
            Self::Right => (wl + ww / 2, wt, ww - ww / 2, wh),
            Self::Top => (wl, wt, ww, wh / 2),
            Self::Bottom => (wl, wt + wh / 2, ww, wh - wh / 2),
            Self::Center => {
                let cw = (ww as f32 * 0.72).round() as i32;
                let ch = (wh as f32 * 0.76).round() as i32;
                (wl + (ww - cw) / 2, wt + (wh - ch) / 2, cw, ch)
            }
            Self::Max => (wl, wt, ww, wh),
        }
    }
}

/// Returns actionable window-snapping entries when the query starts with `snap`.
pub fn match_snap_commands(trimmed: &str) -> Option<Vec<AppEntry>> {
    let lower = trimmed.to_lowercase();
    if lower != "snap" && !lower.starts_with("snap ") {
        return None;
    }

    let filter = if trimmed.len() > 4 {
        trimmed[5..].trim().to_lowercase()
    } else {
        String::new()
    };

    let options: &[(&str, &str, &str)] = &[
        ("left", "Snap Left", "Left half of active monitor"),
        ("right", "Snap Right", "Right half of active monitor"),
        ("top", "Snap Top", "Top half of active monitor"),
        ("bottom", "Snap Bottom", "Bottom half of active monitor"),
        ("center", "Snap Center", "Centered floating window"),
        ("max", "Snap Maximize", "Fill active monitor work area"),
    ];

    let entries: Vec<AppEntry> = options
        .iter()
        .filter(|(key, name, _)| {
            filter.is_empty() || key.starts_with(&filter) || name.to_lowercase().contains(&filter)
        })
        .map(|(key, name, desc)| AppEntry {
            id: format!("snap:{key}"),
            name: (*name).to_string(),
            subtitle: (*desc).to_string(),
            launch_target: (*key).to_string(),
            entry_type: "snap".to_string(),
            icon_png: None,
        })
        .collect();

    if entries.is_empty() {
        None
    } else {
        Some(entries)
    }
}

/// Snaps the foreground (or previously active) window to a region of its current monitor work area.
#[cfg(windows)]
pub fn snap_foreground_window(direction_key: &str) -> Result<String, String> {
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, HWND_TOP, IsIconic, IsZoomed, SW_MAXIMIZE, SW_RESTORE, SWP_NOACTIVATE,
        SWP_NOZORDER, SetWindowPos, ShowWindow,
    };

    let dir = SnapDirection::from_keyword(direction_key)
        .ok_or_else(|| format!("Unknown snap direction '{direction_key}'"))?;

    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return Err("No active window to snap.".to_string());
        }
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return Err("Could not query monitor work area.".to_string());
        }

        if dir == SnapDirection::Max {
            let _ = ShowWindow(hwnd, SW_MAXIMIZE);
        } else {
            if IsIconic(hwnd).as_bool() || IsZoomed(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            let rc = info.rcWork;
            let (x, y, w, h) = dir.target_rect((rc.left, rc.top, rc.right, rc.bottom));
            let _ = SetWindowPos(hwnd, HWND_TOP, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }

    Ok(format!("Snapped window {}", dir.as_str()))
}

#[cfg(not(windows))]
pub fn snap_foreground_window(direction_key: &str) -> Result<String, String> {
    let dir = SnapDirection::from_keyword(direction_key)
        .ok_or_else(|| format!("Unknown snap direction '{direction_key}'"))?;
    Err(format!(
        "Window snapping ({}) is only supported on Windows",
        dir.as_str()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snap_target_rect_excludes_origin_offset() {
        let work = (100, 40, 2020, 1080); // 1920x1040
        assert_eq!(SnapDirection::Left.target_rect(work), (100, 40, 960, 1040));
        assert_eq!(
            SnapDirection::Right.target_rect(work),
            (1060, 40, 960, 1040)
        );
        assert_eq!(SnapDirection::Top.target_rect(work), (100, 40, 1920, 520));
        assert_eq!(
            SnapDirection::Bottom.target_rect(work),
            (100, 560, 1920, 520)
        );
        assert_eq!(SnapDirection::Max.target_rect(work), (100, 40, 1920, 1040));
    }

    #[test]
    fn match_snap_commands_filters_directions() {
        let all = match_snap_commands("snap").expect("all snap options");
        assert_eq!(all.len(), 6);
        let left = match_snap_commands("snap l").expect("filtered snap options");
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].launch_target, "left");
        assert!(match_snap_commands("notepad").is_none());
    }
}
