//! The protocol side of a client, with no socket and no game: what to send, and what is known
//! of the other entities. vimp-bot and the tests use it; client/vimp.cpp does the same in C++.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::blob;
use crate::pose::{self, Bones, FromServer};
use crate::small::{self, Names};
use crate::world::Whereabouts;
use crate::{newer16, ClockSync, Item, Moved, Msg, Pose, RelRecv, RelSend, Timeline, VERSION};

/// An entity of someone else's, as this client knows it.
#[derive(Debug, Default)]
pub struct Remote {
    pub owner: u16,
    pub kind: u8,
    /// node kind -> (version, data)
    pub nodes: BTreeMap<u8, (u16, Vec<u8>)>,
    pub timeline: Timeline,
}

/// Poses kept for the caller at most, and how often this game says that it reads them.
const BONES_KEPT: usize = 256;
const READS_EVERY_MS: u64 = 3_000;

/// An event from someone else: (entity, shared-clock time, kind, data).
pub type Event = (u16, u32, u8, Vec<u8>);

#[derive(Debug)]
pub struct Client {
    pub name: String,
    /// The session token HELLO carries (`TOKEN_LEN` bytes, or empty for a guest).
    pub token: Vec<u8>,
    pub id: Option<u16>,
    pub refused: Option<String>,
    pub clock: ClockSync,
    tx: RelSend,
    rx: RelRecv,
    pub remotes: BTreeMap<u16, Remote>,
    /// My entities other than my player: my number for it -> its network id.
    pub mine: BTreeMap<u16, u16>,
    /// The network ids of all that is mine but my player, those I took over too.
    pub owned: BTreeSet<u16>,
    /// Events received, for the caller to take.
    pub events: Vec<Event>,
    /// Whole blobs from the server (kind, body), for the caller to take.
    pub blobs: Vec<(u8, Vec<u8>)>,
    /// The newest SPAWN the server sent (x, y, z, heading), for the caller to take.
    pub spawn: Option<[f32; 4]>,
    /// Chat lines received (speaker id, text), for the caller to take.
    pub chat: Vec<(u16, String)>,
    /// This game shows the others' bones ([`crate::pose`]): said to the server.
    pub reads_bones: bool,
    /// The server passes them on.
    pub relays_bones: bool,
    /// Those received, for the caller to take.
    pub bones: Vec<(u16, Bones)>,
    /// A game from before [`crate::small`], for the tests.
    pub older: bool,
    /// Who else is in the world and where, if the server says it that way; `places_new` when some of it
    /// is new, for the caller to take back.
    pub names: BTreeMap<u16, String>,
    pub places: BTreeMap<u16, [f32; 3]>,
    pub places_new: bool,
    asked_bones: Option<u64>,
    asm: blob::Asm,
    my_nodes: HashMap<(u16, u8), (u16, Vec<u8>)>,
    last_hello: Option<u64>,
    last_ping: Option<u64>,
    pings: u32,
    move_seq: u32,
    /// The street's poses since the last tick, by when they were.
    moves: Vec<(u32, (u16, u32, Pose))>,
    out: Vec<Vec<u8>>,
}

impl Client {
    pub fn new(name: &str) -> Client {
        Client::with_token(name, Vec::new())
    }

    pub fn with_token(name: &str, token: Vec<u8>) -> Client {
        Client {
            name: name.to_string(),
            token,
            id: None,
            refused: None,
            clock: ClockSync::default(),
            tx: RelSend::default(),
            rx: RelRecv::default(),
            remotes: BTreeMap::new(),
            mine: BTreeMap::new(),
            owned: BTreeSet::new(),
            events: Vec::new(),
            blobs: Vec::new(),
            spawn: None,
            chat: Vec::new(),
            reads_bones: false,
            relays_bones: false,
            bones: Vec::new(),
            older: false,
            names: BTreeMap::new(),
            places: BTreeMap::new(),
            places_new: false,
            asked_bones: None,
            asm: blob::Asm::default(),
            my_nodes: HashMap::new(),
            last_hello: None,
            last_ping: None,
            pings: 0,
            move_seq: 0,
            moves: Vec::new(),
            out: Vec::new(),
        }
    }

    pub fn on_datagram(&mut self, b: &[u8], now: u64) {
        for part in small::parts(b) {
            self.on_message(part, now);
        }
    }

