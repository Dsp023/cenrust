use crate::theme::{Appearance, RowDensity, ThemePreset, parse_hex_color};
use auto_launch::{AutoLaunch, AutoLaunchBuilder, WindowsEnableMode};
use global_hotkey::hotkey::HotKey;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

pub const DEFAULT_TOGGLE_HOTKEY: &str = "Alt+Space";
pub const DEFAULT_CLIPBOARD_HOTKEY: &str = "Alt+V";
pub const DEFAULT_MAX_RESULTS: usize = 8;
pub const DEFAULT_WINDOW_WIDTH: f32 = 640.0;
pub const DEFAULT_CORNER_RADIUS: u8 = 12;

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

fn default_window_width() -> u16 {
    DEFAULT_WINDOW_WIDTH as u16
}

fn default_corner_radius() -> u8 {
    DEFAULT_CORNER_RADIUS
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
    #[serde(default)]
    pub clear_query_on_hide: bool,
    #[serde(default)]
    pub pause_clipboard_capture: bool,
    #[serde(default = "default_max_results")]
    pub max_results: usize,
    #[serde(default)]
    pub appearance: Appearance,
    #[serde(default)]
    pub theme_preset: Option<ThemePreset>,
    #[serde(default)]
    pub custom_accent_hex: Option<String>,
    #[serde(default)]
    pub row_density: RowDensity,
    #[serde(default = "default_window_width")]
    pub window_width: u16,
    #[serde(default = "default_corner_radius")]
    pub corner_radius: u8,
    #[serde(default = "default_true")]
    pub show_footer_hints: bool,
    #[serde(default = "default_true")]
    pub show_row_badges: bool,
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
            clear_query_on_hide: false,
            pause_clipboard_capture: false,
            max_results: DEFAULT_MAX_RESULTS,
            appearance: Appearance::System,
            theme_preset: Some(ThemePreset::Ferrite),
            custom_accent_hex: None,
            row_density: RowDensity::Comfortable,
            window_width: default_window_width(),
            corner_radius: DEFAULT_CORNER_RADIUS,
            show_footer_hints: true,
            show_row_badges: true,
            file_manager: FileManager::Explorer,
            rustyfiles_path: None,
            extra_search_dirs: Vec::new(),
            excluded_dirs: default_excluded_dirs(),
        }
    }
}

impl CenrustSettings {
    pub fn effective_theme_preset(&self) -> ThemePreset {
        self.theme_preset
            .unwrap_or_else(|| ThemePreset::from_legacy(self.appearance))
    }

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
        self.window_width = self.window_width.clamp(520, 820);
        self.corner_radius = self.corner_radius.clamp(0, 16);
        if self.theme_preset.is_none() {
            self.theme_preset = Some(ThemePreset::from_legacy(self.appearance));
        }
        self.custom_accent_hex = self
            .custom_accent_hex
            .as_ref()
            .map(|s| s.trim().to_string())
            .filter(|s| parse_hex_color(s).is_some())
            .map(|s| {
                let raw = s.strip_prefix('#').unwrap_or(&s);
                format!("#{}", raw.to_ascii_uppercase())
            });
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_default_and_toml_roundtrip() {
        let original = CenrustSettings::default();
        let serialized = toml::to_string_pretty(&original).expect("serialize settings");
        let parsed: CenrustSettings = toml::from_str(&serialized).expect("deserialize settings");
        assert_eq!(parsed.window_width, original.window_width);
        assert_eq!(parsed.corner_radius, original.corner_radius);
        assert_eq!(parsed.max_results, original.max_results);
        assert_eq!(parsed.theme_preset, original.theme_preset);
        assert_eq!(parsed.row_density, original.row_density);
    }

    #[test]
    fn parse_hotkey_accepts_valid_and_rejects_invalid() {
        assert!(parse_hotkey("Alt+Space", "Toggle").is_ok());
        assert!(parse_hotkey("Ctrl+Shift+K", "Clipboard").is_ok());
        assert!(parse_hotkey("NotAKey+Bogus", "Bad").is_err());
    }
}
