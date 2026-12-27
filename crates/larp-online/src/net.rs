//! The network thread: the UDP socket and the protocol [`Client`], on a loop of about 5 ms.
//! Datagrams in go to the client; what it wants sent goes out; what it knows is published under
//! [`Shared`] for the game tick and the overlay; orders arrive as [`Outgoing`] on a channel.
//!
//! Silence of 8 s after WELCOME is a lost connection (as VI:MP counts it): the client is made
//! anew and HELLO goes again (the `Client` retries HELLO every second by itself).

use std::collections::{BTreeMap, VecDeque};
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use seventh_proto::client::Client;
use seventh_proto::{Msg, NODE_APPEARANCE, NODE_IDENTITY, Pose, Timeline, read_appearance};

use crate::Config;

/// From the game tick (or the overlay) to the network thread.
#[derive(Debug, Clone, PartialEq)]
pub enum Outgoing {
    /// My pose, stamped with the shared clock when sent.
    Move(Pose),
    /// A state node of mine.
    Node { node: u8, data: Vec<u8> },
    /// A chat line.
    Say(String),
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

/// Someone else's entity, as the tick and the overlay see it.
#[derive(Debug, Clone)]
pub struct RemoteView {
    pub net: u16,
    pub owner: u16,
    pub kind: u8,
    /// The IDENTITY node (the character's name), or `#net`.
    pub name: String,
    /// The APPEARANCE node's model key, if known and not 0.
    pub model: Option<u64>,
    pub timeline: Timeline,
    /// Local time of the last pose sample received for it.
    pub last_rx: u64,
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
    /// The last chat lines (at most `CHAT_KEPT`) and a count of all received.
    pub chat: VecDeque<ChatLine>,
    pub chat_seq: u64,
    pub rtt_ms: Option<u64>,
    /// Server clock = local clock + offset.
    pub offset: Option<i64>,
    /// Local time of the last datagram received.
    pub last_rx: u64,
    /// Why the socket could not be made, if it could not.
    pub socket_error: Option<String>,
}

pub const CHAT_KEPT: usize = 64;
/// Silence after WELCOME that counts as a lost connection.
pub const LOST_AFTER_MS: u64 = 8_000;
/// Between tries to resolve or bind.
const RESOLVE_RETRY_MS: u64 = 10_000;

impl Shared {
    pub fn new(name: &str) -> Shared {
        Shared {
            state: ConnState::Connecting,
            name: name.to_string(),
            my_id: None,
            spawn: None,
            remotes: BTreeMap::new(),
            chat: VecDeque::new(),
            chat_seq: 0,
            rtt_ms: None,
            offset: None,
            last_rx: 0,
            socket_error: None,
        }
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

    /// Remote players within `range` metres of `pos` (every remote when `pos` is `None`).
    pub fn players_near(&self, pos: Option<[f32; 3]>, range: f32, server_now: Option<u32>) -> usize {
        self.remotes
            .values()
            .filter(|r| {
                let (Some(p), Some(t)) = (pos, server_now) else { return true };
                r.timeline.at(t).is_some_and(|q| {
                    let d = [q.pos[0] - p[0], q.pos[1] - p[1], q.pos[2] - p[2]];
                    d[0] * d[0] + d[1] * d[1] + d[2] * d[2] <= range * range
                })
            })
            .count()
    }
}

/// The protocol state kept between loop turns, apart from the socket.
struct Session {
    client: Client,
    name: String,
    token: Vec<u8>,
    /// Local time of each remote's last pose sample.
    last_rx: BTreeMap<u16, u64>,
    spawn_seq: u32,
    chat_seq: u64,
    welcomed_logged: bool,
}

impl Session {
    fn new(name: &str, token: &[u8]) -> Session {
        Session {
            client: Client::with_token(name, token.to_vec()),
            name: name.to_string(),
            token: token.to_vec(),
            last_rx: BTreeMap::new(),
            spawn_seq: 0,
            chat_seq: 0,
            welcomed_logged: false,
        }
    }

    /// A fresh client, same name and token: HELLO goes again.
    fn reconnect(&mut self) {
        self.client = Client::with_token(&self.name, self.token.clone());
        self.last_rx.clear();
        self.welcomed_logged = false;
    }

