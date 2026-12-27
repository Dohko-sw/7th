# In-game overlay v3: the F10 panel in the VItals manner, in French, with the benchmark

Design written 2026-12-27 for the 7th private build. It replaces the look of
`docs/ingame-ui-v2.md` (its API, node ids and binding screen stay unless this
document says otherwise). It is the contract between the three implementation
lots: UI (this document), engine benchmark and launcher (`docs/benchmark.md`).

## 1. What changes, what stays

- The F10 panel becomes a **full-height side panel on the left**, opaque, in
  the manner of the VItals menu (its menu is a 660 px panel on the left of a
  1080 design space with a 4 px line on its inner edge, 54 px rows with the
  label left and the value right, an inverted selected row, a dark 56 px
  prompt bar at the bottom with keycaps). Ours sits on the left too, its
  line on the right edge where it meets the game.
- **Everything the player reads is in French**: tab names, every row label,
  blurb and option, footer buttons, toasts, cues, hints, banners, the F9 HUD
  lines, the binding screen (already French), the benchmark screens.
  Proper nouns stay (DLSS, FSR, XeSS, DittoSR, Ray Reconstruction, HDR,
  Reflex, Streamline, NVIDIA). `Off` becomes `Désactivé`, `On` `Activé`,
  `Auto` stays `Auto`.
- Option **order never changes**: `canon.rs` maps option indexes to `lmb.toml`
  tokens, and the host matches by index. Only the text changes.
- The binding screen gains the **mouse sensitivity rows** and **more bindable
  actions** (section 5).
- The native benchmark, started from the launcher, has its own screens (section 6).
- The Classic Menu, the bench mode (`LARP_BENCH_*` variables), `build()`
  never allocating (`tests/no_alloc.rs`), the packet limits, the no-unsafe
  rule of `larp-ingame-ui`, the D3D12 renderer: unchanged.

## 2. Palette and type

The v2 tokens stay (`larp_ui::theme::vd`): surface_0 `080A0E`, surface_1
`0E1118`, surface_2 `161A23`, surface_3 `1E2430`, text `F2F4F8`, text_dim
`9AA3B2`, text_faint `5F6878`, accent `3D8BFF`, accent_dim `1E4C8F`,
focus_ring `7FB4FF`, ok `60CD82`, warn `F0BE50`, bad `F05F5F`, vram `5AAAFF`.
VItals draws on "paper" with a faint grid; we draw on the **backdrop** of the
launcher instead (`paint::backdrop`): a diagonal gradient at 135 degrees from
`0E1420` at the top-left through `0B0F17` to surface_0 at the bottom-right,
fully opaque, and over its top 45 % one soft accent glow (accent at 11 %
fading to nothing downwards). No grid, no line, no pattern: two quads. The
same backdrop is behind the panel, the benchmark live strip, the results and
history screens and the pipeline compilation screen. Type scale unchanged
(40 / 24 / 20 / 17 / 15 / 13 / 12), Inter.

## 3. The panel

Design space 1920x1080, scaled as before; at ultrawide the panel keeps its
width and hugs the left edge.

- Panel: x from 0 to 660, full height, the backdrop of section 2 at 100 %
  (no glass, no blur), a 4 px accent line on its right edge. The game stays
  visible to the right of it; the panel slides in from the left. The F9 HUD
  and the toasts anchored to a corner keep to the game side while it is open;
  the hint and notice toasts centre on the panel, above its prompt bar.
- Header (120 px): "7th" at 64 bold, under it the tab name at 20 text_dim
  ("Graphismes", ...). On the right of the header, the Simple / Avancé
  selector as before.
- Tabs (56 px): the six tabs, 3 px accent underline on the
  active one, scrolled horizontally if they do not fit at 660 px (short
  labels: `Graphismes`, `Affichage`, `Commandes`, `Overlay`, `Labo`, `Succès`).
- Rows: 54 px, label at 20 left (x + 18), value at 17 right (right - 18); the
  focused row fills accent at 100 % with white text (the VItals inversion),
  a toggle is a 44x24 pill, a choice shows `‹ valeur ›`, a slider shows its
  value and a 120 px track. A 3 px scrollbar on the right as in v2.
- Blurb: under the rows list, a 2-line description of the focused row at 15
  text_dim (the v2 blurb card, flattened: no card, a 1 px surface_3 rule above).
- Footer prompt bar: 56 px, surface_2, keycaps (surface_3 plate, 15 bold) then
  the action at 15 text: `Entrée Choisir`, `Échap Fermer`, `Q/E Onglets`,
  `X Annuler`, `M Mode`; with a pad the game's glyphs as before. The three v2
  footer pills (Exporter le réglage, Rapport de bug, Quitter le jeu) move to
  the bottom of the Overlay tab as `Control::Button` rows.
