//! Draws the character menu: a panel on the left in the settings panel's style, the person beside
//! it, and a full cover while there is nobody to show.

use larp_ui::primitives::Rect;
use larp_ui::theme::{Rgba, TypeToken, ty, vd};
use larp_ui::views::Painter;
use seventh_proto::look::{BEARD, FIGURE_MOST, HAIR, HAIR_COLOUR, is_tattoo};
use seventh_proto::wardrobe;

use crate::menu::{CHARACTER_BUTTONS, COLUMNS, Do, Hit, LINES, Menu, PAGE, Row, Screen, TABS, before, figure_name, slot_name};
use crate::pictos;

const PANEL_W: f32 = 620.0;
const PAD: f32 = 32.0;
const HEADER_H: f32 = 132.0;
const TABS_H: f32 = 52.0;
const FOOTER_H: f32 = 64.0;
const NOTE_H: f32 = 44.0;
const GAP: f32 = 8.0;
const ARROW: f32 = 40.0;
const SWITCH_H: f32 = 44.0;
const CHIP_H: f32 = 34.0;
const TILE_H: f32 = 112.0;
/// Over the tiles: what is chosen, and the page.
const GRID_HEAD: f32 = 36.0;
const GRID_H: f32 = GRID_HEAD + LINES as f32 * (TILE_H + GAP) - GAP;
const SHADES_H: f32 = 48.0;
const SHADE_W: f32 = 38.0;
/// The words on a tile.
const TILE: TypeToken = TypeToken { size: 13.0, line: 16.0, semibold: false };
/// The corners of what is laid out in tiles: two round, two sharp.
const LEAF: [f32; 4] = [16.0, 4.0, 16.0, 4.0];
/// Why there is no colour to choose yet.
const NO_CUT: &str = "Choisis d'abord une coiffure";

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
    m.zones.push((panel, Hit::Panel));
    if m.screen == Screen::Start {
        crate::start_paint::map(p, m, Rect::new(panel.right(), 0.0, w - panel.right(), h));
    } else {
        beside(p, m, panel, w, h);
    }
    p.rect(Rect::new(panel.right() - 2.0, 0.0, 2.0, h), vd::ACCENT, 0.0);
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
    let tiles = rows.contains(&Row::Slots);
    let chips = if tiles { chips(p, m, panel.w - 2.0 * PAD) } else { Vec::new() };
    let height = |(i, r): (usize, &Row)| match r {
        Row::Slots => chips.last().map_or(0.0, |c| c.1.bottom()),
        Row::Colour(_) if tiles => SHADES_H,
        r => row_height(*r, i == m.focus),
    };
    let heights: Vec<f32> = rows.iter().enumerate().map(height).collect();
    // The line chosen is always whole in view.
    let above: f32 = heights[..m.focus.min(heights.len())].iter().map(|x| x + GAP).sum();
    let total: f32 = heights.iter().map(|x| x + GAP).sum();
    let tall = heights.get(m.focus).copied().unwrap_or(0.0);
    m.scroll = m.scroll.min(above).max(above + tall - area.h).clamp(0.0, (total - GAP - area.h).max(0.0));
    p.push_clip(area);
    let mut y = area.y - m.scroll;
    for (i, (row, rh)) in rows.iter().zip(&heights).enumerate() {
        // Under the tiles the button stays where it is, whatever comes and goes above it.
        if tiles && matches!(row, Row::Button(_)) {
            y = y.max(area.bottom() - rh);
        }
        let r = Rect::new(panel.x + PAD, y, panel.w - 2.0 * PAD, *rh);
        if r.bottom() > area.y && r.y < area.bottom() {
            match *row {
                Row::Tiles => switch(p, m, i, r),
                Row::Slots => slots(p, m, i, &chips, r),
                Row::Grid(slot) => grid(p, m, i, slot, r),
                Row::Colour(slot) if tiles => shades(p, m, i, slot, r),
                row => line(p, m, i, row, r),
            }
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
    let row = m.rows().get(m.focus).copied().filter(|_| m.screen == Screen::Edit);
    let slot = match row {
        Some(Row::Slot(s) | Row::Grid(s)) => Some(s),
        Some(Row::Slots) => m.slot(),
        _ => None,
    };
    let text = if seen.failed.is_some() && seen.ready {
        "Cette personne ne peut pas être affichée, choisis-en une autre"
    } else if seen.failed.is_some() {
        "Le personnage ne peut pas être affiché ici."
    } else if !seen.ready {
        "Préparation…"
    } else if seen.busy {
        "Habillage…"
    } else if slot.is_some_and(|s| m.refused(s)) {
        "Ne va pas sur ce personnage, choisis autre chose"
    } else if slot.is_some_and(is_tattoo) {
        "Un vêtement peut cacher le tatouage"
    } else if slot == Some(HAIR_COLOUR) && !m.off(HAIR_COLOUR) && !m.numbers {
        "Les cases donnent une idée : la vraie teinte est sur ton personnage"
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
        Screen::Start => ("Où commencer ?".into(), "Ensuite, tu reviendras là où tu t'es arrêté".into()),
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
        Row::Tiles => SWITCH_H,
        Row::Grid(_) => GRID_H,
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
    if let Row::Place(at) = row {
        return crate::start_paint::place(p, m, at, r, chosen);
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
        Row::Figure(f) => figure_name(f),
        Row::Slot(s) => slot_name(s),
        _ => "Couleur",
    };
    let (label_y, value_y) = if r.h < 70.0 { (r.y + 23.0, r.y + 46.0) } else { (r.y + 27.0, r.y + 53.0) };
    let right = r.right() - 12.0 - 2.0 * ARROW - 8.0;
    let refused = matches!(row, Row::Slot(s) if m.refused(s));
    if matches!(row, Row::Slot(s) if m.off(s)) {
        p.text(label, x, label_y, ty::HINT, vd::TEXT_TERTIARY, false);
        p.text(NO_CUT, x, value_y, ty::BODY, vd::TEXT_TERTIARY, false);
        return;
    }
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
        arrow(p, m, Rect::new(ax, cy - ARROW * 0.5, ARROW, ARROW), side, chosen, hit);
    }
}

/// An arrow to click, to the left (`side` 1) or the right (-1).
fn arrow(p: &mut Painter, m: &mut Menu, r: Rect, side: f32, strong: bool, hit: Hit) {
    let over = m.hover == Some(hit);
    p.rect(r, if strong || over { vd::ACCENT } else { vd::SURFACE_3 }, vd::RADIUS_S);
    let (cx, cy, s) = (r.x + r.w * 0.5, r.y + r.h * 0.5, side * r.w / ARROW);
    let tall = 7.0 * r.w / ARROW;
    p.segment([cx + 4.0 * s, cy - tall], [cx - 4.0 * s, cy], 2.5, vd::TEXT);
    p.segment([cx - 4.0 * s, cy], [cx + 4.0 * s, cy + tall], 2.5, vd::TEXT);
    m.zones.push((r, hit));
}

/// "Vue par cases", with a slide switch.
fn switch(p: &mut Painter, m: &mut Menu, i: usize, r: Rect) {
    m.zones.push((r, Hit::Row(i)));
    let (on, chosen) = (!m.numbers, i == m.focus);
    if chosen {
        p.rect(r, vd::SURFACE_3, r.h * 0.5);
        p.border(r, vd::ACCENT, 1.5, r.h * 0.5, None);
    }
    let cy = r.y + r.h * 0.5;
    p.text("Vue par cases", r.x + 14.0, cy + 6.0, ty::BODY, vd::TEXT, false);
    let track = Rect::new(r.right() - 9.0 - 46.0, cy - 13.0, 46.0, 26.0);
    p.rect(track, if on { vd::ACCENT } else { vd::SURFACE_0 }, 13.0);
    if !on {
        p.border(track, vd::BORDER_CONTROL, 1.5, 13.0, None);
    }
    let knob = if on { track.right() - 23.0 } else { track.x + 3.0 };
    p.rect(Rect::new(knob, cy - 10.0, 20.0, 20.0), if on { vd::TEXT } else { vd::TEXT_DIM }, 10.0);
}

/// Where the slots of the tab are, from the top left of their line: as many lines as they need.
fn chips(p: &mut Painter, m: &Menu, w: f32) -> Vec<(u8, Rect)> {
    let mut at = [0.0, 0.0];
    let mut out = Vec::new();
    for slot in m.slots() {
        let tall = p.measure(slot_name(slot), ty::HINT, false) + 28.0;
        if at[0] > 0.0 && at[0] + tall > w {
            at = [0.0, at[1] + CHIP_H + 6.0];
        }
        out.push((slot, Rect::new(at[0], at[1], tall, CHIP_H)));
        at[0] += tall + 6.0;
    }
    out
}

fn slots(p: &mut Painter, m: &mut Menu, i: usize, chips: &[(u8, Rect)], r: Rect) {
    m.zones.push((r, Hit::Row(i)));
    for (n, &(slot, c)) in chips.iter().enumerate() {
        let c = Rect::new(r.x + c.x, r.y + c.y, c.w, c.h);
        let on = m.slot() == Some(slot);
        let over = m.hover == Some(Hit::Chip(n));
        let fill = match (on, over) {
            (true, _) => vd::ACCENT,
            (_, true) => vd::SURFACE_3,
            _ => vd::SURFACE_2.with_alpha(190),
        };
        p.rect(c, fill, CHIP_H * 0.5);
        if on && i == m.focus {
            p.border(c.inset(-3.0, -3.0), vd::TEXT, 1.5, CHIP_H * 0.5 + 3.0, None);
        }
        let ink = if on { vd::TEXT } else if m.off(slot) { vd::TEXT_FAINT } else { vd::TEXT_DIM };
        p.text_center(slot_name(slot), c.x + c.w * 0.5, c.y + 22.0, ty::HINT, ink);
        // Something was chosen there.
        if !on && m.is_chosen(slot) {
            p.rect(Rect::new(c.right() - 11.0, c.y + 2.0, 8.0, 8.0), vd::ACCENT, 4.0);
        }
        m.zones.push((c, Hit::Chip(n)));
    }
}

/// A page of a slot's tiles: only those in view are looked up and drawn.
fn grid(p: &mut Painter, m: &mut Menu, i: usize, slot: u8, r: Rect) {
    m.zones.push((r, Hit::Row(i)));
    if m.off(slot) {
        let r = Rect::new(r.x, r.y + 8.0, r.w, 168.0);
        leaf(p, r, vd::SURFACE_2.with_alpha(190), (i == m.focus).then_some((vd::ACCENT, 1.5)));
        pictos::draw(p, pictos::of(HAIR, ""), [r.x + r.w * 0.5, r.y + 66.0], 2.6, 0.45);
        p.text_center(NO_CUT, r.x + r.w * 0.5, r.y + 136.0, ty::BODY, vd::TEXT_DIM);
        return;
    }
    let (of, chosen) = (m.tiles(slot), m.chosen_tile(slot));
    let (page, pages) = (m.tile / PAGE, of.div_ceil(PAGE));
    let base = r.y + 22.0;
    let mut right = r.right();
    if pages > 1 {
        const SIDE: f32 = 28.0;
        let y = r.y + 2.0;
        arrow(p, m, Rect::new(right - SIDE, y, SIDE, SIDE), -1.0, false, Hit::Page(true));
        let text = format!("page {} / {pages}", page + 1);
        // As wide on every page: the arrow stays under the pointer.
        let most = p.measure(&format!("page {pages} / {pages}"), ty::HINT, true).max(96.0);
        p.text_center(&text, right - SIDE - 8.0 - most * 0.5, base, ty::HINT, vd::TEXT);
        right -= 2.0 * SIDE + 16.0 + most;
        arrow(p, m, Rect::new(right, y, SIDE, SIDE), 1.0, false, Hit::Page(false));
        right -= 12.0;
    }
    let x = r.x + p.text("Choix : ", r.x, base, ty::HINT, vd::TEXT_DIM, false);
    let ink = if m.refused(slot) { vd::STATUS_WARNING } else { vd::TEXT };
    let value = fit(p, &m.value(Row::Grid(slot)), right - x, ty::HINT);
    p.text(&value, x, base, ty::HINT, ink, false);

    let w = (r.w - (COLUMNS - 1) as f32 * GAP) / COLUMNS as f32;
    let first = page * PAGE;
    let bare = before(slot);
    let pieces: Vec<_> = wardrobe::pieces(slot, m.draft.look.man).skip(first.saturating_sub(bare)).take(PAGE).collect();
    for n in first..of.min(first + PAGE) {
        let (column, row) = ((n - first) % COLUMNS, (n - first) / COLUMNS);
        let t = Rect::new(r.x + (w + GAP) * column as f32, r.y + GRID_HEAD + (TILE_H + GAP) * row as f32, w, TILE_H);
        let piece = n.checked_sub(bare).map(|k| (k + 1, pieces[k - first.saturating_sub(bare)]));
        let state = State {
            chosen: n == chosen,
            focused: i == m.focus && n == m.tile,
            over: m.hover == Some(Hit::Tile(n)),
            wrong: piece.map_or(n == chosen && m.refused(slot), |(_, q)| m.is_wrong(slot, q.item)),
        };
        tile(p, t, slot, n, piece, state);
        m.zones.push((t, Hit::Tile(n)));
    }
}

struct State {
    chosen: bool,
    focused: bool,
    over: bool,
    /// Tried, and it does not go on this person.
    wrong: bool,
}

/// `r` with two round corners, and an edge inside it.
fn leaf(p: &mut Painter, r: Rect, fill: Rgba, edge: Option<(Rgba, f32)>) {
    let w = edge.map_or(0.0, |e| e.1);
    if let Some((color, _)) = edge {
        p.rect_corners(r, color, LEAF);
        // What is seen through the fill is the panel and not the edge.
        p.rect_corners(r.inset(w, w), vd::SURFACE_1, LEAF.map(|c| c - w));
    }
    p.rect_corners(r.inset(w, w), fill, LEAF.map(|c| c - w));
}

/// A tile: how they came or nothing at all, or a piece with its number.
fn tile(p: &mut Painter, r: Rect, slot: u8, n: usize, piece: Option<(usize, &wardrobe::Piece)>, s: State) {
    let fill = match (s.chosen, s.over) {
        (true, _) => vd::ACCENT_DIM,
        (_, true) => vd::SURFACE_3,
        _ => vd::SURFACE_2,
    };
    let edge = match (s.focused, s.chosen) {
        (true, _) => Some((vd::TEXT, 2.5)),
        (_, true) => Some((vd::ACCENT, 2.0)),
        _ => None,
    };
    leaf(p, r, fill, edge);
    let strength = if s.wrong { 0.35 } else { 1.0 };
    let c = [r.x + r.w * 0.5, r.y + 43.0];
    let name = match piece {
        None if n > 0 => "Rien".to_string(),
        None if is_tattoo(slot) => "Aucun".to_string(),
        None => "D'origine".to_string(),
        Some((_, q)) => short(slot, q.name),
    };
    match piece {
        Some((_, q)) if slot == HAIR_COLOUR => lock(p, c, pictos::hair(q.name)),
        // Heads are narrow: drawn bigger, they are as large as the rest.
        Some((_, q)) => pictos::draw(p, pictos::of(slot, q.name), c, if matches!(slot, HAIR | BEARD) { 2.4 } else { 2.0 }, strength),
        None if n > 0 || is_tattoo(slot) => pictos::draw(p, pictos::nothing(), c, 2.0, strength),
        None => pictos::draw(p, pictos::origin(), c, 2.0, strength),
    }
    let soft = if s.chosen { vd::TEXT } else { vd::TEXT_TERTIARY };
    if let Some((number, q)) = piece {
        p.text(&number.to_string(), r.x + 11.0, r.y + 20.0, ty::CAPTION, soft, true);
        if let Some(tint) = pictos::tint(q.name).filter(|_| !is_tattoo(slot) && slot != HAIR_COLOUR) {
            // A ribbon of the cloth, with a sheen: flat, black would be a hole.
            let ribbon = Rect::new(r.right() - 18.0, r.y + 31.0, 7.0, 32.0);
            p.gradient(ribbon, [tint.mix_srgb(vd::TEXT, 0.35), tint, tint], 180.0, 3.5);
            p.border(ribbon, vd::TEXT_TERTIARY, 1.0, 3.5, None);
        }
    }
    if s.chosen {
        let b = Rect::new(r.right() - 25.0, r.y + 7.0, 18.0, 18.0);
        p.rect(b, vd::ACCENT, 9.0);
        p.check(b.x + 4.5, b.y + 4.0, 9.5, vd::TEXT);
    }
    let (words, ink) = match (s.wrong, s.chosen) {
        (true, _) => (vec!["Ne va pas".to_string()], vd::STATUS_WARNING),
        (_, true) => (two_lines(p, &name, r.w - 6.0), vd::TEXT),
        _ => (two_lines(p, &name, r.w - 6.0), vd::TEXT_DIM),
    };
    let mut y = r.y + if words.len() > 1 { 86.0 } else { 94.0 };
    for w in &words {
        p.text_center(w, c[0], y, TILE, ink);
        y += TILE.line;
    }
}

/// A lock of hair of a colour.
fn lock(p: &mut Painter, c: [f32; 2], [light, middle, dark]: [Rgba; 3]) {
    let r = Rect::new(c[0] - 28.0, c[1] - 21.0, 56.0, 42.0);
    p.rect(r.inset(-1.5, -1.5), vd::TEXT_TERTIARY, 16.5);
    p.gradient(r, [light, middle, dark], 135.0, 15.0);
    for (n, ink) in [dark, light, dark, light].into_iter().enumerate() {
        let x = r.x + 11.0 + 9.5 * n as f32;
        let wave = [[x + 4.0, r.y + 6.0], [x + 0.5, r.y + 13.0], [x + 0.5, r.y + 21.0], [x + 4.0, r.y + 29.0], [x + 4.5, r.y + 36.0]];
        for s in wave.windows(2) {
            p.segment(s[0], s[1], 2.0, ink);
        }
    }
}

/// A piece's name on its tile: without the number it ends with (the tile has its own) nor the word
/// every name of the slot starts with.
fn short(slot: u8, name: &str) -> String {
    if is_tattoo(slot) {
        return name.to_string();
    }
    let name = name.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end();
    let rest = ["Coiffure ", "Couleur "].iter().find_map(|w| name.strip_prefix(w)).unwrap_or(name);
    let mut chars = rest.chars();
    chars.next().map_or(String::new(), |c| c.to_uppercase().chain(chars).collect())
}

/// `s` on one line or two of `w`, the second cut if it must be.
fn two_lines(p: &mut Painter, s: &str, w: f32) -> Vec<String> {
    let mut first = String::new();
    let mut words = s.split(' ');
    let mut rest = Vec::new();
    for word in words.by_ref() {
        let longer = if first.is_empty() { word.to_string() } else { format!("{first} {word}") };
        if !first.is_empty() && p.measure(&longer, TILE, false) > w {
            rest.push(word);
            break;
        }
        first = longer;
    }
    rest.extend(words);
    let mut out = vec![fit(p, &first, w, TILE)];
    if !rest.is_empty() {
        out.push(fit(p, &rest.join(" "), w, TILE));
    }
    out
}

/// The colours of the piece chosen, by their number: as many as fit around the one it has.
fn shades(p: &mut Painter, m: &mut Menu, i: usize, slot: u8, r: Rect) {
    m.zones.push((r, Hit::Row(i)));
    let Some((at, of)) = m.position(Row::Colour(slot)) else { return };
    let at = at - 1;
    let cy = r.y + r.h * 0.5;
    let focused = i == m.focus;
    let mut x = r.x + p.text("Couleur", r.x, cy + 6.0, ty::BODY, if focused { vd::TEXT } else { vd::TEXT_DIM }, false) + 16.0;
    const SIDE: f32 = 32.0;
    let each = SHADE_W + 6.0;
    let mut room = r.right() - x;
    let all = of as f32 * each - 6.0 <= room;
    if !all {
        arrow(p, m, Rect::new(x, cy - SIDE * 0.5, SIDE, SIDE), 1.0, false, Hit::Before(i));
        arrow(p, m, Rect::new(r.right() - SIDE, cy - SIDE * 0.5, SIDE, SIDE), -1.0, false, Hit::After(i));
        x += SIDE + 8.0;
        room -= 2.0 * (SIDE + 8.0);
    }
    let shown = (((room + 6.0) / each) as usize).clamp(1, of);
    let first = at.saturating_sub(shown / 2).min(of - shown);
    for n in first..first + shown {
        let c = Rect::new(x + each * (n - first) as f32, cy - 16.0, SHADE_W, 32.0);
        let on = n == at;
        let over = m.hover == Some(Hit::Shade(n));
        if on && focused {
            p.border(c.inset(-3.0, -3.0), vd::TEXT, 1.5, 19.0, None);
        }
        p.rect(c, if on { vd::ACCENT } else if over { vd::SURFACE_3 } else { vd::SURFACE_2 }, 16.0);
        p.text_center(&(n + 1).to_string(), c.x + c.w * 0.5, cy + 5.0, ty::HINT, if on { vd::TEXT } else { vd::TEXT_DIM });
        m.zones.push((c, Hit::Shade(n)));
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
        Screen::Start | Screen::Sex => &[("Flèches", "Choisir"), ("Entrée", "Valider"), ("Échap", "Retour")],
        Screen::Person => &[("Flèches", "Changer"), ("Entrée", "Valider"), ("Échap", "Retour")],
        Screen::Edit if m.rows().contains(&Row::Slots) => {
            &[("Entrée", "Mettre"), ("Tab", "Onglet"), ("Molette", "Zoom"), ("Échap", "Retour")]
        }
        Screen::Edit => &[("Flèches", "Changer"), ("Tab", "Onglet"), ("Molette", "Zoom"), ("Échap", "Retour")],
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
    use larp_ui::primitives::{FramePacket, MAX_QUADS, OutputSpec, SLOT_MIDDLE};
    use larp_ui::text::TextSystem;
    use seventh_proto::look::HAT;
    use seventh_proto::roster::{Entry, Roster};
    use seventh_proto::{Look, wardrobe};
    use std::sync::Arc;

    /// The server's places, and one character that never played.
    fn places(fresh: i64) -> Arc<seventh_proto::starts::Starts> {
        use seventh_proto::starts::{Start, Starts};
        let place = |(name, about, x, y): (&str, &str, f32, f32)| Start { name: name.into(), about: about.into(), pos: [x, y, 3.0, 0.0] };
        let all = [
            ("La plage", "Le sable, la mer et les hôtels", 1628.7, 126.9),
            ("Le centre-ville", "Au cœur de la ville, près de tout", -1147.3, -916.1),
            ("Les îles du sud", "Les pieds dans l'eau, loin de la ville", -2283.9, -5936.5),
            ("Le chantier naval", "Tout au sud-ouest, entre les bateaux", -6390.3, -6393.3),
            ("Le parc de caravanes", "Au bord des marais, à l'ouest de la ville", -4044.0, -3124.0),
            ("Le campement", "Dans la nature, au nord-ouest", -6332.0, 4556.0),
            ("La marina du nord", "Au bout de la carte, au calme", -1166.0, 7614.0),
        ];
        Arc::new(Starts { fresh: vec![fresh], places: all.map(place).to_vec() })
    }

    #[test]
    fn the_map_fits_and_each_place_can_be_clicked_where_it_is() {
        let mut text = TextSystem::new();
        let characters = vec![Entry { id: 3, name: "Nora".into(), look: Look::plain(wardrobe::LUCIA), money: 0, xp: 0, manner: Default::default() }];
        let relief = crate::relief::tests::whole().drawing;
        let known = Known { roster: Some(Arc::new(Roster { max: 5, last: 3, characters })), starts: places(3), relief, ..Known::default() };
        for size in [(1280, 720), (1920, 1080), (3440, 1440), (3840, 2160), (1024, 768)] {
            let mut m = Menu::new(1);
            m.feed(Feed::Choosing(known.clone()));
            for (now, keys) in [(8, vec![]), (16, vec![vk::ENTER]), (24, vec![])] {
                m.input(Input { keys: &keys, ..Input::default() }, now);
            }
            assert_eq!(m.screen, Screen::Start);
            let mut packet = FramePacket::with_capacity();
            packet.reset(OutputSpec::new(size.0, size.1, 1), 1);
            let mut p = Painter::new(&mut packet, &mut text);
            p.begin_slot(SLOT_MIDDLE);
            p.set_screen_origin();
            paint(&mut p, &mut m);
            packet.finish();
            assert!(packet.quads().len() < MAX_QUADS, "{size:?}: {}", packet.quads().len());
            for i in 0..7 {
                let r = m.zones.iter().rev().find(|z| z.1 == Hit::Pin(i)).unwrap().0;
                assert!(r.x > PANEL_W && r.right() < m.size.0 && r.y > 0.0 && r.bottom() < m.size.1, "{size:?} {i}");
                let at = (r.x + r.w * 0.5, r.y + r.h * 0.5);
                let top = m.zones.iter().rev().find(|z| z.0.contains(at.0, at.1)).unwrap().1;
                assert_eq!(top, Hit::Pin(i), "{size:?}: not under another");
            }
        }
    }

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
        let mut draw = |m: &mut Menu, size: (u32, u32)| {
            let wish = m.feed(Feed::Choosing(known.clone()));
            let colours = wish.colours_of.map(|i| (i, (0..24).collect()));
            m.feed(Feed::Choosing(Known { colours, ..known.clone() }));
            let mut packet = FramePacket::with_capacity();
            packet.reset(OutputSpec::new(size.0, size.1, 1), 1);
            let mut p = Painter::new(&mut packet, &mut text);
            p.begin_slot(SLOT_MIDDLE);
            p.set_screen_origin();
            paint(&mut p, m);
            assert_eq!(p.error(), None);
            packet.finish();
            packet.validate(OutputSpec::new(size.0, size.1, 1)).unwrap();
            assert!(packet.quads().len() < MAX_QUADS / 4, "{} quads", packet.quads().len());
            assert!(!text.overflowed());
            for (r, hit) in &m.zones {
                let whole = *hit == Hit::Row(m.focus) || matches!(hit, Hit::Tile(_) | Hit::Chip(_) | Hit::Page(_) | Hit::Shade(_));
                let ok = r.x >= 0.0 && r.right() <= m.size.0 && (!whole || (r.y >= 0.0 && r.bottom() <= m.size.1 - FOOTER_H - NOTE_H + 0.5));
                assert!(ok, "{hit:?} at {r:?} of {:?}", m.size);
            }
            assert!(m.zones.iter().any(|z| z.1 == Hit::Row(m.focus)), "{:?}", m.screen);
        };
        let now = std::cell::Cell::new(0);
        let input = |m: &mut Menu, i: Input| {
            now.set(now.get() + 8);
            m.input(i, now.get());
        };
        let tap = |m: &mut Menu, key: u8| {
            for keys in [&[key][..], &[]] {
                input(m, Input { keys, ..Input::default() });
            }
        };
        // Pressed where it is painted; what is not there is not.
        let click = |m: &mut Menu, hit: Hit| {
            let Some(r) = m.zones.iter().find(|z| z.1 == hit).map(|z| z.0) else { return };
            let (x, y) = ((r.x + 5.0) / m.size.0, (r.y + 5.0) / m.size.1);
            for left in [false, true, false] {
                input(m, Input { pointer: Some(Pointer { x, y, left }), ..Input::default() });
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
            for numbers in [false, true] {
                m.numbers = numbers;
                for _ in 0..TABS.len() {
                    for _ in 0..m.rows().len() {
                        draw(&mut m, size);
                        tap(&mut m, vk::DOWN);
                    }
                    tap(&mut m, vk::TAB);
                }
            }
            // The tiles of every slot, the first page and the last one, with a piece and its colours.
            m.numbers = false;
            for _ in 0..TABS.len() {
                for slot in 0..m.slots().len() {
                    for page in [None, Some(Hit::Page(false)), Some(Hit::Tile(5)), Some(Hit::Tile(5))] {
                        click(&mut m, page.unwrap_or(Hit::Chip(slot)));
                        draw(&mut m, size);
                        let shown = m.zones.iter().filter(|z| matches!(z.1, Hit::Tile(_))).count();
                        assert!((1..=PAGE).contains(&shown) || m.off(HAIR_COLOUR), "{shown}");
                    }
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
        click(&mut m, Hit::Button(i, 1));
        assert_eq!(m.screen, Screen::Edit);
    }

    /// `LARP_MENU_SHOTS=<dir>`: the screens as pictures, to look at them without the game.
    #[test]
    fn the_screens_as_pictures() {
        use crate::stage::Seen;
        use larp_ui::raster::{Image, render};
        let Some(dir) = std::env::var_os("LARP_MENU_SHOTS").map(std::path::PathBuf::from) else { return };
        let mut text = TextSystem::new();
        let character = |id, name: &str, model| Entry { id, name: name.into(), look: Look::plain(model), money: 0, xp: 0, manner: Default::default() };
        let characters = vec![character(1, "Ana", wardrobe::LUCIA), character(2, "Marco Diaz", wardrobe::JASON), character(3, "Nora", wardrobe::LUCIA)];
        let (starts, relief) = (places(3), crate::relief::tests::whole().drawing);
        let mut now = 0;
        for (w, h) in [(1920, 1080), (1280, 720)] {
            let scene = Image { width: w, height: h, rgba: [120, 150, 170, 255].repeat((w * h) as usize) };
            let mut m = Menu::new(5);
            // The keys pressed one after the other, then what is clicked where it was painted.
            let mut shot = |m: &mut Menu, name: &str, keys: &[u8], clicks: &[Hit], refused: u32| {
                let ready = name != "0-wait";
                let mut input = |m: &mut Menu, i: Input| {
                    now += 8;
                    m.input(i, now);
                };
                for k in keys {
                    input(m, Input { keys: &[*k], ..Input::default() });
                    input(m, Input::default());
                }
                for n in 0..=clicks.len() {
                    let on = m.draft.look;
                    let seen = Seen { ready, model: on.model, look: 3, on, refused, ..Seen::default() };
                    let roster = Some(Arc::new(Roster { max: 5, last: 2, characters: characters.clone() }));
                    let (starts, relief) = (starts.clone(), relief.clone());
                    let wish = m.feed(Feed::Choosing(Known { roster: roster.clone(), starts: starts.clone(), relief: relief.clone(), seen: seen.clone(), ..Known::default() }));
                    let colours = wish.colours_of.map(|i| (i, (0..14).collect()));
                    m.feed(Feed::Choosing(Known { roster, starts, relief, seen, colours, ..Known::default() }));
                    let mut packet = FramePacket::with_capacity();
                    packet.reset(OutputSpec::new(w, h, 1), 1);
                    let mut p = Painter::new(&mut packet, &mut text);
                    p.begin_slot(SLOT_MIDDLE);
                    p.set_screen_origin();
                    paint(&mut p, m);
                    if let Some(hit) = clicks.get(n) {
                        let r = m.zones.iter().find(|z| z.1 == *hit).unwrap_or_else(|| panic!("{name}: {hit:?}")).0;
                        for left in [false, true, false] {
                            let pointer = Some(Pointer { x: (r.x + 9.0) / m.size.0, y: (r.y + 9.0) / m.size.1, left });
                            input(m, Input { pointer, ..Input::default() });
                        }
                        continue;
                    }
                    packet.finish();
                    let img = render(&packet, &scene, text.atlas().pixels(), larp_ui::text::ATLAS_SIZE, larp_ui::shade::UiParams::default());
                    larp_ui::soft::write_png(&img, &dir.join(format!("{name}-{h}.png"))).unwrap();
                }
            };
            let next = Hit::Page(true);
            shot(&mut m, "0-wait", &[0], &[], 0);
            shot(&mut m, "1-list", &[], &[], 0);
            shot(&mut m, "1-start", &[vk::DOWN, vk::ENTER, vk::DOWN], &[], 0);
            shot(&mut m, "1-start-back", &[vk::ESCAPE, vk::UP], &[], 0);
            shot(&mut m, "2-sex", &[vk::DOWN, vk::DOWN, vk::ENTER, vk::DOWN], &[], 0);
            shot(&mut m, "2-person", &[vk::ENTER, vk::RIGHT, vk::RIGHT, vk::RIGHT], &[], 0);
            shot(&mut m, "3-hair-colour-off", &[vk::UP, vk::ENTER], &[Hit::Chip(1)], 0);
            shot(&mut m, "3-hair", &[], &[Hit::Chip(0), Hit::Tile(9)], 0);
            shot(&mut m, "3-hair-pages", &[], &[next, next, next, next], 0);
            shot(&mut m, "3-hair-colour", &[], &[Hit::Chip(1), Hit::Tile(6)], 0);
            shot(&mut m, "3-hair-colour-dyed", &[], &[Hit::Page(false), Hit::Page(false), Hit::Page(false)], 0);
            shot(&mut m, "3-beard", &[], &[Hit::Chip(2), Hit::Tile(4), next, next, next], 0);
            shot(&mut m, "3-tattoos", &[vk::TAB], &[Hit::Tile(3)], 0);
            shot(&mut m, "3-body", &[vk::TAB, vk::RIGHT, vk::RIGHT, vk::DOWN, vk::LEFT, vk::LEFT, vk::LEFT], &[], 0);
            shot(&mut m, "3-parts", &[vk::DOWN, vk::DOWN, vk::ENTER, vk::DOWN, vk::DOWN, vk::RIGHT], &[], 0);
            shot(&mut m, "3-clothes", &[vk::TAB], &[Hit::Tile(6)], 0);
            shot(&mut m, "3-clothes-colours", &[vk::UP, vk::UP, vk::RIGHT, vk::RIGHT], &[], 0);
            for (i, name) in ["top", "shirt", "jacket", "dress", "bottom", "underwear", "shoes"].iter().enumerate() {
                shot(&mut m, &format!("3-clothes-{name}"), &[], &[Hit::Chip(i), next, next].as_slice()[..if *name == "dress" { 1 } else { 3 }], 0);
            }
            shot(&mut m, "4-hat", &[vk::TAB], &[Hit::Tile(6), next], 0);
            for (i, name) in ["glasses", "mask", "gloves", "watch", "bag"].iter().enumerate() {
                shot(&mut m, &format!("4-{name}"), &[], &[Hit::Chip(i + 1), next, next], 0);
            }
            shot(&mut m, "4-refused", &[vk::UP], &[Hit::Chip(0), Hit::Tile(5)], 1 << HAT);
            shot(&mut m, "4-numbers", &[], &[Hit::Row(0)], 1 << HAT);
            shot(&mut m, "3-hair-numbers", &[vk::TAB, vk::DOWN], &[], 0);
            m.draft.look.wear(HAIR, None);
            shot(&mut m, "3-hair-numbers-off", &[], &[], 0);
            shot(&mut m, "5-name", &[vk::UP, vk::UP, vk::UP, vk::ENTER], &[], 0);
            m.screen = Screen::Delete;
            shot(&mut m, "6-delete", &[], &[], 0);
        }
    }
}