    /// One message of a datagram ([`small::parts`]).
    pub fn on_message(&mut self, b: &[u8], now: u64) {
        match pose::from_server(b).filter(|_| self.reads_bones && self.id.is_some()) {
            Some(FromServer::Relays) => return self.relays_bones = true,
            Some(FromServer::Of(net, bones)) => {
                if self.remotes.contains_key(&net) && self.bones.len() < BONES_KEPT {
                    self.bones.push((net, bones));
                }
                return;
            }
            None => {}
        }
        if let Some(moved) = small::moves(b) {
            for Moved { net, t, pose } in moved {
                if let Some(r) = self.remotes.get_mut(&net) {
                    r.timeline.push(t, pose);
                }
            }
            return;
        }
        if let Some(places) = small::read_places(b) {
            self.places.extend(places);
            return self.places_new = true;
        }
        let Some(m) = Msg::decode(b) else { return };
        match m {
            Msg::Welcome { id, server_ms, .. } if self.id.is_none() => {
                self.id = Some(id);
                if self.clock.offset.is_none() {
                    self.clock.offset = Some(server_ms as i64 - now as i64);
                }
                // Everything already set goes again: the server is new to us.
                let nodes: Vec<_> = self.my_nodes.iter().map(|(k, v)| (*k, v.clone())).collect();
                for ((net, node), (version, data)) in nodes {
                    self.tx.push(Item::Node { net, node, version, data });
                }
            }
            Msg::Refuse { reason } => self.refused = Some(reason),
            Msg::Pong { t, server_ms } => self.clock.on_pong(t, server_ms, now),
            Msg::Ack { upto, mask } => self.tx.on_ack(upto, mask),
            Msg::Rel { seq, item } => {
                for it in self.rx.on_rel(seq, item) {
                    self.on_item(it);
                }
            }
            Msg::Rels(items) => {
                for it in items.into_iter().flat_map(|(seq, item)| self.rx.on_rel(seq, item)).collect::<Vec<_>>() {
                    self.on_item(it);
                }
            }
            _ => {}
        }
    }

    fn on_item(&mut self, it: Item) {
        match it {
            Item::Entity { net, owner, kind, local } => {
                if Some(owner) == self.id {
                    if local != 0 {
                        self.mine.insert(local, net);
                    }
                    // Taken over: what is known of it goes on from there.
                    if let Some(r) = self.remotes.remove(&net) {
                        self.my_nodes.extend(r.nodes.into_iter().map(|(node, v)| ((net, node), v)));
                    }
                    self.owned.insert(net);
                    return;
                }
                let r = self.remotes.entry(net).or_default();
                if self.owned.remove(&net) {
                    self.mine.retain(|_, n| *n != net);
                    let was: Vec<_> = self.my_nodes.keys().copied().filter(|k| k.0 == net).collect();
                    for k in was {
                        r.nodes.extend(self.my_nodes.remove(&k).map(|v| (k.1, v)));
                    }
                }
                r.owner = owner;
                r.kind = kind;
            }
            Item::Gone { net } => {
                self.remotes.remove(&net);
                self.forget(net);
            }
            Item::Node { net, node, version, data } => {
                let r = self.remotes.entry(net).or_default();
                let take = r.nodes.get(&node).is_none_or(|(v, _)| newer16(version, *v));
                if take {
                    r.nodes.insert(node, (version, data));
                }
            }
            Item::Event { net, t, event, data } => self.events.push((net, t, event, data)),
            Item::Blob { kind, more, data } => {
                match self.asm.push(kind, more, &data) {
                    Some((blob::KIND_NAMES, body)) => self.on_names(&body),
                    Some(b) => self.blobs.push(b),
                    None => {}
                }
            }
            Item::Claim { .. } | Item::Report { .. } | Item::Take { .. } | Item::Give { .. } => {}
            Item::Spawn { pos, heading } => self.spawn = Some([pos[0], pos[1], pos[2], heading]),
            Item::Chat { from, text } => self.chat.push((from, text)),
        }
    }

    fn on_names(&mut self, body: &[u8]) {
        let Some(said) = Names::decode(body) else { return };
        if said.all {
            self.names.clear();
        }
        for (net, name) in said.names {
            if name.is_empty() {
                self.names.remove(&net);
                self.places.remove(&net);
            } else {
                self.names.insert(net, name);
            }
        }
        self.places_new = true;
    }

    /// Where the others are, however far, as far as the server said it with [`crate::small`].
    pub fn whereabouts(&self) -> Vec<Whereabouts> {
        let of = |(&net, name): (&u16, &String)| Some(Whereabouts { net, name: name.clone(), pos: *self.places.get(&net)? });
        self.names.iter().filter(|n| Some(*n.0) != self.id).filter_map(of).collect()
    }

    /// Say something to everyone (the server relays it with my id).
    pub fn say(&mut self, text: &str) {
        if self.id.is_some() && !text.trim().is_empty() {
            self.tx.push(Item::Chat { from: 0, text: crate::clip_to(text, crate::MAX_DATA).to_string() });
        }
    }

    /// What the game's check of itself found (`REPORT_*`).
    pub fn report(&mut self, kind: u8, text: &str) {
        if self.id.is_some() {
            self.tx.push(Item::Report { kind, text: crate::clip_to(text, crate::MAX_DATA).to_string() });
        }
    }

