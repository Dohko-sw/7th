//! 7th online wire protocol, version 14.
//!
//! Derived from `vimp-proto` 0.1.0 (VI:MP, Copyright (c) 2026 VI:MP contributors, MIT licence:
//! see LICENSE-VIMP.txt beside this crate). Changes for 7th: a session token in HELLO, a
//! per-player SPAWN item and a CHAT item (version 3), a REPORT item (version 4), the
//! characters and what they look like (version 5: `roster`, `look`, `wardrobe`), levels (version 9: `level`), groups, walks and moods (version 10: `group`); the C++ client and its wire copy are gone,
//! the 7th engine speaks this crate directly.
//!
//! One UDP datagram is one message. Every message starts with the magic
//! `b"VM"` and a type byte; numbers are little-endian, floats are IEEE f32.
//!
//! What travels:
//! - **Entities**: anything the network knows (a player, later a vehicle or a ped). Each has a
//!   network id (`net`) and an owner, the player whose game drives it. A player's own entity has
//!   the player's id as its `net`.
//! - **Movement**: unreliable, 20 Hz (MOVE up, SNAPSHOT down), stamped with the shared clock.
//! - **Reliable items** (REL/ACK, see [`RelSend`] and [`RelRecv`]): entity info, state nodes
//!   (name, model, weapon, vehicle, health: sent when they change, kept by the server for late
//!   joiners) and events (a jump, getting into a car), delivered once and in order.
//! - **The shared clock**: the server's milliseconds. PING/PONG let each client estimate it
//!   ([`ClockSync`]), so every pose and event carries the moment it happened on one timeline.

pub mod emblem;
pub mod blob;
pub mod client;
pub mod condition;
pub mod fight;
pub mod goods;
pub mod group;
pub mod level;
pub mod phone;
pub mod pose;
pub mod look;
pub mod names;
pub mod roster;
pub mod sim;
pub mod small;
pub mod starts;
pub mod things;
mod timeline;
pub mod wardrobe;
pub mod world;
pub use look::Look;
pub use timeline::{Timeline, turn};

use std::collections::BTreeMap;

pub const MAGIC: [u8; 2] = *b"VM";
pub const VERSION: u16 = 14;
pub const DEFAULT_PORT: u16 = 7790;
/// Bytes of a session token (the launcher's login gives it, HELLO carries it).
pub const TOKEN_LEN: usize = 32;
pub const MAX_NAME: usize = 32;
/// The most bytes of data in one node or event.
pub const MAX_DATA: usize = 200;

// Message types. Client to server: HELLO, MOVE, BYE, PING; server to client: PONG, WELCOME,
// REFUSE, SNAPSHOT; both ways: REL, ACK. 7 and 14 are `pose`'s, 15 to 18 `small`'s.
pub const HELLO: u8 = 1;
pub const MOVE: u8 = 2;
pub const BYE: u8 = 3;
pub const PING: u8 = 4;
pub const PONG: u8 = 5;
pub const WELCOME: u8 = 10;
pub const REFUSE: u8 = 11;
pub const SNAPSHOT: u8 = 12;
pub const REL: u8 = 20;
pub const ACK: u8 = 21;
/// Client to server: many poses at once, those of the street.
pub const MOVES: u8 = 8;
/// The most in one, so that it stays whole on its way.
pub const MOVES_MOST: usize = 25;
/// Both ways: many reliable items in one.
pub const RELS: u8 = 9;
/// The most bytes of them in one, so that it stays whole on its way.
pub const RELS_BYTES: usize = 1100;
/// Anyone to server, no HELLO needed: what are you? (u64 asker's time). Answered with INFO_REPLY.
pub const INFO: u8 = 6;
pub const INFO_REPLY: u8 = 13;

// Reliable item kinds.
pub const ITEM_ENTITY: u8 = 1;
pub const ITEM_GONE: u8 = 2;
pub const ITEM_NODE: u8 = 3;
pub const ITEM_EVENT: u8 = 4;
pub const ITEM_CLAIM: u8 = 5;
/// A piece of a blob (resources and script events): see `blob`.
pub const ITEM_BLOB: u8 = 6;
/// Server to client: where to put your player (x, y, z, heading), after HELLO and on respawn.
pub const ITEM_SPAWN: u8 = 7;
/// A chat line: client to server (`from` ignored), server to clients (`from`: the speaker, 0: server).
pub const ITEM_CHAT: u8 = 8;
/// Client to server: what the game's own check of itself found (`REPORT_*`).
pub const ITEM_REPORT: u8 = 9;
/// (Client to server.) The player drives a vehicle someone else has.
pub const ITEM_TAKE: u8 = 10;
pub const ITEM_GIVE: u8 = 11;

/// Nothing forbidden is loaded in the game. Said again and again: a game that stops saying it is
/// not checking itself any more.
pub const REPORT_CLEAN: u8 = 0;
/// A mod is loaded in the game; the text is its file name.
pub const REPORT_MOD: u8 = 1;

// Entity kinds.
pub const ENTITY_PLAYER: u8 = 1;
pub const ENTITY_VEHICLE: u8 = 2;
pub const ENTITY_PED: u8 = 3;

// Node kinds (the state of an entity that changes now and then).
/// The player's name (UTF-8, at most 32 bytes).
pub const NODE_IDENTITY: u8 = 1;
/// What the player looks like ([`Look`]).
pub const NODE_APPEARANCE: u8 = 2;
/// u64 weapon (0: unarmed), u8 flags (bit 0 aiming).
pub const NODE_WEAPON: u8 = 3;
/// u16 vehicle net id (0: on foot), i8 seat (-1 driver, as the game counts).
pub const NODE_VEHICLE: u8 = 4;
/// i16 health, u8 dead.
pub const NODE_HEALTH: u8 = 5;
/// u16, the character's level: the server's word, never a client's.
pub const NODE_LEVEL: u8 = 6;
/// How the character walks and looks at the world ([`roster::Manner`]): the server's word too.
pub const NODE_MANNER: u8 = 7;
/// What a vehicle or a passer-by is made as ([`Model`]).
pub const NODE_MODEL: u8 = 8;
/// The state a vehicle is in ([`condition::Condition`]).
pub const NODE_CONDITION: u8 = 9;
/// The two paints of a vehicle that has others than those it was made in ([`paint`]).
pub const NODE_PAINT: u8 = 10;
/// On a vehicle, from its owner: the net id of the trailer behind it (u16), 0 for none.
pub const NODE_TOW: u8 = 11;
/// On a player: a weapon of theirs (u32) and the parts it is made of (a u32 each), said for the one
/// in hand. A server from before it drops it.
pub const NODE_PARTS: u8 = 12;
/// As many as the game puts on one weapon.
pub const MOST_PARTS: usize = 40;

