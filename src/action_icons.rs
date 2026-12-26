use crate::indexer::AppEntry;
use eframe::egui::{self, Color32, CornerRadius, Painter, Pos2, Rect, Stroke, Vec2};
use std::f32::consts::{PI, TAU};

pub const ORANGE_BRIGHT: Color32 = Color32::from_rgb(0xFF, 0x92, 0x30);
pub const ORANGE_RIM_ACTIVE: Color32 = Color32::from_rgb(0xFF, 0xA9, 0x4D);
pub const ORANGE_RIM_IDLE: Color32 = Color32::from_rgb(0xFF, 0x6B, 0x1A);
pub const ORANGE_DEEP: Color32 = Color32::from_rgb(0xE6, 0x39, 0x00);

pub fn draw_magnifying_glass(painter: &Painter, rect: Rect, color: Color32) {
    let c = rect.center() - Vec2::new(rect.width() * 0.08, rect.height() * 0.08);
    let r = rect.width().min(rect.height()) * 0.30;
    let stroke = Stroke::new(1.9_f32, color);
    painter.circle_stroke(c, r, stroke);
    let dir = Vec2::new(0.707, 0.707);
    painter.line_segment([c + dir * r, c + dir * (r + rect.width() * 0.24)], stroke);
}

fn tile_palette(theme: &str, selected: bool) -> (Color32, Color32, Color32, Color32) {
    // (bg, rim, highlight, glyph_primary)
    match theme {
        "obsidian" => {
            let bg = Color32::from_rgba_unmultiplied(24, 24, 28, 232);
            let rim = if selected {
                ORANGE_RIM_ACTIVE
            } else {
                Color32::from_rgba_unmultiplied(255, 169, 77, 130)
            };
            let hi = Color32::from_rgba_unmultiplied(255, 255, 255, 38);
            (bg, rim, hi, if selected { ORANGE_BRIGHT } else { Color32::from_rgb(245, 205, 165) })
        }
        "rust" => {
            let bg = Color32::from_rgba_unmultiplied(30, 18, 14, 236);
            let rim = if selected {
                ORANGE_RIM_ACTIVE
            } else {
                ORANGE_RIM_IDLE
            };
            let hi = Color32::from_rgba_unmultiplied(255, 210, 160, 56);
            (bg, rim, hi, ORANGE_BRIGHT)
        }
        // "glass" liquid-glass default
        _ => {
            let bg = Color32::from_rgba_unmultiplied(24, 19, 26, 225);
            let rim = if selected {
                ORANGE_RIM_ACTIVE
            } else {
                Color32::from_rgba_unmultiplied(ORANGE_RIM_IDLE.r(), ORANGE_RIM_IDLE.g(), ORANGE_RIM_IDLE.b(), 175)
            };
            let hi = Color32::from_rgba_unmultiplied(255, 220, 180, if selected { 68 } else { 44 });
            (bg, rim, hi, ORANGE_BRIGHT)
        }
    }
}

