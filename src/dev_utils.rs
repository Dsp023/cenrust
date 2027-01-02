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

/// RFC 4648 Base64 decoder (ignores ASCII whitespace, rejects invalid characters/length).
pub fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    let cleaned: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if cleaned.is_empty() {
        return Ok(Vec::new());
    }
    if !cleaned.len().is_multiple_of(4) {
        return Err("Base64 length must be a multiple of 4".to_string());
    }
    let val = |b: u8| -> Result<u32, String> {
        match b {
            b'A'..=b'Z' => Ok(u32::from(b - b'A')),
            b'a'..=b'z' => Ok(u32::from(b - b'a') + 26),
            b'0'..=b'9' => Ok(u32::from(b - b'0') + 52),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err(format!("Invalid Base64 character: '{}'", b as char)),
        }
    };
    let mut out = Vec::with_capacity((cleaned.len() / 4) * 3);
    for chunk in cleaned.as_chunks::<4>().0 {
        let pad1 = chunk[2] == b'=';
        let pad2 = chunk[3] == b'=';
        if pad1 && !pad2 {
            return Err("Invalid Base64 padding".to_string());
        }
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        let c = if pad1 { 0 } else { val(chunk[2])? };
        let d = if pad2 { 0 } else { val(chunk[3])? };
        let triple = (a << 18) | (b << 12) | (c << 6) | d;
        out.push(((triple >> 16) & 0xFF) as u8);
        if !pad1 {
            out.push(((triple >> 8) & 0xFF) as u8);
        }
        if !pad2 {
            out.push((triple & 0xFF) as u8);
        }
    }
    Ok(out)
}

fn fmt_num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-6 {
        format!("{:.0}", v.round())
    } else {
        let s = format!("{v:.4}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// Inline converter for `#hex` → `rgb(r, g, b)` and common units (`px`/`rem`, `km`/`mi`, `f`/`c`, `gb`/`mb`).
pub fn convert_unit_or_color(trimmed: &str) -> Option<(String, String)> {
    // Hex color -> rgb(r, g, b)
    if let Some(hex) = trimmed.strip_prefix('#') {
        let expanded = match hex.len() {
            3 if hex.bytes().all(|b| b.is_ascii_hexdigit()) => {
                let mut s = String::with_capacity(6);
                for ch in hex.chars() {
                    s.push(ch);
                    s.push(ch);
                }
                s
            }
            6 if hex.bytes().all(|b| b.is_ascii_hexdigit()) => hex.to_string(),
            _ => String::new(),
        };
        if expanded.len() == 6 {
            let r = u8::from_str_radix(&expanded[0..2], 16).ok()?;
            let g = u8::from_str_radix(&expanded[2..4], 16).ok()?;
            let b = u8::from_str_radix(&expanded[4..6], 16).ok()?;
            let rgb = format!("rgb({r}, {g}, {b})");
            return Some((
                rgb.clone(),
                format!("Color #{expanded} -> {rgb} · Press Enter to copy"),
            ));
        }
    }

    // Simple `<number> <unit>` or `<number><unit>` conversions
    let lower = trimmed.to_lowercase();
    let split_idx = lower.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))?;
    if split_idx == 0 {
        return None;
    }
    let num_str = lower[..split_idx].trim();
    let unit = lower[split_idx..].trim();
    let value: f64 = num_str.parse().ok()?;
    if !value.is_finite() {
        return None;
    }

    let (converted, target_unit, label) = match unit {
        "px" => (value / 16.0, "rem", "px -> rem (16px base)"),
        "rem" => (value * 16.0, "px", "rem -> px (16px base)"),
        "km" => (value * 0.621_371, "mi", "km -> miles"),
        "mi" | "mile" | "miles" => (value / 0.621_371, "km", "miles -> km"),
        "f" => ((value - 32.0) * 5.0 / 9.0, "°C", "Fahrenheit -> Celsius"),
        "c" => (value * 9.0 / 5.0 + 32.0, "°F", "Celsius -> Fahrenheit"),
        "gb" => (value * 1024.0, "MB", "GB -> MB (1024 base)"),
        "mb" => (value / 1024.0, "GB", "MB -> GB (1024 base)"),
        _ => return None,
    };

    let out = format!("{} {target_unit}", fmt_num(converted));
    Some((out, format!("{label} · Press Enter to copy")))
}

