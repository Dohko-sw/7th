//! KIND_STARTS: where a character may begin, and which of the account's never played. Sent before
//! each ROSTER; a character is asked once ([`crate::roster::Ask::PlayAt`]), then comes back where it
//! was left. A game that does not know the blob asks to play as before and begins where the server
//! puts everyone.

use crate::blob::{put_str, take_str};
use crate::roster::{take, take_i64};

/// Named and described by the server, so that a place can change without a new game.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Start {
    pub name: String,
    pub about: String,
    /// x, y, z, heading.
    pub pos: [f32; 4],
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Starts {
    /// The characters that never entered the world.
    pub fresh: Vec<i64>,
    pub places: Vec<Start>,
}

impl Starts {
    pub fn encode(&self) -> Vec<u8> {
        let mut v = vec![self.fresh.len().min(255) as u8];
        for id in self.fresh.iter().take(255) {
            v.extend_from_slice(&id.to_le_bytes());
        }
        for p in &self.places {
            put_str(&mut v, &p.name);
            put_str(&mut v, &p.about);
            v.extend(p.pos.iter().flat_map(|c| c.to_le_bytes()));
        }
        v
    }

    pub fn decode(mut b: &[u8]) -> Option<Starts> {
        let n = take(&mut b, 1)?[0];
        let fresh = (0..n).map(|_| take_i64(&mut b)).collect::<Option<_>>()?;
        let mut places = Vec::new();
        while !b.is_empty() {
            let (name, about) = (take_str(&mut b)?.into(), take_str(&mut b)?.into());
            let mut pos = [0.0; 4];
            for c in &mut pos {
                *c = f32::from_le_bytes(take(&mut b, 4)?.try_into().ok()?);
            }
            if pos.iter().any(|c| !c.is_finite()) {
                return None;
            }
            places.push(Start { name, about, pos });
        }
        Some(Starts { fresh, places })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_places_come_back_and_a_cut_message_does_not() {
        let place = |name: &str, x| Start { name: name.into(), about: "Près de l'eau".into(), pos: [x, -2.0, 3.5, 0.25] };
        let s = Starts { fresh: vec![4, i64::MAX], places: vec![place("La plage", 1.0), place("Le centre", -9.0)] };
        let b = s.encode();
        assert_eq!(Starts::decode(&b), Some(s.clone()));
        assert_eq!(Starts::decode(&Starts::default().encode()), Some(Starts::default()));
        let whole = Starts { places: vec![s.places[0].clone()], ..s.clone() }.encode().len();
        let none = Starts { places: vec![], ..s }.encode().len();
        for cut in 0..b.len() {
            assert_eq!(Starts::decode(&b[..cut]).is_some(), cut == whole || cut == none, "{cut}");
        }
        let nowhere = Starts { fresh: vec![], places: vec![place("x", f32::NAN)] };
        assert_eq!(Starts::decode(&nowhere.encode()), None);
    }
}
