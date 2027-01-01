//! Draws the panel ([`crate::hub`]) and what happens around the group, in the look of the game's
//! own pause menu ([`crate::look`]): it stays between the game's bars and its map, and nothing
//! slides, as there.

use larp_ui::primitives::Rect;
use larp_ui::theme::Rgba;
use larp_ui::views::Painter;
use seventh_proto::level::{TOP, level_of, xp_for};

use crate::hub::{Hub, Page, Row};
use crate::look::{self, BLUE, INK, LEFT, Mark, PANEL_W, PAPER, ROW_H, SOFT};
use crate::menu_paint::fit;

const SEARCH_H: f32 = 52.0;
const HEAD_H: f32 = 100.0;
const ABOUT_H: f32 = 66.0;
const HINTS_H: f32 = 44.0;
/// Where the words are when the lines have a mark before them.
const MARKED: f32 = 74.0;
/// As the game's own menus come.
const COMES_MS: f32 = 100.0;

static SEEN: std::sync::Once = std::sync::Once::new();

/// The mark of a line, as the game's pause menu has one before each.
fn mark_of(row: Row) -> Option<Mark> {
    Some(match row {
        Row::Open(Page::Walk) => Mark::Walk,
        Row::Open(Page::Mood) => Mark::Face,
        Row::Open(Page::Clothes) => Mark::Shirt,
        Row::Open(Page::Sack) => Mark::Bag,
        Row::Open(Page::Group) | Row::Write(crate::hub::Field::Create) => Mark::People,
        Row::Open(Page::Invites | Page::Reply(_)) => Mark::Letter,
        Row::Open(Page::Activities) | Row::Heist | Row::Soon(_) => Mark::Flag,
        Row::Haul => Mark::Car,
        Row::Open(Page::Invite) | Row::Near(_) => Mark::Person,
        Row::Open(Page::Leave) | Row::Leave | Row::Exclude(_) => Mark::Door,
        Row::Write(_) => Mark::Pen,
        Row::Promote(_) => Mark::Star,
        Row::Answer(_, true) => Mark::Yes,
        Row::Answer(_, false) | Row::Back => Mark::No,
        _ => return None,
    })
}

/// What stands before the words of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sign {
    Mark(Mark),
    /// A player's level.
    Level(u16),
}

/// What stands at the right end of a line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum End {
    #[default]
    Nothing,
    /// It opens a page.
    Opens,
    /// The one that is so now.
    Chosen,
    Switch(bool),
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Line {
    pub sign: Option<Sign>,
    pub left: String,
    pub right: String,
    pub end: End,
    pub quiet: bool,
    /// Being typed: the end of the words is what must be seen.
    pub typed: bool,
}

/// A panel on the left, as [`sheet`] draws it: the player's and the administrators'.
#[derive(Clone, Debug)]
pub(crate) struct Sheet {
    pub name: String,
    pub xp: u64,
    /// Under the name, left and right; `None`: the level.
    pub under: Option<(String, String)>,
    /// `None` on the first page: the name is its title.
    pub title: Option<String>,
    /// What is searched for, on a page one types on; empty: what to type.
    pub search: Option<String>,
    pub lines: Vec<Line>,
    pub focus: usize,
    pub scroll: f32,
    /// What the line chosen is about, or how the last thing went.
    pub foot: String,
    pub foot_ink: Rgba,
    pub typing: bool,
    pub key: u8,
    pub opened_at: u64,
}

