//! Makes the characters' peds: each is one of the game's people in one of their looks.
//!
//! It can also put the face of one of them on the body of another, which is paused: every look asks
//! for the person's own body now ([`Look::body`]), as seen in the game the whole person changed
//! with the face. What follows is about that. The game shapes a
//! head only when a ped is made, so the ped is made in a look put together for it: the pieces of
//! the body without its face, and the face of the other.
//!
//! Which pieces those are is read off a ped of each, standing hidden high above. They stay as long
//! as faces are asked for: the game knows a person's pieces only while one of their model is there.
//! A look put together is kept for the next time and goes back once nobody wears it.
//!
//! The method is FasterMP's (GPL-3.0, `mods/sixm/src/outfit_made.rs`, `tailor.rs`), see CREDITS.md.

use std::collections::HashMap;
use std::sync::LazyLock;

use larp_weather::game::read;
use seventh_proto::{Look, wardrobe};

use crate::clothes::{Drawn, is_body, joaat};
use crate::engine::{PedTask, Site, guarded, same};
use crate::natives::{As, Entity, Game};

const MODEL_WAIT_MS: u64 = 10_000;
/// Reading what someone is drawn with: how often, unchanged for how long, for how long at most, and
/// when they are shown (high up) because hidden ones do not come in.
const READ_EVERY_MS: u64 = 100;
const STEADY_MS: u64 = 300;
const SHOWN_AFTER_MS: u64 = 1_500;
const READ_WITHIN_MS: u64 = 8_000;
/// A person's pieces are known to the game a moment after the person is there.
const KNOWN_WITHIN_MS: u64 = 3_000;
/// What did not work is not tried again for this long.
const AGAIN_AFTER_MS: u64 = 30_000;
/// How long someone stands by with nothing asked, how many do, and how high.
const IDLE_MS: u64 = 20_000;
const MOST_HELPERS: usize = 4;
const ABOVE: f32 = 40.0;
/// Looks put together at once (the game has room for some 125).
const MOST_MADE: usize = 60;
/// The most pieces in one.
const MOST_PIECES: usize = 64;

/// A piece's first state.
pub const BASE_STATE: u32 = 0x44E2_1C90;

/// The categories of the head and what grows on it, and of the skin's colour.
static FACE: LazyLock<Vec<u32>> = LazyLock::new(|| {
    [
        "heads", "eyes", "teeth", "brows", "eyebrows", "lashes", "eyelashes", "hair", "hairstrands", "haircolor", "beard",
        "mustache", "stubble", "beardcolor", "skintone",
    ]
    .iter()
    .flat_map(|n| ["", "alt", "proxy"].map(|p| joaat(p, n)))
    .collect()
});
const HEADS: u32 = joaat("", "heads");
const EYES: u32 = joaat("", "eyes");

/// The answer to [`Game::cast`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cast {
    /// Ask again the next frame.
    Wait,
    /// On the way: a ticket for [`Game::poll_ped`]. Not `whole`: the body with its own face,
    /// because the one chosen cannot be put on it.
    Made { ticket: u32, whole: bool },
    Refused,
}

/// What one of the game's people is drawn with, in one of their looks.
#[derive(Clone, Debug)]
struct Person {
    look: u32,
    pieces: Vec<Drawn>,
}

#[derive(Debug)]
enum Stage {
    Loading { since: u64 },
    Making { ticket: u32 },
    Reading { ped: Entity, since: u64, next: u64, last: Vec<Drawn>, steady: u64, shown: bool },
    Here { ped: Entity },
}

#[derive(Debug)]
struct Helper {
    model: u64,
    /// The look asked for (0: their first), and the one they are made in, once known.
    preset: u32,
    look: u32,
    stage: Stage,
    used: u64,
}

type Face = (u64, u64, u32);

/// A look put together, and who wears it.
#[derive(Debug)]
struct Made {
    face: Face,
    handle: u32,
    name: [u32; 3],
    used: u64,
    tickets: Vec<u32>,
    peds: Vec<Entity>,
}

type Why = &'static str;

#[derive(Debug, Default)]
pub struct Faces {
    helpers: Vec<Helper>,
    people: HashMap<(u64, u32), Person>,
    made: Vec<Made>,
    refused: HashMap<Face, (Why, u64)>,
    /// The face whose pieces the game does not all know yet: since when, and when to ask again.
    unknown: Option<(Face, u64, u64)>,
    /// Creations nobody waits for: deleted as they come.
    orphans: Vec<u32>,
}

