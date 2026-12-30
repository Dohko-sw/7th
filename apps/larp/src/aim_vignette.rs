//! The darker edges when aiming or moving fast, left out with the vignette setting: both layouts.

/// Whether `LARP_AIM_VIGNETTE` (with fallback to `LARP_VIGNETTE`) keeps the aiming/high-speed
/// spotmeter vignette enabled.
///
/// Precedence:
/// 1. Explicit non-empty `LARP_AIM_VIGNETTE` (`0`/`off`/`false`/`no` -> disabled, else enabled).
/// 2. Otherwise, if `LARP_VIGNETTE` is `0`/`off`/`false`/`no`, aim & speed vignette is also disabled
///    so turning "Vignette (Dark Edges)" off removes all three edge-darkening paths unless the
///    user explicitly sets `LARP_AIM_VIGNETTE=1`.
/// 3. Enabled by default.
fn aim_vignette_enabled(aim_value: Option<&str>, vignette_value: Option<&str>) -> bool {
    let is_off = |v: &str| matches!(v.to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no");
    if let Some(v) = aim_value.map(str::trim).filter(|v| !v.is_empty()) {
        return !is_off(v);
    }
    if let Some(v) = vignette_value.map(str::trim).filter(|v| !v.is_empty()) {
        return !is_off(v);
    }
    true
}

/// Validates both spotmeter guards before patching either `jne rel8` -> `jmp rel8`,
/// and rolls back the first patch atomically if the second patch fails.
fn apply_aim_vignette_patches<FRead, FPatch>(
    p: &larp_game::hooks::AimVignette,
    base: usize,
    mut read_guard: FRead,
    mut patch_bytes: FPatch,
) -> Result<[usize; 2], String>
where
    FRead: FnMut(usize, usize) -> Vec<u8>,
    FPatch: FnMut(usize, &[u8], &[u8]) -> Result<(), String>,
{
    for (rva, bytes) in p.guards {
        let found = read_guard(base + rva, bytes.len());
        if found.as_slice() != bytes {
            return Err(format!("title+{rva:#x} is {found:02x?}, expected {bytes:02x?}"));
        }
    }
    let [aim, fast] = p.jumps();
    let [(_, a), (_, f)] = p.guards;
    let jne = |g: &[u8]| [g[g.len() - 2], g[g.len() - 1]];
    let jmp = |g: &[u8]| [0xEB, g[g.len() - 1]];
    patch_bytes(base + aim, &jne(a), &jmp(a))?;
    if let Err(err) = patch_bytes(base + fast, &jne(f), &jmp(f)) {
        let _ = patch_bytes(base + aim, &jmp(a), &jne(a));
        return Err(err);
    }
    Ok([aim, fast])
}

/// Leaves out the darker edge vignette when aiming or moving fast in the image at `base`
/// when `LARP_AIM_VIGNETTE=0` (or `LARP_VIGNETTE=0` unless `LARP_AIM_VIGNETTE=1`), if this build
/// has an `AimVignette` entry: both `jne rel8` guards are checked before either is rewritten to
/// `jmp rel8`, with atomic rollback on second-patch failure. Startup-only; call before the title runs.
///
/// Community spotmeter vignette patch (GPL-3.0-or-later).
pub fn install(blake3_hex: &str, base: usize) {
    let aim_env = std::env::var("LARP_AIM_VIGNETTE").ok();
    let vig_env = std::env::var("LARP_VIGNETTE").ok();
    if aim_vignette_enabled(aim_env.as_deref(), vig_env.as_deref()) {
        return;
    }
    let Some(p) = larp_game::hooks::hooks(blake3_hex).and_then(|h| h.aim_vignette.as_ref()) else {
        tracing::warn!("hook: none for this build (aim and speed vignette): disabled setting does nothing");
        return;
    };
    let done = apply_aim_vignette_patches(
        p,
        base,
        |addr, len| {
            // SAFETY: verified exact build image mapped at `base`; reading code bytes before title runs.
            unsafe { std::slice::from_raw_parts(addr as *const u8, len) }.to_vec()
        },
        |addr, old, new| {
            // SAFETY: verified exact build image mapped at `base`, guards matched, no title threads running yet.
            unsafe { larp_loader::patch(addr, old, new) }.map_err(|e| e.to_string())
        },
    );
    match done {
        Ok([aim, fast]) => tracing::info!(
            "hook: aim and speed vignette left out: jne -> jmp at title+{aim:#x} and title+{fast:#x}"
        ),
        Err(e) => tracing::warn!("hook: aim and speed vignette not left out: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aim_vignette_env_parsing_respects_explicit_override_and_vignette_fallback() {
        // Default on when both unset/empty.
        assert!(aim_vignette_enabled(None, None));
        assert!(aim_vignette_enabled(Some(""), Some("")));
        assert!(aim_vignette_enabled(Some("1"), None));
        assert!(aim_vignette_enabled(Some("on"), None));
        assert!(aim_vignette_enabled(Some("true"), None));

        // Explicit LARP_AIM_VIGNETTE=0 disables regardless of LARP_VIGNETTE.
        for off in ["0", "off", "OFF", "false", "no", " 0 "] {
            assert!(!aim_vignette_enabled(Some(off), None), "aim={off}");
            assert!(!aim_vignette_enabled(Some(off), Some("1")), "aim={off}, vig=1");
        }

        // LARP_VIGNETTE=0 disables AimVignette when LARP_AIM_VIGNETTE is unset/empty.
        for off in ["0", "off", "false", "no"] {
            assert!(!aim_vignette_enabled(None, Some(off)), "vig={off}");
            assert!(!aim_vignette_enabled(Some(""), Some(off)), "aim='', vig={off}");
        }

        // Explicit LARP_AIM_VIGNETTE=1 overrides LARP_VIGNETTE=0.
        assert!(aim_vignette_enabled(Some("1"), Some("0")));
        assert!(aim_vignette_enabled(Some("on"), Some("off")));
        assert!(aim_vignette_enabled(Some("true"), Some("false")));
    }

    #[test]
    fn aim_vignette_patches_validate_both_guards_and_roll_back_atomically() {
        let p = *larp_game::hooks::hooks(
            "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93",
        )
        .and_then(|h| h.aim_vignette.as_ref())
        .expect("1.0.2.1 aim_vignette table");
        let [(aim_rva, aim_guard), (fast_rva, fast_guard)] = p.guards;
        let [aim_jmp, fast_jmp] = p.jumps();
        let base = 0x1000_0000usize;
        let span = (fast_rva + fast_guard.len()) - aim_rva;
        let make_mem = || {
            let mut m = vec![0x90u8; span];
            m[..aim_guard.len()].copy_from_slice(aim_guard);
            m[fast_rva - aim_rva..fast_rva - aim_rva + fast_guard.len()].copy_from_slice(fast_guard);
            m
        };

        // 1. Mismatched second guard aborts before patching first site.
        let mut bad = make_mem();
        bad[fast_rva - aim_rva] ^= 0xFF;
        let mut writes = 0usize;
        let res = apply_aim_vignette_patches(
            &p,
            base,
            |addr, len| bad[addr - (base + aim_rva)..addr - (base + aim_rva) + len].to_vec(),
            |_, _, _| {
                writes += 1;
                Ok(())
            },
        );
        assert!(res.is_err());
        assert_eq!(writes, 0);

        // 2. Matching guards patch both jne -> jmp cleanly.
        let mem = std::cell::RefCell::new(make_mem());
        let ok = apply_aim_vignette_patches(
            &p,
            base,
            |addr, len| {
                let m = mem.borrow();
                m[addr - (base + aim_rva)..addr - (base + aim_rva) + len].to_vec()
            },
            |addr, old, new| {
                let mut m = mem.borrow_mut();
                let off = addr - (base + aim_rva);
                assert_eq!(&m[off..off + old.len()], old);
                m[off..off + new.len()].copy_from_slice(new);
                Ok(())
            },
        );
        assert_eq!(ok, Ok([aim_jmp, fast_jmp]));
        let mem = mem.into_inner();
        assert_eq!(&mem[aim_jmp - aim_rva..aim_jmp - aim_rva + 2], &[0xEB, 0x27]);
        assert_eq!(&mem[fast_jmp - aim_rva..fast_jmp - aim_rva + 2], &[0xEB, 0x43]);

        // 3. Failure on second patch rolls back the first patch verbatim.
        let orig = make_mem();
        let mem = std::cell::RefCell::new(orig.clone());
        let mut call = 0usize;
        let err = apply_aim_vignette_patches(
            &p,
            base,
            |addr, len| {
                let m = mem.borrow();
                m[addr - (base + aim_rva)..addr - (base + aim_rva) + len].to_vec()
            },
            |addr, old, new| {
                call += 1;
                if call == 2 {
                    return Err("simulated second patch failure".into());
                }
                let mut m = mem.borrow_mut();
                let off = addr - (base + aim_rva);
                assert_eq!(&m[off..off + old.len()], old);
                m[off..off + new.len()].copy_from_slice(new);
                Ok(())
            },
        );
        assert!(err.is_err());
        assert_eq!(call, 3, "first patch + failed second patch + rollback of first patch");
        assert_eq!(mem.into_inner(), orig, "first patch must be restored verbatim on rollback");
    }
}