/// Evaluates natural-language percentage expressions such as:
/// - `20% off 150` -> `120`
/// - `15% of 800` -> `120`
/// - `20% on 150` / `20% + 150` -> `180`
/// - `150 + 20%` -> `180`
/// - `150 - 20%` -> `120`
pub fn eval_percentage_math(trimmed: &str) -> Option<(String, String)> {
    let lower = trimmed.trim().to_lowercase();
    let tokens: Vec<&str> = lower.split_whitespace().collect();
    if tokens.len() != 3 {
        return None;
    }

    if let Some(pct_s) = tokens[0].strip_suffix('%') {
        let pct: f64 = pct_s.parse().ok()?;
        let base: f64 = tokens[2].parse().ok()?;
        if !pct.is_finite() || !base.is_finite() {
            return None;
        }
        let delta = base * (pct / 100.0);
        let (result, desc) = match tokens[1] {
            "of" => (delta, format!("{}% of {}", fmt_num(pct), fmt_num(base))),
            "off" => (
                base - delta,
                format!(
                    "{}% off {} (-{})",
                    fmt_num(pct),
                    fmt_num(base),
                    fmt_num(delta)
                ),
            ),
            "on" | "plus" | "+" => (
                base + delta,
                format!(
                    "{}% on {} (+{})",
                    fmt_num(pct),
                    fmt_num(base),
                    fmt_num(delta)
                ),
            ),
            _ => return None,
        };
        let out = fmt_num(result);
        return Some((out, format!("{desc} · Press Enter to copy")));
    }

    if let Some(pct_s) = tokens[2].strip_suffix('%') {
        let base: f64 = tokens[0].parse().ok()?;
        let pct: f64 = pct_s.parse().ok()?;
        if !pct.is_finite() || !base.is_finite() {
            return None;
        }
        let delta = base * (pct / 100.0);
        let (result, desc) = match tokens[1] {
            "+" => (
                base + delta,
                format!(
                    "{} + {}% (+{})",
                    fmt_num(base),
                    fmt_num(pct),
                    fmt_num(delta)
                ),
            ),
            "-" => (
                base - delta,
                format!(
                    "{} - {}% (-{})",
                    fmt_num(base),
                    fmt_num(pct),
                    fmt_num(delta)
                ),
            ),
            _ => return None,
        };
        let out = fmt_num(result);
        return Some((out, format!("{desc} · Press Enter to copy")));
    }

    None
}

fn tz_offset_minutes(code: &str) -> Option<(i32, &'static str)> {
    match code.to_lowercase().as_str() {
        "utc" | "gmt" | "z" => Some((0, "UTC")),
        "wet" => Some((0, "WET")),
        "bst" => Some((60, "BST")),
        "cet" => Some((60, "CET")),
        "cest" => Some((120, "CEST")),
        "eet" => Some((120, "EET")),
        "eest" => Some((180, "EEST")),
        "msk" => Some((180, "MSK")),
        "gst" => Some((240, "GST")),
        "ist" => Some((330, "IST")),
        "bst+" | "bdt" => Some((360, "BDT")),
        "ict" | "wib" => Some((420, "ICT")),
        "cst_cn" | "sgt" | "hkt" | "awst" | "pht" => Some((480, "SGT")),
        "jst" | "kst" => Some((540, "JST")),
        "aest" => Some((600, "AEST")),
        "aedt" => Some((660, "AEDT")),
        "nzst" => Some((720, "NZST")),
        "nzdt" => Some((780, "NZDT")),
        "est" => Some((-300, "EST")),
        "edt" => Some((-240, "EDT")),
        "cst" => Some((-360, "CST")),
        "cdt" => Some((-300, "CDT")),
        "mst" => Some((-420, "MST")),
        "mdt" => Some((-360, "MDT")),
        "pst" => Some((-480, "PST")),
        "pdt" => Some((-420, "PDT")),
        "akst" => Some((-540, "AKST")),
        "hst" => Some((-600, "HST")),
        "brt" => Some((-180, "BRT")),
        _ => None,
    }
}

