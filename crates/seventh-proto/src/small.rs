//! What makes room for hundreds of players: the same poses in half the bytes, several messages in
//! one datagram, and the places of everyone for the map without saying each name again.
//!
//! No version of the protocol says who speaks this, as with [`crate::pose`]: a game that reads it
//! says so now and then ([`reads`]), a server that knows it sends it from then on. An older game
//! never hears any, an older server drops what it does not know and sends what it always did.

use crate::{Drive, INFO_REPLY, MAGIC, Moved, Msg, Pose, R, SNAPSHOT, W};

/// Client to server: I read all that is here.
pub const READS: u8 = 15;
/// Server to client: poses, each on a grid finer than anyone sees.
pub const SMALL: u8 = 16;
/// Server to client: whole messages, each after its length.
pub const BUNDLE: u8 = 17;
/// Server to client: where players are, to the metre.
pub const PLACES: u8 = 18;

/// The most bytes of a datagram, so that it stays whole on its way.
pub const MOST_BYTES: usize = 1_200;

pub fn reads() -> Vec<u8> {
    W::new(READS).0
}

fn body_of(b: &[u8], kind: u8) -> Option<&[u8]> {
    (b.len() >= 3 && b[..2] == MAGIC && b[2] == kind).then(|| &b[3..])
}

pub fn is_reads(b: &[u8]) -> bool {
    body_of(b, READS).is_some()
}

// ---- poses --------------------------------------------------------------------------------------

/// Two millimetres, a ten-thousandth of a radian, eight millimetres a second, a hundredth of a
/// degree.
const POS: f32 = 512.0;
const HEADING: f32 = 10_000.0;
const VEL: f32 = 128.0;
const ROT: f32 = 100.0;
const HAS_VEL: u8 = 1;
const HAS_ROT: u8 = 2;
const HAS_DRIVE: u8 = 4;
const HEAD: usize = 3 + 4 + 1;
const LONGEST: usize = 2 + 2 + 1 + 9 + 3 + 1 + 6 + 4 + Drive::SIZE;

fn grid(v: f32, steps: f32, most: i32) -> Option<i32> {
    let v = (v * steps).round();
    (v.abs() <= most as f32).then_some(v as i32)
}

fn three(w: &mut W, v: i32) {
    w.0.extend_from_slice(&v.to_le_bytes()[..3]);
}

fn read_three(r: &mut R) -> Option<i32> {
    let b = r.take(3)?;
    Some(i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8)
}

/// One of a message whose clock is `at`; `None`: it does not fit (the edge of the world, or a pose
/// from more than a minute before).
fn put(w: &mut W, at: u32, m: &Moved) -> Option<()> {
    const WIDE: i32 = (1 << 23) - 1;
    let before = u16::try_from(crate::tdiff(at, m.t)).ok()?;
    let p = &m.pose;
    let pos = [grid(p.pos[0], POS, WIDE)?, grid(p.pos[1], POS, WIDE)?, grid(p.pos[2], POS, WIDE)?];
    let heading = grid(p.heading, HEADING, WIDE)?;
    let short = i16::MAX as i32;
    let vel = [grid(p.vel[0], VEL, short)?, grid(p.vel[1], VEL, short)?, grid(p.vel[2], VEL, short)?];
    let rot = [grid(p.rot[0], ROT, short)?, grid(p.rot[1], ROT, short)?];
    let has = |on: bool, bit: u8| if on { bit } else { 0 };
    let mask = has(vel != [0; 3], HAS_VEL) | has(rot != [0; 2], HAS_ROT) | has(p.drive.is_some(), HAS_DRIVE);
    w.u16(m.net);
    w.u16(before);
    w.u8(mask);
    pos.into_iter().for_each(|v| three(w, v));
    three(w, heading);
    w.u8(p.flags);
    if mask & HAS_VEL != 0 {
        vel.into_iter().for_each(|v| w.u16(v as i16 as u16));
    }
    if mask & HAS_ROT != 0 {
        rot.into_iter().for_each(|v| w.u16(v as i16 as u16));
    }
    if p.drive.is_some() {
        w.0.extend_from_slice(&Drive::encode(p.drive));
    }
    Some(())
}

