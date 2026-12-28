//! How a character goes about: the way it walks and what is on its face. What a body can do is
//! read from the game ([`crate::manner_title`]), so that only that is offered; here are the names
//! the player reads, and what keeps a body going about as chosen.

use seventh_proto::roster::Manner;

use crate::clothes::joaat;
pub use crate::manner_title::{Manners, Now};
use crate::natives::{Entity, Game};

/// The ways of walking whose name is known, as the player reads them.
pub(crate) const WALKS: [(u32, &str); 26] = [
    (joaat("", "casual"), "Décontractée"),
    (joaat("", "relaxed"), "Tranquille"),
    (joaat("", "party"), "Fêtarde"),
    (joaat("", "brave"), "Sûre de soi"),
    (joaat("", "intimidating"), "Menaçante"),
    (joaat("", "angry"), "Énervée"),
    (joaat("", "muscle"), "Costaud"),
    (joaat("", "sport"), "Sportive"),
    (joaat("", "healthy"), "En forme"),
    (joaat("", "heavy"), "Lourde"),
    (joaat("", "high_heels"), "Talons hauts"),
    (joaat("", "old"), "Âgée"),
    (joaat("", "military"), "Militaire"),
    (joaat("", "police"), "Police"),
    (joaat("", "cop"), "Patrouille"),
    (joaat("", "prisoner"), "Prisonnier"),
    (joaat("", "sad"), "Triste"),
    (joaat("", "depressed"), "Abattue"),
    (joaat("", "scared"), "Apeurée"),
    (joaat("", "tired"), "Fatiguée"),
    (joaat("", "injured"), "Blessée"),
    (joaat("", "tipsy"), "Éméchée"),
    (joaat("", "slightlydrunk"), "Un peu ivre"),
    (joaat("", "drunk"), "Ivre"),
    (joaat("", "jason"), "Comme Jason"),
    (joaat("", "lucia"), "Comme Lucia"),
];
/// The body's usual one, under its own name.
pub(crate) const USUAL_WALK: u32 = joaat("", "default");

pub const NO_MOOD: u32 = joaat("mood", "normal");
pub(crate) const MOODS: [(u32, &str); 25] = [
    (joaat("mood", "happy"), "Joyeuse"),
    (joaat("mood", "excited"), "Excitée"),
    (joaat("mood", "curious"), "Curieuse"),
    (joaat("mood", "aiming"), "Concentrée"),
    (joaat("mood", "angry"), "En colère"),
    (joaat("mood", "disgust"), "Dégoûtée"),
    (joaat("mood", "bored"), "Ennuyée"),
    (joaat("mood", "sad"), "Triste"),
    (joaat("mood", "concerned"), "Inquiète"),
    (joaat("mood", "nervous"), "Nerveuse"),
    (joaat("mood", "stressed"), "Stressée"),
    (joaat("mood", "scared"), "Effrayée"),
    (joaat("mood", "panic"), "Paniquée"),
    (joaat("mood", "tired"), "Fatiguée"),
    (joaat("mood", "exhausted"), "Épuisée"),
    (joaat("mood", "sleeping"), "Endormie"),
    (joaat("mood", "sick"), "Malade"),
    (joaat("mood", "dazed"), "Sonnée"),
    (joaat("mood", "high"), "Planante"),
    (joaat("mood", "stoned"), "Défoncée"),
    (joaat("mood", "talking"), "Bavarde"),
    (joaat("mood", "dancinglow"), "Danse calme"),
    (joaat("mood", "dancinghigh"), "Danse déchaînée"),
    (joaat("mood", "falling"), "En pleine chute"),
    (joaat("mood", "electrocuted"), "Électrocutée"),
];

/// Every mood there is a name for.
pub fn moods() -> impl Iterator<Item = u32> {
    MOODS.iter().map(|m| m.0)
}

/// The name of one of them, `among` those the body has: one without a name has a number.
fn name_of(it: u32, among: &[u32], known: &[(u32, &str)], other: &str) -> String {
    if let Some(k) = known.iter().find(|k| k.0 == it) {
        return k.1.into();
    }
    let unnamed = |w: &&u32| known.iter().all(|k| k.0 != **w);
    match among.iter().filter(unnamed).position(|&w| w == it) {
        Some(i) => format!("{other} {}", i + 1),
        None => "Autre".into(),
    }
}