// Event kinds (things that happen at a moment).
pub const EVENT_JUMP: u8 = 1;
pub const EVENT_ENTER_VEHICLE: u8 = 2;
pub const EVENT_LEAVE_VEHICLE: u8 = 3;
pub const EVENT_SHOOT: u8 = 4;
// 20 to 29: fights, see [`fight`].

// Pose flags: bits 0-1 the gait (0 still, 1 walk, 2 run, 3 sprint), then states.
pub const GAIT_MASK: u8 = 3;
pub const F_JUMP: u8 = 1 << 2;
pub const F_FALL: u8 = 1 << 3;
pub const F_DUCK: u8 = 1 << 4;
pub const F_VEHICLE: u8 = 1 << 5;
pub const F_SWIM: u8 = 1 << 6;
pub const F_CLIMB: u8 = 1 << 7;

/// What the driver of a vehicle does with it, as the game keeps it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Drive {
    /// -127 (full lock right) to 127 (left).
    pub steer: i8,
    /// -127 (backwards) to 127.
    pub gas: i8,
    /// 0 to [`Drive::BRAKE`].
    pub brake: u8,
    pub hand: bool,
}

impl Drive {
    pub const SIZE: usize = 3;
    pub const BRAKE: u8 = 63;
    const HAND: u8 = 1 << 6;
    /// Without it nothing is known of the pedals: three zeros.
    const KNOWN: u8 = 1 << 7;

    /// From the game's numbers: -1 to 1, -1 to 1, 0 to 1.
    pub fn of(steer: f32, gas: f32, brake: f32, hand: bool) -> Drive {
        let part = |v: f32, of: f32| (v.clamp(-1.0, 1.0) * of).round();
        Drive { steer: part(steer, 127.0) as i8, gas: part(gas, 127.0) as i8, brake: part(brake.max(0.0), Self::BRAKE as f32) as u8, hand }
    }

    /// Steering, throttle, brake and handbrake as the game's numbers.
    pub fn parts(&self) -> [f32; 4] {
        let part = |v: f32, of: f32| (v / of).clamp(-1.0, 1.0);
        [part(self.steer as f32, 127.0), part(self.gas as f32, 127.0), part(self.brake as f32, Self::BRAKE as f32), self.hand as u8 as f32]
    }

    fn encode(d: Option<Drive>) -> [u8; Self::SIZE] {
        let Some(d) = d else { return [0; Self::SIZE] };
        [d.steer as u8, d.gas as u8, d.brake.min(Self::BRAKE) | d.hand as u8 * Self::HAND | Self::KNOWN]
    }

    fn decode([steer, gas, rest]: [u8; Self::SIZE]) -> Option<Drive> {
        let d = Drive { steer: steer as i8, gas: gas as i8, brake: rest & Self::BRAKE, hand: rest & Self::HAND != 0 };
        (rest & Self::KNOWN != 0).then_some(d)
    }
}

/// Where an entity is and how it moves.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pose {
    pub pos: [f32; 3],
    pub heading: f32,
    pub vel: [f32; 3],
    pub flags: u8,
    /// Pitch and roll, degrees (a vehicle on a slope; 0 for a ped).
    pub rot: [f32; 2],
    /// The wheel and pedals of a vehicle, when its game can read them.
    pub drive: Option<Drive>,
}

impl Pose {
    pub const SIZE: usize = 4 * 7 + 1 + 4 * 2 + Drive::SIZE;

    pub fn dist2(&self, o: &Pose) -> f32 {
        let d = [self.pos[0] - o.pos[0], self.pos[1] - o.pos[1], self.pos[2] - o.pos[2]];
        d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
    }
}

/// One entry of a snapshot: an entity's pose at shared-clock time `t`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moved {
    pub net: u16,
    pub t: u32,
    pub pose: Pose,
}

/// What a reliable message carries.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    /// An entity exists (server to client). `local` is the owner's own number for it (from its
    /// CLAIM), sent only to the owner; 0 otherwise.
    Entity { net: u16, owner: u16, kind: u8, local: u16 },
    /// An entity is gone, or out of your range.
    Gone { net: u16 },
    /// A state node. The server keeps the newest `version` of each (net, node).
    Node { net: u16, node: u8, version: u16, data: Vec<u8> },
    /// Something that happened at shared-clock time `t`.
    Event { net: u16, t: u32, event: u8, data: Vec<u8> },
    /// Client to server: give me a network id for an entity of mine (`local`: my number for it).
    Claim { local: u16, kind: u8 },
    /// A piece of a blob of `kind` (`blob::KIND_*`); `more`: further pieces follow. The lane is in
    /// order, so the pieces of one blob arrive one after another.
    Blob { kind: u8, more: bool, data: Vec<u8> },
    /// Server to client: put your player here.
    Spawn { pos: [f32; 3], heading: f32 },
    /// A chat line (UTF-8, at most `MAX_DATA` bytes).
    Chat { from: u16, text: String },
    /// Client to server: what the game's check of itself found (`REPORT_*`).
    Report { kind: u8, text: String },
    /// Client to server: the vehicle `net` is mine from now on, I am at its wheel.
    Take { net: u16 },
    /// Client to server: one of the street, mine until now, is far from me and near `to`.
    Give { net: u16, to: u16 },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    /// `token`: `TOKEN_LEN` bytes from the launcher's login (empty: a guest, if the server allows).
    Hello { version: u16, name: String, token: Vec<u8> },
    Move { net: u16, seq: u32, t: u32, pose: Pose },
    /// (entity, seq, pose) at `t`; at most [`MOVES_MOST`].
    Moves { t: u32, moved: Vec<(u16, u32, Pose)> },
    Bye,
    Ping { t: u64 },
    Pong { t: u64, server_ms: u64 },
    Welcome { id: u16, tick_hz: u16, server_ms: u64 },
    Refuse { reason: String },
    Snapshot { tick: u32, moved: Vec<Moved> },
    Rel { seq: u32, item: Item },
    /// As many of those, at most 255 ([`RelSend::due`] packs them).
    Rels(Vec<(u32, Item)>),
    /// Every reliable item up to `upto` arrived; bit i of `mask`: item `upto + 2 + i` arrived too.
    Ack { upto: u32, mask: u32 },
}

