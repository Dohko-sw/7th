//! The character's level on the screen: a globe drawn in lines around the number, whose frame and
//! mesh change with the tier, over a graduated bar that is seen rising. Shown at the top while
//! something was just gained, and as long as the game shows its own health and money.

use std::sync::Mutex;

use larp_ui::primitives::{Rect, Shape};
use larp_ui::theme::{Rgba, TypeToken};
use larp_ui::views::Painter;
use seventh_proto::emblem::{self, Frame, Line, RIM, closed, globe};
use seventh_proto::level::{TOP, level_of, xp_for};

use crate::look::{self, BLUE, DISC, INK, PALE, PAPER, SOFT};
use crate::net::News;
use crate::ui::spaced;

/// The blue the last tiers are filled with.
const DEEP: Rgba = Rgba::hex(0x1F62D0);

/// The bar rises to what was gained in this long.
const RISE_MS: u64 = 1_800;
/// How long it stays once it is there.
const STAYS_MS: u64 = 4_500;
const JOINS_MS: f32 = 900.0;
const COMES_MS: f32 = 120.0;
const GOES_MS: f32 = 500.0;
const PULSE_MS: u64 = 900;
/// The game's own health and money go by themselves after about this long.
const HUD_MS: u64 = 11_000;

#[derive(Debug, PartialEq)]
pub struct Tier {
    /// The first level of it.
    pub from: u16,
    pub name: &'static str,
    frame: Frame,
    /// What is inside, the globe's lines and the frame's.
    plate: Rgba,
    globe: Rgba,
    line: Rgba,
}

const fn tier(i: usize, [plate, globe, line]: [Rgba; 3]) -> Tier {
    let (from, name, frame) = emblem::TIERS[i];
    Tier { from, name, frame, plate, globe, line }
}

pub const TIERS: [Tier; 10] = [
    tier(0, [DISC, SOFT, PAPER]),
    tier(1, [DISC, SOFT, PAPER]),
    tier(2, [DISC, BLUE, PAPER]),
    tier(3, [DISC, BLUE, PAPER]),
    tier(4, [DISC, BLUE, BLUE]),
    tier(5, [DISC, BLUE, BLUE]),
    tier(6, [DISC, BLUE, BLUE]),
    tier(7, [DEEP, BLUE, PAPER]),
    tier(8, [DEEP, BLUE, PAPER]),
    tier(9, [DEEP, PALE, PAPER]),
];

pub fn tier_of(level: u16) -> &'static Tier {
    TIERS.iter().rev().find(|t| level >= t.from).unwrap_or(&TIERS[0])
}

/// The globe's lines alone, around `c`.
pub(crate) fn mesh(p: &mut Painter, c: [f32; 2], r: f32, color: Rgba) {
    for (a, b, _) in globe([0.0; 2]) {
        p.segment([c[0] + a[0] * r, c[1] + a[1] * r], [c[0] + b[0] * r, c[1] + b[1] * r], 1.6, color);
    }
    ring(p, c, r, 2.0, color);
}

fn ring(p: &mut Painter, c: [f32; 2], r: f32, width: f32, color: Rgba) {
    p.border(Rect::new(c[0] - r, c[1] - r, 2.0 * r, 2.0 * r), color, width, r, None);
}

fn disc(p: &mut Painter, c: [f32; 2], r: f32, color: Rgba) {
    p.rect(Rect::new(c[0] - r, c[1] - r, 2.0 * r, 2.0 * r), color, r);
}

/// A plate with `corners`, full, its middle at `c`.
fn filled(p: &mut Painter, c: [f32; 2], r: f32, corners: &[[f32; 2]], color: Rgba) {
    const TURNS: usize = 4;
    for i in 0..TURNS {
        let k = 1.0 - (i as f32 + 0.5) / TURNS as f32;
        let mut lines = Vec::new();
        closed(&mut lines, &corners.iter().map(|a| [a[0] * k, a[1] * k]).collect::<Vec<_>>(), 1.9 / TURNS as f32);
        strokes(p, c, r, &lines, 0.0, color);
    }
}

/// `more`: how much wider than they are.
fn strokes(p: &mut Painter, c: [f32; 2], r: f32, lines: &[Line], more: f32, color: Rgba) {
    for (a, b, w) in lines {
        p.segment([c[0] + a[0] * r, c[1] + a[1] * r], [c[0] + b[0] * r, c[1] + b[1] * r], w * r + more, color);
    }
}

