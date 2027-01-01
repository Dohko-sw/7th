//! Draws our own shops' list ([`crate::shops`]) and the line that offers it, in the look of the
//! game's own menus ([`crate::look`]).

use larp_ui::primitives::Rect;
use larp_ui::views::Painter;

use crate::atlas::Kind;
use crate::look::{self, BLUE, LEFT, PANEL_W, PAPER, ROW_H, SOFT};
use crate::menu_paint::fit;
use crate::shops::{Desk, Give, Line, Pay, dollars};

const TABS_H: f32 = 34.0;
const ABOUT_H: f32 = 50.0;
const HINTS_H: f32 = 44.0;

/// What the key that uses things does here.
pub(crate) fn prompt(p: &mut Painter, key: u8, text: &str) {
    prompt_at(p, key, text, p.full_h() * 0.84);
}

pub(crate) fn prompt_at(p: &mut Painter, key: u8, text: &str, cy: f32) {
    let tw = p.measure(text, look::ROW_ON, false);
    let x = (p.full_w() - tw - look::press_width(p, key) - 10.0) * 0.5;
    let kw = look::press(p, key, x, cy);
    look::outlined(p, text, x + kw + 10.0, cy + look::ROW.size * 0.36, look::ROW_ON, PAPER);
}

pub(crate) fn paint(p: &mut Painter, d: &mut Desk, now: u64) {
    let Some(kind) = d.kind() else { return };
    p.set_opacity(1.0);
    if !d.open {
        // Low in the middle, where the game asks its own.
        return prompt(p, d.key, kind.label());
    }
    if crate::showcase::has(kind) {
        return crate::showcase_paint::paint(p, d, now);
    }
    if let Some(line) = d.paying {
        return till(p, d, &line, now);
    }
    let bank = matches!(kind, Kind::Bank | Kind::Machine);
    let y = look::top(p);
    let tabs = if d.pages.len() > 1 { TABS_H } else { 0.0 };
    let room = look::above_map(p) - y - look::TITLE_H - tabs - ABOUT_H - HINTS_H;
    let all = d.lines().len();
    let shown = all.min(((room / ROW_H) as usize).max(3));
    let tall = look::TITLE_H + tabs + ROW_H * shown as f32 + ABOUT_H;
    look::panel(p, Rect::new(0.0, y, PANEL_W, tall));
    let amount = |n: Option<i64>| n.map_or("… $".to_string(), dollars);
    let money = amount(if bank { d.bank } else { d.money });
    let mut top = look::title(p, Rect::new(0.0, y, PANEL_W, look::TITLE_H), kind.label(), &money);
    if tabs > 0.0 {
        let name = d.pages.get(d.page).map_or("", |t| t.0);
        look::section(p, Rect::new(0.0, top, PANEL_W, tabs), name);
        let of = format!("{} / {}", d.page + 1, d.pages.len());
        p.text_right(&of, PANEL_W - LEFT, top + tabs - 13.0, look::SMALL, SOFT, true);
        top += tabs;
    }

    // The line chosen is always in view, with one more on each side of it.
    let first = d.scroll.min(d.focus.saturating_sub(1)).max((d.focus + 2).saturating_sub(shown)).min(all - shown);
    d.scroll = first;
    for (i, l) in d.lines().iter().enumerate().skip(first).take(shown) {
        line(p, d, l, i == d.focus, Rect::new(0.0, top + ROW_H * (i - first) as f32, PANEL_W, ROW_H));
    }
    look::position(p, PANEL_W, top, ROW_H * shown as f32, first, shown, all);

    let y = top + ROW_H * shown as f32;
    let (ink, text) = match d.note(now) {
        _ if d.busy => (SOFT, "Un instant…".to_string()),
        Some(n) => (look::told(n.good), n.text.clone()),
        None if bank => (SOFT, format!("En main : {}", amount(d.money))),
        None if all > shown => (SOFT, format!("{} / {all}", d.focus + 1)),
        None => (SOFT, String::new()),
    };
    let text = fit(p, &text, PANEL_W - 2.0 * LEFT, look::TEXT);
    p.text(&text, LEFT, y + 30.0, look::TEXT, ink, false);
    let keys: &[(&str, &str)] = if tabs > 0.0 {
        &[("Entrée", "Choisir"), ("◄ ►", if bank { "Retirer ou déposer" } else { "Rayon" }), ("Échap", "Fermer")]
    } else {
        &[("Entrée", "Choisir"), ("Échap", "Fermer")]
    };
    look::hints(p, LEFT, y + ABOUT_H + 24.0, keys);
}

