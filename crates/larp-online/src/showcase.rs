//! The hands on a shop's list that is shown with its things in three dimensions
//! ([`crate::display`]): the pointer, the keys, the wheel and the stick, all ours while it is open.
//! What is drawn, and where: [`crate::showcase_paint`].

use std::sync::atomic::{AtomicBool, Ordering};

use larp_ui::primitives::Rect;

use crate::atlas::Kind;
use crate::display::{MOST_TILT, Shows, Want, Worn};
use crate::menu::{Input, vk};
use crate::shops::{Desk, Give, Line, Pay, desk};
use seventh_proto::goods::Good;

/// Radians for the width of the picture, and for a millisecond of a key.
const DRAG_TURN: f32 = 6.0;
/// For its height, as it is tipped.
const DRAG_TILT: f32 = 3.0;
const TURN_PER_MS: f32 = 0.0025;
const ZOOM_NOTCH: f32 = 0.2;

/// The shops whose list is shown so.
pub(crate) fn has(kind: Kind) -> bool {
    use Kind::*;
    matches!(kind, Guns | Grocery | Fuel | Liquor | Food | Bar | Barber | Tattoo | Clothes | Fence | Deal)
}

/// What the pointer is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hit {
    Page(usize),
    Card(usize),
    /// Between the cards: the wheel goes through them.
    Cards,
    Buy,
    Pay(Pay),
    /// So many of a drug: one of [`Desk::amounts`].
    Many(usize),
    Back,
}

/// What a list shown so knows besides its lines.
#[derive(Clone, Debug, Default)]
pub struct Showcase {
    /// Where the player is served.
    pub(crate) at: [f32; 3],
    /// What they carry of the lines shown, and what they hold.
    pub(crate) owned: Vec<u32>,
    pub(crate) hand: Option<u32>,
    pub(crate) shows: Shows,
    turn: Option<f32>,
    tilt: f32,
    zoom: f32,
    pub(crate) zones: Vec<(Rect, Hit)>,
    /// What the zones are measured in.
    pub(crate) size: (f32, f32),
    pub(crate) hover: Option<Hit>,
    keys: Vec<u8>,
    /// The left button; `None`: not known yet, for it may have been down before.
    left: Option<bool>,
    drag: Option<(f32, f32)>,
    last: u64,
}

/// The list was open when the keys were last asked for: what is still held is not for the game.
static CLOSED: AtomicBool = AtomicBool::new(false);

pub(crate) fn closed() {
    CLOSED.store(true, Ordering::Relaxed);
}

pub(crate) fn just_closed() -> bool {
    CLOSED.swap(false, Ordering::Relaxed)
}

/// Nothing of ours goes on: no list is shown.
pub(crate) fn close() {
    *desk() = None;
    closed();
}

/// Such a list is open: pointer, keys and pad are its own.
pub fn is_open() -> bool {
    desk().as_ref().is_some_and(Desk::is_shown)
}

pub fn input(i: Input) {
    if let Some(d) = desk().as_mut().filter(|d| d.is_shown()) {
        d.hands(i, crate::now_ms());
    }
}

/// What a line sells, for its photo and for the middle of the screen.
pub(crate) fn good(line: &Line) -> Option<Good> {
    match line.give {
        Give::Weapon { item, .. } => Some(Good::Weapon(item)),
        Give::Rounds(_) => Good::article("Munitions"),
        Give::Heal(_) | Give::Ware(_) | Give::Drug(..) => Good::article(line.name),
        Give::Piece { item, .. } => Some(Good::Piece(item)),
        _ => None,
    }
}

