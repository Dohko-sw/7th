//! The game's vehicles by name, for the lists of the garages, and those the dealer sells.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::dealer::{Class, Model};

/// `category|name|model`, the model in hexadecimal, then `|shown name|price` for what is sold.
const LIST: &str = include_str!("vehicles.txt");
/// The categories as the players read them, in the dealer's order.
const CLASSES: [(&str, &str); 9] = [
    ("Coupes & Sedans", "Coupés et berlines"),
    ("SUVs & Pickups", "SUV et pick-up"),
    ("Sports", "Sportives"),
    ("Super", "Supercars"),
    ("Muscle", "Muscle cars"),
    ("Sports Classics", "Classiques"),
    ("Off-Road", "Tout-terrain"),
    ("Motorcycles & Bicycles", "Motos et vélos"),
    ("Vans & Buses", "Vans"),
];
/// Those the dealer has none of.
const OTHERS: [(&str, &str); 6] = [
    ("Boats", "Bateaux"),
    ("Planes", "Avions"),
    ("Helicopters", "Hélicoptères"),
    ("Police & Service", "Police et services"),
    ("Emergency & Military", "Secours et armée"),
    ("Industrial & Utility", "Utilitaires"),
];
/// How the dealer's photos are made, for the server ([`crate::talk::What::Picture`]): never a number
/// of the furniture's.
pub const PHOTOS: i64 = 501;
/// What tells the photo of the back from that of the front.
const BACK: u64 = 0x7b1d_5a20_9e34_c6f1;

struct Line {
    class: &'static str,
    model: u64,
    name: String,
    price: Option<i64>,
}

fn lines() -> impl Iterator<Item = Line> {
    LIST.lines().filter(|l| !l.starts_with('#')).filter_map(|l| {
        let parts: Vec<&'static str> = l.split('|').collect();
        let (class, name) = (*parts.first()?, *parts.get(1)?);
        let mut c = name.chars();
        let plain = || c.next().map(char::to_uppercase).into_iter().flatten().chain(c).collect();
        Some(Line {
            class,
            model: u64::from_str_radix(parts.get(2)?.trim(), 16).ok()?,
            name: parts.get(3).map_or_else(plain, |n| (*n).to_string()),
            price: parts.get(4).and_then(|p| p.trim().parse().ok()),
        })
    })
}

fn known() -> &'static HashMap<u64, String> {
    static ALL: OnceLock<HashMap<u64, String>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all: HashMap<u64, String> = lines().map(|l| (l.model, l.name)).collect();
        all.extend(lines().filter(|l| l.price.is_some()).map(|l| (l.model, l.name)));
        all
    })
}

/// What it is called.
pub fn name(model: u64) -> String {
    known_name(model).unwrap_or("Véhicule").into()
}

/// What it is called, if anything says so.
pub fn known_name(model: u64) -> Option<&'static str> {
    known().get(&model).map(String::as_str)
}

/// Its category as the players read it, if anything says so.
pub fn class_of(model: u64) -> Option<&'static str> {
    static ALL: OnceLock<HashMap<u64, &'static str>> = OnceLock::new();
    ALL.get_or_init(|| all().into_iter().map(|(m, _, c)| (m, c)).collect()).get(&model).copied()
}

/// Every one there is, once: its model, its name and its category as the players read them.
pub fn all() -> Vec<(u64, &'static str, &'static str)> {
    let class = |c: &str| CLASSES.iter().chain(&OTHERS).find(|x| x.0 == c).map_or("Véhicule", |x| x.1);
    let all: HashMap<u64, &str> = lines().map(|l| (l.model, class(l.class))).collect();
    all.into_iter().filter_map(|(m, c)| Some((m, known_name(m)?, c))).collect()
}

/// The dealer's catalogue.
pub fn sold() -> &'static [Class] {
    static ALL: OnceLock<Vec<Class>> = OnceLock::new();
    ALL.get_or_init(|| {
        let of = |class: &str| {
            let mut cars: Vec<Model> =
                lines().filter(|l| l.class == class).filter_map(|l| Some(Model { id: l.model, name: l.name, price: l.price? })).collect();
            cars.sort_by_key(|c| c.price);
            cars
        };
        CLASSES.iter().map(|(class, name)| Class { name: (*name).into(), cars: of(class) }).collect()
    })
}

pub fn find(model: u64) -> Option<&'static Model> {
    sold().iter().flat_map(|c| &c.cars).find(|m| m.id == model)
}

/// The key of one of the two photos of a vehicle.
pub fn photo_key(model: u64, back: bool) -> u64 {
    if back { model ^ BACK } else { model }
}

/// The vehicle a photo is of, and whether from behind.
pub fn photo_of(key: u64) -> Option<(u64, bool)> {
    [false, true].into_iter().map(|b| (photo_key(key, b), b)).find(|(m, _)| find(*m).is_some())
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn the_dealer_has_each_once_with_a_price_and_two_photos() {
        let all: Vec<&Model> = sold().iter().flat_map(|c| &c.cars).collect();
        assert_eq!((all.len(), all.iter().map(|m| m.id).collect::<HashSet<_>>().len()), (181, 181));
        assert_eq!(all.len(), lines().filter(|l| l.price.is_some()).count(), "of no known category");
        assert!(sold().iter().all(|c| c.cars.len() > 5 && c.cars.is_sorted_by_key(|m| m.price)));
        assert!(all.iter().all(|m| (100..=3_000_000).contains(&m.price) && !m.name.is_empty()));
        let keys: HashSet<u64> = all.iter().flat_map(|m| [photo_key(m.id, false), photo_key(m.id, true)]).collect();
        assert_eq!(keys.len(), 362);
        assert!(keys.iter().all(|k| crate::catalogue::find(*k).is_none()));
        assert!(all.iter().all(|m| photo_of(photo_key(m.id, true)) == Some((m.id, true)) && photo_of(m.id) == Some((m.id, false))));
        assert_eq!((photo_of(1), find(1)), (None, None));
    }

    #[test]
    fn vehicles_have_names() {
        assert!(known().len() > 250 && all().len() == known().len());
        assert!(all().iter().all(|v| v.2 != "Véhicule"), "a category without a name");
        assert_eq!((name(0x9132_b1fa_6b15_6c7c), name(1)), ("Emerus".to_string(), "Véhicule".to_string()));
    }
}
