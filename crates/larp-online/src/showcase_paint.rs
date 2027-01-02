//! Draws a shop's list with its things in three dimensions ([`crate::showcase`]): the thing in the
//! middle, what it is under it, then the kinds in a row over the things of the kind, one card each.

use larp_ui::primitives::Rect;
use larp_ui::theme::Rgba;
use larp_ui::views::Painter;

use crate::look::{self, BLUE, INK, PALE, PAPER, SOFT};
use crate::menu_paint::fit;
use crate::pictos::{self, Picto};
use crate::shops::{Desk, Give, Line, Pay, dollars};
use crate::showcase::{Hit, good};
use seventh_house::loot::{Loot, Tool};
use seventh_house::yas::Ware;
use seventh_proto::look::BAG;

const EDGE: f32 = 64.0;
const CARD_W: f32 = 158.0;
const CARD_H: f32 = 214.0;
const GAP: f32 = 12.0;
/// Two of its corners are cut round, as nothing of ours is a plain box.
const CORNERS: [f32; 4] = [20.0, 3.0, 20.0, 3.0];
/// From the bottom of the screen: the cards, the kinds, and what is said of the thing.
const CARDS_UP: f32 = 288.0;
const KINDS_UP: f32 = 330.0;
const ABOUT_UP: f32 = 474.0;

/// The night of the launcher's background, laid thin over the shop.
const GLASS: Rgba = Rgba::hex(0x0B1428);

/// The drawing of a thing, for as long as there is no photo of it.
fn picto(page: &str, l: &Line) -> Picto {
    match l.give {
        Give::Piece { slot, .. } => return pictos::of(slot, l.name),
        Give::Heal(_) => {
            let drunk = ["Eau", "Soda", "Bière", "Verre de rhum", "Cocktail", "Bouteille de rhum"];
            return if drunk.contains(&l.name) { pictos::BOTTLE } else { pictos::MEAL };
        }
        Give::Ware(Ware::Bag(_)) => return pictos::of(BAG, l.name),
        Give::Drug(Loot::Drank, _) => return pictos::BOTTLE,
        Give::Drug(what, _) => {
            return match crate::sack::kind(what) {
                "weed" => pictos::LEAF,
                "powder" => pictos::BRICK,
                _ => pictos::PILLS,
            };
        }
        Give::Ware(Ware::Tool(Tool::Crowbar)) => return pictos::CROWBAR,
        Give::Ware(Ware::Tool(Tool::KeyCloner)) => return pictos::CLONER,
        Give::Ware(Ware::Tool(Tool::SnapGun)) => return pictos::SNAP,
        Give::Ware(Ware::Tool(Tool::Drill)) => return pictos::DRILL,
        _ => {}
    }
    match page {
        "Munitions" => pictos::ROUNDS,
        "Armes de poing" => pictos::HANDGUN,
        "Mitraillettes" => pictos::SMG,
        "Fusils à pompe" => pictos::SHOTGUN,
        "Fusils" => pictos::RIFLE,
        "Fusils de précision" => pictos::SNIPER,
        _ => pictos::BLADE,
    }
}

