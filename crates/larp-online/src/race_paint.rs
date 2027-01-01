//! What a race shows ([`crate::race`]): as the story's own, against the right edge at the bottom,
//! how much of it is done in a leaning box, the place among the racers in a chequered one edged in
//! pink, and the clock under them. Then what the story has no need of: the lap, the names around
//! one's own, the count before the start, and how it ended for everyone.
//!
//! The game has no command for these numbers of its own; their places and measures are those
//! FasterMP took from it (GPL-3.0-or-later, `mods/sixm/src/ui/race_hud.rs`).

use larp_ui::primitives::Rect;
use larp_ui::theme::{Rgba, TypeToken};
use larp_ui::views::Painter;
use seventh_house::race::{Gate, Phase};

use crate::heist_paint::{card, dollars, mark, seconds, token};
use crate::homes::draw::Eye;
use crate::look::{self, BLUE, INK, PALE, PAPER, SOFT};
use crate::race::{Told, hand};
use crate::ui::CameraPose;

/// The racer's colour in the story.
const PINK: Rgba = Rgba::hex(0xE85C92);
const CHECKS: [Rgba; 2] = [Rgba::hex(0x18181C), Rgba::hex(0x2C2C32)];
const CLOCK: TypeToken = token(66.0);
const PLACE: TypeToken = token(44.0);
const LABEL: TypeToken = token(30.0);
const SHARE: TypeToken = token(24.0);
const LAP: TypeToken = token(22.0);
const COUNT: TypeToken = token(170.0);
/// "Partez" and the time of a lap stay this long.
const GO_MS: i32 = 1_200;
const LAP_MS: i32 = 4_000;
/// The names shown: the player, and those before and after.
const NAMES: usize = 5;
/// A gate the game does not show itself is drawn when nearer than this.
const SEEN_M: f32 = 400.0;

/// `01:14.480`; past an hour, `1:01:14.480`.
pub(crate) fn clock(ms: u32) -> String {
    let (h, m, s, ms) = (ms / 3_600_000, ms / 60_000 % 60, ms / 1_000 % 60, ms % 1_000);
    if h > 0 { format!("{h}:{m:02}:{s:02}.{ms:03}") } else { format!("{m:02}:{s:02}.{ms:03}") }
}

fn placed(n: usize) -> String {
    if n == 1 { "1re".into() } else { format!("{n}e") }
}

fn laps(n: u8) -> String {
    format!("{n} tour{}", if n > 1 { "s" } else { "" })
}

/// A box whose left side leans to the right at its top.
fn leaning(p: &mut Painter, r: Rect, fill: Rgba) {
    let k = 0.25;
    let wide = r.w + 80.0;
    let x = r.x + wide * 0.5 * (1.0 + k * k as f32).sqrt();
    let along = |up: f32| [x + k * up, r.bottom() - up];
    p.push_clip(r);
    p.segment(along(-wide), along(r.h + wide), wide, fill);
    p.pop_clip();
}

fn chequered(p: &mut Painter, r: Rect, cell: f32) {
    p.push_clip(r);
    for row in 0..(r.h / cell).ceil() as usize {
        for column in 0..(r.w / cell).ceil() as usize {
            let at = Rect::new(r.x + column as f32 * cell, r.y + row as f32 * cell, cell, cell);
            p.rect(at, CHECKS[(row + column) % 2].with_alpha(225), 0.0);
        }
    }
    p.pop_clip();
}

fn right_of(p: &mut Painter, s: &str, right: f32, y: f32, token: TypeToken, color: Rgba) -> f32 {
    let w = p.measure(s, token, true);
    look::outlined(p, s, right - w, y, token, color);
    w
}

/// Which lines of the standing are shown around the player's, and that one always.
fn around(mine: usize, all: usize) -> std::ops::Range<usize> {
    let from = mine.saturating_sub(NAMES / 2).min(all.saturating_sub(NAMES));
    from..all.min(from + NAMES)
}

