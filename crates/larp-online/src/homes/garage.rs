//! The garage of a home: one point on the ground, where a vehicle is put away and where one is taken
//! out. That one is made on the way out the administrator chose, which nothing shows, with the
//! player at its wheel. The server keeps what it is and
//! says whose ([`seventh_house::talk::GARAGE`]).

use seventh_house::base64;
use seventh_house::edit::GARAGE_RING_M;
use seventh_house::page::{CarSays, GarageSays, Mode, Push as Tells};
use seventh_house::talk::{self, Drives, Fetched, Go, Home, Id, Owner, ParkIn, Parked, Pick, MOST_PARKED};
use seventh_house::vehicles;
use seventh_proto::condition::Condition;

use super::calls::{Calls, For};
use super::page::Desk;
use super::{near, tell, xyz, Homes};
use crate::condition;
use crate::crowd::Kind;
use crate::engine::PedTask;
use crate::natives::{Entity, Game};

/// Whatever is this near the middle of the way out is in the way.
const TAKEN_M: f32 = 3.2;
/// Out of it at once, for `TASK_LEAVE_VEHICLE`.
pub(crate) const AT_ONCE: i32 = 16;
const LEAVE_EVERY_MS: u64 = 700;
const LEAVES_MS: u64 = 5_000;
/// As in `cars.rs`: its paint, and someone in it, only then.
const PAINT_MS: u64 = 1_500;
const NEW_MS: u64 = 1_800;
const MAKES_MS: u64 = 25_000;
/// The server waits a minute to be told which one it is.
const KNOWN_MS: u64 = 25_000;
const OVER_GROUND_M: f32 = 0.7;
const GROUNDS_AGAIN_MS: u64 = 300_000;

#[derive(Debug, Default)]
enum Step {
    #[default]
    Idle,
    /// Held where it is until the server answers.
    Asked(Entity),
    /// The server refused: it goes again.
    Freed(Entity),
    /// Put away: the player gets out, then it is gone.
    /// `enters`: its garage is an interior, and the player goes there with it.
    Leaving { car: Entity, since: u64, next: u64, on: Option<Park>, enters: bool },
    Making { f: Fetched, state: Condition, since: u64, ticket: Option<u32>, made: Option<(Entity, u64)>, painted: bool },
    /// The player is at its wheel; the server gives it a number.
    Known { id: i64, car: Entity, since: u64 },
}

/// The parking place a vehicle is left on, and what the server calls it from then on.
#[derive(Debug, Clone, Copy)]
pub(super) struct Park {
    pub at: [f32; 4],
    pub id: i64,
}

#[derive(Debug, Default)]
pub(super) struct Garage {
    /// Whose list the page shows, and where its vehicles come out.
    pub home: i64,
    exit: [f32; 4],
    step: Step,
    /// Where the vehicle that is held is to stand: on a parking place, not in the garage.
    on_place: Option<Park>,
    /// The grounds one is on, and those one was told of.
    on: Option<i64>,
    told: Vec<(i64, u64)>,
}

/// Whether the player uses the garage of this home.
pub(super) fn has_keys(h: &Home) -> bool {
    h.owner == Owner::Me || h.key || h.mine
}

pub(super) fn site_of(h: &Home) -> Option<([f32; 4], [f32; 4])> {
    let s = h.site.as_ref().filter(|_| has_keys(h))?;
    s.garage.zip(s.exit)
}

pub(super) fn flat(a: [f32; 4], b: [f32; 3]) -> f32 {
    if (a[2] - b[2]).abs() < 3.0 { (a[0] - b[0]).hypot(a[1] - b[1]) } else { f32::MAX }
}

impl Garage {
    pub fn idle(&self) -> bool {
        matches!(self.step, Step::Idle)
    }

    /// One that was taken out is on its way.
    pub fn makes(&self) -> bool {
        matches!(self.step, Step::Making { .. })
    }

    /// Nothing goes on any more: the world or the connection went.
    pub fn clear(&mut self, g: &mut impl Game) {
        match std::mem::take(&mut self.step) {
            Step::Asked(car) | Step::Freed(car) => g.freeze(car, false),
            Step::Making { made: Some((car, _)), .. } => g.delete_vehicle(car),
            _ => {}
        }
    }

    /// Held until the server answers.
    pub fn hold(&mut self, g: &mut impl Game, car: Entity, on: Option<Park>) {
        g.freeze(car, true);
        (self.step, self.on_place) = (Step::Asked(car), on);
    }

    pub fn comes_out(&mut self, at: [f32; 4]) {
        self.exit = at;
    }

    /// The player is at the wheel of one that was there already.
    pub fn driven(&mut self, id: i64, car: Entity, now: u64) {
        self.step = Step::Known { id, car, since: now };
    }

