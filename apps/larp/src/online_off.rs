//! The story engine: built without the `online` feature, it has nothing of the online mode
//! (`online.rs`, `larp-online`) and `LARP_ONLINE` does nothing.

pub fn wanted() -> bool {
    false
}

#[inline]
pub fn active() -> bool {
    false
}

pub fn on_script_tick() {}

/// What Discord shows.
pub fn presence() -> seventh_presence::Now {
    seventh_presence::Now::Story(Default::default())
}

pub fn install(_blake3_hex: &str, _base: usize) {
    if std::env::var_os("LARP_ONLINE").is_some() {
        tracing::warn!("online: this engine has no online mode; turn it on in the launcher");
    }
}