/// The compass's four points, `more` larger on every side.
fn points(p: &mut Painter, c: [f32; 2], r: f32, more: f32, color: Rgba) {
    // Half as wide, and as long, from the ring out.
    let (half, from, to) = (0.3 * r + more, 1.15 * r, 1.78 * r + 2.0 * more);
    let long = to - from;
    p.shape(Rect::new(c[0] - half, c[1] - to, 2.0 * half, long), Shape::TriangleUp, color);
    p.shape(Rect::new(c[0] - half, c[1] + from, 2.0 * half, long), Shape::TriangleDown, color);
    p.shape(Rect::new(c[0] - to, c[1] - half, long, 2.0 * half), Shape::TriangleLeft, color);
    p.shape(Rect::new(c[0] + from, c[1] - half, long, 2.0 * half), Shape::TriangleRight, color);
}

/// The dark edge of everything the game draws over its picture.
const EDGE_W: f32 = 3.2;

/// The plate and what is around it, with the game's dark edge; the globe's own ring too.
fn badge(p: &mut Painter, c: [f32; 2], r: f32, tier: &Tier) {
    let corners = tier.frame.plate();
    let around = tier.frame.around();
    let mut rim = Vec::new();
    closed(&mut rim, &corners, RIM);
    strokes(p, c, r, &around, EDGE_W, INK);
    strokes(p, c, r, &rim, EDGE_W, INK);
    if tier.frame == Frame::Compass {
        points(p, c, r, EDGE_W * 0.5, INK);
        points(p, c, r, 0.0, tier.line);
    }
    strokes(p, c, r, &around, 0.0, tier.line);
    if corners.is_empty() {
        let out = if matches!(tier.frame, Frame::TwoRings | Frame::Compass) { 1.25 } else { 1.0 + RIM * 0.5 };
        disc(p, c, r * out + EDGE_W * 0.5, INK);
        if out > 1.2 {
            ring(p, c, r * out, r * RIM * 0.9, tier.line);
        }
        disc(p, c, r, tier.plate);
        ring(p, c, r * (1.0 + RIM * 0.5), r * RIM, tier.line);
    } else {
        filled(p, c, r, &corners, tier.plate);
        strokes(p, c, r, &rim, 0.0, tier.line);
    }
}

const fn digits(size: f32) -> TypeToken {
    TypeToken { size, line: size, semibold: true }
}

/// The emblem of `level`, its globe of radius `r` around `c`.
pub fn emblem(p: &mut Painter, c: [f32; 2], r: f32, level: u16) {
    let tier = tier_of(level);
    let text = level.to_string();
    let token = digits(r * [0.98, 0.94, 0.8, 0.66][text.len().clamp(1, 4) - 1]);
    let half = p.measure(&text, token, false) * 0.5;
    badge(p, c, r, tier);
    strokes(p, c, r, &globe([(half + 1.0) / r, token.size * 0.44 / r]), 0.0, tier.globe);
    if !tier.frame.plate().is_empty() {
        ring(p, c, r, r * 0.075, tier.globe);
    }
    p.text(&text, c[0] - half, c[1] + token.size * 0.36, token, Rgba::hex(0xFFFFFF), false);
}

/// How far the small emblem reaches on each side.
pub(crate) const SMALL_R: f32 = 17.0;

/// The emblem small, with no globe, around `c`: beside a name.
pub fn small(p: &mut Painter, c: [f32; 2], level: u16) {
    let tier = tier_of(level);
    // The number needs the room: only the shape of the plate is kept.
    let frame = match tier.frame {
        Frame::Laurel | Frame::Wings | Frame::Crown | Frame::Compass => Frame::Ring,
        f => f,
    };
    let r = if frame.plate().is_empty() { SMALL_R * 0.8 } else { SMALL_R * 0.68 };
    badge(p, c, r, &Tier { frame, name: "", ..*tier });
    let text = level.to_string();
    let token = digits(if text.len() > 3 { 9.6 } else { 12.0 });
    let half = p.measure(&text, token, false) * 0.5;
    p.text(&text, c[0] - half, c[1] + token.size * 0.36, token, Rgba::hex(0xFFFFFF), false);
}

/// How far a rise is after `t` of it (0 to 1): quick, then slower.
fn eased(t: f32) -> f64 {
    let t = t.clamp(0.0, 1.0) as f64;
    if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (2.0 - 2.0 * t).powi(3) / 2.0 }
}

/// What to draw this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub level: u16,
    /// Of the way to the next one.
    pub part: f32,
    /// Where this rise found the bar: what is after it was just won.
    pub was: f32,
    pub xp: u64,
    pub opacity: f32,
    /// 1 when a level was just reached, down to 0.
    pub pulse: f32,
}

