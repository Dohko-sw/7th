//! « Tous les logements »: all that is placed on the map, lived in or not, and the card of each
//! ([`seventh_house::manage`]). An older server knows none of it: what every game is told of the
//! homes is listed instead, without what it does not say.

use seventh_house::edit::Size;
use seventh_house::manage::{self, After, Change, Kind, Place, Places, See};
use seventh_house::page::{stores, BaySays, Mode, PlaceSays, Push as Tells};
use seventh_house::ready;
use seventh_house::talk::{self, Id, Owner, What, NO_SHELL};
use serde_json::Value;

use super::calls::{Calls, For};
use super::page::Desk;
use super::{near, tell, tiers, whereabouts, xyz, Homes, Shoot, BODY_M};
use crate::natives::{Entity, Game};

/// Several changes one after the other are asked for once.
const AGAIN_MS: u64 = 1_500;
/// Photos on their way at a time, and how many more may be waited for.
const PHOTOS: usize = 2;
const MOST_WAITED: usize = 64;
/// What a server says to a route it does not know.
const UNKNOWN: &str = "route inconnue";

#[derive(Default)]
pub(super) struct Listed {
    /// None: not known yet.
    all: Option<Vec<Place>>,
    coming: Vec<Place>,
    /// The server knows nothing of this.
    old: bool,
    again_at: u64,
    /// Where the administrator stood when it was opened.
    from: Option<[f32; 3]>,
    /// The photos the page shows room for, and those on their way.
    photos: Vec<i64>,
    flying: Vec<i64>,
    /// The photo just taken of this home; not sent before its card is saved.
    shot: Option<(i64, Option<Vec<u8>>)>,
}

fn says(places: Option<Vec<PlaceSays>>, old: bool) -> Tells {
    Tells::Places { places, old, bays: BaySays::all(), tiers: tiers(), stores: stores() }
}

impl Listed {
    /// The home a photo is being taken of, from its card.
    pub fn framed(&self) -> i64 {
        self.shot.as_ref().map_or(0, |s| s.0)
    }

    pub fn taken(&mut self, photo: Vec<u8>) {
        if let Some(s) = &mut self.shot {
            s.1 = Some(photo);
        }
    }

    /// Something of it changed on the server.
    pub fn changed(&mut self, now: u64) {
        self.again_at = now + AGAIN_MS;
    }
}

impl Homes {
    /// The list, from the panel.
    pub(super) fn list_bases(&mut self, g: &mut impl Game, ped: Entity, now: u64, d: &mut Desk) {
        self.listed.from = g.coords(ped);
        // The cards need them.
        self.calls.ask(talk::SHELLS, &(), For::Shells, now);
        self.ask_places(now);
        self.say_places(d);
        d.show(Mode::Bases);
    }

    fn ask_places(&mut self, now: u64) {
        self.listed.again_at = 0;
        if self.calls.waits(&For::Places) {
            return self.listed.changed(now);
        }
        self.listed.coming.clear();
        self.calls.ask(manage::ALL, &After::default(), For::Places, now);
    }

    pub(super) fn places_came(&mut self, v: Value, now: u64, d: &mut Desk) {
        let Ok(page) = serde_json::from_value::<Places>(v) else {
            return self.places_failed("réponse illisible du serveur".into(), d);
        };
        let l = &mut self.listed;
        let last = l.coming.last().map_or(0, |p| p.id);
        l.coming.extend(page.all);
        // Never the same page for ever.
        if let Some(after) = page.next.filter(|n| *n > last) {
            return self.calls.ask(manage::ALL, &After { after }, For::Places, now);
        }
        let all = std::mem::take(&mut l.coming);
        tracing::info!("online: home: {} places are listed", all.len());
        (l.all, l.old) = (Some(all), false);
        self.say_places(d);
    }

    pub(super) fn places_failed(&mut self, why: String, d: &mut Desk) {
        self.listed.old = why == UNKNOWN;
        if self.listed.old {
            tracing::info!("online: home: this server does not list the places: {} homes are known", self.all.len());
            self.say_places(d);
        } else {
            d.push(&Tells::Told { text: why, good: false });
        }
    }

    /// What every game is told of a home.
    fn known(&self, h: &talk::Home) -> Place {
        let someone = match h.owner {
            Owner::Free => None,
            Owner::Me => Some(self.me.clone()),
            _ => Some(h.who.clone().unwrap_or_else(|| if h.base { "Un groupe" } else { "Quelqu'un" }.into())),
        };
        Place {
            id: h.id,
            kind: match () {
                _ if h.block.is_some() => Kind::Block,
                _ if h.unit != 0 => Kind::Unit,
                _ if h.of != 0 => Kind::Flat,
                _ if h.base => Kind::Base,
                _ if h.shell == NO_SHELL => Kind::House,
                _ => Kind::Home,
            },
            of: h.unit.max(h.of),
            name: h.name.clone(),
            about: h.about.clone(),
            price: h.price,
            rent: h.rent,
            sale: !h.rent_only,
            tier: h.tier,
            shell: h.shell,
            inside: self.shells.iter().find(|s| s.id == h.shell).map_or(String::new(), |s| s.name.clone()),
            who: h.group.clone().or(someone),
            rented: h.rented,
            door: h.door,
            photo: h.photo,
            garage: h.site.as_ref().is_some_and(|s| s.garage.is_some()),
            spots: h.site.as_ref().map_or(0, |s| s.spots.len()),
            bay: h.bay,
            block: h.block.clone(),
            ..Place::default()
        }
    }

