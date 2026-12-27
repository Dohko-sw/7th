//! The title's G-buffer as DLSS Ray Reconstruction's guides, on the hosted
//! layout.
//!
//! Ray reconstruction denoises with the albedo, normal and specular targets
//! the title draws each frame. `larp_gpu` evaluates it only once those three
//! resources are published (`gbuffer::register_front_door_guides`), and asks
//! its refresh callback before every evaluation; without a publisher it
//! falls back to Super Resolution with the reason "no native guides". The
//! native layout publishes them from `native/reflection_cut.rs`, reading
//! the view globals of the build. This module does the same for the hosted
//! layout, with the globals gated on the build's hash
//! (`larp_game::hooks::RrGuides`): at every refresh it reads the three view
//! records and registers their resources, so a remade G-buffer (a new
//! resolution) is followed at the next evaluation. The reflection cut the
//! native layout builds on the same hooks is not ported: it is off by
//! default upstream since 0.9.1, and ray reconstruction does without it.
//!
//! Published guides are decoded only in a layout the evaluation may trust.
//! The native layout's `record` (`native/upscaler_vtable.rs`) takes them to
//! the read state on the title's list, by the title's own barrier call,
//! right before the dispatch, and tells the dispatch so (`readable`). The
//! hosted layout keeps the title's upscaler object and its FidelityFX
//! dispatch; this module detours the object's `evaluate` entry alone to do
//! the same before the title's code records the dispatch. Without it the
//! evaluation, which never trusts a recorded layout, refuses the guides
//! ("ambiguous plane-0 layout") and ray reconstruction falls back to Super
//! Resolution.

use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};

use larp_gpu::rrdecode::frontdoor as rr;

static BASE: AtomicUsize = AtomicUsize::new(0);
static GUIDES: std::sync::OnceLock<larp_game::hooks::RrGuides> = std::sync::OnceLock::new();

/// Where a view record keeps its kind, its backing texture, and the texture
/// its resource (the layouts `native/reflection_cut.rs` reads).
const VIEW_KIND: usize = 0x13;
const VIEW_TEXTURE: usize = 8;
const TEXTURE_RESOURCE: usize = 0x20;

/// Reads of the title's memory: a pointer-sized word and a byte at an address.
pub(crate) trait TitleMemory {
    fn word(&self, at: usize) -> usize;
    fn byte(&self, at: usize) -> u8;
}

/// The three guide resources from the build's view globals: `None` while a
/// view is missing or of another kind (the G-buffer not made, or remade with
/// another layout), when nothing must be registered.
pub(crate) fn guide_resources(g: &larp_game::hooks::RrGuides, base: usize, mem: &impl TitleMemory) -> Option<[usize; 3]> {
    let mut ids = [0usize; 3];
    for (id, (rva, kind)) in ids.iter_mut().zip([g.albedo, g.normal, g.specular]) {
        let view = mem.word(base + rva);
        if view == 0 || mem.byte(view + VIEW_KIND) != kind {
            return None;
        }
        let texture = mem.word(view + VIEW_TEXTURE);
        if texture == 0 {
            return None;
        }
        *id = mem.word(texture + TEXTURE_RESOURCE);
        if *id == 0 {
            return None;
        }
    }
    Some(ids)
}

struct Live;

// This build's title ABI, as `native/upscaler_vtable.rs` reads it: the
// upscaler object's method table and the title's `evaluate` entry in it
// (slot 12), the render block's context, the context's work and tracking
// bytes, the tracked-resource count, the barrier call, and where a
// dispatch's parameters, a view and a resource keep what the call needs.
const EVALUATE_ENTRY: usize = 0x6300b50 + 12 * 8;
const TITLE_EVALUATE: usize = 0x28ef700;
const BLOCK_CONTEXT: usize = 0x12a8;
const CONTEXT_WORK: usize = 0x121a4;
const CONTEXT_TRACKING: usize = 0x1220c;
const TRACKED_RESOURCES: usize = 0xa943ab8;
const TRANSITION: usize = 0x4dbce00;
const PARAMETERS_DEPTH: usize = 8;
const VIEW_RANGE: usize = 0x18;
const RESOURCE_TRACKED: usize = 0x12;
/// The title's read state for a sampled target.
const READ: u16 = 0x103;

type Evaluate = unsafe extern "system" fn(*mut c_void, *mut c_void, *const u8) -> *mut c_void;
type Transition = unsafe extern "system" fn(usize, u8, usize, *const u8, u16);