/// Who it is, before a globe that goes out of the picture, and how far to the next level; the panel
/// goes `over` further than `r` on its right.
fn head(p: &mut Painter, s: &Sheet, r: Rect, over: f32) {
    let level = level_of(s.xp);
    p.gradient(r, [0x14284F, 0x1B2440, 0x20202C].map(|c| Rgba::hex(c).with_alpha(235)), 90.0, 0.0);
    p.push_clip(Rect::new(r.x, r.y, r.w + over, r.h));
    crate::rank::mesh(p, [r.right() - 66.0, r.y + 84.0], 88.0, BLUE.with_alpha(38));
    p.pop_clip();
    crate::rank::emblem(p, [r.x + LEFT + 27.0, r.y + 48.0], 21.0, level);
    let (x, right) = (r.x + LEFT + 76.0, r.right() - LEFT);
    let name = fit(p, &s.name, right - x, look::NAME);
    if let Some((left, end)) = &s.under {
        p.text(&name, x, r.y + 45.0, look::NAME, PAPER, false);
        p.text(left, x, r.y + 69.0, look::SMALL, BLUE, false);
        p.text_right(end, right, r.y + 69.0, look::SMALL, SOFT, false);
        return;
    }
    p.text(&name, x, r.y + 37.0, look::NAME, PAPER, false);
    p.text(crate::rank::tier_of(level).name, x, r.y + 60.0, look::SMALL, BLUE, false);
    p.text_right(&crate::rank::progress(s.xp), right, r.y + 60.0, look::SMALL, SOFT, false);
    let part = if level == TOP { 1.0 } else { (s.xp - xp_for(level)) as f32 / (xp_for(level + 1) - xp_for(level)) as f32 };
    look::bar(p, Rect::new(x, r.y + 71.0, right - x, 10.0), part, part, crate::rank::MARKS);
}

pub(crate) fn paint(p: &mut Painter, h: &mut Hub, now: u64) {
    let line = |row: Row| {
        let (left, right) = h.text(row);
        let level = |id| h.known.member(id).map(|m| Sign::Level(m.level));
        Line {
            sign: mark_of(row).map(Sign::Mark).or_else(|| if let Row::Member(id) = row { level(id) } else { None }),
            left,
            right,
            end: match row {
                _ if h.is_on(row) => End::Chosen,
                Row::Open(_) => End::Opens,
                Row::Piece(slot) => h.known.clothes.iter().find(|p| p.slot == slot && !p.stays).map_or(End::Nothing, |p| End::Switch(p.on)),
                _ => End::Nothing,
            },
            quiet: matches!(row, Row::Nothing(_) | Row::Soon(_)),
            typed: matches!((row, &h.typing), (Row::Write(f), Some((t, _))) if f == *t),
        }
    };
    let rows = h.rows();
    let (foot_ink, foot) = match h.note(now) {
        Some(n) => (look::told(n.good), n.text.clone()),
        None if h.busy() => (SOFT, "Un instant…".into()),
        None => (SOFT, rows.get(h.focus).map_or(String::new(), |r| h.about(*r))),
    };
    let (name, xp) = h.known.me.as_ref().map_or((String::new(), 0), |m| (m.name.clone(), m.xp));
    let s = Sheet {
        name,
        xp,
        under: None,
        title: (h.page != Page::Root).then(|| h.title()),
        search: None,
        lines: rows.iter().map(|r| line(*r)).collect(),
        focus: h.focus,
        scroll: h.scroll,
        foot,
        foot_ink,
        typing: h.typing.is_some(),
        key: h.key,
        opened_at: h.opened_at,
    };
    h.scroll = sheet(p, &s, now);
}

