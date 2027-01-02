use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke};
use serde::{Deserialize, Serialize};
use std::fs;
use std::sync::Arc;

/// Legacy 3-way appearance enum kept for seamless migration from v0.1.0 `config.json`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    Light,
    Dark,
    #[default]
    System,
}

/// Original CenRust theme presets.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreset {
    #[default]
    SystemAuto,
    Obsidian,
    MicaGlass,
    Ferrite,
    PaperLight,
    Frost,
}

impl ThemePreset {
    pub const ALL: &'static [ThemePreset] = &[
        ThemePreset::SystemAuto,
        ThemePreset::Obsidian,
        ThemePreset::MicaGlass,
        ThemePreset::Ferrite,
        ThemePreset::PaperLight,
        ThemePreset::Frost,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ThemePreset::SystemAuto => "System",
            ThemePreset::Obsidian => "Obsidian",
            ThemePreset::MicaGlass => "Mica Glass",
            ThemePreset::Ferrite => "Ferrite",
            ThemePreset::PaperLight => "Paper Light",
            ThemePreset::Frost => "Frost",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            ThemePreset::SystemAuto => "Follows Windows light or dark mode",
            ThemePreset::Obsidian => "Deep neutral dark with crisp contrast",
            ThemePreset::MicaGlass => "Translucent frosted dark glass surface",
            ThemePreset::Ferrite => "Warm dark slate with copper-orange accent",
            ThemePreset::PaperLight => "Clean daylight paper surface",
            ThemePreset::Frost => "Cool translucent light frost surface",
        }
    }

    pub fn from_legacy(appearance: Appearance) -> Self {
        match appearance {
            Appearance::Light => ThemePreset::PaperLight,
            Appearance::Dark => ThemePreset::Obsidian,
            Appearance::System => ThemePreset::SystemAuto,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum RowDensity {
    Compact,
    #[default]
    Comfortable,
}

impl RowDensity {
    pub fn row_height(self) -> f32 {
        match self {
            RowDensity::Compact => 36.0,
            RowDensity::Comfortable => 44.0,
        }
    }
}

/// Built-in accent color presets (original CenRust palette).
pub const ACCENT_PRESETS: &[(&str, &str)] = &[
    ("Ferrite", "#FF8A3D"),
    ("Cobalt", "#4F8CFF"),
    ("Emerald", "#22C55E"),
    ("Amber", "#F59E0B"),
    ("Rose", "#F43F5E"),
    ("Slate", "#94A3B8"),
];

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub is_dark: bool,
    pub bg: Color32,
    pub line: Color32,
    pub sel: Color32,
    pub sel_border: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub selection_bg: Color32,
    pub keycap_bg: Color32,
    pub keycap_border: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub section_header: Color32,
    pub icon_stroke: Color32,
    pub danger: Color32,
    pub ok: Color32,
    pub settings_bg: Color32,
    pub settings_sidebar: Color32,
    pub settings_card: Color32,
    pub settings_selected: Color32,
    pub settings_switch_off: Color32,
}

/// Parses `#RRGGBB` or `RRGGBB` into a `Color32`.
pub fn parse_hex_color(raw: &str) -> Option<Color32> {
    let hex = raw.trim().strip_prefix('#').unwrap_or(raw.trim());
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(Color32::from_rgb(r, g, b))
}

/// Picks crisp readable foreground text color on top of an accent fill.
pub fn contrast_text_on(bg: Color32) -> Color32 {
    let luma = 0.299 * f32::from(bg.r()) + 0.587 * f32::from(bg.g()) + 0.114 * f32::from(bg.b());
    if luma > 150.0 {
        Color32::from_rgb(0x16, 0x16, 0x17)
    } else {
        Color32::WHITE
    }
}

pub fn paper_light_palette() -> Palette {
    let accent = Color32::from_rgb(0xB8, 0x47, 0x00);
    Palette {
        is_dark: false,
        bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
        line: Color32::from_rgb(0xE2, 0xE2, 0xE4),
        sel: Color32::from_rgb(0xEF, 0xEF, 0xF1),
        sel_border: Color32::from_rgb(0xDA, 0xDA, 0xDF),
        accent,
        on_accent: contrast_text_on(accent),
        selection_bg: Color32::from_rgba_unmultiplied(20, 22, 28, 24),
        keycap_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 165),
        keycap_border: Color32::from_rgba_unmultiplied(20, 22, 28, 28),
        text_primary: Color32::from_rgb(0x18, 0x18, 0x1A),
        text_muted: Color32::from_rgb(0x66, 0x66, 0x6B),
        section_header: Color32::from_rgb(0x73, 0x73, 0x78),
        icon_stroke: Color32::from_rgb(0x23, 0x26, 0x2E),
        danger: Color32::from_rgb(0xDC, 0x26, 0x26),
        ok: Color32::from_rgb(0x15, 0x80, 0x3D),
        settings_bg: Color32::from_rgb(0xF4, 0xF4, 0xF5),
        settings_sidebar: Color32::from_rgb(0xEA, 0xEA, 0xEC),
        settings_card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
        settings_selected: Color32::from_rgb(0xE0, 0xE0, 0xE3),
        settings_switch_off: Color32::from_rgb(0xC4, 0xC4, 0xC9),
    }
}