/// `server_now`: on the clock all games share.
pub(crate) fn paint(p: &mut Painter, cam: Option<&CameraPose>, told: &Told, server_now: Option<u32>, now: u64) {
    let play = &*told.play;
    let hand = *hand();
    p.set_opacity(1.0);
    let phase = told.now.as_ref().map_or(Phase::Ready, |n| n.phase);
    let since = told.since(server_now).unwrap_or(i32::MIN);
    if phase == Phase::Over {
        return over(p, told, now);
    }
    if phase != Phase::Ready && since > -3_000
        && let (Some(cam), Some(next), false) = (cam, play.next(hand.passed), hand.shown)
    {
        gate(p, &Eye { cam, w: p.full_w(), h: p.full_h() }, next, hand.at);
    }
    if phase == Phase::Ready || since < 0 {
        return before(p, told, since);
    }
    numbers(p, told, hand.passed, hand.at, since);
    let (cx, h) = (p.full_w() * 0.5, p.full_h());
    if since < GO_MS {
        let w = look::caps_width(p, "Partez", token(84.0));
        look::caps(p, "Partez", cx - w * 0.5, h * 0.36, token(84.0), BLUE, true);
    }
    let Some(n) = &told.now else { return };
    // A lap just done, and how it compares.
    if let (Some(lap), true) = (n.laps.last(), play.laps > 1 && told.mine().is_none()) {
        let gone = since - n.laps.iter().sum::<u32>() as i32;
        if (0..LAP_MS).contains(&gone) {
            let best = n.laps.iter().min() == Some(lap) && n.laps.len() > 1;
            look::outlined_center(p, &format!("Tour {} : {}", n.laps.len(), clock(*lap)), cx, h * 0.2, LABEL, if best { BLUE } else { PAPER });
            if best {
                look::outlined_center(p, "Ton meilleur tour", cx, h * 0.2 + 28.0, look::ROW_ON, BLUE);
            }
        }
    }
    let left = n.left.map(|ms| seconds(ms.saturating_sub(now.saturating_sub(told.at))));
    if let Some(ms) = told.mine() {
        let title = if n.place(play.me) == 1 { "Première place".into() } else { format!("{} place", placed(n.place(play.me))) };
        let wait = left.map_or_else(String::new, |s| format!("Les autres ont encore {}:{:02}", s / 60, s % 60));
        card(p, &title, BLUE, &[(&clock(ms), LABEL, PAPER), (&wait, look::ROW, SOFT)]);
    } else if let Some(s) = left {
        look::outlined_center(p, &format!("Fin dans {}:{:02}", s / 60, s % 60), cx, 52.0, LABEL, if s <= 10 { BLUE } else { PAPER });
    }
    if hand.stuck || hand.since.is_some() {
        crate::shops_paint::prompt(p, hand.key, "Maintenir pour revenir au dernier passage");
        let part = hand.part(now);
        if part > 0.0 {
            look::bar(p, Rect::new(cx - 110.0, h * 0.84 + 24.0, 220.0, 10.0), part, part, 0);
        }
    }
}

/// Who comes, what is raced; then the seconds, the same for everyone.
fn before(p: &mut Painter, told: &Told, since: i32) {
    let play = &*told.play;
    if since > -3_000 && since < 0 {
        let s = seconds(-since as u64).to_string();
        return look::outlined_center(p, &s, p.full_w() * 0.5, p.full_h() * 0.42, COUNT, PAPER);
    }
    let long = if play.closed { laps(play.laps) } else { "Une seule traite".into() };
    let what = format!("{}, {}, {long}", play.track, play.class.to_lowercase());
    let car = play.car.as_ref().map_or("Ton véhicule arrive".to_string(), |c| format!("Tu conduis : {}", c.name));
    let prize = match (play.trial, play.prize) {
        (true, _) => "Essai : aucun gain".into(),
        (_, 0) => "Pour la gloire".into(),
        (_, n) => format!("{} à gagner", dollars(n)),
    };
    let record = play.record.as_ref().map(|r| format!("Record : {} par {}", clock(r.ms), r.name));
    let count = if since == i32::MIN { "En attente des pilotes".into() } else { format!("Départ dans {}", seconds(-since as u64)) };
    let mut rows = vec![(what.as_str(), look::NAME, PAPER), (car.as_str(), look::ROW, SOFT), (prize.as_str(), look::ROW, SOFT)];
    rows.extend(record.as_deref().map(|r| (r, look::ROW, SOFT)));
    rows.push((&count, LABEL, PAPER));
    card(p, "Course", BLUE, &rows);
}

