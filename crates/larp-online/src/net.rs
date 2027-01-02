//! The network thread: the UDP socket and the protocol [`Client`], on a loop of about 5 ms.
//! Datagrams in go to the client; what it wants sent goes out; what it knows is published under
//! [`Shared`] for the game tick and the overlay; orders arrive as [`Outgoing`] on a channel.
//!
//! Silence of 8 s after WELCOME is a lost connection (as VI:MP counts it): the client is made
//! anew and HELLO goes again (the `Client` retries HELLO every second by itself).

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use seventh_house::heist;
use seventh_house::loot::{self, Kit};
use seventh_house::raid;
use seventh_proto::condition::Condition;
use seventh_proto::tdiff;
use seventh_proto::client::Client;
use seventh_proto::pose::Bones;
use seventh_proto::blob::{KIND_ANSWER, KIND_CHARACTER, KIND_DEED, KIND_DUES, KIND_GROUP, KIND_HOME, KIND_HOME_SAYS, KIND_LEVEL, KIND_PHONE, KIND_PHONE_SAYS, KIND_ROSTER, KIND_SKY, KIND_STARTS, KIND_THINGS, KIND_THINGS_SAYS, KIND_WHERE};
use seventh_proto::small;
use seventh_proto::world::{Sky, Whereabouts, decode_where};
use seventh_proto::fight::{EVENT_HIT, Hit};
use seventh_proto::group::Party;
use seventh_proto::level::{Deed, Gain, Why, level_of};
use seventh_proto::phone::{Call, Dues, Says};
use seventh_proto::roster::{Answer, Ask, Entry, Manner, Roster};
use seventh_proto::starts::Starts;
use seventh_proto::things;
use seventh_proto::{
    ENTITY_PLAYER, EVENT_ENTER_VEHICLE, EVENT_LEAVE_VEHICLE, EVENT_SHOOT, Look, Model, NODE_APPEARANCE, NODE_CONDITION, NODE_HEALTH, NODE_IDENTITY, NODE_PARTS, NODE_LEVEL, NODE_MANNER, NODE_MODEL, NODE_VEHICLE, NODE_WEAPON, Pose, ServerInfo,
    Timeline, info_request, read_health, read_parts, read_shot, read_vehicle, read_weapon,
};

use crate::Config;

/// From the game tick (or the overlay) to the network thread.
#[derive(Debug, Clone, PartialEq)]
pub enum Outgoing {
    /// My pose, stamped with the shared clock when sent.
    Move(Pose),
    /// My bones at the same moment, stamped likewise.
    Bones(Bones),
    /// What the game's check of itself found (`REPORT_*`).
    Report { kind: u8, text: String },
    /// A state node of mine.
    Node { node: u8, data: Vec<u8> },
    /// The pose of an entity of mine other than my player.
    MoveOf { net: u16, pose: Pose },
    /// A state node of one.
    NodeOf { net: u16, node: u8, data: Vec<u8> },
    /// Something one of them did.
    EventOf { net: u16, event: u8, data: Vec<u8> },
    /// An entity of mine to share; the answer is in [`Shared::mine`].
    Claim { local: u16, kind: u8 },
    /// Shared no more.
    Release { net: u16 },
    /// Someone else's vehicle, which I drive.
    Take { net: u16 },
    /// One of the street, mine until now, to a player it is nearer to.
    Give { net: u16, to: u16 },
    /// A chat line.
    Say(String),
    /// Something about the account's characters; the server answers with the number.
    Ask { number: u32, ask: Ask },
    /// Something the player did, for the server's levels.
    Deed(Deed),
    /// What the character owns now ([`crate::things`]).
    Things(things::Report),
    /// What the phone asks; the server answers with its number.
    Call(Call),
    /// Asked about homes ([`crate::homes`]).
    Home(Call),
    /// Something my player does at this moment (`EVENT_*`).
    Event { event: u8, data: Vec<u8> },
    /// Leave: BYE, then the thread ends.
    Bye,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnState {
    /// HELLO is going out (or the address is not resolved yet).
    Connecting,
    Welcomed { id: u16 },
    Refused(String),
    /// Nothing heard for 8 s after WELCOME; HELLO is going again.
    Lost,
}

impl ConnState {
    pub fn is_welcomed(&self) -> bool {
        matches!(self, ConnState::Welcomed { .. })
    }
}

/// A player began to get into a vehicle, or out of theirs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Way {
    /// The vehicle and the seat; `None`: out, or not going in after all.
    pub into: Option<(u16, i8)>,
    pub out: bool,
    /// Local time it was heard.
    pub at: u64,
}

/// Older than this it says nothing.
const WAY_LASTS_MS: u64 = 10_000;

/// Someone else's entity, as the tick and the overlay see it.
#[derive(Debug, Clone, Default)]
pub struct RemoteView {
    pub net: u16,
    pub owner: u16,
    pub kind: u8,
    /// The IDENTITY node (the character's name), or `#net`.
    pub name: String,
    /// The APPEARANCE node, if known and of someone.
    pub look: Option<Look>,
    pub level: Option<u16>,
    pub manner: Manner,
    /// What a vehicle or a passer-by is made as.
    pub model: Option<Model>,
    /// The vehicle a player is in, and the seat.
    pub seat: Option<(u16, i8)>,
    /// The way into a vehicle or out of it a player began last.
    pub way: Option<Way>,
    /// Of a vehicle, once its owner's game said it.
    pub condition: Option<Condition>,
    pub paint: Option<[u32; 2]>,
    /// The trailer behind a truck.
    pub tow: Option<u16>,
    pub dead: bool,
    pub timeline: Timeline,
    /// Local time of the last pose sample received for it.
    pub last_rx: u64,
}

/// Experience just gained, or a level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct News {
    pub gain: u32,
    pub why: Why,
    /// The level reached with it.
    pub level: Option<u16>,
    /// Local time it arrived.
    pub at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatLine {
    pub from: String,
    pub text: String,
    /// Local time it arrived.
    pub at: u64,
}

