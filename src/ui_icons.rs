use crate::indexer::AppEntry;
use eframe::egui::{self, Color32, CornerRadius, Painter, Pos2, Rect, Stroke, Vec2};
use std::f32::consts::TAU;

pub const ORANGE_BRIGHT: Color32 = Color32::from_rgb(0xFF, 0x92, 0x30);
pub const ORANGE_DEEP: Color32 = Color32::from_rgb(0xE6, 0x39, 0x00);

fn paint_badge_bg(painter: &Painter, rect: Rect, accent: Color32) {
    painter.rect_filled(
        rect,
        CornerRadius::same(7),
        Color32::from_rgba_unmultiplied(24, 19, 24, 210),
    );
    painter.rect_stroke(
        rect,
        CornerRadius::same(7),
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 140)),
        egui::StrokeKind::Inside,
    );
}

pub fn draw_magnifying_glass(painter: &Painter, rect: Rect, color: Color32) {
    let c = rect.center() - Vec2::new(rect.width() * 0.08, rect.height() * 0.08);
    let r = rect.width().min(rect.height()) * 0.30;
    let stroke = Stroke::new(1.9_f32, color);
    painter.circle_stroke(c, r, stroke);
    let dir = Vec2::new(0.707, 0.707);
    painter.line_segment([c + dir * r, c + dir * (r + rect.width() * 0.24)], stroke);
}