/// A piece for a look: without the needed ones nobody is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Piece {
    item: u32,
    state: u32,
    need: bool,
}

/// The body's pieces with the other's face. Pieces without a category that are not clothes either
/// say nothing of what they are; the skin's and the hair's colour are among them, so they go with
/// the face.
fn together(body: &[Drawn], face: &[Drawn]) -> Vec<Piece> {
    let of_face = |d: &&Drawn| FACE.contains(&d.category);
    let plain = |d: &&Drawn| d.category == 0 && wardrobe::piece(d.item).is_none();
    let extras = if face.iter().any(|d| plain(&d)) { face } else { body };
    let mut out: Vec<Piece> = Vec::new();
    let parts = (body.iter().filter(|d| !of_face(d) && !plain(d)).map(|d| (d, true)))
        .chain(face.iter().filter(of_face).map(|d| (d, d.category == HEADS || d.category == EYES)))
        .chain(extras.iter().filter(plain).map(|d| (d, false)));
    for (d, need) in parts {
        if d.item != 0 && out.len() < MOST_PIECES && !out.iter().any(|p| p.item == d.item) {
            out.push(Piece { item: d.item, state: if d.state == 0 { BASE_STATE } else { d.state }, need });
        }
    }
    out
}

fn whole(drawn: &[Drawn]) -> bool {
    drawn.iter().any(|d| d.category == HEADS) && drawn.iter().any(|d| is_body(d.category))
}

impl Faces {
    /// Starts a ped in this look where asked; to be asked every frame until it is not
    /// [`Cast::Wait`]. Whoever asks gives up after a time of their own.
    pub fn cast(&mut self, g: &mut impl Game, now: u64, body: u64, look: &Look, pos: [f32; 3], heading: f32) -> Cast {
        if body == look.model {
            if !g.request_model(body) {
                return Cast::Wait;
            }
            let how = if look.preset == 0 { As::Any } else { As::Look(look.preset) };
            let ticket = g.start_ped(body, how, pos, heading);
            return ticket.map_or(Cast::Refused, |ticket| Cast::Made { ticket, whole: true });
        }
        let made = match self.outfit(g, now, body, look, pos) {
            None => return Cast::Wait,
            Some(m) => m,
        };
        let how = match made {
            Ok(how) => how,
            Err(_) => self.people.get(&(body, 0)).map_or(As::Any, |p| As::Look(p.look)),
        };
        if !g.request_model(body) {
            return Cast::Wait;
        }
        let Some(ticket) = g.start_ped(body, how, pos, heading) else { return Cast::Refused };
        if let As::Made(name) = how
            && let Some(m) = self.made.iter_mut().find(|m| m.name == name)
        {
            m.tickets.push(ticket);
        }
        Cast::Made { ticket, whole: made.is_ok() }
    }

    /// A creation ended: with this ped, or with none.
    pub fn came(&mut self, ticket: u32, ped: Option<Entity>) {
        for m in &mut self.made {
            if let Some(i) = m.tickets.iter().position(|&t| t == ticket) {
                m.tickets.swap_remove(i);
                m.peds.extend(ped);
            }
        }
    }

    /// Once a frame, whatever goes on.
    pub fn upkeep(&mut self, g: &mut impl Game, now: u64) {
        self.orphans.retain(|&t| match g.poll_ped(t) {
            PedTask::Waiting => true,
            PedTask::Refused => false,
            PedTask::Done(e) => {
                g.delete_ped(e);
                false
            }
        });
        while let Some(i) = self.helpers.iter().position(|h| now.saturating_sub(h.used) >= IDLE_MS) {
            self.dismiss(g, i);
        }
    }

    /// The peds went with their world; what was read stays true.
    pub fn world_gone(&mut self, g: &mut impl Game) {
        for m in std::mem::take(&mut self.made) {
            g.release_look(m.handle);
        }
        self.helpers.clear();
        self.orphans.clear();
        self.refused.clear();
        self.unknown = None;
    }