    pub fn parked(&mut self, g: &mut impl Game, car: Entity, id: i64, enters: bool, now: u64) {
        let on = self.on_place.take().map(|p| Park { id, ..p });
        if let Some(Park { at, .. }) = on {
            // Straight on its place, before anyone stands beside it.
            let z = g.coords(car).map_or(at[2] + OVER_GROUND_M, |p| p[2]);
            g.set_coords_no_offset(car, [at[0], at[1], z]);
            g.set_heading(car, at[3]);
        }
        self.step = Step::Leaving { car, since: now, next: now, on, enters };
    }

    pub fn refused(&mut self, car: Entity) {
        self.step = Step::Freed(car);
    }

    pub fn make(&mut self, f: Fetched, now: u64) {
        let state = base64::decode(&f.state).and_then(|b| Condition::decode(&b)).unwrap_or_default();
        self.step = Step::Making { f, state, since: now, ticket: None, made: None, painted: false };
    }

    /// `left`: the vehicle the player got out of on a parking place, which stands there now.
    pub fn step(&mut self, g: &mut impl Game, now: u64, ped: Entity, rides: Option<(Entity, Option<u16>)>, calls: &mut Calls, d: &mut Desk, left: &mut Option<(Entity, Park)>) {
        let next = match std::mem::take(&mut self.step) {
            Step::Idle => return,
            Step::Asked(car) => Step::Asked(car),
            Step::Freed(car) => {
                g.freeze(car, false);
                Step::Idle
            }
            Step::Leaving { car, since, mut next, on, enters } => {
                let aboard = g.vehicle_of(ped) == Some(car);
                if aboard && now.saturating_sub(since) < LEAVES_MS {
                    if now >= next {
                        next = now + LEAVE_EVERY_MS;
                        g.leave(ped, car, AT_ONCE);
                    }
                    Step::Leaving { car, since, next, on, enters }
                } else if enters {
                    // It stands inside, where they go.
                    g.hide_vehicle(car, true);
                    g.delete_vehicle(car);
                    Step::Idle
                } else if aboard {
                    // Kept by the garage all the same: this one is only its copy.
                    g.freeze(car, false);
                    tell("Descends du véhicule : il est rangé.");
                    Step::Idle
                } else if let Some(on) = on {
                    *left = Some((car, on));
                    tell("Ton véhicule est garé et verrouillé.");
                    Step::Idle
                } else {
                    g.hide_vehicle(car, true);
                    g.delete_vehicle(car);
                    tell("Ton véhicule est au garage.");
                    Step::Idle
                }
            }
            Step::Making { f, state, since, mut ticket, mut made, mut painted } => {
                d.busy = Some("Ton véhicule arrive…".into());
                let at = self.exit;
                if made.is_none() && ticket.is_none() && g.request_model(f.model) {
                    ticket = g.start_vehicle(f.model, [at[0], at[1], at[2] + OVER_GROUND_M], at[3]);
                }
                let mut failed = now.saturating_sub(since) >= MAKES_MS;
                if let Some(t) = ticket.filter(|_| made.is_none()) {
                    match g.poll_ped(t) {
                        PedTask::Waiting => {}
                        PedTask::Refused => failed = true,
                        PedTask::Done(car) => {
                            g.keep_vehicle(car, false);
                            g.hide_vehicle(car, true);
                            made = Some((car, now));
                        }
                    }
                }
                match made {
                    _ if failed => {
                        if let Some((car, _)) = made {
                            g.delete_vehicle(car);
                        }
                        tracing::warn!("online: homes: vehicle {:#018x} of the garage was not made", f.model);
                        tell("Le véhicule n'a pas pu sortir. Il est toujours à toi : réessaie dans une minute.");
                        d.busy = None;
                        Step::Idle
                    }
                    Some((car, at)) if now >= at + NEW_MS => {
                        g.hide_vehicle(car, false);
                        g.put_in_seat(ped, car, crate::cars::DRIVER.into());
                        g.engine_on(car);
                        d.busy = None;
                        Step::Known { id: f.car, car, since: now }
                    }
                    Some((car, at)) if now >= at + PAINT_MS && !painted => {
                        painted = true;
                        g.apply_preset(car, f.look);
                        if let Some(have) = g.condition(car, 0, None) {
                            condition::changes(&have, &state, None).into_iter().for_each(|c| g.change(car, c));
                        }
                        Step::Making { f, state, since, ticket, made, painted }
                    }
                    _ => Step::Making { f, state, since, ticket, made, painted },
                }
            }
            Step::Known { id, car, since } => match rides {
                Some((c, Some(net))) if c == car => {
                    calls.ask(talk::GARAGE_IS, &Drives { car: id, net }, For::Page { n: 0 }, now);
                    Step::Idle
                }
                _ if now.saturating_sub(since) >= KNOWN_MS => {
                    tracing::warn!("online: homes: the vehicle taken out has no number");
                    Step::Idle
                }
                _ => Step::Known { id, car, since },
            },
        };
        self.step = next;
    }
}