/// Is version `a` newer than `b` (16-bit, wrapping)?
pub fn newer16(a: u16, b: u16) -> bool {
    (a.wrapping_sub(b) as i16) > 0
}

/// `a - b` for shared-clock times (wrapping u32 milliseconds).
pub fn tdiff(a: u32, b: u32) -> i32 {
    a.wrapping_sub(b) as i32
}

struct W(Vec<u8>);
impl W {
    fn new(t: u8) -> W {
        W(vec![MAGIC[0], MAGIC[1], t])
    }
    fn u8(&mut self, v: u8) {
        self.0.push(v)
    }
    fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_le_bytes())
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes())
    }
    fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes())
    }
    fn f32(&mut self, v: f32) {
        self.0.extend_from_slice(&v.to_le_bytes())
    }
    fn str(&mut self, s: &str) {
        let b = clip(s).as_bytes();
        self.u8(b.len() as u8);
        self.0.extend_from_slice(b);
    }
    fn bytes(&mut self, b: &[u8]) {
        let b = &b[..b.len().min(MAX_DATA)];
        self.u8(b.len() as u8);
        self.0.extend_from_slice(b);
    }
    fn pose(&mut self, p: &Pose) {
        for v in p.pos {
            self.f32(v)
        }
        self.f32(p.heading);
        for v in p.vel {
            self.f32(v)
        }
        self.u8(p.flags);
        self.f32(p.rot[0]);
        self.f32(p.rot[1]);
        self.0.extend_from_slice(&Drive::encode(p.drive));
    }
    fn item(&mut self, it: &Item) {
        match it {
            Item::Entity { net, owner, kind, local } => {
                self.u8(ITEM_ENTITY);
                self.u16(*net);
                self.u16(*owner);
                self.u8(*kind);
                self.u16(*local);
            }
            Item::Gone { net } => {
                self.u8(ITEM_GONE);
                self.u16(*net);
            }
            Item::Node { net, node, version, data } => {
                self.u8(ITEM_NODE);
                self.u16(*net);
                self.u8(*node);
                self.u16(*version);
                self.bytes(data);
            }
            Item::Event { net, t, event, data } => {
                self.u8(ITEM_EVENT);
                self.u16(*net);
                self.u32(*t);
                self.u8(*event);
                self.bytes(data);
            }
            Item::Claim { local, kind } => {
                self.u8(ITEM_CLAIM);
                self.u16(*local);
                self.u8(*kind);
            }
            Item::Blob { kind, more, data } => {
                self.u8(ITEM_BLOB);
                self.u8(*kind);
                self.u8(*more as u8);
                self.bytes(data);
            }
            Item::Spawn { pos, heading } => {
                self.u8(ITEM_SPAWN);
                for v in pos {
                    self.f32(*v);
                }
                self.f32(*heading);
            }
            Item::Chat { from, text } => {
                self.u8(ITEM_CHAT);
                self.u16(*from);
                self.bytes(clip_to(text, MAX_DATA).as_bytes());
            }
            Item::Report { kind, text } => {
                self.u8(ITEM_REPORT);
                self.u8(*kind);
                self.bytes(clip_to(text, MAX_DATA).as_bytes());
            }
            Item::Take { net } => {
                self.u8(ITEM_TAKE);
                self.u16(*net);
            }
            Item::Give { net, to } => {
                self.u8(ITEM_GIVE);
                self.u16(*net);
                self.u16(*to);
            }
        }
    }
}

/// A name cut to `MAX_NAME` bytes on a character boundary.
pub fn clip(s: &str) -> &str {
    clip_to(s, MAX_NAME)
}

