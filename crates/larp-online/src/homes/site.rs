//! The outside of a base or a home, or the map of an activity or a track ([`super::arena`]), drawn by an administrator
//! over the world itself: the camera goes where it is told from above, and the body follows it
//! unseen, for the world to be there. The drawing is [`seventh_house::edit::Yard`]'s, the windows
//! the page's.

use std::sync::Arc;

use seventh_house::edit::{Pointer, Yard, YardDo, YardStep};
use seventh_house::block::Block;
use seventh_house::page::{ArenaSays, BaseSays, BaySays, HomeForm, Mode, Push as Tells, TrackSays};
use seventh_house::talk::{self, Leaf, Owner, Site};

use super::calls::For;
use super::page::{self, desk, Desk};
use super::{near, tiers, whereabouts, xyz, Form, Homes, BODY_M, SHOOTING};
use crate::natives::{Entity, Game, Shot};
use std::sync::atomic::Ordering;

/// The body is brought under the camera once it is this far from it.
const FOLLOWS_M: f32 = 12.0;
const FOLLOWS_EVERY_MS: u64 = 250;
/// The doors of the world are looked for this far around, and this often.
const DOORS_M: f32 = 120.0;
const DOORS_EVERY_MS: u64 = 1_000;

/// What is drawn.
#[derive(Clone)]
pub(super) enum Of {
    /// The outside of a base or a home.
    Home,
    /// The map of an activity.
    Map(ArenaSays),
    /// The track of a race.
    Track(TrackSays),
}

impl Of {
    /// Told to the page before what is drawn of it.
    pub fn tells(&self) -> Option<Tells> {
        match self {
            Of::Home => None,
            Of::Map(arena) => Some(Tells::Arena { arena: arena.clone() }),
            Of::Track(track) => Some(Tells::Track { track: track.clone() }),
        }
    }
}

pub(super) struct Works {
    pub yard: Yard,
    pub of: Of,
    /// Where the administrator stood, and is brought back to.
    from: [f32; 4],
    body: [f32; 3],
    body_at: u64,
    doors_at: u64,
    pub said: Option<Tells>,
    /// To be left at the next frame.
    pub over: bool,
}

impl Works {
    fn says(&self) -> Tells {
        match self.of {
            Of::Home => Tells::Site { view: self.yard.view() },
            Of::Map(_) => Tells::Drawn { view: self.yard.arena_view() },
            Of::Track(_) => Tells::Traced { view: self.yard.track_view() },
        }
    }
}

impl Homes {
    /// All the bases and homes: each may have a garage and parking places.
    pub(super) fn say_bases(&self) -> Tells {
        let one = |h: &talk::Home| BaseSays {
            id: h.id,
            name: h.name.clone(),
            price: h.block.as_ref().map_or(h.price, |b| b.from()),
            rent: h.rent,
            sale: !h.rent_only,
            place: whereabouts(xyz(h.door)),
            kinds: h.block.as_ref().map_or(0, |b| b.kinds.len()),
            group: h.group.clone(),
            owned: h.owner != Owner::Free,
            base: h.base,
            zone: h.site.as_ref().is_some_and(|s| !s.zone.is_empty()),
            garage: h.site.as_ref().is_some_and(|s| s.garage.is_some()),
            spots: h.site.as_ref().map_or(0, |s| s.spots.len()),
        };
        Tells::Bases { bases: self.all.iter().filter(|h| h.unit == 0).map(one).collect() }
    }

    pub(super) fn list_bases(&mut self, now: u64, d: &mut Desk) {
        // The form needs them.
        self.calls.ask(talk::SHELLS, &(), For::Shells, now);
        d.push(&self.say_bases());
        d.show(Mode::Bases);
    }

    /// An administrator looks at the world from above, their body unseen under the camera.
    pub fn draws_outside(&self) -> bool {
        self.works.is_some()
    }

    /// Goes to draw what is outside this home, or a new one around the player: a base, or a home
    /// for a player with this interior.
    pub(super) fn build(&mut self, g: &mut impl Game, now: u64, ped: Entity, id: Option<i64>, shell: Option<i64>, block: bool, d: &mut Desk) -> Result<(), String> {
        let (here, from) = self.stands(g, ped)?;
        let known = match id {
            Some(id) => Some(self.home(id).cloned().ok_or("cette base n'existe plus")?),
            None => None,
        };
        let shells = self.shells.clone();
        let (home, yard, at) = match known {
            Some(h) => {
                let site = h.site.clone().unwrap_or_default();
                let form = HomeForm {
                    id: h.id,
                    shell: h.shell,
                    name: h.name,
                    about: h.about,
                    price: h.price,
                    place: whereabouts(xyz(h.door)),
                    owned: h.owner != Owner::Free,
                    base: h.base,
                    tier: h.tier,
                    tiers: tiers(),
                    stores: seventh_house::page::stores(),
                    rent: h.rent,
                    sale: !h.rent_only,
                    shells,
                    block: h.block,
                    bays: BaySays::all(),
                };
                self.show_photo(h.id, h.photo, now, d);
                (form, Yard::new(h.door, Some(h.door).filter(|_| !site.walk_in), &site), h.door)
            }
            None => {
                let base = shell.is_none();
                let shell = shell.or(shells.first().map(|s| s.id)).unwrap_or(0);
                let (name, about, place) = (String::new(), String::new(), whereabouts(xyz(here)));
                let form = HomeForm { id: 0, shell, name, about, price: 0, place, owned: false, base, tier: 1, tiers: tiers(), stores: seventh_house::page::stores(), rent: 0, sale: true, shells, block: block.then(Block::default), bays: BaySays::all() };
                (form, Yard::new([here[0], here[1], here[2], from[3]], None, &Site::default()), here)
            }
        };
        tracing::info!("online: homes: the outside of base {} is drawn at {:.0?}", home.id, xyz(at));
        let mut yard = yard;
        // A house of the map is its grounds first.
        if !home.base && (home.shell != talk::NO_SHELL || home.block.is_some()) {
            // It has no grounds, most of the time: what is left to place is its garage and its parking.
            yard.command(YardDo::Step { step: if home.id == 0 || home.block.is_some() { YardStep::Door } else { YardStep::Garage } });
        }
        d.push(&Tells::Home { home: home.clone() });
        self.form = Some(Form { home, here, door: at, photo: None });
        self.work(yard, from, Of::Home, d);
        Ok(())
    }

