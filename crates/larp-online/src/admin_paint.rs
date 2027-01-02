//! Draws the administrators' panel ([`crate::admin`]) as the online menu is drawn
//! ([`crate::hub_paint`]), and the line that says how to fly.

use larp_ui::primitives::Rect;
use larp_ui::views::Painter;
use seventh_house::skies::Turn;

use crate::admin::{Deed, Page, Panel, Row};
use crate::film::Cut;
use crate::homes::Wish;
use crate::hub_paint::{End, Line, Sheet, Sign, sheet};
use crate::look::{self, BLUE, Mark, PAPER, SOFT};
use crate::powers::{Order, Shown};

fn mark_of(row: Row) -> Option<Mark> {
    Some(match row {
        Row::Open(Page::Go) => Mark::Walk,
        Row::Open(Page::Players) => Mark::People,
        Row::Open(Page::Me) | Row::Power(Order::God) => Mark::Shield,
        Row::Open(Page::Car) => Mark::Car,
        Row::Open(Page::Server) | Row::Write => Mark::Horn,
        Row::Open(Page::Homes) | Row::Homes(Wish::Shells) => Mark::House,
        Row::Open(Page::Kick(_)) | Row::Do(_, Deed::Kick) => Mark::Door,
        Row::Open(Page::BanFor(_) | Page::Bans) | Row::Do(_, Deed::Ban(_)) => Mark::Lock,
        Row::Power(Order::Fly) => Mark::Up,
        Row::Power(Order::Waypoint) | Row::Homes(Wish::Bases | Wish::Drops) | Row::Fence | Row::Help | Row::Dealer(_) => Mark::Pin,
        Row::Open(Page::Crimes) => Mark::Bag,
        Row::Open(Page::Deal) => Mark::People,
        Row::Homes(Wish::Things) => Mark::Tool,
        Row::Power(Order::Ghost) => Mark::Eye,
        Row::Power(Order::Heal) | Row::Do(_, Deed::Heal) => Mark::Cross,
        Row::Power(Order::Repair) => Mark::Tool,
        Row::Power(Order::Upright) => Mark::Turn,
        Row::Power(Order::Remove) | Row::Back | Row::Unhelp | Row::Dealers => Mark::No,
        Row::Do(_, Deed::GoTo) => Mark::Walk,
        Row::Do(_, Deed::Bring) => Mark::Here,
        Row::Do(_, Deed::Freeze) | Row::Sky(Turn { hold_hour: Some(_), .. } | Turn { hold_weather: Some(_), .. }) => Mark::Hold,
        Row::Homes(Wish::Admins) => Mark::Star,
        Row::Homes(Wish::Arenas) => Mark::Flag,
        Row::Homes(Wish::Cars) => Mark::Car,
        Row::Homes(Wish::Goods | Wish::Clothes | Wish::Census) => Mark::Eye,
        Row::Open(Page::Money) => Mark::Star,
        Row::Open(Page::Items) => Mark::Tool,
        Row::Open(Page::Kit) => Mark::Bag,
        Row::Open(Page::Cars) => Mark::Car,
        Row::Open(Page::Film) | Row::Film(Cut::Hide) => Mark::Eye,
        Row::Film(Cut::Point) => Mark::Pin,
        Row::Film(Cut::Undo) => Mark::No,
        Row::Film(Cut::Play) => Mark::Walk,
        Row::Open(Page::Lasts) => Mark::Hold,
        Row::Open(Page::Hours | Page::Skies | Page::Sky | Page::DayHours | Page::DaySkies) | Row::Sky(_) => Mark::Star,
        Row::Open(_) | Row::Film(_) | Row::Unban(_) | Row::Bank | Row::Gift(_) | Row::Kit(_) | Row::Item(_) | Row::Vehicle(_) | Row::Power(Order::Give(_) | Order::Spawn(_)) | Row::Nothing(_) => return None,
    })
}

pub(crate) fn paint(p: &mut Painter, a: &mut Panel, now: u64) {
    let rows = a.rows();
    let line = |row: Row| {
        let (left, right) = a.text(row);
        Line {
            sign: mark_of(row).map(Sign::Mark),
            left,
            right,
            end: match (a.switch(row), row) {
                (Some(on), _) => End::Switch(on),
                (None, Row::Open(_)) => End::Opens,
                _ => End::Nothing,
            },
            quiet: matches!(row, Row::Nothing(_)),
            typed: row == Row::Write && a.typing.is_some(),
        }
    };
    let (foot_ink, foot) = match a.note(now) {
        Some(n) => (look::told(n.good), n.text.clone()),
        None if a.busy() => (SOFT, "Tu arrives, le sol se charge…".into()),
        None => (SOFT, rows.get(a.focus).map_or(String::new(), |r| a.about(*r))),
    };
    let (name, xp) = a.known.me.as_ref().map_or((String::new(), 0), |m| (m.name.clone(), m.xp));
    let s = Sheet {
        name,
        xp,
        under: Some(("Administrateur".into(), String::new())),
        title: (a.page != Page::Root).then(|| a.title()),
        search: a.searched().map(String::from),
        lines: rows.iter().map(|r| line(*r)).collect(),
        focus: a.focus,
        scroll: a.scroll,
        foot,
        foot_ink,
        typing: a.typing.is_some(),
        key: a.key,
        opened_at: a.opened_at,
    };
    a.scroll = sheet(p, &s, now);
}