/// Draws a panel; returns the first line shown, for the next frame's `scroll`.
pub(crate) fn sheet(p: &mut Painter, s: &Sheet, now: u64) -> f32 {
    p.set_opacity((now.saturating_sub(s.opened_at) as f32 / COMES_MS).clamp(0.35, 1.0));
    let y = look::top(p);
    let n = s.lines.len();
    let title_h = if s.title.is_none() { 8.0 } else { look::TITLE_H };
    let search_h = if s.search.is_some() { SEARCH_H } else { 0.0 };
    let room = look::above_map(p) - y - HEAD_H - title_h - search_h - ABOUT_H - HINTS_H;
    let most = ((room / ROW_H) as usize).max(3);
    let shown = n.min(most);
    let tall = HEAD_H + title_h + search_h + ROW_H * shown as f32 + ABOUT_H;
    look::panel(p, Rect::new(0.0, y, PANEL_W, tall));
    SEEN.call_once(|| tracing::info!("online: the panel is drawn, {:.0}x{:.0} units at {:.2}, {most} lines at most", p.full_w(), p.full_h(), p.s));
    head(p, s, Rect::new(0.0, y, PANEL_W, HEAD_H), (tall - HEAD_H) * look::LEAN);

    let mut top = y + HEAD_H + title_h;
    if let Some(title) = &s.title {
        let of = if shown < n { format!("{} / {n}", s.focus + 1) } else { String::new() };
        top = look::title(p, Rect::new(0.0, y + HEAD_H, PANEL_W, title_h), title, &of);
    }

    if let Some(text) = &s.search {
        search(p, text, Rect::new(LEFT, top + 6.0, PANEL_W - 2.0 * LEFT, SEARCH_H - 16.0));
        top += search_h;
    }

    // The lines: the one chosen is always in view, with one more on each side of it.
    let first = s.scroll as usize;
    let first = first.min(s.focus.saturating_sub(1)).max((s.focus + 2).saturating_sub(shown)).min(n - shown);
    let marked = s.lines.iter().any(|l| l.sign.is_some());
    for (i, one) in s.lines.iter().enumerate().skip(first).take(shown) {
        let r = Rect::new(0.0, top + ROW_H * (i - first) as f32, PANEL_W, ROW_H);
        line(p, one, i == s.focus, marked, r);
    }
    look::position(p, PANEL_W, top, ROW_H * shown as f32, first, shown, n);

    let y = top + ROW_H * shown as f32;
    p.wrap(&s.foot, LEFT, y + 28.0, PANEL_W - 2.0 * LEFT, look::TEXT, s.foot_ink);

    let close = larp_settings_core::controls::key_label_fr(s.key).into_owned();
    let keys: &[(&str, &str)] = if s.search.is_some() {
        &[("Entrée", "Prendre"), ("Échap", "Revenir")]
    } else if s.typing {
        &[("Entrée", "Valider"), ("Échap", "Annuler")]
    } else if s.title.is_none() {
        &[("Entrée", "Choisir"), (&close, "Fermer")]
    } else {
        &[("Entrée", "Choisir"), ("Retour", "Revenir"), (&close, "Fermer")]
    };
    look::hints(p, LEFT, y + ABOUT_H + 24.0, keys);
    p.set_opacity(1.0);
    first as f32
}

/// Where one types what they look for.
fn search(p: &mut Painter, text: &str, r: Rect) {
    p.rect(r, INK.with_alpha(150), r.h * 0.5);
    p.border(r, BLUE, 1.5, r.h * 0.5, None);
    let c = [r.x + 22.0, r.y + r.h * 0.5 - 1.0];
    p.border(Rect::new(c[0] - 6.5, c[1] - 6.5, 13.0, 13.0), BLUE, 2.0, 6.5, None);
    p.segment([c[0] + 4.6, c[1] + 4.6], [c[0] + 9.0, c[1] + 9.0], 2.2, BLUE);
    let (x, base) = (r.x + 42.0, r.y + r.h * 0.5 + look::ROW.size * 0.36);
    if text.is_empty() {
        p.text("Tape un nom…", x, base, look::ROW, SOFT, false);
        return;
    }
    let mut text = format!("{text}_");
    while p.measure(&text, look::ROW, false) > r.right() - 18.0 - x && text.chars().count() > 1 {
        text.remove(0);
    }
    p.text(&text, x, base, look::ROW, PAPER, false);
}