- Toasts: bottom-centre of the panel, as in v2, French.
- Restart banner, conflict card, undo: as in v2, French.

The F9 HUD keeps its v2 geometry; its texts become French (`ips` is not
used: keep `FPS`, write `img` for frame as in `16,7 ms/img`; decimals with a
comma in texts shown to the player).

## 4. French texts

- `Tab::label`: `Graphismes`, `Affichage et HDR`, `Commandes`, `Overlay et
  HUD`, `Expérimental`, `Succès`.
- Every `SettingSpec` of `CATALOG`: `label`, `blurb` (2 lines of at most 64
  characters each), `options`. A translation table in a new file
  `crates/larp-ingame-ui/src/fr.rs` is not wanted: edit the constants in
  place, so the English never ships. Technical option tokens that are also
  names (`DLAA`, `Performance`, `Balanced`...) become `DLAA`, `Performance`,
  `Équilibré`, `Qualité`, `Ultra performance`, `Ultra qualité`.
- `paint.rs`: `EXPORT_LABEL` `Exporter le réglage`, `BUNDLE_LABEL` `Rapport
  de bug (Ctrl+F12)`, `EXIT_GAME_LABEL` `Quitter le jeu`, `CAPTURE_HINT`,
  `restart_banner_lines` (`1 réglage prend effet au redémarrage` / `n
  réglages prennent effet au redémarrage`), `cue_label`, `MENU_KEYS`
  unchanged (`F10`).
- `ToastKind` texts, `LockReason::label`, `held_reason`, `bvh_tier_label`,
  achievement texts (`Succès débloqué`), the `Simple` / `Avancé` selector.
- The test `every_showcase_state_renders_at_1080p` and the goldens are
  regenerated; `truth.rs` and `canon.rs` tests that compare label text are
  updated to the French text, never weakened.

## 5. Binding screen additions

- Two slider rows at the top of the binding screen, before the groups:
  `Sensibilité souris` (0,10 to 5,00, step 0,05, shown `1,00`) and
  `Sensibilité en visée` (0,10 to 3,00, step 0,05). Left/Right or the mouse
  wheel over the row change them; they take effect live and persist
  (`controls.ini` `sensitivity` / `ads_sensitivity`, the existing
  `mouse.rs::set_sensitivity` path and its ADS twin).
- `OverlayHost` gains, with defaults:
  `fn sensitivity(&self, which: Sensitivity) -> Option<f32>` and
  `fn set_sensitivity(&mut self, which: Sensitivity, value: f32) ->
  Result<(), HostError>`; `enum Sensitivity { Look, Aim }` in `host.rs`.
  Node ids `BIND_SENS_BASE = 1320` (+0 look, +1 aim).
- More bindable actions: every key `mouse.rs` reads directly today (the
  `IJKL` camera keys, `1`..`4`, the lean key, `F5`..`F8`, and any other
  `GetAsyncKeyState` on a fixed virtual key outside `CONTROLS` /
  `HIDDEN_BINDS`) becomes a `CONTROLS` entry with a French label and group,
  saved like the others in `[controls.bindings]`. The engine lot of this
  work is in `crates/larp-hle/src/modules/gameinput/mouse.rs` (ours).

## 6. Benchmark screens

The F10 panel has no Benchmark tab and starts no run: a benchmark starts from
the launcher only (`LARP_BENCH_START`), so every run has a fresh session, the
launcher's target and the launcher's list of results. While it flies,
input is held by the overlay (every key and button swallowed except the stop
key), and the **live strip** shows at the bottom of the screen: full width,
196 px, the backdrop of section 2, a 3 px accent line on top; the scene name at 34
bold and the phase line `Zone 3/10 · Plage et océan · 0:42 restant` (or
`démarre dans 3 s` while it settles, `Préparation du parcours…`,
`Enregistrement du résultat…`); a trace of the last 8 s of real frame times
with the 60 / 30 FPS lines, hitches circled in bad with their ms,
microstutters as 2.5 px bad ticks at the base line, and the last second's
CPU (warn) and GPU (vram colour) times as thin levels over it (the snapshot
has no per-point CPU/GPU history, so there is one trace); FPS at 88 bold on
the right with `FPS réels` and `n avec génération d'images` when frame
generation is on; under all of it a row of facts, each left out when its
value is zero or unknown: `CPU 28,6 ms · GPU 21,1 ms · limité par le GPU`,
`VRAM 9,8 / 15,6 Go`, `RAM 10,9 Go`, `pipelines manquants 2`, `9 150
draws`; along the bottom a 4 px progress bar of the whole run (the zones
flown weighted by their lengths from the route text, by count when the text
has none); `Échap Arrêter` in a small prompt bar above the strip, left. With
`Graphique en direct` off only the prompt bar, the scene lines and the
progress bar are drawn (112 px).

