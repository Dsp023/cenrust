use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Painter, Pos2, Rect,
    Stroke,
};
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
    pub acrylic_tint: (u8, u8, u8, u8),
    pub glass_top: Color32,
    pub glass_mid: Color32,
    pub glass_bottom: Color32,
    pub outer_rim: Color32,
    pub inner_bevel: Color32,
    pub meniscus_top: Color32,
    pub divider: Color32,
    pub lens_top: Color32,
    pub lens_bottom: Color32,
    pub lens_stroke: Color32,
    pub selection_bg: Color32,
    pub keycap_bg: Color32,
    pub keycap_border: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub icon_stroke: Color32,
    pub popover_top: Color32,
    pub popover_bottom: Color32,
    pub danger: Color32,
    pub ok: Color32,
    pub tick: Color32,
    pub settings_bg: Color32,
}

pub fn light_palette() -> Palette {
    Palette {
        is_dark: false,
        acrylic_tint: (248, 246, 244, 92),
        glass_top: Color32::from_rgba_unmultiplied(255, 255, 255, 178),
        glass_mid: Color32::from_rgba_unmultiplied(247, 244, 242, 142),
        glass_bottom: Color32::from_rgba_unmultiplied(235, 234, 240, 162),
        outer_rim: Color32::from_rgba_unmultiplied(255, 255, 255, 225),
        inner_bevel: Color32::from_rgba_unmultiplied(20, 22, 28, 18),
        meniscus_top: Color32::from_rgba_unmultiplied(255, 255, 255, 245),
        divider: Color32::from_rgba_unmultiplied(20, 22, 28, 20),
        lens_top: Color32::from_rgba_unmultiplied(255, 255, 255, 205),
        lens_bottom: Color32::from_rgba_unmultiplied(255, 255, 255, 128),
        lens_stroke: Color32::from_rgba_unmultiplied(255, 255, 255, 240),
        selection_bg: Color32::from_rgba_unmultiplied(20, 22, 28, 24),
        keycap_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 138),
        keycap_border: Color32::from_rgba_unmultiplied(20, 22, 28, 28),
        text_primary: Color32::from_rgb(0x14, 0x16, 0x1B),
        text_muted: Color32::from_rgba_unmultiplied(45, 50, 62, 172),
        icon_stroke: Color32::from_rgb(0x23, 0x26, 0x2E),
        popover_top: Color32::from_rgba_unmultiplied(255, 255, 255, 236),
        popover_bottom: Color32::from_rgba_unmultiplied(242, 242, 247, 228),
        danger: Color32::from_rgb(0xDC, 0x26, 0x26),
        ok: Color32::from_rgb(0x15, 0x80, 0x3D),
        tick: Color32::from_rgba_unmultiplied(20, 22, 28, 125),
        settings_bg: Color32::from_rgba_unmultiplied(245, 244, 246, 220),
    }
}

