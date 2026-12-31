//! The 7th benchmark's pure logic: routes, frame scoring, diagnosis in
//! French, run files, and the fixed-capacity view types the in-game overlay
//! reads. No game, no Windows: everything here is testable on its own.
//! `docs/benchmark.md` says how the engine, the overlay and the launcher use
//! it. Parts are ported from the VItals mod (MIT, `LICENSE-VITALS`).

pub mod diagnosis;
pub mod flight;
pub mod load;
pub mod message;
pub mod real;
pub mod route;
pub mod run;
pub mod send;
pub mod stats;
pub mod tune;
pub mod ui;