    fn dismiss(&mut self, g: &mut impl Game, i: usize) {
        match self.helpers.swap_remove(i).stage {
            Stage::Loading { .. } => {}
            Stage::Making { ticket } => self.orphans.push(ticket),
            Stage::Reading { ped, .. } | Stage::Here { ped } => g.delete_ped(ped),
        }
    }

    /// What to make the ped in; `None`: not known yet.
    fn outfit(&mut self, g: &mut impl Game, now: u64, body: u64, look: &Look, pos: [f32; 3]) -> Option<Result<As, Why>> {
        let face = (body, look.model, look.preset);
        if let Some(m) = self.made.iter_mut().find(|m| m.face == face) {
            m.used = now;
            return Some(Ok(As::Made(m.name)));
        }
        if let Some(&(why, until)) = self.refused.get(&face) {
            if now < until {
                return Some(Err(why));
            }
            self.refused.remove(&face);
        }
        let result = self.put_together(g, now, face, pos)?;
        if let Err(why) = result {
            tracing::warn!(
                "online: the face {:#018x} (look {:08x}) cannot be put on the body {body:#018x}: {why}",
                look.model,
                look.preset
            );
            self.refused.insert(face, (why, now + AGAIN_AFTER_MS));
        }
        Some(result)
    }

    fn put_together(&mut self, g: &mut impl Game, now: u64, face: Face, pos: [f32; 3]) -> Option<Result<As, Why>> {
        let (body, model, preset) = face;
        // Both are asked for at once: they come in together.
        let base = self.person(g, now, body, 0, pos);
        let theirs = self.person(g, now, model, preset, pos);
        let base = match base? {
            Ok(p) => p,
            Err(why) => return Some(Err(why)),
        };
        let theirs = match theirs? {
            Ok(p) => p,
            Err(why) => return Some(Err(why)),
        };
        let since = match self.unknown {
            Some((f, _, next)) if f == face && now < next => return None,
            Some((f, since, _)) if f == face => since,
            _ => now,
        };
        self.unknown = Some((face, since, now + READ_EVERY_MS));
        if !self.room(g, now) {
            return Some(Err("too many faces at once"));
        }
        let mut pieces = together(&base.pieces, &theirs.pieces);
        let ask = |pieces: &[Piece]| pieces.iter().map(|p| (p.item, p.state)).collect::<Vec<_>>();
        let mut made = g.make_look(&ask(&pieces));
        if let Err(missing) = &made
            && !missing.is_empty()
        {
            if now.saturating_sub(since) < KNOWN_WITHIN_MS {
                return None;
            }
            let lost: Vec<String> = missing.iter().map(|i| format!("{i:08x}")).collect();
            tracing::info!("online: the game does not know these pieces of the face {model:#018x}: {}", lost.join(" "));
            if pieces.iter().any(|p| p.need && missing.contains(&p.item)) {
                self.unknown = None;
                return Some(Err("the game does not know all its pieces"));
            }
            pieces.retain(|p| !missing.contains(&p.item));
            made = g.make_look(&ask(&pieces));
        }
        self.unknown = None;
        let Ok((handle, name)) = made else { return Some(Err("the game did not put the look together")) };
        tracing::info!(
            "online: the face {model:#018x} (look {:08x}) is on the body {body:#018x}: {} pieces, {} of the face",
            theirs.look,
            pieces.len(),
            theirs.pieces.iter().filter(|d| FACE.contains(&d.category)).count()
        );
        self.made.push(Made { face, handle, name, used: now, tickets: Vec::new(), peds: Vec::new() });
        Some(Ok(As::Made(name)))
    }

    /// Room for one more look: the one unused longest that nobody wears goes.
    fn room(&mut self, g: &mut impl Game, now: u64) -> bool {
        if self.made.len() < MOST_MADE {
            return true;
        }
        for m in &mut self.made {
            m.peds.retain(|&e| g.entity_exists(e));
        }
        let free = |m: &Made| m.peds.is_empty() && m.tickets.is_empty() && m.used < now;
        let oldest = (0..self.made.len()).filter(|&i| free(&self.made[i])).min_by_key(|&i| self.made[i].used);
        let Some(i) = oldest else { return false };
        g.release_look(self.made.swap_remove(i).handle);
        true
    }