/// `s` cut to `max` bytes on a character boundary.
pub fn clip_to(s: &str, max: usize) -> &str {
    if s.len() <= max {
        return s;
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

struct R<'a>(&'a [u8]);
impl<'a> R<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.0.len() < n {
            return None;
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Some(a)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
    fn f32(&mut self) -> Option<f32> {
        let v = f32::from_le_bytes(self.take(4)?.try_into().ok()?);
        v.is_finite().then_some(v)
    }
    fn str(&mut self) -> Option<String> {
        let n = self.u8()? as usize;
        if n > MAX_NAME {
            return None;
        }
        String::from_utf8(self.take(n)?.to_vec()).ok()
    }
    fn bytes(&mut self) -> Option<Vec<u8>> {
        let n = self.u8()? as usize;
        if n > MAX_DATA {
            return None;
        }
        Some(self.take(n)?.to_vec())
    }
    fn pose(&mut self) -> Option<Pose> {
        Some(Pose {
            pos: [self.f32()?, self.f32()?, self.f32()?],
            heading: self.f32()?,
            vel: [self.f32()?, self.f32()?, self.f32()?],
            flags: self.u8()?,
            rot: [self.f32()?, self.f32()?],
            drive: Drive::decode([self.u8()?, self.u8()?, self.u8()?]),
        })
    }
    fn item(&mut self) -> Option<Item> {
        Some(match self.u8()? {
            ITEM_ENTITY => Item::Entity { net: self.u16()?, owner: self.u16()?, kind: self.u8()?, local: self.u16()? },
            ITEM_GONE => Item::Gone { net: self.u16()? },
            ITEM_NODE => Item::Node { net: self.u16()?, node: self.u8()?, version: self.u16()?, data: self.bytes()? },
            ITEM_EVENT => Item::Event { net: self.u16()?, t: self.u32()?, event: self.u8()?, data: self.bytes()? },
            ITEM_CLAIM => Item::Claim { local: self.u16()?, kind: self.u8()? },
            ITEM_BLOB => Item::Blob { kind: self.u8()?, more: self.u8()? != 0, data: self.bytes()? },
            ITEM_SPAWN => Item::Spawn { pos: [self.f32()?, self.f32()?, self.f32()?], heading: self.f32()? },
            ITEM_CHAT => Item::Chat { from: self.u16()?, text: String::from_utf8(self.bytes()?).ok()? },
            ITEM_REPORT => Item::Report { kind: self.u8()?, text: String::from_utf8(self.bytes()?).ok()? },
            ITEM_TAKE => Item::Take { net: self.u16()? },
            ITEM_GIVE => Item::Give { net: self.u16()?, to: self.u16()? },
            _ => return None,
        })
    }
}

/// Whether a node of kind `node` may carry `data`: a known kind, of its size.
pub fn node_ok(node: u8, data: &[u8]) -> bool {
    match node {
        NODE_IDENTITY => data.len() <= MAX_NAME && std::str::from_utf8(data).is_ok(),
        NODE_APPEARANCE => Look::decode(data).is_some(),
        NODE_WEAPON => data.len() == 9,
        NODE_VEHICLE | NODE_HEALTH => data.len() == 3,
        NODE_MODEL => Model::decode(data).is_some(),
        NODE_CONDITION => condition::Condition::decode(data).is_some(),
        NODE_PAINT => data.len() == 8,
        NODE_TOW => data.len() == 2,
        NODE_PARTS => read_parts(data).is_some(),
        _ => false,
    }
}

impl Msg {
    pub fn encode(&self) -> Vec<u8> {
        match self {
            Msg::Hello { version, name, token } => {
                let mut w = W::new(HELLO);
                w.u16(*version);
                w.str(name);
                w.bytes(token);
                w.0
            }
            Msg::Move { net, seq, t, pose } => {
                let mut w = W::new(MOVE);
                w.u16(*net);
                w.u32(*seq);
                w.u32(*t);
                w.pose(pose);
                w.0
            }
            Msg::Moves { t, moved } => {
                let mut w = W::new(MOVES);
                w.u32(*t);
                w.u8(moved.len().min(MOVES_MOST) as u8);
                for (net, seq, pose) in moved.iter().take(MOVES_MOST) {
                    w.u16(*net);
                    w.u32(*seq);
                    w.pose(pose);
                }
                w.0
            }
            Msg::Bye => W::new(BYE).0,
            Msg::Ping { t } => {
                let mut w = W::new(PING);
                w.u64(*t);
                w.0
            }
            Msg::Pong { t, server_ms } => {
                let mut w = W::new(PONG);
                w.u64(*t);
                w.u64(*server_ms);
                w.0
            }
            Msg::Welcome { id, tick_hz, server_ms } => {
                let mut w = W::new(WELCOME);
                w.u16(*id);
                w.u16(*tick_hz);
                w.u64(*server_ms);
                w.0
            }
            Msg::Refuse { reason } => {
                let mut w = W::new(REFUSE);
                w.str(reason);
                w.0
            }
            Msg::Snapshot { tick, moved } => {
                let mut w = W::new(SNAPSHOT);
                w.u32(*tick);
                w.u8(moved.len().min(255) as u8);
                for m in moved.iter().take(255) {
                    w.u16(m.net);
                    w.u32(m.t);
                    w.pose(&m.pose);
                }
                w.0
            }
            Msg::Rel { seq, item } => {
                let mut w = W::new(REL);
                w.u32(*seq);
                w.item(item);
                w.0
            }
            Msg::Rels(items) => {
                let mut w = W::new(RELS);
                w.u8(items.len().min(255) as u8);
                for (seq, item) in items.iter().take(255) {
                    w.u32(*seq);
                    w.item(item);
                }
                w.0
            }
            Msg::Ack { upto, mask } => {
                let mut w = W::new(ACK);
                w.u32(*upto);
                w.u32(*mask);
                w.0
            }
        }
    }

    pub fn decode(b: &[u8]) -> Option<Msg> {
        if b.len() < 3 || b[..2] != MAGIC {
            return None;
        }
        let mut r = R(&b[3..]);
        let m = match b[2] {
            HELLO => Msg::Hello { version: r.u16()?, name: r.str()?, token: r.bytes()? },
            MOVE => Msg::Move { net: r.u16()?, seq: r.u32()?, t: r.u32()?, pose: r.pose()? },
            MOVES => {
                let (t, n) = (r.u32()?, r.u8()? as usize);
                if n > MOVES_MOST {
                    return None;
                }
                let moved = (0..n).map(|_| Some((r.u16()?, r.u32()?, r.pose()?))).collect::<Option<Vec<_>>>()?;
                Msg::Moves { t, moved }
            }
            BYE => Msg::Bye,
            PING => Msg::Ping { t: r.u64()? },
            PONG => Msg::Pong { t: r.u64()?, server_ms: r.u64()? },
            WELCOME => Msg::Welcome { id: r.u16()?, tick_hz: r.u16()?, server_ms: r.u64()? },
            REFUSE => Msg::Refuse { reason: r.str()? },
            SNAPSHOT => {
                let tick = r.u32()?;
                let n = r.u8()? as usize;
                let mut moved = Vec::with_capacity(n);
                for _ in 0..n {
                    moved.push(Moved { net: r.u16()?, t: r.u32()?, pose: r.pose()? });
                }
                Msg::Snapshot { tick, moved }
            }
            REL => Msg::Rel { seq: r.u32()?, item: r.item()? },
            RELS => {
                let n = r.u8()?;
                Msg::Rels((0..n).map(|_| Some((r.u32()?, r.item()?))).collect::<Option<Vec<_>>>()?)
            }
            ACK => Msg::Ack { upto: r.u32()?, mask: r.u32()? },
            _ => return None,
        };
        Some(m)
    }

