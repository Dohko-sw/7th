//! What the online screens share so that they sit with the game's own: its pause menu's dark panel,
//! white highlight and thin lines, its outlined words over the picture, its flat bars with a dark
//! edge. The game's pink is our blue. Sizes are in units of a 1080-line screen.
//!
//! The measures of the game's menus are those of VISE's UI kit (letilav0/VISE, MIT,
//! `scripts/lib/ui_kit_look.luau`); its bars and discs were measured on a picture of the game.

use larp_ui::primitives::Rect;
use larp_ui::theme::{Rgba, TypeToken, vd};
use larp_ui::views::Painter;

use crate::pad::{named, shown, way};

/// The game's panels, and the words on its highlight.
pub(crate) const INK: Rgba = Rgba::hex(0x20202C);
/// Its words, and the highlight.
pub(crate) const PAPER: Rgba = Rgba::hex(0xF9F9F9);
pub(crate) const SOFT: Rgba = Rgba::hex(0xB4B6C2);
/// As light as the pink, green and violet of the game's bars.
pub(crate) const BLUE: Rgba = Rgba::hex(0x74B0FF);
pub(crate) const PALE: Rgba = Rgba::hex(0xBFDCFF);
/// Inside the discs of the game's bars.
pub(crate) const DISC: Rgba = Rgba::hex(0x3A3A3A);
const EDGE: Rgba = Rgba::hex(0x020204);

const fn token(size: f32, semibold: bool) -> TypeToken {
    TypeToken { size, line: size * 1.35, semibold }
}
pub(crate) const TITLE: TypeToken = token(27.0, true);
const TITLE_LONG: TypeToken = token(19.0, true);
pub(crate) const NAME: TypeToken = token(22.0, true);
pub(crate) const ROW: TypeToken = token(19.0, false);
/// The words of the line chosen: dark on white, they look thinner than they are.
pub(crate) const ROW_ON: TypeToken = token(19.0, true);
pub(crate) const VALUE: TypeToken = token(17.0, false);
pub(crate) const VALUE_ON: TypeToken = token(17.0, true);
pub(crate) const TEXT: TypeToken = token(16.0, false);
pub(crate) const SMALL: TypeToken = token(14.0, true);
pub(crate) const HINT: TypeToken = token(13.0, true);

/// The left edge of the game's bars and of its map: ours line up with it.
pub(crate) const LEFT: f32 = 32.0;
pub(crate) const PANEL_W: f32 = 480.0;
/// Where something may stand beside the panel, whatever its height.
pub(crate) const BESIDE: f32 = PANEL_W + 72.0;
/// A line of a list, and how far the highlight stays from the panel's sides.
pub(crate) const ROW_H: f32 = 49.0;
const BAR_X: f32 = 16.0;
pub(crate) const TITLE_H: f32 = 58.0;

/// How much larger than ours the game draws its bars and map: it stops shrinking them under 1080
/// lines.
fn theirs(p: &Painter) -> f32 {
    (1.0 / p.s).max(1.0)
}

/// Under the game's health, stamina and focus, top left.
pub(crate) fn top(p: &Painter) -> f32 {
    118.0 * theirs(p)
}

/// Above the game's map, bottom left, and what it puts over it in a car.
pub(crate) fn above_map(p: &Painter) -> f32 {
    p.full_h() - 236.0 * theirs(p)
}

/// `v` on a whole pixel.
fn on_pixel(p: &Painter, v: f32) -> f32 {
    (v * p.s).round() / p.s
}

/// `units` in whole pixels, one at least: thin lines are all as thin.
pub(crate) fn thin(p: &Painter, units: f32) -> f32 {
    (units * p.s).round().max(1.0) / p.s
}

/// Words on the game's picture, with the dark edge the game gives its own.
pub(crate) fn outlined(p: &mut Painter, s: &str, x: f32, y: f32, token: TypeToken, color: Rgba) -> f32 {
    let o = (token.size * 0.07).clamp(1.0, 1.7);
    for (dx, dy) in [(-o, -o), (o, -o), (-o, o), (o, o)] {
        p.text(s, x + dx, y + dy, token, EDGE.with_alpha(225), false);
    }
    p.text(s, x, y, token, color, false)
}