/// What the world is to show for it.
pub(crate) fn want() -> Option<Want> {
    let desk = desk();
    let d = desk.as_ref().filter(|d| d.kind().is_some_and(has))?;
    let near = |by: isize| d.focus.checked_add_signed(by).and_then(|i| d.lines().get(i)).and_then(good);
    let line = d.paying.or(d.lines().get(d.focus).copied());
    let f = &d.fair;
    Some(Want {
        at: f.at,
        open: d.open,
        good: line.as_ref().and_then(good),
        worn: line.and_then(|l| match l.give {
            Give::Piece { slot, item } => Some(Worn { look: d.seen_in(slot, item), slot }),
            _ => None,
        }),
        next: [1, -1, 2].into_iter().filter_map(near).collect(),
        turn: f.turn,
        tilt: f.tilt,
        zoom: f.zoom,
    })
}

pub(crate) fn told(shows: Shows) {
    if let Some(d) = desk().as_mut() {
        d.fair.shows = shows;
    }
}

impl Showcase {
    /// Another thing, or another list: seen as it is shown first.
    pub(crate) fn afresh(&mut self) {
        (self.turn, self.tilt, self.zoom, self.drag) = (None, 0.0, 0.0, None);
    }

    pub(crate) fn reset(&mut self) {
        *self = Showcase { at: self.at, hand: self.hand, ..Showcase::default() };
    }
}

impl Desk {
    fn is_shown(&self) -> bool {
        self.open && self.kind().is_some_and(has)
    }

    /// Whether a line is a weapon the player carries, or something they wear.
    pub(crate) fn owns(&self, line: &Line) -> bool {
        self.worn(line) || matches!(line.give, Give::Weapon { item, .. } if self.fair.owned.contains(&item))
    }

    /// A tattoo they have: bought again, it comes off.
    pub(crate) fn takes_off(&self, line: &Line) -> bool {
        self.worn(line) && matches!(line.give, Give::Piece { slot: seventh_proto::look::TATTOO, .. })
    }

    pub(crate) fn hands(&mut self, i: Input, now: u64) {
        let was = (self.page, self.focus);
        let since = now.saturating_sub(std::mem::replace(&mut self.fair.last, now)).min(100) as f32;
        let left = i.pointer.is_some_and(|p| p.left);
        let known = self.fair.left.is_some();
        let clicked = self.fair.left.replace(left) == Some(false) && left;
        let size = self.fair.size;
        let hit = i.pointer.and_then(|p| {
            let (x, y) = (p.x * size.0, p.y * size.1);
            self.fair.zones.iter().rev().find(|z| z.0.contains(x, y)).map(|z| z.1)
        });
        self.fair.hover = hit;

        // The thing: dragged beside what can be pressed, or turned by a key or the stick.
        let f = &mut self.fair;
        let mut by = 0.0;
        match (i.pointer.filter(|p| p.left), f.drag) {
            (Some(p), Some((x, y))) => {
                by = (p.x - x) * DRAG_TURN;
                f.tilt = (f.tilt + (p.y - y) * DRAG_TILT).clamp(-MOST_TILT, MOST_TILT);
                f.drag = Some((p.x, p.y));
            }
            (Some(p), None) if clicked && hit.is_none() => f.drag = Some((p.x, p.y)),
            (None, _) => f.drag = None,
            _ => {}
        }
        let key = |vk: u8| i.keys.contains(&vk);
        by += (key(vk::D) as i32 - (key(vk::A) || key(vk::Q)) as i32) as f32 * TURN_PER_MS * since;
        by += if i.turn.abs() > 0.2 { i.turn * TURN_PER_MS * since } else { 0.0 };
        if by != 0.0 {
            f.turn = Some((f.turn.unwrap_or(f.shows.turn) + by).rem_euclid(std::f32::consts::TAU));
        }
        // Over the cards the wheel goes from one to the next.
        let on_cards = matches!(hit, Some(Hit::Card(_) | Hit::Cards));
        if i.wheel != 0 && !on_cards {
            f.zoom = (f.zoom - i.wheel as f32 * ZOOM_NOTCH).clamp(-1.0, 1.0);
        }

        // The keys go through the list as they do everywhere, but its things are side by side and
        // its pages one over the other.
        let keys: Vec<u8> = i.keys.iter().filter_map(|k| across(*k)).collect();
        let before = std::mem::replace(&mut self.fair.keys, keys.clone());
        if known {
            if i.wheel != 0 && on_cards && self.paying.is_none() {
                let last = self.lines().len().saturating_sub(1);
                self.focus = self.focus.saturating_add_signed(-(i.wheel as isize)).min(last);
            }
            for key in keys.iter().filter(|k| !before.contains(k)) {
                self.pressed(*key, now);
            }
            self.go_on(&keys, now);
            if let Some(hit) = hit.filter(|_| clicked && self.open) {
                self.click(hit, now);
            }
        }
        if was != (self.page, self.focus) {
            self.fair.afresh();
        }
    }

