//! What the camera flight (`apps/larp/src/bench_route.rs`) tells the
//! recorder (`larp_gpu::bench`): the hooks it fires and the progress it
//! publishes. Both live here because the flight runs in the engine binary
//! and the recorder in `larp-gpu`, which the binary depends on; the binary
//! hands the recorder function pointers over these types.

use crate::ui::Text;

/// Fired by the flight's state machine, on the title's script thread.
#[derive(Clone, Copy)]
pub struct Hooks {
    /// A zone's settle is over and its flight begins: index and file name.
    pub zone_begins: fn(usize, &str),
    /// A zone's flight ended (its frames are complete).
    pub zone_ends: fn(usize),
    /// The last zone ended and the world is restored.
    pub done: fn(),
    /// The flight stopped early; the reason is for the log, the recorder
    /// turns it into French.
    pub failed: fn(&str),
}

impl Hooks {
    /// Hooks that do nothing (QA mode).
    pub const NONE: Hooks = Hooks {
        zone_begins: |_, _| {},
        zone_ends: |_| {},
        done: || {},
        failed: |_| {},
    };
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FlightPhase {
    /// Waiting for the world (screen faded in, player ped present).
    #[default]
    Waiting,
    /// The camera is placed and the scene loads around it.
    Settling,
    Flying,
    Done,
}

/// The flight's state, read by the recorder at every present.
#[derive(Clone, Copy, Debug, Default)]
pub struct Progress {
    pub phase: FlightPhase,
    /// Zero-based zone index.
    pub zone: usize,
    pub zones: usize,
    /// The zone's file name (one ASCII word).
    pub zone_name: Text<40>,
    /// Seconds into the zone's flight; below 0 while it settles.
    pub seconds_in: f32,
    pub seconds_total: f32,
    pub settling: bool,
    /// Where the camera was last placed.
    pub pos: [f32; 3],
    /// Engine frames of this zone in which no script tick ran (the camera stood still).
    pub missed: u32,
}

impl Progress {
    /// Whether a present at this moment belongs to the zone's measurement.
    pub fn measuring(&self) -> bool {
        self.phase == FlightPhase::Flying && !self.settling
    }
}
