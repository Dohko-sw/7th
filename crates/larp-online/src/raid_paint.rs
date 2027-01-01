//! What a raid shows ([`crate::raid`]): at the top the time and what to do, the ring of the storage
//! that fills as it is held, and the keys that begin a raid or take an owner back to the base.

use larp_ui::primitives::Rect;
use larp_ui::theme::{Rgba, TypeToken};
use larp_ui::views::Painter;
use seventh_house::loot::Loot;
use seventh_house::raid::{Phase, Play};

use crate::heist_paint::{card, lives, mark, seconds, token};
use crate::homes::draw::{Eye, or_pad};
use crate::homes::page::KEY_OPEN;
use crate::look::{self, BLUE, INK, PALE, PAPER, SOFT};
use crate::pad;
use crate::raid::{Told, hand};
use crate::ui::CameraPose;

const TIME: TypeToken = token(40.0);
const PART: TypeToken = token(22.0);
const LAST_S: u64 = 60;
const RING_R: f32 = 38.0;
const RING_W: f32 = 7.0;
const PARTS: usize = 60;

fn goods(all: &[(Loot, u32)]) -> String {
    all.iter().map(|(l, n)| format!("{n} × {}", l.info().name)).collect::<Vec<_>>().join(", ")
}

/// What the player has to do now.
fn goal(p: &Play) -> &'static str {
    match (p.raids, p.phase) {
        (true, Phase::On) if p.holds => "Tiens la position près du stockage",
        (true, Phase::On) => "Entre dans la base et reste près du stockage",
        (true, _) => "Quitte la base avec le butin",
        (false, Phase::On) if p.holds => "Ils pillent le stockage : repousse-les",
        (false, Phase::On) => "Empêche les pilleurs d'atteindre le stockage",
        (false, _) => "Le stockage a été pillé",
    }
}

/// How much of the storage's time is done, as a ring.
fn ring(p: &mut Painter, c: [f32; 2], part: f32, holds: bool) {
    let at = |i: usize, r: f32| {
        let (s, k) = (i as f32 / PARTS as f32 * std::f32::consts::TAU).sin_cos();
        [c[0] + r * s, c[1] - r * k]
    };
    let full = Rect::new(c[0] - RING_R - 6.0, c[1] - RING_R - 6.0, 2.0 * RING_R + 12.0, 2.0 * RING_R + 12.0);
    p.rect(full, INK.with_alpha(190), RING_R + 6.0);
    let done = (part.clamp(0.0, 1.0) * PARTS as f32).round() as usize;
    for i in 0..PARTS {
        let color = if i >= done { PAPER.with_alpha(46) } else if holds { BLUE } else { PALE };
        p.segment(at(i, RING_R), at(i + 1, RING_R), RING_W, color);
    }
    let text = format!("{} %", (part * 100.0).floor());
    let w = p.measure(&text, PART, false);
    p.text(&text, c[0] - w * 0.5, c[1] + 8.0, PART, if holds { PAPER } else { SOFT }, false);
}

/// The time, what to do and the ring.
fn top(p: &mut Painter, play: &Play, gone: u64, left: u64) {
    let cx = p.full_w() * 0.5;
    let title = if play.raids { format!("Raid · {}", play.name) } else { format!("{} attaque {}", play.by, play.name) };
    look::outlined_center(p, &title, cx, 34.0, look::SMALL, BLUE);
    let s = seconds(left);
    look::outlined_center(p, &format!("{}:{:02}", s / 60, s % 60), cx, 74.0, TIME, if s <= LAST_S { BLUE } else { PAPER });
    look::outlined_center(p, goal(play), cx, 104.0, look::ROW_ON, PAPER);
    let count = |n: u8, one: &str, more: &str| format!("{n} {}", if n > 1 { more } else { one });
    let sides = format!("{}   {}", count(play.raiders, "pilleur", "pilleurs"), count(play.owners, "défenseur", "défenseurs"));
    look::outlined_center(p, &sides, cx, 126.0, look::HINT, SOFT);
    let done = play.done_at(gone);
    if play.phase == Phase::On && (done > 0 || play.holds) {
        ring(p, [cx, 126.0 + 22.0 + RING_R], done as f32 / play.need.max(1) as f32, play.holds);
    }
    if play.phase == Phase::Leaves && !play.mine.is_empty() {
        look::outlined_center(p, &format!("Dans ton sac : {}", goods(&play.mine)), cx, 150.0, look::ROW, PALE);
    }
    if let (Some(n), true) = (play.lives, play.phase == Phase::On) {
        let (text, y) = (lives(n), p.full_h() * 0.5);
        let w = p.measure(&text, look::SMALL, false);
        look::outlined(p, &text, p.full_w() - 48.0 - w, y, look::SMALL, if n == 0 { BLUE } else { PAPER });
    }
}

/// A key to hold, over the line where the others are offered.
fn held(p: &mut Painter, key: u8, text: &str, part: f32, up: f32) {
    let y = p.full_h() * 0.84 - up;
    crate::shops_paint::prompt_at(p, key, text, y);
    if part > 0.0 {
        look::bar(p, Rect::new(p.full_w() * 0.5 - 110.0, y + 24.0, 220.0, 10.0), part, part, 0);
    }
}

/// The key that begins one, while there is none.
pub(crate) fn offer(p: &mut Painter, now: u64) {
    let h = *hand();
    if h.starts {
        p.set_opacity(1.0);
        held(p, h.key, "Maintenir pour lancer un raid", h.parts(now)[0], 64.0);
    }
}