pub fn frost_palette() -> Palette {
    let accent = Color32::from_rgb(0x1D, 0x6F, 0xD1);
    Palette {
        is_dark: false,
        bg: Color32::from_rgba_unmultiplied(0xF0, 0xF5, 0xFA, 236),
        line: Color32::from_rgba_unmultiplied(0xC8, 0xD6, 0xE5, 210),
        sel: Color32::from_rgba_unmultiplied(0xDC, 0xE8, 0xF5, 235),
        sel_border: Color32::from_rgba_unmultiplied(0xB8, 0xCB, 0xDF, 235),
        accent,
        on_accent: contrast_text_on(accent),
        selection_bg: Color32::from_rgba_unmultiplied(29, 111, 209, 32),
        keycap_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 190),
        keycap_border: Color32::from_rgba_unmultiplied(28, 48, 72, 34),
        text_primary: Color32::from_rgb(0x14, 0x1D, 0x26),
        text_muted: Color32::from_rgb(0x52, 0x62, 0x73),
        section_header: Color32::from_rgb(0x5F, 0x70, 0x82),
        icon_stroke: Color32::from_rgb(0x20, 0x30, 0x42),
        danger: Color32::from_rgb(0xDC, 0x26, 0x26),
        ok: Color32::from_rgb(0x15, 0x80, 0x3D),
        settings_bg: Color32::from_rgb(0xEE, 0xF3, 0xF8),
        settings_sidebar: Color32::from_rgb(0xE2, 0xEA, 0xF2),
        settings_card: Color32::from_rgb(0xF9, 0xFB, 0xFE),
        settings_selected: Color32::from_rgb(0xD6, 0xE2, 0xEF),
        settings_switch_off: Color32::from_rgb(0xB8, 0xC6, 0xD6),
    }
}

pub fn obsidian_palette() -> Palette {
    let accent = Color32::from_rgb(0xFF, 0x8A, 0x3D);
    Palette {
        is_dark: true,
        bg: Color32::from_rgb(0x12, 0x12, 0x12),
        line: Color32::from_rgb(0x26, 0x26, 0x26),
        sel: Color32::from_rgb(0x24, 0x24, 0x26),
        sel_border: Color32::from_rgb(0x33, 0x33, 0x36),
        accent,
        on_accent: contrast_text_on(accent),
        selection_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 42),
        keycap_bg: Color32::from_rgb(0x20, 0x20, 0x22),
        keycap_border: Color32::from_rgb(0x32, 0x32, 0x34),
        text_primary: Color32::from_rgb(0xEE, 0xEE, 0xF0),
        text_muted: Color32::from_rgb(0x7A, 0x7A, 0x7A),
        section_header: Color32::from_rgb(0x88, 0x88, 0x88),
        icon_stroke: Color32::from_rgb(0xE4, 0xE6, 0xEC),
        danger: Color32::from_rgb(0xF8, 0x71, 0x71),
        ok: Color32::from_rgb(0x86, 0xEF, 0xAC),
        settings_bg: Color32::from_rgb(0x12, 0x12, 0x12),
        settings_sidebar: Color32::from_rgb(0x18, 0x18, 0x1A),
        settings_card: Color32::from_rgb(0x1C, 0x1C, 0x1E),
        settings_selected: Color32::from_rgb(0x2A, 0x2A, 0x2D),
        settings_switch_off: Color32::from_rgb(0x42, 0x42, 0x46),
    }
}

pub fn mica_glass_palette() -> Palette {
    let accent = Color32::from_rgb(0x60, 0xA5, 0xFA);
    Palette {
        is_dark: true,
        bg: Color32::from_rgba_unmultiplied(0x12, 0x14, 0x19, 232),
        line: Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 32),
        sel: Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 24),
        sel_border: Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 44),
        accent,
        on_accent: contrast_text_on(accent),
        selection_bg: Color32::from_rgba_unmultiplied(96, 165, 250, 52),
        keycap_bg: Color32::from_rgba_unmultiplied(0x20, 0x22, 0x28, 220),
        keycap_border: Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 38),
        text_primary: Color32::from_rgb(0xF1, 0xF3, 0xF8),
        text_muted: Color32::from_rgb(0x7A, 0x82, 0x92),
        section_header: Color32::from_rgb(0x88, 0x90, 0xA0),
        icon_stroke: Color32::from_rgb(0xE8, 0xEC, 0xF4),
        danger: Color32::from_rgb(0xF8, 0x71, 0x71),
        ok: Color32::from_rgb(0x86, 0xEF, 0xAC),
        settings_bg: Color32::from_rgb(0x15, 0x17, 0x1C),
        settings_sidebar: Color32::from_rgb(0x1B, 0x1E, 0x25),
        settings_card: Color32::from_rgb(0x20, 0x23, 0x2B),
        settings_selected: Color32::from_rgb(0x2F, 0x34, 0x40),
        settings_switch_off: Color32::from_rgb(0x45, 0x4B, 0x58),
    }
}

