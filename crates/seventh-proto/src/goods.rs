//! What the shops show in three dimensions and in a photo: the weapons, the articles and what one
//! wears. The game and the server hold the same list, and the server keeps no photo of anything else.

use crate::look::{BAG, BEARD, BOTTOM, DRESS, GLASSES, GLOVES, HAIR, HAIR_COLOUR, HAT, JACKET, SHIRT, SHOES, TOP, WATCH};
use crate::{things, wardrobe};

/// How the photos are made, for the server: never a number of another sort of photos.
pub const PHOTOS: i64 = 601;
/// The first bytes of a photo's key, then its sort, then what it is of.
const MARK: u64 = 0x7368;
/// The sort of the weapons. It was 1 for the photos of their bare frames, which nobody is to see.
const WHOLE: u64 = 4;
/// What a woman wears where her chest may be in the photo: 3 was with nothing under it, and those
/// photos are not shown any more.
const COVERED: u64 = 5;
const WORN_SORT: u64 = 3;

/// The articles, by the names they are sold under, and the game's own model for each.
pub const ARTICLES: [(&str, &str); 46] = [
    ("Eau", "prop_am_water_raine_bottle_01a"),
    ("Soda", "prop_am_soda_ecola_can_01a"),
    ("Barre chocolatée", "prop_am_snack_candy_bar_meteorite_01a"),
    ("Chips", "prop_am_snack_chips_phat_bag_01a"),
    ("Sandwich", "prop_am_sandwich_01a"),
    ("Plat préparé", "prop_am_food_noodle_01a"),
    ("Trousse de soins", "prop_am_com_bag_firstaid_01a"),
    ("Frites", "prop_am_food_fries_bs_01a"),
    ("Hot-dog", "prop_am_food_hotdog_01b"),
    ("Burger", "prop_am_food_burger_01a"),
    ("Menu complet", "prop_am_food_burger_meal_01a"),
    ("Bière", "prop_am_beer_patriot_bottle_01a"),
    ("Verre de rhum", "prop_am_drink_cocktail_02a"),
    ("Cocktail", "prop_am_drink_cocktail_01a"),
    ("Assiette à partager", "prop_am_plate_food_l_01a"),
    ("Bouteille de rhum", "prop_am_rum_baracoa_bottle_01a"),
    ("Cacahuètes", "prop_am_bowl_nuts_01a"),
    ("Munitions", "prop_am_ammo_box_handgun_01a"),
    // The fence's: what he sells, then what he buys.
    ("Petit sac", "prop_am_con_bag_player_rucksack_01a"),
    ("Sac de sport", "prop_am_con_bag_player_duffle_01a"),
    ("Grand sac", "prop_am_backpack_01a"),
    ("Pied-de-biche", "prop_am_ped_prybar_01a"),
    ("Pistolet à crocheter", "prop_am_tool_drill_02a"),
    ("Cloneur de clé", "prop_am_rfidscanner_01a"),
    ("Perceuse à coffre", "prop_am_tool_drill_01a"),
    ("Billets marqués", "prop_am_com_cash_pile_used_01a"),
    ("Bijoux", "prop_am_jewel_necklace_02a"),
    ("Montre de luxe", "prop_am_jewel_watch_01b"),
    ("Pierres précieuses", "prop_am_jewel_earring_01b"),
    ("Lingot d'or", "prop_am_com_cash_pile_used_04a"),
    ("Herbe", "prop_am_com_drugs_weed_bagged_01a"),
    ("Cocaïne", "prop_am_com_drugs_coke_bagged_mymy_01a"),
    ("Pilules", "prop_am_com_drugs_pharma_bagged_01a"),
    // What Jason and Lucia sell besides.
    ("Acide", "prop_am_medicine_bottle_01a"),
    ("Sachet d'acide", "prop_am_bags_resealable_01a"),
    ("Purple Drank", "prop_am_cup_polystyrene_01a"),
    ("Cristal", "prop_am_crack_ingredient_01a"),
    ("Champignons", "prop_am_com_drugs_mushrooms_bagged_01a"),
    ("Huile à vapoter", "prop_am_vape_01b"),
    ("Anabolisants", "prop_am_rub_drugs_syringe_01a"),
    ("Demi-pain de cocaïne", "prop_am_com_drugs_coke_bagged_01a"),
    ("Pain de cocaïne entamé", "prop_am_com_drugs_coke_bagged_01b"),
    ("Ecstasy", "prop_am_pill_packet_01a"),
    ("Molly", "prop_am_com_pills_bottle_02a"),
    ("Sachet de coke", "prop_am_coke_bag_01a"),
    ("Joint", "prop_am_joint_01a"),
];

