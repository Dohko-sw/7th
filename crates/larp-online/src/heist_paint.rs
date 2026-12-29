//! What a game of the heist shows ([`crate::heist`]): the time and the money at the top, where the
//! money and the way out are over the picture, the line of the grounds near it, and the words
//! before it begins, while one waits to be back, and at its end.

use larp_ui::primitives::Rect;
use larp_ui::theme::{Rgba, TypeToken};
use larp_ui::views::Painter;
use seventh_house::heist::{CARRIES, Phase, Play, Team};

use crate::heist::{Told, hand};
use crate::homes::draw::Eye;
use crate::look::{self, BLUE, INK, PALE, PAPER, SOFT};
use crate::ui::{CameraPose, spaced};

const fn token(size: f32) -> TypeToken {
    TypeToken { size, line: size * 1.2, semibold: true }
}
const TIME: TypeToken = token(46.0);
const HUGE: TypeToken = token(58.0);
const SUM: TypeToken = token(30.0);
const BAR_W: f32 = 340.0;
/// Under this many seconds the time is blue.
const LAST_S: u64 = 10;
/// Until everyone is there, more than this is left.
const COUNT_MS: u64 = 5_000;
/// The line of the grounds is drawn within this.
const LINE_M: f32 = 40.0;
const DASH_M: f32 = 1.6;
/// Nearer than this, the circle on the ground is enough.
const MARK_NEAR_M: f32 = 3.0;

fn dollars(n: i64) -> String {
    format!("{} $", spaced(n.max(0) as u64))
}

/// Seconds, the one that runs counted whole.
fn seconds(ms: u64) -> u64 {
    ms.div_ceil(1_000)
}

/// What the player has to do now.
fn goal(p: &Play) -> &'static str {
    match (p.team, p.out.is_some()) {
        (Team::Defence, false) => "Protège l'argent",
        (Team::Defence, true) => "Bloque la sortie et protège l'argent",
        (Team::Attack, true) if p.bags > 0 => "Rejoins la sortie avec l'argent",
        (Team::Attack, _) if p.bags >= CARRIES => "Tu ne peux rien porter de plus",
        (Team::Attack, true) => "Vole l'argent, puis rejoins la sortie",
        (Team::Attack, false) => "Vole l'argent : la sortie se révélera ensuite",
    }
}

/// Dark behind words in the middle of the picture, going out on both sides.
fn band(p: &mut Painter, y: f32, h: f32) {
    let (w, cx) = (900.0, p.full_w() * 0.5);
    let dark = [0, 205, 225].map(|a| INK.with_alpha(a));
    p.gradient(Rect::new(cx - w * 0.5, y, w * 0.5, h), dark, 90.0, 0.0);
    p.gradient(Rect::new(cx, y, w * 0.5, h), [dark[2], dark[1], dark[0]], 90.0, 0.0);
}

fn center(p: &mut Painter, s: &str, y: f32, token: TypeToken, color: Rgba) {
    let w = p.measure(s, token, false);
    p.text(s, (p.full_w() - w) * 0.5, y, token, color, false);
}

/// A large title in the middle, and what is under it.
fn card(p: &mut Painter, title: &str, color: Rgba, rows: &[(&str, TypeToken, Rgba)]) {
    let y = p.full_h() * 0.27;
    let all: f32 = rows.iter().map(|r| r.1.size * 1.75).sum();
    band(p, y, 104.0 + all);
    let w = look::caps_width(p, title, HUGE);
    look::caps(p, title, (p.full_w() - w) * 0.5, y + 72.0, HUGE, color, false);
    let mut at = y + 84.0;
    for (text, token, color) in rows {
        at += token.size * 1.75;
        center(p, text, at - token.size * 0.3, *token, *color);
    }
}

