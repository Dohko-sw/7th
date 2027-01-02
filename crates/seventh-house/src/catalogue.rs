//! The game's objects one can furnish with. The list is `data/catalogue.txt`, made by
//! `tools/home_catalogue.py` from the names Kerosene read in the running game (MIT, ACDevkit).

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::made;

/// Where an object is in the catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Living,
    Bedroom,
    Kitchen,
    Bathroom,
    Office,
    Storage,
    Lighting,
    Decoration,
    Electronics,
    Leisure,
    Sport,
    Food,
    Outdoor,
    Shop,
}

/// In the order they are shown, each with its word in the list and its title.
pub const CATEGORIES: [(Category, &str, &str); 14] = [
    (Category::Living, "salon", "Salon"),
    (Category::Bedroom, "chambre", "Chambre"),
    (Category::Kitchen, "cuisine", "Cuisine et repas"),
    (Category::Bathroom, "sdb", "Salle de bain"),
    (Category::Office, "bureau", "Bureau"),
    (Category::Storage, "rangement", "Rangement"),
    (Category::Lighting, "eclairage", "Éclairage"),
    (Category::Decoration, "deco", "Décoration"),
    (Category::Electronics, "electronique", "Électronique"),
    (Category::Leisure, "loisirs", "Loisirs"),
    (Category::Sport, "sport", "Sport"),
    (Category::Food, "nourriture", "Nourriture"),
    (Category::Outdoor, "exterieur", "Extérieur"),
    (Category::Shop, "commerce", "Bar et commerce"),
];

/// How an object is put down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// On the floor, its back against a wall when there is one near.
    Floor,
    Wall,
    Ceiling,
    /// Small: on the floor or on another object.
    Small,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Object {
    /// The game's key of the model.
    pub key: u64,
    pub model: &'static str,
    pub name: &'static str,
    pub category: Category,
    pub place: Place,
    /// Wide, deep and high, about, in centimetres: a guess until the game says better.
    pub size: [i32; 3],
}

/// The game's key of a model: the low half of MurmurHash3 x64 128 (seed 0) of its lower-case name.
pub fn key(name: &str) -> u64 {
    const C1: u64 = 0x87c3_7b91_1142_53d5;
    const C2: u64 = 0x4cf5_ad43_2745_937f;
    let name = name.to_lowercase();
    let bytes = name.as_bytes();
    // Little end first; what is missing of eight bytes is 0.
    let word = |b: &[u8]| b.iter().rev().fold(0u64, |v, x| v << 8 | *x as u64);
    let first = |k: u64| k.wrapping_mul(C1).rotate_left(31).wrapping_mul(C2);
    let second = |k: u64| k.wrapping_mul(C2).rotate_left(33).wrapping_mul(C1);
    let (mut h1, mut h2) = (0u64, 0u64);
    let blocks = bytes.chunks_exact(16);
    let tail = blocks.remainder();
    for b in blocks {
        h1 = (h1 ^ first(word(&b[..8]))).rotate_left(27).wrapping_add(h2).wrapping_mul(5).wrapping_add(0x52dc_e729);
        h2 = (h2 ^ second(word(&b[8..]))).rotate_left(31).wrapping_add(h1).wrapping_mul(5).wrapping_add(0x3849_5ab5);
    }
    let (low, high) = tail.split_at(tail.len().min(8));
    h2 ^= second(word(high));
    h1 ^= first(word(low));
    let mix = |mut k: u64| {
        k = (k ^ k >> 33).wrapping_mul(0xff51_afd7_ed55_8ccd);
        k = (k ^ k >> 33).wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        k ^ k >> 33
    };
    h1 ^= bytes.len() as u64;
    h2 ^= bytes.len() as u64;
    h1 = h1.wrapping_add(h2);
    h2 = h2.wrapping_add(h1);
    mix(h1).wrapping_add(mix(h2))
}

fn read(line: &'static str) -> Option<Object> {
    let mut part = line.split('|');
    let (category, how, size, model, name) = (part.next()?, part.next()?, part.next()?, part.next()?, part.next()?);
    let mut size = size.split(' ').map(|n| n.parse().ok());
    Some(Object {
        key: key(model),
        model,
        name,
        category: CATEGORIES.iter().find(|c| c.1 == category)?.0,
        place: match how {
            "sol" => Place::Floor,
            "mur" => Place::Wall,
            "plafond" => Place::Ceiling,
            "pose" => Place::Small,
            _ => return None,
        },
        size: [size.next()??, size.next()??, size.next()??],
    })
}

