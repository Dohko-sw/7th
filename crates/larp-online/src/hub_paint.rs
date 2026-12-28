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
        Row::Open(Page::Group) | Row::Write(crate::hub::Field::Create) => Mark::People,
        Row::Open(Page::Invites | Page::Reply(_)) => Mark::Letter,
        Row::Open(Page::Activities) | Row::Soon(_) => Mark::Flag,
        Row::Open(Page::Invite) | Row::Near(_) => Mark::Person,
        Row::Open(Page::Leave | Page::Homes) | Row::Leave | Row::Exclude(_) => Mark::Door,
        Row::Write(_) | Row::Homes(crate::homes::Wish::Shells) => Mark::Pen,
        Row::Promote(_) | Row::Homes(crate::homes::Wish::Admins) => Mark::Star,
        Row::Answer(_, true) => Mark::Yes,
        Row::Answer(_, false) | Row::Back => Mark::No,
        _ => return None,
    })
}

/// Who it is, before a globe that goes out of the picture, and how far to the next level; the panel
/// goes `over` further than `r` on its right.
fn head(p: &mut Painter, h: &Hub, r: Rect, over: f32) {
    let (name, xp) = h.known.me.as_ref().map_or((String::new(), 0), |m| (m.name.clone(), m.xp));
    let level = level_of(xp);
    p.gradient(r, [0x14284F, 0x1B2440, 0x20202C].map(|c| Rgba::hex(c).with_alpha(235)), 90.0, 0.0);
    p.push_clip(Rect::new(r.x, r.y, r.w + over, r.h));
    crate::rank::mesh(p, [r.right() - 66.0, r.y + 84.0], 88.0, BLUE.with_alpha(38));
    p.pop_clip();
    crate::rank::emblem(p, [r.x + LEFT + 27.0, r.y + 48.0], 21.0, level);
    let (x, right) = (r.x + LEFT + 76.0, r.right() - LEFT);
    let name = fit(p, &name, right - x, look::NAME);
    p.text(&name, x, r.y + 37.0, look::NAME, PAPER, false);
    p.text(crate::rank::tier_of(level).name, x, r.y + 60.0, look::SMALL, BLUE, false);
    p.text_right(&crate::rank::progress(xp), right, r.y + 60.0, look::SMALL, SOFT, false);
    let part = if level == TOP { 1.0 } else { (xp - xp_for(level)) as f32 / (xp_for(level + 1) - xp_for(level)) as f32 };
    look::bar(p, Rect::new(x, r.y + 71.0, right - x, 10.0), part, part, crate::rank::MARKS);
}