pub fn ferrite_palette() -> Palette {
    let accent = Color32::from_rgb(0xFF, 0x8A, 0x3D);
    Palette {
        is_dark: true,
        bg: Color32::from_rgb(0x12, 0x12, 0x12),
        line: Color32::from_rgb(0x26, 0x26, 0x26),
        sel: Color32::from_rgb(0x24, 0x24, 0x26),
        sel_border: Color32::from_rgb(0x33, 0x33, 0x36),
        accent,
        on_accent: contrast_text_on(accent),
        selection_bg: Color32::from_rgba_unmultiplied(255, 138, 61, 48),
        keycap_bg: Color32::from_rgb(0x20, 0x20, 0x22),
        keycap_border: Color32::from_rgb(0x32, 0x32, 0x34),
        text_primary: Color32::from_rgb(0xF2, 0xEE, 0xEA),
        text_muted: Color32::from_rgb(0x7A, 0x7A, 0x7A),
        section_header: Color32::from_rgb(0x88, 0x88, 0x88),
        icon_stroke: Color32::from_rgb(0xEB, 0xDF, 0xD3),
        danger: Color32::from_rgb(0xF8, 0x71, 0x71),
        ok: Color32::from_rgb(0x86, 0xEF, 0xAC),
        settings_bg: Color32::from_rgb(0x14, 0x13, 0x12),
        settings_sidebar: Color32::from_rgb(0x1B, 0x19, 0x17),
        settings_card: Color32::from_rgb(0x20, 0x1E, 0x1C),
        settings_selected: Color32::from_rgb(0x2E, 0x2A, 0x26),
        settings_switch_off: Color32::from_rgb(0x46, 0x40, 0x3B),
    }
}

#[cfg(windows)]
pub fn system_prefers_light() -> bool {
    use crate::win_util::RegKeyGuard;
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD, REG_VALUE_TYPE, RegOpenKeyExW,
        RegQueryValueExW,
    };
    use windows::core::w;

    let mut hkey = HKEY::default();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            0,
            KEY_READ,
            &mut hkey,
        )
    };
    if status != ERROR_SUCCESS {
        return false;
    }
    let guard = RegKeyGuard(hkey);

    let mut val_type = REG_VALUE_TYPE::default();
    let mut data: u32 = 0;
    let mut data_len = std::mem::size_of::<u32>() as u32;
    let q_status = unsafe {
        RegQueryValueExW(
            guard.0,
            w!("AppsUseLightTheme"),
            None,
            Some(&mut val_type),
            Some(&mut data as *mut u32 as *mut u8),
            Some(&mut data_len),
        )
    };
    if q_status == ERROR_SUCCESS && val_type == REG_DWORD {
        data != 0
    } else {
        false
    }
}

#[cfg(not(windows))]
pub fn system_prefers_light() -> bool {
    false
}

pub fn resolve_theme_palette(preset: ThemePreset, custom_accent: Option<&str>) -> Palette {
    let mut p = match preset {
        ThemePreset::SystemAuto => {
            if system_prefers_light() {
                paper_light_palette()
            } else {
                obsidian_palette()
            }
        }
        ThemePreset::Obsidian => obsidian_palette(),
        ThemePreset::MicaGlass => mica_glass_palette(),
        ThemePreset::Ferrite => ferrite_palette(),
        ThemePreset::PaperLight => paper_light_palette(),
        ThemePreset::Frost => frost_palette(),
    };

    if let Some(hex) = custom_accent
        && let Some(accent) = parse_hex_color(hex)
    {
        p.accent = accent;
        p.on_accent = contrast_text_on(accent);
    }
    p
}

