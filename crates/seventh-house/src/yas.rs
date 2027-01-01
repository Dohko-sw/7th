//! The fence, Yasmani: where he stands is the server's to say, and so is what he sells and buys.
//! He stands in one place; people of his deal for him wherever an administrator puts them
//! (`online/server/src/yas.rs`). See `docs/online-loot.md`.

use serde::{Deserialize, Serialize};

use crate::loot::{Bag, Kit, Loot, Sold, Tool, ROB};
use crate::talk::TIERS;

/// His place, x, y, z of the ground and the heading in radians: said by the server to each game.
pub const PLACE: u32 = ROB + 0x80_0000;
/// Where his people are, a list of the same.
pub const PEOPLE: u32 = PLACE + 1;
pub const MOST_PEOPLE: usize = 32;
/// Two of them do not stand nearer to each other, nor to him.
pub const APART_M: f32 = 8.0;
/// The one to be sent away is this near.
pub const AWAY_M: f32 = 15.0;
/// Until an administrator puts him elsewhere: beside a pawnbroker's. Nothing we have says where the
/// story keeps him.
pub const FIRST: [f32; 4] = [1773.0, 1022.0, 4.8, 1.57];
/// He deals with who is this near.
pub const NEAR_M: f32 = 6.0;
/// Where one stands, in front of him.
pub const FRONT_M: f32 = 1.5;

/// [`Seen`].
pub const SEE: &str = "yas.see";
/// [`Buy`]; answers [`Seen`].
pub const BUY: &str = "yas.buy";
/// [`Sell`]; answers [`Gave`].
pub const SELL: &str = "yas.sell";
/// An administrator's: he stands where they stand, and looks where they look.
pub const PUT: &str = "admin.yas";
/// The same for one more of his people.
pub const HELP: &str = "admin.yas.help";
/// An administrator's: the nearest of his people goes.
pub const UNHELP: &str = "admin.yas.unhelp";
/// In front of a refusal that is to be shown as it is.
pub const WHY: &str = "yas: ";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ware {
    Bag(Bag),
    Tool(Tool),
}

/// As the player's account and group are.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Seen {
    /// On the player's own account.
    pub money: i64,
    pub level: u16,
    /// What he pays, in hundredths of the price.
    pub pays: i64,
    pub crew: Option<Crew>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Crew {
    /// As [`TIERS`], from 1.
    pub tier: u8,
    /// On its account, for who may spend from it.
    pub bank: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Buy {
    pub what: Ware,
    /// By card; else in cash. What a group buys is paid from its account.
    pub card: bool,
}

/// All there is of one kind; `None`: of everything.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Sell {
    pub what: Option<Loot>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Gave {
    pub paid: i64,
}

impl Ware {
    pub fn all() -> impl Iterator<Item = Ware> {
        Bag::ALL.into_iter().map(Ware::Bag).chain(Tool::SERVES.into_iter().map(Ware::Tool))
    }

    pub const fn sold(self) -> Sold {
        match self {
            Ware::Bag(b) => b.sold(),
            Ware::Tool(t) => t.sold(),
        }
    }

    /// What it is good for, in one line.
    pub const fn about(self) -> &'static str {
        match self {
            Ware::Bag(Bag::Small) => "15 kg de butin sur le dos",
            Ware::Bag(Bag::Sport) => "30 kg de butin sur le dos",
            Ware::Bag(Bag::Large) => "50 kg de butin sur le dos",
            Ware::Tool(Tool::Crowbar) => "Force le coffre d'un véhicule garé · 25 fois",
            Ware::Tool(Tool::SnapGun) => "Ouvre les portes fermées des banques et des bijouteries · 12 fois",
            Ware::Tool(Tool::KeyCloner) => "Déverrouille un véhicule garé à distance, et il le reste · 10 fois",
            Ware::Tool(Tool::Drill) => "Perce le coffre-fort des grandes banques · 3 fois",
        }
    }

    /// Why he does not sell it to them; the money is another matter.
    pub fn refused(self, kit: &Kit, level: u16, crew: Option<&Crew>) -> Option<String> {
        let s = self.sold();
        if let Ware::Bag(bag) = self {
            match kit.bag {
                Some(has) if has == bag => return Some("Tu l'as déjà".into()),
                Some(has) if has > bag => return Some("Ton sac est plus grand".into()),
                _ => {}
            }
        }
        if level < s.level {
            return Some(format!("Niveau {} requis", s.level));
        }
        if s.tier == 0 {
            return None;
        }
        let Some(crew) = crew.filter(|c| c.tier >= s.tier) else {
            return Some(format!("Réservé aux groupes {}", tier_name(s.tier)));
        };
        crew.bank.is_none().then(|| "Ton rôle ne permet pas de dépenser l'argent du groupe".into())
    }
}

fn tier_name(tier: u8) -> &'static str {
    TIERS[usize::from(tier.max(1) - 1).min(TIERS.len() - 1)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_says_why_he_does_not_sell() {
        let why = |w: Ware, kit: &Kit, level, crew: Option<&Crew>| w.refused(kit, level, crew).unwrap_or_default();
        let none = Kit::default();
        assert_eq!(why(Ware::Bag(Bag::Small), &none, 0, None), "");
        assert_eq!(why(Ware::Tool(Tool::SnapGun), &none, 24, None), "Niveau 25 requis");
        assert_eq!(why(Ware::Tool(Tool::SnapGun), &none, 25, None), "");
        let sport = Kit { bag: Some(Bag::Sport), ..Kit::default() };
        assert_eq!(why(Ware::Bag(Bag::Small), &sport, 9, None), "Ton sac est plus grand");
        assert_eq!(why(Ware::Bag(Bag::Sport), &sport, 9, None), "Tu l'as déjà");
        // Never to someone alone, whatever their level.
        let drill = Ware::Tool(Tool::Drill);
        let only = format!("Réservé aux groupes {}", tier_name(3));
        assert_eq!(why(drill, &none, 999, None), only);
        assert_eq!(why(drill, &none, 999, Some(&Crew { tier: 2, bank: Some(1) })), only);
        assert!(why(drill, &none, 0, Some(&Crew { tier: 3, bank: None })).contains("rôle"));
        assert_eq!(why(drill, &none, 0, Some(&Crew { tier: 3, bank: Some(0) })), "");
    }

    #[test]
    fn what_is_said_of_a_ware_is_so() {
        for w in Ware::all() {
            let kg = if let Ware::Bag(b) = w { format!("{} kg", b.room() / crate::loot::KG) } else { String::new() };
            let uses = if let Ware::Tool(t) = w { format!("{} fois", t.uses()) } else { String::new() };
            assert!(w.about().starts_with(&kg) && w.about().ends_with(&uses), "{w:?}");
        }
        assert_eq!(serde_json::to_string(&Buy { what: Ware::Tool(Tool::Drill), card: false }).unwrap(), r#"{"what":{"tool":"drill"},"card":false}"#);
    }
}