fn parse_clock_time(raw: &str) -> Option<(i32, i32)> {
    let lower = raw.trim().to_lowercase();
    let (time_part, ampm) = if let Some(t) = lower.strip_suffix("am") {
        (t.trim(), Some(false))
    } else if let Some(t) = lower.strip_suffix("pm") {
        (t.trim(), Some(true))
    } else {
        (lower.as_str(), None)
    };

    let (h_s, m_s) = if let Some(pair) = time_part.split_once(':') {
        pair
    } else {
        (time_part, "0")
    };

    let mut hour: i32 = h_s.parse().ok()?;
    let min: i32 = m_s.parse().ok()?;
    if !(0..=59).contains(&min) {
        return None;
    }

    match ampm {
        Some(false) => {
            if !(1..=12).contains(&hour) {
                return None;
            }
            if hour == 12 {
                hour = 0;
            }
        }
        Some(true) => {
            if !(1..=12).contains(&hour) {
                return None;
            }
            if hour != 12 {
                hour += 12;
            }
        }
        None => {
            if !(0..=23).contains(&hour) {
                return None;
            }
        }
    }

    Some((hour, min))
}

fn format_12h(total_minutes: i32) -> String {
    let hour24 = (total_minutes / 60).rem_euclid(24);
    let min = total_minutes.rem_euclid(60);
    let suffix = if hour24 >= 12 { "PM" } else { "AM" };
    let hour12 = match hour24 % 12 {
        0 => 12,
        h => h,
    };
    format!("{hour12}:{min:02} {suffix}")
}

/// Evaluates offline timezone conversions such as `3pm pst in ist` or `10:30am utc to est`.
pub fn eval_timezone_conversion(trimmed: &str) -> Option<(String, String)> {
    let lower = trimmed.trim().to_lowercase();
    let tokens: Vec<&str> = lower.split_whitespace().collect();
    if tokens.len() != 4 && tokens.len() != 5 {
        return None;
    }

    let (time_tok, from_tok, sep_tok, to_tok) = if tokens.len() == 4 {
        (tokens[0], tokens[1], tokens[2], tokens[3])
    } else {
        // Support `3 pm pst in ist`
        if tokens[1] != "am" && tokens[1] != "pm" {
            return None;
        }
        (tokens[0], tokens[2], tokens[3], tokens[4])
    };

    if sep_tok != "in" && sep_tok != "to" {
        return None;
    }

    let time_str = if tokens.len() == 5 {
        format!("{time_tok}{}", tokens[1])
    } else {
        time_tok.to_string()
    };

    let (h, m) = parse_clock_time(&time_str)?;
    let (from_off, from_name) = tz_offset_minutes(from_tok)?;
    let (to_off, to_name) = tz_offset_minutes(to_tok)?;

    let src_mins = h * 60 + m;
    let utc_mins = src_mins - from_off;
    let dst_mins = utc_mins + to_off;
    let day_shift = dst_mins.div_euclid(1440);
    let wrapped_dst = dst_mins.rem_euclid(1440);

    let day_note = match day_shift {
        0 => "",
        1 => " (+1 day)",
        -1 => " (-1 day)",
        _ => "",
    };

    let result = format!("{}{day_note} {to_name}", format_12h(wrapped_dst));
    let subtitle = format!(
        "{} {from_name} -> {to_name} (offline) · Press Enter to copy",
        format_12h(src_mins)
    );
    Some((result, subtitle))
}