/// What the shops sell to wear, and shows in a photo: a tattoo may be under what one has on.
pub const WORN: [u8; 14] = [HAIR, HAIR_COLOUR, BEARD, HAT, GLASSES, TOP, SHIRT, JACKET, DRESS, BOTTOM, SHOES, GLOVES, WATCH, BAG];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Good {
    Weapon(u32),
    /// Its place in [`ARTICLES`].
    Article(u8),
    Piece(u32),
}

impl Good {
    pub fn article(name: &str) -> Option<Good> {
        ARTICLES.iter().position(|a| a.0 == name).map(|i| Good::Article(i as u8))
    }

    /// The photo that shows a thing one owns (`crate::names::item`), when one does.
    pub fn like(kind: &str, name: &str) -> Option<Good> {
        let name = name.trim();
        if kind == "ammo" {
            return Good::article("Munitions");
        }
        if let Some(good) = Good::article(name) {
            return Some(good);
        }
        if !matches!(kind, "food" | "care" | "drug" | "tool" | "gem" | "story") {
            return None;
        }
        // How its name starts, and the article it looks like.
        const LIKE: [(&str, &str); 46] = [
            ("Eau ", "Eau"),
            ("Soda", "Soda"),
            ("Bière", "Bière"),
            ("Pack de 6", "Bière"),
            ("Canette de", "Bière"),
            ("Rhum", "Bouteille de rhum"),
            ("Sandwich", "Sandwich"),
            ("Chips", "Chips"),
            ("Barre", "Barre chocolatée"),
            ("Chocolat", "Barre chocolatée"),
            ("Muesli", "Barre chocolatée"),
            ("Nouilles", "Plat préparé"),
            ("Kit de trauma", "Trousse de soins"),
            ("Gaze", "Trousse de soins"),
            ("Adrénaline", "Anabolisants"),
            ("Vapoteuse", "Huile à vapoter"),
            ("Huile de cannabis", "Huile à vapoter"),
            ("Pilules", "Molly"),
            ("Antidouleurs", "Molly"),
            ("Mollis", "Molly"),
            ("Zombix", "Molly"),
            ("Billets", "Billets marqués"),
            ("Liasses", "Billets marqués"),
            ("Cassette de billets", "Billets marqués"),
            ("Sac de billets", "Sac de sport"),
            ("Sac de drogue", "Sac de sport"),
            ("Or", "Lingot d'or"),
            ("Copieur", "Cloneur de clé"),
            ("Pistolet de crochetage", "Pistolet à crocheter"),
            ("Crochet de serrure", "Pistolet à crocheter"),
            ("Levier", "Pied-de-biche"),
            ("Disqueuse", "Perceuse à coffre"),
            ("Montre", "Montre de luxe"),
            ("Faux bijoux", "Bijoux"),
            ("Collier", "Bijoux"),
            ("Chaîne", "Bijoux"),
            ("Bracelet", "Bijoux"),
            ("Pendentif", "Bijoux"),
            ("Lingot", "Lingot d'or"),
            ("Boucle d", "Pierres précieuses"),
            ("Pierre", "Pierres précieuses"),
            ("Diamant", "Pierres précieuses"),
            ("Émeraude", "Pierres précieuses"),
            ("Rubis", "Pierres précieuses"),
            ("Saphir", "Pierres précieuses"),
            ("Sac", "Petit sac"),
        ];
        let is = |start: &str| match start {
            "Or" | "Sac" => name == start,
            // A clamp is no necklace, nor a cap's buckle an earring.
            "Collier" => name.starts_with(start) && !name.contains("serrage"),
            "Boucle d" => name.starts_with(start) && !name.contains("pirate"),
            _ => name.starts_with(start),
        };
        LIKE.iter().find(|(start, _)| is(start)).and_then(|(_, article)| Good::article(article))
    }

