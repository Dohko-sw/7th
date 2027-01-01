//! Stops of the 1.0.2.1 title that it can go on from, for the converted title
//! as for the one mapped from a dump: the crash handler (`crash.rs`) resumes at
//! exactly the known places, and leaves everything else to the diagnostics.

/// What was turned on, for the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TitleGuards {
    /// An id without a kind on the title screen (`LARP_KIND_LOOKUP_GUARD=0`).
    pub kind_lookup: bool,
    /// A script that asks an object that is gone (`LARP_SCRIPT_NULL=0`).
    pub script_null: bool,
    /// A frame pool asked before its set-up, and the frame-stall break (`LARP_BREAK_GUARD=0`).
    pub breaks: bool,
}

const TITLE_HASH: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";

fn turned_off(value: Option<&str>) -> bool {
    matches!(value.map(|v| v.trim().to_ascii_lowercase()).as_deref(), Some("0" | "off" | "false" | "no"))
}

/// Turns the guards on for the title `hash` mapped at `base`. Call before the
/// title runs, with the original title's hash. Each guard checks the bytes at
/// its own places as well.
pub fn enable_title_guards(hash: &str, base: usize) -> TitleGuards {
    let off = |name: &str| turned_off(std::env::var(name).ok().as_deref());
    let breaks = hash == TITLE_HASH && !off("LARP_BREAK_GUARD");
    crate::crash::enable_break_guard(breaks, base);
    TitleGuards {
        kind_lookup: !off("LARP_KIND_LOOKUP_GUARD") && crate::kind_lookup_guard::enable_kind_lookup_guard(hash, base),
        script_null: crate::script_null::enable_script_null_guard(hash, base),
        breaks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_title_gets_no_guard() {
        assert_eq!(
            enable_title_guards("other image", 0x1_4000_0000),
            TitleGuards { kind_lookup: false, script_null: false, breaks: false }
        );
        assert!(turned_off(Some(" OFF ")) && turned_off(Some("0")));
        assert!(!turned_off(None) && !turned_off(Some("1")));
    }
}