/// The story's numbers at the bottom right, from the clock up.
fn numbers(p: &mut Painter, told: &Told, passed: u32, at: Option<[f32; 3]>, since: i32) {
    let play = &*told.play;
    let (w, h) = (p.full_w(), p.full_h());
    let right = w - w * 0.03;
    let mine = told.mine();
    let time = mine.unwrap_or(since.max(0) as u32);
    let base = h * 0.9 - 20.0;
    // Each figure as wide as any: the clock does not shake.
    let cw = p.measure("00:00.000", CLOCK, true).max(p.measure(&clock(time), CLOCK, true));
    for (dx, dy) in [(-1.7, -1.7), (1.7, -1.7), (-1.7, 1.7), (1.7, 1.7)] {
        p.text(&clock(time), right - cw + dx, base + dy, CLOCK, INK.with_alpha(225), true);
    }
    p.text(&clock(time), right - cw, base, CLOCK, PAPER, true);

    let row = told.now.as_ref().map_or(play.racers.len(), |n| n.place(play.me)).max(1);
    let r = Rect::new(right - 136.0, h * 0.9 - 92.0 - 8.0 - 64.0, 136.0, 64.0);
    chequered(p, r, 22.0);
    p.rect(Rect::new(r.right() - 5.0, r.y, 5.0, r.h), PINK, 0.0);
    let s = format!("{row} / {}", play.racers.len().max(row));
    p.text_center(&s, r.x + r.w * 0.5 - 2.5, r.y + r.h * 0.5 + PLACE.size * 0.36, PLACE, PAPER);

    let done = if mine.is_some() { 1.0 } else { at.map_or(0.0, |at| play.done(passed, at)) };
    let mut y = r.y - 18.0 - 36.0;
    let mut line = |p: &mut Painter, label: &str, value: &str| {
        let b = Rect::new(right - 104.0, y, 104.0, 36.0);
        leaning(p, b, INK.with_alpha(220));
        p.text_center(value, b.x + b.w * 0.5 + 4.0, b.y + 18.0 + SHARE.size * 0.36, SHARE, PAPER);
        let lw = look::caps_width(p, label, LAP);
        look::caps(p, label, b.x - 12.0 - lw, b.y + 18.0 + LAP.size * 0.36, LAP, PAPER, true);
        y -= 44.0;
    };
    line(p, "Progression", &format!("{:.0} %", (done * 100.0).floor()));
    if play.laps > 1 {
        line(p, "Tour", &format!("{}/{}", play.lap(passed), play.laps));
    }
    if let Some(n) = &told.now
        && n.rows.len() > 1
    {
        let shown = around(n.place(play.me) - 1, n.rows.len());
        for i in shown.rev() {
            let r = &n.rows[i];
            let Some(who) = play.racers.get(usize::from(r.n)) else { continue };
            let color = if r.n == play.me { BLUE } else if r.out { SOFT } else { PAPER };
            let end = match (r.ms, r.out) {
                (Some(ms), _) => format!("   {}", clock(ms)),
                (_, true) => "   abandon".into(),
                _ => String::new(),
            };
            right_of(p, &format!("{}  {}{end}", i + 1, who.name), right, y + 24.0, look::ROW_ON, color);
            y -= 24.0;
        }
    }
}

/// The next gate, where the game does not show it: its two posts and the line between, and a mark
/// over it that stays on the picture.
fn gate(p: &mut Painter, eye: &Eye, next: &Gate, me: Option<[f32; 3]>) {
    let me = me.unwrap_or(std::array::from_fn(|k| eye.cam.matrix[3][k]));
    let ends = next.ends();
    if (0..3).map(|k| (next.at[k] - me[k]).powi(2)).sum::<f32>() < SEEN_M * SEEN_M {
        let up = |e: [f32; 3], z: f32| [e[0], e[1], e[2] + z];
        for (a, b, wide, alpha) in [(up(ends[0], 0.0), up(ends[0], 3.0), 3.0, 230), (up(ends[1], 0.0), up(ends[1], 3.0), 3.0, 230), (up(ends[0], 0.05), up(ends[1], 0.05), 2.0, 110)] {
            if let Some((a, b)) = eye.line(a, b) {
                p.segment(a, b, wide, PALE.with_alpha(alpha));
            }
        }
    }
    mark(p, eye, [next.at[0], next.at[1], next.at[2] + 1.5], me, "", "", PALE, true);
}