pub fn dark_palette() -> Palette {
    Palette {
        is_dark: true,
        acrylic_tint: (20, 22, 28, 66),
        glass_top: Color32::from_rgba_unmultiplied(46, 44, 52, 128),
        glass_mid: Color32::from_rgba_unmultiplied(22, 22, 27, 112),
        glass_bottom: Color32::from_rgba_unmultiplied(16, 16, 21, 134),
        outer_rim: Color32::from_rgba_unmultiplied(255, 255, 255, 68),
        inner_bevel: Color32::from_rgba_unmultiplied(255, 255, 255, 18),
        meniscus_top: Color32::from_rgba_unmultiplied(255, 255, 255, 92),
        divider: Color32::from_rgba_unmultiplied(255, 255, 255, 24),
        lens_top: Color32::from_rgba_unmultiplied(255, 255, 255, 44),
        lens_bottom: Color32::from_rgba_unmultiplied(255, 255, 255, 20),
        lens_stroke: Color32::from_rgba_unmultiplied(255, 255, 255, 74),
        selection_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 42),
        keycap_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 26),
        keycap_border: Color32::from_rgba_unmultiplied(255, 255, 255, 46),
        text_primary: Color32::from_rgb(0xF5, 0xF5, 0xF7),
        text_muted: Color32::from_rgba_unmultiplied(235, 237, 245, 152),
        icon_stroke: Color32::from_rgb(0xE4, 0xE6, 0xEC),
        popover_top: Color32::from_rgba_unmultiplied(36, 36, 44, 224),
        popover_bottom: Color32::from_rgba_unmultiplied(20, 21, 27, 218),
        danger: Color32::from_rgb(0xF8, 0x71, 0x71),
        ok: Color32::from_rgb(0x86, 0xEF, 0xAC),
        tick: Color32::from_rgba_unmultiplied(255, 255, 255, 195),
        settings_bg: Color32::from_rgba_unmultiplied(22, 22, 28, 222),
    }
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| ((x as f32) + ((y as f32) - (x as f32)) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

/// Computes horizontal inset for a rounded rectangle at vertical coordinate `y`.
fn rounded_row_x_span(rect: Rect, radius: f32, y: f32) -> (f32, f32) {
    let r = radius.min(rect.width() * 0.5).min(rect.height() * 0.5);
    let dy = if y < rect.top() + r {
        (rect.top() + r) - y
    } else if y > rect.bottom() - r {
        y - (rect.bottom() - r)
    } else {
        0.0
    };
    let dx = if dy > 0.0 {
        r - (r * r - dy * dy).max(0.0).sqrt()
    } else {
        0.0
    };
    (rect.left() + dx, rect.right() - dx)
}

/// Renders a smooth tessellated rounded vertical gradient mesh (2-stop or 3-stop).
pub fn paint_rounded_vgradient(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    top: Color32,
    mid: Option<Color32>,
    bottom: Color32,
) {
    let h = rect.height();
    if h <= 0.5 || rect.width() <= 0.5 {
        return;
    }

    let steps = 28usize;
    let mut mesh = egui::Mesh::default();
    for i in 0..=steps {
        let t = (i as f32) / (steps as f32);
        let y = rect.top() + t * h;
        let (x0, x1) = rounded_row_x_span(rect, radius, y);
        let col = if let Some(m) = mid {
            if t < 0.5 {
                lerp_color(top, m, t * 2.0)
            } else {
                lerp_color(m, bottom, (t - 0.5) * 2.0)
            }
        } else {
            lerp_color(top, bottom, t)
        };
        let base = mesh.vertices.len() as u32;
        mesh.vertices.push(egui::epaint::Vertex {
            pos: Pos2::new(x0, y),
            uv: Pos2::ZERO,
            color: col,
        });
        mesh.vertices.push(egui::epaint::Vertex {
            pos: Pos2::new(x1, y),
            uv: Pos2::ZERO,
            color: col,
        });
        if i > 0 {
            let p0 = base - 2;
            let p1 = base - 1;
            mesh.indices.extend_from_slice(&[p0, p1, base, p1, base + 1, base]);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Paints the full optical liquid-glass shell:
/// vertical gradient mesh + clipped 24px top meniscus sheen + outer rim + 1px inner bevel.
pub fn paint_optical_glass_shell(painter: &Painter, rect: Rect, radius: f32, p: Palette) {
    let cr = CornerRadius::same(radius.round() as u8);
    paint_rounded_vgradient(
        painter,
        rect,
        radius,
        p.glass_top,
        Some(p.glass_mid),
        p.glass_bottom,
    );

    // Clipped 24px top meniscus sheen fading smoothly to alpha 0.
    let sheen_h = 24.0_f32.min(rect.height());
    let steps = 10usize;
    let mut sheen_mesh = egui::Mesh::default();
    let fade_zero = Color32::from_rgba_unmultiplied(p.meniscus_top.r(), p.meniscus_top.g(), p.meniscus_top.b(), 0);
    for i in 0..=steps {
        let t = (i as f32) / (steps as f32);
        let y = rect.top() + t * sheen_h;
        let (x0, x1) = rounded_row_x_span(rect, radius, y);
        let col = lerp_color(p.meniscus_top, fade_zero, t);
        let base = sheen_mesh.vertices.len() as u32;
        sheen_mesh.vertices.push(egui::epaint::Vertex {
            pos: Pos2::new(x0, y),
            uv: Pos2::ZERO,
            color: col,
        });
        sheen_mesh.vertices.push(egui::epaint::Vertex {
            pos: Pos2::new(x1, y),
            uv: Pos2::ZERO,
            color: col,
        });
        if i > 0 {
            let p0 = base - 2;
            let p1 = base - 1;
            sheen_mesh
                .indices
                .extend_from_slice(&[p0, p1, base, p1, base + 1, base]);
        }
    }
    painter.add(egui::Shape::mesh(sheen_mesh));

    // Inner 1.0px bevel inset by 1.0px
    painter.rect_stroke(
        rect.shrink(1.0),
        CornerRadius::same((radius - 1.0).max(0.0).round() as u8),
        Stroke::new(1.0_f32, p.inner_bevel),
        egui::StrokeKind::Inside,
    );
    // Outer 1.0px specular rim
    painter.rect_stroke(
        rect,
        cr,
        Stroke::new(1.0_f32, p.outer_rim),
        egui::StrokeKind::Inside,
    );
}

/// Paints a raised frosted crystal lens selection pill with a crisp 2x18px left tick.
pub fn paint_crystal_lens_row(painter: &Painter, rect: Rect, radius: f32, p: Palette) {
    let cr = CornerRadius::same(radius.round() as u8);
    paint_rounded_vgradient(painter, rect, radius, p.lens_top, None, p.lens_bottom);
    painter.rect_stroke(
        rect,
        cr,
        Stroke::new(1.0_f32, p.lens_stroke),
        egui::StrokeKind::Inside,
    );
    let tick = Rect::from_center_size(
        Pos2::new(rect.left() + 3.0, rect.center().y),
        egui::Vec2::new(2.0, 18.0),
    );
    painter.rect_filled(tick, CornerRadius::same(1), p.tick);
}

/// Draws a crisp 1.35px vector Return arrow (`↵`) so it never renders as a missing-glyph `□`.
pub fn draw_return_glyph(painter: &Painter, center: Pos2, color: Color32) {
    let stroke = Stroke::new(1.35_f32, color);
    let p_top = Pos2::new(center.x + 3.8, center.y - 3.6);
    let p_corner = Pos2::new(center.x + 3.8, center.y + 1.4);
    let p_tip = Pos2::new(center.x - 4.0, center.y + 1.4);
    painter.line_segment([p_top, p_corner], stroke);
    painter.line_segment([p_corner, p_tip], stroke);
    painter.line_segment([p_tip, Pos2::new(p_tip.x + 2.5, p_tip.y - 2.3)], stroke);
    painter.line_segment([p_tip, Pos2::new(p_tip.x + 2.5, p_tip.y + 2.3)], stroke);
}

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
    v.text_cursor.stroke = Stroke::new(1.5_f32, p.text_primary);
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

    v.widgets.hovered.bg_fill = p.lens_top;
    v.widgets.hovered.weak_bg_fill = p.lens_top;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.lens_stroke);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    v.widgets.hovered.corner_radius = CornerRadius::same(6);

    v.widgets.active.bg_fill = p.lens_top;
    v.widgets.active.weak_bg_fill = p.lens_top;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.lens_stroke);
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