pub(crate) fn paint(p: &mut Painter, h: &mut Hub, now: u64) {
    p.set_opacity((now.saturating_sub(h.opened_at) as f32 / COMES_MS).clamp(0.35, 1.0));
    let y = look::top(p);
    let rows = h.rows();
    // The first page is the player's: their name is its title.
    let title_h = if h.page == Page::Root { 8.0 } else { look::TITLE_H };
    let room = look::above_map(p) - y - HEAD_H - title_h - ABOUT_H - HINTS_H;
    let most = ((room / ROW_H) as usize).max(3);
    let shown = rows.len().min(most);
    let tall = HEAD_H + title_h + ROW_H * shown as f32 + ABOUT_H;
    look::panel(p, Rect::new(0.0, y, PANEL_W, tall));
    SEEN.call_once(|| tracing::info!("online: the panel is drawn, {:.0}x{:.0} units at {:.2}, {most} lines at most", p.full_w(), p.full_h(), p.s));
    head(p, h, Rect::new(0.0, y, PANEL_W, HEAD_H), (tall - HEAD_H) * look::LEAN);

    let mut top = y + HEAD_H + title_h;
    if h.page != Page::Root {
        let of = if shown < rows.len() { format!("{} / {}", h.focus + 1, rows.len()) } else { String::new() };
        top = look::title(p, Rect::new(0.0, y + HEAD_H, PANEL_W, title_h), &h.title(), &of);
    }

    // The lines: the one chosen is always in view, with one more on each side of it.
    let first = h.scroll as usize;
    let first = first.min(h.focus.saturating_sub(1)).max((h.focus + 2).saturating_sub(shown)).min(rows.len() - shown);
    h.scroll = first as f32;
    let marked = rows.iter().any(|r| mark_of(*r).is_some() || matches!(r, Row::Member(_)));
    for (i, &row) in rows.iter().enumerate().skip(first).take(shown) {
        let r = Rect::new(0.0, top + ROW_H * (i - first) as f32, PANEL_W, ROW_H);
        line(p, h, row, i == h.focus, marked, r);
    }
    look::position(p, PANEL_W, top, ROW_H * shown as f32, first, shown, rows.len());

    // What it is about, or how the last thing went.
    let y = top + ROW_H * shown as f32;
    let (ink, text) = match h.note(now) {
        Some(n) => (look::told(n.good), n.text.clone()),
        None if h.busy() => (SOFT, "Un instant…".into()),
        None => (SOFT, rows.get(h.focus).map_or(String::new(), |r| h.about(*r))),
    };
    p.wrap(&text, LEFT, y + 28.0, PANEL_W - 2.0 * LEFT, look::TEXT, ink);

    let close = larp_settings_core::controls::key_label_fr(h.key).into_owned();
    let keys: &[(&str, &str)] = if h.typing.is_some() {
        &[("Entrée", "Valider"), ("Échap", "Annuler")]
    } else if h.page == Page::Root {
        &[("Entrée", "Choisir"), (&close, "Fermer")]
    } else {
        &[("Entrée", "Choisir"), ("Retour", "Revenir"), (&close, "Fermer")]
    };
    look::hints(p, LEFT, y + ABOUT_H + 24.0, keys);
    p.set_opacity(1.0);
}

fn line(p: &mut Painter, h: &Hub, row: Row, chosen: bool, marked: bool, r: Rect) {
    let ink = look::row(p, r, chosen);
    let quiet = matches!(row, Row::Nothing(_) | Row::Soon(_));
    let (ink, soft) = if chosen { (ink, ink) } else { (if quiet { SOFT } else { ink }, SOFT) };
    let cy = r.y + r.h * 0.5;
    let base = cy + look::ROW.size * 0.36;
    let (left, right) = h.text(row);
    if let Some(m) = mark_of(row) {
        look::mark(p, m, [LEFT + 14.0, cy], ink);
    } else if let Row::Member(id) = row
        && let Some(m) = h.known.member(id)
    {
        crate::rank::small(p, [LEFT + 14.0, cy], m.level);
    }
    let x = if marked { MARKED } else { LEFT };
    let mut end = r.right() - LEFT;
    if h.is_on(row) {
        p.check(end - 16.0, cy - 8.0, 16.0, if chosen { INK } else { BLUE });
        end -= 28.0;
    } else if matches!(row, Row::Open(_)) {
        look::opens(p, end, cy, if chosen { INK } else { SOFT });
        end -= 18.0;
    }
    let (words, value) = if chosen { (look::ROW_ON, look::VALUE_ON) } else { (look::ROW, look::VALUE) };
    let right = fit(p, &right, 190.0, value);
    let rw = p.measure(&right, value, false);
    p.text(&right, end - rw, base - 0.7, value, soft, false);
    // While it is typed, the end of a name is what must be seen.
    let room = end - rw - 14.0 - x;
    let mut left = left;
    if matches!((row, &h.typing), (Row::Write(f), Some((t, _))) if f == *t) {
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
        for page in [Page::Root, Page::Group, Page::Invite, Page::Invites, Page::Reply(12), Page::Leave, Page::Activities] {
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
        shot("8-moods", false, Page::Mood, 14, None, false);
        shot("8-invitation", false, Page::Reply(12), 0, None, true);
        crate::ui::tests::shots("8-notices", |p| {
            notices(p, &[("Bob t'invite dans le groupe « Nord »".into(), 9_000), ("Zoë est en ligne".into(), 9_000)], false, 0x74, 10_000);
        });
    }
}
