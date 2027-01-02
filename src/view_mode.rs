//! ViewMode state machine and Switchblade-inspired split-pane / footer helpers.

use crate::theme::Palette;
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Stroke, Vec2};
use std::path::PathBuf;

/// Expanded height for rich 40% / 60% split-pane modes.
pub const SPLIT_PANE_HEIGHT: f32 = 520.0;
/// Fraction of window width reserved for the right detail/preview pane.
pub const SPLIT_RIGHT_FRACTION: f32 = 0.60;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ViewMode {
    #[default]
    Search,
    ClipboardSplit,
    StorageExplorer(PathBuf),
    WeatherCard,
    EmojiPicker,
}

impl ViewMode {
    pub fn is_split(&self) -> bool {
        !matches!(self, Self::Search)
    }

    pub fn right_pane_width(&self, total_width: f32) -> f32 {
        (total_width * SPLIT_RIGHT_FRACTION).round().max(260.0)
    }
}

/// Draws the tiny monochrome Cenrust geometric emblem on the far left of the footer.
pub fn draw_monochrome_brand_mark(painter: &egui::Painter, center: Pos2, color: Color32) {
    let r = 5.5_f32;
    let stroke = Stroke::new(1.3_f32, color);
    painter.circle_stroke(center, r, stroke);
    painter.line_segment(
        [
            Pos2::new(center.x - r * 0.45, center.y + r * 0.45),
            Pos2::new(center.x + r * 0.45, center.y - r * 0.45),
        ],
        stroke,
    );
    painter.circle_filled(
        Pos2::new(center.x + r * 0.45, center.y - r * 0.45),
        1.4,
        color,
    );
}

/// Draws a rounded dark keycap badge (`4px` radius, `1px` border) right-to-left and returns the
/// next x-coordinate to the left.
pub fn draw_keycap(
    painter: &egui::Painter,
    right_x: f32,
    center_y: f32,
    label: &str,
    p: Palette,
) -> f32 {
    let font = FontId::proportional(10.5);
    let galley = painter.layout_no_wrap(label.to_string(), font, p.text_muted);
    let pad_x = 5.5_f32;
    let pill_w = (galley.size().x + pad_x * 2.0).max(20.0);
    let pill_h = 18.0_f32;
    let rect = Rect::from_min_size(
        Pos2::new(right_x - pill_w, center_y - pill_h * 0.5),
        Vec2::new(pill_w, pill_h),
    );
    let cr = CornerRadius::same(4);
    painter.rect_filled(rect, cr, p.keycap_bg);
    painter.rect_stroke(
        rect,
        cr,
        Stroke::new(1.0_f32, p.keycap_border),
        egui::StrokeKind::Inside,
    );
    painter.galley(
        Pos2::new(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        p.text_muted,
    );
    rect.left()
}

/// Draws a slim Switchblade-style footer with a top hairline, monochrome brand mark on the left,
/// optional status text, and right-aligned tactile keycap hints.
pub fn draw_keycap_footer(
    painter: &egui::Painter,
    footer_rect: Rect,
    p: Palette,
    primary_label: &str,
    left_status: Option<&str>,
    show_actions_hint: bool,
) {
    painter.line_segment(
        [
            Pos2::new(footer_rect.left() + 8.0, footer_rect.top()),
            Pos2::new(footer_rect.right() - 8.0, footer_rect.top()),
        ],
        Stroke::new(1.0_f32, p.line),
    );

    let cy = footer_rect.center().y;
    draw_monochrome_brand_mark(
        painter,
        Pos2::new(footer_rect.left() + 18.0, cy),
        p.text_muted,
    );

    if let Some(status) = left_status {
        painter.text(
            Pos2::new(footer_rect.left() + 32.0, cy),
            Align2::LEFT_CENTER,
            status,
            FontId::proportional(11.0),
            p.text_muted,
        );
    }

    let mut x = footer_rect.right() - 12.0;

    if show_actions_hint {
        x = draw_keycap(painter, x, cy, "K", p) - 4.0;
        x = draw_keycap(painter, x, cy, "Ctrl", p) - 6.0;
        let lbl = painter.text(
            Pos2::new(x, cy),
            Align2::RIGHT_CENTER,
            "Actions",
            FontId::proportional(11.0),
            p.text_muted,
        );
        x -= lbl.width() + 14.0;
    }

    x = draw_keycap(painter, x, cy, "↵", p) - 6.0;
    painter.text(
        Pos2::new(x, cy),
        Align2::RIGHT_CENTER,
        primary_label,
        FontId::proportional(11.0),
        p.text_muted,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_mode_split_detection() {
        assert!(!ViewMode::Search.is_split());
        assert!(ViewMode::ClipboardSplit.is_split());
        assert!(ViewMode::StorageExplorer(PathBuf::from(".")).is_split());
        assert!(ViewMode::WeatherCard.is_split());
        assert!(ViewMode::EmojiPicker.is_split());
    }

    #[test]
    fn right_pane_width_uses_sixty_percent() {
        assert_eq!(ViewMode::ClipboardSplit.right_pane_width(700.0), 420.0);
        assert_eq!(ViewMode::Search.right_pane_width(300.0), 260.0);
    }
}