fn line(p: &mut Painter, l: &Line, chosen: bool, marked: bool, r: Rect) {
    let ink = look::row(p, r, chosen);
    let (ink, soft) = if chosen { (ink, ink) } else { (if l.quiet { SOFT } else { ink }, SOFT) };
    let cy = r.y + r.h * 0.5;
    let base = cy + look::ROW.size * 0.36;
    match l.sign {
        Some(Sign::Mark(m)) => look::mark(p, m, [LEFT + 14.0, cy], ink),
        Some(Sign::Level(level)) => crate::rank::small(p, [LEFT + 14.0, cy], level),
        None => {}
    }
    let x = if marked { MARKED } else { LEFT };
    let mut end = r.right() - LEFT;
    match l.end {
        End::Chosen => {
            p.check(end - 16.0, cy - 8.0, 16.0, if chosen { INK } else { BLUE });
            end -= 28.0;
        }
        End::Opens => {
            look::opens(p, end, cy, if chosen { INK } else { SOFT });
            end -= 18.0;
        }
        End::Switch(on) => end -= look::switch(p, end, cy, on, chosen) + 12.0,
        End::Nothing => {}
    }
    let (words, value) = if chosen { (look::ROW_ON, look::VALUE_ON) } else { (look::ROW, look::VALUE) };
    let right = fit(p, &l.right, 190.0, value);
    let rw = p.measure(&right, value, false);
    p.text(&right, end - rw, base - 0.7, value, soft, false);
    let room = end - rw - 14.0 - x;
    let mut left = l.left.clone();
    if l.typed {
        while p.measure(&left, words, false) > room && left.chars().count() > 1 {
            left.remove(0);
        }
    }
    let left = fit(p, &left, room, words);
    p.text(&left, x, base, words, ink, false);
}

/// What happened around the group, under the game's bars or beside the panel; `key` answers.
pub(crate) fn notices(p: &mut Painter, notices: &[(String, u64)], open: bool, key: u8, now: u64) {
    let x = if open { look::BESIDE } else { LEFT };
    let mut y = look::top(p);
    for (text, at) in notices {
        let age = now.saturating_sub(*at) as f32;
        let left = NOTICE_MS as f32 - age;
        if left <= 0.0 {
            continue;
        }
        p.set_opacity((age / COMES_MS).min(left / 500.0).clamp(0.0, 1.0));
        let asks = text.contains("t'invite dans");
        let how = if asks {
            format!("{} puis « Mes invitations » pour répondre", larp_settings_core::controls::key_label_fr(key))
        } else {
            String::new()
        };
        let tw = p.measure(text, look::VALUE, false).max(p.measure(&how, look::SMALL, false));
        let tall = if asks { 66.0 } else { 42.0 };
        look::plate(p, Rect::new(x, y, (tw + 60.0) * 1.12, tall), BLUE);
        p.text(text, x + 22.0, y + 27.0, look::VALUE, PAPER, false);
        p.text(&how, x + 22.0, y + 50.0, look::SMALL, BLUE, false);
        y += tall + 8.0;
    }
    p.set_opacity(1.0);
}

