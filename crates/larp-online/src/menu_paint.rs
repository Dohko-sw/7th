//! Draws the character menu: a panel on the left in the settings panel's style, the person beside
//! it, and a full cover while there is nobody to show.

use larp_ui::primitives::Rect;
use larp_ui::theme::{Rgba, ty, vd};
use larp_ui::views::Painter;
use seventh_proto::look::{FIGURE_MOST, is_tattoo};

use crate::menu::{CHARACTER_BUTTONS, Do, Hit, Menu, Row, Screen, TABS, figure_name, slot_name};

const PANEL_W: f32 = 620.0;
const PAD: f32 = 32.0;
const HEADER_H: f32 = 132.0;
const TABS_H: f32 = 52.0;
const FOOTER_H: f32 = 64.0;
const NOTE_H: f32 = 44.0;
const GAP: f32 = 8.0;
const ARROW: f32 = 40.0;

/// The launcher's gradient and its glow, as the settings panel has them.
fn backdrop(p: &mut Painter, r: Rect) {
    p.gradient(r, [Rgba::hex(0x0E1420), Rgba::hex(0x0B0F17), vd::SURFACE_0], 135.0, 0.0);
    let glow = [28, 8, 0].map(|a| vd::ACCENT.with_alpha(a));
    p.gradient(Rect::new(r.x, r.y, r.w, r.h * 0.45), glow, 180.0, 0.0);
}

/// `s`, cut with an ellipsis to `max_w`.
pub(crate) fn fit(p: &mut Painter, s: &str, max_w: f32, token: larp_ui::theme::TypeToken) -> String {
    if p.measure(s, token, false) <= max_w {
        return s.to_string();
    }
    let mut cut: Vec<char> = s.chars().collect();
    while cut.pop().is_some() {
        let t: String = cut.iter().collect::<String>().trim_end().to_string() + "…";
        if p.measure(&t, token, false) <= max_w {
            return t;
        }
    }
    String::new()
}

pub(crate) fn paint(p: &mut Painter, m: &mut Menu) {
    let (w, h) = (p.full_w(), p.full_h());
    m.size = (w, h);
    m.zones.clear();
    if m.entering || m.known.roster.is_none() {
        backdrop(p, Rect::new(0.0, 0.0, w, h));
        p.logo(w * 0.5 - 70.0, h * 0.5 - 130.0, 140.0);
        let text = match &m.known.trouble {
            _ if m.entering => "Entrée dans le monde…",
            Some(t) => t,
            None => "Chargement de tes personnages…",
        };
        p.text_center(text, w * 0.5, h * 0.5 + 60.0, ty::SECTION, vd::TEXT);
        return;
    }
    let panel = Rect::new(0.0, 0.0, PANEL_W.min(w), h);
    if m.known.seen.ready {
        backdrop(p, panel);
    } else {
        backdrop(p, Rect::new(0.0, 0.0, w, h));
    }
    p.rect(Rect::new(panel.right() - 2.0, 0.0, 2.0, h), vd::ACCENT, 0.0);
    m.zones.push((panel, Hit::Panel));
    beside(p, m, panel, w, h);
    header(p, m, panel);

    let rows = m.rows();
    let mut top = HEADER_H;
    if m.screen == Screen::Edit {
        tabs(p, m, panel, top);
        top += TABS_H + 12.0;
    }
    if m.screen == Screen::Delete {
        let text = "Ce personnage disparaît pour toujours. Son nom redevient libre.";
        p.wrap(text, panel.x + PAD, top + 18.0, panel.w - 2.0 * PAD, ty::BODY, vd::TEXT_DIM);
        top += 72.0;
    }
    let area = Rect::new(panel.x, top, panel.w, h - FOOTER_H - NOTE_H - top);
    let heights: Vec<f32> = rows.iter().enumerate().map(|(i, r)| row_height(*r, i == m.focus)).collect();
    // The line chosen is always whole in view.
    let above: f32 = heights[..m.focus.min(heights.len())].iter().map(|x| x + GAP).sum();
    let total: f32 = heights.iter().map(|x| x + GAP).sum();
    let tall = heights.get(m.focus).copied().unwrap_or(0.0);
    m.scroll = m.scroll.min(above).max(above + tall - area.h).clamp(0.0, (total - GAP - area.h).max(0.0));
    p.push_clip(area);
    let mut y = area.y - m.scroll;
    for (i, (row, rh)) in rows.iter().zip(&heights).enumerate() {
        let r = Rect::new(panel.x + PAD, y, panel.w - 2.0 * PAD, *rh);
        if r.bottom() > area.y && r.y < area.bottom() {
            line(p, m, i, *row, r);
        }
        y += rh + GAP;
    }
    p.pop_clip();

    let base = h - FOOTER_H - 16.0;
    if m.waits() {
        p.text("Un instant…", panel.x + PAD, base, ty::BODY, vd::TEXT_DIM, false);
    } else if let Some(note) = m.note {
        p.text(note, panel.x + PAD, base, ty::BODY, vd::STATUS_DANGER_TEXT, false);
    }
    footer(p, m, panel, h);
}