/// What the network thread knows, published under a mutex.
#[derive(Debug, Clone)]
pub struct Shared {
    pub state: ConnState,
    pub name: String,
    pub my_id: Option<u16>,
    /// The newest SPAWN (x, y, z, heading) and a count that grows with each one.
    pub spawn: Option<([f32; 4], u32)>,
    pub remotes: BTreeMap<u16, RemoteView>,
    /// Grows with each connection.
    pub session: u32,
    /// My shared entities: my number for each claimed, and all the network ids.
    pub mine: BTreeMap<u16, u16>,
    pub owned: BTreeSet<u16>,
    /// The last chat lines (at most `CHAT_KEPT`) and a count of all received.
    pub chat: VecDeque<ChatLine>,
    pub chat_seq: u64,
    pub rtt_ms: Option<u64>,
    /// Server clock = local clock + offset.
    pub offset: Option<i64>,
    /// Local time of the last datagram received.
    pub last_rx: u64,
    /// Players on the server and how many it takes, from its last INFO answer.
    pub count: Option<(u16, u16)>,
    /// Where the server lets players in, from the same answer.
    pub place: Option<[f32; 4]>,
    /// Joined with an account: its characters are chosen in the game.
    pub account: bool,
    /// The account's characters, once the server sent them.
    pub roster: Option<Arc<Roster>>,
    /// Which of them never played, and where they may begin; empty: a server that does not ask.
    pub starts: Arc<Starts>,
    pub answer: Option<Answer>,
    /// The answer to the last look or amount of money sent to be saved.
    pub saved: Option<Answer>,
    /// The character in the world.
    pub playing: Option<Entry>,
    /// What came from other players or went to them that the game may not have booked yet, as the
    /// server said last, and up to which one `playing.money` has them.
    pub dues: Vec<(i64, i64)>,
    pub dues_in: i64,
    /// What the character came in with, by the server; `None`: one that does not keep it.
    pub things: Option<(i64, things::Things)>,
    /// The report of it answered last, and whether it is kept.
    pub things_kept: Option<(u32, bool)>,
    /// What the server said to the phone, oldest first, until the phone takes it.
    pub phone: VecDeque<Says>,
    /// What the server said about homes, each with its place in all that it said.
    pub homes: VecDeque<(u64, Says)>,
    /// What the bank answered the shops last ([`crate::shops`]).
    pub teller: VecDeque<Says>,
    /// What the server said to the administrators' panel, or on its behalf, numbered from 1
    /// ([`crate::admin`], [`crate::powers`]).
    pub admin: VecDeque<(u64, Says)>,
    /// The game of the heist the player is in ([`crate::heist`]).
    pub heist: Option<crate::heist::Told>,
    /// The race they are in ([`crate::race`]).
    pub race: Option<crate::race::Told>,
    /// The deliveries of loot ([`crate::haul`]).
    pub haul: crate::haul::Told,
    /// The answers about what is robbed, oldest first.
    pub rob_said: VecDeque<Says>,
    /// The answers about what is fitted on the character's weapons ([`crate::fittings`]).
    pub arms_said: VecDeque<Says>,
    /// Where the fence and his people stand ([`crate::yas`]).
    pub fence: crate::yas::Places,
    /// Jason and Lucia ([`crate::deal`]).
    pub deal: crate::deal::Told,
    /// The raid they are in, or on their base ([`crate::raid`]), and what the server says of their
    /// group; None: an older one, which says nothing.
    pub raid: Option<crate::raid::Told>,
    pub crew: Option<seventh_house::raid::Crew>,
    /// What it said to the group's tablet ([`crate::tablet`]), numbered from 1; of number 0:
    /// something of the group changed.
    pub tablet: VecDeque<(u64, Says)>,
    /// The bag, the loot in it and the tools.
    pub kit: Arc<Kit>,
    /// The answers to what it asked about the group.
    pub phone_done: VecDeque<Answer>,
    /// The last gains, oldest first (at most `NEWS_KEPT`).
    pub news: VecDeque<News>,
    /// The player's group and invitations, once the server sent them.
    pub party: Option<Party>,
    /// The answer to the last thing the panel asked.
    pub done: Option<Answer>,
    /// What happened around the group, and when; oldest first.
    pub notices: VecDeque<(String, u64)>,
    /// Why the socket could not be made, if it could not.
    pub socket_error: Option<String>,
    /// What the other players have in hand, those that do, and whether they aim it.
    pub weapons: BTreeMap<u16, (u32, bool)>,
    /// A weapon of theirs and the parts it is made of.
    pub parts: BTreeMap<u16, (u32, Vec<u32>)>,
    /// The hour and the weather for everyone, and where the other players are however far
    /// ([`crate::sky`], [`crate::whereabouts`]).
    pub sky: Option<Sky>,
    pub places: Arc<Vec<Whereabouts>>,
    /// The server passes poses on, and those of the others not taken yet: whose, the shared clock
    /// when it came. Beside the rest, which is copied every frame.
    pub relays_bones: bool,
    pub bones: Arc<Mutex<VecDeque<(u16, u32, Bones)>>>,
    /// The others' shots and what they did to the player, not taken yet, likewise.
    pub fights: Arc<Mutex<VecDeque<Told>>>,
}

/// What another player's game told of a fight, and when it came.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Told {
    pub from: u16,
    pub at: u64,
    pub what: Act,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Act {
    /// They struck the player.
    Hit(Hit),
    /// They fired, towards there.
    Shot([f32; 3]),
}

const FIGHTS_KEPT: usize = 128;

/// Nobody takes them in the menu.
const BONES_KEPT: usize = 256;

/// The numbers of the asks that are not the menu's (which count from 1): leaving for the menu,
/// and going back in after a lost connection.
pub const ASK_LEAVE: u32 = 0;
const ASK_AGAIN: u32 = u32::MAX;
/// The numbers of what the panel asks start here ([`crate::hub`]).
pub const ASK_PANEL: u32 = 0x4000_0001;
/// The numbers of the calls the shops make to the bank start here; the phone's page counts from 1.
pub const CALL_TELLER: u32 = 0x4000_0000;
/// Those of the administrators' panel ([`crate::admin`]), up to the next.
pub const CALL_ADMIN: u32 = seventh_proto::phone::ADMIN;
/// Those of what the phone asks about the group ([`crate::phone`]).
pub const ASK_PHONE: u32 = 0x6000_0000;
/// The numbers of what is saved while playing start here.
pub const ASK_SAVE: u32 = 0x8000_0000;
/// From here on to those, the tablet's.
pub const ASK_TABLET: u32 = 0x7000_0000;

pub const CHAT_KEPT: usize = 64;
pub const NEWS_KEPT: usize = 4;
pub const NOTICES_KEPT: usize = 4;
/// Past it nobody takes them.
const PHONE_KEPT: usize = 64;
/// A picture comes in pieces, one asked after the other.
const TABLET_KEPT: usize = 24;
const TELLER_KEPT: usize = 4;
const ADMIN_KEPT: usize = 16;
const HOMES_KEPT: usize = 128;
/// Silence after WELCOME that counts as a lost connection.
pub const LOST_AFTER_MS: u64 = 8_000;
const LATE_EVERY_MS: u64 = 60_000;
/// Between tries to resolve or bind.
const RESOLVE_RETRY_MS: u64 = 10_000;
/// The server only streams who is near, so how many are on it is asked for, this often.
const COUNT_EVERY_MS: u64 = 2_000;
/// The server answers an INFO with no more bytes than it was asked with.
const INFO_BYTES: usize = 72;

impl Shared {
    pub fn new(name: &str) -> Shared {
        Shared {
            state: ConnState::Connecting,
            name: name.to_string(),
            my_id: None,
            spawn: None,
            remotes: BTreeMap::new(),
            session: 0,
            mine: BTreeMap::new(),
            owned: BTreeSet::new(),
            chat: VecDeque::new(),
            chat_seq: 0,
            rtt_ms: None,
            offset: None,
            last_rx: 0,
            count: None,
            place: None,
            account: false,
            roster: None,
            starts: Arc::default(),
            answer: None,
            saved: None,
            playing: None,
            dues: Vec::new(),
            dues_in: 0,
            things: None,
            things_kept: None,
            phone: VecDeque::new(),
            homes: VecDeque::new(),
            teller: VecDeque::new(),
            admin: VecDeque::new(),
            heist: None,
            race: None,
            haul: Default::default(),
            rob_said: VecDeque::new(),
            arms_said: VecDeque::new(),
            fence: Default::default(),
            deal: Default::default(),
            raid: None,
            crew: None,
            tablet: VecDeque::new(),
            kit: Arc::default(),
            phone_done: VecDeque::new(),
            news: VecDeque::new(),
            party: None,
            done: None,
            notices: VecDeque::new(),
            socket_error: None,
            weapons: BTreeMap::new(),
            parts: BTreeMap::new(),
            sky: None,
            places: Default::default(),
            relays_bones: false,
            bones: Default::default(),
            fights: Default::default(),
        }
    }