pub fn mood_name(mood: u32, among: &[u32]) -> String {
    if mood == 0 || mood == NO_MOOD { "Normale".into() } else { name_of(mood, among, &MOODS, "Humeur") }
}

pub fn walk_name(walk: u32, among: &[u32]) -> String {
    if walk == 0 { "Normale".into() } else { name_of(walk, among, &WALKS, "Style") }
}

/// Asks what a body can do until the title says: its walks and moods come with its data, a while
/// after the body itself.
#[derive(Debug, Default)]
pub struct Lister {
    ped: Option<Entity>,
    at: u64,
    tries: u32,
    walks: Vec<u32>,
    moods: Vec<u32>,
}

impl Lister {
    /// The walks and the moods, when more of them were found.
    pub fn step(&mut self, g: &mut impl Game, now: u64, ped: Entity) -> Option<(Vec<u32>, Vec<u32>)> {
        const AGAIN_MS: u64 = 5_000;
        const MANY: u32 = 12;
        if self.ped != Some(ped) {
            *self = Lister { ped: Some(ped), ..Lister::default() };
        }
        if now < self.at || (!self.walks.is_empty() && !self.moods.is_empty()) {
            return None;
        }
        self.tries += 1;
        self.at = now + if self.tries < MANY { AGAIN_MS } else { 12 * AGAIN_MS };
        // One of them missing does not take the other away.
        let (walks, moods) = g.manners_of(ped);
        let more = |had: &mut Vec<u32>, has: Option<Vec<u32>>| match has {
            Some(l) if had.is_empty() && !l.is_empty() => {
                *had = l;
                true
            }
            _ => false,
        };
        let news = more(&mut self.walks, walks) | more(&mut self.moods, moods);
        if news || self.tries == MANY {
            tracing::info!("online: the body has {} walks and {} moods, at try {}", self.walks.len(), self.moods.len(), self.tries);
        }
        news.then(|| (self.walks.clone(), self.moods.clone()))
    }
}

/// The animations of a way of walking are waited for this long before the log says so.
const LOAD_MS: u64 = 8_000;
const LOOK_EVERY_MS: u64 = 500;
/// What the title does not take is not told again before this.
const REFUSED_MS: u64 = 5_000;
/// A choice is looked at this long after it was told.
const PROOF_MS: u64 = 1_000;

/// Keeps a ped going about in one manner: told once, and again when the title says it has another.
#[derive(Clone, Debug, Default)]
pub struct Keeper {
    ped: Option<Entity>,
    on: Manner,
    /// The way being loaded, since when, and whether the log has it.
    asked: Option<(u32, u64, bool)>,
    look_at: u64,
    /// Dead or in a vehicle when last looked at.
    away: bool,
    check_at: u64,
    load_at: u64,
    /// When each was told last: the walk, the mood.
    told: [u64; 2],
    proof_at: Option<u64>,
    /// The choice the log has.
    said: Manner,
}

impl Keeper {
    /// The player's own body, once a frame.
    pub fn own(&mut self, g: &mut impl Game, now: u64, ped: Entity, want: Manner) {
        if now >= self.look_at {
            self.look_at = now + LOOK_EVERY_MS;
            self.away = want != Manner::default() && (g.is_dead(ped) || g.gait(ped).in_vehicle);
        }
        if self.away {
            (self.on, self.asked, self.proof_at) = (Manner::default(), None, None);
        } else {
            self.hold(g, now, ped, want);
        }
    }

    pub fn hold(&mut self, g: &mut impl Game, now: u64, ped: Entity, want: Manner) {
        if self.ped != Some(ped) {
            *self = Keeper { ped: Some(ped), look_at: self.look_at, ..Keeper::default() };
        }
        self.look(g, now, ped, want);
        if self.on.mood != want.mood {
            g.set_mood(ped, want.mood);
            (self.on.mood, self.told[1], self.proof_at) = (want.mood, now, Some(now + PROOF_MS));
        }
        if self.on.walk == want.walk {
            return;
        }
        // Late ones are asked for at the pace of the looks.
        if self.asked.is_some_and(|a| a.0 == want.walk && a.2 && now < self.load_at) {
            return;
        }
        self.load_at = now + LOOK_EVERY_MS;
        if want.walk != 0 && !g.walk_loaded(ped, want.walk) {
            let (since, said) = match self.asked {
                Some((walk, since, said)) if walk == want.walk => (since, said),
                _ => (now, false),
            };
            let late = now.saturating_sub(since) >= LOAD_MS;
            if late && !said {
                tracing::info!("online: the walk {:08x} is still not loaded: still waiting", want.walk);
            }
            self.asked = Some((want.walk, since, said || late));
            return;
        }
        g.set_walk(ped, want.walk);
        let waited = self.asked.take().map_or(0, |a| now.saturating_sub(a.1));
        if self.said != want {
            tracing::info!("online: walk {:08x} told to ped {:x} after {waited} ms of loading", want.walk, ped[0]);
        }
        (self.on.walk, self.told[0], self.proof_at) = (want.walk, now, Some(now + PROOF_MS));
    }