/// The bar from one frame to the next.
#[derive(Debug, Default)]
pub struct Meter {
    who: Option<i64>,
    from: f64,
    to: u64,
    since: u64,
    /// Shown until then.
    until: u64,
    opacity: f32,
    seen_at: u64,
    level: u16,
    level_at: Option<u64>,
    /// The game's health and money are up until then.
    hud_from: u64,
    hud_until: u64,
    hud_held: bool,
}

impl Meter {
    pub const fn new() -> Meter {
        Meter {
            who: None,
            from: 0.0,
            to: 0,
            since: 0,
            until: 0,
            opacity: 0.0,
            seen_at: 0,
            level: 0,
            level_at: None,
            hud_from: 0,
            hud_until: 0,
            hud_held: false,
        }
    }

    /// The key that shows the game's health and money: once for them, again to hide them.
    pub fn hud_key(&mut self, held: bool, now: u64) {
        if held && !self.hud_held {
            if now < self.hud_until {
                self.hud_until = now;
            } else {
                (self.hud_from, self.hud_until) = (now, now + HUD_MS);
            }
        }
        self.hud_held = held;
    }

    /// How much of what comes with that key is to be seen, 0 to 1.
    pub fn hud(&self, now: u64) -> f32 {
        if self.hud_until == 0 {
            return 0.0;
        }
        let comes = now.saturating_sub(self.hud_from) as f32 / COMES_MS;
        let goes = 1.0 - now.saturating_sub(self.hud_until) as f32 / GOES_MS;
        comes.min(goes).clamp(0.0, 1.0)
    }

    fn shown(&self, now: u64) -> f64 {
        let t = now.saturating_sub(self.since) as f32 / RISE_MS as f32;
        self.from + (self.to as f64 - self.from) * eased(t)
    }

    /// One frame, for a character and its experience.
    pub fn step(&mut self, now: u64, who: Option<(i64, u64)>) -> Option<View> {
        let (id, xp) = who?;
        if self.who != Some(id) || xp < self.to {
            // Where someone is on the way in is no gain.
            let hud = (self.hud_from, self.hud_until, self.hud_held);
            *self = Meter { who: Some(id), from: xp as f64, to: xp, level: level_of(xp), seen_at: now, ..Meter::new() };
            (self.hud_from, self.hud_until, self.hud_held) = hud;
        }
        if xp > self.to {
            (self.from, self.to, self.since) = (self.shown(now), xp, now);
            self.until = now + RISE_MS + STAYS_MS;
        }
        let shown = self.shown(now) as u64;
        let level = level_of(shown);
        if level > self.level {
            self.level_at = Some(now);
        }
        self.level = level;
        let passed = now.saturating_sub(self.seen_at) as f32;
        self.seen_at = now;
        let wanted = now < self.until || now < self.hud_until;
        self.opacity = if wanted { self.opacity + passed / COMES_MS } else { self.opacity - passed / GOES_MS }.clamp(0.0, 1.0);
        let need = if level == TOP { 0 } else { xp_for(level + 1) - xp_for(level) };
        let of = |xp: u64| if need == 0 { 1.0 } else { xp.saturating_sub(xp_for(level)) as f32 / need as f32 };
        let part = of(shown);
        // Once there, what was won joins the rest.
        let joins = (now.saturating_sub(self.since + RISE_MS) as f32 / JOINS_MS).min(1.0);
        let was = if self.since == 0 { part } else { of(self.from as u64) };
        let was = was + (part - was) * joins;
        let since = self.level_at.map_or(PULSE_MS, |at| now.saturating_sub(at)).min(PULSE_MS);
        let pulse = 1.0 - since as f32 / PULSE_MS as f32;
        (self.opacity > 0.0).then_some(View { level, part, was, xp: shown, opacity: self.opacity, pulse })
    }
}

static METER: Mutex<Meter> = Mutex::new(Meter::new());

pub(crate) fn meter() -> std::sync::MutexGuard<'static, Meter> {
    METER.lock().unwrap_or_else(|e| e.into_inner())
}

const GLOBE_Y: f32 = 52.0;
const GLOBE_R: f32 = 20.0;
const BAR_Y: f32 = 94.0;
const BAR_W: f32 = 380.0;
const BAR_H: f32 = 12.0;
pub(crate) const MARKS: usize = 10;
/// The gains are said this long.
const GAIN_MS: u64 = 6_000;
const GAIN_GOES_MS: f32 = 500.0;
const GAIN: TypeToken = digits(17.0);

