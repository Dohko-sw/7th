//! Draws where a new character begins: the places in the panel, and beside it the map with a pin
//! on each ([`crate::relief`]).

use larp_ui::primitives::Rect;
use larp_ui::theme::{Rgba, ty, vd};
use larp_ui::views::Painter;

use crate::menu::{Hit, Menu};
use crate::menu_paint::fit;
use crate::relief::{COLUMNS, LINE_M, LINES, SOUTH, STEP_M, WEST};

const PIN: f32 = 13.0;
/// Around the map.
const EDGE: f32 = 56.0;

/// Metres of the map to the screen.
struct View {
    x: f32,
    y: f32,
    scale: f32,
}

impl View {
    fn within(area: Rect) -> View {
        let (w, h) = ((COLUMNS - 1) as f32 * STEP_M, (LINES - 1) as f32 * STEP_M);
        let scale = ((area.w - 2.0 * EDGE) / w).min((area.h - 2.0 * EDGE) / h).max(0.001);
        View { x: area.x + (area.w - w * scale) * 0.5, y: area.y + (area.h - h * scale) * 0.5, scale }
    }

    fn at(&self, x: f32, y: f32) -> [f32; 2] {
        let top = SOUTH + (LINES - 1) as f32 * STEP_M;
        [self.x + (x - WEST) * self.scale, self.y + (top - y) * self.scale]
    }
}

/// A place in the panel: its number on the map, its name and a few words.
pub(crate) fn place(p: &mut Painter, m: &Menu, at: usize, r: Rect, chosen: bool) {
    let Some(start) = m.known.starts.places.get(at) else { return };
    let (cx, cy) = (r.x + 36.0, r.y + r.h * 0.5);
    pin(p, at, [cx, cy], 16.0, chosen);
    let x = r.x + 72.0;
    let room = r.right() - 16.0 - x;
    let (name, about) = (fit(p, &start.name, room, ty::ROW), fit(p, &start.about, room, ty::HINT));
    p.text(&name, x, r.y + 32.0, ty::ROW, vd::TEXT, false);
    p.text(&about, x, r.y + 54.0, ty::HINT, vd::TEXT_DIM, false);
}

fn pin(p: &mut Painter, at: usize, [x, y]: [f32; 2], radius: f32, lit: bool) {
    let round = |r: f32| Rect::new(x - r, y - r, 2.0 * r, 2.0 * r);
    if lit {
        p.rect(round(radius + 8.0), vd::ACCENT.with_alpha(70), radius + 8.0);
    }
    p.rect(round(radius + 2.0), vd::TEXT, radius + 2.0);
    p.rect(round(radius), if lit { vd::ACCENT } else { Rgba::hex(0x0E1420) }, radius);
    p.text_center(&(at + 1).to_string(), x, y + 5.0, ty::HINT, vd::TEXT);
}

pub(crate) fn map(p: &mut Painter, m: &mut Menu, area: Rect) {
    p.gradient(area, [Rgba::hex(0x0A1626), Rgba::hex(0x0C1D33), Rgba::hex(0x081120)], 120.0, 0.0);
    // The person behind it is not to be turned from here.
    m.zones.push((area, Hit::Panel));
    let v = View::within(area);
    let drawing = m.known.relief.clone();
    let thick = LINE_M * v.scale;
    for (runs, colour) in [(&drawing.land, Rgba::hex(0x24324A)), (&drawing.high, Rgba::hex(0x34486A))] {
        for &[a, b, y] in runs {
            let from = v.at(a, y);
            // A hair over the next, for no line of sea shows between two.
            p.rect(Rect::new(from[0], from[1] - thick * 0.5, (b - a) * v.scale, thick + 0.6), colour, 0.0);
        }
    }
    for &[ax, ay, bx, by] in &drawing.coast {
        p.segment(v.at(ax, ay), v.at(bx, by), 1.5, Rgba::hex(0x6EA8FF).with_alpha(150));
    }
    let starts = m.known.starts.clone();
    // The one lit last, over the others.
    let mut order: Vec<usize> = (0..starts.places.len()).filter(|i| *i != m.focus).collect();
    order.extend((m.focus < starts.places.len()).then_some(m.focus));
    for i in order {
        let (start, lit) = (&starts.places[i], i == m.focus);
        let at = v.at(start.pos[0], start.pos[1]);
        let token = if lit { ty::ROW } else { ty::HINT };
        let w = p.measure(&start.name, token, false) + 28.0;
        let h = if lit { 38.0 } else { 28.0 };
        // Beside its pin, on the side where there is room.
        let left = at[0] + PIN + 12.0 + w > area.right() - 12.0;
        let x = if left { at[0] - PIN - 12.0 - w } else { at[0] + PIN + 12.0 };
        let label = Rect::new(x, at[1] - h * 0.5, w, h);
        p.rect_corners(label, if lit { vd::ACCENT } else { vd::SURFACE_0.with_alpha(215) }, [12.0, 4.0, 12.0, 4.0]);
        p.text_center(&start.name, x + w * 0.5, at[1] + if lit { 6.0 } else { 5.0 }, token, vd::TEXT);
        pin(p, i, at, PIN, lit);
        m.zones.push((label, Hit::Pin(i)));
        m.zones.push((Rect::new(at[0] - PIN - 8.0, at[1] - PIN - 8.0, 2.0 * PIN + 16.0, 2.0 * PIN + 16.0), Hit::Pin(i)));
    }
    let text = "Clique sur un point pour commencer là";
    let (cx, y) = (area.x + area.w * 0.5, area.bottom() - 22.0);
    p.text_center(text, cx, y, ty::HINT, vd::TEXT_DIM);
}
