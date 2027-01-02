//! What is asked of the server about homes, and what comes back: one answer a call, plans and
//! photos in pieces, one piece on its way at a time.

use std::collections::VecDeque;

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;
use seventh_house::base64;
use seventh_house::manage::Change;
use seventh_house::talk::{self, Get, Piece, Put, Stored, What, PIECE};
use seventh_proto::phone::Call;

const ANSWER_MS: u64 = 12_000;
/// With the time it may wait before it is sent ([`crate::chest`]).
const EXPECTED_MS: u64 = 20_000;
/// The server lets no more than so much through in a while: later, not never.
const AGAIN_MS: u64 = 1_200;
const TRIES: u8 = 4;
/// What it says then.
const BUSY: &str = "trop vite, réessaie";
const MOST_FETCHED: usize = 1 << 20;

/// What an answer is for. `n`: the page's message that waits for it.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum For {
    Hello,
    Shells,
    Admins { n: u32 },
    /// Said to the page as it is.
    Page { n: u32 },
    Bought { n: u32, home: i64 },
    Rang { n: u32 },
    /// The page's form closes with it.
    HomeKept { n: u32 },
    HomeGone { n: u32 },
    ShellGone { n: u32 },
    Edit,
    /// A door inside moves.
    Swing { door: u16 },
    Leave,
    /// The plan of the interior the player is sent in.
    Inside { shell: i64 },
    /// To draw on it, or to name it.
    Open { n: u32 },
    Rename { n: u32, name: String },
    Photo { home: i64 },
    Saved { n: u32, name: String },
    Renamed { n: u32 },
    PhotoKept { n: u32 },
    /// The vehicles of a home's garage; one put away, one out, one given up.
    Garage { home: i64 },
    /// `enters`: the garage is an interior, and the player goes in with it.
    Parked { car: crate::natives::Entity, enters: bool },
    Fetched { n: u32 },
    /// One that leaves the garage the player is in.
    Driven { home: i64 },
    /// On foot to the garage of a flat, or from one of its interiors to the other.
    Went,
    /// Who is at home in a building.
    There { home: i64 },
    Scrapped { n: u32, home: i64 },
    /// The photos of the catalogue's objects and of the dealer's vehicles: which there are, one, and
    /// one sent.
    Pictures,
    CarPictures,
    GoodsPictures,
    Picture { key: u64 },
    PictureKept { key: u64 },
    /// A page of a storage's content; `first`: of the list asked for in this round.
    Stash { round: u32, first: bool },
    /// Something laid in a storage or taken from it.
    Moved { n: u32 },
    /// The fridge, or what a step at it made of it; `ate`: one of this was eaten.
    Fridge { n: u32, ate: Option<u32> },
    /// The loot of a storage or of a boot, and some of it moved.
    Loot { round: u32 },
    LootMoved { n: u32 },
    /// The bag laid on the ground, or one taken from there.
    Laid { lays: bool },
    /// The maps of the activities; one kept, one deleted: all of them come back.
    Arenas,
    ArenaKept { n: u32 },
    ArenaGone { n: u32 },
    Tracks,
    TrackKept { n: u32 },
    TrackGone { n: u32 },
    /// The drop points of the deliveries, to be drawn; then as they are now.
    Drops { n: u32 },
    DropsKept,
    /// A page of all that is placed; a change of one, an interior kept first for it, and one to look at.
    Places,
    Changed { n: u32, home: i64 },
    Furnished { n: u32, change: Box<Change> },
    Room { n: u32 },
    /// What lies around Jason and Lucia, as the page's message `n` wants it kept.
    ThingsKept { n: u32 },
}

impl For {
    /// The page's message that waits for it.
    pub fn page(&self) -> Option<u32> {
        match self {
            For::Admins { n }
            | For::Page { n }
            | For::Bought { n, .. }
            | For::Rang { n }
            | For::HomeKept { n }
            | For::HomeGone { n }
            | For::ShellGone { n }
            | For::Open { n }
            | For::Rename { n, .. }
            | For::Saved { n, .. }
            | For::Renamed { n }
            | For::Fetched { n }
            | For::Scrapped { n, .. }
            | For::PhotoKept { n }
            | For::ArenaKept { n }
            | For::ArenaGone { n }
            | For::TrackKept { n }
            | For::TrackGone { n }
            | For::Drops { n }
            | For::ThingsKept { n }
            | For::Changed { n, .. }
            | For::Furnished { n, .. }
            | For::Room { n }
            | For::LootMoved { n }
            | For::Fridge { n, .. }
            | For::Moved { n } => Some(*n).filter(|n| *n != 0),
            For::DropsKept | For::Places | For::Loot { .. } | For::Laid { .. } | For::Driven { .. } | For::Went | For::There { .. } => None,
            For::Hello | For::Shells | For::Edit | For::Swing { .. } | For::Leave | For::Inside { .. } | For::Photo { .. } | For::Arenas | For::Tracks => None,
            For::Pictures | For::CarPictures | For::GoodsPictures | For::Picture { .. } | For::PictureKept { .. } | For::Garage { .. } | For::Parked { .. } | For::Stash { .. } => None,
        }
    }
}

