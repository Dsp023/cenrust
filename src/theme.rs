use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke};
use std::fs;
use std::sync::Arc;

pub const ACCENT: Color32 = Color32::from_rgb(0xFF, 0x7A, 0x18); // #FF7A18
pub const ACCENT_ICON_ACTIVE: Color32 = Color32::from_rgb(0xFF, 0x8C, 0x38); // #FF8C38
pub const ICON_INACTIVE: Color32 = Color32::from_rgb(0x9A, 0x9A, 0xA2); // #9A9AA2

pub const TEXT_SEARCH: Color32 = Color32::from_rgb(0xF5, 0xF5, 0xF7); // #F5F5F7
pub const TEXT_PLACEHOLDER: Color32 = Color32::from_rgb(0x78, 0x78, 0x80); // #787880
pub const TEXT_ROW_ACTIVE: Color32 = Color32::from_rgb(0xF2, 0xF2, 0xF5); // #F2F2F5
pub const TEXT_ROW_INACTIVE: Color32 = Color32::from_rgb(0xD8, 0xD8, 0xDE); // #D8D8DE
pub const TEXT_META: Color32 = Color32::from_rgb(0x7A, 0x7A, 0x84); // #7A7A84
pub const TEXT_FOOTER_LABEL: Color32 = Color32::from_rgb(0x6E, 0x6E, 0x77); // #6E6E77
pub const TEXT_FOOTER_KEY: Color32 = Color32::from_rgb(0xA6, 0xA6, 0xB0); // #A6A6B0
pub const DANGER: Color32 = Color32::from_rgb(0xF8, 0x71, 0x71);

pub struct ShellPalette {
    pub shell_bg: Color32,
    pub shell_stroke: Color32,
    pub top_specular: Color32,
    pub divider: Color32,
    pub footer_divider: Color32,
    pub row_selected_bg: Color32,
    pub accent: Color32,
    pub settings_bg: Color32,
}

pub fn palette_for(theme: &str) -> ShellPalette {
    match theme {
        "obsidian" => ShellPalette {
            shell_bg: Color32::from_rgba_unmultiplied(15, 15, 17, 240),
            shell_stroke: Color32::from_rgba_unmultiplied(255, 255, 255, 20),
            top_specular: Color32::from_rgba_unmultiplied(255, 255, 255, 16),
            divider: Color32::from_rgba_unmultiplied(255, 255, 255, 14),
            footer_divider: Color32::from_rgba_unmultiplied(255, 255, 255, 12),
            row_selected_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 16),
            accent: ACCENT,
            settings_bg: Color32::from_rgb(16, 16, 18),
        },
        "rust" => ShellPalette {
            shell_bg: Color32::from_rgba_unmultiplied(22, 18, 17, 232),
            shell_stroke: Color32::from_rgba_unmultiplied(255, 190, 145, 26),
            top_specular: Color32::from_rgba_unmultiplied(255, 196, 150, 28),
            divider: Color32::from_rgba_unmultiplied(255, 210, 175, 16),
            footer_divider: Color32::from_rgba_unmultiplied(255, 210, 175, 14),
            row_selected_bg: Color32::from_rgba_unmultiplied(255, 140, 56, 22),
            accent: ACCENT,
            settings_bg: Color32::from_rgb(20, 17, 16),
        },
        // Default "glass" — restrained Windows 11 charcoal glass
        _ => ShellPalette {
            shell_bg: Color32::from_rgba_unmultiplied(18, 18, 21, 218),
            shell_stroke: Color32::from_rgba_unmultiplied(255, 255, 255, 22),
            top_specular: Color32::from_rgba_unmultiplied(255, 210, 175, 24),
            divider: Color32::from_rgba_unmultiplied(255, 255, 255, 16),
            footer_divider: Color32::from_rgba_unmultiplied(255, 255, 255, 14),
            row_selected_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 16),
            accent: ACCENT,
            settings_bg: Color32::from_rgb(18, 18, 21),
        },
    }
}

/// Loads native Windows 11 fonts (`SegUIVar.ttf` / `segoeui.ttf` and `CascadiaMono.ttf` / `consola.ttf`).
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

/// Strips stock `egui::Visuals` borders, hover outlines, and noisy chrome so both
/// launcher and Settings windows feel crisp and native.
pub fn apply_clean_visuals(ctx: &egui::Context, bg_fill: Color32, accent: Color32) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = bg_fill;
    v.window_fill = bg_fill;
    v.extreme_bg_color = Color32::from_rgba_unmultiplied(255, 255, 255, 10);
    v.window_stroke = Stroke::NONE;
    v.window_shadow = egui::Shadow::NONE;
    v.popup_shadow = egui::Shadow::NONE;

    v.text_cursor.stroke = Stroke::new(1.5_f32, accent);
    v.selection.bg_fill = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 64);
    v.selection.stroke = Stroke::NONE;

    // Zero out stock widget borders and heavy hover outlines.
    v.widgets.noninteractive.bg_fill = Color32::TRANSPARENT;
    v.widgets.noninteractive.weak_bg_fill = Color32::TRANSPARENT;
    v.widgets.noninteractive.bg_stroke = Stroke::NONE;
    v.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    v.widgets.inactive.bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 12);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 10);
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.inactive.corner_radius = CornerRadius::same(6);

    v.widgets.hovered.bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 20);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 18);
    v.widgets.hovered.bg_stroke = Stroke::NONE;
    v.widgets.hovered.corner_radius = CornerRadius::same(6);

    v.widgets.active.bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 26);
    v.widgets.active.weak_bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 24);
    v.widgets.active.bg_stroke = Stroke::NONE;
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
        dormant_handle_opacity: 0.18,
        active_background_opacity: 0.0,
        active_handle_opacity: 0.45,
        interact_background_opacity: 0.0,
        interact_handle_opacity: 0.65,
        ..style.spacing.scroll
    };
    ctx.set_style(style);
}
