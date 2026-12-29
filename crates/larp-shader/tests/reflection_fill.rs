//! CS_TemporalResolve1_Alpha (34992f2b65a789a5), glass and water: its fill stores
//! (0, 0, 0) for a texel without a ray, and the filter after it takes those zeros
//! for a hole. The rule of `code.rs` at 0x354 makes a traced ray that came back
//! black count as a sample, so that one lit ray in a dark stretch of glass is no
//! longer spread whole over every pixel around it (uniform squares, five texels
//! wide).
//!
//! Here, not in `src/`, and read from the text of the data file, for the reasons
//! `reflection_cache.rs` gives.

use std::path::Path;

const ALPHA: &str = "0x4a91_3b36_d8c4_f41d"; // 34992f2b65a789a5

/// `(from, to, words)` of the program's rule that starts at `at`.
fn rule(at: &str) -> (usize, usize, Vec<u32>) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/emit/by_hash/code.rs");
    let table = std::fs::read_to_string(path).unwrap();
    let rule = table
        .split("Code {")
        .skip(1)
        .find(|r| r.contains(&format!("fnv: {ALPHA},")) && r.contains(&format!("from: {at},")))
        .unwrap_or_else(|| panic!("no rule of {ALPHA} at {at}"));
    let field = |name: &str| {
        let hex = rule
            .split(name)
            .nth(1)
            .unwrap()
            .split(',')
            .next()
            .unwrap()
            .trim();
        usize::from_str_radix(hex.trim_start_matches("0x"), 16).unwrap()
    };
    // The comments go first: they hold brackets of their own.
    let code: String = rule
        .lines()
        .map(|l| l.split("//").next().unwrap())
        .collect::<Vec<_>>()
        .join("\n");
    let words = code
        .split("words: &[")
        .nth(1)
        .unwrap()
        .split(']')
        .next()
        .unwrap();
    let words = words
        .split(',')
        .map(str::trim)
        .filter(|w| !w.is_empty())
        .map(|w| u32::from_str_radix(&w.trim_start_matches("0x").replace('_', ""), 16).unwrap())
        .collect();
    (field("from: "), field("to: "), words)
}

/// What the rule adds to a texel's green, as the filter's test for a hole sees it.
fn green(ray_word: u32, green: f32, mask: u32) -> f32 {
    green.max(f32::from_bits(!ray_word & mask))
}

#[test]
fn a_traced_black_ray_is_a_sample_and_a_culled_one_a_hole() {
    let (from, to, words) = rule("0x354");
    assert_eq!(
        to - from,
        4 * words.len(),
        "the rule fills its stretch: no word of the title's left in it"
    );

    let mut bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    bytes.extend(0xBF81_0000u32.to_le_bytes()); // s_endpgm
    let insts = larp_shader::gfx10::decode(&bytes).unwrap();
    let text: Vec<String> = insts[..insts.len() - 1]
        .iter()
        .map(|i| i.text(true))
        .collect();
    // VCC is live across the fill (written before it, read at 0x4a8), and EXEC goes back to
    // `s[28:29]` at 0x380: the rule may touch neither.
    assert!(
        text.iter()
            .all(|t| !t.contains("vcc") && !t.contains("exec") && !t.contains("s[28:29]")),
        "{text:?}"
    );
    // The jitter bits are read before the ray word is spent.
    let at = |what: &str| {
        text.iter()
            .position(|t| t.starts_with(what))
            .unwrap_or_else(|| panic!("{what}: {text:?}"))
    };
    assert!(at("v_bfe_u32 v22, v23, 24, 1") < at("v_not_b32 v23, v23"));
    assert!(at("v_bfe_u32 v20, v23, 25, 1") < at("v_not_b32 v23, v23"));
    assert!(at("image_load v[16:18]") < at("v_max_f32 v17, v17, v23"));

    let mask = words[words.iter().position(|&w| w == 0x362E_2EFF).unwrap() + 1];
    let traced = 0x8000_0000 | 0x0012_3456; // type 2 (traced), a direction
    let culled = traced | 0x2000_0000;
    // Black: seen by `v_cmp_lg_f32 0, green` after the fill's scaling by the exposure and the
    // weights (0.5, and a tone curve whose factor is at most 1), and still a normal float.
    let seen = green(traced, 0.0, mask);
    assert!(seen > 0.0 && (seen * 0.5 * 1e-6).is_normal(), "{seen:e}");
    assert!(seen < 1e-12, "{seen:e} is not black");
    assert_eq!(
        green(culled, 0.0, mask),
        0.0,
        "a ray the budget took away stays a hole"
    );
    // Any colour stays as it is.
    for g in [1e-6f32, 0.25, 900.0] {
        assert_eq!(green(traced, g, mask).to_bits(), g.to_bits());
        assert_eq!(green(culled, g, mask).to_bits(), g.to_bits());
    }
}
