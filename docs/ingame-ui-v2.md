# In-game overlay v2: the F10 panel and F9 HUD redone, and a key-binding panel

Design for the 7th fork, 2026-12-27. The maps this rests on: `crates/larp-ui`
(primitives, text, theme, `Painter`), `crates/larp-ui-d3d12` (renderer),
`crates/larp-ingame-ui` (shell, input, paint, settings catalog), glue in
`crates/larp-gpu/src/overlay/ingame.rs`, the settings host
`crates/larp-hle/src/settings/overlay.rs`, the input bridge
`crates/larp-hle/src/modules/gameinput/overlay.rs`, and the binding backend
`crates/larp-hle/src/modules/gameinput/mouse.rs` (`CONTROLS`, `rebind_control`,
`parse_vk`, `vk_name`, `set_capturing_rebind`).

## 1. Goals

1. The F10 Quick Side Panel and the F9 HUD get a new look, in the 7th
   launcher's palette (black, white, blue), with clearer hierarchy and
   larger hit targets. Architecture unchanged: `larp-ui` quads, no images,
   `OverlayShell::build` still allocation-free and inside the packet limits.
2. A key-binding panel reachable from the F10 panel (Controls tab, first
   row "Touches clavier et souris"), that lists every bindable action and
   captures any key: keyboard keys, the five mouse buttons, and the wheel.
3. The Classic Menu, the bench mode and every fallback stay as they are.

## 2. Palette and type (larp-ui `theme.rs`)

Replace the `vd` palette. Values are sRGB; the HDR paths convert as today.

| token | hex | use |
|---|---|---|
| surface_0 | 080A0E | panel glass tint (alpha as today) |
| surface_1 | 0E1118 | cards, rows at rest |
| surface_2 | 161A23 | row hover / focused background |
| surface_3 | 1E2430 | stepper and slider track |
| edge | FFFFFF at 10 % | hairlines |
| text | F2F4F8 | primary text |
| text_dim | 9AA3B2 | secondary text, hints |
| text_faint | 5F6878 | disabled |
| accent | 3D8BFF | focus, toggles on, active tab, knob |
| accent_dim | 1E4C8F | accent at rest (tab underline off state) |
| focus_ring | 7FB4FF | keyboard focus ring |
| ok | 60CD82 | |
| warn | F0BE50 | restart banner, conflicts |
| bad | F05F5F | errors, "unbound" |
| vram | 5AAAFF | HUD VRAM bar |

Type scale (`ty`): 40 title, 24 section, 20 row label, 17 body, 15 hint,
13 caption, 12 keycap. Radii: 14 panel, 10 card, 8 row, 6 keycap. Update the
theme hex assertions (`theme.rs` tests) on purpose.

## 3. F10 panel layout (design space 1920x1080, scaled as today)

- Box: right-docked, width clamp 620..800 design px, full height minus
  24 px margins, radius 14, glass with surface_0 tint, 1 px edge.
- Header (120 px): title "7th" in caption + the tab's name in title size;
  right side a small fps badge (value in body, "fps" caption) and the
  Simple/Avancé segmented control.
- Tabs (56 px): horizontal row of labels, active one in text with a 3 px
  accent underline, inactive in text_dim. Same tabs as today plus the
  Achievements rule.
- Rows (72 px each, 16 px horizontal padding): label in row-label size,
  left; control right-aligned. Hover/focus: surface_2 fill, 2 px focus_ring
  on keyboard focus only. Advanced rows carry a small "AV" caption pill.
  - Toggle: 52x28 pill, knob 22, accent when on, surface_3 when off.
  - Choice: value in body with chevrons as `<` `>` steppers (hit as today).
  - Slider: 200 px track, 4 px high, accent fill, 16 px knob; value text
    right of the track.
  - Button row (new `Control::Button`): label left, a chevron `›` right;
    Enter or click fires `Action::Open(id)`. Used for "Touches clavier et
    souris".
- Blurb under the focused row: hint size in text_dim, as today.
- Footer (64 px): the three buttons as outlined pills (edge stroke, text),
  accent stroke when focused.
- Scrolling: keep `row_scroll`; add a 3 px scrollbar on the right edge
  (surface_3 track, text_dim thumb) when rows overflow.
- Toasts: bottom-center cards, surface_1, 1 px edge, icon-less, 17 px text.