pub(crate) fn outlined_center(p: &mut Painter, s: &str, cx: f32, y: f32, token: TypeToken, color: Rgba) {
    let w = p.measure(s, token, false);
    outlined(p, s, cx - w * 0.5, y, token, color);
}

/// How far apart the game sets the letters of its titles and hints.
fn apart(token: TypeToken) -> f32 {
    token.size * 0.05
}

pub(crate) fn caps_width(p: &mut Painter, s: &str, token: TypeToken) -> f32 {
    let mut one = [0; 4];
    s.to_uppercase().chars().map(|c| p.measure(c.encode_utf8(&mut one), token, false) + apart(token)).sum()
}

/// Capitals set a little apart, as the game's titles, tabs and hints; `edge`: over the picture.
pub(crate) fn caps(p: &mut Painter, s: &str, x: f32, y: f32, token: TypeToken, color: Rgba, edge: bool) -> f32 {
    let mut one = [0; 4];
    let mut at = x;
    // The edges first: a letter's is not to cut into the one before.
    let passes = if edge { &[true, false][..] } else { &[false][..] };
    for &dark in passes {
        at = x;
        for c in s.to_uppercase().chars() {
            let s = &*c.encode_utf8(&mut one);
            if dark {
                let o = (token.size * 0.08).clamp(1.0, 1.7);
                for (dx, dy) in [(-o, -o), (o, -o), (-o, o), (o, o)] {
                    p.text(s, at + dx, y + dy, token, EDGE.with_alpha(230), false);
                }
            } else {
                p.text(s, at, y, token, color, false);
            }
            at += p.measure(s, token, false) + apart(token);
        }
    }
    at - x
}

/// How much the game's boxes lean, for their height.
pub(crate) const LEAN: f32 = 0.07;

/// The panel of the game's pause menu, its right side leaning as the game's tabs and race boxes,
/// with a line of blue along it.
pub(crate) fn panel(p: &mut Painter, r: Rect) {
    let fill = INK.with_alpha(247);
    p.rect(r, fill, 0.0);
    let lean = r.h * LEAN;
    // What is right of the panel up to the leaning side: one wide stroke, seen through a window.
    let side = Rect::new(r.right(), r.y, lean + 3.0, r.h);
    let (wide, out) = (lean + 40.0, 80.0);
    let along = |x: f32, up: f32| [x + LEAN * up, r.bottom() - up];
    p.push_clip(side);
    let x = r.right() - wide * 0.5 * (1.0 + LEAN * LEAN).sqrt();
    p.segment(along(x, -out), along(x, r.h + out), wide, fill);
    p.segment(along(r.right(), -out), along(r.right(), r.h + out), 2.5, BLUE);
    p.pop_clip();
}

/// The head of a page, `y` its top: capitals over a line that goes out to the right. Returns where
/// the lines of the page start.
pub(crate) fn title(p: &mut Painter, r: Rect, text: &str, right: &str) -> f32 {
    let base = r.y + TITLE_H - 21.0;
    let edge = r.right() - LEFT;
    let rw = p.measure(right, VALUE, true);
    p.text(right, edge - rw, base, VALUE, SOFT, true);
    let mut text = text.to_uppercase();
    let room = edge - r.x - LEFT - if rw > 0.0 { rw + 16.0 } else { 0.0 };
    // A long name is set smaller before it is cut.
    let token = if caps_width(p, &text, TITLE) > room { TITLE_LONG } else { TITLE };
    while caps_width(p, &text, token) > room && text.chars().count() > 2 {
        text.truncate(text.trim_end_matches('…').trim_end().char_indices().next_back().map_or(0, |c| c.0));
        text.push('…');
    }
    caps(p, &text, r.x + LEFT, base, token, PAPER, false);
    rule(p, r.x + LEFT, r.y + TITLE_H - 8.0, edge - r.x - LEFT, BLUE);
    r.y + TITLE_H
}

