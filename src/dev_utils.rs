use crate::indexer::AppEntry;
use std::time::{SystemTime, UNIX_EPOCH};

/// RFC 4648 Base64 encoder with padding.
pub fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);

    for chunk in input.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = if chunk.len() > 1 {
            u32::from(chunk[1])
        } else {
            0
        };
        let b2 = if chunk.len() > 2 {
            u32::from(chunk[2])
        } else {
            0
        };
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Converts Unix epoch seconds to ISO-8601 UTC string `YYYY-MM-DDTHH:MM:SSZ` (Howard Hinnant algorithm).
fn unix_to_iso8601_utc(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let sod = secs % 86_400;
    let hour = sod / 3_600;
    let min = (sod % 3_600) / 60;
    let sec = sod % 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };

    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{min:02}:{sec:02}Z")
}

/// Returns built-in dev/utility entries when the query matches `uuid`, `now`/`ts`, `b64 <text>`, or `hex`/`color`.
pub fn match_dev_utilities(trimmed: &str) -> Option<Vec<AppEntry>> {
    let lower = trimmed.to_lowercase();

    if lower == "uuid" {
        let id = uuid::Uuid::new_v4().to_string();
        return Some(vec![AppEntry {
            id: format!("dev:uuid:{id}"),
            name: id.clone(),
            subtitle: "UUID v4 · Press Enter to copy to clipboard".to_string(),
            launch_target: id,
            entry_type: "dev_copy".to_string(),
            icon_png: None,
        }]);
    }

    if lower == "now" || lower == "ts" {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let iso = unix_to_iso8601_utc(secs);
        let secs_str = secs.to_string();
        return Some(vec![
            AppEntry {
                id: "dev:ts:unix".to_string(),
                name: secs_str.clone(),
                subtitle: "Unix timestamp (seconds) · Press Enter to copy".to_string(),
                launch_target: secs_str,
                entry_type: "dev_copy".to_string(),
                icon_png: None,
            },
            AppEntry {
                id: "dev:ts:iso".to_string(),
                name: iso.clone(),
                subtitle: "ISO-8601 UTC timestamp · Press Enter to copy".to_string(),
                launch_target: iso,
                entry_type: "dev_copy".to_string(),
                icon_png: None,
            },
        ]);
    }

    if lower == "b64" || lower.starts_with("b64 ") {
        let raw = if trimmed.len() > 3 {
            trimmed[4..].to_string()
        } else {
            String::new()
        };
        if raw.is_empty() {
            return Some(vec![AppEntry {
                id: "dev:b64:empty".to_string(),
                name: "Encode text to Base64...".to_string(),
                subtitle: "Type text after 'b64 ' to encode inline".to_string(),
                launch_target: String::new(),
                entry_type: "dev_copy".to_string(),
                icon_png: None,
            }]);
        }
        let encoded = encode_base64(raw.as_bytes());
        return Some(vec![AppEntry {
            id: "dev:b64:result".to_string(),
            name: encoded.clone(),
            subtitle: format!("Base64 of '{raw}' · Press Enter to copy"),
            launch_target: encoded,
            entry_type: "dev_copy".to_string(),
            icon_png: None,
        }]);
    }

    if lower == "hex" || lower == "color" {
        return Some(vec![AppEntry {
            id: "dev:color:picker".to_string(),
            name: "Color Picker Eyedropper".to_string(),
            subtitle: "Click anywhere on screen to copy #RRGGBB (Esc cancels)".to_string(),
            launch_target: "pick_color".to_string(),
            entry_type: "color_picker".to_string(),
            icon_png: None,
        }]);
    }

    None
}

/// Runs a lightweight Win32 screen eyedropper on a background thread:
/// waits until the user left-clicks (returns `Some("#RRGGBB")`) or presses Escape (`None`).
#[cfg(windows)]
pub fn run_eyedropper<F>(on_done: F)
where
    F: FnOnce(Option<String>) + Send + 'static,
{
    std::thread::spawn(move || {
        use std::time::Duration;
        use windows::Win32::Foundation::POINT;
        use windows::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC};
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            GetAsyncKeyState, VK_ESCAPE, VK_LBUTTON,
        };
        use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

        // Wait briefly so the launching click/Enter doesn't trigger immediately.
        std::thread::sleep(Duration::from_millis(220));

        let picked = loop {
            let esc_down =
                unsafe { (GetAsyncKeyState(i32::from(VK_ESCAPE.0)) as u16) & 0x8000 != 0 };
            if esc_down {
                break None;
            }

            let lbtn_down =
                unsafe { (GetAsyncKeyState(i32::from(VK_LBUTTON.0)) as u16) & 0x8000 != 0 };
            if lbtn_down {
                let mut pt = POINT::default();
                if unsafe { GetCursorPos(&mut pt) }.is_ok() {
                    let hdc = unsafe { GetDC(None) };
                    if !hdc.is_invalid() {
                        let colorref = unsafe { GetPixel(hdc, pt.x, pt.y) };
                        unsafe {
                            ReleaseDC(None, hdc);
                        }
                        let raw = colorref.0;
                        let r = (raw & 0xFF) as u8;
                        let g = ((raw >> 8) & 0xFF) as u8;
                        let b = ((raw >> 16) & 0xFF) as u8;
                        break Some(format!("#{r:02X}{g:02X}{b:02X}"));
                    }
                }
                break None;
            }

            std::thread::sleep(Duration::from_millis(25));
        };

        on_done(picked);
    });
}

#[cfg(not(windows))]
pub fn run_eyedropper<F>(on_done: F)
where
    F: FnOnce(Option<String>) + Send + 'static,
{
    on_done(None);
}