pub(crate) fn paint(p: &mut Painter, d: &mut Desk, now: u64) {
    let (w, h) = (p.full_w(), p.full_h());
    let mut zones = Vec::new();
    let page = d.pages.get(d.page).map_or("", |t| t.0);
    let line = d.paying.or(d.lines().get(d.focus).copied());
    glass(p, d.fair.shows.thing.then_some(d.fair.shows.clear));
    if let Some(l) = line.filter(|_| !d.fair.shows.thing) {
        // On its way it is hinted at; when it does not come, its photo or its drawing stands for it.
        let r = Rect::new(w * 0.5 - 200.0, h * 0.36 - 125.0, 400.0, 250.0);
        let photo = d.fair.shows.never && photo(p, &l, r, [34.0, 6.0, 34.0, 6.0]);
        if !photo {
            pictos::draw(p, picto(page, &l), [w * 0.5, h * 0.36], 11.0, if d.fair.shows.never { 0.9 } else { 0.35 });
        }
    }

    let title = d.kind().map_or("", |k| k.label());
    look::caps(p, title, EDGE, 84.0, look::TITLE, PAPER, true);
    look::rule(p, EDGE, 100.0, 340.0, BLUE);
    purse(p, d, w - EDGE);

    if let Some(l) = line {
        about(p, d, &l, page, now, h - ABOUT_UP, &mut zones);
    } else {
        // Only the bag can be empty.
        look::outlined_center(p, "Ton sac est vide", w * 0.5, h - ABOUT_UP, look::TITLE, PAPER);
        let text = d.note(now).map_or("Reviens avec du butin : il t'en donne des espèces.", |n| &n.text);
        look::outlined_center(p, text, w * 0.5, h - ABOUT_UP + 28.0, look::TEXT, SOFT);
    }
    if d.paying.is_some() {
        till(p, d, h, &mut zones);
    } else {
        kinds(p, d, h - KINDS_UP, &mut zones);
        cards(p, d, page, h - CARDS_UP, &mut zones);
    }
    let keys: &[(&str, &str)] = if d.paying.is_some() {
        &[("◄ ►", "Changer"), ("Entrée", "Payer"), ("Échap", "Retour")]
    } else {
        &[("◄ ►", "Produit"), ("▲ ▼", "Catégorie"), ("Entrée", "Acheter"), ("Clic + souris", "Tourner"), ("Molette", "Zoom"), ("Échap", "Fermer")]
    };
    let hw = look::hints_width(p, keys);
    look::hints(p, (w - hw) * 0.5, h - 34.0, keys);
    (d.fair.zones, d.fair.size) = (zones, (w, h));
}

/// Its photo, asked for when it is not there yet.
fn photo(p: &mut Painter, l: &Line, r: Rect, radii: [f32; 4]) -> bool {
    let Some(key) = good(l).map(|g| g.key()) else { return false };
    let there = p.picture(key, r, radii);
    if !there {
        crate::homes::ask_good(key);
    }
    there
}

/// The shop goes on behind, out of focus, but for the thing itself; the words have some dark under
/// them.
fn glass(p: &mut Painter, clear: Option<[f32; 4]>) {
    let (w, h) = (p.full_w(), p.full_h());
    let hole = clear.map_or(Rect::new(0.0, 0.0, 0.0, 0.0), |[x, y, a, b]| Rect::new(x * w, y * h, a * w, b * h));
    p.glass_around(Rect::new(0.0, 0.0, w, h), GLASS.with_alpha(84), 0.04, hole, 70.0, 0.86);
    p.gradient(Rect::new(0.0, 0.0, w, 150.0), [INK.with_alpha(120), INK.with_alpha(46), INK.with_alpha(0)], 180.0, 0.0);
    p.gradient(Rect::new(0.0, h - 560.0, w, 560.0), [INK.with_alpha(0), INK.with_alpha(70), INK.with_alpha(150)], 180.0, 0.0);
}

/// What there is to pay with, at the top on the right.
fn purse(p: &mut Painter, d: &Desk, right: f32) {
    let mut x = right;
    // Who takes no card does not ask for an account.
    let shown = if d.kind() == Some(crate::atlas::Kind::Deal) { 1.. } else { 0.. };
    for &(name, has) in &[("Compte", d.bank), ("Espèces", d.money)][shown] {
        let amount = has.map_or("…".to_string(), dollars);
        let wide = p.measure(&amount, look::NAME, true).max(p.measure(name, look::SMALL, false));
        look::outlined(p, name, x - wide, 66.0, look::SMALL, SOFT);
        look::outlined(p, &amount, x - wide, 92.0, look::NAME, PAPER);
        x -= wide + 44.0;
    }
}