/// The line the game puts under a title: full, then going out.
pub(crate) fn rule(p: &mut Painter, x: f32, y: f32, w: f32, color: Rgba) {
    let h = thin(p, 2.0);
    p.gradient(Rect::new(x, on_pixel(p, y), w, h), [color, color.with_alpha(190), color.with_alpha(0)], 90.0, 0.0);
}

/// One line of a list: its thin line, or the game's highlight, white and sweeping to blue where
/// the game's goes to grey. Returns the colour of its words.
pub(crate) fn row(p: &mut Painter, r: Rect, chosen: bool) -> Rgba {
    if chosen {
        let bar = Rect::new(r.x + BAR_X, r.y, r.w - 2.0 * BAR_X, r.h - 1.0);
        p.gradient(bar, [PAPER, PAPER, Rgba::hex(0x86BAFF)], 90.0, 0.0);
        return INK;
    }
    let h = thin(p, 1.0);
    let y = on_pixel(p, r.bottom()) - h;
    p.rect(Rect::new(r.x + BAR_X, y, r.w - 2.0 * BAR_X, h), Rgba::hex(0xFFFFFF).with_alpha(33), 0.0);
    PAPER
}

/// A head between the lines of a list.
#[allow(dead_code)]
pub(crate) fn section(p: &mut Painter, r: Rect, text: &str) {
    caps(p, text, r.x + LEFT, r.bottom() - 13.0, SMALL, BLUE, false);
    let h = thin(p, 1.0);
    let y = on_pixel(p, r.bottom()) - h;
    p.rect(Rect::new(r.x + BAR_X, y, r.w - 2.0 * BAR_X, h), BLUE.with_alpha(110), 0.0);
}

/// Where the lines shown are among all: `first` of `all`, `shown` at once, beside a list `track`
/// high.
pub(crate) fn position(p: &mut Painter, right: f32, top: f32, track: f32, first: usize, shown: usize, all: usize) {
    if shown >= all {
        return;
    }
    let part = (track * shown as f32 / all as f32).max(28.0);
    let at = top + (track - part) * first as f32 / (all - shown) as f32;
    p.rect(Rect::new(right - 9.0, top, 4.0, track), Rgba::hex(0xFFFFFF).with_alpha(20), 0.0);
    p.rect(Rect::new(right - 9.0, at, 4.0, part), BLUE, 0.0);
}

/// The game's hints: what, then the key that does it, from `x` on, `cy` their middle.
pub(crate) fn hints(p: &mut Painter, x: f32, cy: f32, keys: &[(&str, &str)]) {
    let mut x = x;
    for (key, what) in keys {
        x += caps(p, what, x, cy + 4.7, HINT, PAPER, true) + 7.0;
        x += key_of(p, named(key, shown()), x, cy) + 20.0;
    }
}

/// How wide [`hints`] are.
pub(crate) fn hints_width(p: &mut Painter, keys: &[(&str, &str)]) -> f32 {
    keys.iter().map(|(key, what)| caps_width(p, what, HINT) + 7.0 + (p.measure(named(key, shown()), HINT, false) + 14.0).max(24.0) + 20.0).sum::<f32>() - 20.0
}

/// A key as the game draws its buttons: white in a dark ring. Returns how wide it is.
pub(crate) fn key_of(p: &mut Painter, key: &str, x: f32, cy: f32) -> f32 {
    let tw = p.measure(key, HINT, false);
    let w = (tw + 14.0).max(24.0);
    p.rect(Rect::new(x, cy - 12.0, w, 24.0), INK, 5.0);
    p.rect(Rect::new(x + 2.0, cy - 10.0, w - 4.0, 20.0), PAPER, 3.5);
    p.text(key, x + (w - tw) * 0.5, cy + 4.7, HINT, INK, false);
    w
}

/// How wide [`press`] draws a way of the D-pad.
const CROSS_W: f32 = 30.0;

