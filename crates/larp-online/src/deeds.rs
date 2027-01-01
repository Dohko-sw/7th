//! What the player does that only their game sees, told to the server for its levels: a chase got
//! out of and how cleanly, a place robbed. The server decides what it is worth
//! (`seventh_proto::level`).
//!
//! A chase begins with the first star and is won when the last one goes, unless the player died
//! or was arrested. A robbery is a weapon held at someone inside one of the map's places, money
//! made or the police alerted since, and the player away from there alive (after the rule of
//! FasterMP, GPL-3.0: see CREDITS.md).

use seventh_proto::level::{Chase, Deed, Target};

use crate::atlas::Kind;
use crate::atlas_places::PLACES;
use crate::natives::{Entity, Game};

const LOOK_EVERY_MS: u64 = 250;
/// No star for this long: it is over.
const CALM_MS: u64 = 2_000;
/// Stars that come this soon are still the crime that began it.
const FIRST_STARS_MS: u64 = 8_000;
/// A weapon held at people this long is a robbery.
const THREAT_MS: u64 = 1_000;
/// Within this of a place, one is in it; beyond that, away.
const IN_PLACE_M: f32 = 35.0;
const IN_PLACE_HEIGHT_M: f32 = 12.0;
const AWAY_M: f32 = 60.0;
const ROBBERY_MS: u64 = 900_000;
/// The alarm of a place that is broken open rings this long after: the police may come by then.
const ALARM_MS: u64 = 1_500;
/// After the last threat, the police come to a robbery no more.
const POLICE_MS: u64 = 120_000;

/// The player and what is around, a few times a second.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Facts {
    pub stars: u8,
    /// Of what they may have, 0 to 1.
    pub health: Option<f32>,
    /// The vehicle the player is in, and how whole its body is, 0 to 1.
    pub vehicle: Option<(Entity, f32)>,
    /// A weapon in hand and held at someone, or about to be.
    pub threat: bool,
    pub inside: bool,
    pub arrested: bool,
}

#[derive(Clone, Copy, Debug)]
struct Running {
    since: u64,
    stars: u8,
    most: u8,
    rises: u8,
    shots: u8,
    hurt: f32,
    damage: f32,
    health: Option<f32>,
    vehicle: Option<(Entity, f32)>,
    calm: Option<u64>,
}

#[derive(Clone, Copy, Debug)]
struct Robbing {
    place: u16,
    target: Target,
    at: [f32; 3],
    since: u64,
    threat_ms: u64,
    threat_at: u64,
    stars: u8,
    alarm: bool,
    money: Option<i64>,
    haul: i64,
    /// Something was taken: the alarm was rung for it.
    rang: bool,
}

#[derive(Debug, Default)]
pub struct Deeds {
    who: Option<Entity>,
    next: u64,
    shooting: bool,
    chase: Option<Running>,
    robbery: Option<Robbing>,
    /// The chase is that of a robbery.
    hunted: bool,
    /// The stars that an alarm brings, and when.
    rings: Option<(u8, u64)>,
    in_place: bool,
}

fn target(kind: Kind) -> Option<Target> {
    Some(match kind {
        Kind::Bank => Target::Bank,
        Kind::Jeweller => Target::Jeweller,
        Kind::Loan | Kind::Pawn | Kind::Guns | Kind::Electronics | Kind::Casino => Target::Valuables,
        Kind::Fuel | Kind::Grocery | Kind::Liquor | Kind::Clothes | Kind::Barber | Kind::Tattoo | Kind::Food | Kind::Bar => {
            Target::Shop
        }
        _ => return None,
    })
}

fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The nearest of the map's places within `within` metres: its number, what it is and where.
fn place_near(pos: [f32; 3], within: f32, of: impl Fn(Kind) -> bool) -> Option<(usize, Kind, [f32; 3])> {
    PLACES
        .iter()
        .flat_map(|(kind, at)| at.iter().map(move |p| (*kind, *p)))
        .enumerate()
        .filter(|(_, (kind, p))| of(*kind) && (p[2] - pos[2]).abs() <= IN_PLACE_HEIGHT_M && flat(*p, pos) <= within)
        .min_by(|a, b| flat(a.1.1, pos).total_cmp(&flat(b.1.1, pos)))
        .map(|(i, (kind, p))| (i, kind, p))
}

impl Deeds {
    /// Not in the world any more, or put somewhere else in it: nothing under way counts.
    pub fn forget(&mut self) {
        *self = Deeds::default();
    }

    /// Online the police come for robberies only: whether they may now.
    pub fn police(&self) -> bool {
        self.hunted
    }

    /// The player stands in a shop or a bank of the map: what the game pays them there in cash is
    /// out of a till.
    pub(crate) fn in_a_place(&self) -> bool {
        self.in_place
    }

    /// Something was taken there, worth so much ([`crate::rob`]): as much a robbery as a weapon held
    /// at someone. The first of it rings the alarm of the place.
    pub(crate) fn loots(&mut self, g: &mut impl Game, now: u64, pos: [f32; 3], worth: i64) {
        let Some((place, kind, at)) = place_near(pos, IN_PLACE_M, |k| target(k).is_some()) else { return };
        let Some(target) = target(kind) else { return };
        let was = self.robbery.filter(|r| r.place as usize == place);
        if was.is_none_or(|r| !r.rang) {
            self.rings = Some((if matches!(target, Target::Bank | Target::Jeweller) { 2 } else { 1 }, now + ALARM_MS));
        }
        let mut r = was.unwrap_or(Robbing {
            place: place as u16,
            target,
            at,
            since: now,
            threat_ms: 0,
            threat_at: now,
            stars: 0,
            alarm: false,
            money: g.money(),
            haul: 0,
            rang: true,
        });
        r.rang = true;
        (r.threat_ms, r.threat_at) = (r.threat_ms.max(THREAT_MS), now);
        r.haul += worth;
        self.robbery = Some(r);
    }

    /// Once a frame in freeroam, in the character's body: what was just done.
    pub fn step(&mut self, g: &mut impl Game, now: u64, ped: Entity) -> Vec<Deed> {
        if self.who != Some(ped) {
            self.forget();
            self.who = Some(ped);
        }
        if self.chase.is_some() {
            // True on the frame of the shot only.
            let shooting = g.shooting(ped);
            if shooting && !self.shooting
                && let Some(c) = &mut self.chase
            {
                c.shots = c.shots.saturating_add(1);
            }
            self.shooting = shooting;
        }
        if now < self.next {
            return Vec::new();
        }
        self.next = now + LOOK_EVERY_MS;
        let f = g.facts(ped);
        if f.arrested || g.is_dead(ped) {
            if self.chase.take().is_some() || self.robbery.take().is_some() {
                tracing::info!("online: {}: nothing done", if f.arrested { "arrested" } else { "dead" });
            }
            self.hunted = false;
            return Vec::new();
        }
        let Some(pos) = g.coords(ped) else { return Vec::new() };
        self.in_place = f.inside && place_near(pos, IN_PLACE_M, |k| target(k).is_some()).is_some();
        let mut out = Vec::new();
        out.extend(self.robbery(g, now, pos, &f));
        out.extend(self.chase(now, &f));
        // From the first look at a weapon held in a place, for the alarm to count.
        let robs = self.robbery.is_some_and(|r| r.threat_ms > 0 && now.saturating_sub(r.threat_at) < POLICE_MS);
        let hunted = robs || self.hunted && self.chase.is_some();
        if hunted != std::mem::replace(&mut self.hunted, hunted) {
            tracing::info!("online: the police {}", if hunted { "may come: a robbery" } else { "come no more" });
        }
        if self.hunted
            && let Some((stars, _)) = self.rings.take_if(|r| now >= r.1)
        {
            g.raise_wanted(ped, stars);
        }
        for d in &out {
            tracing::info!("online: done: {d:?}");
        }
        out
    }