static ORIGINAL_EVALUATE: AtomicUsize = AtomicUsize::new(0);

/// Tracked resources are numbered from one; zero is untracked.
pub(crate) fn is_tracked(index: u16, count: u16) -> bool {
    index.wrapping_sub(1) < count
}

/// Takes a view's resource to `state` on the context's list by the title's
/// barrier call; whether the context tracks states (what `readable` means).
unsafe fn transition(base: usize, context: usize, view: usize, state: u16) -> bool {
    if view == 0 {
        return false;
    }
    // SAFETY: the title's records, read as the native layout reads them.
    unsafe {
        let resource = ((view + VIEW_TEXTURE) as *const usize).read_volatile();
        if resource == 0 {
            return false;
        }
        let count = ((base + TRACKED_RESOURCES) as *const u16).read_volatile();
        if !is_tracked(((resource + RESOURCE_TRACKED) as *const u16).read_volatile(), count) {
            return false;
        }
        let tracking = ((context + CONTEXT_TRACKING) as *const u8).read_volatile() == 1;
        ((context + CONTEXT_WORK) as *mut u8).write(1);
        let call: Transition = std::mem::transmute(base + TRANSITION);
        call(context, 0, resource, (view + VIEW_RANGE) as *const u8, state);
        tracking
    }
}

unsafe extern "system" fn evaluate(this: *mut c_void, outputs: *mut c_void, parameters: *const u8) -> *mut c_void {
    // SAFETY: the entry that was in the table, of this slot's type.
    let original: Evaluate = unsafe { std::mem::transmute(ORIGINAL_EVALUATE.load(Ordering::Acquire)) };
    let readable = match (crate::hooks::title_tls_block(), GUIDES.get()) {
        // SAFETY: the title's block and context, as `record` reads them.
        (Some(block), Some(g)) if !parameters.is_null() && larp_gpu::upscaler::reads_guides() => unsafe {
            let base = BASE.load(Ordering::Acquire);
            let context = ((block + BLOCK_CONTEXT) as *const usize).read_volatile();
            let depth = (parameters.add(PARAMETERS_DEPTH) as *const usize).read_unaligned();
            let depth = transition(base, context, depth, READ);
            let [albedo, normal, specular] = [g.albedo, g.normal, g.specular]
                .map(|(rva, _)| transition(base, context, ((base + rva) as *const usize).read_volatile(), READ));
            [albedo, normal, specular, depth]
        },
        _ => [false; 4],
    };
    larp_gpu::upscaler::set_hosted_readable(readable);
    // SAFETY: the title's own entry, with its own arguments.
    let result = unsafe { original(this, outputs, parameters) };
    larp_gpu::upscaler::set_hosted_readable([false; 4]);
    result
}

/// Puts [`evaluate`] in the title's table, before title threads start.
unsafe fn detour_evaluate(base: usize) -> Result<(), String> {
    use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};
    let at = base + EVALUATE_ENTRY;
    let expected = base + TITLE_EVALUATE;
    // SAFETY: a word of the mapped image's data, made writable for the write.
    unsafe {
        let was = (at as *const usize).read_volatile();
        if was != expected {
            return Err(format!("the table holds {was:#x} where the title's evaluate entry title+{TITLE_EVALUATE:#x} was expected"));
        }
        let mut old = 0;
        if VirtualProtect(at as *const c_void, size_of::<usize>(), PAGE_READWRITE, &mut old) == 0 {
            return Err("the table cannot be made writable".to_owned());
        }
        ORIGINAL_EVALUATE.store(was, Ordering::Release);
        (at as *mut usize).write_volatile(evaluate as Evaluate as usize);
        let mut ignored = 0;
        VirtualProtect(at as *const c_void, size_of::<usize>(), old, &mut ignored);
    }
    Ok(())
}

impl TitleMemory for Live {
    fn word(&self, at: usize) -> usize {
        // SAFETY: an address inside the installed image or one of its live
        // view and texture records, read by the refresh callback on the
        // evaluation thread; the records outlive the frame that draws them.
        unsafe { (at as *const usize).read_unaligned() }
    }

    fn byte(&self, at: usize) -> u8 {
        // SAFETY: as above.
        unsafe { (at as *const u8).read_unaligned() }
    }
}