    fn pressed(&mut self, key: u8, now: u64) {
        let line = self.lines().get(self.focus).copied();
        if key == vk::ENTER && self.paying.is_none() && line.is_some_and(|l| self.owns(&l) && !self.takes_off(&l)) {
            let has = if line.is_some_and(|l| self.worn(&l)) { "Tu le portes déjà." } else { "Tu l'as déjà." };
            return self.say(has, false, now);
        }
        self.press_first(key, now);
    }

    fn click(&mut self, hit: Hit, now: u64) {
        match hit {
            Hit::Page(n) if n < self.pages.len() && self.paying.is_none() => self.turn_to(n),
            Hit::Card(n) if n < self.lines().len() && self.paying.is_none() => self.focus = n,
            Hit::Buy if self.paying.is_none() => self.pressed(vk::ENTER, now),
            Hit::Pay(pay) if self.paying.is_some() => {
                self.pay = pay;
                self.pressed(vk::ENTER, now);
            }
            Hit::Many(n) if self.paying.is_some() => {
                self.many = n;
                self.pressed(vk::ENTER, now);
            }
            Hit::Back => self.pressed(vk::ESCAPE, now),
            _ => {}
        }
    }
}

/// The key of the list down the screen for one of the list across it.
fn across(key: u8) -> Option<u8> {
    Some(match key {
        vk::LEFT => vk::UP,
        vk::RIGHT => vk::DOWN,
        vk::UP => vk::LEFT,
        vk::DOWN => vk::RIGHT,
        vk::ENTER | vk::ESCAPE | vk::BACK => key,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::Pointer;
    use crate::shops::tests::shown;

    fn keys(d: &mut Desk, keys: &[u8], now: u64) {
        d.hands(Input { keys, ..Input::default() }, now);
        d.hands(Input::default(), now + 10);
    }

    fn at(d: &Desk, hit: Hit, left: bool) -> Option<Pointer> {
        let r = d.fair.zones.iter().find(|z| z.1 == hit).unwrap_or_else(|| panic!("no {hit:?}")).0;
        Some(Pointer { x: (r.x + r.w * 0.5) / d.fair.size.0, y: (r.y + r.h * 0.5) / d.fair.size.1, left })
    }

    fn draw(d: &mut Desk) {
        use larp_ui::primitives::{FramePacket, OutputSpec, SLOT_MIDDLE};
        let mut text = larp_ui::text::TextSystem::new();
        let mut packet = FramePacket::with_capacity();
        packet.reset(OutputSpec::new(1920, 1080, 1), 1);
        let mut p = larp_ui::views::Painter::new(&mut packet, &mut text);
        p.begin_slot(SLOT_MIDDLE);
        p.set_screen_origin();
        crate::shops_paint::paint(&mut p, d, 10_000);
        assert!(p.error().is_none(), "{:?}", p.error());
        packet.finish();
    }

    fn click(d: &mut Desk, hit: Hit, now: u64) {
        draw(d);
        for left in [false, true, false] {
            let pointer = at(d, hit, left);
            d.hands(Input { pointer, ..Input::default() }, now);
        }
    }

    #[test]
    fn the_things_are_across_and_their_kinds_up_and_down() {
        let mut d = shown(Kind::Guns, &[&[b'E'], &[]]);
        // What was held when it opened is not a press of it.
        d.hands(Input { keys: &[vk::ENTER], ..Input::default() }, 9_000);
        assert!(d.paying.is_none());
        d.hands(Input::default(), 9_010);
        keys(&mut d, &[vk::DOWN], 9_100);
        assert_eq!((d.page, d.focus), (1, 0));
        keys(&mut d, &[vk::RIGHT], 9_200);
        keys(&mut d, &[vk::RIGHT], 9_300);
        keys(&mut d, &[vk::LEFT], 9_400);
        assert_eq!((d.page, d.focus, d.lines()[d.focus].name), (1, 1, "Girardi ES9"));
        keys(&mut d, &[vk::ENTER], 9_500);
        assert_eq!((d.paying.map(|l| l.name), d.pay), (Some("Girardi ES9"), Pay::Cash));
        keys(&mut d, &[vk::RIGHT], 9_600);
        assert_eq!(d.pay, Pay::Card);
        keys(&mut d, &[vk::ESCAPE], 9_700);
        assert!(d.paying.is_none() && d.open);
        keys(&mut d, &[vk::ESCAPE], 9_800);
        assert!(!d.open);
    }

    #[test]
    fn all_of_it_is_done_with_the_mouse() {
        let mut d = shown(Kind::Guns, &[&[b'E'], &[]]);
        click(&mut d, Hit::Page(4), 9_100);
        assert_eq!((d.page, d.focus), (4, 0));
        click(&mut d, Hit::Card(3), 9_200);
        assert_eq!(d.lines()[d.focus].name, "Duke 556");
        click(&mut d, Hit::Buy, 9_300);
        assert_eq!(d.paying.map(|l| l.name), Some("Duke 556"));
        click(&mut d, Hit::Back, 9_400);
        assert!(d.paying.is_none());
        // The wheel over the cards goes through them; beside them it goes nearer.
        draw(&mut d);
        let pointer = at(&d, Hit::Card(3), false);
        d.hands(Input { pointer, wheel: -1, ..Input::default() }, 9_500);
        assert_eq!((d.focus, d.fair.zoom), (4, 0.0));
        let beside = |x: f32, left| Some(Pointer { x, y: 0.3, left });
        d.hands(Input { pointer: beside(0.5, false), wheel: 1, ..Input::default() }, 9_600);
        assert!(d.focus == 4 && d.fair.zoom < 0.0);
        // Dragged, it turns and stays so until another is chosen.
        d.hands(Input { pointer: beside(0.5, true), ..Input::default() }, 9_700);
        d.hands(Input { pointer: beside(0.6, true), ..Input::default() }, 9_710);
        assert!((d.fair.turn.unwrap() - 0.6).abs() < 0.01 && d.fair.tilt == 0.0);
        // Up and down it tips, and never over.
        let down = |y: f32| Some(Pointer { x: 0.6, y, left: true });
        d.hands(Input { pointer: down(0.4), ..Input::default() }, 9_712);
        assert!((d.fair.tilt - 0.3).abs() < 0.01);
        d.hands(Input { pointer: down(1.0), ..Input::default() }, 9_714);
        assert_eq!(d.fair.tilt, MOST_TILT);
        d.hands(Input { pointer: beside(0.6, false), ..Input::default() }, 9_720);
        keys(&mut d, &[vk::RIGHT], 9_800);
        assert_eq!((d.fair.turn, d.fair.zoom), (None, 0.0));
    }

    #[test]
    fn what_is_theirs_already_is_not_paid_again() {
        let mut d = shown(Kind::Guns, &[&[b'E'], &[]]);
        d.hands(Input::default(), 9_000);
        keys(&mut d, &[vk::DOWN], 9_100);
        d.fair.owned = vec![0xA0F6_D6A7];
        keys(&mut d, &[vk::ENTER], 9_200);
        assert!(d.paying.is_none() && d.note(9_300).is_some_and(|n| !n.good && n.text.contains("déjà")));
        draw(&mut d);
        assert!(d.fair.zones.iter().all(|z| z.1 != Hit::Buy));
    }
}
