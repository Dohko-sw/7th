//! Compiles `src/guard.c`, the guarded calls into the game (MSVC `__try`), as `larp-weather` does.
//! Only a Windows target runs the game.

fn main() {
    println!("cargo:rerun-if-changed=src/guard.c");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    cc::Build::new().file("src/guard.c").compile("larp_online_guard");
}