    /// What the title says the ped has: what it lost is told again.
    fn look(&mut self, g: &mut impl Game, now: u64, ped: Entity, want: Manner) {
        // With a walk still loading, the proof waits for it.
        let proof = self.asked.is_none() && self.proof_at.is_some_and(|t| now >= t);
        if !proof && (now < self.check_at || self.on == Manner::default()) {
            return;
        }
        self.check_at = now + LOOK_EVERY_MS;
        let has = g.manner_now(ped);
        if proof {
            self.proof_at = None;
        }
        // Once for each choice, not for what is told again.
        if proof && self.said != want {
            self.said = want;
            let w = has.walk.unwrap_or_default();
            tracing::info!(
                "online: ped {:x} asked for walk {:08x} and mood {:08x}; the title has set {:08x} (wanted {:08x}), \
                 way asked {:08x}, playing {:08x}, mood {:08x}{}",
                ped[0], want.walk, want.mood, w.set, w.wanted, w.desired, w.playing, has.mood.unwrap_or(0),
                if has.walk.is_none() || has.mood.is_none() { " (not all of it could be read)" } else { "" }
            );
        }
        let due = |told: u64| now.saturating_sub(told) >= REFUSED_MS;
        if self.on.walk != 0 && has.walk.is_some_and(|w| !w.holds(self.on.walk)) && due(self.told[0]) {
            self.on.walk = 0;
        }
        if self.on.mood != 0 && has.mood.is_some_and(|m| m != self.on.mood) && due(self.told[1]) {
            self.on.mood = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manner_title::Walking;
    use crate::remotes::fake::FakeGame;

    fn told(g: &mut FakeGame) -> Vec<String> {
        std::mem::take(&mut g.log).into_iter().filter(|l| l.starts_with("walk") || l.starts_with("mood")).collect()
    }

    #[test]
    fn the_names_are_the_games() {
        assert_eq!((USUAL_WALK, WALKS[0].0, WALKS[5].0, WALKS[23].0), (0xE4DF_46D5, 0xF4E1_CC96, 0x1081_EE65, 0x3FDB_A102));
        assert_eq!((WALKS[24].0, WALKS[25].0), (0x257E_5BAC, 0x2FE5_AF54));
        assert_eq!((NO_MOOD, MOODS[0].0, MOODS[4].0, MOODS[7].0), (0xD4C4_0235, 0x2C82_3F84, 0x0832_2EB1, 0x4561_4007));
        let more = [0x686A_B158, 0x561C_881B, 0xA2F5_1D8D, 0xA1C5_3A5B, 0x6A52_85B0];
        assert_eq!([20, 21, 22, 23, 24].map(|i: usize| MOODS[i].0), more);
        for names in [WALKS.map(|w| w.1).as_slice(), MOODS.map(|m| m.1).as_slice()] {
            let mut n = names.to_vec();
            n.sort_unstable();
            n.dedup();
            assert_eq!(n.len(), names.len());
        }
        let said = [0, WALKS[1].0, 9, 77].map(|w| walk_name(w, &[WALKS[0].0, WALKS[1].0, 5, 9]));
        assert_eq!(said, ["Normale", "Tranquille", "Style 2", "Autre"]);
        let said = [0, NO_MOOD, MOODS[0].0, 8].map(|m| mood_name(m, &[MOODS[0].0, 8]));
        assert_eq!(said, ["Normale", "Normale", "Joyeuse", "Humeur 1"]);
    }

    #[test]
    fn a_manner_is_told_once_and_again_after_a_ride() {
        let (mut g, mut k) = (FakeGame::default(), Keeper::default());
        let (ped, want) = ([7, 0], Manner { walk: 5, mood: 6 });
        k.own(&mut g, 0, ped, Manner::default());
        assert!(told(&mut g).is_empty(), "nothing chosen: the game's own is left alone");
        k.own(&mut g, 10, ped, want);
        assert_eq!(told(&mut g), ["mood 6"], "its animations are on the way");
        g.walks_loaded = true;
        k.own(&mut g, 20, ped, want);
        k.own(&mut g, 30, ped, want);
        assert_eq!(told(&mut g), ["walk 5"]);
        g.gait.in_vehicle = true;
        k.own(&mut g, 1_000, ped, want);
        g.gait.in_vehicle = false;
        k.own(&mut g, 1_100, ped, want);
        assert!(told(&mut g).is_empty(), "not in a vehicle");
        k.own(&mut g, 1_600, ped, want);
        assert_eq!(told(&mut g), ["mood 6", "walk 5"]);
        k.own(&mut g, 1_700, ped, Manner::default());
        assert_eq!(told(&mut g), ["mood 0", "walk 0"]);
        k.own(&mut g, 1_800, [8, 0], want);
        assert_eq!(told(&mut g), ["mood 6", "walk 5"], "another body");
    }

    #[test]
    fn a_walk_that_loads_late_is_taken_when_it_does() {
        let (mut g, mut k) = (FakeGame::default(), Keeper::default());
        let want = Manner { walk: 9, mood: 0 };
        for t in [0, 7_000, 9_000, 60_000] {
            k.hold(&mut g, t, [8, 0], want);
        }
        assert!(told(&mut g).is_empty());
        g.walks_loaded = true;
        k.hold(&mut g, 60_500, [8, 0], want);
        assert_eq!(told(&mut g), ["walk 9"]);
        // The log has the choice once the title was asked what became of it.
        assert_eq!(k.said, Manner::default());
        k.hold(&mut g, 61_500, [8, 0], want);
        assert_eq!((k.said, k.proof_at), (want, None));
    }

    #[test]
    fn what_the_title_lost_is_told_again_and_what_it_holds_is_not() {
        let (mut g, mut k) = (FakeGame::default(), Keeper::default());
        g.walks_loaded = true;
        let want = Manner { walk: 5, mood: 6 };
        let has = |wanted, desired, mood| Now { walk: Some(Walking { wanted, desired, ..Walking::default() }), mood: Some(mood) };
        k.hold(&mut g, 0, [7, 0], want);
        assert_eq!(told(&mut g), ["mood 6", "walk 5"]);
        // Held, as a set or as a way: nothing more is said.
        for (t, now) in [(10_000, has(5, 0, 6)), (20_000, has(1, 5, 6))] {
            g.manner = now;
            k.hold(&mut g, t, [7, 0], want);
        }
        assert!(told(&mut g).is_empty());
        g.manner = has(1, 5, 99);
        k.hold(&mut g, 30_000, [7, 0], want);
        assert_eq!(told(&mut g), ["mood 6"], "a stronger mood of the game's went by");
        g.manner = has(1, 0, 6);
        k.hold(&mut g, 30_500, [7, 0], want);
        assert_eq!(told(&mut g), ["walk 5"]);
        // Never taken: not told at every look.
        for t in (31_000..41_000).step_by(100) {
            k.hold(&mut g, t, [7, 0], want);
        }
        assert_eq!(told(&mut g), ["walk 5"; 2]);
        // Not readable: left as told.
        g.manner = Now::default();
        k.hold(&mut g, 90_000, [7, 0], want);
        assert!(told(&mut g).is_empty());
    }

    #[test]
    fn the_lists_are_asked_for_until_they_come_each_on_its_own() {
        let (mut g, mut l) = (FakeGame::default(), Lister::default());
        assert_eq!(l.step(&mut g, 0, [7, 0]), None);
        g.manners = (None, Some(vec![6]));
        assert_eq!(l.step(&mut g, 100, [7, 0]), None, "not at every frame");
        assert_eq!(l.step(&mut g, 5_000, [7, 0]), Some((vec![], vec![6])));
        assert_eq!(l.step(&mut g, 10_000, [7, 0]), None);
        g.manners = (Some(vec![5]), None);
        assert_eq!(l.step(&mut g, 15_000, [7, 0]), Some((vec![5], vec![6])));
        g.manners = (Some(vec![1]), Some(vec![2]));
        assert_eq!(l.step(&mut g, 90_000, [7, 0]), None, "it has them");
        assert_eq!(l.step(&mut g, 90_010, [8, 0]), Some((vec![1], vec![2])), "another body");
    }
}
