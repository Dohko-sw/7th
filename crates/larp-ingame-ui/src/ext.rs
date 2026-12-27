//! An extension painted in the overlay's pass: the online client's badge, chat and name tags
//! (`larp-online`), registered by the engine at start. While the extension is active the shell is
//! never idle, so a packet is built every frame and the extension's quads go in the top slot after
//! the toasts.

use std::sync::OnceLock;

use larp_ui::views::Painter;

struct Ext {
    active: fn() -> bool,
    paint: fn(&mut Painter),
}

static EXT: OnceLock<Ext> = OnceLock::new();

/// Registers the extension: `active` says whether it has anything to draw, `paint` draws it
/// (screen origin, inside an open slot). Once; a second registration is ignored.
pub fn register(active: fn() -> bool, paint: fn(&mut Painter)) -> bool {
    EXT.set(Ext { active, paint }).is_ok()
}

/// Whether a registered extension wants to draw this frame.
pub fn active() -> bool {
    EXT.get().is_some_and(|e| (e.active)())
}

/// The extension's painter, when it is active.
pub(crate) fn painter() -> Option<fn(&mut Painter)> {
    EXT.get().filter(|e| (e.active)()).map(|e| e.paint)
}
