use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke};
use serde::{Deserialize, Serialize};
use std::fs;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    Light,
    Dark,
    #[default]
    System,
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub is_dark: bool,
    pub panel: Color32,
    pub popover: Color32,
    pub border: Color32,
    pub divider: Color32,
    pub row_selected: Color32,
    pub keycap_bg: Color32,
    pub keycap_border: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub icon_stroke: Color32,
    pub danger: Color32,
    pub accent: Color32,
}

pub const LIGHT_PALETTE: Palette = Palette {
    is_dark: false,
    panel: Color32::from_rgb(0xF7, 0xF8, 0xFA),         // #F7F8FA
    popover: Color32::from_rgb(0xFF, 0xFF, 0xFF),       // #FFFFFF
    border: Color32::from_rgb(0xE4, 0xE6, 0xEB),        // #E4E6EB
    divider: Color32::from_rgb(0xE8, 0xEA, 0xEF),       // #E8EAEF
    row_selected: Color32::from_rgb(0xEC, 0xEF, 0xF8),  // #ECEFF8
    keycap_bg: Color32::from_rgb(0xEC, 0xEE, 0xF2),     // #ECEEF2
    keycap_border: Color32::from_rgb(0xDC, 0xDF, 0xE6), // #DCDFE6
    text_primary: Color32::from_rgb(0x14, 0x16, 0x1B),  // #14161B
    text_muted: Color32::from_rgb(0x6E, 0x74, 0x80),    // #6E7480
    icon_stroke: Color32::from_rgb(0x2D, 0x31, 0x3A),   // #2D313A
    danger: Color32::from_rgb(0xDC, 0x26, 0x26),
    accent: Color32::from_rgb(0x25, 0x63, 0xEB),
};

pub const DARK_PALETTE: Palette = Palette {
    is_dark: true,
    panel: Color32::from_rgb(0x16, 0x17, 0x1B),         // #16171B
    popover: Color32::from_rgb(0x1E, 0x20, 0x26),       // #1E2026
    border: Color32::from_rgb(0x2B, 0x2E, 0x37),        // #2B2E37
    divider: Color32::from_rgb(0x24, 0x27, 0x30),       // #242730
    row_selected: Color32::from_rgb(0x25, 0x28, 0x32),  // #252832
    keycap_bg: Color32::from_rgb(0x28, 0x2B, 0x34),     // #282B34
    keycap_border: Color32::from_rgb(0x35, 0x39, 0x45), // #353945
    text_primary: Color32::from_rgb(0xF3, 0xF4, 0xF6),  // #F3F4F6
    text_muted: Color32::from_rgb(0x8B, 0x90, 0x9C),    // #8B909C
    icon_stroke: Color32::from_rgb(0xC8, 0xCD, 0xD6),   // #C8CDD6
    danger: Color32::from_rgb(0xF8, 0x71, 0x71),
    accent: Color32::from_rgb(0x3B, 0x82, 0xF6),
};

#[cfg(windows)]
pub fn system_prefers_light() -> bool {
    use windows::core::w;
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
        REG_DWORD, REG_VALUE_TYPE,
    };

    struct RegKeyGuard(HKEY);
    impl Drop for RegKeyGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }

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

pub fn resolve_palette(appearance: Appearance) -> Palette {
    match appearance {
        Appearance::Light => LIGHT_PALETTE,
        Appearance::Dark => DARK_PALETTE,
        Appearance::System => {
            if system_prefers_light() {
                LIGHT_PALETTE
            } else {
                DARK_PALETTE
            }
        }
    }
}

pub fn install_windows_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let prop_bytes = fs::read(r"C:\Windows\Fonts\SegUIVar.ttf")
        .or_else(|_| fs::read(r"C:\Windows\Fonts\segoeui.ttf"))
        .ok();
    if let Some(bytes) = prop_bytes {
        fonts
            .font_data
            .insert("win_ui".to_owned(), Arc::new(FontData::from_owned(bytes)));
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "win_ui".to_owned());
    }

    let mono_bytes = fs::read(r"C:\Windows\Fonts\CascadiaMono.ttf")
        .or_else(|_| fs::read(r"C:\Windows\Fonts\consola.ttf"))
        .ok();
    if let Some(bytes) = mono_bytes {
        fonts
            .font_data
            .insert("win_mono".to_owned(), Arc::new(FontData::from_owned(bytes)));
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "win_mono".to_owned());
    }

    ctx.set_fonts(fonts);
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
        p.panel
    };

    v.panel_fill = bg;
    v.window_fill = bg;
    v.extreme_bg_color = p.popover;
    v.window_stroke = Stroke::NONE;
    v.window_shadow = egui::Shadow::NONE;
    v.popup_shadow = egui::Shadow::NONE;
    v.override_text_color = Some(p.text_primary);

    v.text_cursor.stroke = Stroke::new(1.6_f32, p.accent);
    v.selection.bg_fill = Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 56);
    v.selection.stroke = Stroke::NONE;

    // Zero out stock widget borders and glow effects.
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

    v.widgets.hovered.bg_fill = p.row_selected;
    v.widgets.hovered.weak_bg_fill = p.row_selected;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.border);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    v.widgets.hovered.corner_radius = CornerRadius::same(6);

    v.widgets.active.bg_fill = p.row_selected;
    v.widgets.active.weak_bg_fill = p.row_selected;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.border);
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
        ..style.spacing.scroll
    };
    ctx.set_style(style);
}
