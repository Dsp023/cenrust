use std::fs;
use std::path::PathBuf;

/// Returns `%LocalAppData%\Cenrust\icon-cache\`, creating it if needed.
pub fn icon_cache_dir() -> Option<PathBuf> {
    let local_app_data = std::env::var_os("LOCALAPPDATA")?;
    let dir = PathBuf::from(local_app_data).join("Cenrust").join("icon-cache");
    if !dir.exists() {
        fs::create_dir_all(&dir).ok()?;
    }
    Some(dir)
}

pub fn count_cached_icons() -> usize {
    icon_cache_dir()
        .and_then(|dir| fs::read_dir(dir).ok())
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter(|e| e.path().extension().is_some_and(|ext| ext.eq_ignore_ascii_case("png")))
                .count()
        })
        .unwrap_or(0)
}

pub fn clear_cached_icons() -> Result<usize, String> {
    let Some(dir) = icon_cache_dir() else {
        return Ok(0);
    };
    let mut removed = 0usize;
    let entries = fs::read_dir(&dir)
        .map_err(|err| format!("Failed to read icon cache directory: {err}"))?;
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.is_file() && fs::remove_file(&path).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}

/// Deterministic FNV-1a 64-bit hash used to key cached PNG filenames by launch target.
fn hash_target_key(target: &str) -> String {
    const FNV_OFFSET: u64 = 0xcbf29ce484222325;
    const FNV_PRIME: u64 = 0x100000001b3;

    let mut hash = FNV_OFFSET;
    // Versioned prefix ensures upgraded arrow-free 48x48 icons replace older cached PNGs.
    for byte in format!("v2:{}", target.to_lowercase()).as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    format!("{hash:016x}")
}

/// Standard RFC 4648 base64 encoder with padding.
fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);

    for chunk in input.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = if chunk.len() > 1 { u32::from(chunk[1]) } else { 0 };
        let b2 = if chunk.len() > 2 { u32::from(chunk[2]) } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }

    out
}

fn png_bytes_to_data_url(bytes: &[u8]) -> String {
    format!("data:image/png;base64,{}", encode_base64(bytes))
}

/// Loads a cached icon data URL if present, otherwise extracts the native Windows icon,
/// writes it to `%LocalAppData%\Cenrust\icon-cache\`, and returns it as a PNG data URL.
pub fn get_or_extract_icon(launch_target: &str) -> Option<String> {
    let trimmed = launch_target.trim();
    if trimmed.is_empty() {
        return None;
    }

    let cache_path = icon_cache_dir().map(|dir| dir.join(format!("{}.png", hash_target_key(trimmed))));

    if let Some(ref path) = cache_path {
        if path.exists() {
            if let Ok(bytes) = fs::read(path) {
                if !bytes.is_empty() {
                    return Some(png_bytes_to_data_url(&bytes));
                }
            }
        }
    }

    let png_bytes = extract_icon_png(trimmed)?;

    if let Some(ref path) = cache_path {
        let _ = fs::write(path, &png_bytes);
    }

    Some(png_bytes_to_data_url(&png_bytes))
}

#[cfg(windows)]
pub struct ComGuard {
    should_uninit: bool,
}

#[cfg(windows)]
impl ComGuard {
    pub fn init_sta() -> Self {
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        Self {
            should_uninit: hr.is_ok(),
        }
    }
}

#[cfg(windows)]
impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            unsafe {
                windows::Win32::System::Com::CoUninitialize();
            }
        }
    }
}

#[cfg(not(windows))]
pub struct ComGuard;

#[cfg(not(windows))]
impl ComGuard {
    pub fn init_sta() -> Self {
        Self
    }
}

#[cfg(windows)]
fn extract_icon_png(target: &str) -> Option<Vec<u8>> {
    // Prefer IShellItemImageFactory (SIIGBF_ICONONLY, 48x48) for all targets because it
    // yields crisp icons without the Windows shortcut arrow overlay on `.lnk` files.
    if let Some(png) = extract_shell_item_icon_png(target) {
        return Some(png);
    }

    if !target.starts_with("shell:") {
        return extract_file_icon_png(target);
    }

    None
}

#[cfg(not(windows))]
fn extract_icon_png(_target: &str) -> Option<Vec<u8>> {
    None
}