/// `larp_gpu`'s refresh before each evaluation: the guides as the title has
/// them now. `false` leaves this evaluation to Super Resolution.
unsafe fn refresh() -> bool {
    let (Some(g), base) = (GUIDES.get(), BASE.load(Ordering::Acquire)) else {
        return false;
    };
    match guide_resources(g, base, &Live) {
        Some([albedo, normal, specular]) => rr::register_front_door_guides(albedo, normal, specular),
        None => {
            rr::clear_front_door_guides();
            false
        }
    }
}

/// Registers the refresh and the evaluate detour for the build at `blake3_hex`, mapped as `image`.
pub fn install(blake3_hex: &str, image: &larp_loader::LoadedImage) {
    let base = image.base();
    let Some(g) = larp_game::hooks::hooks(blake3_hex).and_then(|h| h.rr_guides) else {
        tracing::info!("rr guides: no G-buffer view globals known for this build; ray reconstruction falls back to Super Resolution");
        return;
    };
    if GUIDES.set(g).is_err() {
        return;
    }
    BASE.store(base, Ordering::Release);
    // SAFETY: `refresh` reads only the image's globals and the records they
    // point to, and the image stays mapped for the process's life.
    unsafe { rr::install_refresh(refresh) };
    tracing::info!(
        albedo = format_args!("title+{:#x}", g.albedo.0),
        "rr guides: the title's G-buffer views are published as ray reconstruction's guides (hosted layout)"
    );
    // Published guides are decoded only in a layout the evaluation may
    // trust: the title's own read barrier, recorded on its list right
    // before the dispatch, as the native layout's `record` does.
    // SAFETY: the image is mapped and no title thread runs yet.
    match unsafe { detour_evaluate(base) } {
        Ok(()) => tracing::info!(
            "rr guides: the title's upscaler evaluate entry is detoured; the guides and the depth are read on the title's list before each dispatch"
        ),
        Err(why) => tracing::warn!(
            why,
            "rr guides: the title's upscaler evaluate entry was not detoured; ray reconstruction has no guide layout it may trust and falls back to Super Resolution"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct Fake(HashMap<usize, usize>, HashMap<usize, u8>);

    impl TitleMemory for Fake {
        fn word(&self, at: usize) -> usize {
            *self.0.get(&at).unwrap_or(&0)
        }
        fn byte(&self, at: usize) -> u8 {
            *self.1.get(&at).unwrap_or(&0)
        }
    }

    fn guides() -> larp_game::hooks::RrGuides {
        larp_game::hooks::RrGuides { albedo: (0x100, 29), normal: (0x108, 28), specular: (0x110, 28) }
    }

    fn memory() -> Fake {
        let base = 0x1_0000;
        let mut words = HashMap::new();
        let mut bytes = HashMap::new();
        for (i, (rva, kind)) in [(0x100, 29u8), (0x108, 28), (0x110, 28)].into_iter().enumerate() {
            let view = 0x5000 + i * 0x40;
            let texture = 0x7000 + i * 0x80;
            words.insert(base + rva, view);
            bytes.insert(view + VIEW_KIND, kind);
            words.insert(view + VIEW_TEXTURE, texture);
            words.insert(texture + TEXTURE_RESOURCE, 0x9000 + i);
        }
        Fake(words, bytes)
    }

    #[test]
    fn tracked_resources_are_numbered_from_one() {
        assert!(!is_tracked(0, 100));
        assert!(is_tracked(1, 100));
        assert!(is_tracked(100, 100));
        assert!(!is_tracked(101, 100));
        assert!(!is_tracked(1, 0));
    }

    #[test]
    fn the_detour_takes_the_twelfth_entry_of_the_title_s_table() {
        assert_eq!(EVALUATE_ENTRY, 0x6300bb0);
        assert_eq!(EVALUATE_ENTRY % 8, 0);
    }

    #[test]
    fn the_guides_are_the_resources_behind_the_three_view_globals() {
        assert_eq!(guide_resources(&guides(), 0x1_0000, &memory()), Some([0x9000, 0x9001, 0x9002]));
    }

    #[test]
    fn a_missing_view_or_one_of_another_kind_publishes_nothing() {
        let mut mem = memory();
        mem.0.insert(0x1_0000 + 0x108, 0);
        assert_eq!(guide_resources(&guides(), 0x1_0000, &mem), None);
        let mut mem = memory();
        mem.1.insert(0x5000 + VIEW_KIND, 28);
        assert_eq!(guide_resources(&guides(), 0x1_0000, &mem), None);
        let mut mem = memory();
        mem.0.insert(0x7080 + TEXTURE_RESOURCE, 0);
        assert_eq!(guide_resources(&guides(), 0x1_0000, &mem), None);
    }
}