    pub fn key(self) -> u64 {
        let (sort, id) = match self {
            Good::Weapon(w) => (WHOLE, w),
            Good::Article(i) => (2, i.into()),
            Good::Piece(p) => {
                let over = wardrobe::piece(p).is_some_and(|p| p.man == Some(false) && [TOP, SHIRT, JACKET, BOTTOM, GLOVES, WATCH, BAG].contains(&p.slot));
                (if over { COVERED } else { WORN_SORT }, p)
            }
        };
        MARK << 48 | sort << 32 | u64::from(id)
    }

    /// `None`: not the key of anything that is sold.
    pub fn of(key: u64) -> Option<Good> {
        let id = key as u32;
        let good = match key >> 32 {
            k if k == MARK << 16 | WHOLE => Good::Weapon(id),
            k if k == MARK << 16 | 2 => Good::Article(u8::try_from(id).ok()?),
            k if k == MARK << 16 | WORN_SORT => Good::Piece(id),
            k if k == MARK << 16 | COVERED && Good::Piece(id).key() == key => Good::Piece(id),
            _ => return None,
        };
        let sold = match good {
            Good::Weapon(w) => things::weapon(w).is_some(),
            Good::Article(i) => usize::from(i) < ARTICLES.len(),
            Good::Piece(p) => wardrobe::piece(p).is_some_and(|p| WORN.contains(&p.slot)),
        };
        sold.then_some(good)
    }
}

/// All there is to wear in the shops, one kind after the other.
pub fn pieces() -> impl Iterator<Item = Good> {
    WORN.into_iter().flat_map(|slot| [false, true].into_iter().flat_map(move |man| wardrobe::pieces(slot, man).filter(move |p| p.man.unwrap_or(false) == man))).map(|p| Good::Piece(p.item))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thing_one_owns_has_the_photo_of_what_it_looks_like() {
        let is = |kind, name| match Good::like(kind, name) {
            Some(Good::Article(i)) => ARTICLES[usize::from(i)].0,
            _ => "",
        };
        for (kind, name, want) in [
            ("ammo", "Cartouches", "Munitions"),
            ("food", "Soda eCola", "Soda"),
            ("food", "Bière Logger", "Bière"),
            ("food", "Pomme", ""),
            ("tool", "Collier de serrage", ""),
            ("gem", "Collier Fuego", "Bijoux"),
            ("gem", "Boucle de pirate", ""),
            ("tool", "Sac à main", ""),
            ("story", "Sac", "Petit sac"),
            ("drug", "Or", "Lingot d'or"),
            ("care", "Trousse de soins", "Trousse de soins"),
            ("paper", "Carte", ""),
        ] {
            assert_eq!(is(kind, name), want, "{name}");
        }
    }
    use std::collections::HashSet;

    #[test]
    fn a_key_says_what_it_is_of_and_nothing_else_has_one() {
        let all: Vec<Good> = pieces().chain((0..ARTICLES.len() as u8).map(Good::Article)).chain([Good::Weapon(0x5875_B5DC)]).collect();
        assert!(all.iter().all(|g| Good::of(g.key()) == Some(*g)));
        let keys: HashSet<u64> = all.iter().map(|g| g.key()).collect();
        assert_eq!(keys.len(), all.len(), "one of each");
        assert!(pieces().count() > 8_000);
        // Those taken again have another key; what the server keeps under the old one is still a photo.
        let again: Vec<u64> = keys.iter().copied().filter(|k| k >> 32 == MARK << 16 | COVERED).collect();
        assert!((1_500..3_000).contains(&again.len()));
        assert!(again.iter().all(|k| Good::of(k & u64::from(u32::MAX) | MARK << 48 | WORN_SORT << 32).is_some()));
        let man = wardrobe::pieces(BOTTOM, true).find(|p| p.man == Some(true)).unwrap().item;
        assert_eq!(Good::of(MARK << 48 | COVERED << 32 | u64::from(man)), None);
        for key in [0, 5, u64::MAX, MARK << 48 | 1 << 32 | 0x5875_B5DC, Good::Weapon(1).key(), Good::Article(200).key(), Good::Piece(1).key(), Good::Article(0).key() | 1 << 20] {
            assert_eq!(Good::of(key), None, "{key:x}");
        }
        assert_eq!(Good::article("Burger").map(Good::key).and_then(Good::of), Some(Good::Article(9)));
    }
}
