//! The hour and the weather as an administrator sets them, for everyone (`online/server/src/core/sky.rs`).

use serde::{Deserialize, Serialize};

/// [`Turn`]; answers [`Skies`]. With nothing in it, only asks.
pub const TURN: &str = "admin.sky";

/// What is to change; `None`: as it is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Turn {
    /// Of the game's day, 0 to 23.
    pub hour: Option<u8>,
    /// The hour stands still, or goes on from where it is.
    pub hold_hour: Option<bool>,
    /// As `seventh_proto::world::WEATHERS`.
    pub weather: Option<u8>,
    /// The weather stays, or others come after it again.
    pub hold_weather: Option<bool>,
}

/// As it is now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skies {
    /// Of the game's day.
    pub minute: u16,
    pub hour_held: bool,
    pub weather: u8,
    pub weather_held: bool,
}

/// What is held, kept while the server is off.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Held {
    /// The second of the game's day it stands at.
    pub second: Option<u32>,
    pub weather: Option<u8>,
}