#[cfg(windows)]
mod win_gdi {
    use image::{ImageBuffer, ImageFormat, Rgba};
    use std::ffi::OsStr;
    use std::io::Cursor;
    use std::mem::size_of;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::SIZE;
    use windows::Win32::Graphics::Gdi::{
        DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ,
    };
    use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
    use windows::Win32::UI::Shell::{
        IShellItemImageFactory, SHCreateItemFromParsingName, SHGetFileInfoW, SHFILEINFOW,
        SHGFI_ICON, SHGFI_LARGEICON, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY, SIIGBF_RESIZETOFIT,
    };
    use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};

    struct ScreenDcGuard(HDC);

    impl ScreenDcGuard {
        fn get() -> Option<Self> {
            let hdc = unsafe { GetDC(None) };
            if hdc.is_invalid() {
                None
            } else {
                Some(Self(hdc))
            }
        }
    }

    impl Drop for ScreenDcGuard {
        fn drop(&mut self) {
            unsafe {
                ReleaseDC(None, self.0);
            }
        }
    }

    struct BitmapGuard(HBITMAP);

    impl Drop for BitmapGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                unsafe {
                    let _ = DeleteObject(HGDIOBJ(self.0.0));
                }
            }
        }
    }

    struct IconGuard(HICON);

    impl Drop for IconGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                unsafe {
                    let _ = DestroyIcon(self.0);
                }
            }
        }
    }

    fn wide_null(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    fn read_bitmap_bgra(hdc: HDC, hbitmap: HBITMAP) -> Option<(u32, u32, Vec<u8>)> {
        let mut bm = BITMAP::default();
        let got = unsafe {
            GetObjectW(
                HGDIOBJ(hbitmap.0),
                size_of::<BITMAP>() as i32,
                Some(&mut bm as *mut BITMAP as *mut _),
            )
        };
        if got == 0 || bm.bmWidth <= 0 || bm.bmHeight <= 0 {
            return None;
        }

        let width = bm.bmWidth as u32;
        let height = bm.bmHeight as u32;

        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                // Negative height requests a top-down DIB.
                biHeight: -(height as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bgra = vec![0u8; (width as usize) * (height as usize) * 4];
        let lines = unsafe {
            GetDIBits(
                hdc,
                hbitmap,
                0,
                height,
                Some(bgra.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            )
        };

        if lines == 0 {
            return None;
        }

        Some((width, height, bgra))
    }

    fn bgra_to_png(width: u32, height: u32, mut pixels: Vec<u8>, mask_bgra: Option<&[u8]>) -> Option<Vec<u8>> {
        let has_alpha = pixels.chunks_exact(4).any(|px| px[3] != 0);

        if !has_alpha {
            if let Some(mask) = mask_bgra {
                if mask.len() == pixels.len() {
                    // Legacy icons store transparency in the AND mask (black = opaque, white = transparent).
                    for (px, mpx) in pixels.chunks_exact_mut(4).zip(mask.chunks_exact(4)) {
                        px[3] = if mpx[0] == 0 && mpx[1] == 0 && mpx[2] == 0 {
                            255
                        } else {
                            0
                        };
                    }
                } else {
                    for px in pixels.chunks_exact_mut(4) {
                        px[3] = 255;
                    }
                }
            } else {
                for px in pixels.chunks_exact_mut(4) {
                    px[3] = 255;
                }
            }
        } else {
            // Check if the bitmap appears to use premultiplied alpha.
            let seems_premultiplied = pixels
                .chunks_exact(4)
                .all(|px| px[0] <= px[3] && px[1] <= px[3] && px[2] <= px[3]);
            if seems_premultiplied {
                for px in pixels.chunks_exact_mut(4) {
                    let a = px[3];
                    if a > 0 && a < 255 {
                        px[0] = ((u16::from(px[0]) * 255) / u16::from(a)).min(255) as u8;
                        px[1] = ((u16::from(px[1]) * 255) / u16::from(a)).min(255) as u8;
                        px[2] = ((u16::from(px[2]) * 255) / u16::from(a)).min(255) as u8;
                    }
                }
            }
        }

        // Convert BGRA -> RGBA in place.
        for px in pixels.chunks_exact_mut(4) {
            px.swap(0, 2);
        }

        let img = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_raw(width, height, pixels)?;
        let mut cursor = Cursor::new(Vec::new());
        img.write_to(&mut cursor, ImageFormat::Png).ok()?;
        Some(cursor.into_inner())
    }

    fn hicon_to_png(hicon: HICON) -> Option<Vec<u8>> {
        let _icon_guard = IconGuard(hicon);

        let mut icon_info = ICONINFO::default();
        unsafe {
            GetIconInfo(hicon, &mut icon_info).ok()?;
        }

        let color_guard = BitmapGuard(icon_info.hbmColor);
        let mask_guard = BitmapGuard(icon_info.hbmMask);

        let hdc = ScreenDcGuard::get()?;
        if !color_guard.0.is_invalid() {
            let (width, height, color_bgra) = read_bitmap_bgra(hdc.0, color_guard.0)?;
            let mask_bgra = if !mask_guard.0.is_invalid() {
                read_bitmap_bgra(hdc.0, mask_guard.0).map(|(_, _, b)| b)
            } else {
                None
            };
            bgra_to_png(width, height, color_bgra, mask_bgra.as_deref())
        } else {
            None
        }
    }

    pub fn extract_file_icon_png(path: &str) -> Option<Vec<u8>> {
        let wide_path = wide_null(path);
        let mut file_info = SHFILEINFOW::default();

        let result = unsafe {
            SHGetFileInfoW(
                PCWSTR(wide_path.as_ptr()),
                FILE_FLAGS_AND_ATTRIBUTES(0),
                Some(&mut file_info),
                size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_LARGEICON,
            )
        };

        if result == 0 || file_info.hIcon.is_invalid() {
            return None;
        }

        hicon_to_png(file_info.hIcon)
    }

    pub fn extract_shell_item_icon_png(parsing_name: &str) -> Option<Vec<u8>> {
        let wide_name = wide_null(parsing_name);
        let factory: IShellItemImageFactory =
            unsafe { SHCreateItemFromParsingName(PCWSTR(wide_name.as_ptr()), None).ok()? };

        let size = SIZE { cx: 48, cy: 48 };
        let hbitmap = unsafe {
            factory
                .GetImage(size, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK)
                .or_else(|_| factory.GetImage(size, SIIGBF_RESIZETOFIT))
                .ok()?
        };

        let bm_guard = BitmapGuard(hbitmap);
        let hdc = ScreenDcGuard::get()?;
        let (width, height, bgra) = read_bitmap_bgra(hdc.0, bm_guard.0)?;
        bgra_to_png(width, height, bgra, None)
    }
}

#[cfg(windows)]
use win_gdi::{extract_file_icon_png, extract_shell_item_icon_png};
