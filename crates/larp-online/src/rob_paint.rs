//! What is drawn of a robbery with a bag ([`crate::rob`]): what the key does, the ring that closes
//! while one works, the heat of the drill around it, and what the bag holds.

use larp_ui::theme::Rgba;
use larp_ui::views::Painter;

use crate::look::{self, BLUE, INK, PALE, PAPER, SOFT};
use crate::rob::hand;
use crate::showcase_paint::kilos;

const RING_M: f32 = 30.0;
const HEAT_M: f32 = 41.0;
const PIECES: usize = 48;

/// A part of a circle, from its top and clockwise.
fn arc(p: &mut Painter, c: [f32; 2], r: f32, part: f32, wide: f32, color: Rgba) {
    let n = (PIECES as f32 * part.clamp(0.0, 1.0)).ceil() as usize;
    let at = |i: f32| {
        let (sin, cos) = (i / PIECES as f32 * std::f32::consts::TAU).sin_cos();
        [c[0] + sin * r, c[1] - cos * r]
    };
    for i in 0..n {
        let end = ((i + 1) as f32).min(PIECES as f32 * part);
        p.segment(at(i as f32), at(end), wide, color);
    }
}

pub(crate) fn paint(p: &mut Painter, now: u64) {
    let h = hand();
    let (cx, y) = (p.full_w() * 0.5, p.full_h());
    let hot = look::told(false);
    if let Some(text) = h.text {
        let text = if h.stuck { "Trop chaud : laisse refroidir" } else { text };
        crate::shops_paint::prompt(p, h.key, text);
        if h.part > 0.0 {
            let c = [cx, y * 0.84 - 74.0];
            arc(p, c, RING_M, 1.0, 9.0, INK.with_alpha(150));
            arc(p, c, RING_M, h.part, 6.0, if h.stuck { SOFT } else { BLUE });
            p.text_center(&format!("{}", (h.part * 100.0) as u32), cx, c[1] + 7.0, look::ROW_ON, PAPER);
            if let Some(heat) = h.heat {
                arc(p, c, HEAT_M, 1.0, 5.0, INK.with_alpha(110));
                arc(p, c, HEAT_M, heat, 4.0, if heat > 0.7 || h.stuck { hot } else { PAPER });
            }
        }
    }
    if let Some((text, good)) = h.note(now) {
        look::outlined_center(p, text, cx, y * 0.84 + 44.0, look::ROW_ON, look::told(good));
    }
    if let Some((has, most)) = h.bag {
        let text = format!("Sac : {} / {} kg", kilos(has), kilos(most));
        look::outlined_center(p, &text, cx, y * 0.84 + 72.0, look::SMALL, PALE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fence_as_pictures() {
        for (name, page, focus, tier, level) in [("bags", 0, 2, 1, 50), ("tools", 1, 3, 1, 5), ("drill", 1, 3, 3, 5), ("sells", 2, 0, 1, 5)] {
            let d = std::cell::RefCell::new(crate::shops::tests::fenced(page, focus, tier, level));
            crate::ui::tests::shots(&format!("yas-{name}"), |p| crate::shops_paint::paint(p, &mut d.borrow_mut(), 10_000));
        }
        let mut d = crate::shops::tests::fenced(1, 3, 3, 5);
        d.press_first(crate::menu::vk::ENTER, 9_100);
        assert!(d.paying.is_some());
        let d = std::cell::RefCell::new(d);
        crate::ui::tests::shots("yas-pays", |p| crate::shops_paint::paint(p, &mut d.borrow_mut(), 10_000));
    }

    #[test]
    fn the_work_as_pictures() {
        crate::rob::tests::pose_hand("Maintenir pour percer, relâcher quand ça chauffe", 0.42, Some(0.8), false);
        crate::ui::tests::shots("rob-drill", |p| paint(p, 100));
        crate::rob::tests::pose_hand("Maintenir pour briser la vitrine", 0.7, None, false);
        crate::ui::tests::shots("rob-case", |p| paint(p, 100));
    }
}
