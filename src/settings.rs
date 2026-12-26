use crate::theme::Appearance;
use auto_launch::{AutoLaunch, AutoLaunchBuilder, WindowsEnableMode};
use global_hotkey::hotkey::HotKey;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

pub const DEFAULT_TOGGLE_HOTKEY: &str = "Alt+Space";
pub const DEFAULT_CLIPBOARD_HOTKEY: &str = "Alt+V";
pub const DEFAULT_MAX_RESULTS: usize = 8;

pub fn default_excluded_dirs() -> Vec<String> {
    vec![
        "node_modules".to_string(),
        ".git".to_string(),
        "target".to_string(),
        ".next".to_string(),
        "dist".to_string(),
        "build".to_string(),
        "__pycache__".to_string(),
    ]
}

fn default_toggle_hotkey() -> String {
    DEFAULT_TOGGLE_HOTKEY.to_string()
}

fn default_clipboard_hotkey() -> String {
    DEFAULT_CLIPBOARD_HOTKEY.to_string()
}

fn default_true() -> bool {
    true
}

fn default_max_results() -> usize {
    DEFAULT_MAX_RESULTS
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum FileManager {
    #[default]
    Explorer,
    Rustyfiles,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct CenrustSettings {
    #[serde(default = "default_toggle_hotkey")]
    pub toggle_hotkey: String,
    #[serde(default = "default_clipboard_hotkey")]
    pub clipboard_hotkey: String,
    pub launch_at_startup: bool,
    #[serde(default = "default_true")]
    pub hide_on_blur: bool,
    #[serde(default = "default_max_results")]
    pub max_results: usize,
    #[serde(default)]
    pub appearance: Appearance,
    #[serde(default)]
    pub file_manager: FileManager,
    #[serde(default)]
    pub rustyfiles_path: Option<String>,
    pub extra_search_dirs: Vec<String>,
    #[serde(default = "default_excluded_dirs")]
    pub excluded_dirs: Vec<String>,
}

impl Default for CenrustSettings {
    fn default() -> Self {
        Self {
            toggle_hotkey: default_toggle_hotkey(),
            clipboard_hotkey: default_clipboard_hotkey(),
            launch_at_startup: false,
            hide_on_blur: true,
            max_results: DEFAULT_MAX_RESULTS,
            appearance: Appearance::System,
            file_manager: FileManager::Explorer,
            rustyfiles_path: None,
            extra_search_dirs: Vec::new(),
            excluded_dirs: default_excluded_dirs(),
        }
    }
}

impl CenrustSettings {
    pub fn sanitize(&mut self) {
        self.toggle_hotkey = self.toggle_hotkey.trim().to_string();
        if self.toggle_hotkey.is_empty() {
            self.toggle_hotkey = default_toggle_hotkey();
        }
        self.clipboard_hotkey = self.clipboard_hotkey.trim().to_string();
        if self.clipboard_hotkey.is_empty() {
            self.clipboard_hotkey = default_clipboard_hotkey();
        }
        self.max_results = self.max_results.clamp(3, 15);
        self.rustyfiles_path = self
            .rustyfiles_path
            .as_ref()
            .map(|s| s.trim().trim_matches('"').to_string())
            .filter(|s| !s.is_empty());
        self.extra_search_dirs = self
            .extra_search_dirs
            .iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        self.excluded_dirs = self
            .excluded_dirs
            .iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
    }
}

pub fn config_dir() -> Option<PathBuf> {
    let app_data = std::env::var_os("APPDATA")?;
    let dir = PathBuf::from(app_data).join("cenrust");
    if !dir.exists() {
        fs::create_dir_all(&dir).ok()?;
    }
    Some(dir)
}

pub fn config_file_path() -> Option<PathBuf> {
    Some(config_dir()?.join("config.json"))
}

pub fn local_cache_dir() -> Option<PathBuf> {
    let local_app_data = std::env::var_os("LOCALAPPDATA")?;
    let dir = PathBuf::from(local_app_data).join("Cenrust");
    if !dir.exists() {
        fs::create_dir_all(&dir).ok()?;
    }
    Some(dir)
}

pub fn load_settings() -> CenrustSettings {
    let mut settings = config_file_path()
        .and_then(|path| fs::read_to_string(path).ok())
        .and_then(|raw| serde_json::from_str::<CenrustSettings>(&raw).ok())
        .unwrap_or_default();
    settings.sanitize();
    settings
}

pub fn save_settings_to_disk(settings: &CenrustSettings) -> Result<(), String> {
    let path =
        config_file_path().ok_or_else(|| "Could not resolve %APPDATA%\\cenrust".to_string())?;
    let json = serde_json::to_string_pretty(settings)
        .map_err(|err| format!("Failed to serialize settings: {err}"))?;
    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, json).map_err(|err| format!("Failed to write settings file: {err}"))?;
    fs::rename(&tmp_path, &path)
        .map_err(|err| format!("Failed to finalize settings file: {err}"))?;
    Ok(())
}

pub fn parse_hotkey(raw: &str, label: &str) -> Result<HotKey, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(format!("{label} cannot be empty."));
    }
    trimmed.parse::<HotKey>().map_err(|err| {
        format!(
            "Invalid {label} '{trimmed}': {err}. Try combinations like 'Alt+Space' or 'Ctrl+Shift+K'."
        )
    })
}

pub fn build_auto_launch() -> Option<AutoLaunch> {
    let exe_path = std::env::current_exe().ok()?;
    let exe_str = exe_path.to_str()?;
    AutoLaunchBuilder::new()
        .set_app_name("Cenrust")
        .set_app_path(exe_str)
        .set_args(&["--startup"])
        .set_windows_enable_mode(WindowsEnableMode::CurrentUser)
        .build()
        .ok()
}

pub fn is_autostart_enabled() -> bool {
    build_auto_launch()
        .and_then(|al| al.is_enabled().ok())
        .unwrap_or(false)
}

pub fn set_autostart_enabled(enabled: bool) -> Result<(), String> {
    let al = build_auto_launch().ok_or_else(|| "Could not configure autostart".to_string())?;
    if enabled {
        al.enable()
            .map_err(|err| format!("Failed to enable Windows startup: {err}"))
    } else {
        al.disable()
            .map_err(|err| format!("Failed to disable Windows startup: {err}"))
    }
}