/// The key, or the way of the D-pad ([`crate::pad`]), that does what is written beside it.
/// Returns how wide it is.
pub(crate) fn press(p: &mut Painter, key: u8, x: f32, cy: f32) -> f32 {
    let Some([right, down]) = way(key) else {
        return key_of(p, &larp_settings_core::controls::key_label_fr(key), x, cy);
    };
    let (cx, r) = (x + CROSS_W * 0.5, CROSS_W * 0.5);
    p.rect(Rect::new(cx - r, cy - r, 2.0 * r, 2.0 * r), INK, r);
    // Four arms around the middle: the one to press in white, the others faint.
    let (long, wide) = (8.0, 7.0);
    for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
        let (w, h) = if dx != 0.0 { (long, wide) } else { (wide, long) };
        let off = (wide + long) * 0.5;
        let ink = if (dx, dy) == (right, down) { PAPER } else { PAPER.with_alpha(80) };
        p.rect(Rect::new(cx + dx * off - w * 0.5, cy + dy * off - h * 0.5, w, h), ink, 1.5);
    }
    p.rect(Rect::new(cx - wide * 0.5, cy - wide * 0.5, wide, wide), PAPER.with_alpha(80), 0.0);
    CROSS_W
}

/// How wide [`press`] will be.
pub(crate) fn press_width(p: &mut Painter, key: u8) -> f32 {
    if way(key).is_some() {
        return CROSS_W;
    }
    (p.measure(&larp_settings_core::controls::key_label_fr(key), HINT, false) + 14.0).max(24.0)
}

/// The game's own box for what it tells: dark, a bar of `mark` on its left; it goes out on the right.
pub(crate) fn plate(p: &mut Painter, r: Rect, mark: Rgba) {
    let solid = r.w * 0.72;
    p.rect(Rect::new(r.x, r.y, solid, r.h), INK.with_alpha(222), 0.0);
    p.gradient(Rect::new(r.x + solid, r.y, r.w - solid, r.h), [222, 130, 0].map(|a| INK.with_alpha(a)), 90.0, 0.0);
    p.rect(Rect::new(r.x, r.y, 5.0, r.h), mark, 0.0);
}

/// A bar as the game's health: flat, in a dark edge, `marks` parts of it cut by thin lines and its
/// middle by the game's own notch. What is between `was` and `part` was just won.
pub(crate) fn bar(p: &mut Painter, r: Rect, part: f32, was: f32, marks: usize) {
    let e = thin(p, 1.5);
    let (x, y) = (on_pixel(p, r.x), on_pixel(p, r.y));
    let (w, h) = (on_pixel(p, r.w), on_pixel(p, r.h));
    p.rect(Rect::new(x, y, w, h), INK.with_alpha(215), 0.0);
    let (ix, iy, iw, ih) = (x + e, y + e, w - 2.0 * e, h - 2.0 * e);
    p.rect(Rect::new(ix, iy, iw, ih), Rgba::hex(0xFFFFFF).with_alpha(20), 0.0);
    let to = iw * part.clamp(0.0, 1.0);
    let from = iw * was.clamp(0.0, part.clamp(0.0, 1.0));
    if from > 0.0 {
        p.rect(Rect::new(ix, iy, from, ih), BLUE, 0.0);
    }
    if to > from {
        p.rect(Rect::new(ix + from, iy, to - from, ih), PALE, 0.0);
    }
    let one = thin(p, 1.0);
    for i in 1..marks {
        let at = on_pixel(p, ix + iw * i as f32 / marks as f32);
        if 2 * i == marks {
            p.rect(Rect::new(at - 2.0 * one, iy, 4.0 * one, ih), INK, 0.0);
            p.rect(Rect::new(at - one, iy, 2.0 * one, ih), Rgba::hex(0x8C8C92), 0.0);
        } else {
            p.rect(Rect::new(at, iy, one, ih), INK.with_alpha(210), 0.0);
        }
    }
}

/// The marks beside the lines, as the game's pause menu has: flat, bold, in one colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    Walk,
    Face,
    People,
    Person,
    Letter,
    Flag,
    Pen,
    Door,
    Yes,
    No,
    Star,
    Up,
    Pin,
    Shield,
    Eye,
    Cross,
    Car,
    Horn,
    House,
    Lock,
    Hold,
    Tool,
    Turn,
    Here,
    Shirt,
    Bag,
}