    /// Someone of this model standing by, and what they are drawn with in this look.
    fn person(&mut self, g: &mut impl Game, now: u64, model: u64, preset: u32, pos: [f32; 3]) -> Option<Result<Person, Why>> {
        // Over the player: far from them nothing of a person comes in.
        let pos = g.player_ped().and_then(|me| g.coords(me)).unwrap_or(pos);
        let known = self.people.get(&(model, preset)).cloned();
        let of_model = self.helpers.iter().position(|h| h.model == model);
        let i = match of_model {
            Some(i) if known.is_some() || self.helpers[i].preset == preset => i,
            other => {
                if let Some(i) = other {
                    self.dismiss(g, i);
                } else if self.helpers.len() >= MOST_HELPERS
                    && let Some(i) = (0..self.helpers.len()).filter(|&i| self.helpers[i].used < now).min_by_key(|&i| self.helpers[i].used)
                {
                    self.dismiss(g, i);
                }
                let look = known.as_ref().map_or(preset, |p| p.look);
                self.helpers.push(Helper { model, preset, look, stage: Stage::Loading { since: now }, used: now });
                return None;
            }
        };
        let h = &mut self.helpers[i];
        h.used = now;
        let failed = match &mut h.stage {
            Stage::Loading { since } => {
                if g.request_model(model) {
                    let how = if h.look == 0 { As::Any } else { As::Look(h.look) };
                    match g.start_ped(model, how, [pos[0], pos[1], pos[2] + ABOVE], 0.0) {
                        Some(ticket) => {
                            h.stage = Stage::Making { ticket };
                            return None;
                        }
                        None => "the game would not make its person",
                    }
                } else if now.saturating_sub(*since) < MODEL_WAIT_MS {
                    return None;
                } else {
                    "its person did not load"
                }
            }
            Stage::Making { ticket } => match g.poll_ped(*ticket) {
                PedTask::Waiting => return None,
                PedTask::Refused => "the game refused its person",
                PedTask::Done(ped) => {
                    g.hide_body(ped, true);
                    h.stage = Stage::Reading { ped, since: now, next: now, last: Vec::new(), steady: now, shown: false };
                    return None;
                }
            },
            Stage::Reading { ped, since, next, last, steady, shown } => {
                let ped = *ped;
                if let Some(p) = known.clone().filter(|_| self.people.contains_key(&(model, h.preset))) {
                    h.stage = Stage::Here { ped };
                    return Some(Ok(p));
                }
                if now < *next {
                    return None;
                }
                *next = now + READ_EVERY_MS;
                let looks = g.looks_of(ped);
                if h.look == 0
                    && let Some(&first) = looks.first()
                {
                    h.look = first;
                    if g.look_of(ped) != Some(first) {
                        g.delete_ped(ped);
                        h.stage = Stage::Loading { since: now };
                        return None;
                    }
                }
                let drawn = g.drawn(ped).unwrap_or_default();
                if drawn != *last {
                    (*last, *steady) = (drawn, now);
                } else if whole(last) && now.saturating_sub(*steady) >= STEADY_MS {
                    let p = Person { look: h.look, pieces: std::mem::take(last) };
                    h.stage = Stage::Here { ped };
                    said(model, &p);
                    if h.preset == 0 {
                        self.people.insert((model, p.look), p.clone());
                    }
                    self.people.insert((model, h.preset), p.clone());
                    return Some(Ok(known.unwrap_or(p)));
                }
                let waited = now.saturating_sub(*since);
                if waited >= SHOWN_AFTER_MS && !std::mem::replace(shown, true) {
                    g.show_body(ped);
                }
                if waited < READ_WITHIN_MS {
                    return None;
                }
                "what its person is drawn with cannot be read"
            }
            Stage::Here { ped } => {
                if g.entity_exists(*ped)
                    && let Some(p) = known
                {
                    return Some(Ok(p));
                }
                h.stage = Stage::Loading { since: now };
                return None;
            }
        };
        self.dismiss(g, i);
        Some(Err(failed))
    }
}

/// Once per person: what they are made of, for the log of a face that does not look right.
fn said(model: u64, p: &Person) {
    let all: Vec<String> = p.pieces.iter().map(|d| format!("{:08x}/{:08x}:{:08x}", d.category, d.item, d.state)).collect();
    tracing::info!("online: person {model:#018x} in look {:08x}: {}", p.look, all.join(" "));
}

