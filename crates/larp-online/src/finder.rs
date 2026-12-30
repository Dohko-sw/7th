//! What an administrator may take by its name: every thing a character can own and every vehicle,
//! searched as they type, whatever the accents and capitals.

use std::sync::OnceLock;

use seventh_house::catalogue::plain;
use seventh_house::vehicles;
use seventh_proto::names;

#[derive(Debug, PartialEq, Eq)]
pub struct Found {
    /// The item's hash, or the vehicle's model.
    pub id: u64,
    pub name: &'static str,
    /// What sort of thing it is, as the player reads it.
    pub kind: &'static str,
    key: String,
}

fn found(id: u64, name: &'static str, kind: &'static str) -> Found {
    Found { id, name, kind, key: format!("{} {}", plain(name), plain(kind)) }
}

fn kind_of(kind: &str) -> &'static str {
    match kind {
        "ammo" => "Munitions",
        "food" => "À manger",
        "care" => "Soins",
        "drug" => "Drogue",
        "tool" => "Outil",
        "gem" => "Bijou",
        "paper" => "Papier",
        "card" => "Carte",
        "hunt" => "Chasse",
        "story" => "Histoire",
        _ => "Objet",
    }
}

/// The weapons first, each list by name.
pub(crate) fn items() -> &'static [Found] {
    static ALL: OnceLock<Vec<Found>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all: Vec<Found> = names::weapons().map(|(h, n)| found(h.into(), n.name, "Arme")).collect();
        all.sort_by(|a, b| a.key.cmp(&b.key));
        let mut rest: Vec<Found> = names::items().map(|(h, n)| found(h.into(), n.name, kind_of(n.kind))).collect();
        rest.sort_by(|a, b| a.key.cmp(&b.key));
        all.extend(rest);
        all
    })
}

pub(crate) fn cars() -> &'static [Found] {
    static ALL: OnceLock<Vec<Found>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all: Vec<Found> = vehicles::all().into_iter().map(|(model, name, class)| found(model, name, class)).collect();
        all.sort_by(|a, b| a.key.cmp(&b.key));
        all
    })
}

/// Those with every word of `text`, the ones that begin with it first.
pub(crate) fn search(all: &'static [Found], text: &str) -> Vec<&'static Found> {
    let text = plain(text);
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut found: Vec<&Found> = all.iter().filter(|f| words.iter().all(|w| f.key.contains(w))).collect();
    if let Some(first) = words.first() {
        found.sort_by_key(|f| !f.key.starts_with(first));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_finds_it_whatever_its_accents() {
        let named = |all, text| search(all, text).iter().map(|f| f.name).collect::<Vec<_>>();
        assert_eq!(named(items(), "BATTE base")[0], "Batte de baseball");
        assert!(named(items(), "trousse").contains(&"Trousse de soins"));
        assert_eq!(named(cars(), "emerus"), ["Emerus"]);
        assert!(search(cars(), "helicoptere").len() >= 5, "by their sort too");
        assert!(named(items(), "zzzz").is_empty());
        assert!(search(items(), " ").len() == items().len() && items()[0].kind == "Arme");
        assert!(items().len() > 1_600 && cars().len() > 250);
        assert!(items().iter().chain(cars()).all(|f| !f.name.is_empty() && !f.kind.is_empty()));
        let mut ids: Vec<u64> = cars().iter().map(|f| f.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), cars().len(), "none twice");
    }
}