pub(crate) fn paint(p: &mut Painter, cam: Option<&CameraPose>, me: Option<[f32; 3]>, dead: bool, (play, at): &Told, now: u64) {
    let gone = now.saturating_sub(*at);
    let left = play.left.saturating_sub(gone);
    p.set_opacity(1.0);
    let back = play.back.map(|ms| seconds(ms.saturating_sub(gone)));
    if let (Some(_), false) = (back, dead) {
        // Their game put them somewhere in the city.
        p.rect(Rect::new(0.0, 0.0, p.full_w(), p.full_h()), INK, 0.0);
    } else if let (Some(cam), Phase::On) = (cam, play.phase) {
        let me = me.unwrap_or(std::array::from_fn(|k| cam.matrix[3][k]));
        let eye = Eye { cam, w: p.full_w(), h: p.full_h() };
        line(p, &eye, &play.zone, me);
        // Not under the words in the middle.
        if back.is_none() && play.away.is_none() {
            marks(p, &eye, play, me);
        }
    }
    match play.phase {
        Phase::Ready => ready(p, play, left),
        Phase::On => {
            top(p, play, left);
            if let Some(s) = back {
                let text = if s == 0 { "Retour imminent".into() } else { format!("Retour dans {s} s") };
                card(p, "À terre", PAPER, &[(&text, look::NAME, BLUE)]);
            } else if let Some(ms) = play.away {
                let text = format!("Reviens dans la zone : {} s", seconds(ms.saturating_sub(gone)));
                card(p, "Hors de la zone", PAPER, &[(&text, look::NAME, BLUE)]);
            } else {
                bags(p, play, now);
            }
        }
        Phase::Over => over(p, play),
    }
}

fn ready(p: &mut Painter, play: &Play, left: u64) {
    let (title, what) = match play.team {
        Team::Attack => ("Tu attaques", "Vole l'argent et rejoins la sortie avant la fin du temps."),
        Team::Defence => ("Tu défends", "Empêche les voleurs de sortir avec l'argent."),
    };
    let names: Vec<&str> = play.mates.iter().map(|m| m.name.as_str()).collect();
    let mates = if names.is_empty() { play.map.clone() } else { format!("Avec {}", names.join(", ")) };
    let count = if left > COUNT_MS { "En attente des joueurs".to_string() } else { format!("Début dans {}", seconds(left)) };
    card(p, title, BLUE, &[(what, look::NAME, PAPER), (&mates, look::ROW, SOFT), (&count, SUM, PAPER)]);
}

/// The time, the money that is out and carried, and what to do.
fn top(p: &mut Painter, play: &Play, left: u64) {
    let cx = p.full_w() * 0.5;
    let team = if play.team == Team::Attack { "Attaque" } else { "Défense" };
    let w = look::caps_width(p, team, look::SMALL);
    look::caps(p, team, cx - w * 0.5, 30.0, look::SMALL, BLUE, true);
    let s = seconds(left);
    look::outlined_center(p, &format!("{}:{:02}", s / 60, s % 60), cx, 74.0, TIME, if s <= LAST_S { BLUE } else { PAPER });
    let r = Rect::new(cx - BAR_W * 0.5, 88.0, BAR_W, 12.0);
    let of = |n: i64| n as f32 / play.money.max(1) as f32;
    look::bar(p, r, of(play.gone + play.carried), of(play.gone), 4);
    let out = format!("Sorti {}", dollars(play.gone));
    look::outlined(p, &out, r.x, 120.0, look::SMALL, BLUE);
    let base = format!("Encore là {}", dollars(play.money - play.gone));
    let w = p.measure(&base, look::SMALL, false);
    look::outlined(p, &base, r.right() - w, 120.0, look::SMALL, PAPER);
    look::outlined_center(p, goal(play), cx, 150.0, look::ROW_ON, PAPER);
}

/// The player's own bags, and the key that takes one.
fn bags(p: &mut Painter, play: &Play, now: u64) {
    let (cx, y) = (p.full_w() * 0.5, p.full_h());
    if play.bags > 0 {
        let text = format!("{} sac{} sur {CARRIES}, {}", play.bags, if play.bags > 1 { "s" } else { "" }, dollars(play.mine));
        look::outlined_center(p, &text, cx, y * 0.79, look::ROW_ON, PALE);
    }
    let (offer, key, part) = {
        let h = hand();
        (h.offer, h.key, h.part(now))
    };
    if offer {
        crate::shops_paint::prompt(p, key, "Maintenir pour prendre l'argent");
        if part > 0.0 {
            look::bar(p, Rect::new(cx - 110.0, y * 0.84 + 24.0, 220.0, 10.0), part, part, 0);
        }
    }
}