/// Paints a unified 36×36 rounded (10.0) dark smoked-glass tile with a warm Rust-orange rim
/// stroke, subtle inner top highlight, and crisp `egui::Painter` stroke glyphs.
pub fn draw_action_icon(
    painter: &Painter,
    rect: Rect,
    entry: &AppEntry,
    theme: &str,
    selected: bool,
) {
    let radius = CornerRadius::same(10);
    let (bg, rim, highlight, glyph_primary) = tile_palette(theme, selected);

    // Smoked-glass tile body
    painter.rect_filled(rect, radius, bg);

    // Subtle soft glow ring when active
    if selected {
        painter.rect_stroke(
            rect.expand(0.6),
            radius,
            Stroke::new(
                2.2_f32,
                Color32::from_rgba_unmultiplied(ORANGE_DEEP.r(), ORANGE_DEEP.g(), ORANGE_DEEP.b(), 46),
            ),
            egui::StrokeKind::Inside,
        );
    }

    // Main Rust-orange rim stroke
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(if selected { 1.35_f32 } else { 1.0_f32 }, rim),
        egui::StrokeKind::Inside,
    );

    // Soft top inner glass highlight
    let hi_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 8.0, rect.top() + 1.4),
        Pos2::new(rect.right() - 8.0, rect.top() + 2.6),
    );
    painter.rect_filled(hi_rect, CornerRadius::same(1), highlight);

    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.27;
    let stroke = Stroke::new(1.55_f32, glyph_primary);
    let deep_stroke = Stroke::new(1.35_f32, ORANGE_DEEP);

    match entry.id.as_str() {
        "sys:lock" => {
            let body = Rect::from_center_size(c + Vec2::new(0.0, s * 0.28), Vec2::new(s * 1.38, s * 1.02));
            painter.rect_stroke(body, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
            draw_arc(painter, c + Vec2::new(0.0, -s * 0.22), s * 0.44, PI, TAU, deep_stroke);
            painter.circle_filled(c + Vec2::new(0.0, s * 0.28), 1.6, glyph_primary);
        }
        "sys:sleep" => {
            draw_arc(painter, c, s * 0.78, 0.65, 5.2, stroke);
            draw_arc(painter, c + Vec2::new(s * 0.34, -s * 0.24), s * 0.56, 1.3, 4.7, deep_stroke);
        }
        "sys:restart" => {
            draw_arc(painter, c, s * 0.72, 0.35, 5.65, stroke);
            let tip = Pos2::new(c.x + s * 0.68, c.y - s * 0.36);
            painter.line_segment([tip, tip + Vec2::new(-s * 0.45, 0.0)], stroke);
            painter.line_segment([tip, tip + Vec2::new(0.0, -s * 0.45)], stroke);
        }
        "sys:shutdown" => {
            draw_arc(painter, c + Vec2::new(0.0, s * 0.08), s * 0.72, -0.95, 4.09, deep_stroke);
            painter.line_segment([c + Vec2::new(0.0, -s * 0.85), c + Vec2::new(0.0, s * 0.02)], stroke);
        }
        "sys:recycle" => {
            painter.line_segment([c + Vec2::new(-s * 0.78, -s * 0.42), c + Vec2::new(s * 0.78, -s * 0.42)], stroke);
            painter.line_segment([c + Vec2::new(-s * 0.32, -s * 0.72), c + Vec2::new(s * 0.32, -s * 0.72)], deep_stroke);
            let bin = Rect::from_min_max(c + Vec2::new(-s * 0.56, -s * 0.42), c + Vec2::new(s * 0.56, s * 0.78));
            painter.rect_stroke(bin, CornerRadius::same(1), stroke, egui::StrokeKind::Middle);
            painter.line_segment([c + Vec2::new(-s * 0.2, -s * 0.14), c + Vec2::new(-s * 0.2, s * 0.50)], deep_stroke);
            painter.line_segment([c + Vec2::new(s * 0.2, -s * 0.14), c + Vec2::new(s * 0.2, s * 0.50)], deep_stroke);
        }
        "sys:settings" | "sys:cenrust-settings" => {
            painter.circle_stroke(c, s * 0.40, stroke);
            for i in 0..8 {
                let ang = (i as f32) * (TAU / 8.0);
                let p0 = Pos2::new(c.x + ang.cos() * s * 0.56, c.y + ang.sin() * s * 0.56);
                let p1 = Pos2::new(c.x + ang.cos() * s * 0.88, c.y + ang.sin() * s * 0.88);
                painter.line_segment([p0, p1], if i % 2 == 0 { stroke } else { deep_stroke });
            }
        }
        "sys:taskmgr" => {
            let pts = [
                c + Vec2::new(-s * 0.86, s * 0.10),
                c + Vec2::new(-s * 0.40, s * 0.10),
                c + Vec2::new(-s * 0.15, -s * 0.65),
                c + Vec2::new(s * 0.22, s * 0.68),
                c + Vec2::new(s * 0.48, s * 0.10),
                c + Vec2::new(s * 0.86, s * 0.10),
            ];
            for pair in pts.windows(2) {
                painter.line_segment([pair[0], pair[1]], stroke);
            }
        }
        "sys:control" => {
            for (dx, knob) in [(-s * 0.55, -0.25_f32), (0.0, 0.30_f32), (s * 0.55, -0.40_f32)] {
                painter.line_segment([c + Vec2::new(dx, -s * 0.75), c + Vec2::new(dx, s * 0.75)], deep_stroke);
                painter.circle_filled(c + Vec2::new(dx, s * knob), 2.5, glyph_primary);
            }
        }
        "sys:security" => {
            let pts = [
                c + Vec2::new(0.0, -s * 0.82),
                c + Vec2::new(s * 0.68, -s * 0.48),
                c + Vec2::new(s * 0.58, s * 0.22),
                c + Vec2::new(0.0, s * 0.82),
                c + Vec2::new(-s * 0.58, s * 0.22),
                c + Vec2::new(-s * 0.68, -s * 0.48),
            ];
            for i in 0..pts.len() {
                painter.line_segment([pts[i], pts[(i + 1) % pts.len()]], stroke);
            }
            painter.line_segment([c + Vec2::new(-s * 0.24, s * 0.02), c + Vec2::new(-s * 0.04, s * 0.26)], deep_stroke);
            painter.line_segment([c + Vec2::new(-s * 0.04, s * 0.26), c + Vec2::new(s * 0.30, -s * 0.22)], deep_stroke);
        }
        _ if entry.id.starts_with("dev:uuid") => {
            // Hash / ID glyph
            painter.line_segment([c + Vec2::new(-s * 0.62, -s * 0.25), c + Vec2::new(s * 0.62, -s * 0.25)], stroke);
            painter.line_segment([c + Vec2::new(-s * 0.62, s * 0.25), c + Vec2::new(s * 0.62, s * 0.25)], stroke);
            painter.line_segment([c + Vec2::new(-s * 0.22, -s * 0.66), c + Vec2::new(-s * 0.34, s * 0.66)], deep_stroke);
            painter.line_segment([c + Vec2::new(s * 0.34, -s * 0.66), c + Vec2::new(s * 0.22, s * 0.66)], deep_stroke);
        }
        _ if entry.id.starts_with("dev:ts") => {
            // Clock glyph
            painter.circle_stroke(c, s * 0.74, stroke);
            painter.line_segment([c, c + Vec2::new(0.0, -s * 0.44)], deep_stroke);
            painter.line_segment([c, c + Vec2::new(s * 0.36, s * 0.16)], stroke);
        }
        _ if entry.id.starts_with("dev:b64") => {
            // Angle code brackets </>
            painter.line_segment([c + Vec2::new(-s * 0.42, -s * 0.40), c + Vec2::new(-s * 0.78, 0.0)], stroke);
            painter.line_segment([c + Vec2::new(-s * 0.78, 0.0), c + Vec2::new(-s * 0.42, s * 0.40)], stroke);
            painter.line_segment([c + Vec2::new(s * 0.42, -s * 0.40), c + Vec2::new(s * 0.78, 0.0)], stroke);
            painter.line_segment([c + Vec2::new(s * 0.78, 0.0), c + Vec2::new(s * 0.42, s * 0.40)], stroke);
            painter.line_segment([c + Vec2::new(-s * 0.14, s * 0.56), c + Vec2::new(s * 0.14, -s * 0.56)], deep_stroke);
        }
        _ => match entry.entry_type.as_str() {
            "web" => {
                painter.circle_stroke(c, s * 0.76, stroke);
                painter.line_segment([c + Vec2::new(-s * 0.76, 0.0), c + Vec2::new(s * 0.76, 0.0)], deep_stroke);
                painter.line_segment([c + Vec2::new(0.0, -s * 0.76), c + Vec2::new(0.0, s * 0.76)], deep_stroke);
            }
            "calculator" => {
                let body = Rect::from_center_size(c, Vec2::new(s * 1.26, s * 1.56));
                painter.rect_stroke(body, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
                let screen = Rect::from_center_size(c + Vec2::new(0.0, -s * 0.36), Vec2::new(s * 0.84, s * 0.34));
                painter.rect_filled(screen, CornerRadius::same(1), glyph_primary);
                for (dx, dy) in [(-0.28_f32, 0.22_f32), (0.28, 0.22), (-0.28, 0.54), (0.28, 0.54)] {
                    painter.circle_filled(c + Vec2::new(s * dx, s * dy), 1.3, ORANGE_DEEP);
                }
            }
            "command" => {
                painter.line_segment([c + Vec2::new(-s * 0.68, -s * 0.44), c + Vec2::new(-s * 0.12, 0.0)], stroke);
                painter.line_segment([c + Vec2::new(-s * 0.12, 0.0), c + Vec2::new(-s * 0.68, s * 0.44)], stroke);
                painter.line_segment([c + Vec2::new(s * 0.06, s * 0.44), c + Vec2::new(s * 0.72, s * 0.44)], deep_stroke);
            }
            "clipboard" => {
                let board = Rect::from_center_size(c + Vec2::new(0.0, s * 0.12), Vec2::new(s * 1.24, s * 1.38));
                painter.rect_stroke(board, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
                let clip = Rect::from_center_size(c + Vec2::new(0.0, -s * 0.58), Vec2::new(s * 0.62, s * 0.30));
                painter.rect_filled(clip, CornerRadius::same(1), glyph_primary);
            }
            "file" => {
                let doc = Rect::from_center_size(c, Vec2::new(s * 1.18, s * 1.50));
                painter.rect_stroke(doc, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
                painter.line_segment([c + Vec2::new(-s * 0.34, -s * 0.16), c + Vec2::new(s * 0.34, -s * 0.16)], deep_stroke);
                painter.line_segment([c + Vec2::new(-s * 0.34, s * 0.24), c + Vec2::new(s * 0.22, s * 0.24)], deep_stroke);
            }
            "window" => {
                let win = Rect::from_center_size(c, Vec2::new(s * 1.48, s * 1.22));
                painter.rect_stroke(win, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
                painter.line_segment(
                    [Pos2::new(win.left(), win.top() + s * 0.36), Pos2::new(win.right(), win.top() + s * 0.36)],
                    deep_stroke,
                );
            }
            "port_kill" => {
                // Lightning bolt / kill glyph
                painter.line_segment([c + Vec2::new(s * 0.18, -s * 0.78), c + Vec2::new(-s * 0.44, s * 0.06)], stroke);
                painter.line_segment([c + Vec2::new(-s * 0.44, s * 0.06), c + Vec2::new(s * 0.10, s * 0.06)], stroke);
                painter.line_segment([c + Vec2::new(s * 0.10, s * 0.06), c + Vec2::new(-s * 0.22, s * 0.78)], deep_stroke);
                painter.line_segment([c + Vec2::new(-s * 0.22, s * 0.78), c + Vec2::new(s * 0.46, -s * 0.10)], deep_stroke);
                painter.line_segment([c + Vec2::new(s * 0.46, -s * 0.10), c + Vec2::new(-s * 0.06, -s * 0.10)], deep_stroke);
            }
            "color_picker" => {
                // Eyedropper glyph
                painter.line_segment([c + Vec2::new(-s * 0.56, s * 0.56), c + Vec2::new(s * 0.28, -s * 0.28)], stroke);
                painter.line_segment([c + Vec2::new(s * 0.02, -s * 0.56), c + Vec2::new(s * 0.56, -s * 0.02)], deep_stroke);
                painter.circle_filled(c + Vec2::new(s * 0.42, -s * 0.42), 2.8, glyph_primary);
                painter.circle_filled(c + Vec2::new(-s * 0.62, s * 0.62), 1.6, ORANGE_DEEP);
            }
            "action" => {
                draw_arc(painter, c, s * 0.72, 0.35, 5.65, stroke);
                let tip = Pos2::new(c.x + s * 0.68, c.y - s * 0.36);
                painter.line_segment([tip, tip + Vec2::new(-s * 0.45, 0.0)], stroke);
                painter.line_segment([tip, tip + Vec2::new(0.0, -s * 0.45)], stroke);
            }
            _ => {
                let letter = entry
                    .name
                    .trim()
                    .chars()
                    .next()
                    .map(|ch| ch.to_uppercase().to_string())
                    .unwrap_or_else(|| "?".to_string());
                painter.text(
                    c,
                    egui::Align2::CENTER_CENTER,
                    letter,
                    egui::FontId::proportional(14.0),
                    glyph_primary,
                );
            }
        },
    }
}

fn draw_arc(painter: &Painter, center: Pos2, radius: f32, start: f32, end: f32, stroke: Stroke) {
    let steps = 16;
    let mut prev = None;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let a = start + (end - start) * t;
        let pt = Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius);
        if let Some(p) = prev {
            painter.line_segment([p, pt], stroke);
        }
        prev = Some(pt);
    }
}
