//! What an administrator's own body can do, asked for in their panel ([`crate::admin`]): fly
//! through everything, go to the point on the map, be neither hurt nor seen; and what is done to
//! the vehicle beside them. Here too what the server says an administrator did to this player:
//! their health back, or held where they are.
//!
//! The one rule of this file: a body is never left as it was flying. [`Powers::step`] runs every
//! frame, whatever the client is doing, says from one place what the body is to be ([`Want`]) and
//! undoes what it did as soon as that is no longer wanted: a death, a loading, the menu, an
//! interior, a new place from the server, the connection or the right lost. Who flies high when it
//! ends falls, and nothing hurts them until they stand.
//!
//! How the body flies is what FasterMP learned (its `noclip.rs` and `tp.rs`): the game's own
//! walking is kept from a body without collision, the ground is asked for before each step, a step
//! is short, and the ground under a point of the map is read from more than one height, twice.

use std::sync::{Mutex, MutexGuard};

use serde_json::Value;
use seventh_proto::phone::Call;
use seventh_proto::{ENTITY_VEHICLE, names};

use crate::cars::{Cars, DRIVER};
use crate::crowd::Kind;
use crate::engine::PedTask;
use crate::natives::{Entity, Game};
use crate::net::{CALL_ADMIN, Outgoing, Shared};

/// Feet to the middle of a body.
const BODY_M: f32 = 1.0;
/// How often the body is told again what it is to be: the game and the rest of the client undo it.
const GUARD_EVERY_MS: u64 = 250;
/// The keys said nothing for this long: none is held.
const HANDS_LAST_MS: u64 = 250;
/// Metres a second, the wheel goes from one to the next; and what Shift and Alt make of it.
const SPEEDS: [f32; 9] = [2.0, 5.0, 12.0, 30.0, 60.0, 120.0, 220.0, 350.0, 500.0];
const FIRST_SPEED: usize = 4;
const FAST: f32 = 3.0;
const SLOW: f32 = 0.25;
/// The longest step of one frame: a frame that took long is no leap. The ground is waited for at
/// the end of the flight ([`How::Land`]), not on the way.
const STEP_M: f32 = 40.0;
/// No further down nor up.
const HEIGHTS: (f32, f32) = (-60.0, 2_000.0);
/// From this high at least where the point of the map is, while flying.
const OVER_POINT_M: f32 = 200.0;

/// Where the ground under a point of the map is looked for from, and how long from each: from
/// 200 m it may take 4.5 s to come, above a taller hill it has to be from higher, and from close by
/// it is there at once.
const LOOKS: [f32; 3] = [200.0, 450.0, 80.0];
const LOOK_MS: u64 = 7_000;
const LOOKS_MS: u64 = 30_000;
/// Two readings this far apart agree before the body goes down.
const STEADY_MS: u64 = 400;
/// This close to the ground, the body is put on it.
const CLOSE_M: f32 = 3.0;
/// Nothing under the body: it was under the ground. Looked for from this much higher.
const ABOVE: [f32; 6] = [5.0, 20.0, 60.0, 200.0, 600.0, 1_500.0];
/// No ground anywhere for this long, as long as it takes to load where a fast flight ends: back
/// where it began.
const NO_GROUND_MS: u64 = 10_000;
/// Down, and still for this long; or falling for longer than any fall.
const CALM_MS: u64 = 400;
const FALL_MS: u64 = 60_000;
const BESIDE_M: f32 = 8.0;
/// Where a vehicle appears: this far ahead and over the ground, hidden while the game loads it.
const AHEAD_M: f32 = 5.0;
const OVER_GROUND_M: f32 = 0.7;
const NEW_MS: u64 = 1_800;
const MAKES_MS: u64 = 25_000;
const ANSWER_MS: u64 = 10_000;
const AGAIN_MS: u64 = 2_000;

/// What the panel asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// On, or off.
    Fly,
    God,
    Ghost,
    Heal,
    Waypoint,
    Repair,
    Upright,
    Remove,
    /// A thing of the inventory, or a weapon with its rounds.
    Give(u32),
    /// A vehicle of this model, the player at its wheel.
    Spawn(u64),
}

/// What the panel and the line at the bottom show of it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shown {
    pub flying: bool,
    pub god: bool,
    pub ghost: bool,
    /// On the way to the point of the map.
    pub going: bool,
    /// Metres a second.
    pub speed: f32,
    /// The game shows its cinematic view.
    pub cinema: bool,
}

/// What the player's hands ask of the flight.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hands {
    /// To the right, ahead, up: -1 to 1.
    pub go: [f32; 3],
    pub fast: bool,
    pub slow: bool,
    pub wheel: i32,
}

/// The keys of a flight are not the game's, which takes who flies for someone who went away and
/// shows them from its cinematic cameras. A push of the stick now and then says they are there: of
/// the left one, which moves a held body nowhere; of the right one too once that view came anyway.
#[derive(Debug, Default)]
pub struct Stir {
    since: u64,
    right_way: bool,
    both: bool,
}

const STIR_EVERY_MS: u64 = 3_000;
/// Pushed this long one way, then as long the other: what looks round is back where it was.
const STIR_MS: u64 = 60;

impl Stir {
    pub const fn new() -> Self {
        Stir { since: 0, right_way: false, both: false }
    }

    /// -1, 0 or 1: which way; and whether the right stick is pushed too.
    pub fn push(&mut self, flies: bool, cinema: bool, now: u64) -> (i8, bool) {
        if !flies {
            *self = Stir { both: self.both, ..Stir::default() };
            return (0, false);
        }
        self.both |= cinema && self.right_way;
        let past = now.saturating_sub(self.since);
        if self.since == 0 || past >= if cinema { 4 * STIR_MS } else { STIR_EVERY_MS } {
            (self.since, self.right_way) = (now.max(1), true);
            return (1, self.both);
        }
        (if past < STIR_MS { 1 } else if past < 2 * STIR_MS { -1 } else { 0 }, self.both)
    }
}

/// Between the panel's thread and the game's.
#[derive(Debug, Default)]
struct Board {
    orders: Vec<Order>,
    hands: Hands,
    hands_at: u64,
    shown: Shown,
    said: Option<(String, bool)>,
}

static BOARD: Mutex<Option<Board>> = Mutex::new(None);

fn board() -> MutexGuard<'static, Option<Board>> {
    BOARD.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn order(o: Order) {
    board().get_or_insert_default().orders.push(o);
}