    /// The protocol version a HELLO asks for, even from a client too old to decode (v1 HELLO
    /// is u16 version, name, u64 model: the version is in the same place).
    pub fn hello_version(b: &[u8]) -> Option<u16> {
        if b.len() < 5 || b[..2] != MAGIC || b[2] != HELLO {
            return None;
        }
        Some(u16::from_le_bytes([b[3], b[4]]))
    }
}

// ---- server info (the server list and freeroam spawn) ------------------------------------------

/// What a server says about itself to anyone who asks with INFO (the `vimp servers` list, and the
/// game client in freeroam, which asks where to put the player). Not part of a session: no HELLO needed.
#[derive(Debug, Clone, PartialEq)]
pub struct ServerInfo {
    /// The asker's INFO time, echoed (round trip).
    pub t: u64,
    pub version: u16,
    pub name: String,
    pub players: u16,
    pub max: u16,
    /// Where a freeroam player starts (x, y, z, heading), if the server says.
    pub spawn: Option<[f32; 4]>,
}

/// INFO: u64 the asker's time.
pub fn info_request(t: u64) -> Vec<u8> {
    let mut w = W::new(INFO);
    w.u64(t);
    w.0
}

/// The time of an INFO, or None if `b` is not one.
pub fn read_info_request(b: &[u8]) -> Option<u64> {
    if b.len() < 3 || b[..2] != MAGIC || b[2] != INFO {
        return None;
    }
    R(&b[3..]).u64()
}

impl ServerInfo {
    /// INFO_REPLY: u64 t, u16 version, string name, u8 players, u8 max, u8 has spawn, then if so 4 × f32;
    /// then u16 players, u16 max: past 255 the first two say no more, and older games read them.
    pub fn encode(&self) -> Vec<u8> {
        let mut w = W::new(INFO_REPLY);
        w.u64(self.t);
        w.u16(self.version);
        w.str(&self.name);
        w.u8(self.players.min(255) as u8);
        w.u8(self.max.min(255) as u8);
        match self.spawn {
            Some(s) => {
                w.u8(1);
                for v in s {
                    w.f32(v)
                }
            }
            None => w.u8(0),
        }
        w.u16(self.players);
        w.u16(self.max);
        w.0
    }

    pub fn decode(b: &[u8]) -> Option<ServerInfo> {
        if b.len() < 3 || b[..2] != MAGIC || b[2] != INFO_REPLY {
            return None;
        }
        let mut r = R(&b[3..]);
        let (t, version, name, players, max) = (r.u64()?, r.u16()?, r.str()?, r.u8()?, r.u8()?);
        let spawn = if r.u8()? != 0 { Some([r.f32()?, r.f32()?, r.f32()?, r.f32()?]) } else { None };
        let (players, max) = r.u16().zip(r.u16()).unwrap_or((players.into(), max.into()));
        Some(ServerInfo { t, version, name, players, max, spawn })
    }
}

// ---- typed node data ------------------------------------------------------------------------------

/// WEAPON: the weapon in hand (0: unarmed) and whether it is aimed.
pub fn weapon(hash: u64, aiming: bool) -> Vec<u8> {
    let mut v = hash.to_le_bytes().to_vec();
    v.push(aiming as u8);
    v
}

pub fn paint(items: [u32; 2]) -> Vec<u8> {
    items.iter().flat_map(|i| i.to_le_bytes()).collect()
}

pub fn read_paint(d: &[u8]) -> Option<[u32; 2]> {
    let one = |i: usize| Some(u32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?));
    Some([one(0)?, one(4)?])
}

pub fn read_weapon(d: &[u8]) -> Option<(u64, bool)> {
    Some((u64::from_le_bytes(d.get(0..8)?.try_into().ok()?), d.get(8).is_some_and(|b| b & 1 != 0)))
}

pub fn parts(weapon: u32, parts: &[u32]) -> Vec<u8> {
    std::iter::once(&weapon).chain(parts.iter().take(MOST_PARTS)).flat_map(|n| n.to_le_bytes()).collect()
}

pub fn read_parts(d: &[u8]) -> Option<(u32, Vec<u32>)> {
    let mut all = d.chunks_exact(4).map(|n| u32::from_le_bytes([n[0], n[1], n[2], n[3]]));
    let weapon = all.next().filter(|_| d.len() % 4 == 0 && d.len() <= 4 * (MOST_PARTS + 1))?;
    Some((weapon, all.collect()))
}

/// HEALTH: health points and dead.
pub fn health(hp: i16, dead: bool) -> Vec<u8> {
    let mut v = hp.to_le_bytes().to_vec();
    v.push(dead as u8);
    v
}

pub fn read_health(d: &[u8]) -> Option<(i16, bool)> {
    Some((i16::from_le_bytes(d.get(0..2)?.try_into().ok()?), *d.get(2)? != 0))
}

/// SHOOT event data: where the shot went (x, y, z). Nothing is hit: it is shown, not simulated.
pub fn shot(target: [f32; 3]) -> Vec<u8> {
    target.iter().flat_map(|v| v.to_le_bytes()).collect()
}

pub fn read_shot(d: &[u8]) -> Option<[f32; 3]> {
    let f = |i: usize| -> Option<f32> { Some(f32::from_le_bytes(d.get(i * 4..i * 4 + 4)?.try_into().ok()?)) };
    Some([f(0)?, f(1)?, f(2)?])
}

/// What a TOW node says.
pub fn read_tow(d: &[u8]) -> Option<u16> {
    Some(u16::from_le_bytes(d.try_into().ok()?)).filter(|&n| n != 0)
}

