//! The photos, one set for all the administrators: what one of them has goes to the server, what
//! another took comes from there. A little at a time and behind everything else, so that neither
//! the drawing nor the game waits for it; what the page shows comes first. Those of the dealer's
//! vehicles are for everyone: they come little by little once one is in the world, and those the
//! dealer's page shows before all others. So it is with what the shops sell, but for the clothes: they
//! come when a list shows them.

use std::collections::{HashMap, HashSet};

use seventh_house::talk::{self, MOST_PICTURE, What};

use super::super::calls::{Calls, For, Got};
use super::album::{Album, Errand, Kind};

/// How many come at once: those the page waits for, more and more while the server follows; those
/// nobody waits for. They go up one at a time.
const DOWN: (usize, usize) = (3, 12);
const BEHIND: usize = 3;
const BEHIND_CARS: usize = 2;
/// After a refusal, before anything more is asked.
const REST_MS: u64 = 10_000;
/// Then that photo is left alone until the editor opens again.
const TRIES: u8 = 3;
/// Between two looks through all of them, when the last found nothing.
const LOOK_MS: u64 = 250;

#[derive(Debug, Default, PartialEq)]
pub(super) enum List {
    #[default]
    Unknown,
    Asked,
    Known,
}

#[derive(Debug, Default)]
pub(super) struct Share {
    pub kind: Kind,
    pub(super) list: List,
    /// The server said which it has, or would not: the page may be told what is missing.
    pub settled: bool,
    /// What the server has, and this machine perhaps not.
    pub there: HashSet<u64>,
    pub(super) coming: HashSet<u64>,
    /// On its way to the server, and its bytes once the album read them.
    pub(super) going: Option<u64>,
    pub(super) bytes: Option<Vec<u8>>,
    pub(super) fails: HashMap<u64, u8>,
    pub(super) rest: u64,
    /// When all the photos, thousands of them, are next gone through for one that is to come or to go.
    pub(super) look_at: u64,
    pub(super) send_at: u64,
    /// How many more than the least may come at once, and how often the server had been busy then.
    pub(super) more: usize,
    pub(super) busy: u32,
}

impl Share {
    /// Another may have taken some since.
    pub fn look_again(&mut self) {
        if self.list == List::Known {
            self.list = List::Unknown;
        }
        self.fails.clear();
        self.rest = 0;
    }

    /// The connection went, and all that was asked with it.
    pub fn lost(&mut self) {
        (self.list, self.going, self.bytes) = (List::Unknown, None, None);
        self.coming.clear();
    }

    /// `sends`: what is here goes to the others.
    pub fn step(&mut self, now: u64, have: &HashSet<u64>, wanted: &HashSet<u64>, sends: bool, album: &Album, calls: &mut Calls) {
        if let (Some(key), Some(data)) = (self.going, self.bytes.take()) {
            calls.put(What::Picture { key, made: self.kind.made() }, data, For::PictureKept { key }, now);
        }
        if now < self.rest {
            return;
        }
        match self.list {
            List::Unknown => {
                self.list = List::Asked;
                return calls.fetch(talk::PICTURES, self.kind.made(), self.list_of(), now);
            }
            List::Asked => return,
            List::Known => {}
        }
        if self.busy != calls.busy {
            (self.busy, self.more) = (calls.busy, 0);
        }
        let most = (DOWN.0 + self.more).min(DOWN.1);
        let behind = if self.kind == Kind::Pieces { BEHIND } else { BEHIND_CARS };
        let fails = &self.fails;
        let may = |k: &u64| fails.get(k).is_none_or(|n| *n < TRIES);
        while self.coming.len() < most {
            let next = |k: &&u64| !have.contains(*k) && !self.coming.contains(*k) && may(k);
            let mut found = wanted.iter().filter(|k| self.there.contains(*k)).find(next);
            if found.is_none() && self.coming.len() < behind && now >= self.look_at {
                found = self.there.iter().filter(|k| self.kind.comes_first(**k)).find(next);
                if found.is_none() {
                    self.look_at = now + LOOK_MS;
                }
            }
            let Some(&key) = found else { break };
            self.coming.insert(key);
            calls.fetch(talk::PICTURE_GET, key as i64, For::Picture { key }, now);
        }
        if sends && self.going.is_none() && now >= self.send_at {
            match have.iter().find(|k| !self.there.contains(*k) && may(k)) {
                Some(&key) => {
                    self.going = Some(key);
                    album.ask(Errand::Bytes(key));
                }
                None => self.send_at = now + LOOK_MS,
            }
        }
    }

    /// The album read one that goes up; `None`: its file is no good.
    pub fn read(&mut self, key: u64, bytes: Option<Vec<u8>>) {
        if self.going != Some(key) {
            return;
        }
        match bytes {
            Some(b) if b.len() <= MOST_PICTURE => self.bytes = Some(b),
            _ => {
                self.fails.insert(key, TRIES);
                self.going = None;
            }
        }
    }

    /// What the server answered; whether it was for this.
    pub fn got(&mut self, now: u64, then: &For, got: &Result<Got, String>, album: Option<&Album>) -> bool {
        let mine = match then {
            For::Picture { key } | For::PictureKept { key } => self.kind.knows(*key),
            list => *list == self.list_of(),
        };
        if !mine {
            return false;
        }
        match (then, got) {
            (For::Pictures | For::CarPictures | For::GoodsPictures, Ok(Got::File { data, .. })) => {
                self.there = data.chunks_exact(8).map(|k| u64::from_le_bytes(k.try_into().unwrap_or_default())).collect();
                self.there.retain(|k| self.kind.knows(*k));
                tracing::info!("online: homes: the server has {} photos of {}", self.there.len(), self.kind.name());
                (self.list, self.settled) = (List::Known, true);
            }
            (For::Pictures | For::CarPictures | For::GoodsPictures, _) => {
                (self.list, self.settled, self.rest) = (List::Unknown, true, now + REST_MS);
            }
            (For::Picture { key }, Ok(Got::File { rev, data, .. })) if *rev == self.kind.made() && data.starts_with(&[0xFF, 0xD8]) => {
                self.coming.remove(key);
                self.more = (self.more + 1).min(DOWN.1);
                if let Some(a) = album {
                    a.ask(Errand::Keep { key: *key, jpeg: data.clone() });
                }
                // Until the album has it, it is not asked again.
                self.fails.insert(*key, TRIES);
            }
            (For::Picture { key }, _) => {
                self.coming.remove(key);
                self.fail(*key, now);
                if self.fails.get(key).is_some_and(|n| *n >= TRIES) {
                    // To be taken here, then.
                    self.there.remove(key);
                }
            }
            (For::PictureKept { key }, got) => {
                self.going = None;
                if matches!(got, Ok(Got::Kept(_))) {
                    self.there.insert(*key);
                } else {
                    self.fail(*key, now);
                }
            }
            _ => return false,
        }
        true
    }

    fn list_of(&self) -> For {
        match self.kind {
            Kind::Pieces => For::Pictures,
            Kind::Cars => For::CarPictures,
            Kind::Goods => For::GoodsPictures,
        }
    }

    /// It was asked for as often as it may be.
    pub fn gave_up(&self, key: u64) -> bool {
        self.fails.get(&key).is_some_and(|n| *n >= TRIES)
    }

    /// The server just would not say which it has.
    pub fn refused(&self, now: u64) -> bool {
        self.settled && self.list == List::Unknown && now < self.rest
    }

    fn fail(&mut self, key: u64, now: u64) {
        *self.fails.entry(key).or_default() += 1;
        self.rest = now + REST_MS;
    }
}