/// Under the person: who it is, or that they are on the way.
fn beside(p: &mut Painter, m: &Menu, panel: Rect, w: f32, h: f32) {
    let cx = (panel.right() + w) * 0.5;
    let seen = &m.known.seen;
    let text = if seen.failed.is_some() && seen.ready {
        "Cette personne ne peut pas être affichée, choisis-en une autre"
    } else if seen.failed.is_some() {
        "Le personnage ne peut pas être affiché ici."
    } else if !seen.ready {
        "Préparation…"
    } else if seen.busy {
        "Habillage…"
    } else if matches!(m.rows().get(m.focus), Some(Row::Slot(s)) if m.screen == Screen::Edit && is_tattoo(*s)) {
        "Un vêtement peut cacher le tatouage"
    } else {
        "Glisse la souris pour tourner, la molette pour zoomer"
    };
    let y = if seen.ready { h - 40.0 } else { h * 0.5 };
    let tw = p.measure(text, ty::HINT, false);
    p.rect(Rect::new(cx - tw * 0.5 - 16.0, y - 21.0, tw + 32.0, 32.0), vd::SURFACE_0.with_alpha(170), 16.0);
    p.text_center(text, cx, y, ty::HINT, vd::TEXT);
}

fn header(p: &mut Painter, m: &Menu, panel: Rect) {
    let x = panel.x + PAD;
    p.logo(x, 34.0, 60.0);
    let (title, under) = match m.screen {
        Screen::List => (
            "Tes personnages".to_string(),
            format!("{} sur {} · choisis qui entre dans le monde", m.characters().len(), m.most()),
        ),
        Screen::Sex => ("Femme ou homme ?".into(), "Étape 1 sur 4".into()),
        Screen::Person if m.draft.id.is_some() => (m.draft.name.clone(), "Change de personnage de base".into()),
        Screen::Person => ("Personnage de base".into(), "Étape 2 sur 4 · choisis qui tu veux être".into()),
        Screen::Edit if m.draft.id.is_some() => (m.draft.name.clone(), "Change son apparence".into()),
        Screen::Edit => ("Personnalisation".into(), "Étape 3 sur 4 · tout peut encore changer plus tard".into()),
        Screen::Name => ("Son nom".into(), "Étape 4 sur 4 · les autres joueurs le verront".into()),
        Screen::Delete => (format!("Supprimer {} ?", m.draft.name), "Impossible de revenir en arrière".into()),
    };
    let x = x + 76.0;
    let title = fit(p, &title, panel.right() - PAD - x, ty::SECTION);
    p.text(&title, x, 62.0, ty::SECTION, vd::TEXT, false);
    p.text(&under, x, 88.0, ty::HINT, vd::TEXT_DIM, false);
    // How far a new character is.
    let steps = [Screen::Sex, Screen::Person, Screen::Edit, Screen::Name];
    if let Some(at) = steps.iter().position(|&s| s == m.screen).filter(|_| m.draft.id.is_none()) {
        let w = (panel.w - 2.0 * PAD - 3.0 * GAP) / 4.0;
        for i in 0..steps.len() {
            let r = Rect::new(panel.x + PAD + (w + GAP) * i as f32, HEADER_H - 20.0, w, 4.0);
            p.rect(r, if i <= at { vd::ACCENT } else { vd::SURFACE_3 }, 2.0);
        }
    }
}

