//! The bones of a player as their game draws them, for the copies in the others' games: two
//! unreliable messages beside [`crate::MOVE`] and [`crate::SNAPSHOT`]. What an animation moves is
//! sent, each bone's turn under its parent and a few places; muscles and clothes are left to the
//! game that shows it. That choice, and the checks of what comes in, are FasterMP's
//! (`mods/sixm/src/pose.rs`, GPL-3.0-or-later). See CREDITS.md.
//!
//! No version of the protocol says who speaks this: a game that reads poses sends an empty one of
//! the kind now and then, a server that relays them answers with one. An older game never hears
//! any, an older server never gets any but the empty ones, which it drops as it does all it does
//! not know.

use crate::{MAGIC, R, W};

/// Client to server: nothing (I read these), or a pose of mine.
pub const BONES: u8 = 7;
/// Server to client: nothing (I pass these on), or a player's net id and their pose.
pub const BONES_OF: u8 = 14;

/// The bones of a body that all of its model share; a person has under 600.
pub const MAX_SHARED: usize = 1024;
/// An animation moves about 80 to 130.
pub const MAX_TURNS: usize = 160;
pub const MAX_PLACES: usize = 6;
/// These are in every pose: what everything else hangs on.
pub const ROOTS: usize = 4;
pub const ROOT_PLACES: usize = 2;

const HEAD: usize = 14;
const TURN: usize = 5;
const PLACE: usize = 8;
/// The longest pose, without the three bytes before it.
pub const MAX_BODY: usize = HEAD + MAX_SHARED / 8 + MAX_TURNS * TURN + MAX_PLACES * PLACE;

/// Which skeleton a pose is of: how many bones, and a print of what hangs on what.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rig {
    pub shared: u16,
    pub print: u32,
}

/// One pose. The bones are in order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bones {
    pub seq: u16,
    /// On the shared clock, as a MOVE's.
    pub t: u32,
    /// The bones were looked at this long before `t` too, and were still those of the pose sent
    /// before this one: a body that stood still did not start to move then.
    pub back: u8,
    pub rig: Rig,
    /// Each bone's turn under its parent (x, y, z, w).
    pub turns: Vec<(u16, [f32; 4])>,
    /// Metres.
    pub places: Vec<(u16, [f32; 3])>,
}

/// The largest part is left out (it follows from the other three), 12 bits each for them: within
/// a twentieth of a degree.
fn pack(q: [f32; 4]) -> [u8; TURN] {
    let big = (0..4).max_by(|&a, &b| q[a].abs().total_cmp(&q[b].abs())).unwrap_or(3);
    let sign = if q[big] < 0.0 { -1.0 } else { 1.0 };
    let mut bits = big as u64;
    for (k, i) in (0..4).filter(|&i| i != big).enumerate() {
        let v = (q[i] * sign * std::f32::consts::SQRT_2).clamp(-1.0, 1.0);
        bits |= (((v + 1.0) * 2047.0).round() as u64) << (2 + 12 * k);
    }
    let b = bits.to_le_bytes();
    [b[0], b[1], b[2], b[3], b[4]]
}

/// `None`: no turn packs to this.
fn unpack(p: &[u8]) -> Option<[f32; 4]> {
    let mut b = [0u8; 8];
    b[..TURN].copy_from_slice(p);
    let bits = u64::from_le_bytes(b);
    let big = (bits & 3) as usize;
    let mut q = [0.0f32; 4];
    let mut sum = 0.0;
    for (k, i) in (0..4).filter(|&i| i != big).enumerate() {
        let v = (((bits >> (2 + 12 * k)) & 0xFFF) as f32 / 2047.0 - 1.0) / std::f32::consts::SQRT_2;
        q[i] = v;
        sum += v * v;
    }
    q[big] = (1.0 - sum).max(0.0).sqrt();
    // The one left out was the largest, but for the rounding.
    (bits >> 38 == 0 && q.iter().all(|v| v.abs() <= q[big] + 0.01)).then_some(q)
}

fn head(kind: u8) -> Vec<u8> {
    W::new(kind).0
}

fn body_of(b: &[u8], kind: u8) -> Option<&[u8]> {
    (b.len() >= 3 && b[..2] == MAGIC && b[2] == kind).then(|| &b[3..])
}

/// Said to the server: poses are read here.
pub fn reads() -> Vec<u8> {
    head(BONES)
}

/// The server's answer: they are passed on here.
pub fn relays() -> Vec<u8> {
    head(BONES_OF)
}

/// What a client sent, for the server; empty: it reads poses.
pub fn from_client(b: &[u8]) -> Option<&[u8]> {
    body_of(b, BONES)
}

