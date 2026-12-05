//! The raster test card (design spec §4.4 Identify, §4.7 empty projector): a full-raster grid,
//! centre cross, edge ticks, corner blocks in the handle colours, the projector's name, id and
//! resolution and a running frame counter. Drawn over the projector output by the editor, so the
//! edges of the throw can be found on the wall.

use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, Vec2};
use lumencast_core::Projector;

use crate::theme::{self, HANDLES};

pub const IDENTIFY_SECONDS: f64 = 5.0;
/// Brightness of the card on the editor's raster for a projector without surfaces.
pub const EMPTY_GAIN: f32 = 0.35;
pub const TIP: &str = "Tip: turn off keystone on the projector and use its native resolution.";

#[derive(Clone)]
pub struct Card {
    /// `P1 · Projector 1 · 1920×1200`.
    pub title: String,
    pub frame: u32,
}

impl Card {
    pub fn for_projector(p: &Projector, frame: u32) -> Self {
        Self { title: format!("P{} · {} · {}×{}", p.id, p.name, p.width, p.height), frame }
    }
}

/// Paints the card over `rect` at brightness `gain` (0..1). `labels` adds the name, frame
/// counter and tip (the editor's empty state leaves them out for its own block).
pub fn paint(painter: &Painter, rect: Rect, card: &Card, gain: f32, labels: bool) {
    paint_with(painter, rect, card, gain, labels, true);
}

/// Like [`paint`], but on a projector output: no black backdrop, so the projector guides drawn
/// in the output image underneath (outlines, crosshair, the mouse position) stay visible.
pub fn paint_over_output(painter: &Painter, rect: Rect, card: &Card) {
    paint_with(painter, rect, card, 1.0, true, false);
}

fn paint_with(painter: &Painter, rect: Rect, card: &Card, gain: f32, labels: bool, backdrop: bool) {
    let white = |a: f32| Color32::from_white_alpha((255.0 * a * gain).round() as u8);
    let painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    if backdrop {
        painter.rect_filled(rect, 0, Color32::BLACK);
    }
    let cell = rect.width() / 16.0;
    let grid = Stroke::new(1.0, white(0.35));
    let mut x = rect.left() + cell;
    while x < rect.right() - 0.5 {
        painter.vline(x, rect.y_range(), grid);
        x += cell;
    }
    let rows = (rect.height() / cell).round().max(1.0);
    let row_h = rect.height() / rows;
    let mut y = rect.top() + row_h;
    while y < rect.bottom() - 0.5 {
        painter.hline(rect.x_range(), y, grid);
        y += row_h;
    }
    let strong = Stroke::new(2.0, white(0.9));
    painter.rect_stroke(rect.shrink(1.0), 0, strong, egui::StrokeKind::Inside);
    let c = rect.center();
    let arm = rect.height() * 0.08;
    painter.line_segment([c - Vec2::new(arm, 0.0), c + Vec2::new(arm, 0.0)], strong);
    painter.line_segment([c - Vec2::new(0.0, arm), c + Vec2::new(0.0, arm)], strong);
    painter.circle_stroke(c, arm * 0.6, Stroke::new(1.0, white(0.6)));
    let tick = (rect.height() * 0.02).max(4.0);
    for i in 1..32 {
        let t = i as f32 / 32.0;
        let len = if i % 4 == 0 { tick * 2.0 } else { tick };
        let x = egui::lerp(rect.x_range(), t);
        let y = egui::lerp(rect.y_range(), t);
        painter.vline(x, egui::Rangef::new(rect.top(), rect.top() + len), strong);
        painter.vline(x, egui::Rangef::new(rect.bottom() - len, rect.bottom()), strong);
        painter.hline(egui::Rangef::new(rect.left(), rect.left() + len), y, strong);
        painter.hline(egui::Rangef::new(rect.right() - len, rect.right()), y, strong);
    }
    let block = Vec2::splat(rect.height() * 0.07);
    let corners = [
        Rect::from_min_size(rect.left_top(), block),
        Rect::from_min_size(Pos2::new(rect.right() - block.x, rect.top()), block),
        Rect::from_min_size(rect.right_bottom() - block, block),
        Rect::from_min_size(Pos2::new(rect.left(), rect.bottom() - block.y), block),
    ];
    for (r, color) in corners.iter().zip(HANDLES) {
        painter.rect_filled(*r, 0, color.gamma_multiply(gain));
    }
    if !labels {
        return;
    }
    let size = (rect.height() * 0.05).max(9.0);
    let pill = |at: Pos2, text: &str, font: FontId, color: Color32| {
        let g = painter.layout_no_wrap(text.to_string(), font, color);
        let bg = Rect::from_center_size(at, g.size() + Vec2::new(size, size * 0.5));
        painter.rect_filled(bg, 0, Color32::BLACK);
        painter.galley(bg.center() - g.size() / 2.0, g, color);
    };
    pill(c - Vec2::new(0.0, arm + size * 1.4), &card.title, FontId::new(size, theme::semibold()), white(1.0));
    pill(
        c + Vec2::new(0.0, arm + size * 1.2),
        &format!("frame {}", card.frame),
        theme::mono_size(size * 0.8),
        white(1.0),
    );
    painter.text(
        Pos2::new(c.x, rect.bottom() - block.y - size * 0.6),
        Align2::CENTER_BOTTOM,
        TIP,
        FontId::proportional(size * 0.6),
        white(0.8),
    );
}