## 4. F9 HUD

- Compact: one card 220x56 in the chosen corner: fps in 24 px, frame time in
  caption beside it, a 2 px health bar under (accent when steady, warn when
  the 1 % low is under half the average).
- Expanded: card 320 px wide, rows: FPS / 1 % low, GPU ms / CPU ms, upscaler
  and frame generation line, VRAM bar (vram colour) with used/budget caption,
  and the pipelines-being-made count when non-zero. Same data as today's
  `hud_details`.
- Classic HUD variants (`classic_hud`, `classic_expanded_hud`) untouched.

## 5. The key-binding panel

### 5.1 In `larp-ingame-ui`

- New `Tab`-less sub-screen: `Screen::Bindings` on the shell (the sheet shows
  either the settings tabs or the bindings screen). Open from the Controls
  tab row `SettingId::OpenBindings` (`Control::Button`), close with Esc or
  the "Retour" footer button, which returns to the Controls tab with the
  focus on that row.
- Content: groups with headers (section size): "À pied", "Conduite", "Vol",
  "Autres" (the hidden binds: melee, confirm, cancel, pause, map). Rows 72
  px: French label left, two keycaps right (primary, secondary), each keycap
  a rounded rect (radius 6, surface_3, text in keycap size, accent stroke
  when focused); an empty slot reads "—". Row blurb: the action's `about`
  text.
- Keyboard and pad: Up/Down move between rows, Left/Right between the two
  slots, Enter or A starts capture for the focused slot, Delete or X clears
  it, Esc or B goes back (or cancels a capture), R or Y with the "Réinit."
  footer button resets the whole table to the current preset. Mouse: click a
  keycap to capture, click the row label to focus.
- Capture state: the keycap shows "…" with an accent stroke, the blurb reads
  "Appuie sur une touche ou un bouton de souris. Échap annule, Suppr
  efface." While capturing, `press_key` and pointer handling route nothing
  else: the first `InputKind::RawKey { vk, down: true }` ends the capture.
  Modifier rule as the classic flow: a modifier alone is taken only when
  released without another key. F10 is ignored during capture (it still
  toggles the sheet).
- After a capture the host answers with the displaced actions, shown as a
  toast "Touche retirée de : X, Y".
- Node ids: the bindings screen uses the free range 1100..1299 (rows) and
  1300..1309 (footer), with the compile-time asserts extended.

### 5.2 New input events (`larp-ingame-ui/src/input.rs`)

```rust
pub enum InputKind {
    // existing variants unchanged, plus:
    /// Any key or mouse button, by virtual-key code, for the capture state
    /// only: VK 0x01..=0x06 are the mouse buttons (0x01 left, 0x02 right,
    /// 0x04 middle, 0x05 X1, 0x06 X2), WHEEL_UP_VK / WHEEL_DOWN_VK the wheel.
    RawKey { vk: u8, down: bool },
    /// A mouse button other than the left one, with its VK, so the sheet can
    /// swallow it while open (the left button stays PointerButton).
    PointerSide { vk: u8, down: bool },
}
pub const WHEEL_UP_VK: u8 = 0x0E;
pub const WHEEL_DOWN_VK: u8 = 0x0F;
```

`OverlayShell::capturing() -> bool` tells the bridge when to send `RawKey`
events (it sends them only then). `RawKey` with `down: false` is used for
the modifier rule.

### 5.3 Host trait (`larp-ingame-ui/src/host.rs`), all defaulted