/// The datagrams that say these, as few as can be. `at`: the shared clock now.
pub fn snapshot(at: u32, moved: &[Moved]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut odd = Vec::new();
    let new = || {
        let mut w = W::new(SMALL);
        w.u32(at);
        w.u8(0);
        w
    };
    let mut w = new();
    for m in moved {
        if w.0.len() + LONGEST > MOST_BYTES || w.0[HEAD - 1] == u8::MAX {
            out.push(std::mem::replace(&mut w, new()).0);
        }
        match put(&mut w, at, m) {
            Some(()) => w.0[HEAD - 1] += 1,
            None => odd.push(*m),
        }
    }
    if w.0[HEAD - 1] > 0 {
        out.push(w.0);
    }
    out.extend(odd.chunks(25).map(|some| Msg::Snapshot { tick: 0, moved: some.to_vec() }.encode()));
    out
}

fn read_small(body: &[u8]) -> Option<Vec<Moved>> {
    let mut r = R(body);
    let (at, n) = (r.u32()?, r.u8()?);
    let mut out = Vec::with_capacity(n as usize);
    for _ in 0..n {
        let (net, before, mask) = (r.u16()?, r.u16()?, r.u8()?);
        let mut pose = Pose { pos: [0.0; 3], ..Pose::default() };
        for v in &mut pose.pos {
            *v = read_three(&mut r)? as f32 / POS;
        }
        pose.heading = read_three(&mut r)? as f32 / HEADING;
        pose.flags = r.u8()?;
        if mask & HAS_VEL != 0 {
            for v in &mut pose.vel {
                *v = r.u16()? as i16 as f32 / VEL;
            }
        }
        if mask & HAS_ROT != 0 {
            for v in &mut pose.rot {
                *v = r.u16()? as i16 as f32 / ROT;
            }
        }
        if mask & HAS_DRIVE != 0 {
            pose.drive = Drive::decode([r.u8()?, r.u8()?, r.u8()?]);
        }
        out.push(Moved { net, t: at.wrapping_sub(before as u32), pose });
    }
    Some(out)
}

/// The poses a message carries, whichever way they are written; `None`: another message.
pub fn moves(b: &[u8]) -> Option<Vec<Moved>> {
    match b.get(2) {
        Some(&SMALL) => read_small(body_of(b, SMALL)?),
        Some(&SNAPSHOT) => match Msg::decode(b)? {
            Msg::Snapshot { moved, .. } => Some(moved),
            _ => None,
        },
        _ => None,
    }
}

// ---- several in one -----------------------------------------------------------------------------

/// What stays a datagram of its own: who asked may not be in a session.
pub fn alone(b: &[u8]) -> bool {
    b.get(2) == Some(&INFO_REPLY)
}

/// `b` behind what is in `to`; false: there is no room, `to` is to be sent first. A single one
/// goes as it is.
pub fn bundle(to: &mut Vec<u8>, b: &[u8]) -> bool {
    let head = |to: &mut Vec<u8>, len: usize| to.extend_from_slice(&(len as u16).to_le_bytes());
    if to.is_empty() {
        to.extend_from_slice(b);
        return true;
    }
    let first = to.get(2) != Some(&BUNDLE);
    let around = if first { 3 + 2 } else { 0 };
    if to.len() + around + 2 + b.len() > MOST_BYTES {
        return false;
    }
    if first {
        let one = std::mem::replace(to, W::new(BUNDLE).0);
        head(to, one.len());
        to.extend_from_slice(&one);
    }
    head(to, b.len());
    to.extend_from_slice(b);
    true
}

