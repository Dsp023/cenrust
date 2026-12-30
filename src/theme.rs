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
    pub bg: Color32,
    pub line: Color32,
    pub sel: Color32,
    pub accent: Color32,
    pub selection_bg: Color32,
    pub keycap_bg: Color32,
    pub keycap_border: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub icon_stroke: Color32,
    pub danger: Color32,
    pub ok: Color32,
    pub settings_bg: Color32,
}

pub fn light_palette() -> Palette {
    Palette {
        is_dark: false,
        bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
        line: Color32::from_rgb(0xE2, 0xE2, 0xE4),
        sel: Color32::from_rgb(0xEF, 0xEF, 0xF1),
        accent: Color32::from_rgb(0xB8, 0x47, 0x00),
        selection_bg: Color32::from_rgba_unmultiplied(20, 22, 28, 24),
        keycap_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 138),
        keycap_border: Color32::from_rgba_unmultiplied(20, 22, 28, 28),
        text_primary: Color32::from_rgb(0x18, 0x18, 0x1A),
        text_muted: Color32::from_rgb(0x6E, 0x6E, 0x73),
        icon_stroke: Color32::from_rgb(0x23, 0x26, 0x2E),
        danger: Color32::from_rgb(0xDC, 0x26, 0x26),
        ok: Color32::from_rgb(0x15, 0x80, 0x3D),
        settings_bg: Color32::from_rgb(0xF4, 0xF4, 0xF5),
    }
}

pub fn dark_palette() -> Palette {
    Palette {
        is_dark: true,
        bg: Color32::from_rgb(0x16, 0x16, 0x17),
        line: Color32::from_rgb(0x2C, 0x2C, 0x2F),
        sel: Color32::from_rgb(0x29, 0x29, 0x2C),
        accent: Color32::from_rgb(0xFF, 0x8A, 0x3D),
        selection_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 42),
        keycap_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 26),
        keycap_border: Color32::from_rgba_unmultiplied(255, 255, 255, 46),
        text_primary: Color32::from_rgb(0xED, 0xED, 0xEE),
        text_muted: Color32::from_rgb(0x8E, 0x8E, 0x93),
        icon_stroke: Color32::from_rgb(0xE4, 0xE6, 0xEC),
        danger: Color32::from_rgb(0xF8, 0x71, 0x71),
        ok: Color32::from_rgb(0x86, 0xEF, 0xAC),
        settings_bg: Color32::from_rgb(0x16, 0x16, 0x17),
    }
}

#[cfg(windows)]
pub fn system_prefers_light() -> bool {
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD, REG_VALUE_TYPE, RegCloseKey, RegOpenKeyExW,
        RegQueryValueExW,
    };
    use windows::core::w;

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
        Appearance::Light => light_palette(),
        Appearance::Dark => dark_palette(),
        Appearance::System => {
            if system_prefers_light() {
                light_palette()
            } else {
                dark_palette()
            }
        }
    }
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
    v.text_cursor.stroke = Stroke::new(1.5_f32, p.accent);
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
        ..style.spacing.scroll
    };
    ctx.set_style(style);
}