/// How what was picked is paid, with what there is in hand and on the account.
fn till(p: &mut Painter, d: &Desk, l: &Line, now: u64) {
    let y = look::top(p);
    look::panel(p, Rect::new(0.0, y, PANEL_W, look::TITLE_H + TABS_H + 2.0 * ROW_H + ABOUT_H));
    let name = fit(p, l.name, PANEL_W * 0.62, look::TITLE);
    let mut top = look::title(p, Rect::new(0.0, y, PANEL_W, look::TITLE_H), &name, &dollars(l.price));
    look::section(p, Rect::new(0.0, top, PANEL_W, TABS_H), "Payer");
    top += TABS_H;
    for (pay, name, has) in [(Pay::Cash, "En espèces", d.money), (Pay::Card, "Par carte bancaire", d.bank)] {
        let r = Rect::new(0.0, top, PANEL_W, ROW_H);
        let chosen = d.pay == pay;
        let ink = look::row(p, r, chosen);
        let (words, value) = if chosen { (look::ROW_ON, look::VALUE_ON) } else { (look::ROW, look::VALUE) };
        let base = r.y + r.h * 0.5 + look::ROW.size * 0.36;
        let enough = has.is_some_and(|h| h >= l.price);
        let right = has.map_or("…".to_string(), dollars);
        let rw = p.measure(&right, value, false);
        let ink_right = if chosen { ink } else if enough { SOFT } else { look::told(false) };
        p.text(&right, r.right() - LEFT - rw, base - 0.7, value, ink_right, false);
        p.text(name, LEFT, base, words, ink, false);
        top += ROW_H;
    }
    let (has, wher) = if d.pay == Pay::Cash { (d.money, "en main") } else { (d.bank, "sur ton compte") };
    let (ink, text) = match (d.note(now), has) {
        (Some(n), _) => (look::told(n.good), n.text.clone()),
        (None, Some(h)) if h < l.price => (look::told(false), format!("Il te manque {} {wher}.", dollars(l.price - h))),
        (None, Some(h)) => (SOFT, format!("Il te restera {} {wher}.", dollars(h - l.price))),
        (None, None) => (SOFT, "Un instant…".to_string()),
    };
    p.text(&text, LEFT, top + 30.0, look::TEXT, ink, false);
    look::hints(p, LEFT, top + ABOUT_H + 24.0, &[("Entrée", "Payer"), ("▲ ▼", "Changer"), ("Échap", "Retour")]);
}

fn line(p: &mut Painter, d: &Desk, l: &Line, chosen: bool, r: Rect) {
    let ink = look::row(p, r, chosen);
    let (words, value) = if chosen { (look::ROW_ON, look::VALUE_ON) } else { (look::ROW, look::VALUE) };
    let base = r.y + r.h * 0.5 + look::ROW.size * 0.36;
    let worn = d.worn(l);
    let right = match l.give {
        Give::Withdraw(_) | Give::Deposit(_) => String::new(),
        _ if worn => "porté".to_string(),
        _ => dollars(l.price),
    };
    let end = r.right() - LEFT;
    let rw = p.measure(&right, value, false);
    p.text(&right, end - rw, base - 0.7, value, if chosen { ink } else if worn { BLUE } else { SOFT }, false);
    let name = fit(p, l.name, end - rw - 14.0 - LEFT, words);
    p.text(&name, LEFT, base, words, ink, false);
}

#[cfg(test)]
mod tests {
    use super::Kind;
    use crate::shops::tests::shown;