pub(crate) const NOTICE_MS: u64 = 8_000;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::{Field, tests::known};

    fn hub(page: Page, focus: usize, known: crate::hub::Known) -> Hub {
        let mut h = Hub::default();
        (h.open, h.page, h.focus, h.known, h.key) = (true, page, focus, known, 0x74);
        h
    }

    /// Paints one frame and hands back what it left in the hub.
    fn painted(h: &mut Hub, (w, high): (u32, u32)) {
        use larp_ui::primitives::{FramePacket, OutputSpec, SLOT_MIDDLE};
        let mut text = larp_ui::text::TextSystem::new();
        let mut packet = FramePacket::with_capacity();
        packet.reset(OutputSpec::new(w, high, 1), 1);
        let mut p = Painter::new(&mut packet, &mut text);
        p.begin_slot(SLOT_MIDDLE);
        p.set_screen_origin();
        paint(&mut p, h, 10_000);
        assert!(p.error().is_none(), "{:?}", p.error());
        let (top, foot) = (look::top(&p) * p.s, look::above_map(&p) * p.s);
        packet.finish();
        assert!(packet.quads().len() < 1_500, "{}", packet.quads().len());
        // Clear of the game's bars and of its map.
        for q in packet.quads() {
            let b = q.raster_bounds();
            let c = packet.clips()[q.clip as usize];
            let (y0, y1) = ((b[1] as f32).max(c[1]), (b[3] as f32).min(c[3]));
            assert!(y0 >= top - 3.0 && y1 <= foot + 3.0, "{w}x{high}: {y0}..{y1} of {top}..{foot}");
        }
    }

    #[test]
    fn a_long_list_keeps_the_line_chosen_in_view_and_clear_of_the_games_map() {
        for size in [(1920, 1080), (2560, 1440), (3840, 2160), (3440, 1440), (1280, 720)] {
            let mut k = known(true, 4);
            k.walks = (1..70).collect();
            let mut h = hub(Page::Walk, 0, k);
            let mut firsts = Vec::new();
            for focus in (0..70).chain((0..70).rev()) {
                h.focus = focus;
                painted(&mut h, size);
                let first = h.scroll as usize;
                assert!(first <= focus && focus < first + 12, "{size:?}: {focus} from {first}");
                firsts.push(first);
            }
            assert!(firsts.windows(2).all(|w| w[0].abs_diff(w[1]) <= 1), "never a jump");
            assert!(firsts[69] > 50 && firsts[139] == 0);
        }
        let mut long = known(true, 4);
        long.party.group.as_mut().unwrap().name = "Les Grands Rôdeurs du Nord-Ouest".into();
        painted(&mut hub(Page::Group, 0, long), (1920, 1080));
        for page in [Page::Root, Page::Clothes, Page::Sack, Page::Group, Page::Invite, Page::Invites, Page::Reply(12), Page::Leave, Page::Activities] {
            painted(&mut hub(page, 0, known(true, 4)), (1920, 1080));
        }
    }

    #[test]
    fn as_pictures() {
        let shot = |name: &str, group: bool, page: Page, focus: usize, typing: Option<(Field, &str)>, told: bool| {
            crate::ui::tests::shots(name, |p| {
                let mut k = known(group, 4);
                // As long as the game's own list can be.
                k.walks.extend(1000..1060);
                let mut h = hub(page, focus, k);
                h.typing = typing.map(|(f, s)| (f, s.to_string()));
                if told {
                    notices(p, &[("Bob t'invite dans le groupe « Nord »".into(), 9_000), ("Zoë est en ligne".into(), 9_000)], true, 0x74, 10_000);
                }
                paint(p, &mut h, 10_000);
            });
        };
        shot("8-root", true, Page::Root, 0, None, false);
        shot("8-group", true, Page::Group, 3, None, false);
        shot("8-create", false, Page::Group, 0, Some((Field::Create, "Les Rôdeurs du Nord")), false);
        shot("8-long", false, Page::Walk, 31, None, false);
        crate::ui::tests::shots("8-long-name", |p| {
            let mut k = known(true, 4);
            k.party.group.as_mut().unwrap().name = "Les Grands Rôdeurs du Nord-Ouest".into();
            paint(p, &mut hub(Page::Group, 1, k), 10_000);
        });
        shot("8-clothes", false, Page::Clothes, 2, None, false);
        shot("8-sack", false, Page::Sack, 0, None, false);
        shot("8-moods", false, Page::Mood, 14, None, false);
        shot("8-invitation", false, Page::Reply(12), 0, None, true);
        crate::ui::tests::shots("8-notices", |p| {
            notices(p, &[("Bob t'invite dans le groupe « Nord »".into(), 9_000), ("Zoë est en ligne".into(), 9_000)], false, 0x74, 10_000);
        });
    }
}
