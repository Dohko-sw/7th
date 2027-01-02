//! What is fitted on a character's weapons (a sight, a magazine, a grip, a paint), which the game
//! keeps on the body and the server for the next one. By weapon and for the character: one laid in a
//! chest and taken back, or bought again, is as it was. See "What a character owns" in
//! `docs/online.md`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The answers to what the game asks here, up to [`ASKS`] more.
pub const SAYS: u32 = 0x5F00_0000;
pub const ASKS: u32 = 0xFFFF;

/// Nothing; answers [`Arms`].
pub const SEE: &str = "arms.see";
/// [`Fit`]; answers nothing.
pub const FIT: &str = "arms.fit";

/// One weapon.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Made {
    /// What it is made of now.
    pub parts: Vec<u32>,
    /// What it was made of when the character first held it: how the game gives a bare one.
    #[serde(default)]
    pub plain: Vec<u32>,
}

/// All a character has of them, by weapon.
pub type Arms = BTreeMap<u32, Made>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fit {
    pub weapon: u32,
    pub made: Made,
}