/// Closes a collection and asks for what is in it: `(collection, why, 32 bytes, 32 bytes)`.
const CLOSE: usize = 0x279_93D0;
/// `(collection)` -> its record, which begins with the twelve bytes that name it.
const COLLECTION: usize = 0x277_2490;
const SITES: [Site; 2] = [
    Site { name: "CLOSE", rva: CLOSE, bytes: &[0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x81, 0xEC] },
    Site { name: "COLLECTION", rva: COLLECTION, bytes: &[0x0F, 0xB7, 0xC1, 0x3B, 0x05, 0x3B, 0x10, 0x13] },
];
/// Why it is asked for: what the game passes for a script's.
const FOR_A_SCRIPT: u64 = 6;

/// The one step of putting a look together that no script command does.
pub struct Tailor {
    base: usize,
    on: bool,
}

impl Tailor {
    pub fn at(base: usize) -> Tailor {
        let bad = SITES.iter().find(|s| !same(base + s.rva, s.bytes));
        if let Some(s) = bad {
            tracing::warn!("online: {} is not what build 1.0.2.1 has there: everyone keeps the body's own face", s.name);
        }
        Tailor { base, on: bad.is_none() }
    }

    pub fn available(&self) -> bool {
        self.on
    }

    /// Closes a filled collection: what a ped creation takes it by.
    pub fn close(&mut self, handle: u32) -> Option<[u32; 3]> {
        if !self.on {
            return None;
        }
        let (mut after, mut done) = ([0u64; 4], [0u64; 4]);
        let args = [handle as u64, FOR_A_SCRIPT, (&raw mut after) as u64, (&raw mut done) as u64];
        let closed = guarded(self.base, CLOSE, &args);
        let at = closed.and_then(|_| guarded(self.base, COLLECTION, &[handle as u64]));
        // A fault: never again.
        self.on = at.is_some();
        if closed? & 0xFF == 0 {
            return None;
        }
        read::<[u32; 3]>(at? as usize).filter(usable)
    }
}