pub fn draw_vector_icon(painter: &Painter, rect: Rect, entry: &AppEntry) {
    let accent = match entry.id.as_str() {
        "sys:shutdown" => Color32::from_rgb(0xFF, 0x6B, 0x57),
        "sys:restart" => ORANGE_BRIGHT,
        "sys:lock" => Color32::from_rgb(0xFF, 0xA8, 0x4C),
        "sys:sleep" => Color32::from_rgb(0xFF, 0x9C, 0x5E),
        "sys:recycle" => Color32::from_rgb(0xF8, 0x71, 0x71),
        _ => ORANGE_BRIGHT,
    };

    paint_badge_bg(painter, rect, accent);
    let stroke = Stroke::new(1.5_f32, accent);
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.30;

    match entry.id.as_str() {
        "sys:lock" => {
            let body = Rect::from_center_size(c + Vec2::new(0.0, s * 0.28), Vec2::new(s * 1.35, s * 1.0));
            painter.rect_stroke(body, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
            draw_arc(painter, c + Vec2::new(0.0, -s * 0.22), s * 0.44, std::f32::consts::PI, TAU, stroke);
        }
        "sys:sleep" => {
            draw_arc(painter, c, s * 0.78, 0.65, 5.2, stroke);
            draw_arc(painter, c + Vec2::new(s * 0.34, -s * 0.24), s * 0.56, 1.3, 4.7, Stroke::new(1.3_f32, ORANGE_DEEP));
        }
        "sys:restart" => {
            draw_arc(painter, c, s * 0.72, 0.35, 5.65, stroke);
            let tip = Pos2::new(c.x + s * 0.68, c.y - s * 0.36);
            painter.line_segment([tip, tip + Vec2::new(-s * 0.45, 0.0)], stroke);
            painter.line_segment([tip, tip + Vec2::new(0.0, -s * 0.45)], stroke);
        }
        "sys:shutdown" => {
            draw_arc(painter, c + Vec2::new(0.0, s * 0.08), s * 0.72, -0.95, 4.09, stroke);
            painter.line_segment([c + Vec2::new(0.0, -s * 0.85), c + Vec2::new(0.0, s * 0.02)], stroke);
        }
        "sys:recycle" => {
            painter.line_segment([c + Vec2::new(-s * 0.78, -s * 0.42), c + Vec2::new(s * 0.78, -s * 0.42)], stroke);
            painter.line_segment([c + Vec2::new(-s * 0.32, -s * 0.72), c + Vec2::new(s * 0.32, -s * 0.72)], stroke);
            let bin = Rect::from_min_max(c + Vec2::new(-s * 0.58, -s * 0.42), c + Vec2::new(s * 0.58, s * 0.78));
            painter.rect_stroke(bin, CornerRadius::same(1), stroke, egui::StrokeKind::Middle);
        }
        "sys:settings" | "sys:cenrust-settings" => {
            painter.circle_stroke(c, s * 0.42, stroke);
            for i in 0..8 {
                let ang = (i as f32) * (TAU / 8.0);
                let p0 = Pos2::new(c.x + ang.cos() * s * 0.58, c.y + ang.sin() * s * 0.58);
                let p1 = Pos2::new(c.x + ang.cos() * s * 0.88, c.y + ang.sin() * s * 0.88);
                painter.line_segment([p0, p1], stroke);
            }
        }
        "sys:taskmgr" => {
            let pts = [
                c + Vec2::new(-s * 0.85, s * 0.1),
                c + Vec2::new(-s * 0.40, s * 0.1),
                c + Vec2::new(-s * 0.15, -s * 0.65),
                c + Vec2::new(s * 0.22, s * 0.68),
                c + Vec2::new(s * 0.48, s * 0.1),
                c + Vec2::new(s * 0.85, s * 0.1),
            ];
            for pair in pts.windows(2) {
                painter.line_segment([pair[0], pair[1]], stroke);
            }
        }
        "sys:control" => {
            for (dx, knob) in [(-s * 0.55, -0.25f32), (0.0, 0.30), (s * 0.55, -0.40)] {
                painter.line_segment([c + Vec2::new(dx, -s * 0.75), c + Vec2::new(dx, s * 0.75)], Stroke::new(1.2_f32, ORANGE_DEEP));
                painter.circle_filled(c + Vec2::new(dx, s * knob), 2.3, accent);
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
        }
        _ => match entry.entry_type.as_str() {
            "web" => {
                painter.circle_stroke(c, s * 0.78, stroke);
                painter.line_segment([c + Vec2::new(-s * 0.78, 0.0), c + Vec2::new(s * 0.78, 0.0)], stroke);
                painter.line_segment([c + Vec2::new(0.0, -s * 0.78), c + Vec2::new(0.0, s * 0.78)], stroke);
            }
            "calculator" => {
                let body = Rect::from_center_size(c, Vec2::new(s * 1.25, s * 1.55));
                painter.rect_stroke(body, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
                let screen = Rect::from_center_size(c + Vec2::new(0.0, -s * 0.36), Vec2::new(s * 0.82, s * 0.34));
                painter.rect_filled(screen, CornerRadius::same(1), accent);
            }
            "command" => {
                painter.line_segment([c + Vec2::new(-s * 0.68, -s * 0.45), c + Vec2::new(-s * 0.12, 0.0)], stroke);
                painter.line_segment([c + Vec2::new(-s * 0.12, 0.0), c + Vec2::new(-s * 0.68, s * 0.45)], stroke);
                painter.line_segment([c + Vec2::new(s * 0.05, s * 0.45), c + Vec2::new(s * 0.72, s * 0.45)], stroke);
            }
            "clipboard" => {
                let board = Rect::from_center_size(c + Vec2::new(0.0, s * 0.12), Vec2::new(s * 1.25, s * 1.4));
                painter.rect_stroke(board, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
                let clip = Rect::from_center_size(c + Vec2::new(0.0, -s * 0.58), Vec2::new(s * 0.62, s * 0.32));
                painter.rect_filled(clip, CornerRadius::same(1), accent);
            }
            "file" => {
                let doc = Rect::from_center_size(c, Vec2::new(s * 1.18, s * 1.52));
                painter.rect_stroke(doc, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
                painter.line_segment([c + Vec2::new(-s * 0.35, -s * 0.1), c + Vec2::new(s * 0.35, -s * 0.1)], stroke);
                painter.line_segment([c + Vec2::new(-s * 0.35, s * 0.28), c + Vec2::new(s * 0.20, s * 0.28)], stroke);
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
                    egui::FontId::proportional(13.0),
                    ORANGE_BRIGHT,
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