/// What came of it.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Got {
    Said(Value),
    /// All of a plan or a photo.
    File { id: i64, rev: i64, data: Vec<u8> },
    /// All of what was sent is kept, under this id.
    Kept(i64),
}

#[derive(Debug, Clone)]
enum Kind {
    Once,
    Down { id: i64, rev: i64, data: Vec<u8> },
    Up { what: What, data: Vec<u8>, at: usize },
}

#[derive(Debug, Clone)]
struct Asked {
    number: u32,
    route: &'static str,
    body: String,
    kind: Kind,
    then: For,
    until: u64,
    again: Option<u64>,
    tries: u8,
}

#[derive(Debug, Default)]
pub(super) struct Calls {
    count: u32,
    waiting: Vec<Asked>,
    /// One is sent at a time: the server drops an unfinished one for the next.
    ups: VecDeque<(What, Vec<u8>, For)>,
    out: Vec<Call>,
    /// How often the server had to be asked again later.
    pub busy: u32,
}

pub(super) fn json(v: &impl Serialize) -> String {
    serde_json::to_string(v).unwrap_or_else(|_| "null".into())
}

fn read<T: DeserializeOwned>(body: &str) -> Result<T, String> {
    serde_json::from_str(body).map_err(|_| "réponse illisible du serveur".to_string())
}

impl Calls {
    fn send(&mut self, route: &'static str, body: String, kind: Kind, then: For, now: u64) {
        self.count = self.count % 0xFFFF_FFFE + 1;
        self.out.push(Call { number: self.count, route: route.into(), body: body.clone() });
        self.waiting.push(Asked { number: self.count, route, body, kind, then, until: now + ANSWER_MS, again: None, tries: 1 });
    }

    pub fn ask(&mut self, route: &'static str, body: &impl Serialize, then: For, now: u64) {
        self.send(route, json(body), Kind::Once, then, now);
    }

    /// The number of a call that someone else sends, once it can be: never sent again by itself.
    pub fn expect(&mut self, then: For, now: u64) -> u32 {
        self.count = self.count % 0xFFFF_FFFE + 1;
        let kind = Kind::Once;
        self.waiting.push(Asked { number: self.count, route: "", body: String::new(), kind, then, until: now + EXPECTED_MS, again: None, tries: TRIES });
        self.count
    }

    /// It is not sent after all.
    pub fn forget(&mut self, number: u32) {
        self.waiting.retain(|w| w.number != number);
    }

    /// All of a plan or a photo.
    pub fn fetch(&mut self, route: &'static str, id: i64, then: For, now: u64) {
        if !self.waits(&then) {
            self.send(route, json(&Get { id, at: 0 }), Kind::Down { id, rev: 0, data: Vec::new() }, then, now);
        }
    }

    pub fn put(&mut self, what: What, data: Vec<u8>, then: For, now: u64) {
        self.ups.push_back((what, data, then));
        self.next_up(now);
    }

    fn next_up(&mut self, now: u64) {
        if self.waiting.iter().any(|w| matches!(w.kind, Kind::Up { .. })) {
            return;
        }
        if let Some((what, data, then)) = self.ups.pop_front() {
            self.piece_up(what, data, 0, then, now);
        }
    }

    fn piece_up(&mut self, what: What, data: Vec<u8>, at: usize, then: For, now: u64) {
        let piece = base64::encode(&data[at..data.len().min(at + PIECE)]);
        let body = json(&Put { what: what.clone(), at, of: data.len(), data: piece });
        self.send(talk::PUT, body, Kind::Up { what, data, at }, then, now);
    }

    pub fn waits(&self, then: &For) -> bool {
        self.waiting.iter().any(|w| w.then == *then)
    }

    pub fn take(&mut self) -> Vec<Call> {
        std::mem::take(&mut self.out)
    }

    /// An answer of the server's: what is over with it.
    pub fn answer(&mut self, number: u32, ok: bool, body: &str, now: u64) -> Option<(For, Result<Got, String>)> {
        let i = self.waiting.iter().position(|w| w.number == number)?;
        let a = self.waiting.remove(i);
        if !ok {
            if [BUSY, "server busy"].contains(&body) && a.tries < TRIES {
                self.busy += 1;
                self.waiting.push(Asked { again: Some(now + AGAIN_MS), until: now + ANSWER_MS, tries: a.tries + 1, ..a });
                return None;
            }
            self.next_up(now);
            return Some((a.then, Err(body.to_string())));
        }
        let over = match a.kind {
            Kind::Once => read::<Value>(body).map(Got::Said),
            Kind::Down { id, rev, data } => match self.piece_down(id, rev, data, body, a.route, &a.then, now) {
                Ok(None) => return None,
                Ok(Some(got)) => Ok(got),
                Err(why) => Err(why),
            },
            Kind::Up { what, data, at: from } => match read::<Stored>(body) {
                Ok(Stored { id: Some(id), .. }) => Ok(Got::Kept(id)),
                Ok(Stored { at, .. }) if at > from && at < data.len() => {
                    self.piece_up(what, data, at, a.then, now);
                    return None;
                }
                Ok(_) => Err("le serveur n'a pas tout gardé".into()),
                Err(why) => Err(why),
            },
        };
        self.next_up(now);
        Some((a.then, over))
    }

