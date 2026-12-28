//! What is typed for a web page of ours ([`larp_phone`]): keys go down and up once, and one held
//! is repeated.

use larp_phone::{Key, Tell};

const REPEAT_AFTER_MS: u64 = 400;
const REPEAT_EVERY_MS: u64 = 40;

#[derive(Debug, Default)]
pub(crate) struct Typist {
    held: Vec<u8>,
    repeat: Option<(Key, u64)>,
}

impl Typist {
    pub(crate) const fn new() -> Typist {
        Typist { held: Vec::new(), repeat: None }
    }

    /// The keys held now; the page is told of all but `not`.
    pub(crate) fn keys(&mut self, keys: &[u8], not: u8, now: u64, out: &mut Vec<Tell>) {
        let before = std::mem::replace(&mut self.held, keys.to_vec());
        for k in before.iter().filter(|k| !keys.contains(k)).filter_map(|&k| Key::of(k)) {
            out.push(Tell::Key(k, false));
            self.repeat = self.repeat.filter(|r| r.0 != k);
        }
        for k in keys.iter().filter(|&&k| k != not && !before.contains(&k)).filter_map(|&k| Key::of(k)) {
            out.push(Tell::Key(k, true));
            self.repeat = (k != Key::Enter).then_some((k, now + REPEAT_AFTER_MS));
        }
        if let Some((k, at)) = self.repeat.filter(|r| now >= r.1) {
            out.push(Tell::Key(k, true));
            self.repeat = Some((k, at.max(now.saturating_sub(REPEAT_EVERY_MS)) + REPEAT_EVERY_MS));
        }
    }

    /// Whether `key` was not held at the last look.
    pub(crate) fn is_new(&self, key: u8) -> bool {
        !self.held.contains(&key)
    }

    /// Held elsewhere from now on: the page is told they went up.
    pub(crate) fn let_go(&mut self, out: &mut Vec<Tell>) {
        out.extend(std::mem::take(&mut self.held).into_iter().filter_map(Key::of).map(|k| Tell::Key(k, false)));
        self.repeat = None;
    }
}