fn tabs(p: &mut Painter, m: &mut Menu, panel: Rect, y: f32) {
    let w = (panel.w - 2.0 * PAD) / TABS.len() as f32;
    for (i, name) in TABS.iter().enumerate() {
        let r = Rect::new(panel.x + PAD + w * i as f32, y, w, TABS_H - 8.0);
        let on = i == m.tab;
        p.text_center(name, r.x + w * 0.5, y + 28.0, ty::BODY, if on { vd::TEXT } else { vd::TEXT_DIM });
        let bar = Rect::new(r.x, r.bottom() - 3.0, w, 3.0);
        p.rect(bar, if on { vd::ACCENT } else { vd::SURFACE_3 }, 0.0);
        m.zones.push((r, Hit::Tab(i)));
    }
}

fn row_height(row: Row, chosen: bool) -> f32 {
    match row {
        Row::Character(_) if chosen => 136.0,
        Row::Character(_) => 72.0,
        Row::Sex(_) => 96.0,
        Row::Button(_) | Row::New => 56.0,
        Row::Colour(_) => 60.0,
        _ => 72.0,
    }
}

fn line(p: &mut Painter, m: &mut Menu, i: usize, row: Row, r: Rect) {
    let chosen = i == m.focus;
    m.zones.push((r, Hit::Row(i)));
    if let Row::Button(what) = row {
        let name = if what == Do::Parts && m.parts { "Masquer les zones du corps" } else { button_name(what) };
        let main = !matches!(what, Do::Random | Do::Base | Do::Parts | Do::Reset | Do::Back);
        return button(p, r, name, chosen, main, what == Do::Delete);
    }
    if row == Row::New {
        return button(p, r, "Créer un personnage", chosen, true, false);
    }
    if let Row::Sex(man) = row {
        return button(p, r, if man { "Homme" } else { "Femme" }, chosen, false, false);
    }
    p.rect(r, if chosen { vd::SURFACE_3 } else { vd::SURFACE_2.with_alpha(190) }, vd::RADIUS_M);
    if chosen {
        p.border(r, vd::ACCENT, 1.5, vd::RADIUS_M, None);
    }
    let x = r.x + 20.0;
    if let Row::Character(c) = row {
        return character(p, m, i, c, r, chosen);
    }
    if row == Row::Name {
        p.text("Nom", x, r.y + 27.0, ty::HINT, vd::TEXT_DIM, false);
        let name = format!("{}{}", m.draft.name, if chosen { "_" } else { "" });
        p.text(&name, x, r.y + 53.0, ty::ROW, vd::TEXT, false);
        return;
    }
    // ‹ value ›, and which of how many.
    let label = match row {
        Row::Person => "Personnage",
        Row::Look => "Son style",
        Row::Figure(f) => figure_name(f),
        Row::Slot(s) => slot_name(s),
        _ => "Couleur",
    };
    let (label_y, value_y) = if r.h < 70.0 { (r.y + 23.0, r.y + 46.0) } else { (r.y + 27.0, r.y + 53.0) };
    let right = r.right() - 12.0 - 2.0 * ARROW - 8.0;
    let refused = m.refused(row);
    p.text(label, x, label_y, ty::HINT, vd::TEXT_DIM, false);
    if refused {
        p.text_right("Ne va pas sur ce personnage", right - 12.0, label_y, ty::CAPTION, vd::STATUS_WARNING, false);
    } else if let Some((at, of)) = m.position(row) {
        p.text_right(&format!("{at} / {of}"), right - 12.0, label_y, ty::CAPTION, vd::TEXT_TERTIARY, true);
    }
    let value = m.value(row);
    if let Row::Figure(f) = row {
        p.text_right(&value, right - 12.0, label_y, ty::HINT, vd::TEXT, true);
        slider(p, m, i, m.draft.look.figure[f as usize], Rect::new(x, r.bottom() - 30.0, right - 24.0 - x, 20.0));
    } else {
        let value = fit(p, &value, right - 12.0 - x, ty::ROW);
        p.text(&value, x, value_y, ty::ROW, if refused { vd::TEXT_DIM } else { vd::TEXT }, false);
    }
    let cy = r.y + r.h * 0.5;
    for (ax, side, hit) in [(right, 1.0, Hit::Before(i)), (right + ARROW + 8.0, -1.0, Hit::After(i))] {
        let a = Rect::new(ax, cy - ARROW * 0.5, ARROW, ARROW);
        p.rect(a, if chosen { vd::ACCENT } else { vd::SURFACE_3 }, vd::RADIUS_S);
        let ink = vd::TEXT;
        let c = ax + ARROW * 0.5;
        p.segment([c + 4.0 * side, cy - 7.0], [c - 4.0 * side, cy], 2.5, ink);
        p.segment([c - 4.0 * side, cy], [c + 4.0 * side, cy + 7.0], 2.5, ink);
        m.zones.push((a, hit));
    }
}

