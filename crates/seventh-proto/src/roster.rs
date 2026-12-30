//! An account's characters, made and chosen in the game: the blobs the character menu talks to
//! the server with. The server sends the ROSTER to whoever is let in and after every change;
//! the game asks with CHARACTER, and each question gets one ANSWER.

use crate::blob::{put_str, take_str};
use crate::look::Look;

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub id: i64,
    pub name: String,
    pub look: Look,
    /// In hand and in the bank together, in dollars.
    pub money: i64,
    /// Experience: see [`crate::level`].
    pub xp: u64,
    pub manner: Manner,
}

/// How a character walks and what is on its face: the game's own numbers, 0 for its usual one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Manner {
    pub walk: u32,
    pub mood: u32,
}

impl Manner {
    pub fn encode(&self) -> [u8; 8] {
        ((self.mood as u64) << 32 | self.walk as u64).to_le_bytes()
    }

    pub fn decode(b: &[u8]) -> Option<Manner> {
        let v = u64::from_le_bytes(b.try_into().ok()?);
        Some(Manner { walk: v as u32, mood: (v >> 32) as u32 })
    }
}

/// The most a character has, as the game caps it.
pub const MOST_MONEY: i64 = 999_999_999;

/// KIND_ROSTER.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Roster {
    /// How many characters an account may have.
    pub max: u8,
    /// The character played last; 0: none.
    pub last: i64,
    pub characters: Vec<Entry>,
}

/// KIND_CHARACTER.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    Create { name: String, look: Look },
    /// Another look for a character there is.
    Change { id: i64, look: Look },
    Delete { id: i64 },
    /// Into the world as this one; the server then says where (SPAWN).
    Play { id: i64 },
    /// The same for one that never played, and at which of the places it begins ([`crate::starts`]).
    PlayAt { id: i64, at: u8 },
    /// Back out of the world, to the menu.
    Leave,
    /// What the character being played has now; in it are the [`crate::phone::Dues`] up to `due`.
    Money { id: i64, money: i64, due: i64 },
    /// How the character being played goes about from now on.
    Manner { id: i64, manner: Manner },
    /// What the character being played does about groups ([`crate::group`]).
    Group(GroupAsk),
}

/// About the group of the character being played.
#[derive(Debug, Clone, PartialEq)]
pub enum GroupAsk {
    Create { name: String },
    /// The chief's: another name.
    Rename { name: String },
    /// Someone, by the name of their character, in the world or not.
    Invite { name: String },
    /// Yes or no to an invitation into this group.
    Reply { group: i64, yes: bool },
    Leave,
    /// The chief's: this member out, or the chief from now on.
    Exclude { id: i64 },
    Promote { id: i64 },
}

/// KIND_ANSWER.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    /// The question's number.
    pub ask: u32,
    /// Which character it was about (the new one's id after Create), or why not.
    pub result: Result<i64, String>,
}

const CREATE: u8 = 1;
const CHANGE: u8 = 2;
const DELETE: u8 = 3;
const PLAY: u8 = 4;
const LEAVE: u8 = 5;
const MONEY: u8 = 6;
const MANNER: u8 = 7;
const GROUP_CREATE: u8 = 8;
const GROUP_RENAME: u8 = 9;
const GROUP_INVITE: u8 = 10;
const GROUP_REPLY: u8 = 11;
const GROUP_LEAVE: u8 = 12;
const GROUP_EXCLUDE: u8 = 13;
const GROUP_PROMOTE: u8 = 14;
const PLAY_AT: u8 = 15;

fn put_look(v: &mut Vec<u8>, look: &Look) {
    let b = look.encode();
    v.push(b.len() as u8);
    v.extend_from_slice(&b);
}

pub(crate) fn take<'a>(b: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
    let (head, rest) = b.split_at_checked(n)?;
    *b = rest;
    Some(head)
}

fn take_look(b: &mut &[u8]) -> Option<Look> {
    let n = take(b, 1)?[0] as usize;
    Look::decode(take(b, n)?)
}

pub(crate) fn take_i64(b: &mut &[u8]) -> Option<i64> {
    Some(i64::from_le_bytes(take(b, 8)?.try_into().ok()?))
}

