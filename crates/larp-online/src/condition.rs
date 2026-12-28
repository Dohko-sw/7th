//! The state of a vehicle, kept the same on every screen: the owner's game reads it, the others
//! put on their copy what differs. Which of the game's commands work on a copy, and how, was
//! found by VI:MP and FasterMP (both GPL-3.0-or-later).

use seventh_proto::condition::*;

/// Lights in the game's own hands go off for a moment now and then: not told unless they stay so.
const LIGHTS_OFF_MS: u64 = 600;
/// A copy is looked at again this often, and less once the game kept undoing the same thing.
const LOOK_MS: u64 = 1_500;
const GAVE_UP_MS: u64 = 15_000;
const TRIES: u32 = 3;
const HEALTH_STEP: u8 = 8;

/// One thing done to a copy.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Change {
    /// The game's own repair: the only way a part comes back.
    Repair,
    Body(u8),
    EngineHealth(u8),
    /// `fall`: seen to fall; else it was lost before.
    DoorOff { door: u8, fall: bool },
    Door { door: u8, open: bool },
    Tyre(u8),
    /// `glass`: seen to break.
    Window { window: u8, glass: bool },
    Lights(bool),
    HighBeams(bool),
    /// The flags [`C_LEFT`] and [`C_RIGHT`].
    Indicators(u16),
    Siren { on: bool, heard: bool },
    Engine(bool),
    Roof { down: bool, at_once: bool },
    Fire(bool),
    Blow { quiet: bool },
    Dirt(u8),
    Horn(bool),
}

/// What makes `have`, read from the copy, into `want`. `was`: what its owner said before, `None`
/// for a copy just made.
pub fn changes(have: &Condition, want: &Condition, was: Option<&Condition>) -> Vec<Change> {
    let mut out = Vec::new();
    let fresh = was.is_none();
    if want.is(C_WRECK) {
        if !have.is(C_WRECK) {
            out.push(Change::Blow { quiet: fresh });
        }
        return out;
    }
    let mut have = *have;
    let back = have.doors_off & !want.doors_off | have.tyres & !want.tyres | have.windows & !want.windows;
    let whole = want.body == WHOLE && want.engine == WHOLE && have.body.min(have.engine) < WHOLE - HEALTH_STEP;
    if back != 0 || whole || have.is(C_WRECK) {
        out.push(Change::Repair);
        have = Condition { flags: have.flags, ..Condition::default() };
    }
    if have.body.abs_diff(want.body) >= HEALTH_STEP {
        out.push(Change::Body(want.body));
    }
    if have.engine.abs_diff(want.engine) >= HEALTH_STEP {
        out.push(Change::EngineHealth(want.engine));
    }
    // A door is moved when its owner's moves, not held: someone climbs in here meanwhile.
    let moved = want.open ^ was.map_or(0, |w| w.open);
    for i in 0..PARTS {
        let bit = 1 << i;
        if want.doors_off & !have.doors_off & bit != 0 {
            out.push(Change::DoorOff { door: i, fall: !fresh });
        } else if want.doors_off & bit == 0 && moved & (want.open ^ have.open) & bit != 0 {
            out.push(Change::Door { door: i, open: want.open & bit != 0 });
        }
        if want.tyres & !have.tyres & bit != 0 {
            out.push(Change::Tyre(i));
        }
        if want.windows & !have.windows & bit != 0 {
            out.push(Change::Window { window: i, glass: !fresh });
        }
    }
    let flips = |f: u16| (have.flags ^ want.flags) & f != 0;
    if flips(C_LIGHTS) {
        out.push(Change::Lights(want.is(C_LIGHTS)));
    }
    if flips(C_HIGH_BEAMS) {
        out.push(Change::HighBeams(want.is(C_HIGH_BEAMS)));
    }
    if flips(C_LEFT | C_RIGHT) {
        out.push(Change::Indicators(want.flags & (C_LEFT | C_RIGHT)));
    }
    if flips(C_SIREN | C_SIREN_HEARD) {
        out.push(Change::Siren { on: want.is(C_SIREN), heard: want.is(C_SIREN_HEARD) });
    }
    if flips(C_ENGINE) {
        out.push(Change::Engine(want.is(C_ENGINE)));
    }
    if flips(C_ROOF_DOWN) {
        out.push(Change::Roof { down: want.is(C_ROOF_DOWN), at_once: fresh });
    }
    if flips(C_FIRE) {
        out.push(Change::Fire(want.is(C_FIRE)));
    }
    if was.map_or(0, |w| w.dirt) != want.dirt {
        out.push(Change::Dirt(want.dirt));
    }
    out
}

/// What was told of one of the player's own.
#[derive(Debug, Default)]
pub struct Told {
    last: Option<Condition>,
    lit_at: u64,
    /// The server has another owner's word: to be said whatever it is.
    anew: bool,
}

impl Told {
    /// Of one taken over.
    pub fn anew() -> Told {
        Told { anew: true, ..Told::default() }
    }

    /// The doors open at the last look: one that swings is not told at every swing.
    pub fn open(&self) -> u8 {
        self.last.map_or(0, |l| l.open)
    }

    pub fn dirt(&self) -> u8 {
        self.last.map_or(0, |l| l.dirt)
    }