    fn chase(&mut self, now: u64, f: &Facts) -> Option<Deed> {
        let Some(c) = &mut self.chase else {
            if f.stars > 0 {
                tracing::info!("online: the police are after the player: {} star(s)", f.stars);
                self.shooting = false;
                self.chase = Some(Running {
                    since: now,
                    stars: f.stars,
                    most: f.stars,
                    rises: 0,
                    shots: 0,
                    hurt: 0.0,
                    damage: 0.0,
                    health: f.health,
                    vehicle: f.vehicle,
                    calm: None,
                });
            }
            return None;
        };
        if f.stars > c.stars && now.saturating_sub(c.since) >= FIRST_STARS_MS {
            c.rises = c.rises.saturating_add(f.stars - c.stars);
        }
        if f.stars > 0 {
            c.stars = f.stars;
        }
        c.most = c.most.max(f.stars);
        if let (Some(was), Some(is)) = (c.health, f.health) {
            c.hurt += (was - is).max(0.0);
        }
        c.health = f.health.or(c.health);
        if let (Some((was_in, was)), Some((is_in, is))) = (c.vehicle, f.vehicle)
            && was_in == is_in
        {
            c.damage += (was - is).max(0.0);
        }
        c.vehicle = f.vehicle.or(c.vehicle);
        if f.stars > 0 {
            c.calm = None;
            return None;
        }
        let over = *c.calm.get_or_insert(now);
        if now.saturating_sub(over) < CALM_MS {
            return None;
        }
        let c = self.chase.take()?;
        let hundredths = |v: f32| (v * 100.0).round().clamp(0.0, 100.0) as u8;
        Some(Deed::Escaped(Chase {
            stars: c.most.min(6),
            secs: (over.saturating_sub(c.since) / 1000).min(u16::MAX as u64) as u16,
            rises: c.rises,
            shots: c.shots,
            hurt: hundredths(c.hurt),
            damage: hundredths(c.damage),
        }))
    }