pub(crate) fn take_u32(b: &mut &[u8]) -> Option<u32> {
    Some(u32::from_le_bytes(take(b, 4)?.try_into().ok()?))
}

impl Roster {
    pub fn encode(&self) -> Vec<u8> {
        let mut v = vec![self.max];
        v.extend_from_slice(&self.last.to_le_bytes());
        for c in &self.characters {
            v.extend_from_slice(&c.id.to_le_bytes());
            put_str(&mut v, &c.name);
            put_look(&mut v, &c.look);
            v.extend_from_slice(&c.money.to_le_bytes());
            v.extend_from_slice(&c.xp.to_le_bytes());
            v.extend_from_slice(&c.manner.encode());
        }
        v
    }

    pub fn decode(mut b: &[u8]) -> Option<Roster> {
        let max = take(&mut b, 1)?[0];
        let last = take_i64(&mut b)?;
        let mut characters = Vec::new();
        while !b.is_empty() {
            characters.push(Entry {
                id: take_i64(&mut b)?,
                name: take_str(&mut b)?.into(),
                look: take_look(&mut b)?,
                money: take_i64(&mut b)?,
                xp: u64::from_le_bytes(take(&mut b, 8)?.try_into().ok()?),
                manner: Manner::decode(take(&mut b, 8)?)?,
            });
        }
        Some(Roster { max, last, characters })
    }
}

impl Ask {
    pub fn encode(&self, number: u32) -> Vec<u8> {
        let mut v = number.to_le_bytes().to_vec();
        let with_id = |v: &mut Vec<u8>, op: u8, id: i64| {
            v.push(op);
            v.extend_from_slice(&id.to_le_bytes());
        };
        match self {
            Ask::Create { name, look } => {
                v.push(CREATE);
                put_str(&mut v, name);
                put_look(&mut v, look);
            }
            Ask::Change { id, look } => {
                with_id(&mut v, CHANGE, *id);
                put_look(&mut v, look);
            }
            Ask::Delete { id } => with_id(&mut v, DELETE, *id),
            Ask::Play { id } => with_id(&mut v, PLAY, *id),
            Ask::PlayAt { id, at } => {
                with_id(&mut v, PLAY_AT, *id);
                v.push(*at);
            }
            Ask::Leave => v.push(LEAVE),
            Ask::Money { id, money, due } => {
                with_id(&mut v, MONEY, *id);
                v.extend_from_slice(&money.to_le_bytes());
                v.extend_from_slice(&due.to_le_bytes());
            }
            Ask::Manner { id, manner } => {
                with_id(&mut v, MANNER, *id);
                v.extend_from_slice(&manner.encode());
            }
            Ask::Group(g) => {
                let (op, name) = match g {
                    GroupAsk::Create { name } => (GROUP_CREATE, name),
                    GroupAsk::Rename { name } => (GROUP_RENAME, name),
                    GroupAsk::Invite { name } => (GROUP_INVITE, name),
                    GroupAsk::Reply { group, yes } => {
                        with_id(&mut v, GROUP_REPLY, *group);
                        v.push(*yes as u8);
                        return v;
                    }
                    GroupAsk::Leave => {
                        v.push(GROUP_LEAVE);
                        return v;
                    }
                    GroupAsk::Exclude { id } => {
                        with_id(&mut v, GROUP_EXCLUDE, *id);
                        return v;
                    }
                    GroupAsk::Promote { id } => {
                        with_id(&mut v, GROUP_PROMOTE, *id);
                        return v;
                    }
                };
                v.push(op);
                put_str(&mut v, name);
            }
        }
        v
    }