pub fn install_windows_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::empty();

    let fonts_dir = std::env::var_os("WINDIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"))
        .join("Fonts");

    let prop_bytes = fs::read(fonts_dir.join("SegUIVar.ttf"))
        .or_else(|_| fs::read(fonts_dir.join("segoeui.ttf")))
        .or_else(|_| fs::read(fonts_dir.join("arial.ttf")))
        .ok();

    if let Some(bytes) = prop_bytes {
        let data = Arc::new(FontData::from_owned(bytes));
        fonts.font_data.insert("win_ui".to_owned(), data);
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .push("win_ui".to_owned());
    }

    let mono_bytes = fs::read(fonts_dir.join("CascadiaMono.ttf"))
        .or_else(|_| fs::read(fonts_dir.join("consola.ttf")))
        .ok();

    if let Some(bytes) = mono_bytes {
        fonts
            .font_data
            .insert("win_mono".to_owned(), Arc::new(FontData::from_owned(bytes)));
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .push("win_mono".to_owned());
    } else if fonts.font_data.contains_key("win_ui") {
        // Ensure monospace never panics if Cascadia Mono / Consolas are absent.
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .push("win_ui".to_owned());
    }

    // Add proportional as fallback for monospace glyphs (e.g. ellipsis, arrows, dashes).
    if fonts.font_data.contains_key("win_ui")
        && fonts
            .families
            .get(&FontFamily::Monospace)
            .is_some_and(|list| !list.iter().any(|n| n == "win_ui"))
    {
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .push("win_ui".to_owned());
    }

    if !fonts.font_data.is_empty() {
        ctx.set_fonts(fonts);
    }
}

pub fn apply_clean_visuals(ctx: &egui::Context, p: Palette, transparent_panels: bool) {
    let mut v = if p.is_dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    let bg = if transparent_panels {
        Color32::TRANSPARENT
    } else {
        p.settings_bg
    };

    v.panel_fill = bg;
    v.window_fill = bg;
    v.extreme_bg_color = p.keycap_bg;
    v.window_stroke = Stroke::NONE;
    v.window_shadow = egui::Shadow::NONE;
    v.popup_shadow = egui::Shadow::NONE;
    v.override_text_color = Some(p.text_primary);

    // Subtle frosted chip text selection — never default egui blue!
    v.text_cursor.stroke = Stroke::new(2.0_f32, p.accent);
    v.selection.bg_fill = p.selection_bg;
    v.selection.stroke = Stroke::NONE;

    v.widgets.noninteractive.bg_fill = Color32::TRANSPARENT;
    v.widgets.noninteractive.weak_bg_fill = Color32::TRANSPARENT;
    v.widgets.noninteractive.bg_stroke = Stroke::NONE;
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    v.widgets.inactive.bg_fill = p.keycap_bg;
    v.widgets.inactive.weak_bg_fill = p.keycap_bg;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.keycap_border);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    v.widgets.inactive.corner_radius = CornerRadius::same(6);

    v.widgets.hovered.bg_fill = p.sel;
    v.widgets.hovered.weak_bg_fill = p.sel;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.line);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    v.widgets.hovered.corner_radius = CornerRadius::same(6);

    v.widgets.active.bg_fill = p.sel;
    v.widgets.active.weak_bg_fill = p.sel;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.line);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    v.widgets.active.corner_radius = CornerRadius::same(6);

    v.widgets.open.bg_stroke = Stroke::NONE;

    ctx.set_visuals(v);

    let mut style = (*ctx.style()).clone();
    style.spacing.scroll = egui::style::ScrollStyle {
        bar_width: 4.0,
        handle_min_length: 24.0,
        bar_inner_margin: 2.0,
        bar_outer_margin: 2.0,
        floating: true,
        floating_width: 3.0,
        floating_allocated_width: 0.0,
        foreground_color: false,
        dormant_background_opacity: 0.0,
        dormant_handle_opacity: 0.16,
        active_background_opacity: 0.0,
        active_handle_opacity: 0.36,
        interact_background_opacity: 0.0,
        interact_handle_opacity: 0.50,
    };
    ctx.set_style(style);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_color_with_or_without_hash() {
        assert_eq!(
            parse_hex_color("#FF8A3D"),
            Some(Color32::from_rgb(255, 138, 61))
        );
        assert_eq!(
            parse_hex_color("4f8cff"),
            Some(Color32::from_rgb(79, 140, 255))
        );
        assert_eq!(parse_hex_color("#12345"), None);
        assert_eq!(parse_hex_color("zzzzzz"), None);
    }

    #[test]
    fn contrast_text_picks_readable_foreground() {
        assert_eq!(
            contrast_text_on(Color32::WHITE),
            Color32::from_rgb(22, 22, 23)
        );
        assert_eq!(contrast_text_on(Color32::BLACK), Color32::WHITE);
    }

    #[test]
    fn resolve_theme_palette_applies_custom_accent() {
        let p = resolve_theme_palette(ThemePreset::Ferrite, Some("#22C55E"));
        assert_eq!(p.accent, Color32::from_rgb(34, 197, 94));
        assert!(p.is_dark);
    }
}