fn over(p: &mut Painter, play: &Play) {
    let Some(r) = &play.result else { return };
    let sum = if play.trial { "Essai : aucun gain".into() } else { format!("+{}", dollars(r.mine)) };
    let shares = format!("Attaque {}, défense {}", dollars(play.gone), dollars(play.money - play.gone));
    let mut rows = vec![(sum.as_str(), SUM, PAPER), (shares.as_str(), look::ROW, SOFT)];
    if let Some(why) = &r.why {
        rows.push((why, look::ROW, SOFT));
    }
    let (title, color) = if r.won { ("Gagné", BLUE) } else { ("Perdu", PAPER) };
    card(p, title, color, &rows);
}

/// The grounds' line in dashes, the more one is near.
fn line(p: &mut Painter, eye: &Eye, zone: &[[f32; 3]], me: [f32; 3]) {
    for (i, a) in zone.iter().enumerate() {
        let b = zone[(i + 1) % zone.len()];
        let long = (b[0] - a[0]).hypot(b[1] - a[1]);
        let n = (long / DASH_M) as usize;
        for k in 0..n {
            let on = |t: f32| -> [f32; 3] { std::array::from_fn(|j| a[j] + (b[j] - a[j]) * t / n as f32 + if j == 2 { 0.05 } else { 0.0 }) };
            let from = on(k as f32);
            let far = (from[0] - me[0]).hypot(from[1] - me[1]);
            if far >= LINE_M {
                continue;
            }
            if let Some((x, y)) = eye.line(from, on(k as f32 + 0.6)) {
                p.segment(x, y, 2.5, BLUE.with_alpha((200.0 * (1.0 - far / LINE_M)) as u8));
            }
        }
    }
}

fn marks(p: &mut Painter, eye: &Eye, play: &Play, me: [f32; 3]) {
    for (at, left) in play.loot.iter().filter(|l| l.1 > 0) {
        mark(p, eye, *at, me, "$", &dollars(*left), PAPER, false);
    }
    for d in &play.dropped {
        mark(p, eye, [d.at[0], d.at[1], d.at[2] - 1.0], me, "$", &dollars(d.money), PALE, false);
    }
    if let Some(at) = play.out {
        mark(p, eye, at, me, "", "Sortie", BLUE, true);
    }
}

