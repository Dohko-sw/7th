//! Homes of 7th online: an interior drawn by an administrator (a [`Plan`]), put behind a point of
//! the world and sold. Nothing here touches the game or the network, so the server, the game and
//! the tests share it. See `docs/online-housing.md`.

pub mod act;
pub mod base64;
pub mod catalogue;
pub mod edit;
pub mod estate;
pub mod finish;
pub mod guards;
pub mod dealer;
pub mod heist;
pub mod hollow;
pub mod page;
pub mod plan;
pub mod ready;
pub mod rooms;
pub mod shape;
pub mod talk;
pub mod uses;
pub mod vehicles;

pub use plan::Plan;