    #[allow(clippy::too_many_arguments)]
    fn piece_down(&mut self, id: i64, rev: i64, mut data: Vec<u8>, body: &str, route: &'static str, then: &For, now: u64) -> Result<Option<Got>, String> {
        let bad = || "réponse illisible du serveur".to_string();
        let p: Piece = read(body)?;
        let bytes = base64::decode(&p.data).ok_or_else(bad)?;
        if p.at != 0 && p.rev != rev {
            // It changed on the way.
            self.send(route, json(&Get { id, at: 0 }), Kind::Down { id, rev: 0, data: Vec::new() }, then.clone(), now);
            return Ok(None);
        }
        if p.at != data.len() || p.of > MOST_FETCHED || (bytes.is_empty() && data.len() < p.of) {
            return Err(bad());
        }
        data.extend(bytes);
        if data.len() >= p.of {
            return Ok(Some(Got::File { id, rev: p.rev, data }));
        }
        self.send(route, json(&Get { id, at: data.len() }), Kind::Down { id, rev: p.rev, data }, then.clone(), now);
        Ok(None)
    }

    /// Those that wait for nothing any more, and those to be asked again.
    pub fn step(&mut self, now: u64) -> Vec<(For, Result<Got, String>)> {
        let (mut late, mut i) = (Vec::new(), 0);
        while i < self.waiting.len() {
            if self.waiting[i].again.is_some_and(|at| now >= at) {
                self.count = self.count % 0xFFFF_FFFE + 1;
                let w = &mut self.waiting[i];
                (w.number, w.again) = (self.count, None);
                self.out.push(Call { number: w.number, route: w.route.into(), body: w.body.clone() });
            }
            if now >= self.waiting[i].until {
                late.push((self.waiting.remove(i).then, Err("le serveur ne répond pas".to_string())));
            } else {
                i += 1;
            }
        }
        if !late.is_empty() {
            self.next_up(now);
        }
        late
    }

    /// The connection is another one: nothing is answered any more. What was waited for.
    pub fn drop_all(&mut self) -> Vec<For> {
        self.out.clear();
        let mut all: Vec<For> = std::mem::take(&mut self.waiting).into_iter().map(|w| w.then).collect();
        all.extend(std::mem::take(&mut self.ups).into_iter().map(|u| u.2));
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(c: &mut Calls) -> Call {
        let mut all = c.take();
        assert_eq!(all.len(), 1, "one at a time");
        all.remove(0)
    }

    #[test]
    fn a_file_comes_in_pieces_and_starts_again_when_it_changed() {
        let file: Vec<u8> = (0..PIECE * 2 + 40).map(|i| i as u8).collect();
        let piece = |at: usize, rev| json(&Piece { at, of: file.len(), data: base64::encode(&file[at..file.len().min(at + PIECE)]), rev });
        let mut c = Calls::default();
        c.fetch(talk::SHELL_GET, 7, For::Open { n: 1 }, 0);
        c.fetch(talk::SHELL_GET, 7, For::Open { n: 1 }, 0);
        let mut rev = 3;
        for round in 0.. {
            let call = said(&mut c);
            let g: Get = serde_json::from_str(&call.body).unwrap();
            assert_eq!(g.id, 7);
            if round == 1 {
                rev = 4;
            }
            if let Some((then, got)) = c.answer(call.number, true, &piece(g.at, rev), 0) {
                assert_eq!(then, For::Open { n: 1 });
                assert_eq!(got, Ok(Got::File { id: 7, rev: 4, data: file.clone() }));
                assert_eq!(round, 4, "one, another that is of a newer one, then three");
                return;
            }
        }
    }

    #[test]
    fn what_is_sent_goes_one_after_the_other() {
        let mut c = Calls::default();
        let plan = vec![5u8; PIECE + 1];
        c.put(What::Shell { id: 0, name: "A".into() }, plan.clone(), For::Saved { n: 1, name: "A".into() }, 0);
        c.put(What::Photo { home: 2 }, vec![1], For::PhotoKept { n: 2 }, 0);
        let mut got = Vec::new();
        for at in [0, PIECE] {
            let call = said(&mut c);
            let p: Put = serde_json::from_str(&call.body).unwrap();
            assert_eq!((p.at, p.of), (at, plan.len()));
            got.extend(base64::decode(&p.data).unwrap());
            let id = (got.len() == p.of).then_some(9);
            let over = c.answer(call.number, true, &json(&Stored { at: got.len(), id }), 0);
            assert_eq!(over.is_some(), id.is_some());
        }
        assert_eq!(got, plan);
        let p: Put = serde_json::from_str(&said(&mut c).body).unwrap();
        assert_eq!(p.what, What::Photo { home: 2 });
        // No answer: said once.
        assert!(c.step(ANSWER_MS - 1).is_empty());
        assert_eq!(c.step(ANSWER_MS).len(), 1);
        assert!(c.step(ANSWER_MS * 9).is_empty());
    }
}