pub(crate) fn paint(p: &mut Painter, cam: Option<&CameraPose>, me: Option<[f32; 3]>, dead: bool, told: &Told, now: u64) {
    let (play, gone) = (&*told.play, now.saturating_sub(told.at));
    let after = |ms: u32| u64::from(ms).saturating_sub(gone);
    p.set_opacity(1.0);
    if play.phase == Phase::Over {
        let (title, color) = match play.won {
            Some(true) if play.raids => ("Raid réussi", BLUE),
            Some(true) => ("Base défendue", BLUE),
            Some(false) if play.raids => ("Raid perdu", PAPER),
            Some(false) => ("Base pillée", PAPER),
            None => ("Raid terminé", PAPER),
        };
        let took = match (play.took.is_empty(), play.raids) {
            (true, _) => String::new(),
            (_, true) if play.mine.is_empty() => String::new(),
            (_, true) => format!("Dans ton sac : {}", goods(&play.mine)),
            (_, false) => format!("Emporté : {}", goods(&play.took)),
        };
        let mut rows: Vec<(&str, TypeToken, Rgba)> = vec![(&play.why, look::NAME, PAPER)];
        if !took.is_empty() {
            rows.push((&took, look::ROW, SOFT));
        }
        return card(p, title, color, &rows);
    }
    if let (Some(cam), Some(me), None, false) = (cam, me, play.back, dead) {
        let eye = Eye { cam, w: p.full_w(), h: p.full_h() };
        // Only of the world the player is in: the interior is far from the town.
        let here = |at: &[f32; 3]| (at[0] - me[0]).hypot(at[1] - me[1]) < 300.0;
        if play.phase == Phase::On {
            for at in play.points.iter().filter(|a| here(a)) {
                mark(p, &eye, *at, me, "", "Stockage", BLUE, play.raids);
            }
            for at in play.seen.iter().filter(|a| here(a)) {
                mark(p, &eye, *at, me, "!", "Pilleur", PALE, true);
            }
        }
    }
    top(p, play, gone, after(play.left));
    if let Some(ms) = play.back {
        let s = seconds(after(ms));
        let text = if s == 0 { "Retour imminent".into() } else { format!("Retour dans {s} s") };
        let rest = play.lives.map(lives);
        let mut rows = vec![(text.as_str(), look::NAME, BLUE)];
        rows.extend(rest.as_deref().map(|r| (r, look::ROW, SOFT)));
        card(p, "À terre", PAPER, &rows);
    } else if play.raids && play.lives.is_none() && play.phase == Phase::On {
        card(p, "Éliminé", PAPER, &[("Tu n'as plus de retour. Ton groupe continue le raid.", look::NAME, SOFT)]);
    }
    let h = *hand();
    if h.defends {
        held(p, or_pad(KEY_OPEN, pad::YES), "Maintenir pour défendre ta base", h.parts(now)[1], 64.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raid::tests::play;
    use std::sync::Arc;

    #[test]
    fn what_to_do_is_said_to_each_side() {
        let (r, o) = (play(true), play(false));
        assert!(goal(&r).contains("Entre dans la base") && goal(&Play { holds: true, ..r.clone() }).contains("Tiens"));
        assert!(goal(&Play { phase: Phase::Leaves, ..r }).contains("Quitte"));
        assert!(goal(&o).contains("Empêche") && goal(&Play { holds: true, ..o }).contains("repousse"));
        assert_eq!(goods(&[(Loot::Bills, 3), (Loot::Gold, 1)]), "3 × Billets marqués, 1 × Lingot d'or");
    }

    #[test]
    fn the_screens_as_pictures() {
        let (s, c) = 5f32.to_radians().sin_cos();
        let cam = CameraPose { matrix: [[1.0, 0.0, 0.0, 0.0], [0.0, s, c, 0.0], [0.0, -c, s, 0.0], [0.0, 340.0, 7.6, 1.0]], fov_degrees: 50.0, aspect: 16.0 / 9.0 };
        let me = Some([0.0, 344.0, 5.0]);
        let shot = |name: &str, play: Play| {
            let told = Told { play: Arc::new(play), at: 0 };
            crate::ui::tests::shots(name, |q| paint(q, Some(&cam), me, false, &told, 600));
        };
        shot("raid-1-enters", play(true));
        shot("raid-2-holds", Play { done: 41_000, holds: true, ..play(true) });
        shot("raid-3-down", Play { done: 30_000, back: Some(6_000), ..play(true) });
        let took = vec![(Loot::Bills, 3), (Loot::Gem, 5), (Loot::Gold, 1)];
        shot("raid-4-leaves", Play { phase: Phase::Leaves, took: took.clone(), mine: took.clone(), ..play(true) });
        let over = Play { phase: Phase::Over, won: Some(true), why: "Le butin est parti avec les pilleurs.".into(), took: took.clone(), mine: took, ..play(true) };
        shot("raid-5-won", over.clone());
        shot("raid-6-sacked", Play { raids: false, won: Some(false), ..over });
        hand().defends = true;
        shot("raid-7-attacked", Play { done: 12_000, holds: true, seen: vec![[2.0, 350.0, 5.0]], ..play(false) });
        (hand().defends, hand().starts) = (false, true);
        crate::ui::tests::shots("raid-8-offer", |q| offer(q, 600));
    }
}