/// VEHICLE node and ENTER_VEHICLE event data: the vehicle's net id (0: on foot) and the seat
/// (-1 the driver, as the game counts). LEAVE_VEHICLE carries the vehicle's net id alone.
pub fn vehicle(net: u16, seat: i8) -> Vec<u8> {
    let mut v = net.to_le_bytes().to_vec();
    v.push(seat as u8);
    v
}

pub fn read_vehicle(d: &[u8]) -> Option<(u16, i8)> {
    Some((u16::from_le_bytes(d.get(0..2)?.try_into().ok()?), *d.get(2)? as i8))
}

/// The MODEL node of a vehicle or a passer-by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Model {
    pub model: u64,
    /// Which of the model's looks (paint, clothes); 0: whichever.
    pub look: u32,
}

impl Model {
    pub fn encode(&self) -> Vec<u8> {
        let mut v = self.model.to_le_bytes().to_vec();
        v.extend_from_slice(&self.look.to_le_bytes());
        v
    }

    pub fn decode(d: &[u8]) -> Option<Model> {
        let (model, look) = (d.get(0..8)?, d.get(8..)?);
        let m = Model { model: u64::from_le_bytes(model.try_into().ok()?), look: u32::from_le_bytes(look.try_into().ok()?) };
        (m.model != 0).then_some(m)
    }
}

// ---- the reliable channel -------------------------------------------------------------------------

/// The sending half of a reliable channel: items numbered from 1, sent again every `resend_ms`
/// until an ACK covers them.
#[derive(Debug)]
pub struct RelSend {
    next: u32,
    pending: BTreeMap<u32, (Item, Option<u64>)>,
    /// Those that never went out: they are the last ones.
    new: usize,
    pub resend_ms: u64,
    /// How many items went out more than once (for the stats and the tests).
    pub resent: u64,
}

impl Default for RelSend {
    fn default() -> Self {
        RelSend { next: 1, pending: BTreeMap::new(), new: 0, resend_ms: 120, resent: 0 }
    }
}

impl RelSend {
    pub fn push(&mut self, item: Item) -> u32 {
        let seq = self.next;
        self.next = self.next.wrapping_add(1);
        self.pending.insert(seq, (item, None));
        self.new += 1;
        seq
    }

    /// Whether there are new items and no more than `most`: they can go at once, without waiting
    /// for the next tick.
    pub fn few_new(&self, most: usize) -> bool {
        (1..=most).contains(&self.new)
    }

    /// The messages to send now: new items, and old ones not acked within `resend_ms`.
    /// At most `max` (a burst limit), oldest first.
    pub fn due(&mut self, now_ms: u64, max: usize) -> Vec<Msg> {
        let mut out = Vec::new();
        for (&seq, (item, sent)) in self.pending.iter_mut() {
            if out.len() >= max {
                break;
            }
            match sent {
                Some(t) if now_ms.saturating_sub(*t) < self.resend_ms => continue,
                Some(_) => self.resent += 1,
                None => self.new -= 1,
            }
            *sent = Some(now_ms);
            out.push((seq, item.clone()));
        }
        pack(out)
    }

    pub fn on_ack(&mut self, upto: u32, mask: u32) {
        // Anybody can send any ACK: what never went out stays.
        let next = self.next.wrapping_sub(self.new as u32);
        while self.pending.first_key_value().is_some_and(|(&s, _)| s <= upto && s < next) {
            self.pending.pop_first();
        }
        for i in 0..32 {
            let seq = upto.wrapping_add(2 + i);
            if mask & (1 << i) != 0 && seq < next {
                self.pending.remove(&seq);
            }
        }
    }

    pub fn unacked(&self) -> usize {
        self.pending.len()
    }
}

/// One by one when there is one, else together.
fn pack(items: Vec<(u32, Item)>) -> Vec<Msg> {
    let mut out: Vec<Msg> = Vec::new();
    let mut room = 0;
    for (seq, item) in items {
        let mut w = W(Vec::new());
        w.item(&item);
        let size = 4 + w.0.len();
        match out.last_mut() {
            Some(Msg::Rels(v)) if size <= room && v.len() < 255 => {
                room -= size;
                v.push((seq, item));
            }
            _ => {
                room = RELS_BYTES.saturating_sub(size);
                out.push(Msg::Rels(vec![(seq, item)]));
            }
        }
    }
    for m in &mut out {
        if let Msg::Rels(v) = m {
            if v.len() == 1 {
                let (seq, item) = v.remove(0);
                *m = Msg::Rel { seq, item };
            }
        }
    }
    out
}

/// The receiving half: hands items over once each, in order, and says what to ack.
#[derive(Debug)]
pub struct RelRecv {
    next: u32,
    early: BTreeMap<u32, Item>,
    ack_due: bool,
}

impl Default for RelRecv {
    fn default() -> Self {
        RelRecv { next: 1, early: BTreeMap::new(), ack_due: false }
    }
}

impl RelRecv {
    /// The items now ready, in order (none for a repeat, or one that comes before a gap).
    pub fn on_rel(&mut self, seq: u32, item: Item) -> Vec<Item> {
        self.ack_due = true;
        let ahead = seq.wrapping_sub(self.next);
        if ahead >= 4096 {
            return Vec::new(); // already delivered, or absurdly far ahead
        }
        if ahead > 0 {
            self.early.insert(seq, item);
            return Vec::new();
        }
        let mut out = vec![item];
        self.next = self.next.wrapping_add(1);
        while let Some(it) = self.early.remove(&self.next) {
            out.push(it);
            self.next = self.next.wrapping_add(1);
        }
        out
    }

    pub fn ack(&self) -> Msg {
        let upto = self.next.wrapping_sub(1);
        let mut mask = 0u32;
        for i in 0..32 {
            if self.early.contains_key(&upto.wrapping_add(2 + i)) {
                mask |= 1 << i;
            }
        }
        Msg::Ack { upto, mask }
    }