/// The messages of a datagram: itself, or those in it.
pub fn parts(b: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut in_it = body_of(b, BUNDLE);
    let mut itself = in_it.is_none().then_some(b);
    std::iter::from_fn(move || {
        let Some(rest) = &mut in_it else { return itself.take() };
        let mut r = R(rest);
        let len = r.u16()?;
        let one = r.take(len as usize)?;
        *rest = r.0;
        Some(one)
    })
}

// ---- the map ------------------------------------------------------------------------------------

const PLACE: usize = 8;

/// Where each of these is, in as many datagrams as it takes.
pub fn places(all: &[(u16, [f32; 3])]) -> Vec<Vec<u8>> {
    let some = |some: &[(u16, [f32; 3])]| {
        let mut w = W::new(PLACES);
        for (net, pos) in some {
            w.u16(*net);
            pos.iter().for_each(|v| w.u16(v.round() as i16 as u16));
        }
        w.0
    };
    all.chunks((MOST_BYTES - 3) / PLACE).map(some).collect()
}

pub fn read_places(b: &[u8]) -> Option<Vec<(u16, [f32; 3])>> {
    let mut r = R(body_of(b, PLACES)?);
    let mut out = Vec::with_capacity(r.0.len() / PLACE);
    while !r.0.is_empty() {
        let net = r.u16()?;
        let mut one = || Some(r.u16()? as i16 as f32);
        out.push((net, [one()?, one()?, one()?]));
    }
    Some(out)
}

/// KIND_NAMES: who is in the world, all of them or what changed; no name: no longer there.
#[derive(Debug, Clone, PartialEq)]
pub struct Names {
    pub all: bool,
    pub names: Vec<(u16, String)>,
}

