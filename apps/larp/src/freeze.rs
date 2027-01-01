//! Two ways the title's motion tasks stop a session for good, and what is done
//! about each: a lock nobody gives back ([`node_lock`]), and the threads that
//! then sleep on it, watched and named in the log ([`node_wait`]).
//!
//! From larp-more-better PR 1401 (GPL-3.0-or-later), kept outside `hooks.rs` so
//! that the converted title, which does not run those hooks, gets it too.

mod node_lock;
mod node_wait;

/// The one build whose places these are.
const WATCHDOG_BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";

/// Before the title's threads start. Each part checks the bytes at its places.
pub(crate) fn install(blake3_hex: &str, base: usize) {
    node_wait::install(blake3_hex, base);
    node_lock::install(blake3_hex, base);
}

#[cfg(test)]
mod tests {
    #[test]
    fn both_engines_install_it_before_the_title_starts() {
        for run in [include_str!("run.rs"), include_str!("native/run.rs")] {
            assert_eq!(run.matches("crate::freeze::install(").count(), 1);
            assert_eq!(run.matches("larp_loader::enable_title_guards(").count(), 1);
        }
        let native = include_str!("native/run.rs");
        assert!(native.find("crate::freeze::install(").unwrap() < native.find("\n    start();\n").unwrap());
    }
}