    fn robbery(&mut self, g: &mut impl Game, now: u64, pos: [f32; 3], f: &Facts) -> Option<Deed> {
        if f.threat && f.inside {
            let here = place_near(pos, IN_PLACE_M, |k| target(k).is_some());
            if let Some((place, kind, at)) = here
                && self.robbery.is_none_or(|r| r.place as usize != place && r.threat_ms < THREAT_MS)
            {
                self.robbery = Some(Robbing {
                    place: place as u16,
                    target: target(kind)?,
                    at,
                    since: now,
                    threat_ms: 0,
                    threat_at: now,
                    stars: f.stars,
                    alarm: false,
                    money: g.money(),
                    haul: 0,
                    rang: false,
                });
            }
        }
        let r = self.robbery.as_mut()?;
        if f.threat && f.inside && flat(r.at, pos) <= IN_PLACE_M {
            r.threat_ms += LOOK_EVERY_MS;
            r.threat_at = now;
            if r.threat_ms == THREAT_MS {
                tracing::info!("online: a robbery: {:?}, place {}", r.target, r.place);
            }
        }
        r.alarm |= f.stars > r.stars;
        if let Some(is) = g.money() {
            r.haul += (is - r.money.unwrap_or(is)).max(0);
            r.money = Some(is);
        }
        let away = flat(r.at, pos) > AWAY_M;
        if !away && now.saturating_sub(r.since) < ROBBERY_MS {
            return None;
        }
        let r = self.robbery.take()?;
        (away && r.threat_ms >= THREAT_MS && (r.haul > 0 || r.alarm)).then(|| Deed::Robbed {
            target: r.target,
            place: r.place,
            haul: r.haul.min(u32::MAX as i64) as u32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remotes::fake::FakeGame;

    struct Run {
        g: FakeGame,
        d: Deeds,
        now: u64,
        done: Vec<Deed>,
    }

    impl Run {
        fn new() -> Run {
            let mut g = FakeGame::in_world();
            g.money = Some(2_000);
            g.facts.health = Some(1.0);
            Run { g, d: Deeds::default(), now: 0, done: Vec::new() }
        }

        fn pass(&mut self, ms: u64) {
            for _ in 0..ms / 10 {
                self.now += 10;
                let me = self.g.player.unwrap();
                self.done.extend(self.d.step(&mut self.g, self.now, me));
            }
        }

        fn go(&mut self, to: [f32; 3]) {
            self.g.coords.insert(self.g.player.unwrap(), to);
        }
    }

    fn a_place(kind: Kind) -> (u16, [f32; 3]) {
        let (i, _, at) = PLACES
            .iter()
            .flat_map(|(k, at)| at.iter().map(move |p| (*k, *p)))
            .enumerate()
            .find_map(|(i, (k, p))| (k == kind).then_some((i, k, p)))
            .unwrap();
        (i as u16, at)
    }

    #[test]
    fn what_is_taken_with_a_bag_is_a_robbery_and_its_alarm_rings_once() {
        let mut r = Run::new();
        let (place, at) = a_place(Kind::Jeweller);
        r.go(at);
        r.pass(500);
        assert!(!r.d.police());
        r.d.loots(&mut r.g, r.now, at, 0);
        r.pass(300);
        assert!(r.d.police() && r.g.facts.stars == 0, "they may come before they are called");
        r.pass(2_000);
        assert_eq!(r.g.facts.stars, 2);
        r.d.loots(&mut r.g, r.now, at, 3_000);
        r.d.loots(&mut r.g, r.now, at, 1_500);
        r.go([at[0] + 90.0, at[1], at[2]]);
        r.pass(1_000);
        assert_eq!(r.done, [Deed::Robbed { target: Target::Jeweller, place, haul: 4_500 }]);
        assert!(r.d.police(), "until the chase is over");
        r.g.facts.stars = 0;
        r.pass(3_000);
        assert!(!r.d.police());
    }

    #[test]
    fn a_chase_is_told_with_all_that_went_wrong() {
        let mut r = Run::new();
        r.pass(1_000);
        r.g.facts.stars = 1;
        r.pass(2_000);
        r.g.facts.stars = 2;
        r.pass(10_000);
        assert!(r.done.is_empty());
        // Out of sight for a second is not out of it.
        r.g.facts.stars = 0;
        r.pass(1_000);
        r.g.facts.stars = 2;
        r.pass(18_000);
        r.g.facts.stars = 0;
        r.pass(3_000);
        let clean = Chase { stars: 2, secs: 31, ..Chase::default() };
        assert_eq!(r.done, [Deed::Escaped(clean)]);
        // Again, badly.
        r.done.clear();
        (r.g.facts.stars, r.g.facts.vehicle) = (3, Some(([7, 7], 1.0)));
        r.pass(10_000);
        r.g.shooting = true;
        r.pass(20);
        r.g.shooting = false;
        r.pass(20);
        r.g.shooting = true;
        r.pass(20);
        r.g.shooting = false;
        (r.g.facts.stars, r.g.facts.health, r.g.facts.vehicle) = (4, Some(0.6), Some(([7, 7], 0.25)));
        r.pass(1_000);
        // Healed, and in another car: no damage of its own.
        (r.g.facts.health, r.g.facts.vehicle) = (Some(1.0), Some(([8, 8], 0.1)));
        r.pass(1_000);
        r.g.facts.stars = 0;
        r.pass(3_000);
        let [Deed::Escaped(c)] = r.done[..] else { panic!("{:?}", r.done) };
        assert_eq!((c.stars, c.rises, c.shots, c.hurt, c.damage), (4, 1, 2, 40, 75));
    }

    #[test]
    fn dead_arrested_or_moved_is_not_escaped() {
        for how in 0..3 {
            let mut r = Run::new();
            r.g.facts.stars = 3;
            r.pass(30_000);
            match how {
                0 => r.g.dead = true,
                1 => r.g.facts.arrested = true,
                _ => r.d.forget(),
            }
            if how < 2 {
                r.pass(1_000);
            }
            r.g.facts.stars = 0;
            r.pass(1_000);
            (r.g.dead, r.g.facts.arrested) = (false, false);
            r.pass(10_000);
            assert!(r.done.is_empty(), "{how}: {:?}", r.done);
        }
    }

    #[test]
    fn a_place_is_robbed_once_one_is_away_with_the_money() {
        let mut r = Run::new();
        let (place, at) = a_place(Kind::Liquor);
        r.go(at);
        r.g.facts.inside = true;
        r.g.facts.threat = true;
        r.pass(3_000);
        r.g.facts.threat = false;
        r.g.money = Some(2_450);
        r.pass(1_000);
        // Spent on the way out: what was taken was taken.
        r.g.money = Some(2_400);
        r.pass(1_000);
        assert!(r.done.is_empty(), "still there");
        r.g.facts.inside = false;
        r.go([at[0] + 80.0, at[1], at[2]]);
        r.pass(1_000);
        assert_eq!(r.done, [Deed::Robbed { target: Target::Shop, place, haul: 450 }]);
    }

    #[test]
    fn the_police_come_for_a_robbery_until_its_chase_is_over() {
        let (_, at) = a_place(Kind::Jeweller);
        let mut r = Run::new();
        r.g.facts.threat = true;
        r.pass(5_000);
        assert!(!r.d.police(), "in the street");
        r.go(at);
        r.g.facts.inside = true;
        r.pass(500);
        assert!(r.d.police(), "before it counts as one");
        r.pass(1_500);
        (r.g.facts.stars, r.g.facts.threat) = (2, false);
        r.pass(3_000);
        r.g.facts.inside = false;
        r.go([at[0] + 400.0, at[1], at[2]]);
        r.pass(300_000);
        assert!(r.d.police(), "the chase goes on");
        r.g.facts.stars = 0;
        r.pass(5_000);
        assert!(!r.d.police() && r.done.len() == 2, "{:?}", r.done);
        // One given up without anybody called, and one that ends in death.
        for stars in [0, 3] {
            r.go(at);
            (r.g.facts.inside, r.g.facts.threat) = (true, true);
            r.pass(2_000);
            (r.g.facts.threat, r.g.facts.stars) = (false, stars);
            r.pass(1_000);
            assert!(r.d.police());
            r.g.dead = stars > 0;
            r.pass(if stars > 0 { 500 } else { POLICE_MS + 500 });
            assert!(!r.d.police(), "{stars}");
            r.go([at[0] + 400.0, at[1], at[2]]);
            r.pass(3_000);
        }
    }

    #[test]
    fn a_weapon_shown_is_not_a_robbery() {
        let (_, at) = a_place(Kind::Bank);
        let run = |threat_ms, inside, stars| {
            let mut r = Run::new();
            r.go(at);
            (r.g.facts.inside, r.g.facts.threat) = (inside, true);
            r.pass(threat_ms);
            r.g.facts.threat = false;
            r.g.facts.stars = stars;
            r.pass(1_000);
            r.go([at[0] + 80.0, at[1], at[2]]);
            r.pass(1_000);
            r.done.len()
        };
        assert_eq!(run(3_000, true, 0), 0, "nothing taken, nobody called");
        assert_eq!(run(3_000, true, 2), 1, "the alarm");
        assert_eq!(run(300, true, 2), 0, "a moment");
        assert_eq!(run(3_000, false, 2), 0, "in the street");
    }
}
