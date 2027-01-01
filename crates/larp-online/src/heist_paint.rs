//! What an activity shows ([`crate::heist`]): the time and how all stand at the top, the places
//! that count over the picture, the player's lives and vest, and the words before it begins, while
//! one waits to be back, and at its end. Of the wall around the grounds nothing is drawn.

use larp_ui::primitives::Rect;
use larp_ui::theme::{Rgba, TypeToken};
use larp_ui::views::Painter;
use seventh_house::heist::{ATTACK, CARRIES, Kind, Phase, Play, VEST};

use crate::heist::{Told, hand, home, letter};
use crate::homes::draw::Eye;
use crate::look::{self, BLUE, INK, PALE, PAPER, SOFT};
use crate::ui::{CameraPose, spaced};

pub(crate) const fn token(size: f32) -> TypeToken {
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
/// How many of them the top shows where each plays for themselves, the player besides.
const FIRST: usize = 3;
/// Between two of those at the top.
const APART: f32 = 34.0;
/// Nearer than this, the circle on the ground is enough.
const MARK_NEAR_M: f32 = 3.0;

pub(crate) fn dollars(n: i64) -> String {
    format!("{} $", spaced(n.max(0) as u64))
}

/// Seconds, the one that runs counted whole.
pub(crate) fn seconds(ms: u64) -> u64 {
    ms.div_ceil(1_000)
}

/// What the player has to do now.
fn goal(p: &Play) -> &'static str {
    let holds = p.holder.is_some();
    match (p.kind, p.team == ATTACK, p.out.is_some()) {
        (Kind::Heist, false, false) => "Protège l'argent",
        (Kind::Heist, false, true) => "Bloque la sortie et protège l'argent",
        (Kind::Heist, true, true) if p.bags > 0 => "Rejoins la sortie avec l'argent",
        (Kind::Heist, true, _) if p.bags >= CARRIES => "Tu ne peux rien porter de plus",
        (Kind::Heist, true, true) => "Vole l'argent, puis rejoins la sortie",
        (Kind::Heist, true, false) => "Vole l'argent : la sortie se révélera ensuite",
        (Kind::Battle, ..) => "Élimine les autres équipes",
        (Kind::Hold, ..) => "Prends les points et garde-les",
        (Kind::Haul, ..) if p.bags > 0 => "Ramène l'argent à ton départ",
        (Kind::Haul, ..) => "Prends de l'argent, même chez les autres",
        (Kind::Last, ..) => "Sois le dernier debout",
        (Kind::Crown, ..) if p.bags > 0 => "Garde le magot le plus longtemps possible",
        (Kind::Crown, ..) if holds => "Abats le porteur et prends le magot",
        (Kind::Crown, ..) => "Ramasse le magot",
        (Kind::Race, ..) => "",
    }
}

/// How many of these come back.
pub(crate) fn lives(n: u8) -> String {
    match n {
        0 => "Dernière vie".into(),
        1 => "Encore 1 retour".into(),
        n => format!("Encore {n} retours"),
    }
}

fn score(kind: Kind, n: i64) -> String {
    match kind {
        Kind::Heist | Kind::Haul => dollars(n),
        Kind::Crown => format!("{}:{:02}", n.max(0) / 60, n.max(0) % 60),
        _ => n.to_string(),
    }
}

/// Who it is, as the player knows them: a team by its number, one player by their name.
fn called(p: &Play, team: u8) -> String {
    let of = p.board.iter().find(|s| s.team == team).and_then(|s| s.name.clone());
    match of {
        _ if team == p.team && p.kind.alone() => "Toi".into(),
        _ if team == p.team => "Ton équipe".into(),
        Some(name) => name,
        None => format!("Équipe {}", team + 1),
    }
}