fn over(p: &mut Painter, told: &Told, now: u64) {
    let (play, Some(n)) = (&*told.play, &told.now) else { return };
    let r = n.result.as_ref();
    let title = match r.and_then(|r| r.place) {
        Some(1) if n.rows.len() > 1 => "Victoire".into(),
        Some(k) => format!("{} place", placed(k.into())),
        None => "Hors délai".to_string(),
    };
    let time = r.and_then(|r| r.ms).map(clock);
    let best = r.and_then(|r| r.best_lap).filter(|_| play.laps > 1).map(|ms| format!("Meilleur tour : {}", clock(ms)));
    let sum = if play.trial { "Essai : aucun gain".into() } else { r.filter(|r| r.money > 0).map_or_else(String::new, |r| format!("+{}", dollars(r.money))) };
    let news = match r {
        Some(r) if r.record => Some("Nouveau record du circuit"),
        Some(r) if r.own_best => Some("Ton meilleur temps ici"),
        _ => None,
    };
    let mut rows: Vec<(&str, TypeToken, Rgba)> = vec![];
    rows.extend(time.as_deref().map(|t| (t, LABEL, PAPER)));
    rows.extend(news.map(|t| (t, look::NAME, BLUE)));
    rows.extend(best.as_deref().map(|t| (t, look::ROW, SOFT)));
    if !sum.is_empty() {
        rows.push((&sum, SHARE, PAPER));
    }
    let lines: Vec<(String, bool)> = n
        .rows
        .iter()
        .enumerate()
        .filter_map(|(i, r)| {
            let who = play.racers.get(usize::from(r.n))?;
            Some((format!("{}  {}   {}", i + 1, who.name, r.ms.map_or("hors délai".into(), clock)), r.n == play.me))
        })
        .collect();
    if lines.len() > 1 {
        rows.extend(lines.iter().map(|(s, me)| (s.as_str(), look::TEXT, if *me { BLUE } else { PAPER })));
    }
    let back = n.left.map(|ms| format!("Retour dans {} s", seconds(ms.saturating_sub(now.saturating_sub(told.at)))));
    rows.extend(back.as_deref().map(|t| (t, look::SMALL, SOFT)));
    card(p, &title, if r.is_some_and(|r| r.place == Some(1)) { BLUE } else { PAPER }, &rows);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race::tests::{now_is, play};
    use seventh_house::race::{Now, Racer, Result_, Row, Time};
    use std::sync::Arc;

    #[test]
    fn the_clock_reads_as_the_story_s() {
        assert_eq!([clock(0), clock(74_480), clock(3_661_005)], ["00:00.000", "01:14.480", "1:01:01.005"]);
        assert_eq!((placed(1), placed(3)), ("1re".into(), "3e".into()));
    }

    #[test]
    fn the_player_is_always_among_the_names() {
        for all in 1..=12usize {
            for mine in 0..all {
                let shown = around(mine, all);
                assert!(shown.contains(&mine) && shown.len() == all.min(NAMES) && shown.end <= all, "{mine} of {all}: {shown:?}");
            }
        }
    }

    #[test]
    fn the_screens_as_pictures() {
        let (s, c) = 5f32.to_radians().sin_cos();
        let cam = CameraPose { matrix: [[1.0, 0.0, 0.0, 0.0], [0.0, s, c, 0.0], [0.0, -c, s, 0.0], [0.0, 340.0, 7.6, 1.0]], fov_degrees: 50.0, aspect: 16.0 / 9.0 };
        let names = ["Ana", "Marcus", "Zoë", "Lina", "Karim", "Théo", "Inès", "Hugo"];
        let mut full = play(true);
        full.racers = names.iter().enumerate().map(|(i, n)| Racer { net: 7 + i as u16, name: (*n).into() }).collect();
        full.record = Some(Time { name: "Marcus".into(), ms: 31_204, car: "Furia".into() });
        let rows = |ms: [Option<u32>; 8]| [3, 1, 0, 2, 4, 5, 6, 7].iter().zip(ms).map(|(&n, ms)| Row { n, passed: 3, ms, out: n == 7 }).collect::<Vec<_>>();
        let on = Now { rows: rows([None; 8]), ..now_is(Phase::On, Some(1_000), 3) };
        let shot = |name: &str, n: Now, at: u32| {
            let told = Told { play: Arc::new(full.clone()), now: Some(n), at: 0, back: None };
            crate::ui::tests::shots(name, |q| paint(q, Some(&cam), &told, Some(at), 600));
        };
        (hand().passed, hand().at) = (0, Some([0.0, 344.0, 5.0]));
        shot("race-1-waits", now_is(Phase::Ready, None, 0), 500);
        shot("race-2-count", now_is(Phase::Count, Some(9_000), 0), 6_800);
        shot("race-3-go", on.clone(), 1_400);
        (hand().stuck, hand().since) = (true, Some(0));
        shot("race-4-stuck", Now { laps: vec![31_880], ..on.clone() }, 34_000);
        (hand().stuck, hand().since, hand().shown) = (false, None, true);
        shot("race-5-in", Now { left: Some(43_000), rows: rows([Some(60_100), Some(61_333), Some(62_048), None, None, None, None, None]), ..on.clone() }, 65_000);
        let result = Result_ { place: Some(3), ms: Some(62_048), best_lap: Some(30_168), money: 1_200, record: true, own_best: true };
        let end = [Some(60_100), Some(61_333), Some(62_048), Some(64_000), Some(66_500), Some(70_020), None, None];
        shot("race-6-over", Now { phase: Phase::Over, left: Some(9_000), rows: rows(end), result: Some(result), ..on }, 90_000);
    }
}