When `bench_snapshot` says a run is on and the sheet is closed, the shell opens
the sheet on the strip by itself (`adopted`), and leaving that run's screens
closes the sheet again; a panel that was already open is back on its tab. Alt-tab and the loading
screens of the teleports do not stop a run; only Échap/B do.

When the run ends the **results screen** covers the whole screen, whether
or not the panel was open (the backdrop of section 2), and stays until the
player leaves it. It opens on the **summary**, one centred block, 1040 px wide:

- `54 FPS pour 60 visés` (warn), `Objectif atteint : ...` (ok) or, without a
  target, `n FPS en moyenne`; one sentence saying what limits;
- three figures: the average FPS (with the shown ones when frame generation
  is on), the FPS in the worst moments (1 % low), the big hitches;
- `Réglages proposés`: the FPS to expect, the three scores in percent, one row
  per change (as many as fit, the rest counted), `Appliquer et confirmer` in
  accent. No change: the explanation. No target: where to choose one;
- `Envoyer ce benchmark ?`: `Envoyer sur Discord` and `Envoyer à notre
  serveur` (only for the last run saved, and each only when this PC can reach
  it; a click sends at once, and each reads its own `Envoi…`, `Envoyé…` or
  `échec, réessayer` from `RunSummary::sent`, read back every 0,5 s while a
  send is on the way);
- `Retour` and `Détails`.

The arrows walk the buttons, Enter presses the focused one, and none has the
focus when the screen opens, so a key pressed too soon sends and applies
nothing. `Appliquer et confirmer` is the one button that flies again: the
confirmation run of the proposal.