/// Dark behind words in the middle of the picture, going out on both sides.
fn band(p: &mut Painter, y: f32, h: f32) {
    let (w, cx) = (900.0, p.full_w() * 0.5);
    let dark = [0, 205, 225].map(|a| INK.with_alpha(a));
    p.gradient(Rect::new(cx - w * 0.5, y, w * 0.5, h), dark, 90.0, 0.0);
    p.gradient(Rect::new(cx, y, w * 0.5, h), [dark[2], dark[1], dark[0]], 90.0, 0.0);
}

pub(crate) fn center(p: &mut Painter, s: &str, y: f32, token: TypeToken, color: Rgba) {
    let w = p.measure(s, token, false);
    p.text(s, (p.full_w() - w) * 0.5, y, token, color, false);
}

/// A large title in the middle, and what is under it.
pub(crate) fn card(p: &mut Painter, title: &str, color: Rgba, rows: &[(&str, TypeToken, Rgba)]) {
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
    let out_of_it = play.phase == Phase::On && play.result.is_some();
    if let (Some(_), false, false) = (back, dead, out_of_it) {
        // Their game put them somewhere in the city.
        p.rect(Rect::new(0.0, 0.0, p.full_w(), p.full_h()), INK, 0.0);
    } else if let (Some(cam), Phase::On, false) = (cam, play.phase, out_of_it) {
        let me = me.unwrap_or(std::array::from_fn(|k| cam.matrix[3][k]));
        let eye = Eye { cam, w: p.full_w(), h: p.full_h() };
        // Not under the words in the middle.
        if back.is_none() && play.away.is_none() {
            marks(p, &eye, play, me);
        }
    }
    match play.phase {
        Phase::Ready => ready(p, play, left),
        Phase::On => {
            top(p, play, left);
            if out_of_it {
                card(p, "Éliminé", PAPER, &[("Tu n'as plus de vie. Tes gains arrivent à la fin de la partie.", look::NAME, SOFT)]);
            } else if let Some(s) = back {
                let text = if s == 0 { "Retour imminent".into() } else { format!("Retour dans {s} s") };
                let rest = play.lives.map(lives);
                let mut rows = vec![(text.as_str(), look::NAME, BLUE)];
                rows.extend(rest.as_deref().map(|r| (r, look::ROW, SOFT)));
                card(p, "À terre", PAPER, &rows);
            } else if let Some(ms) = play.away {
                let text = format!("Reviens dans la zone : {} s", seconds(ms.saturating_sub(gone)));
                card(p, "Hors de la zone", PAPER, &[(&text, look::NAME, BLUE)]);
            } else {
                own(p, play);
                bags(p, play, now);
            }
        }
        Phase::Over => over(p, play),
    }
}

fn ready(p: &mut Painter, play: &Play, left: u64) {
    let (title, what) = match play.kind {
        Kind::Heist if play.team == ATTACK => ("Tu attaques", "Vole l'argent et rejoins la sortie avant la fin du temps."),
        Kind::Heist => ("Tu défends", "Empêche les voleurs de sortir avec l'argent."),
        Kind::Battle => (play.kind.name(), "La dernière équipe debout gagne."),
        Kind::Hold => (play.kind.name(), "Chaque point que ton équipe tient lui en rapporte."),
        Kind::Haul => (play.kind.name(), "Ramène l'argent à ton départ. Vole celui des autres, garde le tien."),
        Kind::Last => (play.kind.name(), "Chacun pour soi : le dernier debout gagne."),
        Kind::Crown => (play.kind.name(), "Chacun pour soi : garde le magot plus longtemps que les autres."),
        Kind::Race => (play.kind.name(), ""),
    };
    let names: Vec<&str> = play.mates.iter().map(|m| m.name.as_str()).collect();
    let mates = if names.is_empty() { play.map.clone() } else { format!("Avec {}", names.join(", ")) };
    let armed = match play.lives {
        Some(n) => format!("Pistolet, fusil d'assaut et gilet pour tous. Chacun peut revenir {n} fois."),
        None => "Pistolet, fusil d'assaut et gilet pour tous.".into(),
    };
    let count = if left > COUNT_MS { "En attente des joueurs".to_string() } else { format!("Début dans {}", seconds(left)) };
    card(p, title, BLUE, &[(what, look::NAME, PAPER), (&armed, look::ROW, SOFT), (&mates, look::ROW, SOFT), (&count, SUM, PAPER)]);
}