/// A bar with its middle marked, filled from there to the value. `r` is what can be held.
fn slider(p: &mut Painter, m: &mut Menu, i: usize, v: i8, r: Rect) {
    let cy = r.y + r.h * 0.5;
    let middle = r.x + r.w * 0.5;
    let at = middle + r.w * 0.5 * v as f32 / FIGURE_MOST as f32;
    p.rect(Rect::new(r.x, cy - 3.0, r.w, 6.0), vd::SURFACE_0, 3.0);
    p.rect(Rect::new(middle.min(at), cy - 3.0, (at - middle).abs(), 6.0), vd::ACCENT, 3.0);
    p.rect(Rect::new(middle - 1.0, cy - 8.0, 2.0, 16.0), vd::TEXT_TERTIARY, 0.0);
    p.rect(Rect::new(at - 8.0, cy - 8.0, 16.0, 16.0), vd::TEXT, 8.0);
    m.zones.push((r, Hit::Bar(i)));
}

fn button_name(what: Do) -> &'static str {
    match what {
        Do::Random => "Au hasard",
        Do::Base => "Changer de personnage de base",
        Do::Parts => "Régler zone par zone",
        Do::Reset => "Remettre le corps normal",
        Do::Next => "Continuer",
        Do::Save => "Enregistrer",
        Do::Create => "Créer ce personnage",
        Do::Back => "Retour",
        Do::Delete => "Supprimer pour toujours",
    }
}

fn button(p: &mut Painter, r: Rect, name: &str, chosen: bool, main: bool, danger: bool) {
    let strong = if danger { vd::STATUS_DANGER } else { vd::ACCENT };
    let (fill, ink) = match (chosen, main) {
        (true, _) => (strong, vd::TEXT),
        (false, true) => (strong.with_alpha(46), vd::TEXT),
        (false, false) => (vd::SURFACE_2.with_alpha(190), vd::TEXT),
    };
    p.rect(r, fill, vd::RADIUS_M);
    p.text_center(name, r.x + r.w * 0.5, r.y + r.h * 0.5 + 7.0, ty::ROW, ink);
}

fn character(p: &mut Painter, m: &mut Menu, i: usize, c: usize, r: Rect, chosen: bool) {
    let Some(entry) = m.characters().get(c) else { return };
    let (name, look, xp) = (entry.name.clone(), entry.look, entry.xp);
    let x = r.x + 20.0;
    let name = fit(p, &name, r.w - 40.0, ty::ROW);
    p.text(&name, x, r.y + 32.0, ty::ROW, vd::TEXT, false);
    let who = format!("{} · niveau {}", if look.man { "Homme" } else { "Femme" }, seventh_proto::level::level_of(xp));
    p.text(&who, x, r.y + 55.0, ty::HINT, vd::TEXT_DIM, false);
    if !chosen {
        return;
    }
    let w = (r.w - 40.0 - 2.0 * GAP) / CHARACTER_BUTTONS.len() as f32;
    for (b, name) in CHARACTER_BUTTONS.iter().enumerate() {
        let br = Rect::new(x + (w + GAP) * b as f32, r.y + 76.0, w, 44.0);
        let on = b == m.button;
        let fill = match (on, b) {
            (true, 2) => vd::STATUS_DANGER,
            (true, _) => vd::ACCENT,
            _ => vd::SURFACE_1,
        };
        p.rect(br, fill, vd::RADIUS_S);
        p.text_center(name, br.x + w * 0.5, br.y + 28.0, ty::BODY, vd::TEXT);
        m.zones.push((br, Hit::Button(i, b)));
    }
}

