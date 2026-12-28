//! The emblem of a level, as the game draws it over its picture
//! (`seventh_proto::emblem` holds its lines).
use crate::theme;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Stroke, StrokeKind, pos2, vec2};
use seventh_proto::emblem::{Frame, Line, RIM, TIERS, closed, globe, tier_of};

const DISC: Color32 = Color32::from_rgb(14, 20, 32);
const DEEP: Color32 = Color32::from_rgb(31, 98, 208);
const SOFT: Color32 = Color32::from_rgb(120, 132, 152);
const PALE: Color32 = Color32::from_rgb(190, 215, 255);

pub fn tier_name(level: u16) -> &'static str {
    TIERS[tier_of(level)].1
}

fn strokes(p: &egui::Painter, c: Pos2, r: f32, lines: &[Line], color: Color32) {
    for (a, b, w) in lines {
        let at = |v: &[f32; 2]| pos2(c.x + v[0] * r, c.y + v[1] * r);
        p.line_segment([at(a), at(b)], Stroke::new((w * r).max(1.0), color));
    }
}

/// The emblem of `level`, its globe of radius `r` around `c`; frames reach
/// up to 2.5 `r` on the sides and 2 `r` above.
pub fn paint(p: &egui::Painter, c: Pos2, r: f32, level: u16) {
    let tier = tier_of(level);
    let frame = TIERS[tier].2;
    let plate = if tier >= 7 { DEEP } else { DISC };
    let line = if (4..=6).contains(&tier) { theme::ACCENT } else { Color32::WHITE };
    let mesh = match tier {
        0 | 1 => SOFT,
        9 => PALE,
        _ => theme::ACCENT,
    };
    let corners = frame.plate();
    strokes(p, c, r, &frame.around(), line);
    if frame == Frame::Compass {
        for (x, y) in [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)] {
            let (tip, foot) = (c + vec2(x, y) * 1.78 * r, c + vec2(x, y) * 1.15 * r);
            let side = vec2(-y, x) * 0.3 * r;
            p.add(egui::Shape::convex_polygon(vec![tip, foot + side, foot - side], line, Stroke::NONE));
        }
    }
    if corners.is_empty() {
        if matches!(frame, Frame::TwoRings | Frame::Compass) {
            p.circle_stroke(c, 1.25 * r, Stroke::new(RIM * r, line));
        }
        p.circle(c, r * (1.0 + RIM * 0.5), plate, Stroke::new(RIM * r, line));
    } else {
        // Star and seal are not convex: a fan from the middle fills any of them.
        let at = |v: &[f32; 2]| pos2(c.x + v[0] * r, c.y + v[1] * r);
        for (i, a) in corners.iter().enumerate() {
            let b = &corners[(i + 1) % corners.len()];
            p.add(egui::Shape::convex_polygon(vec![c, at(a), at(b)], plate, Stroke::new(1.0, plate)));
        }
        let mut rim = Vec::new();
        closed(&mut rim, &corners, RIM);
        strokes(p, c, r, &rim, line);
        p.circle_stroke(c, r, Stroke::new(0.075 * r, mesh));
    }
    let text = level.to_string();
    let size = r * [1.0, 0.94, 0.8, 0.64][text.len().clamp(1, 4) - 1];
    let galley = p.layout_no_wrap(text, FontId::new(size, theme::semibold()), Color32::WHITE);
    let gap = [(galley.size().x * 0.5 + 1.5) / r, size * 0.46 / r];
    strokes(p, c, r, &globe(gap), mesh);
    p.galley(c - galley.size() * 0.5, galley, Color32::WHITE);
}

/// The way to the next level: a graduated bar, `part` of it blue.
pub fn bar(p: &egui::Painter, rect: egui::Rect, part: f32) {
    p.rect_filled(rect, 2, Color32::from_white_alpha(26));
    let mut full = rect;
    full.set_width(rect.width() * part.clamp(0.0, 1.0));
    p.rect_filled(full, 2, theme::ACCENT);
    for i in 1..10 {
        let x = rect.left() + rect.width() * i as f32 / 10.0;
        p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(1.5, Color32::from_black_alpha(170)));
    }
    p.rect_stroke(rect, 2, Stroke::new(1.0, Color32::from_white_alpha(30)), StrokeKind::Outside);
}

/// A short line cut to `width` with an ellipsis.
pub fn cut(p: &egui::Painter, at: Pos2, anchor: Align2, text: &str, font: FontId, color: Color32, width: f32) {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    let galley = p.layout_job(job);
    p.galley(anchor.anchor_size(at, galley.size()).min, galley, color);
}
