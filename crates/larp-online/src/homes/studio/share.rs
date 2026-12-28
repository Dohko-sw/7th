//! The photos, one set for all the administrators: what one of them has goes to the server, what
//! another took comes from there. A little at a time and behind everything else, so that neither
//! the drawing nor the game waits for it; what the page shows comes first.

use std::collections::{HashMap, HashSet};

use seventh_house::talk::{self, MOST_PICTURE, What};

use super::super::calls::{Calls, For, Got};
use super::album::{Album, Errand};
use super::set::MADE;

/// How many come at once. They go up one at a time.
const DOWN: usize = 3;
/// After a refusal, before anything more is asked.
const REST_MS: u64 = 10_000;
/// Then that photo is left alone until the editor opens again.
const TRIES: u8 = 3;

#[derive(Debug, Default, PartialEq)]
pub(super) enum List {
    #[default]
    Unknown,
    Asked,
    Known,
}

#[derive(Debug, Default)]
pub(super) struct Share {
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

    pub fn step(&mut self, now: u64, have: &HashSet<u64>, wanted: &HashSet<u64>, album: &Album, calls: &mut Calls) {
        if let (Some(key), Some(data)) = (self.going, self.bytes.take()) {
            calls.put(What::Picture { key, made: MADE }, data, For::PictureKept { key }, now);
        }
        if now < self.rest {
            return;
        }
        match self.list {
            List::Unknown => {
                self.list = List::Asked;
                return calls.fetch(talk::PICTURES, MADE, For::Pictures, now);
            }
            List::Asked => return,
            List::Known => {}
        }
        let fails = &self.fails;
        let may = |k: &u64| fails.get(k).is_none_or(|n| *n < TRIES);
        while self.coming.len() < DOWN {
            let next = |k: &&u64| !have.contains(*k) && !self.coming.contains(*k) && may(k);
            let first = wanted.iter().filter(|k| self.there.contains(*k)).find(next);
            let Some(&key) = first.or_else(|| self.there.iter().find(next)) else { break };
            self.coming.insert(key);
            calls.fetch(talk::PICTURE_GET, key as i64, For::Picture { key }, now);
        }
        if self.going.is_none()
            && let Some(&key) = have.iter().find(|k| !self.there.contains(*k) && may(k))
        {
            self.going = Some(key);
            album.ask(Errand::Bytes(key));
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
        match (then, got) {
            (For::Pictures, Ok(Got::File { data, .. })) => {
                self.there = data.chunks_exact(8).map(|k| u64::from_le_bytes(k.try_into().unwrap_or_default())).collect();
                self.there.retain(|k| seventh_house::catalogue::find(*k).is_some());
                tracing::info!("online: homes: the server has {} photos of objects", self.there.len());
                (self.list, self.settled) = (List::Known, true);
            }
            (For::Pictures, _) => {
                (self.list, self.settled, self.rest) = (List::Unknown, true, now + REST_MS);
            }
            (For::Picture { key }, Ok(Got::File { rev, data, .. })) if *rev == MADE && data.starts_with(&[0xFF, 0xD8]) => {
                self.coming.remove(key);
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

    fn fail(&mut self, key: u64, now: u64) {
        *self.fails.entry(key).or_default() += 1;
        self.rest = now + REST_MS;
    }
}