impl Names {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = W(vec![self.all as u8]);
        w.u16(self.names.len() as u16);
        for (net, name) in &self.names {
            w.u16(*net);
            w.str(name);
        }
        w.0
    }

    pub fn decode(b: &[u8]) -> Option<Names> {
        let mut r = R(b);
        let (all, n) = (r.u8()? != 0, r.u16()?);
        let names = (0..n).map(|_| Some((r.u16()?, r.str()?))).collect::<Option<_>>()?;
        Some(Names { all, names })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Rng;

    fn some(n: u16, rng: &mut Rng) -> Vec<Moved> {
        let mut any = |most: f64| ((rng.f() * 2.0 - 1.0) * most) as f32;
        (0..n)
            .map(|net| Moved {
                net: net + 1,
                t: 5_000 - net as u32 * 7,
                pose: Pose {
                    pos: [any(9_000.0), any(9_000.0), any(500.0)],
                    heading: any(6.3),
                    vel: if net % 3 == 0 { [0.0; 3] } else { [any(120.0), any(120.0), any(30.0)] },
                    flags: net as u8,
                    rot: if net % 2 == 0 { [0.0; 2] } else { [any(180.0), any(180.0)] },
                    drive: (net % 4 == 1).then(|| Drive { steer: -7, gas: 90, brake: 3, hand: true }),
                },
            })
            .collect()
    }

    fn off(a: &[f32], b: &[f32]) -> f32 {
        a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
    }

    #[test]
    fn a_pose_comes_back_closer_than_anyone_sees_in_half_the_bytes() {
        let all = some(120, &mut Rng::new(5));
        let sent = snapshot(5_000, &all);
        assert!(sent.iter().all(|b| b.len() <= MOST_BYTES));
        let long: usize = all.chunks(25).map(|c| Msg::Snapshot { tick: 0, moved: c.to_vec() }.encode().len()).sum();
        let short: usize = sent.iter().map(Vec::len).sum();
        assert!(short * 100 < long * 60, "{short} of {long}");
        let back: Vec<Moved> = sent.iter().flat_map(|b| moves(b).unwrap()).collect();
        assert_eq!(back.len(), all.len());
        for (a, b) in all.iter().zip(&back) {
            assert_eq!((a.net, a.t, a.pose.flags, a.pose.drive), (b.net, b.t, b.pose.flags, b.pose.drive));
            assert!(off(&a.pose.pos, &b.pose.pos) < 0.0021 && off(&[a.pose.heading], &[b.pose.heading]) < 0.0001);
            assert!(off(&a.pose.vel, &b.pose.vel) < 0.005 && off(&a.pose.rot, &b.pose.rot) < 0.0051);
        }
        assert_eq!(snapshot(5_000, &[]), Vec::<Vec<u8>>::new());
    }

    #[test]
    fn what_does_not_fit_goes_the_long_way() {
        let mut all = some(4, &mut Rng::new(9));
        all[0].pose.pos[0] = 40_000.0;
        all[1].pose.vel[2] = -900.0;
        all[2].t = 5_000u32.wrapping_sub(70_000);
        let back: Vec<Moved> = snapshot(5_000, &all).iter().flat_map(|b| moves(b).unwrap()).collect();
        assert_eq!(back.len(), 4);
        for m in &all[..3] {
            assert!(back.contains(m), "exactly");
        }
        // A clock that has just gone round, and a pose a little ahead of it.
        let turned = Moved { t: u32::MAX - 5, ..all[3] };
        assert_eq!(moves(&snapshot(10, &[turned])[0]).unwrap()[0].t, u32::MAX - 5);
        assert_eq!(moves(&snapshot(10, &[Moved { t: 12, ..all[3] }])[0]).unwrap()[0].t, 12);
    }

    #[test]
    fn many_in_one_come_out_as_they_went_in() {
        let all: Vec<Vec<u8>> = (0..9).map(|n| Msg::Snapshot { tick: n, moved: vec![] }.encode()).chain([vec![7; 600], vec![8; 590]]).collect();
        let (mut sent, mut now) = (Vec::new(), Vec::new());
        for b in &all {
            if !bundle(&mut now, b) {
                sent.push(std::mem::take(&mut now));
                assert!(bundle(&mut now, b));
            }
        }
        sent.push(now);
        assert_eq!(sent.len(), 2);
        assert!(sent.iter().all(|b| b.len() <= MOST_BYTES));
        assert_eq!(sent.iter().flat_map(|b| parts(b)).collect::<Vec<_>>(), all);
        assert_eq!(sent[1], all[10], "one alone is as it was");
        assert_eq!(parts(&sent[0][..sent[0].len() - 1]).count(), 9, "cut short: what is whole");
        assert_eq!(Msg::decode(&sent[0]), None, "an older game hears nothing in it");
    }

    #[test]
    fn everyone_has_a_place_and_a_name() {
        let all: Vec<_> = (0..512u16).map(|i| (i, [i as f32 * 10.0, -9_000.0, 12.0])).collect();
        let sent = places(&all);
        assert!(sent.len() == 4 && sent.iter().all(|b| b.len() <= MOST_BYTES));
        assert_eq!(sent.iter().flat_map(|b| read_places(b).unwrap()).collect::<Vec<_>>(), all);
        assert_eq!(read_places(&sent[0][..20]), None);
        let n = Names { all: true, names: vec![(3, "Zoë".into()), (9, String::new())] };
        assert_eq!(Names::decode(&n.encode()), Some(n.clone()));
        assert_eq!(Names::decode(&n.encode()[..6]), None);
    }

    #[test]
    fn anything_at_all_is_read_without_harm() {
        let mut rng = Rng::new(21);
        let whole = snapshot(5_000, &some(20, &mut rng)).remove(0);
        for i in 0..40_000u32 {
            let mut b = whole.clone();
            b[2] = [SMALL, BUNDLE, PLACES, SNAPSHOT][i as usize % 4];
            for _ in 0..1 + rng.next_u64() % 6 {
                let at = 3 + rng.next_u64() as usize % (b.len() - 3);
                b[at] = rng.next_u64() as u8;
            }
            b.truncate(3 + rng.next_u64() as usize % b.len());
            for part in parts(&b) {
                let _ = (moves(part), read_places(part), Names::decode(part), Msg::decode(part));
            }
        }
    }
}