/// While one flies: how fast, and the keys, at the bottom of the picture.
pub(crate) fn flight(p: &mut Painter, shown: &Shown, key: u8) {
    if !shown.flying {
        return;
    }
    let menu = larp_settings_core::controls::key_label_fr(key).into_owned();
    let keys = [("Espace", "Monter"), ("Ctrl", "Descendre"), ("Maj", "Vite"), ("Alt", "Lent"), ("Molette", "Vitesse"), (&*menu, "Menu")];
    let speed = format!("{:.0} m/s", shown.speed);
    let title = "Vol libre";
    let tw = look::caps_width(p, title, look::SMALL);
    let sw = p.measure(&speed, look::VALUE_ON, false);
    let w = tw + 12.0 + sw + 30.0 + look::hints_width(p, &keys);
    let (mut x, cy) = ((p.full_w() - w) * 0.5, p.full_h() - 38.0);
    look::plate(p, Rect::new(x - 22.0, cy - 21.0, (w + 60.0) * 1.12, 42.0), BLUE);
    x += look::caps(p, title, x, cy + 5.0, look::SMALL, BLUE, false) + 12.0;
    x += p.text(&speed, x, cy + 6.0, look::VALUE_ON, PAPER, false) + 30.0;
    look::hints(p, x, cy, &keys);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::admin::{Banned, Term, tests::Rig};

    #[test]
    fn as_pictures() {
        let shot = |name: &str, page: Page, focus: usize, change: &dyn Fn(&mut Panel)| {
            crate::ui::tests::shots(&format!("f6-{name}"), |p| {
                let mut a = Rig::with_players().p;
                (a.page, a.focus, a.key) = (page, focus, 0x75);
                a.bans = Some(vec![
                    Banned { name: "Bob le Grand".into(), until: Some("2027-01-04 14:05".into()), why: "insultes".into() },
                    Banned { name: "Max".into(), until: None, why: String::new() },
                ]);
                change(&mut a);
                paint(p, &mut a, 10_000);
                flight(p, &a.known.shown, 0x75);
            });
        };
        let nothing = |_: &mut Panel| {};
        shot("root", Page::Root, 0, &nothing);
        shot("go", Page::Go, 0, &|a| (a.known.shown.flying, a.known.shown.speed) = (true, 12.0));
        shot("players", Page::Players, 1, &nothing);
        shot("player", Page::Player(4), 0, &nothing);
        shot("kick", Page::Kick(4), 0, &nothing);
        shot("banfor", Page::BanFor(4), 1, &nothing);
        shot("ban", Page::Ban(4, Term::Day), 1, &nothing);
        shot("me", Page::Me, 1, &|a| (a.known.shown.god, a.known.shown.ghost) = (true, true));
        shot("car", Page::Car, 2, &nothing);
        shot("money", Page::Money, 2, &nothing);
        shot("kit", Page::Kit, 3, &nothing);
        let typed = |page: Page, text: &'static str| {
            move |a: &mut Panel| {
                a.look_for(page, text);
                a.focus = 1.min(a.rows().len() - 1);
            }
        };
        shot("items", Page::Me, 0, &typed(Page::Items, ""));
        shot("items-typed", Page::Me, 0, &typed(Page::Items, "pist"));
        shot("cars", Page::Car, 0, &typed(Page::Cars, "sport"));
        shot("nothing", Page::Car, 0, &typed(Page::Cars, "zzz"));
        shot("server", Page::Server, 0, &|a| a.typing = Some("Rendez-vous à la plage dans dix minutes".into()));
        shot("bans", Page::Bans, 0, &nothing);
        shot("homes", Page::Homes, 1, &nothing);
        shot("deal", Page::Deal, 0, &nothing);
        let filming = |a: &mut Panel| {
            (a.known.shown.flying, a.known.shown.speed) = (true, 12.0);
            a.known.film = crate::film::Shown { points: 3, seconds: 8, hour: Some(19), weather: Some(6), hidden: false };
        };
        shot("film", Page::Film, 2, &filming);
        shot("film-hours", Page::Hours, 0, &filming);
        shot("film-skies", Page::Skies, 7, &filming);
    }
}