```rust
pub const MAX_BINDING_ROWS: usize = 56;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindGroup { OnFoot, Driving, Flight, Other }

#[derive(Clone, Copy, Debug)]
pub struct BindingRow {
    pub index: u16,          // stable index into the host's table
    pub group: BindGroup,
    pub label: Line<40>,     // French label
    pub about: Line<120>,
    pub keys: [Line<16>; 2], // key names as shown ("Souris 4", "Molette haut", "—")
    pub single: bool,        // only one slot (SINGLE_KEY_CONTROLS)
}

pub trait OverlayHost {
    // existing methods unchanged, plus:
    fn binding_rows(&self, out: &mut [Option<BindingRow>; MAX_BINDING_ROWS]) -> usize { 0 }
    /// Binds `vk` to slot `slot` (0 or 1) of row `index`; returns the labels of
    /// the actions that lost that key, for the toast.
    fn rebind(&mut self, index: u16, slot: u8, vk: u8) -> Result<Line<120>, HostError> { Err(HostError::Unsupported) }
    fn clear_binding(&mut self, index: u16, slot: u8) -> Result<(), HostError> { Err(HostError::Unsupported) }
    fn reset_bindings(&mut self) -> Result<(), HostError> { Err(HostError::Unsupported) }
    /// The display name of a VK, in French ("Souris 1", "Molette bas", "Espace", "Maj gauche", "F5", "A").
    fn key_label(&self, vk: u8, out: &mut Line<16>) { /* default: "0xNN" */ }
    /// Capture on/off: the host stops feeding the title and lets mouse buttons through as RawKey.
    fn set_capture(&mut self, on: bool) {}
}
```

`HostError` gets an `Unsupported` variant. `RecordingHost` and the test hosts
compile unchanged thanks to the defaults; the showcase gains a bindings
state.

### 5.4 Engine side (`larp-hle`)

- `mouse.rs`: wheel pseudo-VKs `WHEEL_UP_VK = 0x0E`, `WHEEL_DOWN_VK = 0x0F`
  with names `WheelUp` / `WheelDown` in `parse_vk` / `vk_name`; a wheel
  notch latches the pseudo-key as held for the next poll (taps stretch it
  to 100 ms as other short taps); the built-in wheel -> D-pad Left/Right
  behaviour applies only when neither wheel key is bound to an action.
- Left or right button bound to an action no longer fires the default RT /
  LT as well (same rule as the middle and X buttons today: "unless
  claimed"). `move_*`, and `aim_key` / `shoot_key` while driving, accept a
  mouse button (consult `bound_vk_held`, not only the keyboard).
- Capture: `set_capturing_rebind(true)` makes the window procedure record
  every mouse button (left and right included) and wheel notch into the
  rebind slot, swallowing them; the bridge polls `GetAsyncKeyState` for VK
  0x01..=0x06 during capture (they are excluded from `host::keys()`), and
  forwards keyboard VKs as `RawKey`. Esc, Delete and F10 keep their roles.
- `rebind_control_slot(key, slot, vk) -> Vec<&'static str>` (displaced
  labels) next to `rebind_control`; `clear_control_slot`. Comma lists stay
  the storage; `SINGLE_KEY_CONTROLS` rows expose one slot.
- Right, middle and X button messages are swallowed while the sheet is open
  (today only the left button and wheel are).
- `settings/overlay.rs`: implement the new host methods on `OverlaySettings`;
  French labels for the actions in a static table keyed by `ControlMeta.key`
  (fallback: the English label); `key_label` in French for the common keys,
  `vk_name` otherwise.
- `gameinput/overlay.rs` bridge: `PointerSide` for buttons 2..6 while open,
  `RawKey` while `shell.capturing()`.

### 5.5 Persistence

Unchanged: `mutate_and_save` writes `[controls.bindings]` in `lmb.toml`,
marks the preset `custom`, and the launcher re-reads the file when the game
exits. The 7th launcher's Settings tab keeps its preset row; a launcher-side
binding editor is a later step (`LmbConfig::set_control_binding` exists).

## 6. Tests

- larp-ui: theme hex assertions, goldens regenerated on purpose.
- larp-ingame-ui: packet limits at 4K for every state including the bindings
  screen and a capture in progress; no_alloc; contrast tests for the new
  palette; input tests for capture (RawKey ends it, Esc cancels, Delete
  clears, modifier rule); a showcase state for the bindings screen.
- larp-hle: `parse_vk`/`vk_name` round trip for WheelUp/WheelDown and the
  mouse buttons; wheel latch produces a 100 ms press; Mouse1 bound to jump
  no longer fires RT; move_up on Mouse4 moves the stick; capture records
  left and right clicks and a wheel notch; slot rebind keeps the other slot
  and returns displaced labels; the existing rebind tests still pass.

## 7. Out of scope (noted for later)

Translating the 207 settings rows, on-screen prompts following a rebind
(`prompts::use_bound_keys` is boot-time), layout-aware (AZERTY) key labels,
a binding editor in the launcher, binding the hard-coded keys (IJKL, 1-4,
Shift lean, F5-F8).
