use crate::indexer::AppEntry;
use eframe::egui::{self, Color32, CornerRadius, Painter, Pos2, Rect, Stroke, Vec2};
use std::f32::consts::{PI, TAU};

pub fn draw_magnifying_glass(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let r = size * 0.34;
    let c = center - Vec2::new(size * 0.08, size * 0.08);
    let stroke = Stroke::new(1.5_f32, color);
    painter.circle_stroke(c, r, stroke);
    let dir = Vec2::new(0.707, 0.707);
    painter.line_segment([c + dir * r, c + dir * (r + size * 0.26)], stroke);
}

/// Crisp 1.5px monochrome outline stroke icons with ZERO background boxes.
pub fn draw_action_icon(
    painter: &Painter,
    center: Pos2,
    size: f32,
    entry: &AppEntry,
    color: Color32,
) {
    let stroke = Stroke::new(1.5_f32, color);
    let s = size * 0.42;
    let c = center;

    match entry.id.as_str() {
        "sys:lock" => {
            let body =
                Rect::from_center_size(c + Vec2::new(0.0, s * 0.26), Vec2::new(s * 1.38, s * 1.0));
            painter.rect_stroke(
                body,
                CornerRadius::same(2),
                stroke,
                egui::StrokeKind::Middle,
            );
            draw_arc(
                painter,
                c + Vec2::new(0.0, -s * 0.22),
                s * 0.44,
                PI,
                TAU,
                stroke,
            );
        }
        "sys:sleep" => {
            draw_arc(painter, c, s * 0.80, 0.65, 5.2, stroke);
            draw_arc(
                painter,
                c + Vec2::new(s * 0.34, -s * 0.24),
                s * 0.56,
                1.3,
                4.7,
                stroke,
            );
        }
        "sys:restart" => {
            draw_arc(painter, c, s * 0.74, 0.35, 5.65, stroke);
            let tip = Pos2::new(c.x + s * 0.70, c.y - s * 0.36);
            painter.line_segment([tip, tip + Vec2::new(-s * 0.46, 0.0)], stroke);
            painter.line_segment([tip, tip + Vec2::new(0.0, -s * 0.46)], stroke);
        }
        "sys:shutdown" => {
            draw_arc(
                painter,
                c + Vec2::new(0.0, s * 0.08),
                s * 0.74,
                -0.95,
                4.09,
                stroke,
            );
            painter.line_segment(
                [c + Vec2::new(0.0, -s * 0.86), c + Vec2::new(0.0, s * 0.04)],
                stroke,
            );
        }
        "sys:recycle" => {
            painter.line_segment(
                [
                    c + Vec2::new(-s * 0.78, -s * 0.44),
                    c + Vec2::new(s * 0.78, -s * 0.44),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    c + Vec2::new(-s * 0.32, -s * 0.74),
                    c + Vec2::new(s * 0.32, -s * 0.74),
                ],
                stroke,
            );
            let bin = Rect::from_min_max(
                c + Vec2::new(-s * 0.56, -s * 0.44),
                c + Vec2::new(s * 0.56, s * 0.78),
            );
            painter.rect_stroke(bin, CornerRadius::same(1), stroke, egui::StrokeKind::Middle);
        }
        "sys:settings" | "sys:cenrust-settings" => {
            draw_gear_icon(painter, c, s, stroke);
        }
        "sys:taskmgr" => {
            let pts = [
                c + Vec2::new(-s * 0.90, s * 0.10),
                c + Vec2::new(-s * 0.40, s * 0.10),
                c + Vec2::new(-s * 0.14, -s * 0.68),
                c + Vec2::new(s * 0.22, s * 0.68),
                c + Vec2::new(s * 0.48, s * 0.10),
                c + Vec2::new(s * 0.90, s * 0.10),
            ];
            for pair in pts.windows(2) {
                painter.line_segment([pair[0], pair[1]], stroke);
            }
        }
        "sys:control" => {
            for (dx, knob) in [
                (-s * 0.56, -0.25_f32),
                (0.0, 0.30_f32),
                (s * 0.56, -0.40_f32),
            ] {
                painter.line_segment(
                    [c + Vec2::new(dx, -s * 0.78), c + Vec2::new(dx, s * 0.78)],
                    stroke,
                );
                painter.circle_filled(c + Vec2::new(dx, s * knob), 1.9, color);
            }
        }
        "sys:security" => {
            let pts = [
                c + Vec2::new(0.0, -s * 0.84),
                c + Vec2::new(s * 0.70, -s * 0.48),
                c + Vec2::new(s * 0.58, s * 0.24),
                c + Vec2::new(0.0, s * 0.84),
                c + Vec2::new(-s * 0.58, s * 0.24),
                c + Vec2::new(-s * 0.70, -s * 0.48),
            ];
            for i in 0..pts.len() {
                painter.line_segment([pts[i], pts[(i + 1) % pts.len()]], stroke);
            }
        }
        _ if entry.id.starts_with("dev:uuid") => {
            painter.line_segment(
                [
                    c + Vec2::new(-s * 0.64, -s * 0.26),
                    c + Vec2::new(s * 0.64, -s * 0.26),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    c + Vec2::new(-s * 0.64, s * 0.26),
                    c + Vec2::new(s * 0.64, s * 0.26),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    c + Vec2::new(-s * 0.22, -s * 0.68),
                    c + Vec2::new(-s * 0.34, s * 0.68),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    c + Vec2::new(s * 0.34, -s * 0.68),
                    c + Vec2::new(s * 0.22, s * 0.68),
                ],
                stroke,
            );
        }
        _ if entry.id.starts_with("dev:ts") => {
            painter.circle_stroke(c, s * 0.78, stroke);
            painter.line_segment([c, c + Vec2::new(0.0, -s * 0.44)], stroke);
            painter.line_segment([c, c + Vec2::new(s * 0.36, s * 0.16)], stroke);
        }
        _ if entry.id.starts_with("dev:b64") => {
            painter.line_segment(
                [
                    c + Vec2::new(-s * 0.40, -s * 0.42),
                    c + Vec2::new(-s * 0.78, 0.0),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    c + Vec2::new(-s * 0.78, 0.0),
                    c + Vec2::new(-s * 0.40, s * 0.42),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    c + Vec2::new(s * 0.40, -s * 0.42),
                    c + Vec2::new(s * 0.78, 0.0),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    c + Vec2::new(s * 0.78, 0.0),
                    c + Vec2::new(s * 0.40, s * 0.42),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    c + Vec2::new(-s * 0.14, s * 0.58),
                    c + Vec2::new(s * 0.14, -s * 0.58),
                ],
                stroke,
            );
        }
        _ => match entry.entry_type.as_str() {
            "web" | "file_search" => {
                draw_magnifying_glass(painter, c, size * 0.85, color);
            }
            "calculator" => {
                let body = Rect::from_center_size(c, Vec2::new(s * 1.24, s * 1.56));
                painter.rect_stroke(
                    body,
                    CornerRadius::same(2),
                    stroke,
                    egui::StrokeKind::Middle,
                );
                painter.line_segment(
                    [
                        c + Vec2::new(-s * 0.34, -s * 0.34),
                        c + Vec2::new(s * 0.34, -s * 0.34),
                    ],
                    stroke,
                );
            }
            "command" => {
                painter.line_segment(
                    [
                        c + Vec2::new(-s * 0.68, -s * 0.44),
                        c + Vec2::new(-s * 0.12, 0.0),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        c + Vec2::new(-s * 0.12, 0.0),
                        c + Vec2::new(-s * 0.68, s * 0.44),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        c + Vec2::new(s * 0.06, s * 0.44),
                        c + Vec2::new(s * 0.72, s * 0.44),
                    ],
                    stroke,
                );
            }
            "clipboard" => {
                let board = Rect::from_center_size(
                    c + Vec2::new(0.0, s * 0.12),
                    Vec2::new(s * 1.24, s * 1.38),
                );
                painter.rect_stroke(
                    board,
                    CornerRadius::same(2),
                    stroke,
                    egui::StrokeKind::Middle,
                );
                let clip = Rect::from_center_size(
                    c + Vec2::new(0.0, -s * 0.58),
                    Vec2::new(s * 0.62, s * 0.28),
                );
                painter.rect_stroke(
                    clip,
                    CornerRadius::same(1),
                    stroke,
                    egui::StrokeKind::Middle,
                );
            }
            "file" => {
                draw_doc_icon(painter, c, s, stroke);
            }
            "window" => {
                let win = Rect::from_center_size(c, Vec2::new(s * 1.50, s * 1.22));
                painter.rect_stroke(win, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
                painter.line_segment(
                    [
                        Pos2::new(win.left(), win.top() + s * 0.36),
                        Pos2::new(win.right(), win.top() + s * 0.36),
                    ],
                    stroke,
                );
            }
            "port_kill" => {
                painter.line_segment(
                    [
                        c + Vec2::new(s * 0.18, -s * 0.80),
                        c + Vec2::new(-s * 0.44, s * 0.06),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        c + Vec2::new(-s * 0.44, s * 0.06),
                        c + Vec2::new(s * 0.10, s * 0.06),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        c + Vec2::new(s * 0.10, s * 0.06),
                        c + Vec2::new(-s * 0.22, s * 0.80),
                    ],
                    stroke,
                );
            }
            "color_picker" => {
                painter.line_segment(
                    [
                        c + Vec2::new(-s * 0.56, s * 0.56),
                        c + Vec2::new(s * 0.26, -s * 0.26),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        c + Vec2::new(s * 0.0, -s * 0.56),
                        c + Vec2::new(s * 0.56, 0.0),
                    ],
                    stroke,
                );
                painter.circle_filled(c + Vec2::new(s * 0.42, -s * 0.42), 2.1, color);
            }
            "action" => {
                draw_arc(painter, c, s * 0.74, 0.35, 5.65, stroke);
                let tip = Pos2::new(c.x + s * 0.70, c.y - s * 0.36);
                painter.line_segment([tip, tip + Vec2::new(-s * 0.46, 0.0)], stroke);
                painter.line_segment([tip, tip + Vec2::new(0.0, -s * 0.46)], stroke);
            }
            "snap" => {
                let win = Rect::from_center_size(c, Vec2::new(s * 1.50, s * 1.24));
                painter.rect_stroke(win, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
                painter.line_segment(
                    [Pos2::new(c.x, win.top()), Pos2::new(c.x, win.bottom())],
                    stroke,
                );
            }
            "timer" => {
                painter.circle_stroke(c + Vec2::new(0.0, s * 0.08), s * 0.72, stroke);
                painter.line_segment(
                    [
                        c + Vec2::new(-s * 0.28, -s * 0.80),
                        c + Vec2::new(s * 0.28, -s * 0.80),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [c + Vec2::new(0.0, s * 0.08), c + Vec2::new(0.0, -s * 0.34)],
                    stroke,
                );
                painter.line_segment(
                    [
                        c + Vec2::new(0.0, s * 0.08),
                        c + Vec2::new(s * 0.30, s * 0.26),
                    ],
                    stroke,
                );
            }
            "emoji" => {
                painter.circle_stroke(c, s * 0.78, stroke);
                painter.circle_filled(c + Vec2::new(-s * 0.28, -s * 0.16), 1.3, color);
                painter.circle_filled(c + Vec2::new(s * 0.28, -s * 0.16), 1.3, color);
                draw_arc(
                    painter,
                    c + Vec2::new(0.0, s * 0.02),
                    s * 0.42,
                    0.4,
                    2.74,
                    stroke,
                );
            }
            "storage" => {
                let top = c + Vec2::new(-s * 0.72, -s * 0.42);
                let b1 = Rect::from_min_size(top, Vec2::new(s * 1.44, s * 0.30));
                let b2 = Rect::from_min_size(
                    top + Vec2::new(0.0, s * 0.48),
                    Vec2::new(s * 1.00, s * 0.30),
                );
                let b3 = Rect::from_min_size(
                    top + Vec2::new(0.0, s * 0.96),
                    Vec2::new(s * 0.62, s * 0.30),
                );
                for b in [b1, b2, b3] {
                    painter.rect_stroke(b, CornerRadius::same(1), stroke, egui::StrokeKind::Middle);
                }
            }
            "uninstall" => {
                let box_r = Rect::from_center_size(c, Vec2::new(s * 1.36, s * 1.36));
                painter.rect_stroke(
                    box_r,
                    CornerRadius::same(2),
                    stroke,
                    egui::StrokeKind::Middle,
                );
                painter.line_segment(
                    [
                        c + Vec2::new(-s * 0.34, -s * 0.34),
                        c + Vec2::new(s * 0.34, s * 0.34),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        c + Vec2::new(s * 0.34, -s * 0.34),
                        c + Vec2::new(-s * 0.34, s * 0.34),
                    ],
                    stroke,
                );
            }
            "weather" => {
                painter.circle_stroke(c + Vec2::new(s * 0.18, -s * 0.20), s * 0.38, stroke);
                let base = Rect::from_center_size(
                    c + Vec2::new(-s * 0.08, s * 0.26),
                    Vec2::new(s * 1.24, s * 0.56),
                );
                painter.rect_stroke(
                    base,
                    CornerRadius::same(4),
                    stroke,
                    egui::StrokeKind::Middle,
                );
            }
            "script" => {
                painter.line_segment(
                    [
                        c + Vec2::new(-s * 0.64, -s * 0.44),
                        c + Vec2::new(-s * 0.10, 0.0),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        c + Vec2::new(-s * 0.10, 0.0),
                        c + Vec2::new(-s * 0.64, s * 0.44),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        c + Vec2::new(s * 0.08, s * 0.42),
                        c + Vec2::new(s * 0.66, s * 0.42),
                    ],
                    stroke,
                );
            }
            _ => {
                draw_doc_icon(painter, c, s, stroke);
            }
        },
    }
}

pub fn draw_gear_icon(painter: &Painter, c: Pos2, s: f32, stroke: Stroke) {
    painter.circle_stroke(c, s * 0.42, stroke);
    for i in 0..8 {
        let ang = (i as f32) * (TAU / 8.0);
        let p0 = Pos2::new(c.x + ang.cos() * s * 0.60, c.y + ang.sin() * s * 0.60);
        let p1 = Pos2::new(c.x + ang.cos() * s * 0.90, c.y + ang.sin() * s * 0.90);
        painter.line_segment([p0, p1], stroke);
    }
}

pub fn draw_doc_icon(painter: &Painter, c: Pos2, s: f32, stroke: Stroke) {
    let pts = [
        c + Vec2::new(-s * 0.62, -s * 0.80),
        c + Vec2::new(s * 0.22, -s * 0.80),
        c + Vec2::new(s * 0.62, -s * 0.40),
        c + Vec2::new(s * 0.62, s * 0.80),
        c + Vec2::new(-s * 0.62, s * 0.80),
    ];
    for i in 0..pts.len() {
        painter.line_segment([pts[i], pts[(i + 1) % pts.len()]], stroke);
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
