//! The phone. Its page asks for something by a route's name with a JSON body, and the server
//! answers with JSON; this crate only carries them, so an application more is not a new protocol.
//!
//! Money sent from one character to another changes what the server keeps at once, and what each
//! of the two games holds a moment later: the server lists what a game still has to give or take
//! ([`Dues`]), the game does it and says up to which one with the character's money
//! ([`crate::roster::Ask::Money`]).

use crate::blob::{put_str, take_str};
use crate::roster::{take, take_i64};

/// The longest body of a call, in bytes.
pub const MOST_CALL: usize = 14_000;

/// What the administrators' panel asks goes by the phone's lane, under routes that start with
/// `admin.`, and has numbers from here on; one the server says by itself has this very number:
/// `{"heal":true}` or `{"freeze":true}`, for the game of the player it is said to.
pub const ADMIN: u32 = 0x5000_0000;

/// KIND_PHONE, from the game.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Call {
    /// The page's, from 1.
    pub number: u32,
    pub route: String,
    pub body: String,
}

/// KIND_PHONE_SAYS, from the server.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Says {
    /// The call it answers; 0: something that happened.
    pub number: u32,
    /// Else `body` is why not, not JSON.
    pub ok: bool,
    pub body: String,
}

/// KIND_DUES: everything the game still has to give (or take, below 0), oldest first. A number is
/// never used twice, and a later one is larger.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Dues(pub Vec<(i64, i64)>);

fn text(b: &[u8]) -> Option<String> {
    String::from_utf8(b.to_vec()).ok()
}

fn number(b: &mut &[u8]) -> Option<u32> {
    Some(u32::from_le_bytes(take(b, 4)?.try_into().ok()?))
}

impl Call {
    pub fn encode(&self) -> Vec<u8> {
        let mut v = self.number.to_le_bytes().to_vec();
        put_str(&mut v, &self.route);
        v.extend_from_slice(self.body.as_bytes());
        v
    }

    pub fn decode(mut b: &[u8]) -> Option<Call> {
        let number = number(&mut b).filter(|&n| n != 0)?;
        let route = take_str(&mut b)?.to_string();
        Some(Call { number, route, body: text(b)? })
    }
}

impl Says {
    pub fn encode(&self) -> Vec<u8> {
        let mut v = self.number.to_le_bytes().to_vec();
        v.push(self.ok as u8);
        v.extend_from_slice(self.body.as_bytes());
        v
    }

    pub fn decode(mut b: &[u8]) -> Option<Says> {
        let number = number(&mut b)?;
        let ok = take(&mut b, 1)?[0] != 0;
        Some(Says { number, ok, body: text(b)? })
    }
}

impl Dues {
    pub fn encode(&self) -> Vec<u8> {
        self.0.iter().flat_map(|(id, by)| [id.to_le_bytes(), by.to_le_bytes()].concat()).collect()
    }

    pub fn decode(mut b: &[u8]) -> Option<Dues> {
        let mut all = Vec::new();
        while !b.is_empty() {
            all.push((take_i64(&mut b)?, take_i64(&mut b)?));
        }
        Some(Dues(all))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_phone_says_comes_back() {
        let c = Call { number: 7, route: "send".into(), body: r#"{"text":"Salut é"}"#.into() };
        assert_eq!(Call::decode(&c.encode()), Some(c.clone()));
        assert_eq!(Call::decode(&Call { number: 0, ..c }.encode()), None);
        assert_eq!(Call::decode(&[1, 0, 0, 0, 9]), None);
        for s in [Says { number: 7, ok: true, body: "{}".into() }, Says { number: 0, ok: false, body: "é".into() }] {
            assert_eq!(Says::decode(&s.encode()), Some(s));
        }
        assert_eq!(Says::decode(&[0, 0, 0, 0, 1, 0xFF]), None, "not text");
        for d in [Dues::default(), Dues(vec![(4, -500), (i64::MAX, 20)])] {
            assert_eq!(Dues::decode(&d.encode()), Some(d));
        }
        assert_eq!(Dues::decode(&[0; 12]), None);
    }
}
