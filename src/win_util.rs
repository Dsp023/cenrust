//! Shared Win32 RAII guards and string conversion helpers.

#[cfg(windows)]
use std::ffi::OsStr;
#[cfg(windows)]
use std::os::windows::ffi::OsStrExt;
#[cfg(windows)]
use windows::Win32::Foundation::{CloseHandle, HANDLE};
#[cfg(windows)]
use windows::Win32::Graphics::Gdi::{HDC, ReleaseDC};
#[cfg(windows)]
use windows::Win32::System::Registry::{HKEY, RegCloseKey};

/// Encodes a UTF-8 string slice as a null-terminated UTF-16 buffer for Win32 `*W` APIs.
#[cfg(windows)]
pub fn wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

/// RAII wrapper that closes a Win32 `HANDLE` on drop.
#[cfg(windows)]
pub struct HandleGuard(pub HANDLE);

#[cfg(windows)]
impl Drop for HandleGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `HandleGuard` owns a valid Win32 handle obtained from an API
            // that transfers ownership to the caller (e.g. `OpenProcess`, `OpenProcessToken`).
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

/// RAII wrapper that closes a Win32 registry `HKEY` on drop.
#[cfg(windows)]
pub struct RegKeyGuard(pub HKEY);

#[cfg(windows)]
impl Drop for RegKeyGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `RegKeyGuard` owns a registry handle returned by `RegOpenKeyExW`.
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }
}

/// RAII wrapper that releases a screen device context (`GetDC(None)`) on drop.
#[cfg(windows)]
pub struct ScreenDcGuard(pub HDC);

#[cfg(windows)]
impl Drop for ScreenDcGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `ScreenDcGuard` owns a screen DC acquired via `GetDC(None)`.
            unsafe {
                ReleaseDC(None, self.0);
            }
        }
    }
}