fn footer(p: &mut Painter, m: &Menu, panel: Rect, h: f32) {
    p.rect(Rect::new(panel.x, h - FOOTER_H, panel.w - 2.0, 1.0), vd::SURFACE_3, 0.0);
    let keys: &[(&str, &str)] = match m.screen {
        Screen::List => &[("Flèches", "Choisir"), ("Entrée", "Valider"), ("F10", "Réglages")],
        Screen::Sex => &[("Flèches", "Choisir"), ("Entrée", "Valider"), ("Échap", "Retour")],
        Screen::Person => &[("Flèches", "Changer"), ("Entrée", "Valider"), ("Échap", "Retour")],
        Screen::Edit => &[("Flèches", "Changer"), ("Tab", "Onglet"), ("Échap", "Retour")],
        Screen::Name | Screen::Delete => &[("Entrée", "Valider"), ("Échap", "Retour")],
    };
    let cy = h - FOOTER_H * 0.5;
    let mut x = panel.x + PAD;
    for (key, what) in keys {
        x += p.keycap(key, x, cy, vd::TEXT) + 8.0;
        x += p.text(what, x, cy + 5.0, ty::HINT, vd::TEXT_DIM, false) + 22.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::{Feed, Input, Known, Pointer, vk};
    use larp_ui::primitives::{FramePacket, OutputSpec, SLOT_MIDDLE};
    use larp_ui::text::TextSystem;
    use seventh_proto::roster::{Entry, Roster};
    use seventh_proto::{Look, wardrobe};
    use std::sync::Arc;

    /// Every screen, painted: within what a packet holds, the chosen line in view, and what is
    /// painted can be clicked.
    #[test]
    fn every_screen_is_painted_whole_and_answers_to_a_click() {
        let mut text = TextSystem::new();
        let characters = (1..=5)
            .map(|id| Entry { id, name: format!("Un nom très très long n° {id}"), look: Look::plain(wardrobe::LUCIA), money: 0, xp: 0, manner: Default::default() })
            .collect();
        let known = Known { roster: Some(Arc::new(Roster { max: 5, last: 5, characters })), ..Known::default() };
        let mut m = Menu::new(1);
        let mut now = 0;
        let mut draw = |m: &mut Menu, size: (u32, u32)| {
            m.feed(Feed::Choosing(known.clone()));
            let mut packet = FramePacket::with_capacity();
            packet.reset(OutputSpec::new(size.0, size.1, 1), 1);
            let mut p = Painter::new(&mut packet, &mut text);
            p.begin_slot(SLOT_MIDDLE);
            p.set_screen_origin();
            paint(&mut p, m);
            assert_eq!(p.error(), None);
            for (r, hit) in &m.zones {
                let ok = r.x >= 0.0 && r.right() <= m.size.0 && (*hit != Hit::Row(m.focus) || (r.y >= 0.0 && r.bottom() <= m.size.1));
                assert!(ok, "{hit:?} at {r:?} of {:?}", m.size);
            }
            assert!(m.zones.iter().any(|z| z.1 == Hit::Row(m.focus)), "{:?}", m.screen);
        };
        let mut tap = |m: &mut Menu, key: u8| {
            for keys in [&[key][..], &[]] {
                now += 8;
                m.input(Input { keys, ..Input::default() }, now);
            }
        };
        for size in [(1920, 1080), (1280, 720), (3440, 1440)] {
            draw(&mut m, size);
            tap(&mut m, 0);
            // Every line of the editor, on every tab.
            tap(&mut m, vk::RIGHT);
            tap(&mut m, vk::ENTER);
            assert_eq!(m.screen, Screen::Edit);
            m.parts = true;
            for _ in 0..TABS.len() {
                for _ in 0..m.rows().len() {
                    draw(&mut m, size);
                    tap(&mut m, vk::DOWN);
                }
                tap(&mut m, vk::TAB);
            }
            for screen in [Screen::Sex, Screen::Person, Screen::Name, Screen::Delete, Screen::Edit] {
                (m.screen, m.focus) = (screen, 0);
                draw(&mut m, size);
            }
            tap(&mut m, vk::ESCAPE);
            draw(&mut m, size);
        }
        // "Modifier" of the chosen character, clicked where it is painted.
        let i = m.focus;
        let (r, _) = *m.zones.iter().find(|z| z.1 == Hit::Button(i, 1)).unwrap();
        for left in [false, true] {
            now += 8;
            let pointer = Pointer { x: (r.x + 5.0) / m.size.0, y: (r.y + 5.0) / m.size.1, left };
            m.input(Input { pointer: Some(pointer), ..Input::default() }, now);
        }
        assert_eq!(m.screen, Screen::Edit);
    }

    /// `LARP_MENU_SHOTS=<dir>`: the screens as pictures, to look at them without the game.
    #[test]
    fn the_screens_as_pictures() {
        use crate::stage::Seen;
        use larp_ui::raster::{Image, render};
        let Some(dir) = std::env::var_os("LARP_MENU_SHOTS").map(std::path::PathBuf::from) else { return };
        let (w, h) = (1920, 1080);
        let scene = Image { width: w, height: h, rgba: [120, 150, 170, 255].repeat((w * h) as usize) };
        let mut text = TextSystem::new();
        let character = |id, name: &str, model| Entry { id, name: name.into(), look: Look::plain(model), money: 0, xp: 0, manner: Default::default() };
        let characters = vec![character(1, "Ana", wardrobe::LUCIA), character(2, "Marco Diaz", wardrobe::JASON), character(3, "Nora", wardrobe::LUCIA)];
        let mut m = Menu::new(5);
        let mut now = 0;
        let mut shot = |m: &mut Menu, name: &str, keys: &[u8], ready: bool| {
            for k in keys {
                for held in [&[*k][..], &[]] {
                    now += 8;
                    m.input(Input { keys: held, ..Input::default() }, now);
                }
            }
            let seen = Seen { ready, model: m.draft.look.model, looks: (1..=24).collect(), look: 3, ..Seen::default() };
            let roster = Some(Arc::new(Roster { max: 5, last: 2, characters: characters.clone() }));
            let wish = m.feed(Feed::Choosing(Known { roster: roster.clone(), seen: seen.clone(), ..Known::default() }));
            let colours = wish.colours_of.map(|i| (i, vec![0, 1, 2]));
            m.feed(Feed::Choosing(Known { roster, seen, colours, ..Known::default() }));
            let mut packet = FramePacket::with_capacity();
            packet.reset(OutputSpec::new(w, h, 1), 1);
            let mut p = Painter::new(&mut packet, &mut text);
            p.begin_slot(SLOT_MIDDLE);
            p.set_screen_origin();
            paint(&mut p, m);
            packet.finish();
            let img = render(&packet, &scene, text.atlas().pixels(), larp_ui::text::ATLAS_SIZE, larp_ui::shade::UiParams::default());
            larp_ui::soft::write_png(&img, &dir.join(name)).unwrap();
        };
        shot(&mut m, "0-wait.png", &[0], false);
        shot(&mut m, "1-list.png", &[], true);
        shot(&mut m, "2-sex.png", &[vk::DOWN, vk::DOWN, vk::ENTER, vk::DOWN], true);
        shot(&mut m, "2-person.png", &[vk::ENTER, vk::RIGHT, vk::RIGHT, vk::RIGHT], true);
        shot(&mut m, "3-hair.png", &[vk::UP, vk::ENTER, vk::RIGHT, vk::RIGHT], true);
        shot(&mut m, "3-tattoos.png", &[vk::TAB, vk::RIGHT, vk::RIGHT], true);
        shot(&mut m, "3-body.png", &[vk::TAB, vk::RIGHT, vk::RIGHT, vk::DOWN, vk::LEFT, vk::LEFT, vk::LEFT], true);
        shot(&mut m, "3-parts.png", &[vk::DOWN, vk::DOWN, vk::ENTER, vk::DOWN, vk::DOWN, vk::RIGHT], true);
        shot(&mut m, "3-clothes.png", &[vk::TAB, vk::RIGHT, vk::RIGHT], true);
        shot(&mut m, "4-hat.png", &[vk::TAB, vk::RIGHT, vk::RIGHT, vk::RIGHT], true);
        shot(&mut m, "5-name.png", &[vk::UP, vk::ENTER], true);
        m.screen = Screen::Delete;
        shot(&mut m, "6-delete.png", &[], true);
    }
}
