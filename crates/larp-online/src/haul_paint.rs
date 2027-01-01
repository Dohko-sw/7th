//! What a delivery shows ([`crate::haul`]): at the top, as the activities do, what to do, then what
//! the load weighs, what it brings, how far it still goes and the time it has; under them who is
//! near, and a bar while one stands still for it. Low in the middle, the key that takes from a heap.

use larp_ui::primitives::Rect;
use larp_ui::theme::TypeToken;
use larp_ui::views::Painter;
use seventh_house::haul::{DROP_MS, LOAD_MS, Now, Step};
use seventh_house::loot::KG;

use crate::haul::hand;
use crate::heist_paint::{dollars, seconds, token};
use crate::look::{self, BLUE, INK, PAPER, SOFT};

const SUM: TypeToken = token(24.0);
const BAR_W: f32 = 240.0;
const GAP: f32 = 34.0;
/// Under this many seconds the time is blue.
const LAST_S: u64 = 120;

/// What the player has to do now.
fn goal(n: &Now) -> &'static str {
    match (n.step, n.wait.is_some()) {
        (Step::Bring, _) => "Amène un véhicule au stockage",
        (Step::Comes, _) => "Ton camion arrive",
        (Step::Board, _) => "Monte dans ton camion",
        (Step::Load, true) => "Ne bouge plus : chargement",
        (Step::Load, false) => "Arrête-toi pour charger",
        (Step::Drive, _) if n.thief => "Livre ce butin : il sera à toi",
        (Step::Drive, _) => "Livre le butin",
        (Step::Drop, true) => "Ne bouge plus : livraison",
        (Step::Drop, false) => "Arrête-toi dans le cercle",
        (Step::Follow, _) => "Protège la livraison",
        (Step::Fetch, _) => "Reprends le chargement",
    }
}

/// `12,4 km`, `850 m`.
fn long(m: f32) -> String {
    if m >= 1_000.0 { format!("{:.1} km", m / 1_000.0).replace('.', ",") } else { format!("{:.0} m", (m / 10.0).round() * 10.0) }
}

/// What is under the goal, each with what it is.
fn cells(n: &Now, me: Option<[f32; 3]>, left: Option<u64>) -> Vec<(String, &'static str, bool)> {
    let mut all = vec![(format!("{} kg", (n.grams / KG).max(1)), "Poids", false)];
    if n.value > 0 {
        all.push((dollars(n.value), "Valeur", false));
    }
    if let (Some(at), Some(me)) = (n.at, me) {
        all.push((long((at[0] - me[0]).hypot(at[1] - me[1])), "Distance", false));
    }
    if let Some(s) = left.map(seconds) {
        all.push((format!("{}:{:02}", s / 60, s % 60), "Temps", s <= LAST_S));
    }
    all
}

/// `me`: where the player is; `at`: when `n` was told.
pub(crate) fn paint(p: &mut Painter, me: Option<[f32; 3]>, (n, at): &(Now, u64), now: u64) {
    let gone = now.saturating_sub(*at);
    let cx = p.full_w() * 0.5;
    p.set_opacity(1.0);
    let all = cells(n, me, n.left.map(|ms| ms.saturating_sub(gone)));
    let wide: Vec<f32> = all.iter().map(|(s, what, _)| p.measure(s, SUM, true).max(p.measure(what, look::HINT, false))).collect();
    let whole: f32 = wide.iter().sum::<f32>() + GAP * (wide.len() - 1) as f32;
    // Dark behind them, going out on both sides.
    let half = (whole * 0.5 + 110.0).max(260.0);
    let dark = [0, 150, 190].map(|a| INK.with_alpha(a));
    p.gradient(Rect::new(cx - half, 22.0, half, 84.0), dark, 90.0, 0.0);
    p.gradient(Rect::new(cx, 22.0, half, 84.0), [dark[2], dark[1], dark[0]], 90.0, 0.0);
    let what = goal(n);
    let w = look::caps_width(p, what, look::SMALL);
    look::caps(p, what, cx - w * 0.5, 44.0, look::SMALL, BLUE, true);
    let mut x = cx - whole * 0.5;
    for ((s, what, last), w) in all.iter().zip(&wide) {
        look::outlined_center(p, s, x + w * 0.5, 74.0, SUM, if *last { BLUE } else { PAPER });
        look::outlined_center(p, what, x + w * 0.5, 94.0, look::HINT, SOFT);
        x += w + GAP;
    }
    let mut y = 128.0;
    if let Some(wait) = n.wait {
        let whole = if n.step == Step::Load { LOAD_MS } else { DROP_MS };
        let part = 1.0 - wait.saturating_sub(gone) as f32 / whole as f32;
        look::bar(p, Rect::new(cx - BAR_W * 0.5, y - 10.0, BAR_W, 12.0), part, part, 0);
        y += 26.0;
    }
    if n.near > 0 {
        let who = if n.near == 1 { "1 inconnu tout près".to_string() } else { format!("{} inconnus tout près", n.near) };
        look::outlined_center(p, &who, cx, y, look::ROW_ON, BLUE);
    }
}

/// The key at a heap, whether one is in a delivery or not.
pub(crate) fn heap(p: &mut Painter, now: u64) {
    let hand = *hand();
    if !hand.offer {
        return;
    }
    crate::shops_paint::prompt(p, hand.key, "Maintenir pour remplir ton sac");
    let part = hand.part(now);
    if part > 0.0 {
        let (cx, h) = (p.full_w() * 0.5, p.full_h());
        look::bar(p, Rect::new(cx - 110.0, h * 0.84 + 24.0, 220.0, 10.0), part, part, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now(step: Step) -> Now {
        Now { step, at: Some([2_900.0, 0.0, 0.0]), grams: 4_850 * KG, value: 482_500, left: Some(1_512_000), near: 0, ..Now::default() }
    }

    #[test]
    fn what_to_do_and_the_numbers_are_short() {
        assert_eq!((long(12_430.0), long(848.0), long(3.0)), ("12,4 km".into(), "850 m".into(), "0 m".into()));
        assert_eq!(goal(&Now { thief: true, ..now(Step::Drive) }), "Livre ce butin : il sera à toi");
        assert_eq!(goal(&Now { wait: Some(3_000), ..now(Step::Drop) }), "Ne bouge plus : livraison");
        let all = cells(&now(Step::Drive), Some([0.0; 3]), Some(61_000));
        assert_eq!(all.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(), ["4850 kg", "482 500 $", "2,9 km", "1:01"]);
        assert!(all[3].2 && cells(&Now::default(), None, None).len() == 1);
    }

    #[test]
    fn every_step_paints() {
        let steps = [Step::Bring, Step::Comes, Step::Board, Step::Load, Step::Drive, Step::Drop, Step::Follow, Step::Fetch];
        for (i, step) in steps.into_iter().enumerate() {
            let wait = matches!(step, Step::Load | Step::Drop).then_some(2_200);
            let n = Now { wait, near: i as u8 % 3, thief: step == Step::Drive, ..now(step) };
            crate::ui::tests::shots(&format!("haul-{i}-{step:?}"), |p| {
                paint(p, Some([0.0; 3]), &(n.clone(), 0), 800);
                let mut h = crate::haul::hand();
                (h.offer, h.since) = (step == Step::Fetch, Some(300));
                drop(h);
                heap(p, 800);
            });
        }
    }
}
