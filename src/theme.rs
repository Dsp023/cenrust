use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke};
use std::fs;
use std::sync::Arc;

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(245, 248, 250);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(176, 186, 192);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(138, 150, 156);
pub const TEXT_PLACEHOLDER: Color32 = Color32::from_rgb(154, 166, 172);
pub const DANGER: Color32 = Color32::from_rgb(0xFF, 0x7A, 0x7A);

pub struct ShellPalette {
    pub acrylic_tint: (u8, u8, u8, u8),
    pub shell_bg: Color32,
    pub shell_stroke: Color32,
    pub top_sheen: Color32,
    pub pill_bg: Color32,
    pub pill_hover_bg: Color32,
    pub pill_active_bg: Color32,
    pub pill_stroke: Color32,
    pub row_selected_bg: Color32,
    pub row_selected_stroke: Color32,
    pub divider: Color32,
    pub settings_bg: Color32,
    pub caret: Color32,
}

pub fn palette_for(theme: &str) -> ShellPalette {
    match theme {
        "obsidian" => ShellPalette {
            acrylic_tint: (16, 16, 20, 95),
            shell_bg: Color32::from_rgba_unmultiplied(16, 16, 22, 88),
            shell_stroke: Color32::from_rgba_unmultiplied(255, 255, 255, 34),
            top_sheen: Color32::from_rgba_unmultiplied(255, 255, 255, 28),
            pill_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 18),
            pill_hover_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 30),
            pill_active_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 48),
            pill_stroke: Color32::from_rgba_unmultiplied(255, 255, 255, 32),
            row_selected_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 26),
            row_selected_stroke: Color32::from_rgba_unmultiplied(255, 255, 255, 38),
            divider: Color32::from_rgba_unmultiplied(255, 255, 255, 20),
            settings_bg: Color32::from_rgba_unmultiplied(18, 19, 24, 150),
            caret: Color32::WHITE,
        },
        "rust" => ShellPalette {
            acrylic_tint: (30, 18, 14, 82),
            shell_bg: Color32::from_rgba_unmultiplied(26, 16, 14, 78),
            shell_stroke: Color32::from_rgba_unmultiplied(255, 206, 174, 42),
            top_sheen: Color32::from_rgba_unmultiplied(255, 220, 190, 36),
            pill_bg: Color32::from_rgba_unmultiplied(255, 232, 214, 20),
            pill_hover_bg: Color32::from_rgba_unmultiplied(255, 224, 198, 34),
            pill_active_bg: Color32::from_rgba_unmultiplied(255, 156, 78, 72),
            pill_stroke: Color32::from_rgba_unmultiplied(255, 212, 180, 42),
            row_selected_bg: Color32::from_rgba_unmultiplied(255, 218, 186, 28),
            row_selected_stroke: Color32::from_rgba_unmultiplied(255, 214, 182, 46),
            divider: Color32::from_rgba_unmultiplied(255, 220, 195, 22),
            settings_bg: Color32::from_rgba_unmultiplied(26, 18, 16, 150),
            caret: Color32::from_rgb(0xFF, 0xA9, 0x62),
        },
        // Default "glass" — airy frosted desktop blur with soft white pill surfaces
        _ => ShellPalette {
            acrylic_tint: (14, 26, 30, 62),
            shell_bg: Color32::from_rgba_unmultiplied(12, 22, 26, 56),
            shell_stroke: Color32::from_rgba_unmultiplied(255, 255, 255, 42),
            top_sheen: Color32::from_rgba_unmultiplied(255, 255, 255, 38),
            pill_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 24),
            pill_hover_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 38),
            pill_active_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 58),
            pill_stroke: Color32::from_rgba_unmultiplied(255, 255, 255, 40),
            row_selected_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 32),
            row_selected_stroke: Color32::from_rgba_unmultiplied(255, 255, 255, 48),
            divider: Color32::from_rgba_unmultiplied(255, 255, 255, 24),
            settings_bg: Color32::from_rgba_unmultiplied(16, 28, 32, 140),
            caret: Color32::WHITE,
        },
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

pub fn apply_clean_visuals(ctx: &egui::Context, bg_fill: Color32, caret: Color32) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = bg_fill;
    v.window_fill = bg_fill;
    v.extreme_bg_color = Color32::from_rgba_unmultiplied(255, 255, 255, 16);
    v.window_stroke = Stroke::NONE;
    v.window_shadow = egui::Shadow::NONE;
    v.popup_shadow = egui::Shadow::NONE;

    v.text_cursor.stroke = Stroke::new(1.6_f32, caret);
    v.selection.bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 58);
    v.selection.stroke = Stroke::NONE;

    v.widgets.noninteractive.bg_fill = Color32::TRANSPARENT;
    v.widgets.noninteractive.weak_bg_fill = Color32::TRANSPARENT;
    v.widgets.noninteractive.bg_stroke = Stroke::NONE;
    v.widgets.noninteractive.corner_radius = CornerRadius::same(10);

    v.widgets.inactive.bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 22);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 20);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 28));
    v.widgets.inactive.corner_radius = CornerRadius::same(10);

    v.widgets.hovered.bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 34);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 32);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 44));
    v.widgets.hovered.corner_radius = CornerRadius::same(10);

    v.widgets.active.bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 46);
    v.widgets.active.weak_bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 44);
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 58));
    v.widgets.active.corner_radius = CornerRadius::same(10);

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
        dormant_handle_opacity: 0.22,
        active_background_opacity: 0.0,
        active_handle_opacity: 0.48,
        interact_background_opacity: 0.0,
        interact_handle_opacity: 0.68,
        ..style.spacing.scroll
    };
    ctx.set_style(style);
}