/// The name of the thing, what it is or what became of the sale, and the button that buys it.
fn about(p: &mut Painter, d: &Desk, l: &Line, page: &str, now: u64, y: f32, zones: &mut Vec<(Rect, Hit)>) {
    let cx = p.full_w() * 0.5;
    let name = fit(p, l.name, p.full_w() - 2.0 * EDGE, look::TITLE);
    look::outlined_center(p, &name, cx, y, look::TITLE, PAPER);
    let (owns, off, why) = (d.owns(l), d.takes_off(l), d.refused(l));
    let (ink, text) = match d.note(now) {
        _ if d.busy => (SOFT, "Un instant…".to_string()),
        Some(n) => (look::told(n.good), n.text.clone()),
        None if why.is_some() => (PALE, why.clone().unwrap_or_default()),
        None => match l.give {
            Give::Weapon { .. } if owns => (PALE, format!("{page} · déjà à toi")),
            Give::Weapon { rounds, .. } if rounds > 0 => (SOFT, format!("{page} · {rounds} munitions comprises")),
            Give::Piece { .. } if off => (PALE, format!("{page} · déjà sur toi")),
            Give::Piece { .. } if owns => (PALE, format!("{page} · tu le portes")),
            Give::Ware(Ware::Tool(t)) if d.kit.uses(t) > 0 => (SOFT, format!("{} · il t'en reste {}", Ware::Tool(t).about(), d.kit.uses(t))),
            Give::Ware(w) => (SOFT, w.about().to_string()),
            Give::Heal(health) => (SOFT, format!("Rend {health} % de ta santé")),
            Give::Drug(what, _) => {
                let (i, left) = (what.info(), d.stock.as_ref().map_or(0, |s| s.n(what)));
                (SOFT, format!("{} · il leur en reste {left} · une livraison en paie {}", weight(i.grams), dollars(seventh_house::haul::pays(i.price))))
            }
            Give::Rounds(_) if d.fair.hand.is_none() => (SOFT, "Prends d'abord en main l'arme à recharger.".to_string()),
            _ => (SOFT, page.to_string()),
        },
    };
    look::outlined_center(p, &text, cx, y + 28.0, look::TEXT, ink);
    if d.paying.is_some() || owns && !off || d.busy || why.is_some() {
        return;
    }
    let text = format!("{} · {}", if off { "Effacer" } else { "Acheter" }, dollars(l.price));
    let r = Rect::new(cx - 125.0, y + 48.0, 250.0, 44.0);
    let on = d.fair.hover == Some(Hit::Buy);
    p.rect_corners(r, if on { PAPER } else { BLUE }, [14.0, 3.0, 14.0, 3.0]);
    p.text_center(&text, cx, r.y + 29.0, look::ROW_ON, INK);
    zones.push((r, Hit::Buy));
}

/// Grams in kilograms, as one writes them.
pub(crate) fn kilos(grams: i64) -> String {
    let tenths = (grams + 50) / 100;
    if tenths % 10 == 0 { (tenths / 10).to_string() } else { format!("{},{}", tenths / 10, tenths % 10) }
}

/// As one says it of one thing.
fn weight(grams: i64) -> String {
    if grams < 1_000 { format!("{grams} g") } else { format!("{} kg", kilos(grams)) }
}

/// The kinds of things, the one shown over a line of blue.
fn kinds(p: &mut Painter, d: &Desk, y: f32, zones: &mut Vec<(Rect, Hit)>) {
    const APART: f32 = 38.0;
    let wide: Vec<f32> = d.pages.iter().map(|t| p.measure(t.0, look::ROW_ON, false)).collect();
    let all = wide.iter().sum::<f32>() + APART * wide.len().saturating_sub(1) as f32;
    // On a narrow screen the one shown is kept in sight.
    let room = p.full_w() - 2.0 * EDGE;
    let before = wide[..d.page.min(wide.len())].iter().map(|w| w + APART).sum::<f32>();
    let mut x = if all <= room {
        (p.full_w() - all) * 0.5
    } else {
        EDGE - (before + wide.get(d.page).unwrap_or(&0.0) * 0.5 - room * 0.5).clamp(0.0, all - room)
    };
    p.push_clip(Rect::new(EDGE - 20.0, y - 30.0, room + 40.0, 50.0));
    for (i, (t, w)) in d.pages.iter().zip(&wide).enumerate() {
        let on = i == d.page;
        let hover = d.fair.hover == Some(Hit::Page(i));
        look::outlined(p, t.0, x, y, if on { look::ROW_ON } else { look::ROW }, if on || hover { PAPER } else { SOFT });
        if on {
            p.rect(Rect::new(x, y + 11.0, *w, 3.0), BLUE, 1.5);
        }
        zones.push((Rect::new(x - APART * 0.5, y - 26.0, w + APART, 44.0), Hit::Page(i)));
        x += w + APART;
    }
    p.pop_clip();
}