/// Returns built-in dev/utility entries when the query matches `uuid`, `now`/`ts`, `b64 <text>`,
/// `b64d <text>`, percentage math, timezone conversion, unit/color conversions, or `hex`/`color`.
pub fn match_dev_utilities(trimmed: &str) -> Option<Vec<AppEntry>> {
    let lower = trimmed.to_lowercase();

    if let Some((result, subtitle)) = eval_percentage_math(trimmed) {
        return Some(vec![AppEntry {
            id: format!("dev:pct:{trimmed}"),
            name: result.clone(),
            subtitle,
            launch_target: result,
            entry_type: "dev_copy".to_string(),
            icon_png: None,
        }]);
    }

    if let Some((result, subtitle)) = eval_timezone_conversion(trimmed) {
        return Some(vec![AppEntry {
            id: format!("dev:tz:{trimmed}"),
            name: result.clone(),
            subtitle,
            launch_target: result,
            entry_type: "dev_copy".to_string(),
            icon_png: None,
        }]);
    }

    if let Some((result, subtitle)) = convert_unit_or_color(trimmed) {
        return Some(vec![AppEntry {
            id: format!("dev:conv:{trimmed}"),
            name: result.clone(),
            subtitle,
            launch_target: result,
            entry_type: "dev_copy".to_string(),
            icon_png: None,
        }]);
    }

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

    if lower == "b64d" || lower.starts_with("b64d ") {
        let raw = if trimmed.len() > 4 {
            trimmed[5..].trim().to_string()
        } else {
            String::new()
        };
        if raw.is_empty() {
            return Some(vec![AppEntry {
                id: "dev:b64d:empty".to_string(),
                name: "Decode Base64 text...".to_string(),
                subtitle: "Type Base64 after 'b64d ' to decode inline".to_string(),
                launch_target: String::new(),
                entry_type: "dev_copy".to_string(),
                icon_png: None,
            }]);
        }
        return match decode_base64(&raw).and_then(|bytes| {
            String::from_utf8(bytes).map_err(|_| "Decoded bytes are not valid UTF-8".to_string())
        }) {
            Ok(decoded) => Some(vec![AppEntry {
                id: "dev:b64d:result".to_string(),
                name: decoded.clone(),
                subtitle: "Decoded Base64 · Press Enter to copy".to_string(),
                launch_target: decoded,
                entry_type: "dev_copy".to_string(),
                icon_png: None,
            }]),
            Err(err) => Some(vec![AppEntry {
                id: "dev:b64d:err".to_string(),
                name: err,
                subtitle: "Check Base64 input and try again".to_string(),
                launch_target: String::new(),
                entry_type: "dev_copy".to_string(),
                icon_png: None,
            }]),
        };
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
        use crate::win_util::ScreenDcGuard;
        use std::time::Duration;
        use windows::Win32::Foundation::POINT;
        use windows::Win32::Graphics::Gdi::{GetDC, GetPixel};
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
                        let dc = ScreenDcGuard(hdc);
                        let colorref = unsafe { GetPixel(dc.0, pt.x, pt.y) };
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_round_trips_ascii_and_utf8() {
        for sample in ["", "f", "fo", "foo", "hello world", "CenRust ⚡"] {
            let encoded = encode_base64(sample.as_bytes());
            let decoded = decode_base64(&encoded).expect("valid base64 should decode");
            assert_eq!(String::from_utf8(decoded).unwrap(), sample);
        }
    }

    #[test]
    fn decode_base64_rejects_invalid_input() {
        assert!(decode_base64("abc").is_err());
        assert!(decode_base64("!!!!").is_err());
    }

    #[test]
    fn converts_hex_colors_to_rgb() {
        let (rgb, _) = convert_unit_or_color("#ff8a3d").expect("6-digit hex");
        assert_eq!(rgb, "rgb(255, 138, 61)");
        let (short, _) = convert_unit_or_color("#fff").expect("3-digit hex");
        assert_eq!(short, "rgb(255, 255, 255)");
        assert!(convert_unit_or_color("#12345").is_none());
    }

    #[test]
    fn converts_common_units() {
        assert_eq!(convert_unit_or_color("32px").unwrap().0, "2 rem");
        assert_eq!(convert_unit_or_color("2 rem").unwrap().0, "32 px");
        assert_eq!(convert_unit_or_color("32f").unwrap().0, "0 °C");
        assert_eq!(convert_unit_or_color("100c").unwrap().0, "212 °F");
        assert_eq!(convert_unit_or_color("2gb").unwrap().0, "2048 MB");
        assert_eq!(convert_unit_or_color("1024mb").unwrap().0, "1 GB");
        assert!(convert_unit_or_color("100 widgets").is_none());
    }

    #[test]
    fn evaluates_percentage_math() {
        assert_eq!(eval_percentage_math("20% off 150").unwrap().0, "120");
        assert_eq!(eval_percentage_math("15% of 800").unwrap().0, "120");
        assert_eq!(eval_percentage_math("20% on 150").unwrap().0, "180");
        assert_eq!(eval_percentage_math("150 + 20%").unwrap().0, "180");
        assert_eq!(eval_percentage_math("150 - 20%").unwrap().0, "120");
        assert!(eval_percentage_math("hello world").is_none());
    }

    #[test]
    fn converts_timezones_offline() {
        assert_eq!(
            eval_timezone_conversion("3pm pst in ist").unwrap().0,
            "4:30 AM (+1 day) IST"
        );
        assert_eq!(
            eval_timezone_conversion("10am utc in est").unwrap().0,
            "5:00 AM EST"
        );
        assert_eq!(
            eval_timezone_conversion("14:30 cet to jst").unwrap().0,
            "10:30 PM JST"
        );
        assert!(eval_timezone_conversion("3pm xyz in ist").is_none());
    }
}