`Détails` (or Tab) opens everything else, and `Résumé` (or Tab) goes back:
headline at 68 bold (bad when poor), advice and the microstutter
sentence at 25, a row of facts at 60 bold / 21 (`FPS réels`, `FPS avec
génération` when it applies, `1 % low`, `0,1 % low`, `Accrocs`,
`Micro-saccades`); right of the facts (under them when they are too wide,
as one line of text when the scenes need the room) the whole run's
**Phases** block (two stacked bars: the CPU side split game / submit /
present wait with `jeu 14,2 · envoi 6,1 · attente 8,3` under it, the GPU
busy time with the pipeline wait in warn over it, both in ms, the bound word
`limité par le GPU` / `limité par le CPU` / `CPU et GPU à égalité` at the top right)
and **Mémoire** block (`VRAM 9,2 → 9,8 Go · pic 10,1`, a bar against the
budget with the peak as a tick and `15,6 Go` at its end, `RAM 10,2 → 10,9
Go · pic 11,0`); both blocks are left out while the engine fills nothing in.
One row per scene with name, the bound as a small tag (`GPU`, `CPU`,
`équilibré`), `63 FPS, 1 % low 41 · CPU 14,2 ms · GPU 11,1 ms · VRAM 9,8
Go` (the compact part only when the column is wide enough), its trace (the
compared run's trace in text_faint behind it) and its hitch circles; under
the list the picked mark's line, then `Dossier : <folder>` ellipsized. Beside the list, the picked scene's details block (percentiles, slowest frame, frames and seconds,
counts, `Pipelines manquants · draws`, the scene's own Phases and Mémoire
blocks, the hitch list, `PC :`, `Réglages :` with the run's frames and
seconds, `Comparé à :`). Under the scenes, every button of the summary in a row. Up/Down walks the scenes then
the buttons (no wrap), Left/Right picks a mark on a scene or moves between
the buttons, Enter presses the focused button, Échap closes the
sheet (or returns to the panel when it was open). Prompt bar at the bottom as VItals.

Node ids: `BENCH_SCENE_BASE = 1420` (up to 12 scenes), `BENCH_BACK = 1460`,
`BENCH_DETAILS = 1461`, `BENCH_SEND = 1462`, `BENCH_SEND_SERVER = 1463`, `BENCH_APPLY = 1464`,
`BENCH_END = 1470`.

## 7. Host contract for the benchmark

All types come from `crates/larp-bench` (`larp_bench::ui`), fixed capacity,
`Copy` where possible, so that `build()` still never allocates:

```rust
pub const MAX_SCENES: usize = 12;
pub const TRACE_POINTS: usize = 240;   // frame-time buckets of one trace
pub const MAX_HISTORY: usize = 12;
pub const MAX_MARKS: usize = 16;

pub enum BenchPhase { Idle, Waiting, Settling, Flying, Saving, Done, Failed }

pub struct BenchSnapshot {
    pub phase: BenchPhase,
    pub scene: u8, pub scenes: u8,
    pub scene_name: Line<40>,
    pub seconds_in: f32, pub seconds_total: f32,      // of the current scene
    pub fps_real: f32, pub fps_shown: Option<f32>,     // last second
    pub recent: [f32; TRACE_POINTS], pub recent_len: u16, // last 8 s, ms per real frame
    pub recent_hitches: [(u16, f32); MAX_MARKS], pub recent_hitch_len: u8,
    pub recent_micro: [u16; MAX_MARKS], pub recent_micro_len: u8,
    pub error: Line<120>,                               // when Failed
    pub phases: Phases,                                 // over the last second
    pub vram_used_mib: u32, pub vram_budget_mib: u32, pub ram_mib: u32,
    pub pipelines_missing: u16, pub draws: u32,
}

pub enum Bound { Unknown, Cpu, Gpu, Balanced }
pub struct Phases { pub cpu_ms: f32, pub game_ms: f32, pub submit_ms: f32, pub present_wait_ms: f32,
                    pub gpu_ms: f32, pub pso_ms: f32, pub stream_ms: f32, pub bound: Bound }
pub struct Memory { pub vram_start: u32, pub vram_end: u32, pub vram_peak: u32, pub vram_budget: u32,
                    pub ram_start: u32, pub ram_end: u32, pub ram_peak: u32 }   // MiB
pub enum SendState { NotSent, Requested, Sent, Failed }
pub enum SendTarget { Discord, Server }

pub struct SceneSummary {
    pub name: Line<40>, pub fps: f32, pub low_1: f32, pub fps_shown: Option<f32>,
    pub p50_ms: f32, pub p95_ms: f32, pub p99_ms: f32, pub worst_ms: f32,
    pub frames: u32, pub seconds: f32, pub hitches: u16, pub micro: u16,
    pub trace: [f32; TRACE_POINTS],                     // ms, time-bucketed
    pub marks: [Mark; MAX_MARKS], pub mark_len: u8,
    pub phases: Phases, pub memory: Memory, pub pipelines_missing: u16, pub draws: u32,
}
pub struct Mark { pub at_bucket: u16, pub ms: f32, pub kind: MarkKind, pub cause: Cause, pub pos: [f32; 3] }

pub struct RunSummary {
    pub id: Line<16>,                 // 20261227-101200
    pub health: Health, pub headline: Line<120>, pub advice: Line<160>, pub playback: Line<160>,
    pub fps: f32, pub fps_shown: Option<f32>, pub low_1: f32, pub low_01: f32,
    pub hitches: u16, pub micro: u16, pub frames: u32, pub seconds: f32,
    pub engine: Line<40>, pub preset: Line<32>, pub pc: Line<96>,
    pub scenes: [SceneSummary; MAX_SCENES], pub scene_len: u8,
    pub trace: [f32; TRACE_POINTS],
    pub phases: Phases, pub memory: Memory, pub pipelines_missing: u16,
    pub folder: Text<160>,            // where the files are
    pub sent: [SendState; 2],         // by SendTarget
    pub proposal: Option<ProposalView>,  // a run with a target
}
```

A zero or `Unknown` value means the engine has not filled the field in; the
overlay hides the fact, row or block rather than show a zero.

`OverlayHost` gains, with defaults that return `Unsupported` / empty:

```rust
fn bench_routes(&self, out: &mut [Option<Line<32>>; 8]) -> usize;       // French names
fn bench_apply_proposal(&mut self, live_graph: bool) -> Result<bool, HostError>;  // false: saved, restart first
fn bench_stop(&mut self);
fn bench_snapshot(&self) -> Option<BenchSnapshot>;                       // Some while a run is on or just ended
fn bench_last(&self) -> Option<Box<RunSummary>>;                         // called on open and on Done, not in build()
fn bench_compare(&self, run: &RunSummary, compare: u8) -> Option<Box<RunSummary>>;
fn bench_can_send(&self) -> [bool; 2];                                   // by SendTarget
fn bench_request_send(&mut self, target: SendTarget) -> Result<(), HostError>;
```

`Box` allocations happen in the host on `tick()` after a state change, never
in `build()`; the shell keeps the boxes. The shell polls `bench_snapshot`
every tick (a `Copy` under a mutex), so a run the launcher started is picked
up with the sheet closed; `bench_last` is read again on `Done` and, while a
send is requested, every 0,5 s for `sent`.

`bench_request_send` sends the run from the game; the click in the game is the player's consent. The
shell shows `Requested` on `Ok`, `Failed` on `Err`, then whatever
`RunSummary::sent` says once the engine knows more.

The host implementation (`crates/larp-hle/src/settings/overlay.rs`) calls
`larp_gpu::bench::{routes, confirm, stop, snapshot, last, compare,
send_targets, request_send}` whose signatures `docs/benchmark.md` section 4 fixes.