fn cards(p: &mut Painter, d: &mut Desk, page: &str, y: f32, zones: &mut Vec<(Rect, Hit)>) {
    let all = d.lines().len();
    let room = p.full_w() - 2.0 * EDGE;
    let shown = (((room + GAP) / (CARD_W + GAP)) as usize).clamp(1, all.max(1));
    let first = d.scroll.min(d.focus.saturating_sub(1)).max((d.focus + 2).saturating_sub(shown)).min(all.saturating_sub(shown));
    d.scroll = first;
    let wide = shown as f32 * (CARD_W + GAP) - GAP;
    let x = (p.full_w() - wide) * 0.5;
    zones.push((Rect::new(x, y, wide, CARD_H), Hit::Cards));
    for (i, l) in d.lines().iter().enumerate().skip(first).take(shown) {
        let r = Rect::new(x + (i - first) as f32 * (CARD_W + GAP), y, CARD_W, CARD_H);
        card(p, d, l, page, r, i == d.focus, d.fair.hover == Some(Hit::Card(i)));
        zones.push((r, Hit::Card(i)));
    }
    // More of them on a side.
    for (more, cx, way) in [(first > 0, x - 26.0, -1.0), (first + shown < all, x + wide + 26.0, 1.0)] {
        if more {
            let cy = y + CARD_H * 0.5;
            p.segment([cx - 6.0 * way, cy - 12.0], [cx + 6.0 * way, cy], 3.0, BLUE);
            p.segment([cx + 6.0 * way, cy], [cx - 6.0 * way, cy + 12.0], 3.0, BLUE);
        }
    }
}

fn card(p: &mut Painter, d: &Desk, l: &Line, page: &str, r: Rect, on: bool, hover: bool) {
    let fill = if on { PAPER } else { INK.with_alpha(if hover { 205 } else { 140 }) };
    p.rect_corners(r, fill, CORNERS);
    let top = Rect::new(r.x + 6.0, r.y + 6.0, r.w - 12.0, 92.0);
    let round = [15.0, 2.0, 15.0, 2.0];
    let cx = r.x + r.w * 0.5;
    if !photo(p, l, top, round) {
        // The drawing is light: the chosen card keeps dark under it.
        if on {
            p.rect_corners(top, INK, round);
        }
        pictos::draw(p, picto(page, l), [cx, top.y + top.h * 0.5], 3.2, if on || hover { 1.0 } else { 0.8 });
    }
    let ink = if on { INK } else { PAPER };
    for (i, words) in two_lines(p, l.name, r.w - 20.0).iter().enumerate() {
        p.text_center(words, cx, r.y + 128.0 + 20.0 * i as f32, look::VALUE_ON, ink);
    }
    let owns = d.owns(l);
    let theirs = if d.worn(l) { "Porté" } else { "À toi" };
    let (text, ink) = match (owns, on) {
        (true, true) => (theirs.to_string(), Rgba::hex(0x1F5FB8)),
        (true, false) => (theirs.to_string(), BLUE),
        (false, true) => (dollars(l.price), INK),
        (false, false) => (dollars(l.price), PALE),
    };
    p.text_center(&text, cx, r.bottom() - 16.0, look::ROW_ON, ink);
}

/// A name over two lines at most. A long one keeps its end: what sets it apart from its neighbours.
pub(crate) fn two_lines(p: &mut Painter, name: &str, w: f32) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in name.split(' ') {
        let last = lines.last().cloned().unwrap_or_default();
        let longer = if last.is_empty() { word.to_string() } else { format!("{last} {word}") };
        if last.is_empty() || lines.len() == 2 || p.measure(&longer, look::VALUE_ON, false) <= w {
            *lines.last_mut().unwrap() = longer;
        } else {
            lines.push(word.to_string());
        }
    }
    if let Some(second) = lines.get_mut(1) {
        let whole = second.clone();
        let mut rest = whole.as_str();
        while p.measure(second, look::VALUE_ON, false) > w {
            let Some((_, less)) = rest.split_once(' ') else { break };
            rest = less;
            *second = format!("… {rest}");
        }
    }
    lines.iter().map(|l| fit(p, l, w, look::VALUE_ON)).collect()
}