    /// The ground in front of the administrator, as [`Homes::here`], and where they are.
    pub(super) fn stands(&self, g: &mut impl Game, ped: Entity) -> Result<([f32; 4], [f32; 4]), String> {
        let here = self.here(g, ped)?;
        let [x, y, z] = g.coords(ped).ok_or("attends d'être arrivé")?;
        Ok((here, [x, y, z, g.heading(ped).unwrap_or(0.0)]))
    }

    /// The world is looked at from above from now on, to draw this.
    pub(super) fn work(&mut self, yard: Yard, from: [f32; 4], of: Of, d: &mut Desk) {
        let mode = match of {
            Of::Home => Mode::Site,
            Of::Map(_) => Mode::Arena,
            Of::Track(_) => Mode::Track,
        };
        of.tells().iter().for_each(|t| d.push(t));
        let works = Works { yard, of, from, body: xyz(from), body_at: 0, doors_at: 0, said: None, over: false };
        d.push(&works.says());
        self.works = Some(works);
        self.point = None;
        self.unmark();
        (self.card, d.offer, d.overlay) = (None, None, None);
        d.show(mode);
    }

    /// The camera and the body as they were. For the tick: where the player goes back to.
    pub(super) fn works_end_in(&mut self, g: &mut impl Game, ped: Option<Entity>, d: &mut Desk) -> Option<[f32; 4]> {
        let w = self.works.take()?;
        g.film(None);
        if let Some(ped) = ped.or(self.held) {
            g.freeze(ped, false);
            g.hide_body(ped, false);
            g.spare(ped, false);
        }
        (self.held, self.point, self.form, self.shoot, d.overlay) = (None, None, None, None, None);
        SHOOTING.store(false, Ordering::Relaxed);
        d.set_aside(false);
        if matches!(d.mode(), Mode::Site | Mode::Arena | Mode::Track) {
            d.show(Mode::None);
        }
        Some(w.from)
    }

    pub(super) fn works_end(&mut self, g: &mut impl Game, ped: Option<Entity>) {
        if self.works.is_some() {
            self.works_end_in(g, ped, &mut desk());
        }
    }

    pub(super) fn building(&mut self, g: &mut impl Game, now: u64, ped: Entity, seconds: f32, d: &mut Desk) {
        self.hold(g, now, ped, true);
        let Some(w) = &mut self.works else { return };
        if d.dead {
            w.over = true;
            let what = match w.of {
                Of::Home => "de la base",
                Of::Map(_) => "de la map",
                Of::Track(_) => "du circuit",
            };
            return super::tell(&format!("La création {what} s'arrête : sa page ne répond plus."));
        }
        let hands = d.take_hands();
        let shooting = self.shoot.is_some();
        let ground = &mut |q: [f32; 3]| g.ground(q);
        if !shooting {
            for (key, mods) in hands.keys {
                if !w.yard.key(key, mods) && key == crate::menu::vk::ESCAPE {
                    d.push(&Tells::Leaving {});
                }
            }
            w.yard.step(seconds, &hands.held, hands.mods, ground);
            let aspect = page::aspect();
            let points = if hands.points.is_empty() { self.point.into_iter().collect() } else { hands.points };
            for (i, p) in points.iter().enumerate() {
                let last = i + 1 == points.len();
                let pointer = Pointer {
                    ray: (!p.off).then(|| w.yard.camera.ray(p.at.0, p.at.1, aspect)),
                    at: [p.at.0 * aspect, p.at.1],
                    left: p.left,
                    right: p.right,
                    middle: p.middle,
                    wheel: if last { hands.wheel } else { 0 },
                    mods: hands.mods,
                };
                w.yard.pointer(pointer, ground);
            }
            self.point = points.last().copied().or(self.point);
        }
        let pose = w.yard.pose();
        g.film(Some(Shot { pos: pose.at, pitch: pose.pitch, yaw: pose.yaw, fov: None }));
        let to = w.yard.looked_at();
        if now >= w.body_at && near(to, w.body) > FOLLOWS_M {
            (w.body, w.body_at) = (to, now + FOLLOWS_EVERY_MS);
            g.set_coords_no_offset(ped, [to[0], to[1], to[2] + BODY_M]);
        }
        if now >= w.doors_at && matches!(w.of, Of::Home) {
            w.doors_at = now + DOORS_EVERY_MS;
            let doors: Vec<Leaf> = g.map_doors(to, DOORS_M).unwrap_or_default().iter().map(|d| Leaf { id: d.id, at: d.at }).collect();
            w.yard.know(&doors);
        }
        d.overlay = (!shooting).then(|| Arc::new(w.yard.overlay()));
        let says = w.says();
        if w.said.as_ref() != Some(&says) {
            d.push(&says);
            w.said = Some(says);
        }
        if shooting {
            self.photograph(now, false, d);
        }
    }
}