    /// An ACK, if anything arrived since the last one.
    pub fn take_ack(&mut self) -> Option<Msg> {
        std::mem::take(&mut self.ack_due).then(|| self.ack())
    }
}

// ---- the shared clock -----------------------------------------------------------------------------

/// The client's estimate of the server's clock, from PING/PONG: of the last half minute's answers, the one
/// with the shortest round trip (the least queueing), assuming the way there took half of it.
#[derive(Debug, Default)]
pub struct ClockSync {
    samples: Vec<(u64, i64)>,
    pub offset: Option<i64>,
    pub rtt_ms: Option<u64>,
}

impl ClockSync {
    pub fn on_pong(&mut self, sent_local: u64, server_ms: u64, now_local: u64) {
        let rtt = now_local.saturating_sub(sent_local);
        let off = server_ms as i64 + (rtt / 2) as i64 - now_local as i64;
        self.samples.push((rtt, off));
        // One a second: a line busy for a few of them does not move the clock.
        if self.samples.len() > 30 {
            self.samples.remove(0);
        }
        let best = self.samples.iter().min_by_key(|s| s.0).unwrap();
        self.rtt_ms = Some(best.0);
        self.offset = Some(best.1);
    }

    /// The shared clock now (u32 milliseconds, as the messages carry it).
    pub fn server_now(&self, now_local: u64) -> Option<u32> {
        Some((now_local as i64 + self.offset?) as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose(x: f32) -> Pose {
        Pose { pos: [x, -5531.26, 7.01], heading: 90.0, vel: [1.0, 0.0, 0.0], flags: 1, rot: [2.0, -1.5], drive: Some(Drive { steer: -90, gas: 127, brake: 12, hand: true }) }
    }

    #[test]
    fn two_paints_round_trip() {
        assert_eq!(read_paint(&paint([7, 0x8000_0001])), Some([7, 0x8000_0001]));
        assert_eq!((read_paint(&[]), read_paint(&[0; 7])), (None, None));
    }

    #[test]
    fn every_message_round_trips() {
        let all = vec![
            Msg::Hello { version: VERSION, name: "Zoë".into(), token: vec![7; TOKEN_LEN] },
            Msg::Move { net: 3, seq: 7, t: 123_456, pose: pose(-2349.14) },
            Msg::Moves { t: 9, moved: vec![(3, 7, pose(1.0)), (4, 8, pose(2.0))] },
            Msg::Rel { seq: 9, item: Item::Give { net: 300, to: 2 } },
            Msg::Rels(vec![(9, Item::Gone { net: 3 }), (10, Item::Chat { from: 1, text: "é".into() })]),
            Msg::Bye,
            Msg::Ping { t: 123 },
            Msg::Pong { t: 456, server_ms: 789 },
            Msg::Welcome { id: 3, tick_hz: 20, server_ms: 1000 },
            Msg::Refuse { reason: "server full".into() },
            Msg::Snapshot { tick: 99, moved: vec![Moved { net: 1, t: 5, pose: pose(1.0) }, Moved { net: 2, t: 6, pose: pose(2.0) }] },
            Msg::Rel { seq: 1, item: Item::Entity { net: 4, owner: 3, kind: ENTITY_VEHICLE, local: 9 } },
            Msg::Rel { seq: 2, item: Item::Gone { net: 4 } },
            Msg::Rel { seq: 3, item: Item::Node { net: 3, node: NODE_APPEARANCE, version: 2, data: Look::plain(0xFBF1_DAE4_1545_B75D).encode() } },
            Msg::Rel { seq: 4, item: Item::Event { net: 3, t: 99, event: EVENT_JUMP, data: vec![] } },
            Msg::Rel { seq: 5, item: Item::Claim { local: 1, kind: ENTITY_VEHICLE } },
            Msg::Rel { seq: 5, item: Item::Take { net: 300 } },
            Msg::Rel { seq: 6, item: Item::Blob { kind: blob::KIND_EVENT, more: true, data: vec![1, 2, 3] } },
            Msg::Ack { upto: 10, mask: 0b101 },
        ];
        for m in all {
            assert_eq!(Msg::decode(&m.encode()), Some(m));
        }
    }

    #[test]
    fn the_move_message_has_the_size_the_client_expects() {
        // magic 2 + type 1 + net 2 + seq 4 + t 4 + pose 40
        assert_eq!(Msg::Move { net: 0, seq: 0, t: 0, pose: Pose::default() }.encode().len(), 53);
        assert_eq!(Pose::SIZE, 40);
    }

    #[test]
    fn the_pedals_go_through_and_none_is_not_a_foot_off_them() {
        let sent = |drive| match Msg::decode(&Msg::Move { net: 1, seq: 1, t: 0, pose: Pose { drive, ..Pose::default() } }.encode()) {
            Some(Msg::Move { pose, .. }) => pose.drive,
            _ => panic!("not decoded"),
        };
        for d in [None, Some(Drive::default()), Some(Drive::of(-1.0, 1.0, 0.0, false)), Some(Drive::of(1.0, -1.0, 1.0, true))] {
            assert_eq!(sent(d), d);
        }
        let d = Drive::of(0.5, -0.25, 0.75, true).parts();
        assert!(d.iter().zip([0.5, -0.25, 0.75, 1.0]).all(|(a, b)| (a - b).abs() < 0.01), "{d:?}");
        assert_eq!(Drive::of(f32::NAN, 9.0, -3.0, false).parts(), [0.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn garbage_and_truncated_messages_are_refused() {
        assert_eq!(Msg::decode(b"XX\x01"), None);
        let mut b = Msg::Move { net: 1, seq: 1, t: 0, pose: pose(0.0) }.encode();
        b.pop();
        assert_eq!(Msg::decode(&b), None);
        let mut nan = Msg::Move { net: 1, seq: 1, t: 0, pose: pose(0.0) }.encode();
        nan[13..17].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(Msg::decode(&nan), None);
        assert_eq!(Msg::decode(&[b'V', b'M', REL, 1, 0, 0, 0, 99]), None);
    }

    #[test]
    fn an_old_hello_shows_its_version() {
        // v1: version 1, name "a", u64 model.
        let v1 = [b'V', b'M', HELLO, 1, 0, 1, b'a', 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(Msg::hello_version(&v1), Some(1));
        assert_eq!(Msg::hello_version(&Msg::Hello { version: VERSION, name: "x".into(), token: vec![] }.encode()), Some(VERSION));
    }

    #[test]
    fn server_info_round_trips() {
        assert_eq!(read_info_request(&info_request(77)), Some(77));
        assert_eq!(read_info_request(&Msg::Ping { t: 77 }.encode()), None);
        for spawn in [None, Some([1.0, -2.5, 30.0, 90.0])] {
            let i = ServerInfo { t: 5, version: VERSION, name: "Home".into(), players: 3, max: 32, spawn };
            assert_eq!(ServerInfo::decode(&i.encode()), Some(i));
        }
        let many = ServerInfo { t: 5, version: VERSION, name: "n".repeat(MAX_NAME), players: 300, max: 512, spawn: Some([0.0; 4]) };
        let b = many.encode();
        assert!(b.len() <= 72, "the games ask with 72 bytes, and nothing longer is answered");
        assert_eq!(ServerInfo::decode(&b), Some(many.clone()));
        // An older server says no more than the first two numbers.
        assert_eq!(ServerInfo::decode(&b[..b.len() - 4]), Some(ServerInfo { players: 255, max: 255, ..many }));
        assert_eq!(Msg::decode(&info_request(1)), None);
    }

    #[test]
    fn long_names_are_cut_on_a_character_boundary() {
        let s = "ñ".repeat(40);
        assert!(clip(&s).len() <= MAX_NAME);
        assert!(clip(&s).chars().all(|c| c == 'ñ'));
    }

    #[test]
    fn node_data_round_trips() {
        assert_eq!(read_vehicle(&vehicle(300, -1)), Some((300, -1)));
        assert_eq!(read_weapon(&weapon(0xDEAD_BEEF_0000_0001, true)), Some((0xDEAD_BEEF_0000_0001, true)));
        assert_eq!(read_parts(&parts(7, &[1, 2])), Some((7, vec![1, 2])));
        let full = parts(7, &[9; 60]);
        assert!(full.len() <= MAX_DATA && node_ok(NODE_PARTS, &full) && node_ok(NODE_PARTS, &parts(7, &[])));
        assert!(!node_ok(NODE_PARTS, &[]) && !node_ok(NODE_PARTS, &full[1..]) && !node_ok(NODE_PARTS, &[full.clone(), vec![0; 4]].concat()));
        assert_eq!(read_health(&health(-5, true)), Some((-5, true)));
        assert_eq!(read_shot(&shot([1.5, -2.0, 3.25])), Some([1.5, -2.0, 3.25]));
        assert_eq!(read_shot(&[0, 1]), None);
    }

    #[test]
    fn versions_and_times_wrap() {
        assert!(newer16(1, 0));
        assert!(newer16(0, 65535));
        assert!(!newer16(5, 5));
        assert!(!newer16(4, 5));
        assert_eq!(tdiff(5, u32::MAX), 6);
    }

    #[test]
    fn the_receiver_orders_and_drops_repeats() {
        let mut r = RelRecv::default();
        let it = |n: u16| Item::Gone { net: n };
        assert!(r.on_rel(2, it(2)).is_empty());
        assert_eq!(r.ack(), Msg::Ack { upto: 0, mask: 1 });
        assert_eq!(r.on_rel(1, it(1)), vec![it(1), it(2)]);
        assert!(r.on_rel(1, it(1)).is_empty());
        assert_eq!(r.ack(), Msg::Ack { upto: 2, mask: 0 });
    }

    #[test]
    fn the_sender_resends_until_acked() {
        let mut s = RelSend::default();
        s.push(Item::Gone { net: 1 });
        s.push(Item::Gone { net: 2 });
        let both = vec![(1, Item::Gone { net: 1 }), (2, Item::Gone { net: 2 })];
        assert_eq!(s.due(0, 64), vec![Msg::Rels(both)]);
        assert_eq!(s.due(100, 64).len(), 0);
        s.on_ack(0, 1); // the 2nd arrived
        let again = s.due(250, 64);
        assert_eq!(again, vec![Msg::Rel { seq: 1, item: Item::Gone { net: 1 } }]);
        s.on_ack(2, 0);
        assert_eq!(s.unacked(), 0);
    }

    #[test]
    fn many_items_go_together_and_none_is_too_big_or_lost() {
        let mut s = RelSend::default();
        for i in 0..600u16 {
            s.push(Item::Event { net: i, t: 0, event: 1, data: vec![7; (i % 90) as usize] });
        }
        let out = s.due(0, usize::MAX);
        assert!(out.len() < 60, "{}", out.len());
        let mut rx = RelRecv::default();
        let mut nets = Vec::new();
        for m in &out {
            let b = m.encode();
            assert!(b.len() <= RELS_BYTES + 16, "{}", b.len());
            let Some(Msg::Rels(all)) = Msg::decode(&b) else { panic!("{m:?}") };
            for (seq, item) in all {
                nets.extend(rx.on_rel(seq, item).into_iter().map(|i| if let Item::Event { net, .. } = i { net } else { panic!() }));
            }
        }
        assert_eq!(nets, (0..600).collect::<Vec<_>>());
    }

    #[test]
    fn the_clock_uses_the_quickest_answer() {
        let mut c = ClockSync::default();
        c.on_pong(1000, 50_000, 1100); // rtt 100
        c.on_pong(2000, 51_005, 2010); // rtt 10: server is 49_000 ahead
        assert_eq!(c.rtt_ms, Some(10));
        assert_eq!(c.offset, Some(49_000));
        assert_eq!(c.server_now(3000), Some(52_000));
    }
}