    pub fn decode(mut b: &[u8]) -> Option<(u32, Ask)> {
        let number = take_u32(&mut b)?;
        let ask = match take(&mut b, 1)?[0] {
            CREATE => Ask::Create { name: take_str(&mut b)?.into(), look: take_look(&mut b)? },
            CHANGE => Ask::Change { id: take_i64(&mut b)?, look: take_look(&mut b)? },
            DELETE => Ask::Delete { id: take_i64(&mut b)? },
            PLAY => Ask::Play { id: take_i64(&mut b)? },
            PLAY_AT => Ask::PlayAt { id: take_i64(&mut b)?, at: take(&mut b, 1)?[0] },
            LEAVE => Ask::Leave,
            MONEY => Ask::Money { id: take_i64(&mut b)?, money: take_i64(&mut b)?, due: take_i64(&mut b)? },
            MANNER => Ask::Manner { id: take_i64(&mut b)?, manner: Manner::decode(take(&mut b, 8)?)? },
            GROUP_CREATE => Ask::Group(GroupAsk::Create { name: take_str(&mut b)?.into() }),
            GROUP_RENAME => Ask::Group(GroupAsk::Rename { name: take_str(&mut b)?.into() }),
            GROUP_INVITE => Ask::Group(GroupAsk::Invite { name: take_str(&mut b)?.into() }),
            GROUP_REPLY => Ask::Group(GroupAsk::Reply { group: take_i64(&mut b)?, yes: take(&mut b, 1)?[0] != 0 }),
            GROUP_LEAVE => Ask::Group(GroupAsk::Leave),
            GROUP_EXCLUDE => Ask::Group(GroupAsk::Exclude { id: take_i64(&mut b)? }),
            GROUP_PROMOTE => Ask::Group(GroupAsk::Promote { id: take_i64(&mut b)? }),
            _ => return None,
        };
        b.is_empty().then_some((number, ask))
    }
}

impl Answer {
    pub fn encode(&self) -> Vec<u8> {
        let mut v = self.ask.to_le_bytes().to_vec();
        match &self.result {
            Ok(id) => {
                v.push(1);
                v.extend_from_slice(&id.to_le_bytes());
            }
            Err(why) => {
                v.push(0);
                put_str(&mut v, why);
            }
        }
        v
    }

    pub fn decode(mut b: &[u8]) -> Option<Answer> {
        let ask = take_u32(&mut b)?;
        let result = match take(&mut b, 1)?[0] {
            1 => Ok(take_i64(&mut b)?),
            0 => Err(take_str(&mut b)?.to_string()),
            _ => return None,
        };
        b.is_empty().then_some(Answer { ask, result })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wardrobe::{JASON, LUCIA};

    #[test]
    fn every_message_comes_back_and_a_cut_one_does_not() {
        let entry = |id, name: &str, model| Entry { id, name: name.into(), look: Look::plain(model), money: id * 100, xp: 7, manner: Manner { walk: 3, mood: u32::MAX } };
        let r = Roster { max: 5, last: 9, characters: vec![entry(4, "Ana", LUCIA), entry(9, "Zoë", JASON)] };
        assert_eq!(Roster::decode(&r.encode()), Some(r.clone()));
        assert_eq!(Roster::decode(&Roster::default().encode()), Some(Roster::default()));
        assert_eq!(Roster::decode(&r.encode()[..20]), None);
        let look = Look::plain(LUCIA);
        for (n, ask) in [
            Ask::Create { name: "Ana".into(), look },
            Ask::Change { id: 3, look },
            Ask::Delete { id: -1 },
            Ask::Play { id: i64::MAX },
            Ask::PlayAt { id: 8, at: 6 },
            Ask::Leave,
            Ask::Money { id: 3, money: MOST_MONEY, due: 12 },
            Ask::Manner { id: 3, manner: Manner { walk: 0xE4DF_46D5, mood: 1 } },
            Ask::Group(GroupAsk::Create { name: "Les Rôdeurs".into() }),
            Ask::Group(GroupAsk::Rename { name: "B".into() }),
            Ask::Group(GroupAsk::Invite { name: "Zoë".into() }),
            Ask::Group(GroupAsk::Reply { group: 9, yes: true }),
            Ask::Group(GroupAsk::Leave),
            Ask::Group(GroupAsk::Exclude { id: 8 }),
            Ask::Group(GroupAsk::Promote { id: 8 }),
        ]
        .into_iter()
        .enumerate()
        {
            let b = ask.encode(n as u32);
            assert_eq!(Ask::decode(&b), Some((n as u32, ask)));
            for cut in 0..b.len() {
                assert_eq!(Ask::decode(&b[..cut]), None);
            }
        }
        for a in [Answer { ask: 7, result: Ok(12) }, Answer { ask: 8, result: Err("name taken".into()) }] {
            assert_eq!(Answer::decode(&a.encode()), Some(a));
        }
    }
}