    #[test]
    fn as_pictures() {
        for (file, kind, keys) in [
            ("9-prompt.png", Kind::Grocery, &[][..]),
            ("9-guns.png", Kind::Guns, &[&[b'E'][..], &[], &[0x27], &[], &[0x28], &[], &[0x28]][..]),
            ("9-tattoo.png", Kind::Tattoo, &[&[b'E'][..]]),
            ("9-clothes.png", Kind::Clothes, &[&[b'E'][..], &[], &[0x27], &[], &[0x28]]),
            ("9-food.png", Kind::Food, &[&[b'E'][..], &[], &[0x28]]),
            ("9-bank.png", Kind::Bank, &[&[b'E'][..]]),
            ("9-pay.png", Kind::Guns, &[&[b'E'][..], &[], &[0x27], &[], &[0x28], &[], &[0x0D], &[], &[0x28]]),
        ] {
            crate::ui::tests::shot(file, (1920, 1080), |p| super::paint(p, &mut shown(kind, keys), 10_000));
        }
        // With photos: a white room, and something dark in its middle.
        let photo: Vec<u8> = (0..320 * 200)
            .flat_map(|i| {
                let (x, y) = ((i % 320) as f32 - 160.0, (i / 320) as f32 - 100.0);
                let v = if x.abs() < 110.0 && (y + 10.0).abs() < 18.0 || (x - 70.0).abs() < 18.0 && (0.0..60.0).contains(&y) { 48 } else { 226 };
                [v, v, v, 255]
            })
            .collect();
        let mut d = shown(Kind::Guns, &[&[b'E'], &[], &[0x27], &[], &[0x28]]);
        let keys: Vec<u64> = d.lines().iter().filter_map(crate::showcase::good).map(|g| g.key()).collect();
        keys.iter().for_each(|k| _ = larp_ui::pictures::put(*k, &photo));
        d.fair.shows = crate::display::Shows { held: true, thing: true, clear: [0.31, 0.2, 0.38, 0.3], ..Default::default() };
        crate::ui::tests::shot("9-guns-photos.png", (1920, 1080), |p| super::paint(p, &mut d, 10_000));
        larp_ui::pictures::drop_all();
        // With the weapon seen, a weapon carried already, and on a narrow screen.
        let open = |keys: &[&[u8]]| {
            let mut d = shown(Kind::Guns, keys);
            d.fair.owned = vec![0x362C_337E];
            d
        };
        let pistols: &[&[u8]] = &[&[b'E'], &[], &[0x27], &[], &[0x28]];
        for (file, size) in [("9-guns-room.png", (1920, 1080)), ("9-guns-narrow.png", (1280, 960)), ("9-guns-wide.png", (3440, 1440))] {
            crate::ui::tests::shot(file, size, |p| {
                let mut d = open(pistols);
                d.fair.shows = crate::display::Shows { held: true, thing: file.contains("room"), clear: [0.31, 0.2, 0.38, 0.3], ..Default::default() };
                super::paint(p, &mut d, 10_000)
            });
        }
    }

    /// Neighbours in a list are told apart by the end of their names.
    #[test]
    fn a_long_name_keeps_its_end() {
        let mut text = larp_ui::text::TextSystem::new();
        let mut packet = larp_ui::primitives::FramePacket::with_capacity();
        packet.reset(larp_ui::primitives::OutputSpec::new(1920, 1080, 1), 1);
        let mut p = larp_ui::views::Painter::new(&mut packet, &mut text);
        let mut of = |name| crate::showcase_paint::two_lines(&mut p, name, 138.0);
        assert_eq!(of("Chemise décontractée noire 1"), ["Chemise", "… noire 1"]);
        assert_eq!(of("Klose K17"), ["Klose K17"]);
        assert!(of("Anticonstitutionnellement-long-et-encore 12").len() <= 2);
    }

    #[test]
    fn a_list_of_any_length_is_drawn_whatever_the_screen() {
        use larp_ui::primitives::{FramePacket, OutputSpec, SLOT_MIDDLE};
        for (w, h) in [(1920, 1080), (1280, 720), (3440, 1440)] {
            for kind in [Kind::Clothes, Kind::Barber, Kind::Machine, Kind::Guns] {
                let mut d = shown(kind, &[&[b'E']]);
                for focus in [0, d.lines().len() / 2, d.lines().len() - 1, 0] {
                    d.focus = focus;
                    let mut text = larp_ui::text::TextSystem::new();
                    let mut packet = FramePacket::with_capacity();
                    packet.reset(OutputSpec::new(w, h, 1), 1);
                    let mut p = larp_ui::views::Painter::new(&mut packet, &mut text);
                    p.begin_slot(SLOT_MIDDLE);
                    p.set_screen_origin();
                    super::paint(&mut p, &mut d, 10_000);
                    assert!(p.error().is_none(), "{:?}", p.error());
                    assert!(d.scroll <= focus && focus < d.scroll + 20);
                    packet.finish();
                }
            }
        }
    }
}