    pub(crate) fn hear_tablet(&mut self, says: Says) {
        let seq = self.tablet.back().map_or(0, |s| s.0) + 1;
        self.tablet.push_back((seq, says));
        while self.tablet.len() > TABLET_KEPT {
            self.tablet.pop_front();
        }
    }

    pub(crate) fn hear_admin(&mut self, says: Says) {
        let seq = self.admin.back().map_or(0, |s| s.0) + 1;
        self.admin.push_back((seq, says));
        if self.admin.len() > ADMIN_KEPT {
            self.admin.pop_front();
        }
    }

    /// The player has a character to choose before anything else.
    pub fn choosing(&self) -> bool {
        self.account && self.playing.is_none()
    }

    /// The shared clock now (u32 ms, as the poses carry it), once known.
    pub fn server_now(&self, now: u64) -> Option<u32> {
        Some((now as i64 + self.offset?) as u32)
    }

    /// The name of a speaker or an entity.
    pub fn name_of(&self, id: u16) -> String {
        if id == 0 {
            return "server".to_string();
        }
        if Some(id) == self.my_id {
            return self.name.clone();
        }
        self.remotes.get(&id).map_or_else(|| format!("#{id}"), |r| r.name.clone())
    }

    /// Players on the server, me included: what it last said, or those I see if that is more.
    pub fn players_online(&self) -> usize {
        let seen = 1 + self.remotes.values().filter(|r| r.kind == ENTITY_PLAYER && Some(r.net) != self.my_id).count();
        self.count.map_or(seen, |(players, _)| seen.max(usize::from(players)))
    }

    /// Where the player is, for Discord: numbers only, never a name.
    pub fn presence(&self) -> seventh_presence::Now {
        use seventh_presence::Now;
        if !self.state.is_welcomed() {
            return Now::Joining;
        }
        let Some(me) = &self.playing else { return Now::Choosing };
        let group = self.party.as_ref().and_then(|p| p.group.as_ref());
        Now::Online {
            level: level_of(me.xp),
            players: self.players_online() as u32,
            group: group.map_or(0, |g| g.members.iter().filter(|m| m.net != 0).count() as u32),
        }
    }
}

/// The question whose answer carries the number of players.
fn ask_count(now: u64) -> Vec<u8> {
    let mut b = info_request(now);
    b.resize(INFO_BYTES, 0);
    b
}

/// The protocol state kept between loop turns, apart from the socket.
struct Session {
    client: Client,
    name: String,
    token: Vec<u8>,
    /// Local time of each remote's last pose sample.
    last_rx: BTreeMap<u16, u64>,
    spawn_seq: u32,
    session: u32,
    chat_seq: u64,
    ways: BTreeMap<u16, Way>,
    /// How old what came of the other players was, in ms, since this local time.
    late: (u64, Vec<u32>),
    welcomed_logged: bool,
    /// Asked and not answered yet.
    asked: Vec<(u32, Ask)>,
    /// The character in the world, asked for again after a lost connection.
    playing: Option<i64>,
}

/// The protocol's side of this game, which reads poses.
fn client(name: &str, token: &[u8]) -> Client {
    let mut c = Client::with_token(name, token.to_vec());
    c.reads_bones = true;
    c
}

impl Session {
    fn new(name: &str, token: &[u8]) -> Session {
        Session {
            client: client(name, token),
            name: name.to_string(),
            token: token.to_vec(),
            last_rx: BTreeMap::new(),
            spawn_seq: 0,
            session: 1,
            ways: BTreeMap::new(),
            late: (0, Vec::new()),
            chat_seq: 0,
            welcomed_logged: false,
            asked: Vec::new(),
            playing: None,
        }
    }

    fn ask(&mut self, number: u32, ask: Ask) {
        self.client.send_blob(KIND_CHARACTER, &ask.encode(number));
        self.asked.push((number, ask));
    }

    /// A fresh client, same name and token: HELLO goes again.
    fn reconnect(&mut self) {
        self.client = client(&self.name, &self.token);
        self.session += 1;
        self.last_rx.clear();
        self.welcomed_logged = false;
        self.asked.clear();
    }

    /// Feeds one datagram and notes whose poses it carried. Whether there was anything in it but
    /// bones, and whether there were bones.
    fn on_datagram(&mut self, b: &[u8], now: u64) -> (bool, bool) {
        let (mut more, mut bones) = (false, false);
        for part in small::parts(b) {
            let bone = is_bones(part);
            (more, bones) = (more | !bone, bones | bone);
            self.on_message(part, now);
        }
        (more, bones)
    }

    fn on_message(&mut self, b: &[u8], now: u64) {
        for m in small::moves(b).iter().flatten() {
            self.last_rx.insert(m.net, now);
            let of = self.client.remotes.get(&m.net).filter(|r| r.kind == ENTITY_PLAYER);
            let new = of.is_some_and(|r| r.timeline.last_t().is_none_or(|t| tdiff(m.t, t) > 0));
            if let Some(t) = self.client.server_now(now).filter(|_| new) {
                self.late.1.push(tdiff(t, m.t).max(0) as u32);
            }
        }
        if now.saturating_sub(self.late.0) >= LATE_EVERY_MS {
            let mut all = std::mem::take(&mut self.late.1);
            self.late.0 = now;
            if !all.is_empty() {
                all.sort_unstable();
                let at = |part: usize| all[(all.len() - 1) * part / 100];
                tracing::info!(
                    "online: the others' moves of the last minute came {} ms after they were made, 95 of 100 within {} ms, at worst {} ms; {:?} ms to the server and back",
                    at(50),
                    at(95),
                    at(100),
                    self.client.clock.rtt_ms
                );
            }
        }
        self.client.on_message(b, now);
    }

    /// The bones that came: they come most often, and nothing else is copied for them.
    fn publish_bones(&mut self, shared: &mut Shared, now: u64) {
        shared.relays_bones = self.client.relays_bones;
        let bones = std::mem::take(&mut self.client.bones);
        if let (Some(clock), false) = (self.client.server_now(now), bones.is_empty()) {
            let mut kept = shared.bones.lock().unwrap_or_else(|e| e.into_inner());
            kept.extend(bones.into_iter().map(|(net, b)| (net, clock, b)));
            let over = kept.len().saturating_sub(BONES_KEPT);
            kept.drain(..over);
        }
    }

