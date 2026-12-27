//! Applies one of the install's presets to its `lmb.toml`, the way the Home
//! screen does: `cargo run -p larp-launcher --example apply_preset -- <root> <preset>`.
//! Run it while no launcher is open on that install: an open launcher keeps
//! its own copy of the settings and would write it back over this one.

use std::path::PathBuf;

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let root = PathBuf::from(
        args.next()
            .ok_or_else(|| anyhow::anyhow!("usage: apply_preset <install root> <preset name>"))?,
    );
    let name = args
        .next()
        .ok_or_else(|| anyhow::anyhow!("usage: apply_preset <install root> <preset name>"))?;
    let presets = larp_launcher::preset_library::discover(&root);
    let preset = larp_launcher::preset_library::find(&presets, &name)
        .cloned()
        .ok_or_else(|| {
            anyhow::anyhow!(
                "no preset named {name}; known: {}",
                presets
                    .iter()
                    .map(|p| p.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })?;
    let mut cfg = larp_launcher::store::load_lmb(&root)?;
    larp_launcher::preset_library::apply(&mut cfg, &preset);
    larp_launcher::store::save_lmb(&root, &cfg, "")?;
    println!("applied {} to {}", preset.name, root.display());
    Ok(())
}