    pub(super) fn say_places(&self, d: &mut Desk) {
        let l = &self.listed;
        let all = match &l.all {
            _ if l.old => self.all.iter().map(|h| self.known(h)).collect(),
            Some(all) => all.clone(),
            None => return d.push(&says(None, false)),
        };
        let say = |is: Place| {
            let at = xyz(is.door);
            PlaceSays { place: whereabouts(at), far: l.from.map_or(0, |from| near(from, at) as i64), is }
        };
        d.push(&says(Some(all.into_iter().map(say).collect()), l.old));
    }

    /// Each frame: the list asked for again, and the photos the page waits for.
    pub(super) fn step_places(&mut self, now: u64, d: &mut Desk) {
        if d.mode() != Mode::Bases {
            return self.listed.photos.clear();
        }
        if self.listed.again_at != 0 && now >= self.listed.again_at {
            self.ask_places(now);
        }
        let calls: &Calls = &self.calls;
        self.listed.flying.retain(|&home| calls.waits(&For::Photo { home }));
        while self.listed.flying.len() < PHOTOS && !self.listed.photos.is_empty() {
            let id = self.listed.photos.remove(0);
            let rev = match &self.listed.all {
                Some(all) if !self.listed.old => all.iter().find(|p| p.id == id).map_or(0, |p| p.photo),
                _ => self.home(id).map_or(0, |h| h.photo),
            };
            match self.photos.get(&id) {
                _ if rev == 0 => {}
                Some((r, photo)) if *r == rev => d.push(&Tells::Photo { home: id, photo: Some(photo.clone()) }),
                _ => {
                    let route = if self.listed.old { talk::PHOTO_GET } else { manage::PHOTO };
                    self.calls.fetch(route, id, For::Photo { home: id }, now);
                    self.listed.flying.push(id);
                }
            }
        }
    }

    pub(super) fn want_photos(&mut self, ids: Vec<i64>) {
        let l = &mut self.listed;
        l.photos.retain(|id| !ids.contains(id));
        l.photos.extend(ids);
        // The last asked for are those one looks at.
        let over = l.photos.len().saturating_sub(MOST_WAITED);
        l.photos.drain(..over);
    }

    /// A photo of this home from where one stands; the card gets it, and sends it once saved.
    pub(super) fn shoot_place(&mut self, id: i64, d: &mut Desk) {
        self.listed.shot = Some((id, None));
        self.shoot = Some(Shoot::Framing);
        d.set_aside(true);
    }

    /// `ready`: an interior that is there at once, kept under its name first. `photo`: the card
    /// shows the one just taken.
    pub(super) fn save_place(&mut self, n: u32, mut change: Change, ready: Option<String>, photo: bool, now: u64, d: &mut Desk) {
        if !photo {
            self.listed.shot = None;
        }
        if let Some(key) = ready {
            let Some(m) = ready::find(&key) else { return d.answer(n, Err("cet intérieur n'existe plus".into())) };
            let Some(s) = self.shells.iter().find(|s| s.name == m.name) else {
                let what = What::Shell { id: 0, name: m.name.into() };
                return self.calls.put(what, m.plan(Size::guess_of).write(), For::Furnished { n, change: Box::new(change) }, now);
            };
            change.shell = Some(s.id);
        }
        self.change_place(n, change, now, d);
    }

    pub(super) fn change_place(&mut self, n: u32, change: Change, now: u64, d: &mut Desk) {
        let home = change.id;
        tracing::info!("online: home: {home} is changed: {}", super::calls::json(&change));
        if change.is_empty() {
            return self.place_changed(n, home, now, d);
        }
        self.calls.ask(manage::CHANGE, &change, For::Changed { n, home }, now);
    }

    pub(super) fn place_changed(&mut self, n: u32, home: i64, now: u64, d: &mut Desk) {
        d.answer(n, Ok(Value::Null));
        if let Some((_, Some(photo))) = self.listed.shot.take_if(|s| s.0 == home) {
            self.calls.put(What::Photo { home }, photo, For::PhotoKept { n: 0 }, now);
        }
        self.listed.again_at = now;
    }

    /// In front of its door, from wherever one stands.
    pub(super) fn go_to_place(&mut self, g: &mut impl Game, ped: Entity, id: i64) -> Result<(), String> {
        self.here(g, ped)?;
        let listed = self.listed.all.iter().flatten().find(|p| p.id == id).map(|p| p.door);
        let door = listed.or(self.home(id).map(|h| h.door)).ok_or("ce logement n'existe plus")?;
        tracing::info!("online: home: to the door of {id}, at {door:.1?}");
        self.trip = Some([door[0], door[1], door[2] + BODY_M, door[3]]);
        Ok(())
    }

    pub(super) fn see_place(&mut self, n: u32, home: i64, shell: Option<i64>, now: u64) {
        self.calls.ask(manage::SEE, &See { home, shell }, For::Page { n }, now);
    }

    pub(super) fn look_at_room(&mut self, n: u32, id: i64, now: u64) {
        self.calls.ask(manage::ROOM, &Id { id }, For::Room { n }, now);
    }

    /// A place of the list was deleted: the list stays.
    pub(super) fn place_gone(&mut self, now: u64) {
        self.listed.again_at = now;
        tell("Logement supprimé.");
    }
}