/// The time, how all stand, and what to do.
fn top(p: &mut Painter, play: &Play, left: u64) {
    let cx = p.full_w() * 0.5;
    let what = match play.kind {
        Kind::Heist if play.team == ATTACK => "Attaque",
        Kind::Heist => "Défense",
        k => k.name(),
    };
    let w = look::caps_width(p, what, look::SMALL);
    look::caps(p, what, cx - w * 0.5, 30.0, look::SMALL, BLUE, true);
    let s = seconds(left);
    look::outlined_center(p, &format!("{}:{:02}", s / 60, s % 60), cx, 74.0, TIME, if s <= LAST_S { BLUE } else { PAPER });
    let y = if play.kind == Kind::Heist { money(p, play, cx) } else { board(p, play, cx) };
    if play.result.is_none() {
        look::outlined_center(p, goal(play), cx, y + 30.0, look::ROW_ON, PAPER);
    }
}

/// The money that is out and carried, and the lives of both sides.
fn money(p: &mut Painter, play: &Play, cx: f32) -> f32 {
    let r = Rect::new(cx - BAR_W * 0.5, 88.0, BAR_W, 12.0);
    let of = |n: i64| n as f32 / play.money.max(1) as f32;
    look::bar(p, r, of(play.gone + play.carried), of(play.gone), 4);
    let out = format!("Sorti {}", dollars(play.gone));
    look::outlined(p, &out, r.x, 120.0, look::SMALL, BLUE);
    let base = format!("Encore là {}", dollars(play.money - play.gone));
    let w = p.measure(&base, look::SMALL, false);
    look::outlined(p, &base, r.right() - w, 120.0, look::SMALL, PAPER);
    let sides: Vec<String> = play.board.iter().map(|s| format!("{} {} debout", if s.team == ATTACK { "Attaque" } else { "Défense" }, s.men)).collect();
    look::outlined_center(p, &sides.join("   "), cx, 142.0, look::HINT, SOFT);
    142.0
}

/// Who leads, side by side; the player's own in blue, always there.
fn board(p: &mut Painter, play: &Play, cx: f32) -> f32 {
    let mut all: Vec<_> = play.board.iter().collect();
    if play.kind.alone() {
        all.sort_by_key(|s| std::cmp::Reverse(s.score));
        let mut n = 0;
        all.retain(|s| {
            n += 1;
            n <= FIRST || s.team == play.team
        });
    }
    let cells: Vec<(String, String, String, bool)> = all
        .iter()
        .map(|s| {
            let men = match (play.kind.alone(), s.lives) {
                _ if s.men == 0 => "Éliminé".into(),
                (true, Some(n)) => lives(n),
                (false, Some(n)) => format!("{} debout, {n} retours", s.men),
                _ => String::new(),
            };
            (called(play, s.team), score(play.kind, s.score), men, s.team == play.team)
        })
        .collect();
    let has_men = cells.iter().any(|c| !c.2.is_empty());
    let widths: Vec<f32> = cells.iter().map(|c| p.measure(&c.0, look::SMALL, false).max(p.measure(&c.1, SUM, false)).max(p.measure(&c.2, look::HINT, false))).collect();
    let mut x = cx - (widths.iter().sum::<f32>() + APART * cells.len().saturating_sub(1) as f32) * 0.5;
    for ((name, score, men, ours), w) in cells.iter().zip(&widths) {
        let mid = x + w * 0.5;
        let color = if *ours { BLUE } else { PAPER };
        look::outlined_center(p, name, mid, 98.0, look::SMALL, if *ours { BLUE } else { SOFT });
        look::outlined_center(p, score, mid, 128.0, SUM, color);
        if !men.is_empty() {
            look::outlined_center(p, men, mid, 146.0, look::HINT, SOFT);
        }
        x += w + APART;
    }
    if has_men { 146.0 } else { 130.0 }
}