    /// The state to send, if it is news.
    pub fn news(&mut self, now: u64, mut c: Condition) -> Option<Condition> {
        const LIT: u16 = C_LIGHTS | C_HIGH_BEAMS;
        let last = self.last;
        if c.is(LIT) {
            self.lit_at = now;
        } else if now.saturating_sub(self.lit_at) < LIGHTS_OFF_MS {
            c.flags |= last.map_or(0, |l| l.flags & LIT);
        }
        // Whole and still, as every copy is made: nothing to say.
        if !c.differs(&last.unwrap_or_default()) && !std::mem::take(&mut self.anew) {
            return None;
        }
        self.last = Some(c);
        Some(c)
    }
}

/// What was done to a copy.
#[derive(Debug, Default)]
pub struct Shown {
    want: Option<Condition>,
    looked_at: u64,
    tries: u32,
    blown: bool,
    pub horn: bool,
}

impl Shown {
    /// The horn, by itself: the game does not say whether a copy sounds it.
    pub fn horn(&mut self, want: &Condition) -> Option<Change> {
        let on = want.is(C_HORN);
        (std::mem::replace(&mut self.horn, on) != on).then_some(Change::Horn(on))
    }

    pub fn due(&self, now: u64, want: &Condition) -> bool {
        let every = if self.tries > TRIES { GAVE_UP_MS } else { LOOK_MS };
        self.want.as_ref() != Some(want) || now.saturating_sub(self.looked_at) >= every
    }

    /// `aboard`: the player sits in it, its engine and roof are the game's.
    pub fn step(&mut self, now: u64, have: &Condition, want: &Condition, aboard: bool) -> Vec<Change> {
        let news = self.want.as_ref() != Some(want);
        self.tries = if news { 0 } else { self.tries };
        self.looked_at = now;
        let was = self.want.replace(*want);
        let mut todo = changes(have, want, was.as_ref());
        let tried = self.tries > TRIES;
        let blown = self.blown;
        todo.retain(|c| match c {
            Change::Blow { .. } => !blown,
            Change::Repair => !tried,
            Change::Engine(_) => !aboard,
            _ => true,
        });
        self.blown |= todo.iter().any(|c| matches!(c, Change::Blow { .. }));
        if todo.contains(&Change::Repair) {
            self.blown = false;
        }
        self.tries += !todo.is_empty() as u32;
        todo
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEW: Condition = Condition { open: 0, doors_off: 0, tyres: 0, windows: 0, body: 250, engine: 250, flags: 0, dirt: 0 };

    #[test]
    fn a_copy_gets_what_its_owner_has() {
        assert!(changes(&NEW, &NEW, None).is_empty());
        let hit = Condition { doors_off: 1, tyres: 2, windows: 4, body: 100, flags: C_LIGHTS, ..NEW };
        let done = [
            Change::Body(100),
            Change::DoorOff { door: 0, fall: true },
            Change::Tyre(1),
            Change::Window { window: 2, glass: true },
            Change::Lights(true),
        ];
        assert_eq!(changes(&NEW, &hit, Some(&NEW)), done);
        assert!(changes(&NEW, &hit, None).contains(&Change::DoorOff { door: 0, fall: false }), "lost before we came");
        assert_eq!(changes(&hit, &Condition { flags: C_LIGHTS, ..NEW }, Some(&hit)), [Change::Repair]);
        // A door moves with its owner's, and is not shut on whoever climbs in here.
        let open = Condition { open: 1, ..NEW };
        assert_eq!(changes(&NEW, &open, Some(&NEW)), [Change::Door { door: 0, open: true }]);
        assert!(changes(&open, &NEW, Some(&NEW)).is_empty());
    }

    #[test]
    fn a_wreck_blows_up_once() {
        let wreck = Condition { flags: C_WRECK, body: 0, ..NEW };
        let mut s = Shown::default();
        assert!(s.step(0, &NEW, &NEW, false).is_empty());
        assert_eq!(s.step(10, &NEW, &wreck, false), [Change::Blow { quiet: false }]);
        assert!(s.step(2000, &NEW, &wreck, false).is_empty());
        assert_eq!(Shown::default().step(0, &NEW, &wreck, false), [Change::Blow { quiet: true }]);
    }

    #[test]
    fn what_the_game_keeps_undoing_is_let_be() {
        let lit = Condition { flags: C_LIGHTS, ..NEW };
        let mut s = Shown::default();
        let mut done = 0;
        for t in (0..60_000).step_by(100) {
            if s.due(t, &lit) {
                done += s.step(t, &NEW, &lit, false).len();
            }
        }
        assert!((4..=8).contains(&done), "{done}");
        assert_eq!((s.horn(&Condition { flags: C_HORN, ..NEW }), s.horn(&NEW), s.horn(&NEW)), (Some(Change::Horn(true)), Some(Change::Horn(false)), None));
    }

    #[test]
    fn lights_that_blink_off_are_not_told() {
        let lit = Condition { flags: C_LIGHTS, ..NEW };
        let mut t = Told::default();
        assert_eq!(t.news(1000, NEW), None);
        assert_eq!(t.news(1100, lit), Some(lit));
        assert_eq!(t.news(1200, NEW), None);
        assert_eq!(t.news(1800, NEW), Some(NEW));
        let mut t = Told::anew();
        assert_eq!((t.news(1000, NEW), t.news(1100, NEW)), (Some(NEW), None), "whatever the last owner said");
    }
}
