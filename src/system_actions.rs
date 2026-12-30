use crate::indexer::AppEntry;

#[derive(Clone, Copy)]
pub struct BuiltinAction {
    pub id: &'static str,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub launch_target: &'static str,
    pub entry_type: &'static str,
    pub keywords: &'static [&'static str],
}

pub const BUILTIN_ACTIONS: &[BuiltinAction] = &[
    BuiltinAction {
        id: "sys:lock",
        name: "Lock Screen",
        subtitle: "Lock your Windows session",
        launch_target: "lock",
        entry_type: "system_action",
        keywords: &["lock", "screen", "win+l", "sign out"],
    },
    BuiltinAction {
        id: "sys:sleep",
        name: "Sleep",
        subtitle: "Put the PC to sleep",
        launch_target: "sleep",
        entry_type: "system_action",
        keywords: &["sleep", "suspend", "hibernate", "standby"],
    },
    BuiltinAction {
        id: "sys:restart",
        name: "Restart PC",
        subtitle: "Reboot Windows (asks for confirmation)",
        launch_target: "restart",
        entry_type: "system_action_confirm",
        keywords: &["restart", "reboot", "reset", "power"],
    },
    BuiltinAction {
        id: "sys:shutdown",
        name: "Shut Down PC",
        subtitle: "Power off Windows (asks for confirmation)",
        launch_target: "shutdown",
        entry_type: "system_action_confirm",
        keywords: &["shutdown", "shut down", "power off", "turn off"],
    },
    BuiltinAction {
        id: "sys:recycle",
        name: "Empty Recycle Bin",
        subtitle: "Permanently delete items in the Recycle Bin",
        launch_target: "empty_recycle_bin",
        entry_type: "system_action",
        keywords: &["empty", "recycle", "bin", "trash", "clean"],
    },
    BuiltinAction {
        id: "sys:settings",
        name: "Settings",
        subtitle: "Open Windows Settings",
        launch_target: "ms-settings:",
        entry_type: "system_shortcut",
        keywords: &["settings", "preferences", "system", "config"],
    },
    BuiltinAction {
        id: "sys:taskmgr",
        name: "Task Manager",
        subtitle: "Open Windows Task Manager",
        launch_target: "taskmgr.exe",
        entry_type: "system_shortcut",
        keywords: &["task manager", "taskmgr", "processes", "cpu", "memory"],
    },
    BuiltinAction {
        id: "sys:control",
        name: "Control Panel",
        subtitle: "Open Windows Control Panel",
        launch_target: "control.exe",
        entry_type: "system_shortcut",
        keywords: &["control panel", "settings", "legacy"],
    },
    BuiltinAction {
        id: "sys:security",
        name: "Windows Security",
        subtitle: "Open Windows Defender & Security Center",
        launch_target: "windowsdefender:",
        entry_type: "system_shortcut",
        keywords: &["security", "defender", "antivirus", "firewall", "virus"],
    },
    BuiltinAction {
        id: "sys:cenrust-settings",
        name: "Cenrust Settings",
        subtitle: "Configure hotkeys, theme, search folders, and index",
        launch_target: "settings",
        entry_type: "action",
        keywords: &[
            "cenrust settings",
            "cenrust preferences",
            "preferences",
            "config",
            "hotkey",
            "theme",
        ],
    },
];

impl BuiltinAction {
    pub fn to_app_entry(&self) -> AppEntry {
        AppEntry {
            id: self.id.to_string(),
            name: self.name.to_string(),
            subtitle: self.subtitle.to_string(),
            launch_target: self.launch_target.to_string(),
            entry_type: self.entry_type.to_string(),
            icon_png: None,
        }
    }
}

#[cfg(windows)]
pub fn execute_system_action(action: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use windows::Win32::UI::Shell::{SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHEmptyRecycleBinW};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    match action {
        "lock" => {
            Command::new("rundll32.exe")
                .args(["user32.dll,LockWorkStation"])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|err| format!("Failed to lock screen: {err}"))?;
            Ok(())
        }
        "sleep" => {
            Command::new("rundll32.exe")
                .args(["powrprof.dll,SetSuspendState", "0,1,0"])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|err| format!("Failed to put PC to sleep: {err}"))?;
            Ok(())
        }
        "restart" => {
            Command::new("shutdown")
                .args(["/r", "/t", "0"])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|err| format!("Failed to restart PC: {err}"))?;
            Ok(())
        }
        "shutdown" => {
            Command::new("shutdown")
                .args(["/s", "/t", "0"])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|err| format!("Failed to shut down PC: {err}"))?;
            Ok(())
        }
        "empty_recycle_bin" => {
            let res = unsafe {
                SHEmptyRecycleBinW(None, None, SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI)
            };
            match res {
                Ok(()) => Ok(()),
                // E_UNEXPECTED (0x8000FFFF) is commonly returned when the Recycle Bin is already empty.
                Err(err) if err.code().0 as u32 == 0x8000_FFFF => Ok(()),
                Err(err) => Err(format!("SHEmptyRecycleBinW failed: {err}")),
            }
        }
        other => Err(format!("Unknown system action: {other}")),
    }
}

#[cfg(not(windows))]
pub fn execute_system_action(action: &str) -> Result<(), String> {
    Err(format!(
        "System action '{action}' is only supported on Windows"
    ))
}