/// Whether a server passes this on. What is in it is for the games to check.
pub fn may_pass(body: &[u8]) -> bool {
    (HEAD..=MAX_BODY).contains(&body.len())
}

/// `net`'s pose as the server passes it on.
pub fn pass_on(net: u16, body: &[u8]) -> Vec<u8> {
    let mut b = Vec::with_capacity(5 + body.len());
    b.extend_from_slice(&head(BONES_OF));
    b.extend_from_slice(&net.to_le_bytes());
    b.extend_from_slice(body);
    b
}

/// What a server sent about poses.
#[derive(Debug, PartialEq)]
pub enum FromServer {
    Relays,
    Of(u16, Bones),
}

pub fn from_server(b: &[u8]) -> Option<FromServer> {
    let body = body_of(b, BONES_OF)?;
    if body.is_empty() {
        return Some(FromServer::Relays);
    }
    let mut r = R(body);
    Some(FromServer::Of(r.u16()?, Bones::decode(r.0)?))
}

impl Bones {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = W::new(BONES);
        w.u16(self.seq);
        w.u32(self.t);
        w.u8(self.back);
        w.u16(self.rig.shared);
        w.u32(self.rig.print);
        w.u8(self.places.len() as u8);
        let mask = w.0.len();
        w.0.resize(mask + (self.rig.shared as usize).div_ceil(8), 0);
        for &(i, q) in &self.turns {
            w.0[mask + i as usize / 8] |= 1 << (i % 8);
            w.0.extend_from_slice(&pack(q));
        }
        for &(i, at) in &self.places {
            w.u16(i);
            at.iter().for_each(|v| w.u16((v * 2_000.0).round() as i16 as u16));
        }
        w.0
    }

    /// Of a body as [`from_client`] gives it. Anybody can send anything: only what a game of ours
    /// makes is taken.
    pub fn decode(body: &[u8]) -> Option<Bones> {
        if !may_pass(body) {
            return None;
        }
        let mut r = R(body);
        let (seq, t, back) = (r.u16()?, r.u32()?, r.u8()?);
        let rig = Rig { shared: r.u16()?, print: r.u32()? };
        let (shared, places) = (rig.shared as usize, r.u8()? as usize);
        if !(ROOTS..=MAX_SHARED).contains(&shared) || !(ROOT_PLACES..=MAX_PLACES).contains(&places) {
            return None;
        }
        let mask = r.take(shared.div_ceil(8))?;
        let has = |i: usize| mask[i / 8] & (1 << (i % 8)) != 0;
        let turns = mask.iter().map(|m| m.count_ones() as usize).sum::<usize>();
        let whole = (0..ROOTS).all(has) && (shared..mask.len() * 8).all(|i| !has(i));
        if !whole || turns > MAX_TURNS || r.0.len() != turns * TURN + places * PLACE {
            return None;
        }
        let mut out = Bones { seq, t, back, rig, turns: Vec::with_capacity(turns), places: Vec::with_capacity(places) };
        for i in (0..shared).filter(|&i| has(i)) {
            out.turns.push((i as u16, unpack(r.take(TURN)?)?));
        }
        for _ in 0..places {
            let i = r.u16()?;
            let mut part = || Some(r.u16()? as i16 as f32 / 2_000.0);
            let at = [part()?, part()?, part()?];
            if i as usize >= shared || out.places.last().is_some_and(|p| p.0 >= i) {
                return None;
            }
            out.places.push((i, at));
        }
        (0..ROOT_PLACES).all(|i| out.places[i].0 as usize == i).then_some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Rng;
    use crate::Msg;

    fn turn(rng: &mut Rng) -> [f32; 4] {
        let q: [f32; 4] = std::array::from_fn(|_| rng.f() as f32 * 2.0 - 1.0);
        let n = q.iter().map(|v| v * v).sum::<f32>().sqrt().max(0.01);
        q.map(|v| v / n)
    }

    fn some(shared: u16, turns: usize, places: usize) -> Bones {
        let mut rng = Rng::new(7);
        let step = shared as usize / turns;
        Bones {
            seq: 65_535,
            t: u32::MAX - 3,
            back: 45,
            rig: Rig { shared, print: 0xDEAD_BEEF },
            turns: (0..turns).map(|i| (if i < ROOTS { i } else { i * step } as u16, turn(&mut rng))).collect(),
            places: (0..places).map(|i| (i as u16 * if i < 2 { 1 } else { 9 }, [0.25, -1.5, 0.0005 * i as f32])).collect(),
        }
    }

    fn body(b: &Bones) -> Vec<u8> {
        from_client(&b.encode()).unwrap().to_vec()
    }

    #[test]
    fn a_pose_comes_back_as_it_was_within_a_tenth_of_a_degree() {
        let b = some(596, 97, 5);
        let back = Bones::decode(&body(&b)).unwrap();
        assert_eq!((back.seq, back.t, back.back, back.rig), (b.seq, b.t, b.back, b.rig));
        assert_eq!(back.places, b.places);
        for (a, b) in b.turns.iter().zip(&back.turns) {
            let dot = (0..4).map(|k| a.1[k] as f64 * b.1[k] as f64).sum::<f64>().abs().min(1.0);
            assert!(a.0 == b.0 && 2.0 * dot.acos() < 0.1f64.to_radians(), "{a:?} {b:?}");
        }
        assert_eq!(back.turns.len(), 97);
    }

    #[test]
    fn a_turn_at_rest_and_any_other_stay_what_they_are() {
        let rest = unpack(&pack([0.0, 0.0, 0.0, 1.0])).unwrap();
        assert_eq!(rest, [0.0, 0.0, 0.0, 1.0], "nothing trembles");
        assert_eq!(unpack(&pack([0.0, 0.0, 0.0, -1.0])).unwrap(), rest, "the same turn");
        let mut rng = Rng::new(3);
        for _ in 0..10_000 {
            assert!(unpack(&pack(turn(&mut rng))).is_some());
        }
        let h = 0.5;
        assert!(unpack(&pack([h, -h, h, -h])).is_some(), "no part larger than the others");
    }

    #[test]
    fn the_longest_pose_is_one_datagram() {
        let b = some(MAX_SHARED as u16, MAX_TURNS, MAX_PLACES);
        let sent = pass_on(3, &body(&b));
        assert!(may_pass(&body(&b)) && sent.len() < 1_200, "{}", sent.len());
        assert!(matches!(from_server(&sent), Some(FromServer::Of(3, _))));
    }

    #[test]
    fn a_pose_cut_anywhere_or_with_something_after_it_is_refused() {
        let whole = body(&some(596, 80, 3));
        assert!(Bones::decode(&whole).is_some());
        for n in 0..whole.len() {
            assert!(Bones::decode(&whole[..n]).is_none(), "{n}");
        }
        let mut more = whole;
        more.push(0);
        assert!(Bones::decode(&more).is_none());
    }

    #[test]
    fn what_no_game_of_ours_makes_is_refused() {
        let whole = body(&some(590, 80, 3));
        let with = |at: usize, v: u8| {
            let mut b = whole.clone();
            b[at] = v;
            Bones::decode(&b)
        };
        assert!(with(0, 1).is_some());
        assert!(with(HEAD - 1, 1).is_none(), "one place");
        assert!(with(HEAD - 1, 200).is_none(), "too many places");
        assert!(with(8, 0xFF).is_none(), "more bones than there are");
        assert!(with(HEAD, whole[HEAD] & !1).is_none(), "no root");
        let last = HEAD + 590usize.div_ceil(8) - 1;
        assert!(with(last, whole[last] | 0x80).is_none(), "a bone past the last");
        let places = whole.len() - 3 * PLACE;
        assert!(with(places, 1).is_none(), "the same bone twice");
        assert!(with(places + 2 * PLACE + 1, 0xFF).is_none(), "the place of a bone past the last");
        let turn = HEAD + 590usize.div_ceil(8) + TURN - 1;
        assert!(with(turn, whole[turn] | 0x80).is_none(), "bits nobody writes");
        // Every number any: refused or whole, never a panic, never a number that is none.
        let mut rng = Rng::new(11);
        for _ in 0..20_000 {
            let mut b = whole.clone();
            for _ in 0..1 + rng.next_u64() % 4 {
                let at = rng.next_u64() as usize % b.len();
                b[at] = rng.next_u64() as u8;
            }
            if let Some(p) = Bones::decode(&b) {
                assert!(p.turns.iter().all(|t| t.1.iter().all(|v| v.is_finite() && v.abs() <= 1.0)));
            }
        }
    }

    #[test]
    fn a_game_that_knows_none_of_it_hears_nothing_in_it() {
        for b in [reads(), relays(), some(596, 80, 3).encode(), pass_on(3, &body(&some(596, 80, 3)))] {
            assert_eq!(Msg::decode(&b), None);
            assert!(crate::read_info_request(&b).is_none() && Msg::hello_version(&b).is_none());
            assert!(crate::ServerInfo::decode(&b).is_none());
        }
        assert_eq!(from_client(&reads()), Some(&[][..]));
        assert_eq!(from_server(&relays()), Some(FromServer::Relays));
        assert_eq!(from_server(&Msg::Bye.encode()), None);
    }
}