/// How many, each with what it costs: in cash, there is nothing else to ask.
fn many(p: &mut Painter, d: &Desk, l: &Line, grams: i64, h: f32, zones: &mut Vec<(Rect, Hit)>) {
    const WIDE: f32 = 212.0;
    let (cx, y) = (p.full_w() * 0.5, h - CARDS_UP);
    look::outlined_center(p, "Combien ? Ils ne prennent que des espèces.", cx, h - KINDS_UP - 30.0, look::NAME, PAPER);
    let all = d.amounts(l);
    for (i, &n) in all.iter().enumerate() {
        let r = Rect::new(cx - (WIDE + GAP) * 0.5 * all.len() as f32 + GAP * 0.5 + (WIDE + GAP) * i as f32, y, WIDE, 128.0);
        let on = d.many == i;
        let hover = d.fair.hover == Some(Hit::Many(i));
        p.rect_corners(r, if on { PAPER } else { INK.with_alpha(if hover { 250 } else { 214 }) }, CORNERS);
        let mid = r.x + r.w * 0.5;
        let (ink, soft) = if on { (INK, INK) } else { (PAPER, SOFT) };
        p.text_center(&n.to_string(), mid, r.y + 46.0, look::TITLE, ink);
        p.text_center(&dollars(l.price * i64::from(n)), mid, r.y + 78.0, look::NAME, ink);
        let most = if i + 1 == all.len() && n > 1 { "le plus possible · " } else { "" };
        p.text_center(&format!("{most}{}", weight(grams * i64::from(n))), mid, r.y + 104.0, look::SMALL, soft);
        zones.push((r, Hit::Many(i)));
    }
    back(p, d, y, zones);
}

/// Out of the choice, under its cards.
fn back(p: &mut Painter, d: &Desk, y: f32, zones: &mut Vec<(Rect, Hit)>) {
    let cx = p.full_w() * 0.5;
    let r = Rect::new(cx - 80.0, y + 146.0, 160.0, 40.0);
    look::outlined_center(p, "Retour", cx, r.y + 26.0, look::ROW, if d.fair.hover == Some(Hit::Back) { PAPER } else { SOFT });
    zones.push((r, Hit::Back));
}

/// How it is paid: two cards in the place of the things.
fn till(p: &mut Painter, d: &Desk, h: f32, zones: &mut Vec<(Rect, Hit)>) {
    let Some(l) = d.paying else { return };
    let cx = p.full_w() * 0.5;
    if let Give::Drug(what, _) = l.give {
        return many(p, d, &l, what.info().grams, h, zones);
    }
    let text = match dollars(l.price) {
        price if d.pay == Pay::Crew => format!("{price} payés par ton groupe"),
        price if crate::shops::in_cash(&l) => format!("{price} en espèces seulement"),
        price => format!("Comment payes-tu {price} ?"),
    };
    look::outlined_center(p, &text, cx, h - KINDS_UP - 30.0, look::NAME, PAPER);
    let y = h - CARDS_UP;
    let crew = [(Pay::Crew, "Par ton groupe", d.crew_bank(), "sur le compte du groupe")];
    let own = [(Pay::Cash, "En espèces", d.money, "en main"), (Pay::Card, "Par carte bancaire", d.bank, "sur ton compte")];
    let ways = match () {
        _ if d.pay == Pay::Crew => &crew[..],
        _ if crate::shops::in_cash(&l) => &own[..1],
        _ => &own[..],
    };
    for (i, &(pay, name, has, wher)) in ways.iter().enumerate() {
        let r = Rect::new(cx - 324.0 * 0.5 * ways.len() as f32 + 6.0 + 324.0 * i as f32, y, 312.0, 128.0);
        let on = d.pay == pay;
        let hover = d.fair.hover == Some(Hit::Pay(pay));
        p.rect_corners(r, if on { PAPER } else { INK.with_alpha(if hover { 250 } else { 214 }) }, CORNERS);
        let mid = r.x + r.w * 0.5;
        p.text_center(name, mid, r.y + 44.0, look::NAME, if on { INK } else { PAPER });
        let enough = has.is_some_and(|m| m >= l.price);
        let (text, ink) = match has {
            None => ("Un instant…".to_string(), SOFT),
            Some(m) if enough => (format!("{} {}", if pay == Pay::Crew { "Il restera" } else { "Il te restera" }, dollars(m - l.price)), if on { INK } else { SOFT }),
            Some(m) => (format!("Il te manque {}", dollars(l.price - m)), if on { Rgba::hex(0xB3261E) } else { look::told(false) }),
        };
        p.text_center(&text, mid, r.y + 76.0, look::TEXT, ink);
        p.text_center(wher, mid, r.y + 100.0, look::SMALL, if on { INK } else { SOFT });
        zones.push((r, Hit::Pay(pay)));
    }
    back(p, d, y, zones);
}