pub(crate) fn shown() -> Shown {
    board().as_ref().map_or_else(Shown::default, |b| b.shown)
}

/// How the last thing went, once; whether it went well.
pub(crate) fn take_said() -> Option<(String, bool)> {
    board().as_mut()?.said.take()
}

/// From the keys, every poll while the player flies.
pub(crate) fn hands(h: Hands, now: u64) {
    let mut b = board();
    let b = b.get_or_insert_default();
    let wheel = b.hands.wheel + h.wheel;
    (b.hands, b.hands_at) = (Hands { wheel, ..h }, now);
}

/// What the tick knows of where the player is.
#[derive(Clone, Copy, Debug, Default)]
pub struct Here {
    /// The server says so.
    pub admin: bool,
    /// A loading or the menu: the body is not the player's.
    pub gone: bool,
    /// Something else puts the body somewhere.
    pub moved: bool,
    /// In an interior.
    pub inside: bool,
    /// Draws a base from above: the body is held by that, and not for the others to see.
    pub draws: bool,
}

/// What the keys and the panel said since the last frame.
#[derive(Clone, Debug, Default)]
pub struct Asked {
    pub orders: Vec<Order>,
    pub hands: Hands,
}

impl Asked {
    pub fn take(now: u64) -> Asked {
        let mut b = board();
        let Some(b) = b.as_mut() else { return Asked::default() };
        let wheel = std::mem::take(&mut b.hands.wheel);
        let fresh = now.saturating_sub(b.hands_at) < HANDS_LAST_MS;
        let hands = if fresh { Hands { wheel, ..b.hands } } else { Hands::default() };
        Asked { orders: std::mem::take(&mut b.orders), hands }
    }
}

/// What the body is to be.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Want {
    /// Unseen, without collision, in its place: it flies.
    held: bool,
    spared: bool,
    unseen: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum How {
    #[default]
    Free,
    /// `from`: where to go back to if there is no ground where it ends, and the way it faced.
    Fly { from: [f32; 4] },
    /// To a point of the map.
    Seek { to: [f32; 2], from: [f32; 4], since: u64, look: usize, look_since: u64, seen: Option<(f32, u64)> },
    /// Down again. `let_go`: the body falls or stands by itself since then; `calm`: still since.
    Land { from: [f32; 4], since: u64, back: bool, let_go: Option<u64>, calm: Option<u64> },
}

impl How {
    fn land(from: [f32; 4], now: u64) -> How {
        How::Land { from, since: now, back: false, let_go: None, calm: None }
    }

    /// The body is not its own.
    fn holds(&self) -> bool {
        matches!(self, How::Fly { .. } | How::Seek { .. } | How::Land { let_go: None, .. })
    }
}

/// A vehicle on its way.
#[derive(Debug)]
struct Making {
    model: u64,
    at: [f32; 4],
    since: u64,
    ticket: Option<u32>,
    made: Option<(Entity, u64)>,
}

#[derive(Debug, Default)]
pub struct Powers {
    making: Option<Making>,
    how: How,
    god: bool,
    ghost: bool,
    /// The body as it was last told to be.
    told: Option<(Entity, Want)>,
    guard_at: u64,
    last: u64,
    speed: Option<usize>,
    cinema: bool,
    /// Held in place by an administrator: what of theirs is.
    frozen: bool,
    stuck: Option<Entity>,
    stuck_at: u64,
    heal: bool,
    session: u32,
    /// The last word of the server's heard.
    heard: u64,
    said: Option<(String, bool)>,
    veil: Veil,
}

/// What the server was told of the player being shown to the others.
#[derive(Debug, Default)]
struct Veil {
    session: u32,
    hidden: bool,
    asked: Option<(u32, bool, u64)>,
    next: u64,
    /// A server that does not know how.
    cannot: bool,
    count: u32,
}

/// `v` metres further than `at` the way the hands push, seen from a camera that looks along
/// `rot` (pitch, roll, yaw).
fn towards(at: [f32; 3], rot: [f32; 3], go: [f32; 3], v: f32) -> [f32; 3] {
    let (ps, pc) = rot[0].sin_cos();
    let (ys, yc) = rot[2].sin_cos();
    let (ahead, right) = ([-ys * pc, yc * pc, ps], [yc, ys, 0.0]);
    let way = [0, 1, 2].map(|k| ahead[k] * go[1] + right[k] * go[0] + if k == 2 { go[2] } else { 0.0 });
    let len = way.iter().map(|w| w * w).sum::<f32>().sqrt();
    let part = if len > 1.0 { v / len } else { v };
    let mut to = [0, 1, 2].map(|k| at[k] + way[k] * part);
    to[2] = to[2].clamp(HEIGHTS.0.min(at[2]), HEIGHTS.1.max(at[2]));
    to
}

impl Powers {
    pub fn flies(&self) -> bool {
        matches!(self.how, How::Fly { .. })
    }

    /// Whether nothing hurts the player: another player's hits do not either.
    pub fn spares(&self) -> bool {
        self.god || self.how != How::Free
    }

    fn say(&mut self, text: &str, good: bool) {
        self.said = Some((text.into(), good));
    }

    fn want(&self) -> Want {
        let held = self.how.holds();
        Want { held, spared: self.spares(), unseen: self.ghost || held }
    }

    /// For the panel, after a step.
    pub fn show(&mut self) {
        let shown = Shown {
            flying: self.flies(),
            god: self.god,
            ghost: self.ghost,
            going: matches!(self.how, How::Seek { .. }),
            speed: SPEEDS[self.speed.unwrap_or(FIRST_SPEED)],
            cinema: self.cinema,
        };
        // Nobody ever asked for anything: nothing to say.
        let mut b = board();
        let Some(b) = b.as_mut() else { return };
        b.shown = shown;
        if let Some(said) = self.said.take() {
            b.said = Some(said);
        }
    }

