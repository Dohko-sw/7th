//! Groups: people who play together, kept by the server until the last one leaves. The server
//! sends a player everything about theirs in one message (GROUP) whenever any of it changes; what
//! the player does about it goes as [`crate::roster::GroupAsk`].

use crate::blob::{put_str, take_str};
use crate::roster::{take, take_i64};

/// The most members a group has, and invitations it may have open.
pub const MOST_MEMBERS: usize = 16;
pub const MOST_INVITED: usize = 32;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Member {
    /// The character's.
    pub id: i64,
    pub name: String,
    pub level: u16,
    /// Its net id; 0: not in the world.
    pub net: u16,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Group {
    pub id: i64,
    pub name: String,
    /// The chief's character.
    pub chief: i64,
    /// The longest there first.
    pub members: Vec<Member>,
    /// Who was invited and has not answered.
    pub invited: Vec<String>,
}

/// To the player, from someone.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Invite {
    pub group: i64,
    pub name: String,
    pub from: String,
}

/// KIND_GROUP.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Party {
    pub group: Option<Group>,
    pub invites: Vec<Invite>,
}

fn put_id(v: &mut Vec<u8>, id: i64) {
    v.extend_from_slice(&id.to_le_bytes());
}

fn take_u16(b: &mut &[u8]) -> Option<u16> {
    Some(u16::from_le_bytes(take(b, 2)?.try_into().ok()?))
}

impl Party {
    pub fn encode(&self) -> Vec<u8> {
        let mut v = vec![self.group.is_some() as u8];
        if let Some(g) = &self.group {
            put_id(&mut v, g.id);
            put_str(&mut v, &g.name);
            put_id(&mut v, g.chief);
            v.push(g.members.len() as u8);
            for m in &g.members {
                put_id(&mut v, m.id);
                put_str(&mut v, &m.name);
                v.extend_from_slice(&m.level.to_le_bytes());
                v.extend_from_slice(&m.net.to_le_bytes());
            }
            v.push(g.invited.len() as u8);
            for name in &g.invited {
                put_str(&mut v, name);
            }
        }
        for i in &self.invites {
            put_id(&mut v, i.group);
            put_str(&mut v, &i.name);
            put_str(&mut v, &i.from);
        }
        v
    }

    pub fn decode(mut b: &[u8]) -> Option<Party> {
        let mut party = Party::default();
        if take(&mut b, 1)?[0] != 0 {
            let mut g = Group { id: take_i64(&mut b)?, name: take_str(&mut b)?.into(), chief: take_i64(&mut b)?, ..Group::default() };
            for _ in 0..take(&mut b, 1)?[0] {
                g.members.push(Member {
                    id: take_i64(&mut b)?,
                    name: take_str(&mut b)?.into(),
                    level: take_u16(&mut b)?,
                    net: take_u16(&mut b)?,
                });
            }
            for _ in 0..take(&mut b, 1)?[0] {
                g.invited.push(take_str(&mut b)?.into());
            }
            party.group = Some(g);
        }
        while !b.is_empty() {
            party.invites.push(Invite { group: take_i64(&mut b)?, name: take_str(&mut b)?.into(), from: take_str(&mut b)?.into() });
        }
        Some(party)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_party_comes_back_whole_and_a_cut_group_does_not() {
        let member = |id, name: &str, net| Member { id, name: name.into(), level: 41, net };
        let group = Group {
            id: 3,
            name: "Les Rôdeurs".into(),
            chief: 8,
            members: vec![member(8, "Ana", 2), member(9, "Zoë", 0)],
            invited: vec!["Marcus".into()],
        };
        let alone = Party { group: Some(group), invites: vec![] };
        let b = alone.encode();
        assert_eq!(Party::decode(&b), Some(alone.clone()));
        for cut in 0..b.len() {
            assert_eq!(Party::decode(&b[..cut]), None);
        }
        let invite = Invite { group: 4, name: "Nord".into(), from: "Paul".into() };
        for p in [Party::default(), Party { group: None, invites: vec![invite.clone()] }, Party { invites: vec![invite.clone(), invite], ..alone }] {
            assert_eq!(Party::decode(&p.encode()), Some(p));
        }
    }
}
