use std::path::Path;

#[cfg(windows)]
pub fn is_process_elevated() -> bool {
    use std::mem::size_of;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{
        GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    struct HandleGuard(HANDLE);
    impl Drop for HandleGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let guard = HandleGuard(token);
        let mut elevation = TOKEN_ELEVATION::default();
        let mut ret_len = 0u32;
        if GetTokenInformation(
            guard.0,
            TokenElevation,
            Some(&mut elevation as *mut _ as *mut _),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        )
        .is_ok()
        {
            elevation.TokenIsElevated != 0
        } else {
            false
        }
    }
}

#[cfg(not(windows))]
pub fn is_process_elevated() -> bool {
    false
}

/// Launches a target elevated using Win32 `ShellExecuteW` with the `"runas"` verb.
/// Returns `Ok(true)` if launched, `Ok(false)` if the user canceled the UAC prompt.
#[cfg(windows)]
pub fn launch_elevated(target: &str, args: Option<&str>) -> Result<bool, String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Foundation::{ERROR_CANCELLED, GetLastError};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::PCWSTR;

    fn wide_null(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    let verb = wide_null("runas");
    let file = wide_null(target);
    let params = args.map(wide_null);

    let res = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(file.as_ptr()),
            params
                .as_ref()
                .map_or(PCWSTR::null(), |p| PCWSTR(p.as_ptr())),
            None,
            SW_SHOWNORMAL,
        )
    };

    let code = res.0 as isize;
    if code > 32 {
        return Ok(true);
    }

    let last_err = unsafe { GetLastError() };
    // SE_ERR_ACCESSDENIED (5) or ERROR_CANCELLED (1223) when user cancels UAC.
    if code == 5 || last_err == ERROR_CANCELLED {
        return Ok(false);
    }

    Err(format!(
        "Could not elevate '{target}' (ShellExecuteW code {code}, err {})",
        last_err.0
    ))
}

#[cfg(not(windows))]
pub fn launch_elevated(target: &str, _args: Option<&str>) -> Result<bool, String> {
    Err(format!(
        "Elevation for '{target}' is only supported on Windows"
    ))
}

pub fn restart_as_admin() -> Result<bool, String> {
    let exe =
        std::env::current_exe().map_err(|err| format!("Could not find current exe: {err}"))?;
    launch_elevated(&exe.to_string_lossy(), None)
}

pub fn open_terminal_admin() -> Result<bool, String> {
    match launch_elevated("wt.exe", None) {
        Ok(res) => Ok(res),
        Err(_) => launch_elevated("powershell.exe", None),
    }
}

pub fn has_filesystem_path(target: &str) -> bool {
    let trimmed = target.trim();
    if trimmed.is_empty()
        || trimmed.starts_with("shell:")
        || trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("ms-")
        || trimmed.starts_with("windowsdefender:")
    {
        return false;
    }
    Path::new(trimmed).exists()
}