/// `mark` in a square of 24 around `c`.
pub(crate) fn mark(p: &mut Painter, mark: Mark, c: [f32; 2], color: Rgba) {
    let at = |x: f32, y: f32| [c[0] + x, c[1] + y];
    let path = |p: &mut Painter, w: f32, pts: &[[f32; 2]]| {
        for s in pts.windows(2) {
            p.segment(at(s[0][0], s[0][1]), at(s[1][0], s[1][1]), w, color);
        }
    };
    let disc = |p: &mut Painter, x: f32, y: f32, r: f32| {
        p.rect(Rect::new(c[0] + x - r, c[1] + y - r, 2.0 * r, 2.0 * r), color, r);
    };
    // Shoulders: a half disc cut at the foot.
    let bust = |p: &mut Painter, x: f32, r: f32, head: f32, y: f32| {
        disc(p, x, y - r - head - 1.0, head);
        p.rect_corners(Rect::new(c[0] + x - r, c[1] + y - r, 2.0 * r, r), color, [r, r, 1.0, 1.0]);
    };
    match mark {
        Mark::Walk => {
            disc(p, 1.6, -9.2, 2.7);
            path(p, 4.4, &[[0.4, -4.2], [-0.6, 2.0]]);
            path(p, 2.9, &[[-0.6, 2.0], [3.2, 5.6], [3.6, 11.0]]);
            path(p, 2.9, &[[-0.8, 2.4], [-2.6, 6.6], [-6.4, 10.4]]);
            path(p, 2.4, &[[0.8, -4.6], [4.0, -0.8], [7.0, -0.4]]);
            path(p, 2.4, &[[0.0, -4.6], [-4.6, -2.6], [-5.6, 1.2]]);
        }
        Mark::Face => {
            p.border(Rect::new(c[0] - 11.0, c[1] - 11.0, 22.0, 22.0), color, 2.6, 11.0, None);
            disc(p, -4.0, -2.8, 1.8);
            disc(p, 4.0, -2.8, 1.8);
            let smile: Vec<_> = (0..=6).map(|i| (25.0 + 130.0 * i as f32 / 6.0_f32).to_radians().sin_cos()).map(|(s, c)| [6.2 * c, 6.0 * s]).collect();
            path(p, 2.3, &smile);
        }
        Mark::People => {
            bust(p, -7.2, 4.6, 2.6, 6.5);
            bust(p, 7.2, 4.6, 2.6, 6.5);
            bust(p, 0.0, 6.2, 3.7, 9.6);
        }
        Mark::Person => {
            bust(p, -3.0, 7.0, 4.2, 9.6);
            path(p, 2.6, &[[5.4, -5.0], [12.0, -5.0]]);
            path(p, 2.6, &[[8.7, -8.3], [8.7, -1.7]]);
        }
        Mark::Letter => {
            p.border(Rect::new(c[0] - 11.0, c[1] - 8.0, 22.0, 16.0), color, 2.5, 2.0, None);
            path(p, 2.4, &[[-9.6, -6.2], [0.0, 1.6], [9.6, -6.2]]);
        }
        Mark::Flag => {
            path(p, 2.6, &[[-8.0, -10.5], [-8.0, 11.0]]);
            // Chequers: every other square.
            for (i, j) in (0..4).flat_map(|i| (0..3).map(move |j| (i, j))).filter(|(i, j)| (i + j) % 2 == 0) {
                p.rect(Rect::new(c[0] - 6.4 + 4.4 * i as f32, c[1] - 10.4 + 4.4 * j as f32, 4.4, 4.4), color, 0.0);
            }
            path(p, 1.4, &[[-6.4, -10.4], [11.0, -10.4], [11.0, 2.6], [-6.4, 2.6]]);
        }
        Mark::Pen => {
            path(p, 5.4, &[[6.6, -7.0], [-3.8, 3.4]]);
            path(p, 2.6, &[[-6.0, 5.6], [-9.0, 9.4]]);
            path(p, 2.4, &[[-1.0, 10.0], [10.0, 10.0]]);
        }
        Mark::Door => {
            path(p, 2.6, &[[1.0, -9.6], [-8.4, -9.6], [-8.4, 9.6], [1.0, 9.6]]);
            path(p, 2.6, &[[-2.6, 0.0], [9.6, 0.0]]);
            path(p, 2.6, &[[5.2, -4.8], [10.0, 0.0], [5.2, 4.8]]);
        }
        Mark::Shirt => {
            path(p, 2.5, &[[-3.8, -9.2], [-10.6, -5.6], [-8.4, 0.0], [-5.8, -1.0], [-5.8, 9.6], [5.8, 9.6], [5.8, -1.0], [8.4, 0.0], [10.6, -5.6], [3.8, -9.2]]);
            path(p, 2.3, &[[-3.8, -9.2], [-1.6, -6.4], [1.6, -6.4], [3.8, -9.2]]);
        }
        Mark::Bag => {
            p.border(Rect::new(c[0] - 11.0, c[1] - 4.0, 22.0, 13.0), color, 2.6, 4.0, None);
            path(p, 2.4, &[[-5.0, -4.0], [-4.0, -9.4], [4.0, -9.4], [5.0, -4.0]]);
            path(p, 2.2, &[[-4.6, 1.2], [4.6, 1.2]]);
        }
        Mark::Yes => path(p, 3.4, &[[-8.0, 0.6], [-2.6, 6.2], [8.6, -6.4]]),
        Mark::No => {
            path(p, 3.4, &[[-6.8, -6.8], [6.8, 6.8]]);
            path(p, 3.4, &[[-6.8, 6.8], [6.8, -6.8]]);
        }
        Mark::Star => {
            let points: Vec<_> = (0..=10)
                .map(|i| {
                    let (s, c) = (36.0 * i as f32 - 90.0).to_radians().sin_cos();
                    let r = if i % 2 == 0 { 9.6 } else { 4.6 };
                    [r * c, r * s]
                })
                .collect();
            path(p, 2.6, &points);
            disc(p, 0.0, 0.3, 5.0);
        }
        Mark::Up => {
            path(p, 2.8, &[[-7.4, 0.4], [0.0, -7.6], [7.4, 0.4]]);
            path(p, 2.8, &[[-7.4, 8.4], [0.0, 0.4], [7.4, 8.4]]);
        }
        Mark::Pin => {
            p.border(Rect::new(c[0] - 7.0, c[1] - 11.0, 14.0, 14.0), color, 3.6, 7.0, None);
            path(p, 3.4, &[[-5.2, 1.0], [0.0, 10.6], [5.2, 1.0]]);
        }
        Mark::Shield => {
            path(p, 2.7, &[[0.0, -10.6], [8.6, -7.2], [8.2, 1.0], [5.2, 6.4], [0.0, 10.6], [-5.2, 6.4], [-8.2, 1.0], [-8.6, -7.2], [0.0, -10.6]]);
            path(p, 2.6, &[[-3.6, -0.4], [-0.8, 2.6], [4.0, -3.2]]);
        }
        Mark::Eye => {
            path(p, 2.5, &[[-11.0, 0.0], [-6.4, -4.8], [0.0, -6.6], [6.4, -4.8], [11.0, 0.0], [6.4, 4.8], [0.0, 6.6], [-6.4, 4.8], [-11.0, 0.0]]);
            disc(p, 0.0, 0.0, 3.2);
            path(p, 2.6, &[[-8.0, 9.4], [8.0, -9.4]]);
        }
        Mark::Cross => {
            path(p, 6.0, &[[-9.0, 0.0], [9.0, 0.0]]);
            path(p, 6.0, &[[0.0, -9.0], [0.0, 9.0]]);
        }
        Mark::Car => {
            path(p, 2.6, &[[-7.4, -1.6], [-4.8, -7.4], [4.8, -7.4], [7.4, -1.6]]);
            p.rect(Rect::new(c[0] - 11.0, c[1] - 1.8, 22.0, 7.6), color, 2.6);
            p.rect(Rect::new(c[0] - 9.0, c[1] + 4.0, 4.4, 5.6), color, 1.4);
            p.rect(Rect::new(c[0] + 4.6, c[1] + 4.0, 4.4, 5.6), color, 1.4);
        }
        Mark::Horn => {
            p.rect(Rect::new(c[0] - 11.0, c[1] - 3.8, 6.4, 7.6), color, 1.6);
            path(p, 2.6, &[[-4.6, -3.2], [5.6, -8.4], [5.6, 8.4], [-4.6, 3.2]]);
            path(p, 2.6, &[[-7.4, 3.6], [-5.6, 9.6]]);
            path(p, 2.4, &[[9.6, -3.4], [10.6, 0.0], [9.6, 3.4]]);
        }
        Mark::House => {
            path(p, 2.8, &[[-10.6, 0.2], [0.0, -9.4], [10.6, 0.2]]);
            path(p, 2.6, &[[-7.2, -1.4], [-7.2, 9.4], [7.2, 9.4], [7.2, -1.4]]);
            p.rect(Rect::new(c[0] - 2.4, c[1] + 2.4, 4.8, 7.2), color, 0.0);
        }
        Mark::Lock => {
            p.rect(Rect::new(c[0] - 8.0, c[1] - 1.4, 16.0, 11.4), color, 2.4);
            path(p, 2.6, &[[-4.8, -1.0], [-4.8, -6.0], [-2.6, -9.2], [2.6, -9.2], [4.8, -6.0], [4.8, -1.0]]);
        }
        Mark::Hold => {
            path(p, 5.0, &[[-4.6, -8.6], [-4.6, 8.6]]);
            path(p, 5.0, &[[4.6, -8.6], [4.6, 8.6]]);
        }
        Mark::Tool => {
            path(p, 4.4, &[[-7.6, 7.8], [2.4, -2.2]]);
            path(p, 3.2, &[[1.0, -9.4], [0.6, -3.6], [3.6, -0.6], [9.4, -1.0]]);
        }
        Mark::Turn => {
            let arc: Vec<_> = (0..=12).map(|i| (-60.0 + 280.0 * i as f32 / 12.0_f32).to_radians().sin_cos()).map(|(s, c)| [8.0 * c, 8.0 * s]).collect();
            path(p, 2.8, &arc);
            path(p, 2.8, &[[-1.0, -6.4], [4.4, -6.8], [4.6, -12.0]]);
        }
        Mark::Here => {
            path(p, 2.8, &[[0.0, -10.4], [0.0, 3.6]]);
            path(p, 2.8, &[[-5.4, -1.6], [0.0, 3.8], [5.4, -1.6]]);
            path(p, 2.8, &[[-8.6, 9.4], [8.6, 9.4]]);
        }
    }
}

