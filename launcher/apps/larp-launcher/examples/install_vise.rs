//! Installs or updates VISE in an install from the command line, the way the
//! Mods screen does: `cargo run -p larp-launcher --example install_vise -- <root>`.
//! A `.zip` of a VISE Runner Bundle as a second argument installs from that
//! file instead of downloading.

use std::path::PathBuf;

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let root = PathBuf::from(args.next().ok_or_else(|| anyhow::anyhow!("usage: install_vise <install root> [bundle.zip]"))?);
    let cfg = larp_launcher::store::load_lmb(&root)?;
    let result = match args.next() {
        Some(zip) => larp_launcher::mods::vise::install_vise_from_zip(&root, &PathBuf::from(zip), &cfg)?,
        None => larp_launcher::mods::vise::install_vise_online(&root, &cfg, &larp_launcher::updater::WinHttpClient, None)?,
    };
    println!("{result:#?}");
    Ok(())
}