/// A place: a disc over it, what it is and how far. `edge`: kept on the picture's side when it is
/// not on the picture.
#[allow(clippy::too_many_arguments)]
fn mark(p: &mut Painter, eye: &Eye, at: [f32; 3], me: [f32; 3], sign: &str, text: &str, color: Rgba, edge: bool) {
    let far = (0..3).map(|k| (at[k] - me[k]).powi(2)).sum::<f32>().sqrt();
    if far < MARK_NEAR_M {
        return;
    }
    let seen = eye.of([at[0], at[1], at[2] + 1.7]);
    let (mx, my) = (90.0, 190.0);
    let inside = |c: [f32; 2]| (mx..=eye.w - mx).contains(&c[0]) && (my..=eye.h - my).contains(&c[1]);
    let on = (seen[2] > 0.3).then(|| eye.place(seen));
    let c = match on.filter(|c| inside(*c) || !edge) {
        Some(c) => c,
        None if edge => {
            // Towards it from the middle; behind, down.
            let (dx, dy) = (seen[0], if seen[2] > 0.3 { -seen[1] } else { seen[1].abs() + seen[0].abs() * 0.3 + 0.1 });
            let (hw, hh) = (eye.w * 0.5 - mx, eye.h * 0.5 - my);
            let t = (hw / dx.abs().max(1e-3)).min(hh / dy.abs().max(1e-3));
            [eye.w * 0.5 + dx * t, eye.h * 0.5 + dy * t]
        }
        None => return,
    };
    if !(-50.0..=eye.w + 50.0).contains(&c[0]) || !(-50.0..=eye.h + 50.0).contains(&c[1]) {
        return;
    }
    let r = 13.0;
    p.rect(Rect::new(c[0] - r - 1.5, c[1] - r - 1.5, 2.0 * r + 3.0, 2.0 * r + 3.0), INK.with_alpha(210), r + 1.5);
    p.border(Rect::new(c[0] - r, c[1] - r, 2.0 * r, 2.0 * r), color, 2.0, r, None);
    if sign.is_empty() {
        look::mark(p, look::Mark::Flag, c, color);
    } else {
        let w = p.measure(sign, look::ROW_ON, false);
        p.text(sign, c[0] - w * 0.5, c[1] + 6.6, look::ROW_ON, color, false);
    }
    look::outlined_center(p, text, c[0], c[1] + r + 18.0, look::SMALL, color);
    look::outlined_center(p, &format!("{far:.0} m"), c[0], c[1] + r + 34.0, look::HINT, SOFT);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::heist::tests::play;
    use seventh_house::heist::{Dropped, Result_};
    use std::sync::Arc;

    #[test]
    fn what_to_do_follows_the_money() {
        let p = play(Team::Attack);
        assert!(goal(&p).contains("se révélera"));
        let out = Some([0.0; 3]);
        assert!(goal(&Play { bags: 1, out, ..p.clone() }).contains("Rejoins"));
        assert!(goal(&Play { bags: CARRIES, ..p.clone() }).contains("porter"));
        assert!(goal(&Play { team: Team::Defence, out, ..p }).contains("Bloque"));
        assert_eq!((seconds(1), seconds(1_000), seconds(0)), (1, 1, 0));
    }

    #[test]
    fn the_screens_as_pictures() {
        let (s, c) = 12f32.to_radians().sin_cos();
        let cam = CameraPose { matrix: [[1.0, 0.0, 0.0, 0.0], [0.0, s, c, 0.0], [0.0, -c, s, 0.0], [0.0, -5.0, 2.6, 1.0]], fov_degrees: 50.0, aspect: 16.0 / 9.0 };
        let me = Some([0.0, 0.0, 1.0]);
        let shot = |name: &str, p: Play, dead: bool| {
            let told = (Arc::new(p), 0);
            crate::ui::tests::shots(name, |q| paint(q, Some(&cam), me, dead, &told, 600));
        };
        let a = play(Team::Attack);
        let d = play(Team::Defence);
        let out = Some([-80.0, -20.0, 0.0]);
        shot("heist-1-ready", Play { phase: Phase::Ready, left: 4_000, ..a.clone() }, false);
        shot("heist-2-attack", Play { dropped: vec![Dropped { at: [-3.0, 14.0, 1.0], money: 5_000 }], ..a.clone() }, false);
        {
            let mut h = hand();
            (h.offer, h.key, h.since) = (true, b'E', Some(0));
        }
        shot("heist-3-grab", Play { bags: 2, mine: 10_000, out, left: 9_000, ..a.clone() }, false);
        *hand() = Default::default();
        shot("heist-4-defence", Play { out: Some([18.0, 60.0, 0.0]), ..d.clone() }, false);
        shot("heist-5-dead", Play { back: Some(12_000), ..a.clone() }, true);
        shot("heist-6-waits", Play { back: Some(4_000), ..a.clone() }, false);
        shot("heist-7-away", Play { away: Some(6_000), ..a.clone() }, false);
        shot("heist-8-won", Play { phase: Phase::Over, result: Some(Result_ { won: true, mine: 16_666, why: None }), ..d }, false);
        shot("heist-9-trial", Play { phase: Phase::Over, trial: true, result: Some(Result_ { won: false, mine: 0, why: Some("Tout l'argent est sorti.".into()) }), ..a }, false);
    }
}