    /// The shared clock now, once known.
    pub fn server_now(&self, now: u64) -> Option<u32> {
        self.clock.server_now(now)
    }

    /// My pose (or that of an entity of mine), stamped with the shared clock.
    pub fn send_move(&mut self, net: u16, pose: Pose, now: u64) {
        let (Some(_), Some(t)) = (self.id, self.server_now(now)) else { return };
        self.move_seq = self.move_seq.wrapping_add(1);
        if Some(net) == self.id {
            self.out.push(Msg::Move { net, seq: self.move_seq, t, pose }.encode());
        } else {
            self.moves.push((t, (net, self.move_seq, pose)));
        }
    }

    /// My bones, if the server passes them on.
    pub fn send_bones(&mut self, bones: &Bones) {
        if self.id.is_some() && self.relays_bones {
            self.out.push(bones.encode());
        }
    }

    /// A state node of mine: sent (reliably) only when it changes, and again after a rejoin.
    pub fn set_node(&mut self, net: u16, node: u8, data: Vec<u8>) {
        let e = self.my_nodes.entry((net, node)).or_insert((0, Vec::new()));
        if e.0 != 0 && e.1 == data {
            return;
        }
        e.0 = e.0.wrapping_add(1).max(1);
        e.1 = data.clone();
        let version = e.0;
        if self.id.is_some() {
            self.tx.push(Item::Node { net, node, version, data });
        }
    }

    pub fn event(&mut self, net: u16, event: u8, data: Vec<u8>, now: u64) {
        let (Some(_), Some(t)) = (self.id, self.server_now(now)) else { return };
        self.tx.push(Item::Event { net, t, event, data });
    }

    /// A blob to the server (HELLO_SCRIPTS, a script event), reliably and in order.
    pub fn send_blob(&mut self, kind: u8, body: &[u8]) {
        for it in blob::split(kind, body) {
            self.tx.push(it);
        }
    }

    pub fn claim(&mut self, local: u16, kind: u8) {
        self.tx.push(Item::Claim { local, kind });
    }

    /// An entity of mine is no more.
    pub fn release(&mut self, net: u16) {
        if self.owned.contains(&net) {
            self.forget(net);
            self.tx.push(Item::Gone { net });
        }
    }

    fn forget(&mut self, net: u16) {
        if self.owned.remove(&net) {
            self.mine.retain(|_, n| *n != net);
            self.my_nodes.retain(|k, _| k.0 != net);
        }
    }

    /// Asks for someone else's vehicle, to drive it.
    pub fn take(&mut self, net: u16) {
        if self.id.is_some() {
            self.tx.push(Item::Take { net });
        }
    }

    /// One of mine to another player, who is near it.
    pub fn give(&mut self, net: u16, to: u16) {
        if self.owned.contains(&net) {
            self.tx.push(Item::Give { net, to });
        }
    }

    /// Call often (every frame or tick): HELLO until welcomed, PINGs (4 quick ones, then one a
    /// second), reliable items due, the ACK. Returns the datagrams to send.
    pub fn tick(&mut self, now: u64) -> Vec<Vec<u8>> {
        if self.id.is_none() {
            if self.refused.is_none() && self.last_hello.is_none_or(|t| now.saturating_sub(t) >= 1000) {
                self.out.push(Msg::Hello { version: VERSION, name: self.name.clone(), token: self.token.clone() }.encode());
                self.last_hello = Some(now);
            }
        } else {
            let every = if self.pings < 4 { 250 } else { 1000 };
            if self.last_ping.is_none_or(|t| now.saturating_sub(t) >= every) {
                self.out.push(Msg::Ping { t: now }.encode());
                self.last_ping = Some(now);
                self.pings += 1;
            }
            // Again and again: one may be lost.
            if self.asked_bones.is_none_or(|t| now.saturating_sub(t) >= READS_EVERY_MS) {
                self.asked_bones = Some(now);
                if self.reads_bones {
                    self.out.push(pose::reads());
                }
                if !self.older {
                    self.out.push(small::reads());
                }
            }
            for m in self.tx.due(now, 32) {
                self.out.push(m.encode());
            }
        }
        let moves = std::mem::take(&mut self.moves);
        for same in moves.chunk_by(|a, b| a.0 == b.0) {
            for some in same.chunks(crate::MOVES_MOST) {
                self.out.push(Msg::Moves { t: some[0].0, moved: some.iter().map(|m| m.1).collect() }.encode());
            }
        }
        if let Some(a) = self.rx.take_ack() {
            self.out.push(a.encode());
        }
        std::mem::take(&mut self.out)
    }

    pub fn bye(&mut self) -> Vec<u8> {
        Msg::Bye.encode()
    }

    pub fn unacked(&self) -> usize {
        self.tx.unacked()
    }
}