/// How far in the level: `770 / 2 089 XP`.
pub(crate) fn progress(xp: u64) -> String {
    let level = level_of(xp);
    if level == TOP {
        return "Niveau maximum".into();
    }
    let base = xp_for(level);
    format!("{} / {} XP", spaced(xp.saturating_sub(base)), spaced(xp_for(level + 1) - base))
}

/// The emblem and the bar at the top of the screen, and what was just gained.
pub fn paint(p: &mut Painter, v: &View, news: &[News], now: u64) {
    let cx = p.full_w() * 0.5;
    p.set_opacity(v.opacity);
    let c = [cx, GLOBE_Y];
    if v.pulse > 0.0 {
        let out = 1.0 - v.pulse;
        p.set_opacity(v.opacity * v.pulse);
        ring(p, c, GLOBE_R * (1.4 + out * 1.3), 1.0 + 3.0 * v.pulse, PALE);
        p.set_opacity(v.opacity);
    }
    emblem(p, c, GLOBE_R * (1.0 + 0.16 * (v.pulse * std::f32::consts::PI).sin()), v.level);
    look::bar(p, Rect::new(cx - BAR_W * 0.5, BAR_Y, BAR_W, BAR_H), v.part, v.was, MARKS);
    look::outlined_center(p, &progress(v.xp), cx, BAR_Y + BAR_H + 19.0, look::SMALL, PAPER);

    let mut y = BAR_Y + BAR_H + 50.0;
    for n in news.iter().rev() {
        let age = now.saturating_sub(n.at);
        if age >= GAIN_MS {
            continue;
        }
        p.set_opacity(v.opacity * ((GAIN_MS - age) as f32 / GAIN_GOES_MS).min(1.0));
        if let Some(level) = n.level {
            let tier = tier_of(level);
            let says = if level > 0 && tier != tier_of(level - 1) { format!("Niveau {level} · {}", tier.name) } else { format!("Niveau {level}") };
            let w = look::caps_width(p, &says, look::NAME);
            look::caps(p, &says, cx - w * 0.5, y + 4.0, look::NAME, PAPER, true);
            y += 30.0;
        }
        let (gain, why) = (format!("+{} XP", spaced(n.gain as u64)), n.why.text());
        let (gw, ww) = (p.measure(&gain, GAIN, false), p.measure(why, look::TEXT, false));
        let x = cx - (gw + 9.0 + ww) * 0.5;
        look::outlined(p, &gain, x, y, GAIN, BLUE);
        look::outlined(p, why, x + gw + 9.0, y, look::TEXT, PAPER);
        y += 25.0;
    }
    p.set_opacity(1.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tier_has_its_own_frame_and_covers_the_levels() {
        assert!(TIERS.windows(2).all(|w| w[0].from < w[1].from && w[0].frame != w[1].frame));
        assert_eq!([0, 24, 25, 99, 100, 999, 1000].map(|l| tier_of(l).name), [
            "Nouveau", "Nouveau", "Habitué", "Connu", "Reconnu", "Icône", "Légende"
        ]);
    }

    #[test]
    fn the_bar_rises_through_the_levels_and_goes() {
        let mut m = Meter::new();
        assert_eq!(m.step(1_000, Some((4, xp_for(10)))), None, "on the way in nothing is shown");
        let to = xp_for(12) + 20;
        assert!(m.step(1_100, Some((4, to))).is_none_or(|v| v.level == 10));
        let mut last = xp_for(10);
        let mut reached = Vec::new();
        for now in (1_116..1_100 + RISE_MS + 50).step_by(16) {
            let v = m.step(now, Some((4, to))).unwrap();
            assert!(v.xp >= last && (0.0..=1.0).contains(&v.part), "never back");
            last = v.xp;
            if reached.last() != Some(&v.level) {
                reached.push(v.level);
            }
        }
        assert_eq!((last, reached), (to, vec![10, 11, 12]));
        assert!(m.step(1_100 + RISE_MS + STAYS_MS - 10, Some((4, to))).is_some_and(|v| v.opacity == 1.0));
        m.step(1_100 + RISE_MS + STAYS_MS, Some((4, to)));
        assert_eq!(m.step(1_100 + RISE_MS + STAYS_MS + 600, Some((4, to))), None);
        assert_eq!(m.step(90_000, Some((5, 3))), None, "someone else: from the start");
        assert_eq!(m.step(90_100, None), None);
    }

    #[test]
    fn the_games_own_display_brings_it_and_a_second_press_hides_it() {
        let mut m = Meter::new();
        let who = Some((4, 500));
        m.step(0, who);
        m.hud_key(true, 1_000);
        m.hud_key(true, 1_500);
        m.step(1_500, who);
        assert!(m.step(1_000 + HUD_MS - 1, who).is_some());
        m.step(1_000 + HUD_MS, who);
        assert_eq!(m.step(1_000 + HUD_MS + 600, who), None, "gone with it");
        // The names over heads come and go the same way, but not with experience.
        let mut names = Meter::new();
        names.hud_key(true, 1_000);
        assert_eq!([1_000, 5_000, 1_000 + HUD_MS, 1_600 + HUD_MS].map(|t| names.hud(t)), [0.0, 1.0, 1.0, 0.0]);
        names.hud_key(false, 20_000);
        names.hud_key(true, 20_010);
        names.hud_key(false, 20_020);
        names.hud_key(true, 25_000);
        assert_eq!([25_000, 25_600].map(|t| names.hud(t)), [1.0, 0.0], "a second press");
        let mut gains = Meter::new();
        gains.step(0, who);
        gains.step(100, Some((4, 900)));
        assert!(gains.step(1_500, Some((4, 900))).is_some() && gains.hud(1_500) == 0.0);
        m.hud_key(false, 20_000);
        m.hud_key(true, 20_010);
        m.hud_key(false, 20_020);
        assert!(m.step(20_300, who).is_some());
        m.hud_key(true, 20_400);
        m.step(20_400, who);
        assert_eq!(m.step(21_000, who), None);
    }

    #[test]
    fn what_was_just_won_is_told_apart_until_the_bar_is_there() {
        let mut m = Meter::new();
        let (base, need) = (xp_for(10), (xp_for(11) - xp_for(10)) as f32);
        m.step(1_000, Some((4, base + 10)));
        m.step(1_100, Some((4, base + 60)));
        let v = m.step(1_100 + RISE_MS / 2, Some((4, base + 60))).unwrap();
        assert!((v.was - 10.0 / need).abs() < 1e-5 && v.part > v.was, "{v:?}");
        let v = m.step(1_100 + RISE_MS + 1_000, Some((4, base + 60))).unwrap();
        assert!((v.was - v.part).abs() < 1e-5);
        // A level passed on the way: all of the new one's bar was won.
        m.step(9_000, Some((4, xp_for(11) + 5)));
        assert_eq!(m.step(9_000 + RISE_MS, Some((4, xp_for(11) + 5))).unwrap().was, 0.0);
    }

    /// `LARP_MENU_SHOTS=<dir>`: every tier, and the bar.
    #[test]
    fn as_pictures() {
        use seventh_proto::level::Why;
        crate::ui::tests::shots("7-tiers", |p| {
            for (i, level) in [7, 32, 64, 128, 245, 333, 512, 700, 888, 1000].into_iter().enumerate() {
                let c = [280.0 + 340.0 * (i % 5) as f32, 330.0 + 380.0 * (i / 5) as f32];
                emblem(p, c, 60.0, level);
                emblem(p, [c[0] - 40.0, c[1] + 158.0], GLOBE_R, level);
                small(p, [c[0] + 40.0, c[1] + 158.0], level);
                look::outlined_center(p, tier_of(level).name, c[0], c[1] + 226.0, look::ROW, PAPER);
            }
        });
        // As far as the words under the bar say.
        let at = |level: u16, xp: u64, gain: u64, pulse: f32| {
            let of = (xp_for(level + 1) - xp_for(level)) as f32;
            let was = xp.saturating_sub(gain) as f32 / of;
            View { level, part: xp as f32 / of, was, xp: xp_for(level) + xp, opacity: 1.0, pulse }
        };
        let gains = [(30, Why::Presence, None), (1_350, Why::CleanEscape, Some(100))];
        let news = gains.map(|(gain, why, level)| News { gain, why, level, at: 0 });
        crate::ui::tests::shots("7-level-up", |p| paint(p, &at(100, 770, 1_350, 0.55), &news, 100));
        let won = [News { gain: 180, why: Why::CleanEscape, level: None, at: 0 }];
        crate::ui::tests::shots("7-rising", |p| paint(p, &at(31, 290, 180, 0.0), &won, 100));
        crate::ui::tests::shots("7-still", |p| paint(p, &at(7, 60, 0, 0.0), &[], 100));
    }
}