    /// Feeds one datagram and notes whose poses it carried.
    fn on_datagram(&mut self, b: &[u8], now: u64) {
        if let Some(Msg::Snapshot { moved, .. }) = Msg::decode(b) {
            for m in &moved {
                self.last_rx.insert(m.net, now);
            }
        }
        self.client.on_datagram(b, now);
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
        if let Some(s) = self.client.spawn.take() {
            self.spawn_seq = self.spawn_seq.wrapping_add(1);
            shared.spawn = Some((s, self.spawn_seq));
            tracing::info!("online: spawn at {:.1} {:.1} {:.1}, heading {:.2}", s[0], s[1], s[2], s[3]);
        }
        shared.remotes.clear();
        for (net, r) in &self.client.remotes {
            let name = r
                .nodes
                .get(&NODE_IDENTITY)
                .and_then(|(_, d)| std::str::from_utf8(d).ok())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| format!("#{net}"));
            let model = r.nodes.get(&NODE_APPEARANCE).and_then(|(_, d)| read_appearance(d)).map(|(m, _)| m).filter(|m| *m != 0);
            shared.remotes.insert(
                *net,
                RemoteView {
                    net: *net,
                    owner: r.owner,
                    kind: r.kind,
                    name,
                    model,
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
        // Events and blobs are not used in this slice: dropped so they do not pile up.
        self.client.events.clear();
        self.client.blobs.clear();
    }
}

fn resolve(server: &str) -> Result<SocketAddr, String> {
    let addrs: Vec<SocketAddr> = server.to_socket_addrs().map_err(|e| format!("{server}: {e}"))?.collect();
    addrs.iter().find(|a| a.is_ipv4()).or(addrs.first()).copied().ok_or_else(|| format!("{server}: no address"))
}

fn open(server: &str) -> Result<UdpSocket, String> {
    let addr = resolve(server)?;
    let bind: SocketAddr = if addr.is_ipv4() { "0.0.0.0:0".parse().unwrap() } else { "[::]:0".parse().unwrap() };
    let sock = UdpSocket::bind(bind).map_err(|e| format!("bind: {e}"))?;
    sock.connect(addr).map_err(|e| format!("connect {addr}: {e}"))?;
    sock.set_nonblocking(true).map_err(|e| format!("non-blocking: {e}"))?;
    tracing::info!("online: UDP socket to {addr}");
    Ok(sock)
}

/// Starts the network thread. Returns what it publishes and the channel into it.
pub fn start(cfg: &Config) -> Result<(Arc<Mutex<Shared>>, Sender<Outgoing>), String> {
    let shared = Arc::new(Mutex::new(Shared::new(&cfg.name)));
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

fn run(server: &str, name: &str, token: &[u8], rx: Receiver<Outgoing>, shared: Arc<Mutex<Shared>>) {
    let mut session = Session::new(name, token);
    let mut socket: Option<UdpSocket> = None;
    let mut next_open = 0u64;
    let mut last_rx = 0u64;
    let mut lost = false;
    let mut last_publish = 0u64;
    let mut buf = [0u8; 2048];
    loop {
        let mut now = crate::now_ms();
        // Orders: wait a little for one, then take all that are there.
        let mut orders = Vec::new();
        match rx.recv_timeout(Duration::from_millis(5)) {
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
                Outgoing::Node { node, data } => {
                    if let Some(net) = session.client.id {
                        session.client.set_node(net, node, data);
                    }
                }
                Outgoing::Say(text) => session.client.say(&text),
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
        let mut received = false;
        if let Some(s) = &socket {
            loop {
                match s.recv(&mut buf) {
                    Ok(n) => {
                        received = true;
                        last_rx = now;
                        session.on_datagram(&buf[..n], now);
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
                let _ = s.send(&session.client.bye());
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
    use seventh_proto::{Item, appearance};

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
            &Msg::Rel { seq: 3, item: Item::Node { net: 3, node: NODE_APPEARANCE, version: 1, data: appearance(0xABC, 0) } }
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
        assert_eq!(r.model, Some(0xABC));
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
    fn players_near_counts_by_distance() {
        let mut sh = Shared::new("me");
        let mut far = Timeline::default();
        far.push(1000, Pose { pos: [500.0, 0.0, 0.0], ..Pose::default() });
        let mut near = Timeline::default();
        near.push(1000, Pose { pos: [10.0, 0.0, 0.0], ..Pose::default() });
        for (net, tl) in [(1u16, far), (2u16, near)] {
            sh.remotes.insert(
                net,
                RemoteView { net, owner: net, kind: 1, name: String::new(), model: None, timeline: tl, last_rx: 0 },
            );
        }
        assert_eq!(sh.players_near(Some([0.0; 3]), 300.0, Some(1000)), 1);
        assert_eq!(sh.players_near(None, 300.0, Some(1000)), 2);
    }
}