/// On or off, sliding. Returns how wide it is; `chosen`: on the highlight.
pub(crate) fn switch(p: &mut Painter, right: f32, cy: f32, on: bool, chosen: bool) -> f32 {
    const W: f32 = 40.0;
    const H: f32 = 22.0;
    let r = Rect::new(right - W, cy - H * 0.5, W, H);
    let ink = if chosen { INK } else { SOFT };
    if on {
        p.rect(r, if chosen { Rgba::hex(0x1F6FE0) } else { BLUE }, H * 0.5);
    } else {
        p.border(r, ink, 2.2, H * 0.5, None);
    }
    let x = if on { r.right() - H + 4.0 } else { r.x + 4.0 };
    let knob = if on && !chosen { INK } else if on { PAPER } else { ink };
    p.rect(Rect::new(x, r.y + 4.0, H - 8.0, H - 8.0), knob, H * 0.5 - 4.0);
    W
}

/// The arrow of a line that opens a page.
pub(crate) fn opens(p: &mut Painter, right: f32, cy: f32, color: Rgba) {
    p.segment([right - 6.0, cy - 6.0], [right, cy], 2.2, color);
    p.segment([right, cy], [right - 6.0, cy + 6.0], 2.2, color);
}

/// Green or red as light as the bars.
pub(crate) fn told(good: bool) -> Rgba {
    if good { vd::STATUS_SUCCESS } else { vd::STATUS_DANGER_TEXT }
}