impl Homes {
    /// The points of the garages the player may use: vehicles go in and come out there.
    pub(super) fn garage_ring(&self) -> impl Iterator<Item = crate::rings::Spot> + '_ {
        self.all.iter().filter_map(|h| Some((xyz(site_of(h)?.0), GARAGE_RING_M)))
    }

    /// Whose grounds one comes on, said now and then.
    pub(super) fn on_grounds(&mut self, now: u64, pos: [f32; 3]) {
        let here = self.all.iter().find(|h| h.site.as_ref().is_some_and(|s| s.holds(pos)));
        let id = here.map(|h| h.id);
        if std::mem::replace(&mut self.garage.on, id) == id {
            return;
        }
        self.garage.told.retain(|t| now < t.1);
        if let Some(h) = here.filter(|h| !self.garage.told.iter().any(|t| t.0 == h.id)) {
            let whose = match &h.group {
                Some(group) => format!(", base de {group}"),
                None if h.base => ", base à vendre".into(),
                None => String::new(),
            };
            tell(&format!("Tu entres sur le terrain de {}{whose}.", h.name));
            self.garage.told.push((h.id, now + GROUNDS_AGAIN_MS));
        }
    }

    /// What the key does on the garage's point: at the wheel the vehicle is put away, on foot one is
    /// taken out.
    pub(super) fn at_garage(&mut self, g: &mut impl Game, now: u64, ped: Entity, feet: [f32; 3], acted: bool, d: &mut Desk) -> Option<String> {
        if d.mode() != Mode::None || !self.garage.idle() {
            return None;
        }
        // One's own first: the flats of a building have one point for all.
        let mut all: Vec<_> = self.all.iter().filter_map(|h| Some((h.id, site_of(h)?, h.owner != Owner::Me, h.bay != 0))).collect();
        all.sort_by_key(|a| a.2);
        if let Some(car) = g.vehicle_of(ped) {
            let (home, _, _, enters) = all.into_iter().find(|a| flat(a.1.0, feet) < GARAGE_RING_M + 0.5)?;
            if g.in_seat(car, crate::cars::DRIVER.into()) != Some(ped) {
                return None;
            }
            if acted {
                match self.rides {
                    Some((c, Some(net))) if c == car => {
                        self.garage.hold(g, car, None);
                        self.calls.ask(talk::GARAGE_IN, &ParkIn { home, net, spot: None }, For::Parked { car, enters }, now);
                        return None;
                    }
                    _ => tell("Réessaie dans un instant."),
                }
            }
            return Some(if enters { "Entrer au garage" } else { "Ranger ce véhicule" }.into());
        }
        let (home, s, _, enters) = all.into_iter().find(|a| flat(a.1.0, feet) < GARAGE_RING_M)?;
        if enters {
            if acted {
                super::bay::go(&mut self.calls, Go { home, garage: true }, now);
            }
            return Some("Entrer au garage".into());
        }
        d.wanted = true;
        if acted && d.dead {
            tell("La liste du garage ne peut pas s'ouvrir : sa page manque ou n'a pas démarré.");
        } else if acted {
            (self.garage.home, self.garage.exit) = (home, s.1);
            self.calls.ask(talk::GARAGE, &Id { id: home }, For::Garage { home }, now);
        }
        Some("Sortir un véhicule".into())
    }

    pub(super) fn show_garage(&mut self, g: &mut impl Game, now: u64, home: i64, cars: Vec<Parked>, d: &mut Desk) {
        // Asked for before something else was opened.
        if home != self.garage.home || !matches!(d.mode(), Mode::None | Mode::Garage) {
            return;
        }
        // Nothing to choose from: it comes out.
        if let ([only], Mode::None) = (cars.as_slice(), d.mode())
            && !only.out
        {
            return self.take_out(g, now, 0, only.id, d);
        }
        let name = self.home(home).map_or(String::new(), |h| h.name.clone());
        let cars = cars.into_iter().map(|c| CarSays { id: c.id, name: vehicles::name(c.model), by: c.by, out: c.out }).collect();
        d.push(&Tells::Garage { garage: GarageSays { home, name, cars, most: MOST_PARKED } });
        d.offer = None;
        d.show(Mode::Garage);
    }

    pub(super) fn take_out(&mut self, g: &mut impl Game, now: u64, n: u32, car: i64, d: &mut Desk) {
        if taken(g, self.garage.exit) {
            return super::refuse(d, n, "un véhicule gêne la sortie du garage : déplace-le d'abord".into());
        }
        if !self.garage.idle() {
            return super::refuse(d, n, "un véhicule est déjà en train de sortir".into());
        }
        self.calls.ask(talk::GARAGE_OUT, &Pick { home: self.garage.home, car }, For::Fetched { n }, now);
    }
}

/// Whether a vehicle stands on the way out.
pub(super) fn taken(g: &mut impl Game, at: [f32; 4]) -> bool {
    let on = |n: &crate::crowd::Near| n.kind == Kind::Vehicle && near(n.pos, xyz(at)) < TAKEN_M;
    g.streets(xyz(at), TAKEN_M + 3.0).is_some_and(|all| all.iter().any(on))
}