    /// Once a frame, before the rest of the tick, wherever the player is.
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, g: &mut impl Game, now: u64, ped: Option<Entity>, net: &Shared, here: Here, asked: Asked, cars: &Cars, out: &mut Vec<Outgoing>) {
        let seconds = now.saturating_sub(std::mem::replace(&mut self.last, now)).min(100) as f32 / 1000.0;
        self.hear(net);
        if here.gone {
            self.drop_made(g);
            (self.how, self.god, self.ghost, self.frozen, self.heal) = Default::default();
            self.wear(g, now, None);
            self.hold(g, now, None);
            return self.veil.step(now, net, false, out);
        }
        // Between two bodies: what is wanted is told to the next one.
        let Some(ped) = ped else { return };
        let dead = g.is_dead(ped);
        if !here.admin {
            (self.god, self.ghost) = (false, false);
            self.come_down(now);
        }
        if dead {
            self.ghost = false;
        }
        if here.inside || here.draws {
            (self.god, self.ghost) = (false, false);
        }
        if dead || here.moved || here.inside || here.draws {
            self.how = How::Free;
        }
        if here.admin {
            for o in asked.orders {
                if dead || here.moved || here.draws {
                    self.say(if here.draws { "Quitte d'abord la création de la base." } else { "Attends un instant." }, false);
                } else {
                    self.obey(g, now, ped, o, net, here, cars);
                }
            }
        }
        if dead || here.moved || here.inside || here.draws || !here.admin {
            self.drop_made(g);
        }
        self.make(g, now, ped);
        if std::mem::take(&mut self.heal) && !dead {
            g.heal(ped, 1.0);
        }
        self.cinema = self.flies() && g.cinema();
        // First: a body still solid is not put into a wall.
        self.wear(g, now, Some(ped));
        match self.how {
            How::Free => {}
            How::Fly { .. } => self.fly(g, ped, seconds, asked.hands),
            How::Seek { .. } => self.seek(g, now, ped),
            How::Land { .. } => self.land(g, now, ped),
        }
        self.wear(g, now, Some(ped));
        let held = self.frozen && !here.moved && !here.draws && !dead && self.how == How::Free;
        self.hold(g, now, held.then_some(ped));
        self.veil.step(now, net, self.ghost || self.how.holds() || here.draws, out);
    }

    /// What the server says of its own: an administrator did it.
    fn hear(&mut self, net: &Shared) {
        if std::mem::replace(&mut self.session, net.session) != net.session {
            self.frozen = false;
        }
        for (seq, says) in net.admin.iter().filter(|(_, s)| s.number == CALL_ADMIN && s.ok) {
            if *seq <= self.heard {
                continue;
            }
            self.heard = *seq;
            let said: Value = serde_json::from_str(&says.body).unwrap_or_default();
            self.heal |= said["heal"] == true;
            if let Some(on) = said["freeze"].as_bool() {
                self.frozen = on;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn obey(&mut self, g: &mut impl Game, now: u64, ped: Entity, o: Order, net: &Shared, here: Here, cars: &Cars) {
        match o {
            Order::Fly if matches!(self.how, How::Fly { .. } | How::Seek { .. }) => self.come_down(now),
            Order::Fly | Order::Waypoint | Order::God | Order::Ghost if here.inside => self.say("Sors d'abord du logement.", false),
            Order::God => self.god = !self.god,
            Order::Ghost => self.ghost = !self.ghost,
            Order::Heal => {
                g.heal(ped, 1.0);
                self.say("Tu as toute ta santé.", true);
            }
            Order::Fly | Order::Waypoint if g.vehicle_of(ped).is_some() => self.say("Descends d'abord du véhicule.", false),
            Order::Fly => {
                let Some(from) = self.begins(g, ped) else { return };
                g.clear_tasks(ped);
                self.how = How::Fly { from };
            }
            Order::Waypoint => {
                let Some(to) = g.waypoint() else { return self.say("Pose d'abord un point sur la carte.", false) };
                let (Some(from), Some(at)) = (self.begins(g, ped), g.coords(ped)) else { return };
                if let How::Fly { .. } = self.how {
                    let high = [to[0], to[1], at[2].max(OVER_POINT_M)];
                    g.want_ground(high);
                    return g.set_coords_no_offset(ped, high);
                }
                g.clear_tasks(ped);
                self.how = How::Seek { to, from, since: now, look: 0, look_since: now, seen: None };
            }
            Order::Give(item) => {
                let text = give(g, ped, item);
                self.say(&text.0, text.1);
            }
            Order::Spawn(_) if here.inside => self.say("Sors d'abord du logement.", false),
            Order::Spawn(_) if self.how != How::Free => self.say("Arrête d'abord ton vol.", false),
            Order::Spawn(_) if g.vehicle_of(ped).is_some() => self.say("Descends d'abord du véhicule.", false),
            Order::Spawn(_) if self.making.is_some() => self.say("Le précédent arrive encore.", false),
            Order::Spawn(model) => {
                let (Some(at), Some(way)) = (g.coords(ped), g.heading(ped)) else { return self.say("Attends un instant.", false) };
                let (s, c) = way.to_radians().sin_cos();
                let at = [at[0] - s * AHEAD_M, at[1] + c * AHEAD_M, at[2] - BODY_M + OVER_GROUND_M, way];
                self.making = Some(Making { model, at, since: now, ticket: None, made: None });
                self.say("Ton véhicule arrive…", true);
            }
            Order::Repair | Order::Upright | Order::Remove => match vehicle(g, ped, net, cars) {
                Err(why) => self.say(why, false),
                Ok(v) => {
                    let text = match o {
                        Order::Repair => {
                            g.repair(v);
                            "Véhicule réparé."
                        }
                        Order::Upright => {
                            g.upright(v);
                            "Véhicule remis sur ses roues."
                        }
                        _ => {
                            g.delete_vehicle(v);
                            "Véhicule supprimé."
                        }
                    };
                    self.say(text, true);
                }
            },
        }
    }

    fn drop_made(&mut self, g: &mut impl Game) {
        if let Some(Making { made: Some((car, _)), .. }) = self.making.take() {
            g.delete_vehicle(car);
        }
    }

    fn make(&mut self, g: &mut impl Game, now: u64, ped: Entity) {
        let Some(m) = &mut self.making else { return };
        if m.made.is_none() && m.ticket.is_none() && g.request_model(m.model) {
            m.ticket = g.start_vehicle(m.model, [m.at[0], m.at[1], m.at[2]], m.at[3]);
        }
        let mut failed = now.saturating_sub(m.since) >= MAKES_MS;
        if let Some(t) = m.ticket.filter(|_| m.made.is_none()) {
            match g.poll_ped(t) {
                PedTask::Waiting => {}
                PedTask::Refused => failed = true,
                PedTask::Done(car) => {
                    g.keep_vehicle(car, false);
                    g.hide_vehicle(car, true);
                    m.made = Some((car, now));
                }
            }
        }
        if failed {
            tracing::warn!("online: admin: vehicle {:#018x} was not made", m.model);
            self.drop_made(g);
            self.say("Ce véhicule n'a pas pu apparaître.", false);
        } else if let Some((car, _)) = m.made.filter(|m| now >= m.1 + NEW_MS) {
            g.hide_vehicle(car, false);
            g.put_in_seat(ped, car, DRIVER.into());
            g.engine_on(car);
            let name = seventh_house::vehicles::name(m.model);
            tracing::info!("online: admin: {name} is made");
            self.making = None;
            self.say(&format!("{name} : tu es au volant."), true);
        }
    }

    /// Where a flight that begins now goes back to if there is no ground where it ends: here, or
    /// where the one it goes on from began.
    fn begins(&self, g: &mut impl Game, ped: Entity) -> Option<[f32; 4]> {
        match self.how {
            How::Fly { from } | How::Seek { from, .. } | How::Land { from, let_go: None, .. } => Some(from),
            _ => g.coords(ped).map(|p| [p[0], p[1], p[2], g.heading(ped).unwrap_or(0.0)]),
        }
    }

    fn come_down(&mut self, now: u64) {
        if let How::Fly { from } | How::Seek { from, .. } = self.how {
            self.how = How::land(from, now);
        }
    }

    fn fly(&mut self, g: &mut impl Game, ped: Entity, seconds: f32, hands: Hands) {
        g.keep_still();
        let speed = self.speed.get_or_insert(FIRST_SPEED);
        *speed = speed.saturating_add_signed(hands.wheel as isize).min(SPEEDS.len() - 1);
        let v = SPEEDS[*speed] * if hands.fast { FAST } else { 1.0 } * if hands.slow { SLOW } else { 1.0 };
        let (Some(at), Some((_, rot))) = (g.coords(ped), g.view()) else { return };
        if !rot.iter().all(|r| r.is_finite()) {
            return;
        }
        let to = towards(at, rot, hands.go, (v * seconds).min(STEP_M));
        if to != at {
            g.want_ground(to);
            g.set_velocity(ped, [0.0; 3]);
            g.set_coords_no_offset(ped, to);
            g.set_heading(ped, rot[2]);
        }
    }

    fn seek(&mut self, g: &mut impl Game, now: u64, ped: Entity) {
        let How::Seek { to, from, since, look, look_since, seen } = &mut self.how else { return };
        g.keep_still();
        let high = [to[0], to[1], LOOKS[*look % LOOKS.len()]];
        if g.coords(ped).is_none_or(|p| (0..3).any(|k| (p[k] - high[k]).abs() > 1.0)) {
            g.set_velocity(ped, [0.0; 3]);
            g.set_coords_no_offset(ped, high);
        }
        g.want_ground(high);
        let ground = g.ground(high);
        match (ground, *seen) {
            (Some(z), Some((was, at))) if (z - was).abs() < 0.5 => {
                if now.saturating_sub(at) >= STEADY_MS {
                    // The sea's floor is no place to stand.
                    g.set_coords_no_offset(ped, [to[0], to[1], z.max(0.0) + BODY_M]);
                    self.how = How::land(*from, now);
                    self.say("Te voilà au point GPS.", true);
                    return;
                }
            }
            (z, _) => *seen = z.map(|z| (z, now)),
        }
        if now.saturating_sub(*since) >= LOOKS_MS {
            let from = *from;
            g.set_coords_no_offset(ped, xyz(from));
            self.how = How::land(from, now);
            self.say("Le sol n'est pas apparu là-bas : te revoilà au départ.", false);
        } else if now.saturating_sub(*look_since) >= LOOK_MS {
            (*look, *look_since, *seen) = (*look + 1, now, None);
        }
    }

    fn land(&mut self, g: &mut impl Game, now: u64, ped: Entity) {
        let How::Land { from, since, back, let_go, calm } = &mut self.how else { return };
        let Some(at) = g.coords(ped) else { return };
        let Some(since_go) = *let_go else {
            g.keep_still();
            g.set_velocity(ped, [0.0; 3]);
            g.want_ground(at);
            let ground = match g.ground([at[0], at[1], at[2] + 0.5]) {
                // From higher it falls from where it is.
                Some(z) if at[2] - BODY_M - z > CLOSE_M => Some(at[2] - BODY_M),
                Some(z) => Some(z),
                None => ABOVE.iter().find_map(|up| g.ground([at[0], at[1], at[2] + up])),
            };
            if let Some(z) = ground {
                g.set_coords_no_offset(ped, [at[0], at[1], z + BODY_M]);
                *let_go = Some(now);
            } else if now.saturating_sub(*since) >= NO_GROUND_MS {
                // Where they walked before there is a ground, seen or not.
                if std::mem::replace(back, true) {
                    *let_go = Some(now);
                } else {
                    *since = now;
                    g.set_coords_no_offset(ped, xyz(*from));
                    g.set_heading(ped, from[3]);
                }
            }
            return;
        };
        if at[2] < HEIGHTS.0 * 2.0 {
            tracing::warn!("online: fell under the ground after a flight: back where it began");
            let from = *from;
            g.set_coords_no_offset(ped, xyz(from));
            self.how = How::Land { from, since: now, back: true, let_go: None, calm: None };
            return;
        }
        let still = g.velocity(ped).is_none_or(|v| v.iter().map(|v| v * v).sum::<f32>() < 1.0);
        if !still {
            *calm = None;
        }
        let stands = still && now.saturating_sub(*calm.get_or_insert(now)) >= CALM_MS;
        if stands || now.saturating_sub(since_go) >= FALL_MS || g.vehicle_of(ped).is_some() {
            self.how = How::Free;
        }
    }

    /// The body as it is wanted; `None`: whatever it was told is undone.
    fn wear(&mut self, g: &mut impl Game, now: u64, ped: Option<Entity>) {
        let want = self.want();
        if let Some((body, was)) = self.told.filter(|t| Some(t.0) != ped) {
            self.told = None;
            if g.entity_exists(body) {
                undress(g, body, was, Want::default());
            }
        }
        let Some(ped) = ped else { return };
        let was = self.told.map_or_else(Want::default, |t| t.1);
        if want == was && (want == Want::default() || now < self.guard_at) {
            return;
        }
        self.guard_at = now + GUARD_EVERY_MS;
        undress(g, ped, was, want);
        if want.held {
            g.hide_body(ped, true);
        }
        if want.spared {
            g.spare(ped, true);
        }
        if want.unseen && !want.held {
            g.show(ped, false);
        }
        self.told = (want != Want::default()).then_some((ped, want));
    }

    /// Held in place by an administrator, at the wheel with the vehicle.
    fn hold(&mut self, g: &mut impl Game, now: u64, ped: Option<Entity>) {
        let what = ped.and_then(|ped| {
            g.keep_still();
            match g.vehicle_of(ped) {
                Some(v) => (g.in_seat(v, DRIVER as i32) == Some(ped)).then_some(v),
                None => Some(ped),
            }
        });
        if self.stuck != what {
            if let Some(e) = self.stuck.take().filter(|&e| g.entity_exists(e)) {
                g.freeze(e, false);
            }
        } else if now < self.stuck_at {
            return;
        }
        if let Some(e) = what {
            g.freeze(e, true);
            self.stuck_at = now + GUARD_EVERY_MS;
        }
        self.stuck = what;
    }
}

/// What was told and is wanted no more.
fn undress(g: &mut impl Game, ped: Entity, was: Want, want: Want) {
    if was.held && !want.held {
        g.hide_body(ped, false);
    }
    if was.spared && !want.spared {
        g.spare(ped, false);
    }
    if was.unseen && !want.unseen && !was.held {
        g.show(ped, true);
    }
}

fn xyz(at: [f32; 4]) -> [f32; 3] {
    [at[0], at[1], at[2]]
}

/// One more of a thing, or a weapon and its rounds: what to say of it. The things of the character
/// ([`crate::things`]) see it as anything found, and the server keeps it.
fn give(g: &mut impl Game, ped: Entity, item: u32) -> (String, bool) {
    if seventh_proto::things::weapons().any(|w| w == item) {
        let name = names::weapon(item).name;
        if !g.has_weapon(ped, item) {
            g.give_weapon(ped, item, 1);
        }
        if let Some((has, most)) = g.rounds(ped, item)
            && has < most
        {
            g.raise_rounds(ped, item, most);
        }
        return (format!("{name} : c'est à toi."), true);
    }
    let name = names::item(item).map_or("Objet", |n| n.name);
    let Some(bag) = g.belongings() else { return ("L'inventaire ne répond pas.".into(), false) };
    let (slot, has) = bag.stacks.iter().find(|s| s.0 == item).map_or((0, 0), |s| (s.1, s.2.max(0)));
    if g.set_stack(item, slot, (has + 1).min(u32::MAX as i64) as u32) {
        (format!("{name} : tu en as {}.", has + 1), true)
    } else {
        (format!("{name} : le jeu ne le donne pas."), false)
    }
}

/// The one the player sits in, or the closest; none that is another player's or that one sits in.
fn vehicle(g: &mut impl Game, ped: Entity, net: &Shared, cars: &Cars) -> Result<Entity, &'static str> {
    let v = match g.vehicle_of(ped) {
        Some(v) => v,
        None => {
            let at = g.coords(ped).ok_or("Attends un instant.")?;
            let far = |p: [f32; 3]| (0..3).map(|k| (p[k] - at[k]).powi(2)).sum::<f32>();
            let near = g.streets(at, BESIDE_M).unwrap_or_default();
            let near = near.iter().filter(|n| n.kind == Kind::Vehicle && far(n.pos) <= BESIDE_M * BESIDE_M);
            near.min_by(|a, b| far(a.pos).total_cmp(&far(b.pos))).map(|n| n.handle).ok_or("Aucun véhicule à côté de toi.")?
        }
    };
    let is = |net: u16| cars.handle(net) == Some(v);
    if net.remotes.values().any(|r| r.seat.is_some_and(|s| is(s.0))) {
        return Err("Un joueur est dedans.");
    }
    if net.remotes.values().any(|r| r.kind == ENTITY_VEHICLE && Some(r.owner) != net.my_id && is(r.net)) {
        return Err("Ce véhicule appartient à un autre joueur.");
    }
    Ok(v)
}

impl Veil {
    fn step(&mut self, now: u64, net: &Shared, want: bool, out: &mut Vec<Outgoing>) {
        if self.session != net.session {
            *self = Veil { session: net.session, count: self.count, ..Veil::default() };
        }
        if !net.state.is_welcomed() || net.choosing() {
            return;
        }
        if let Some((number, on, until)) = self.asked {
            match net.admin.iter().rfind(|(_, s)| s.number == number) {
                Some((_, s)) if s.ok => (self.hidden, self.asked) = (on, None),
                Some((_, s)) => {
                    self.cannot = s.body == "unknown route";
                    (self.asked, self.next) = (None, now + AGAIN_MS);
                }
                None if now >= until => self.asked = None,
                None => {}
            }
        }
        if self.asked.is_none() && self.hidden != want && !self.cannot && now >= self.next {
            // Above those of the panel.
            const MINE: u32 = 0x0800_0000;
            self.count = (self.count + 1) % MINE;
            let number = CALL_ADMIN + MINE + self.count;
            self.asked = Some((number, want, now + ANSWER_MS));
            out.push(Outgoing::Call(Call { number, route: "admin.hide".into(), body: want.to_string() }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::{ConnState, RemoteView};
    use crate::remotes::fake::FakeGame;
    use seventh_proto::ENTITY_PLAYER;
    use seventh_proto::phone::Says;

    const ME: Entity = [0x5EED, 1];
    const CAR: Entity = [77, 0];
    const FREE: Here = Here { admin: true, gone: false, moved: false, inside: false, draws: false };

    struct Rig {
        p: Powers,
        g: FakeGame,
        net: Shared,
        cars: Cars,
        here: Here,
        hands: Hands,
        now: u64,
        out: Vec<Outgoing>,
    }

    impl Rig {
        fn new() -> Rig {
            let mut net = Shared::new("Ana");
            (net.state, net.my_id, net.session) = (ConnState::Welcomed { id: 7 }, Some(7), 1);
            let mut g = FakeGame::in_world();
            g.ground = Some(9.0);
            g.health.insert(ME, (200, 200));
            // Looking north.
            g.view = Some(([0.0; 3], [0.0; 3]));
            Rig { p: Powers::default(), g, net, cars: Cars::default(), here: FREE, hands: Hands::default(), now: 1_000, out: Vec::new() }
        }

        fn ask(&mut self, orders: &[Order]) {
            self.now += 16;
            let asked = Asked { orders: orders.to_vec(), hands: self.hands };
            let ped = self.g.player;
            self.p.step(&mut self.g, self.now, ped, &self.net, self.here, asked, &self.cars, &mut self.out);
        }

        fn run(&mut self, ms: u64) {
            (0..ms.div_ceil(16)).for_each(|_| self.ask(&[]));
        }

        /// Nothing of what a flight does is left on the body.
        fn is_theirs(&self) -> bool {
            self.g.unseen_peds.is_empty() && self.g.frozen.is_empty() && self.g.spared.is_empty()
        }

        fn at(&self) -> [f32; 3] {
            self.g.coords[&ME]
        }

        fn said(&mut self) -> (String, bool) {
            self.p.said.take().expect("nothing said")
        }

        /// The server's word: the answer to the last question, or its own.
        fn says(&mut self, number: u32, ok: bool, body: &str) {
            self.net.hear_admin(Says { number, ok, body: body.into() });
        }

        fn asked_to_hide(&mut self) -> Option<(u32, bool)> {
            self.out.drain(..).find_map(|o| match o {
                Outgoing::Call(c) if c.route == "admin.hide" => Some((c.number, c.body == "true")),
                _ => None,
            })
        }
    }

    #[test]
    fn a_vehicle_comes_ahead_with_the_player_at_its_wheel() {
        let mut r = Rig::new();
        r.g.coords.insert(ME, [100.0, 200.0, 10.0]);
        let model = 0x9132_b1fa_6b15_6c7c;
        r.g.loaded_models.insert(model);
        r.ask(&[Order::Spawn(model)]);
        assert!(r.said().1);
        r.ask(&[Order::Spawn(model)]);
        assert!(!r.said().1, "one at a time");
        r.run(NEW_MS + 500);
        assert!(r.said().0.starts_with("Emerus"));
        let car = r.g.vehicle_of(ME).expect("at its wheel");
        let at = r.g.coords[&car];
        assert!((at[0] - 100.0).hypot(at[1] - 200.0) <= AHEAD_M + 0.1 && (at[2] - 9.7).abs() < 0.01, "{at:?}");
        // Not from another one, nor from the sky, nor indoors.
        r.ask(&[Order::Spawn(model)]);
        assert!(!r.said().1);
        let mut r = Rig::new();
        r.g.loaded_models.insert(model);
        r.here.inside = true;
        r.ask(&[Order::Spawn(model)]);
        assert!(!r.said().1 && r.p.making.is_none());
        // The world goes away meanwhile: nothing is left behind.
        r.here.inside = false;
        r.ask(&[Order::Spawn(model)]);
        r.run(500);
        let (car, _) = r.p.making.as_ref().unwrap().made.unwrap();
        r.here.gone = true;
        r.run(100);
        assert!(r.p.making.is_none() && r.g.deleted.contains(&car));
    }

    #[test]
    fn a_thing_is_given_one_at_a_time_and_a_weapon_with_its_rounds() {
        let mut r = Rig::new();
        let kit = 0xD280_1C3F;
        r.ask(&[Order::Give(kit)]);
        assert!(!r.said().1, "no inventory yet");
        r.g.bag = Some(crate::bag::Bag::default());
        for n in 1..=2 {
            r.ask(&[Order::Give(kit)]);
            assert_eq!(r.said(), (format!("Trousse de soins : tu en as {n}."), true));
        }
        assert_eq!(r.g.belongings().unwrap().stacks.iter().find(|s| s.0 == kit).map(|s| s.2), Some(2));
        r.ask(&[Order::Give(0x29E4_8687)]);
        assert!(r.said().0.starts_with("Batte") && r.g.has_weapon(ME, 0x29E4_8687));
        r.here.admin = false;
        r.ask(&[Order::Give(kit)]);
        assert!(r.p.said.is_none(), "for nobody else");
    }

    #[test]
    fn one_flies_where_they_look_and_comes_down_unhurt() {
        let mut r = Rig::new();
        r.ask(&[Order::Fly]);
        assert!(r.g.unseen_peds.contains(&ME) && r.g.frozen.contains(&ME) && r.g.spared.contains(&ME));
        r.hands.go = [0.0, 1.0, 0.0];
        r.run(1_000);
        let [x, y, z] = r.at();
        assert!(x.abs() < 0.01 && (56.0..62.0).contains(&y) && z == 10.0, "a second north: {:?}", r.at());
        // Up, faster by the wheel and by Shift; a frame that took long is no leap.
        r.hands = Hands { go: [0.0, 0.0, 1.0], fast: true, slow: false, wheel: 20 };
        r.run(160);
        let fastest = 10.0 + 0.16 * SPEEDS[SPEEDS.len() - 1] * FAST;
        assert!((r.at()[2] - fastest).abs() < 0.1, "{:?}", r.at());
        r.now += 500;
        r.run(16);
        assert!((r.at()[2] - fastest - STEP_M).abs() < 0.1, "{:?}", r.at());
        r.hands = Hands { go: [0.0, 0.0, 1.0], ..Hands::default() };
        r.run(320);
        let high = r.at()[2];
        assert!(r.g.stills > 60, "the game's own keys do nothing");
        // Nothing held: in place.
        r.hands = Hands::default();
        let before = r.g.set_coords;
        r.run(500);
        assert_eq!((r.at()[2], r.g.set_coords), (high, before));
        // The end: solid at once, spared until they stand.
        r.g.velocities.insert(ME, [0.0, 0.0, -9.0]);
        r.ask(&[Order::Fly]);
        assert!(r.g.unseen_peds.is_empty() && r.g.frozen.is_empty());
        r.g.velocities.insert(ME, [0.0, 0.0, -9.0]);
        r.run(5_000);
        assert!(r.g.spared.contains(&ME) && r.p.spares(), "still falling");
        r.g.coords.insert(ME, [0.0, 12.0, 10.0]);
        r.g.velocities.insert(ME, [0.0; 3]);
        r.run(1_000);
        assert!(r.is_theirs() && !r.p.spares());
    }

    #[test]
    fn who_flies_is_not_taken_for_someone_who_went_away() {
        let pushes = |s: &mut Stir, cinema: bool, from: u64, ms: u64| (from..from + ms).step_by(10).map(|t| s.push(true, cinema, t)).collect::<Vec<_>>();
        let mut s = Stir::default();
        assert_eq!(s.push(false, true, 5), (0, false), "nobody flies");
        let quiet = pushes(&mut s, false, 10, 30_000);
        assert!(quiet.iter().all(|p| !p.1), "the view does not move");
        let (one, other) = (quiet.iter().filter(|p| p.0 == 1).count(), quiet.iter().filter(|p| p.0 == -1).count());
        assert_eq!((one, other), (60, 60), "ten times in thirty seconds, as long each way");
        // It came all the same: the view is pushed at once, and from now on.
        let seen = pushes(&mut s, true, 30_010, 500);
        assert!(seen.iter().filter(|p| p.0 != 0).all(|p| p.1) && seen.iter().any(|p| p.0 == 1));
        assert!(pushes(&mut s, false, 31_000, 6_000).iter().any(|p| *p == (1, true)));
        // And only a flight asks the game.
        let mut r = Rig::new();
        r.g.cinema = true;
        r.run(100);
        r.p.show();
        assert!(!shown().cinema);
        r.ask(&[Order::Fly]);
        r.p.show();
        assert!(r.p.cinema);
    }

    #[test]
    fn under_the_ground_one_is_put_on_it_or_back_where_the_flight_began() {
        let mut r = Rig::new();
        r.ask(&[Order::Fly]);
        r.g.coords.insert(ME, [50.0, 0.0, -30.0]);
        r.g.ground = Some(12.0);
        r.ask(&[Order::Fly]);
        assert_eq!(r.at(), [50.0, 0.0, 13.0]);
        r.run(1_000);
        assert!(r.is_theirs());

        // No ground at all there: held, then back.
        r.ask(&[Order::Fly]);
        r.g.coords.insert(ME, [900.0, 0.0, 300.0]);
        r.g.ground = None;
        r.ask(&[Order::Fly]);
        r.run(NO_GROUND_MS / 2);
        assert!(r.g.frozen.contains(&ME) && r.at()[0] == 900.0);
        r.run(NO_GROUND_MS / 2 + 100);
        assert_eq!(r.at(), [50.0, 0.0, 13.0]);
        r.run(NO_GROUND_MS + 1_000);
        assert!(r.is_theirs());
    }

    #[test]
    fn whatever_ends_a_flight_gives_the_body_back() {
        let ends: [(&str, fn(&mut Rig)); 6] = [
            ("death", |r| r.g.dead = true),
            ("a loading or the menu", |r| r.here.gone = true),
            ("a place from the server", |r| r.here.moved = true),
            ("an interior", |r| r.here.inside = true),
            ("the connection or the right lost", |r| r.here.admin = false),
            ("the key again", |r| r.ask(&[Order::Fly])),
        ];
        for (how, end) in ends {
            for start in [Order::Fly, Order::Waypoint] {
                let mut r = Rig::new();
                r.g.waypoint = Some([400.0, 500.0]);
                r.ask(&[start]);
                r.run(300);
                assert!(!r.is_theirs());
                end(&mut r);
                r.run(LOOKS_MS + 1_000);
                assert!(r.is_theirs(), "{how}, from {start:?}");
                assert_eq!(r.p.how, How::Free);
            }
        }
        // Another body: the one before is let go, the new one flies.
        let mut r = Rig::new();
        r.ask(&[Order::Fly]);
        let other = [0xF00D, 2];
        r.g.existing.insert(other);
        r.g.coords.insert(other, [0.0, 0.0, 10.0]);
        r.g.player = Some(other);
        r.ask(&[]);
        assert!(!r.g.frozen.contains(&ME) && r.g.frozen.contains(&other));
    }

    #[test]
    fn neither_hurt_nor_seen_until_it_is_taken_back() {
        let mut r = Rig::new();
        r.ask(&[Order::God, Order::Ghost]);
        assert!(r.g.spared.contains(&ME) && r.g.unseen_peds.contains(&ME) && r.g.frozen.is_empty());
        // The game or the client undid it.
        r.g.spared.clear();
        r.g.unseen_peds.clear();
        r.run(GUARD_EVERY_MS + 20);
        assert!(r.p.spares() && r.g.spared.contains(&ME) && r.g.unseen_peds.contains(&ME));
        // A flight in between changes nothing of it.
        r.ask(&[Order::Fly]);
        r.ask(&[Order::Fly]);
        r.run(1_000);
        assert!(r.g.spared.contains(&ME) && r.g.unseen_peds.contains(&ME) && r.g.frozen.is_empty());
        // Nor a teleport of the server's.
        r.here.moved = true;
        r.run(100);
        r.here.moved = false;
        assert!(r.g.unseen_peds.contains(&ME));
        r.ask(&[Order::God, Order::Ghost]);
        assert!(r.is_theirs() && !r.p.spares());
        // The right lost takes both.
        r.ask(&[Order::God, Order::Ghost]);
        r.here.admin = false;
        r.ask(&[Order::God]);
        assert!(r.is_theirs());
    }

    #[test]
    fn the_point_of_the_map_is_reached_on_its_ground() {
        let mut r = Rig::new();
        r.ask(&[Order::Waypoint]);
        assert_eq!(r.said(), ("Pose d'abord un point sur la carte.".into(), false));
        r.g.waypoint = Some([400.0, 500.0]);
        r.g.ground = None;
        r.ask(&[Order::Waypoint]);
        assert_eq!(r.at(), [400.0, 500.0, LOOKS[0]]);
        r.run(LOOK_MS + 100);
        assert_eq!(r.at()[2], LOOKS[1], "from higher");
        r.g.ground = Some(42.0);
        r.run(100);
        assert_eq!(r.at()[2], LOOKS[1], "not on the first word");
        r.run(STEADY_MS + 100);
        assert_eq!((r.at(), r.said().1), ([400.0, 500.0, 43.0], true));
        r.run(1_000);
        assert!(r.is_theirs());
        // In the sea: on the water, not on its floor.
        r.g.ground = Some(-80.0);
        r.ask(&[Order::Waypoint]);
        r.run(STEADY_MS + 100);
        assert_eq!(r.at()[2], BODY_M);
        r.run(1_000);

        // Never a ground: back.
        r.g.ground = None;
        let from = r.at();
        r.ask(&[Order::Waypoint]);
        r.run(LOOKS_MS + 100);
        assert!(r.at() == from && !r.said().1);
        r.g.ground = Some(0.0);
        r.run(1_000);
        assert!(r.is_theirs());

        // Flying: over it, and flying on. At a wheel: neither.
        r.ask(&[Order::Fly]);
        r.g.coords.insert(ME, [0.0, 0.0, 30.0]);
        r.ask(&[Order::Waypoint]);
        assert_eq!((r.at(), matches!(r.p.how, How::Fly { .. })), ([400.0, 500.0, OVER_POINT_M], true));
        r.here.gone = true;
        r.ask(&[]);
        r.here.gone = false;
        r.g.seated.insert(ME, (CAR, DRIVER as i32));
        for o in [Order::Waypoint, Order::Fly] {
            r.ask(&[o]);
            assert_eq!(r.said().0, "Descends d'abord du véhicule.");
        }
        assert!(r.is_theirs());
    }

    #[test]
    fn the_server_is_told_to_show_the_player_to_nobody_and_then_again() {
        let mut r = Rig::new();
        r.run(100);
        assert_eq!(r.asked_to_hide(), None);
        r.ask(&[Order::Fly]);
        let (number, on) = r.asked_to_hide().unwrap();
        assert!(on && number != CALL_ADMIN && (CALL_ADMIN..crate::net::ASK_PHONE).contains(&number));
        r.run(100);
        assert_eq!(r.asked_to_hide(), None, "once");
        r.says(number, true, "{}");
        r.ask(&[Order::Fly]);
        assert_eq!(r.asked_to_hide().map(|a| a.1), Some(false));
        // Another session knows nothing of it.
        r.ask(&[Order::Ghost]);
        r.out.clear();
        r.net.session = 2;
        r.ask(&[]);
        let (number, on) = r.asked_to_hide().unwrap();
        assert!(on);
        // A server from before.
        r.says(number, false, "unknown route");
        r.run(AGAIN_MS * 3);
        assert_eq!(r.asked_to_hide(), None);
    }

    #[test]
    fn what_an_administrator_does_to_a_player_is_done_here() {
        let mut r = Rig::new();
        r.here.admin = false;
        r.g.facts.health = Some(0.2);
        r.says(CALL_ADMIN, true, r#"{"heal":true}"#);
        r.says(CALL_ADMIN, true, r#"{"freeze":true}"#);
        r.ask(&[]);
        assert!(r.g.facts.health == Some(1.0) && r.g.frozen.contains(&ME) && r.g.stills == 1);
        assert!(r.g.spared.is_empty() && r.g.unseen_peds.is_empty());
        // Undone by something else: done again.
        r.g.frozen.clear();
        r.run(GUARD_EVERY_MS + 20);
        assert!(r.g.frozen.contains(&ME));
        // At a wheel: the car.
        r.g.seated.insert(ME, (CAR, DRIVER as i32));
        r.g.existing.insert(CAR);
        r.ask(&[]);
        assert!(r.g.frozen.contains(&CAR) && !r.g.frozen.contains(&ME));
        r.says(CALL_ADMIN, true, r#"{"freeze":false}"#);
        r.ask(&[]);
        assert!(r.is_theirs());
        // Nobody stays held once the server is another.
        r.says(CALL_ADMIN, true, r#"{"freeze":true}"#);
        r.ask(&[]);
        r.net.session += 1;
        r.ask(&[]);
        assert!(r.is_theirs());
    }

    #[test]
    fn only_a_vehicle_no_other_player_has_is_touched() {
        let mut r = Rig::new();
        r.ask(&[Order::Repair]);
        assert_eq!(r.said(), ("Aucun véhicule à côté de toi.".into(), false));
        let near = |at: f32, handle: Entity| crate::crowd::Near { handle, pos: [at, 0.0, 10.0], ..crate::street::tests::a_car() };
        let far = [78, 0];
        r.g.street = vec![near(6.0, far), near(3.0, CAR)];
        r.ask(&[Order::Remove]);
        assert_eq!((r.g.deleted.clone(), r.said().1), (vec![CAR], true));
        r.g.street = vec![near(BESIDE_M + 1.0, far)];
        r.ask(&[Order::Upright]);
        assert!(!r.said().1, "too far");

        // The car of another, then ours with another in it.
        let view = |net: u16, owner: u16, kind: u8, seat| RemoteView {
            net, owner, kind, seat, name: "Bob".into(), look: None, level: None, manner: Default::default(), model: None, way: None,
            condition: None, paint: None, tow: None, dead: false, timeline: Default::default(), last_rx: 0,
        };
        r.cars = Cars::with_copy(5, CAR);
        r.g.seated.insert(ME, (CAR, DRIVER as i32));
        r.net.remotes.insert(5, view(5, 3, ENTITY_VEHICLE, None));
        r.ask(&[Order::Remove]);
        assert_eq!(r.said().0, "Ce véhicule appartient à un autre joueur.");
        r.net.remotes.clear();
        r.net.remotes.insert(3, view(3, 3, ENTITY_PLAYER, Some((5, 0))));
        r.ask(&[Order::Remove]);
        assert_eq!(r.said().0, "Un joueur est dedans.");
        assert_eq!(r.g.deleted, [CAR]);
        r.net.remotes.clear();
        r.ask(&[Order::Upright]);
        assert!(r.said().1 && r.g.log.iter().any(|l| l.starts_with("upright")));
    }

    #[test]
    fn hands_push_along_the_look_and_go_stale() {
        let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-3);
        let quarter = std::f32::consts::FRAC_PI_2;
        assert!(near(towards([0.0; 3], [0.0, 0.0, quarter], [0.0, 1.0, 0.0], 2.0), [-2.0, 0.0, 0.0]), "west");
        assert!(near(towards([0.0; 3], [0.0; 3], [1.0, 0.0, 0.0], 2.0), [2.0, 0.0, 0.0]), "right");
        assert!(near(towards([0.0; 3], [quarter, 0.0, 0.0], [0.0, -1.0, 0.0], 2.0), [0.0, 0.0, -2.0]), "back, looking up");
        let both = towards([0.0; 3], [0.0; 3], [1.0, 1.0, 0.0], 2.0);
        assert!((both[0].hypot(both[1]) - 2.0).abs() < 1e-3, "no faster aslant");
        assert_eq!(towards([0.0, 0.0, -59.0], [0.0; 3], [0.0, 0.0, -1.0], 5.0)[2], HEIGHTS.0);
    }

    #[test]
    fn who_draws_a_base_is_hidden_from_the_others_and_does_not_fly() {
        let mut r = Rig::new();
        r.ask(&[Order::Fly]);
        r.here.draws = true;
        r.run(1);
        assert_eq!(r.p.how, How::Free);
        r.run(20);
        r.ask(&[Order::Fly, Order::Ghost]);
        assert!(r.p.how == How::Free && !r.p.ghost);
        assert_eq!(r.asked_to_hide().map(|a| a.1), Some(true));
    }
}