/// The game's objects, then those of our own ([`made`]).
pub fn all() -> &'static [Object] {
    static ALL: OnceLock<Vec<Object>> = OnceLock::new();
    let games = || include_str!("../data/catalogue.txt").lines().filter(|l| !l.starts_with('#')).filter_map(read);
    ALL.get_or_init(|| games().chain(made::objects()).collect())
}

/// The game's alone: what a photo is taken of in it.
pub fn games() -> &'static [Object] {
    let all = all();
    &all[..all.partition_point(|o| !made::is_ours(o.key))]
}

pub fn find(key: u64) -> Option<&'static Object> {
    static BY_KEY: OnceLock<HashMap<u64, usize>> = OnceLock::new();
    let at = BY_KEY.get_or_init(|| all().iter().enumerate().map(|(i, o)| (o.key, i)).collect());
    at.get(&key).map(|&i| &all()[i])
}

/// Small letters without accents, for searching.
pub fn plain(s: &str) -> String {
    let one = |c: char| match c {
        'à' | 'â' | 'ä' => "a",
        'ç' => "c",
        'é' | 'è' | 'ê' | 'ë' => "e",
        'î' | 'ï' => "i",
        'ô' | 'ö' => "o",
        'ù' | 'û' | 'ü' => "u",
        'œ' => "oe",
        '\'' | '-' | '_' => " ",
        _ => "",
    };
    let mut out = String::with_capacity(s.len());
    for c in s.to_lowercase().chars() {
        match one(c) {
            "" => out.push(c),
            s => out.push_str(s),
        }
    }
    out
}

/// Those with every word asked for in their name, their category's title or their model.
pub fn search(text: &str, category: Option<Category>) -> Vec<&'static Object> {
    let words: Vec<String> = plain(text).split_whitespace().map(String::from).collect();
    let title = |c: Category| CATEGORIES.iter().find(|x| x.0 == c).map_or("", |x| x.2);
    let fits = |o: &&Object| {
        let own = plain(&format!("{} {} {}", o.name, title(o.category), o.model));
        category.is_none_or(|c| c == o.category) && words.iter().all(|w| own.contains(w.as_str()))
    };
    all().iter().filter(fits).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_models_key_is_the_games() {
        // From Kerosene's own list (docs/menu.json) and its note on the player's model.
        for (name, k) in [
            ("prop_am_sofa_02a_3s", 0x4983_BA20_859B_4B6C),
            ("prop_am_bed_queen_01a", 0xFA54_2A80_AC73_D13E),
            ("prop_am_tv_01a", 0x7B61_78E0_2AEE_5083),
            ("prop_am_light_floor_arc_01a", 0x1251_3359_A568_3FCC),
            ("prop_am_bar_fridge_01a", 0x1867_364B_73EC_F974),
            ("player_story000_00", 0x6B13_B6B4_3F95_9856),
            ("PROP_AM_Beach_Bars_Dip_01d", 0x0615_6833_817C_D77B),
        ] {
            assert_eq!(key(name), k, "{name}");
        }
    }

    #[test]
    fn every_line_of_the_list_is_an_object_of_its_own() {
        let lines = include_str!("../data/catalogue.txt").lines().filter(|l| !l.starts_with('#')).count();
        assert_eq!(games().len(), lines, "each line is read");
        assert!(all()[lines..].iter().all(|o| made::is_ours(o.key)) && all().len() > lines + 50);
        assert!(lines > 1_400, "{lines}");
        for o in all() {
            assert_eq!(find(o.key).map(|f| f.model), Some(o.model));
            assert!(!o.name.is_empty() && o.size.iter().all(|s| (1..=400).contains(s)), "{o:?}");
        }
        for (c, _, title) in CATEGORIES {
            assert!(search("", Some(c)).len() >= 25, "{title}");
        }
        let mut names: Vec<_> = all().iter().map(|o| (o.name, o.category as u8)).collect();
        names.sort_unstable();
        assert!(names.windows(2).all(|w| w[0] != w[1]), "two objects of a category never have the same name");
    }

    #[test]
    fn a_search_minds_neither_accents_nor_order() {
        let etagere = search("etagere", None);
        assert!(etagere.len() > 10 && etagere.iter().any(|o| o.name.contains("Étagère")));
        assert_eq!(search("METAL étagère", None), search("étagère métal", None));
        assert!(search("canape angle", Some(Category::Living)).len() >= 6);
        assert!(search("canape", Some(Category::Sport)).is_empty());
        assert!(search("pas un meuble", None).is_empty());
    }
}