    /// Copies what the client knows into `shared`, taking what is to be taken (spawn, chat).
    fn publish(&mut self, shared: &mut Shared, now: u64, state: ConnState) {
        let changed = shared.state != state;
        if changed {
            match &state {
                ConnState::Welcomed { id } => {
                    tracing::info!("online: welcomed as player {id} (rtt {:?} ms)", self.client.clock.rtt_ms)
                }
                ConnState::Refused(why) => tracing::warn!("online: refused by the server: {why}"),
                ConnState::Lost => tracing::warn!("online: nothing heard for {} s: reconnecting", LOST_AFTER_MS / 1000),
                ConnState::Connecting => tracing::info!("online: connecting"),
            }
        }
        shared.state = state;
        shared.my_id = self.client.id;
        shared.rtt_ms = self.client.clock.rtt_ms;
        shared.offset = self.client.clock.offset;
        shared.session = self.session;
        self.publish_bones(shared, now);
        shared.mine.clone_from(&self.client.mine);
        shared.owned.clone_from(&self.client.owned);
        if let Some(s) = self.client.spawn.take() {
            self.spawn_seq = self.spawn_seq.wrapping_add(1);
            shared.spawn = Some((s, self.spawn_seq));
            tracing::info!("online: spawn at {:.1} {:.1} {:.1}, heading {:.2}", s[0], s[1], s[2], s[3]);
        }
        self.ways.retain(|_, w| now.saturating_sub(w.at) < WAY_LASTS_MS);
        let mut fights = Vec::new();
        for (net, _, event, data) in std::mem::take(&mut self.client.events) {
            // No two of one player at one time: the next is told from the last by it.
            let at = self.ways.get(&net).map_or(now, |w| now.max(w.at + 1));
            match event {
                EVENT_ENTER_VEHICLE => {
                    let into = read_vehicle(&data).filter(|v| v.0 != 0);
                    self.ways.insert(net, Way { into, out: false, at });
                }
                EVENT_LEAVE_VEHICLE => {
                    self.ways.insert(net, Way { into: None, out: true, at });
                }
                EVENT_HIT => {
                    let hit = Hit::decode(&data).filter(|h| Some(h.victim) == self.client.id || self.client.owned.contains(&h.victim));
                    fights.extend(hit.map(|h| Told { from: net, at: now, what: Act::Hit(h) }));
                }
                EVENT_SHOOT => {
                    let to = read_shot(&data).filter(|to| to.iter().all(|v| v.is_finite()));
                    fights.extend(to.map(|to| Told { from: net, at: now, what: Act::Shot(to) }));
                }
                _ => {}
            }
        }
        if !fights.is_empty() {
            let mut kept = shared.fights.lock().unwrap_or_else(|e| e.into_inner());
            kept.extend(fights);
            let over = kept.len().saturating_sub(FIGHTS_KEPT);
            kept.drain(..over);
        }
        shared.remotes.clear();
        shared.weapons.clear();
        shared.parts.clear();
        for (net, r) in &self.client.remotes {
            let weapon = r.nodes.get(&NODE_WEAPON).and_then(|(_, d)| read_weapon(d));
            if let Some((hash, aims)) = weapon.and_then(|w| Some((u32::try_from(w.0).ok()?, w.1))).filter(|w| w.0 != 0) {
                shared.weapons.insert(*net, (hash, aims));
            }
            if let Some(made) = r.nodes.get(&NODE_PARTS).and_then(|(_, d)| read_parts(d)) {
                shared.parts.insert(*net, made);
            }
            let name = r
                .nodes
                .get(&NODE_IDENTITY)
                .and_then(|(_, d)| std::str::from_utf8(d).ok())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| format!("#{net}"));
            let look = r.nodes.get(&NODE_APPEARANCE).and_then(|(_, d)| Look::decode(d)).filter(|l| l.model != 0);
            let level = r.nodes.get(&NODE_LEVEL).and_then(|(_, d)| Some(u16::from_le_bytes(d[..].try_into().ok()?)));
            let manner = r.nodes.get(&NODE_MANNER).and_then(|(_, d)| Manner::decode(d)).unwrap_or_default();
            let model = r.nodes.get(&NODE_MODEL).and_then(|(_, d)| Model::decode(d));
            let seat = r.nodes.get(&NODE_VEHICLE).and_then(|(_, d)| read_vehicle(d)).filter(|v| v.0 != 0);
            let dead = r.nodes.get(&NODE_HEALTH).and_then(|(_, d)| read_health(d)).is_some_and(|h| h.1);
            shared.remotes.insert(
                *net,
                RemoteView {
                    net: *net,
                    owner: r.owner,
                    kind: r.kind,
                    name,
                    look,
                    level,
                    manner,
                    model,
                    seat,
                    way: self.ways.get(net).copied(),
                    condition: r.nodes.get(&NODE_CONDITION).and_then(|(_, d)| Condition::decode(d)),
                    paint: r.nodes.get(&seventh_proto::NODE_PAINT).and_then(|(_, d)| seventh_proto::read_paint(d)),
                    tow: r.nodes.get(&seventh_proto::NODE_TOW).and_then(|(_, d)| seventh_proto::read_tow(d)),
                    dead,
                    timeline: r.timeline.clone(),
                    last_rx: self.last_rx.get(net).copied().unwrap_or(0),
                },
            );
        }
        for (from, text) in std::mem::take(&mut self.client.chat) {
            let from = shared.name_of(from);
            tracing::info!("online: chat <{from}> {text}");
            shared.chat.push_back(ChatLine { from, text, at: now });
            while shared.chat.len() > CHAT_KEPT {
                shared.chat.pop_front();
            }
            self.chat_seq += 1;
        }
        shared.chat_seq = self.chat_seq;
        if !shared.state.is_welcomed() {
            shared.roster = None;
            shared.starts = Arc::default();
            shared.answer = None;
            shared.party = None;
            shared.dues.clear();
            shared.sky = None;
            shared.places = Default::default();
            shared.things = None;
            shared.heist = None;
            shared.race = None;
            shared.haul = Default::default();
            (shared.raid, shared.crew) = (None, None);
            shared.kit = Arc::default();
            (shared.rob_said, shared.arms_said, shared.fence, shared.deal) = Default::default();
        }
        if std::mem::take(&mut self.client.places_new) && shared.state.is_welcomed() {
            shared.places = Arc::new(self.client.whereabouts());
        }
        for (kind, body) in std::mem::take(&mut self.client.blobs) {
            match kind {
                KIND_ROSTER => self.on_roster(shared, &body),
                KIND_STARTS => shared.starts = Arc::new(Starts::decode(&body).unwrap_or_default()),
                KIND_ANSWER => self.on_answer(shared, &body),
                KIND_LEVEL => on_level(shared, &body, now),
                KIND_SKY => shared.sky = Sky::decode(&body).or(shared.sky),
                KIND_WHERE => shared.places = Arc::new(decode_where(&body).unwrap_or_default()),
                KIND_GROUP => on_party(shared, &body, now),
                KIND_DUES => shared.dues = Dues::decode(&body).unwrap_or_default().0,
                KIND_THINGS_SAYS => match things::Says::decode(&body) {
                    Some(things::Says::Has { character, things }) => shared.things = Some((character, things)),
                    Some(things::Says::Kept { number, ok }) => shared.things_kept = Some((number, ok)),
                    None => {}
                },
                KIND_PHONE_SAYS => {
                    let (panel, says) = Says::decode(&body).into_iter().partition::<Vec<_>, _>(|s| (CALL_ADMIN..ASK_PHONE).contains(&s.number));
                    for says in panel {
                        match says.number {
                            heist::PLAY => shared.heist = serde_json::from_str::<Option<heist::Play>>(&says.body).ok().flatten().map(|p| (Arc::new(p), now)),
                            // Whether money was taken is seen by what is left of it.
                            n if (heist::PLAY..=heist::PLAY + crate::heist::ASKS).contains(&n) => {}
                            loot::KIT => shared.kit = Arc::new(serde_json::from_str(&says.body).unwrap_or_default()),
                            _ if crate::yas::hear(&mut shared.fence, &says) => {}
                            _ if crate::deal::hear(&mut shared.deal, &says) => {}
                            _ if crate::rob::hear(shared, &says) => {}
                            _ if crate::fittings::hear(shared, &says) => {}
                            _ if crate::race::hear(&mut shared.race, &says, now) => {}
                            _ if crate::haul::hear(&mut shared.haul, &says, now) => {}
                            n if (raid::TABLET..raid::END).contains(&n) => shared.hear_tablet(says),
                            _ if crate::raid::hear(&mut shared.raid, &mut shared.crew, &says, now) => {}
                            _ => shared.hear_admin(says),
                        }
                    }
                    let (bank, page) = says.into_iter().partition::<Vec<_>, _>(|s| s.number >= CALL_TELLER);
                    shared.teller.extend(bank);
                    while shared.teller.len() > TELLER_KEPT {
                        shared.teller.pop_front();
                    }
                    if page.iter().any(|s| s.number == 0 && s.body.contains(r#""push":"crew""#)) {
                        shared.hear_tablet(Says { number: 0, ok: true, body: String::new() });
                    }
                    shared.phone.extend(page);
                    while shared.phone.len() > PHONE_KEPT {
                        shared.phone.pop_front();
                    }
                }
                KIND_HOME_SAYS => {
                    if let Some(says) = Says::decode(&body) {
                        let seq = shared.homes.back().map_or(0, |s| s.0) + 1;
                        shared.homes.push_back((seq, says));
                        while shared.homes.len() > HOMES_KEPT {
                            shared.homes.pop_front();
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn on_roster(&mut self, shared: &mut Shared, body: &[u8]) {
        let Some(roster) = Roster::decode(body) else {
            tracing::warn!("online: a list of characters that cannot be read");
            return;
        };
        let first = shared.roster.replace(Arc::new(roster)).is_none();
        // Back after a lost connection: into the world again, not to the menu.
        if first && let Some(id) = self.playing {
            self.ask(ASK_AGAIN, Ask::Play { id });
        }
    }

    fn on_answer(&mut self, shared: &mut Shared, body: &[u8]) {
        let Some(answer) = Answer::decode(body) else { return };
        let Some(i) = self.asked.iter().position(|a| a.0 == answer.ask) else { return };
        let (_, ask) = self.asked.remove(i);
        if let Err(why) = &answer.result {
            tracing::info!("online: the server says no: {why}");
        }
        match (ask, &answer.result) {
            (Ask::Play { id } | Ask::PlayAt { id, .. }, Ok(_)) => {
                shared.playing = shared.roster.as_ref().and_then(|r| r.characters.iter().find(|c| c.id == id)).cloned();
                self.playing = shared.playing.as_ref().map(|c| c.id);
                // The server said them before this answer.
                shared.dues_in = shared.dues.iter().map(|d| d.0).max().unwrap_or(0);
                if let Some(c) = &shared.playing {
                    shared.name = c.name.clone();
                    tracing::info!("online: in the world as {:?}", c.name);
                }
            }
            (Ask::Play { .. } | Ask::PlayAt { .. }, Err(_)) | (Ask::Leave, Ok(_)) => {
                self.playing = None;
                shared.playing = None;
                shared.party = None;
            }
            (Ask::Change { id, look }, Ok(_)) => {
                if let Some(c) = shared.playing.as_mut().filter(|c| c.id == id) {
                    c.look = look;
                }
            }
            (Ask::Manner { id, manner }, Ok(_)) => {
                if let Some(c) = shared.playing.as_mut().filter(|c| c.id == id) {
                    c.manner = manner;
                }
            }
            (Ask::Money { id, money, due }, Ok(_)) => {
                if let Some(c) = shared.playing.as_mut().filter(|c| c.id == id) {
                    (c.money, shared.dues_in) = (money, due);
                }
            }
            _ => {}
        }
        if (ASK_SAVE..ASK_AGAIN).contains(&answer.ask) {
            shared.saved = Some(answer);
        } else if (ASK_TABLET..ASK_SAVE).contains(&answer.ask) {
            let (ok, body) = answer.result.map_or_else(|why| (false, why), |_| (true, "null".into()));
            shared.hear_tablet(Says { number: answer.ask, ok, body });
        } else if (ASK_PHONE..ASK_SAVE).contains(&answer.ask) {
            shared.phone_done.push_back(answer);
        } else if (ASK_PANEL..ASK_PHONE).contains(&answer.ask) {
            shared.done = Some(answer);
        } else {
            shared.answer = Some(answer);
        }
    }
}

/// What the server counted: the character's experience, and what was gained.
fn on_level(shared: &mut Shared, body: &[u8], now: u64) {
    let (Some(g), Some(c)) = (Gain::decode(body), shared.playing.as_mut()) else { return };
    let (before, level) = (level_of(c.xp), level_of(g.xp));
    c.xp = g.xp;
    if g.gain == 0 {
        return;
    }
    tracing::info!("online: +{} xp ({:?}), {} in all, level {level}", g.gain, g.why, g.xp);
    shared.news.push_back(News { gain: g.gain, why: g.why, level: (level > before).then_some(level), at: now });
    while shared.news.len() > NEWS_KEPT {
        shared.news.pop_front();
    }
}

fn on_party(shared: &mut Shared, body: &[u8], now: u64) {
    let Some(party) = Party::decode(body) else {
        tracing::warn!("online: a group that cannot be read");
        return;
    };
    let me = shared.playing.as_ref().map_or(0, |c| c.id);
    for text in told(shared.party.as_ref(), &party, me) {
        tracing::info!("online: group: {text}");
        shared.notices.push_back((text, now));
        while shared.notices.len() > NOTICES_KEPT {
            shared.notices.pop_front();
        }
    }
    shared.party = Some(party);
}

/// What changed around the group, for the player; coming in, only the invitations that wait.
fn told(before: Option<&Party>, after: &Party, me: i64) -> Vec<String> {
    let mut out = Vec::new();
    let known = |g: i64| before.is_some_and(|b| b.invites.iter().any(|i| i.group == g));
    for i in after.invites.iter().filter(|i| !known(i.group)) {
        out.push(format!("{} t'invite dans le groupe « {} »", i.from, i.name));
    }
    let Some(before) = before else { return out };
    match (&before.group, &after.group) {
        (Some(b), Some(a)) if a.id == b.id => {
            for m in a.members.iter().filter(|m| m.id != me) {
                match b.members.iter().find(|x| x.id == m.id) {
                    None => out.push(format!("{} a rejoint le groupe", m.name)),
                    Some(x) if x.net == 0 && m.net != 0 => out.push(format!("{} est en ligne", m.name)),
                    _ => {}
                }
            }
            for m in b.members.iter().filter(|m| a.members.iter().all(|x| x.id != m.id)) {
                out.push(format!("{} n'est plus dans le groupe", m.name));
            }
            if a.name != b.name {
                out.push(format!("Le groupe s'appelle maintenant « {} »", a.name));
            }
            if a.chief != b.chief {
                match a.members.iter().find(|m| m.id == a.chief) {
                    Some(m) if m.id == me => out.push("Tu es maintenant le chef du groupe".into()),
                    Some(m) => out.push(format!("{} est maintenant le chef du groupe", m.name)),
                    None => {}
                }
            }
        }
        (Some(b), None) => out.push(format!("Tu n'es plus dans le groupe « {} »", b.name)),
        _ => {}
    }
    out
}

fn resolve(server: &str) -> Result<SocketAddr, String> {
    let addrs: Vec<SocketAddr> = server.to_socket_addrs().map_err(|e| format!("the server's address: {e}"))?.collect();
    addrs.iter().find(|a| a.is_ipv4()).or(addrs.first()).copied().ok_or_else(|| "the server has no address".to_string())
}

fn open(server: &str) -> Result<UdpSocket, String> {
    let addr = resolve(server)?;
    let bind: SocketAddr = if addr.is_ipv4() { "0.0.0.0:0".parse().unwrap() } else { "[::]:0".parse().unwrap() };
    let sock = UdpSocket::bind(bind).map_err(|e| format!("bind: {e}"))?;
    sock.connect(addr).map_err(|e| format!("connect: {e}"))?;
    sock.set_nonblocking(true).map_err(|e| format!("non-blocking: {e}"))?;
    tracing::info!("online: UDP socket open");
    Ok(sock)
}

/// Starts the network thread. Returns what it publishes and the channel into it.
pub fn start(cfg: &Config) -> Result<(Arc<Mutex<Shared>>, Sender<Outgoing>), String> {
    let shared = Arc::new(Mutex::new(Shared { account: !cfg.token.is_empty(), ..Shared::new(&cfg.name) }));
    let (tx, rx) = channel::<Outgoing>();
    let server = cfg.server.clone();
    let name = cfg.name.clone();
    let token = cfg.token.clone();
    let published = shared.clone();
    std::thread::Builder::new()
        .name("7th-online-net".into())
        .spawn(move || run(&server, &name, &token, rx, published))
        .map_err(|e| format!("the network thread did not start: {e}"))?;
    Ok((shared, tx))
}

/// Somebody's pose, and nothing else.
fn is_bones(b: &[u8]) -> bool {
    matches!(seventh_proto::pose::from_server(b), Some(seventh_proto::pose::FromServer::Of(..)))
}

/// What comes waits at most this long for the thread.
const WAIT_MS: u64 = 1;

fn run(server: &str, name: &str, token: &[u8], rx: Receiver<Outgoing>, shared: Arc<Mutex<Shared>>) {
    let mut session = Session::new(name, token);
    let mut socket: Option<UdpSocket> = None;
    let mut next_open = 0u64;
    let mut last_rx = 0u64;
    let mut lost = false;
    let mut last_publish = 0u64;
    let mut next_count = 0u64;
    let mut buf = [0u8; 2048];
    loop {
        let mut now = crate::now_ms();
        // Orders: wait a little for one, then take all that are there.
        let mut orders = Vec::new();
        let wait = if session.client.id.is_some() { WAIT_MS } else { 5 };
        match rx.recv_timeout(Duration::from_millis(wait)) {
            Ok(o) => orders.push(o),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        while let Ok(o) = rx.try_recv() {
            orders.push(o);
        }
        now = now.max(crate::now_ms());
        let mut bye = false;
        for o in orders {
            match o {
                Outgoing::Move(p) => {
                    if let Some(net) = session.client.id {
                        session.client.send_move(net, p, now);
                    }
                }
                Outgoing::Bones(b) => {
                    if let Some(t) = session.client.server_now(now) {
                        session.client.send_bones(&Bones { t, ..b });
                    }
                }
                Outgoing::Node { node, data } => {
                    if let Some(net) = session.client.id {
                        session.client.set_node(net, node, data);
                    }
                }
                Outgoing::MoveOf { net, pose } => {
                    if session.client.owned.contains(&net) {
                        session.client.send_move(net, pose, now);
                    }
                }
                Outgoing::NodeOf { net, node, data } => {
                    if session.client.owned.contains(&net) {
                        session.client.set_node(net, node, data);
                    }
                }
                Outgoing::EventOf { net, event, data } => {
                    if session.client.owned.contains(&net) {
                        session.client.event(net, event, data, now);
                    }
                }
                Outgoing::Claim { local, kind } if session.client.id.is_some() => session.client.claim(local, kind),
                Outgoing::Claim { .. } => {}
                Outgoing::Release { net } => session.client.release(net),
                Outgoing::Take { net } => session.client.take(net),
                Outgoing::Give { net, to } => session.client.give(net, to),
                Outgoing::Say(text) => session.client.say(&text),
                Outgoing::Call(call) => session.client.send_blob(KIND_PHONE, &call.encode()),
                Outgoing::Home(call) => session.client.send_blob(KIND_HOME, &call.encode()),
                Outgoing::Deed(deed) => session.client.send_blob(KIND_DEED, &deed.encode()),
                Outgoing::Things(report) => session.client.send_blob(KIND_THINGS, &report.encode()),
                Outgoing::Ask { number, ask } => session.ask(number, ask),
                Outgoing::Report { kind, text } if session.client.refused.is_none() => session.client.report(kind, &text),
                Outgoing::Report { .. } => {}
                Outgoing::Event { event, data } => {
                    if let Some(net) = session.client.id {
                        session.client.event(net, event, data, now);
                    }
                }
                Outgoing::Bye => bye = true,
            }
        }
        if socket.is_none() && now >= next_open {
            match open(server) {
                Ok(s) => {
                    socket = Some(s);
                    shared.lock().unwrap_or_else(|e| e.into_inner()).socket_error = None;
                }
                Err(e) => {
                    tracing::warn!("online: {e}; again in {} s", RESOLVE_RETRY_MS / 1000);
                    shared.lock().unwrap_or_else(|e| e.into_inner()).socket_error = Some(e);
                    next_open = now + RESOLVE_RETRY_MS;
                }
            }
        }
        let (mut received, mut bones) = (false, false);
        if let Some(s) = &socket {
            loop {
                match s.recv(&mut buf) {
                    // Not a sign that the session lives: a server that was restarted answers it
                    // too, and has to be heard as silent for HELLO to go again.
                    Ok(n) if ServerInfo::decode(&buf[..n]).is_some() => {
                        if let Some(i) = ServerInfo::decode(&buf[..n]) {
                            let mut sh = shared.lock().unwrap_or_else(|e| e.into_inner());
                            sh.count = Some((i.players, i.max));
                            sh.place = i.spawn.or(sh.place);
                        }
                    }
                    Ok(n) => {
                        last_rx = now;
                        let (more, bone) = session.on_datagram(&buf[..n], now);
                        (received, bones) = (received | more, bones | bone);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                    // ICMP port unreachable surfaces here on Windows: the server is not up yet.
                    Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => break,
                    Err(e) => {
                        tracing::debug!("online: recv: {e}");
                        break;
                    }
                }
            }
            if bye {
                // Nothing answers a BYE: said again in case one is lost on the way.
                for _ in 0..3 {
                    let _ = s.send(&session.client.bye());
                }
            } else if session.client.id.is_some() && now >= next_count {
                next_count = now + COUNT_EVERY_MS;
                let _ = s.send(&ask_count(now));
            }
            for d in session.client.tick(now) {
                if let Err(e) = s.send(&d) {
                    if e.kind() != std::io::ErrorKind::ConnectionReset && e.kind() != std::io::ErrorKind::WouldBlock {
                        tracing::debug!("online: send: {e}");
                    }
                }
            }
        }
        // Silence after WELCOME: start over.
        if session.client.id.is_some() && last_rx != 0 && now.saturating_sub(last_rx) >= LOST_AFTER_MS {
            session.reconnect();
            lost = true;
        }
        let state = if let Some(id) = session.client.id {
            lost = false;
            ConnState::Welcomed { id }
        } else if let Some(why) = &session.client.refused {
            ConnState::Refused(why.clone())
        } else if lost {
            ConnState::Lost
        } else {
            ConnState::Connecting
        };
        if received || now.saturating_sub(last_publish) >= 250 || bye {
            last_publish = now;
            let mut sh = shared.lock().unwrap_or_else(|e| e.into_inner());
            if received {
                sh.last_rx = last_rx;
            }
            session.publish(&mut sh, now, state);
        } else if bones {
            let mut sh = shared.lock().unwrap_or_else(|e| e.into_inner());
            sh.last_rx = last_rx;
            session.publish_bones(&mut sh, now);
        }
        if bye {
            tracing::info!("online: left the server");
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seventh_proto::Msg;
    use seventh_proto::blob::split;
    use seventh_proto::Item;

    fn welcome(s: &mut Session, now: u64) {
        s.on_datagram(&Msg::Welcome { id: 7, tick_hz: 20, server_ms: 1_000_000 }.encode(), now);
    }

    #[test]
    fn publish_takes_spawn_and_chat_and_names_remotes() {
        let mut s = Session::new("me", &[]);
        let mut sh = Shared::new("me");
        welcome(&mut s, 100);
        s.on_datagram(&Msg::Rel { seq: 1, item: Item::Entity { net: 3, owner: 3, kind: 1, local: 0 } }.encode(), 101);
        s.on_datagram(
            &Msg::Rel { seq: 2, item: Item::Node { net: 3, node: NODE_IDENTITY, version: 1, data: b"Bob".to_vec() } }.encode(),
            102,
        );
        s.on_datagram(
            &Msg::Rel { seq: 3, item: Item::Node { net: 3, node: NODE_APPEARANCE, version: 1, data: Look::plain(0xABC).encode() } }
                .encode(),
            103,
        );
        s.on_datagram(&Msg::Rel { seq: 4, item: Item::Spawn { pos: [1.0, 2.0, 3.0], heading: 0.5 } }.encode(), 104);
        s.on_datagram(&Msg::Rel { seq: 5, item: Item::Chat { from: 3, text: "hi".into() } }.encode(), 105);
        s.on_datagram(&Msg::Rel { seq: 6, item: Item::Chat { from: 0, text: "welcome".into() } }.encode(), 105);
        s.on_datagram(
            &Msg::Snapshot { tick: 1, moved: vec![seventh_proto::Moved { net: 3, t: 1_000_050, pose: Pose::default() }] }.encode(),
            106,
        );
        s.publish(&mut sh, 110, ConnState::Welcomed { id: 7 });
        assert_eq!(sh.my_id, Some(7));
        assert_eq!(sh.spawn, Some(([1.0, 2.0, 3.0, 0.5], 1)));
        let r = &sh.remotes[&3];
        assert_eq!(r.name, "Bob");
        assert_eq!(r.look.map(|l| l.model), Some(0xABC));
        assert_eq!(r.timeline.len(), 1);
        assert_eq!(r.last_rx, 106);
        assert_eq!(sh.chat.len(), 2);
        assert_eq!((sh.chat[0].from.as_str(), sh.chat[0].text.as_str()), ("Bob", "hi"));
        assert_eq!(sh.chat[1].from, "server");
        assert_eq!(sh.chat_seq, 2);
        assert!(s.client.spawn.is_none() && s.client.chat.is_empty());
        // A second publish keeps the spawn count: nothing new arrived.
        s.publish(&mut sh, 120, ConnState::Welcomed { id: 7 });
        assert_eq!(sh.spawn, Some(([1.0, 2.0, 3.0, 0.5], 1)));
        assert_eq!(sh.name_of(7), "me");
        assert_eq!(sh.name_of(3), "Bob");
        assert_eq!(sh.name_of(9), "#9");
        assert_eq!(sh.server_now(200), Some(1_000_000 + 100));
    }

    #[test]
    fn reconnect_makes_a_fresh_client_that_says_hello_again() {
        let mut s = Session::new("me", &[1; 32]);
        welcome(&mut s, 100);
        assert_eq!(s.client.id, Some(7));
        let _ = s.client.tick(200);
        s.reconnect();
        assert_eq!(s.client.id, None);
        let out = s.client.tick(300);
        assert_eq!(out.len(), 1);
        assert!(matches!(Msg::decode(&out[0]), Some(Msg::Hello { name, token, .. }) if name == "me" && token == vec![1; 32]));
    }

    #[test]
    fn a_character_is_chosen_then_taken_up_again_after_a_lost_connection() {
        let roster = Roster {
            max: 5,
            last: 4,
            characters: vec![Entry { id: 4, name: "Ana".into(), look: Look::plain(seventh_proto::wardrobe::WOMAN), money: 0, xp: 0, manner: Manner::default() }],
        };
        let on = ConnState::Welcomed { id: 7 };
        // The server's reliable items are numbered from 1 in each session.
        let send = |s: &mut Session, seq: &mut u32, kind: u8, body: &[u8]| {
            for item in split(kind, body) {
                *seq += 1;
                s.on_datagram(&Msg::Rel { seq: *seq, item }.encode(), 100);
            }
        };
        let mut s = Session::new("Joueur", &[1; 32]);
        let mut sh = Shared { account: true, ..Shared::new("Joueur") };
        let mut seq = 0;
        welcome(&mut s, 100);
        let place = seventh_proto::starts::Start { name: "La plage".into(), ..Default::default() };
        let starts = Starts { fresh: vec![4], places: vec![place] };
        send(&mut s, &mut seq, KIND_STARTS, &starts.encode());
        send(&mut s, &mut seq, KIND_ROSTER, &roster.encode());
        s.publish(&mut sh, 110, on.clone());
        assert_eq!(*sh.starts, starts);
        assert!(sh.choosing() && sh.roster.as_deref() == Some(&roster));
        s.ask(1, Ask::PlayAt { id: 4, at: 0 });
        send(&mut s, &mut seq, KIND_ANSWER, &Answer { ask: 1, result: Ok(4) }.encode());
        s.publish(&mut sh, 120, on.clone());
        assert!(!sh.choosing() && sh.playing.as_ref() == Some(&roster.characters[0]));
        assert_eq!(sh.name_of(7), "Ana");
        // What the server counts: the first word is where the character is, no news.
        let gain = |xp, gain| Gain { xp, gain, why: Why::Escape }.encode();
        send(&mut s, &mut seq, KIND_LEVEL, &gain(100, 0));
        s.publish(&mut sh, 121, on.clone());
        assert_eq!((sh.playing.as_ref().map(|c| c.xp), sh.news.len()), (Some(100), 0));
        send(&mut s, &mut seq, KIND_LEVEL, &gain(108, 8));
        send(&mut s, &mut seq, KIND_LEVEL, &gain(250, 142));
        s.publish(&mut sh, 122, on.clone());
        let news: Vec<_> = sh.news.iter().map(|n| (n.gain, n.level, n.at)).collect();
        assert_eq!(news, [(8, None, 122), (142, Some(2), 122)]);
        // Each answer of the phone's lane goes to who asked: the administrators' panel, the shops.
        for number in [CALL_ADMIN, heist::PLAY + 1, ASK_PHONE - 1, CALL_TELLER + 1] {
            send(&mut s, &mut seq, KIND_PHONE_SAYS, &Says { number, ok: true, body: "{}".into() }.encode());
        }
        s.publish(&mut sh, 123, on.clone());
        assert_eq!(sh.admin.iter().map(|a| (a.0, a.1.number)).collect::<Vec<_>>(), [(1, CALL_ADMIN), (2, ASK_PHONE - 1)]);
        assert_eq!(sh.teller.iter().map(|a| a.number).collect::<Vec<_>>(), [CALL_TELLER + 1]);
        let play = serde_json::to_string(&crate::heist::tests::play(0)).unwrap();
        send(&mut s, &mut seq, KIND_PHONE_SAYS, &Says { number: loot::KIT, ok: true, body: r#"{"bag":"sport","load":{"bills":4},"tools":[["drill",2]]}"#.into() }.encode());
        send(&mut s, &mut seq, KIND_PHONE_SAYS, &Says { number: heist::PLAY, ok: true, body: play }.encode());
        s.publish(&mut sh, 124, on.clone());
        assert!(crate::heist::on(&sh).is_some_and(|t| t.0.money == 60_000 && t.1 == 124));
        assert_eq!((sh.kit.room_left(), sh.kit.uses(loot::Tool::Drill)), (26 * loot::KG, 2));
        send(&mut s, &mut seq, KIND_PHONE_SAYS, &Says { number: heist::PLAY, ok: true, body: "null".into() }.encode());
        s.publish(&mut sh, 125, on.clone());
        assert!(sh.heist.is_none());
        sh.playing.as_mut().unwrap().xp = 0;
        // Lost, then back: asked for again without going through the menu.
        s.reconnect();
        s.publish(&mut sh, 130, ConnState::Lost);
        assert!(!sh.choosing() && sh.roster.is_none());
        let mut seq = 0;
        welcome(&mut s, 140);
        send(&mut s, &mut seq, KIND_ROSTER, &roster.encode());
        s.publish(&mut sh, 150, on.clone());
        assert_eq!(s.asked, vec![(ASK_AGAIN, Ask::Play { id: 4 })]);
        // Refused this time (deleted elsewhere): the menu.
        send(&mut s, &mut seq, KIND_ANSWER, &Answer { ask: ASK_AGAIN, result: Err("not found".into()) }.encode());
        s.publish(&mut sh, 160, on.clone());
        assert!(sh.choosing());
        // And left on purpose.
        s.ask(2, Ask::Play { id: 4 });
        send(&mut s, &mut seq, KIND_ANSWER, &Answer { ask: 2, result: Ok(4) }.encode());
        s.ask(ASK_LEAVE, Ask::Leave);
        send(&mut s, &mut seq, KIND_ANSWER, &Answer { ask: ASK_LEAVE, result: Ok(0) }.encode());
        s.publish(&mut sh, 170, on);
        assert!(sh.choosing() && s.playing.is_none());
    }

    #[test]
    fn discord_is_told_where_the_player_is_and_no_name() {
        use seventh_presence::Now;
        use seventh_proto::group::{Group, Member};
        let mut sh = Shared::new("Ana");
        assert_eq!(sh.presence(), Now::Joining);
        sh.state = ConnState::Welcomed { id: 7 };
        sh.my_id = Some(7);
        sh.count = Some((3, 32));
        assert_eq!(sh.presence(), Now::Choosing);
        let look = Look::plain(seventh_proto::wardrobe::WOMAN);
        sh.playing = Some(Entry { id: 4, name: "Ana".into(), look, money: 9, xp: 0, manner: Manner::default() });
        assert_eq!(sh.presence(), Now::Online { level: 0, players: 3, group: 0 });
        let member = |id, net| Member { id, name: "Bea".into(), level: 1, net };
        let group = Group { id: 1, name: "Les Rois".into(), chief: 4, members: vec![member(4, 7), member(5, 8), member(6, 0)], invited: vec![] };
        sh.party = Some(Party { group: Some(group), invites: vec![] });
        assert_eq!(sh.presence(), Now::Online { level: 0, players: 3, group: 2 }, "who is away is not counted");
        let said = seventh_presence::activity(sh.presence(), 0).to_string();
        assert!(["Ana", "Bea", "Rois"].iter().all(|n| !said.contains(n)), "{said}");
    }

    #[test]
    fn the_count_is_everyone_on_the_server_me_included() {
        let mut sh = Shared::new("me");
        sh.my_id = Some(7);
        assert_eq!(sh.players_online(), 1, "alone, before the server said anything");
        sh.count = Some((1, 32));
        assert_eq!(sh.players_online(), 1);
        for (net, kind) in [(1u16, ENTITY_PLAYER), (2, ENTITY_PLAYER), (3, seventh_proto::ENTITY_VEHICLE)] {
            sh.remotes.insert(
                net,
                RemoteView { net, owner: net, kind, name: String::new(), look: None, level: None, manner: Manner::default(), model: None, seat: None, way: None, condition: None, paint: None, tow: None, dead: false, timeline: Timeline::default(), last_rx: 0 },
            );
        }
        assert_eq!(sh.players_online(), 3, "two came in since the last answer; a car is nobody");
        sh.count = Some((12, 32));
        assert_eq!(sh.players_online(), 12, "the far ones count too");
    }

    /// The thread against a server that says WELCOME, then only answers INFO, as one that was
    /// restarted does: the count arrives, and the silence is still heard.
    #[test]
    fn the_thread_asks_for_the_count_and_says_bye() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        server.set_read_timeout(Some(Duration::from_millis(500))).unwrap();
        let addr = server.local_addr().unwrap().to_string();
        let shared = Arc::new(Mutex::new(Shared::new("me")));
        let (tx, rx) = channel();
        let published = shared.clone();
        let thread = std::thread::spawn(move || run(&addr, "me", &[], rx, published));
        let mut buf = [0u8; 1500];
        let begin = std::time::Instant::now();
        let (mut said_bye, mut byes) = (false, 0);
        while byes == 0 {
            assert!(begin.elapsed() < Duration::from_secs(10), "no BYE");
            let Ok((n, from)) = server.recv_from(&mut buf) else { continue };
            let b = &buf[..n];
            if let Some(t) = seventh_proto::read_info_request(b) {
                let info = ServerInfo { t, version: seventh_proto::VERSION, name: "7th".into(), players: 305, max: 512, spawn: Some([0.0; 4]) };
                let answer = info.encode();
                assert!(answer.len() <= n, "the server would not answer: {} > {n}", answer.len());
                // The WELCOME is published at the end of the turn that asked.
                while !shared.lock().unwrap().state.is_welcomed() {
                    assert!(begin.elapsed() < Duration::from_secs(10), "not welcomed");
                    std::thread::sleep(Duration::from_millis(5));
                }
                let heard = shared.lock().unwrap().last_rx;
                server.send_to(&answer, from).unwrap();
                while shared.lock().unwrap().count != Some((305, 512)) {
                    assert!(begin.elapsed() < Duration::from_secs(10), "no count");
                    std::thread::sleep(Duration::from_millis(5));
                }
                assert_eq!(shared.lock().unwrap().last_rx, heard, "an INFO answer is not a sign of life");
                if !said_bye {
                    tx.send(Outgoing::Bye).unwrap();
                    said_bye = true;
                }
                continue;
            }
            match Msg::decode(b) {
                Some(Msg::Hello { .. }) => {
                    server.send_to(&Msg::Welcome { id: 7, tick_hz: 20, server_ms: 1 }.encode(), from).unwrap();
                }
                Some(Msg::Bye) => byes += 1,
                _ => {}
            }
        }
        thread.join().unwrap();
    }
}