/// The player's vest and lives, by the right edge.
fn own(p: &mut Painter, play: &Play) {
    let (right, y) = (p.full_w() - 48.0, p.full_h() * 0.5);
    let vest = (hand().vest / VEST).clamp(0.0, 1.0);
    let w = 150.0;
    let row = |p: &mut Painter, text: &str, y: f32, color: Rgba| {
        let long = p.measure(text, look::SMALL, false);
        look::outlined(p, text, right - long, y, look::SMALL, color);
    };
    row(p, if vest > 0.0 { "Gilet" } else { "Gilet détruit" }, y, if vest > 0.0 { PAPER } else { SOFT });
    look::bar(p, Rect::new(right - w, y + 8.0, w, 10.0), vest, vest, 4);
    if let Some(n) = play.lives {
        row(p, &lives(n), y + 42.0, if n == 0 { BLUE } else { PAPER });
    }
    if play.kills > 0 {
        row(p, &format!("{} à terre", play.kills), y + 64.0, SOFT);
    }
}

/// The player's own bags, and the key that takes one.
fn bags(p: &mut Painter, play: &Play, now: u64) {
    let (cx, y) = (p.full_w() * 0.5, p.full_h());
    if play.bags > 0 {
        let text = match play.kind {
            Kind::Crown => "Tu as le magot".to_string(),
            _ => format!("{} sac{} sur {CARRIES}, {}", play.bags, if play.bags > 1 { "s" } else { "" }, dollars(play.mine)),
        };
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
    let shares = match play.kind {
        Kind::Heist => format!("Attaque {}, défense {}", dollars(play.gone), dollars(play.money - play.gone)),
        _ => {
            let mut all: Vec<_> = play.board.iter().collect();
            all.sort_by_key(|s| std::cmp::Reverse(s.score));
            all.iter().take(4).map(|s| format!("{} {}", called(play, s.team), score(play.kind, s.score))).collect::<Vec<_>>().join(", ")
        }
    };
    let mut rows = vec![(sum.as_str(), SUM, PAPER), (shares.as_str(), look::ROW, SOFT)];
    if let Some(why) = &r.why {
        rows.push((why, look::ROW, SOFT));
    }
    let (title, color) = match r.rank {
        _ if r.won => ("Gagné".to_string(), BLUE),
        n if n > 1 && play.board.len() > 2 => (format!("{n}e place"), PAPER),
        _ => ("Perdu".to_string(), PAPER),
    };
    card(p, &title, color, &rows);
}

fn marks(p: &mut Painter, eye: &Eye, play: &Play, me: [f32; 3]) {
    for l in &play.loot {
        let color = if l.team == Some(play.team) { BLUE } else { PAPER };
        mark(p, eye, l.at, me, "$", &dollars(l.money), color, false);
    }
    for d in &play.dropped {
        let (text, edge) = if play.kind == Kind::Crown { ("Le magot".into(), true) } else { (dollars(d.money), false) };
        mark(p, eye, [d.at[0], d.at[1], d.at[2] - 1.0], me, "$", &text, PALE, edge);
    }
    for (i, o) in play.points.iter().enumerate() {
        let text = match (o.by, o.team) {
            (Some(t), _) => format!("{} {} %", called(play, t), o.part),
            (None, Some(t)) => called(play, t),
            (None, None) => "Libre".into(),
        };
        mark(p, eye, o.at, me, &letter(i).to_string(), &text, if o.team == Some(play.team) { BLUE } else { PAPER }, true);
    }
    if let Some(at) = home(play).filter(|_| play.bags > 0) {
        mark(p, eye, at, me, "", "Ton départ", BLUE, true);
    }
    if let Some(at) = play.out {
        mark(p, eye, at, me, "", "Sortie", BLUE, true);
    }
}

/// A place: a disc over it, what it is and how far. `edge`: kept on the picture's side when it is
/// not on the picture.
#[allow(clippy::too_many_arguments)]
pub(crate) fn mark(p: &mut Painter, eye: &Eye, at: [f32; 3], me: [f32; 3], sign: &str, text: &str, color: Rgba, edge: bool) {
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
    use crate::heist::tests::{other, play};
    use seventh_house::heist::{DEFENCE, Dropped, Result_};
    use std::sync::Arc;

    #[test]
    fn what_to_do_follows_the_money() {
        let p = play(ATTACK);
        assert!(goal(&p).contains("se révélera"));
        let out = Some([0.0; 3]);
        assert!(goal(&Play { bags: 1, out, ..p.clone() }).contains("Rejoins"));
        assert!(goal(&Play { bags: CARRIES, ..p.clone() }).contains("porter"));
        assert!(goal(&Play { team: DEFENCE, out, ..p }).contains("Bloque"));
        assert!(goal(&Play { bags: 1, ..other(Kind::Haul) }).contains("Ramène") && goal(&Play { bags: 1, ..other(Kind::Crown) }).contains("Garde"));
        assert_eq!((seconds(1), seconds(1_000), seconds(0)), (1, 1, 0));
        assert_eq!((lives(0), lives(1), lives(3)), ("Dernière vie".into(), "Encore 1 retour".into(), "Encore 3 retours".into()));
        assert_eq!((score(Kind::Crown, 84), score(Kind::Hold, 84)), ("1:24".into(), "84".into()));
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
        let a = play(ATTACK);
        let d = play(DEFENCE);
        let out = Some([-80.0, -20.0, 0.0]);
        hand().vest = 60.0;
        shot("heist-1-ready", Play { phase: Phase::Ready, left: 4_000, ..a.clone() }, false);
        shot("heist-2-attack", Play { dropped: vec![Dropped { at: [-3.0, 14.0, 1.0], money: 5_000 }], ..a.clone() }, false);
        {
            let mut h = hand();
            (h.offer, h.key, h.since) = (true, b'E', Some(0));
        }
        shot("heist-3-grab", Play { bags: 2, mine: 10_000, out, left: 9_000, ..a.clone() }, false);
        *hand() = Default::default();
        shot("heist-4-defence", Play { out: Some([18.0, 60.0, 0.0]), lives: Some(0), ..d.clone() }, false);
        shot("heist-5-dead", Play { back: Some(12_000), ..a.clone() }, true);
        shot("heist-6-waits", Play { back: Some(4_000), ..a.clone() }, false);
        shot("heist-7-away", Play { away: Some(6_000), ..a.clone() }, false);
        let result = |won, rank, mine, why: Option<&str>| Some(Result_ { won, rank, mine, why: why.map(Into::into) });
        shot("heist-8-won", Play { phase: Phase::Over, result: result(true, 1, 16_666, None), ..d }, false);
        shot("heist-9-trial", Play { phase: Phase::Over, trial: true, result: result(false, 2, 0, Some("Tout l'argent est sorti.")), ..a.clone() }, false);
        hand().vest = 100.0;
        for (i, k) in [Kind::Battle, Kind::Hold, Kind::Haul, Kind::Last, Kind::Crown].into_iter().enumerate() {
            shot(&format!("act-{}-{k:?}", i + 1), other(k), false);
        }
        shot("act-6-ready", Play { phase: Phase::Ready, left: 4_000, ..other(Kind::Hold) }, false);
        shot("act-7-out", Play { result: result(false, 0, 0, None), lives: Some(0), ..other(Kind::Last) }, false);
        shot("act-8-third", Play { phase: Phase::Over, result: result(false, 3, 6_000, None), ..other(Kind::Crown) }, false);
        *hand() = Default::default();
    }
}