/// The name of a look put together, not of one of a person's own.
fn usable(name: &[u32; 3]) -> bool {
    name[0] != 0 && name[1] != 0 && name[2] & 0xF == 3
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remotes::fake::FakeGame;
    use seventh_proto::wardrobe::WOMAN;

    const P: [f32; 3] = [1.0, 2.0, 3.0];
    const OTHER: u64 = 0x77;

    fn d(item: u32, category: &str) -> Drawn {
        Drawn { item, category: if category.is_empty() { 0 } else { joaat("", category) }, state: 0 }
    }

    fn face(model: u64) -> Look {
        Look { man: false, ..Look::plain(model) }
    }

    fn game() -> FakeGame {
        let mut g = FakeGame::in_world();
        g.preset = 0x11;
        g.loaded_models.extend([WOMAN, OTHER]);
        let person = |n: u32| {
            vec![d(n + 1, "bodyuppers"), d(n + 2, "bodylowers"), d(n + 3, "heads"), d(n + 4, "eyes"), d(n + 5, "tshirts"), d(n + 6, "hair"), d(n + 7, "")]
        };
        g.people.insert(WOMAN, person(100));
        g.people.insert(OTHER, person(200));
        g
    }

    fn cast(f: &mut Faces, g: &mut FakeGame, now: &mut u64, look: &Look) -> Cast {
        for _ in 0..2_000 {
            *now += 16;
            f.upkeep(g, *now);
            match f.cast(g, *now, WOMAN, look, P, 0.0) {
                Cast::Wait => {}
                Cast::Made { ticket, whole } => {
                    let PedTask::Done(e) = g.poll_ped(ticket) else { panic!("not there") };
                    f.came(ticket, Some(e));
                    return Cast::Made { ticket, whole };
                }
                refused => return refused,
            }
        }
        panic!("still waiting: {f:?}");
    }

    #[test]
    fn another_face_goes_on_the_same_body() {
        let (mut g, mut f, mut now) = (game(), Faces::default(), 0);
        // The person's own body needs nothing put together, in any look of theirs.
        for (preset, how) in [(0, As::Any), (0x12, As::Look(0x12))] {
            let look = Look { preset, ..face(WOMAN) };
            assert!(matches!(cast(&mut f, &mut g, &mut now, &look), Cast::Made { whole: true, .. }));
            assert_eq!((g.made_as.last(), g.looks_made.len(), f.helpers.len()), (Some(&(WOMAN, how)), 0, 0));
        }
        // Another's: the head, eyes, hair and skin of that person, the rest of the body's.
        assert!(matches!(cast(&mut f, &mut g, &mut now, &face(OTHER)), Cast::Made { whole: true, .. }));
        let mut items: Vec<u32> = g.looks_made[0].iter().map(|p| p.0).collect();
        items.sort();
        assert_eq!(items, vec![101, 102, 105, 203, 204, 206, 207]);
        assert!(g.looks_made[0].iter().all(|p| p.1 == BASE_STATE));
        assert!(matches!(g.made_as.last(), Some(&(WOMAN, As::Made(_)))), "the body stays");
        // The same person in another look of theirs is another face too.
        assert!(matches!(cast(&mut f, &mut g, &mut now, &Look { preset: 0x12, ..face(OTHER) }), Cast::Made { whole: true, .. }));
        assert_eq!(g.looks_made.len(), 2);
        // The same again: the look is there already.
        let before = now;
        cast(&mut f, &mut g, &mut now, &face(OTHER));
        assert_eq!((g.looks_made.len(), now - before), (2, 16));
        // The two who stood by go when nobody asks any more, not those made.
        for _ in 0..1_400 {
            now += 16;
            f.upkeep(&mut g, now);
        }
        assert!(f.helpers.is_empty());
        assert_eq!(g.created.len() - g.deleted.len(), 5);
    }

    #[test]
    fn a_face_the_game_does_not_know_leaves_the_body_its_own() {
        let (mut g, mut f, mut now) = (game(), Faces::default(), 0);
        g.unknown_pieces.insert(206);
        assert!(matches!(cast(&mut f, &mut g, &mut now, &face(OTHER)), Cast::Made { whole: true, .. }), "without hair");
        assert!(g.looks_made.last().unwrap().iter().all(|p| p.0 != 206));
        let (mut g, mut f) = (game(), Faces::default());
        g.unknown_pieces.insert(203);
        assert!(matches!(cast(&mut f, &mut g, &mut now, &face(OTHER)), Cast::Made { whole: false, .. }), "a head is needed");
        assert_eq!(g.made_as.last(), Some(&(WOMAN, As::Look(0x11))));
        // Not tried again at once.
        let n = g.created.len();
        cast(&mut f, &mut g, &mut now, &face(OTHER));
        assert_eq!(g.created.len(), n + 1);
        // Nor waited for forever when its person does not load.
        let look = face(0x78);
        assert!(matches!(cast(&mut f, &mut g, &mut now, &look), Cast::Made { whole: false, .. }));
    }

    #[test]
    fn a_look_goes_back_only_when_nobody_wears_it() {
        let (mut g, mut f, mut now) = (game(), Faces::default(), 0);
        for look in 1..=MOST_MADE as u32 {
            cast(&mut f, &mut g, &mut now, &Look { preset: look, ..face(OTHER) });
        }
        assert_eq!((f.made.len(), g.looks_back.len()), (MOST_MADE, 0));
        // All are worn: no room, the body's own face.
        let more = Look { preset: 900, ..face(OTHER) };
        assert!(matches!(cast(&mut f, &mut g, &mut now, &more), Cast::Made { whole: false, .. }));
        let gone = f.made[7].peds[0];
        g.delete_ped(gone);
        let handle = f.made[7].handle;
        now += AGAIN_AFTER_MS;
        assert!(matches!(cast(&mut f, &mut g, &mut now, &more), Cast::Made { whole: true, .. }));
        assert_eq!(g.looks_back, vec![handle]);
        f.world_gone(&mut g);
        assert_eq!(g.looks_back.len(), MOST_MADE + 1);
    }

    #[test]
    fn only_the_name_of_a_look_put_together_is_passed_on() {
        assert!(usable(&[1, 2, 0xFF0F_0403]));
        assert!(!usable(&[0, 2, 0xFF0F_0403]) && !usable(&[1, 2, 0xFF03_0414]));
        assert_eq!([HEADS, EYES, joaat("", "hair")], [0x378A_D10C, 0xEA24_B45E, 0x864B_03AE]);
    }
}
