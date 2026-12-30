//! Makes the native engine of an install the way the first start does, without starting the game:
//! `cargo run -p larp-launcher --example make_native -- <install folder>`.
use larp_launcher::{native_beside, resolved_root};
use std::path::PathBuf;

fn main() -> anyhow::Result<()> {
    let root = resolved_root(&PathBuf::from(std::env::args_os().nth(1).unwrap_or_else(|| ".".into())))?;
    let start = std::time::Instant::now();
    let made = native_beside::renew(&root, &mut |done, total| println!("step {done} of {total}"))?;
    println!("made: {made}, {:.1} s, starts: {}", start.elapsed().as_secs_f32(), native_beside::expected(&root));
    Ok(())
}
