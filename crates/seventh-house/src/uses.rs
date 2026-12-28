//! What a room is for, and finishes that go together.

use serde::{Deserialize, Serialize};

use crate::plan::Plan;

/// What a room is for. One this program does not know, from a later one, is read as nothing said.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Use {
    Living,
    Kitchen,
    Dining,
    Bedroom,
    Bathroom,
    Toilet,
    Office,
    Hall,
    Corridor,
    Dressing,
    Laundry,
    Storage,
    Garage,
    Games,
    Gym,
    Bar,
    #[default]
    #[serde(other)]
    Other,
}

impl Use {
    pub fn is_other(&self) -> bool {
        *self == Use::Other
    }
}

pub struct About {
    pub is: Use,
    pub name: &'static str,
    /// Which of [`LOOKS`] a new one starts with.
    pub look: usize,
}

const fn a(is: Use, name: &'static str, look: usize) -> About {
    About { is, name, look }
}

pub static USES: [About; 17] = [
    a(Use::Living, "Salon", 0),
    a(Use::Kitchen, "Cuisine", 4),
    a(Use::Dining, "Salle à manger", 1),
    a(Use::Bedroom, "Chambre", 5),
    a(Use::Bathroom, "Salle de bain", 6),
    a(Use::Toilet, "Toilettes", 6),
    a(Use::Office, "Bureau", 3),
    a(Use::Hall, "Entrée", 9),
    a(Use::Corridor, "Couloir", 0),
    a(Use::Dressing, "Dressing", 5),
    a(Use::Laundry, "Buanderie", 4),
    a(Use::Storage, "Débarras", 2),
    a(Use::Garage, "Garage", 2),
    a(Use::Games, "Salle de jeux", 8),
    a(Use::Gym, "Salle de sport", 2),
    a(Use::Bar, "Bar", 11),
    a(Use::Other, "Pièce", 0),
];

pub fn about(of: Use) -> &'static About {
    USES.iter().find(|u| u.is == of).unwrap_or(&USES[USES.len() - 1])
}

pub fn name(of: Use) -> &'static str {
    about(of).name
}

/// Walls, floor and ceiling at once, by their places in [`crate::finish::LIST`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub name: &'static str,
    pub walls: u8,
    pub floor: u8,
    pub ceiling: u8,
}

const fn look(name: &'static str, walls: u8, floor: u8, ceiling: u8) -> Look {
    Look { name, walls, floor, ceiling }
}

pub static LOOKS: [Look; 12] = [
    look("Classique", 0, 18, 0),
    look("Chaleureux", 3, 19, 2),
    look("Loft", 12, 30, 5),
    look("Nature", 8, 18, 1),
    look("Moderne", 4, 22, 1),
    look("Cocon", 10, 28, 2),
    look("Salle d'eau", 21, 24, 1),
    look("Marbre", 26, 27, 1),
    look("Nuit", 6, 20, 1),
    look("Rétro", 31, 23, 1),
    look("Soleil", 9, 25, 2),
    look("Club", 11, 29, 11),
];

/// What the rooms of a floor are called: by what they are for, numbered when there are several.
pub fn names(floor: &Plan) -> Vec<String> {
    let of = |r: &crate::plan::Room| r.is;
    let one = |i: usize| {
        let is = of(&floor.rooms[i]);
        let same = floor.rooms.iter().filter(|r| of(r) == is).count();
        let before = floor.rooms[..i].iter().filter(|r| of(r) == is).count();
        if same > 1 { format!("{} {}", name(is), before + 1) } else { name(is).to_string() }
    };
    (0..floor.rooms.len()).map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finish::{CEILING, FLOOR, LIST, WALL};
    use crate::plan::Room;

    #[test]
    fn each_look_is_made_of_what_is_offered_there() {
        for l in &LOOKS {
            for (id, kind) in [(l.walls, WALL), (l.floor, FLOOR), (l.ceiling, CEILING)] {
                assert!(LIST[id as usize].kinds & kind != 0, "{}: {}", l.name, LIST[id as usize].name);
            }
        }
        assert!(USES.iter().all(|u| u.look < LOOKS.len()));
        for (i, u) in USES.iter().enumerate() {
            assert!(USES[..i].iter().all(|o| o.is != u.is && o.name != u.name));
        }
    }

    #[test]
    fn a_room_of_before_and_one_of_a_later_program_are_read() {
        let old: Room = serde_json::from_str(r#"{"at":[1,2],"floor":3,"ceiling":4}"#).unwrap();
        assert_eq!(old.is, Use::Other);
        assert_eq!(serde_json::to_string(&old).unwrap(), r#"{"at":[1,2],"floor":3,"ceiling":4}"#, "written as it was before");
        let later: Room = serde_json::from_str(r#"{"at":[1,2],"floor":3,"ceiling":4,"is":"observatory"}"#).unwrap();
        assert_eq!(later.is, Use::Other);
        let bed = Room { is: Use::Bedroom, ..old };
        assert_eq!(serde_json::from_str::<Room>(&serde_json::to_string(&bed).unwrap()).unwrap(), bed);
    }

    #[test]
    fn rooms_of_the_same_use_are_numbered() {
        let mut p = Plan::default();
        let room = p.rooms[0];
        p.rooms = [Use::Bedroom, Use::Living, Use::Bedroom].map(|is| Room { is, ..room }).to_vec();
        assert_eq!(names(&p), ["Chambre 1", "Salon", "Chambre 2"]);
    }
}
