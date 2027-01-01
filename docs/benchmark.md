# The native benchmark: camera flight, scoring, files, launcher, sending

Design written 2026-12-27 for the 7th private build. Companion of
`docs/ingame-ui-v3.md` (the screens). The aim: what the VItals mod does
(`C:\Game\DEV\VItals-src`, MIT, by MistaOmega) built into the engine and the
launcher, so that VItals and VISE are no longer needed to measure a build.
Extended the same day with the per-frame phases, memory and pipeline
figures (section 5.1), the 10-zone route and the send from the
game (section 8): the benchmark is what we use to understand where a
frame's time goes, so it has to say more than an FPS.

## 1. What already exists

- `apps/larp/src/bench_route.rs` (upstream 0.9.0): a scripted camera flight
  driven by `LARP_BENCH_ROUTE=<file>` at startup, running on the title's
  script thread inside the `PLAYER_PED_ID` detour (`native/spawn_spot.rs`),
  with verified 1.0.2.1 native handlers by RVA (camera, clock, weather,
  focus, freeze), phases WaitWorld, Settle, Fly, Done, a Catmull-Rom path
  with monotone eased angles, a cadence clock, takeover and orientation
  watches, and a route text format (`route`, `start`, `settle`, `lead`, `fov`,
  `fixed_dt`, `zone`, `clock`, `weather`, `point`). Its only output is
  `eprintln!` lines and the `qa_remote` page. It never restores the clock or
  the weather and never returns the player to the game cleanly beyond
  releasing the camera.
- A verified route: `apps/larp/src/bench_route/stability_weather_night_v1.route`
  (9 zones, absolute coordinates, 166 s).
- Per-present sampling for the F9 HUD in `crates/larp-gpu/src/overlay/ingame.rs`
  (`frame_presented_with(shown_frames)`, `sample_present`): the present
  interval, the frames shown per present under frame generation, and in
  `drain` the GPU busy share and `larp_core::flight::last_cpu_ms()`.
- Frame facts for VItals in `crates/larp-gpu/src/vitals.rs` (R&D's file; not
  touched by this work): draws, CPU µs, GPU busy µs, dropped draws (pipelines
  not ready), copy µs.
- Native calls by hash through `larp_weather::game::Natives` (used by
  `crates/larp-online`), for commands `bench_route` has no RVA for.

## 2. Files

- Runs live in `<install>\benchmarks\<id>\` where `<id>` is the UTC stamp
  `YYYYMMDD-HHMMSS`: `run.json` (written last, so an unfinished run is never
  listed), `frames.csv`, `rapport.txt` (the French summary the launcher sends).
- Routes: built-in routes are `include_str!` text files in
  `crates/larp-bench/routes/*.route` in the existing route format, each with a
  French display name given by `builtin()` (the route format's `zone <name>`
  is a single ASCII token, so the zone names stay upstream's and
  `route::zone_label` maps them to French: `highway_cars_noon` reads
  `Autoroute sous la pluie`, unknown names read with spaces). The
  built-in route, `leonida-7th-v3` (`Leonida 7th`, 2026-12-31), is 7 scenes of
  10 measured seconds, each loaded behind a full-screen loading screen before
  it is flown (`load 1.0 25`, section 4.0): 7 x 12 s of flight and, on a PC
  that loads quickly, about 6,5 s of loading per scene, so about 2 min 10 s.
  In order:
  `highway_cars_noon` (28 m/s), `downtown_glass_noon`
  (14 m/s), `coast_beach_water_sand` (9 m/s) and `balcony_ferns_foliage` under
  noon rain, `port_harbor_boats` at a clear 5:00 (12 m/s),
  `nightclub_nine1nine_vault` at 22:30 in the rain (9 m/s) and
  `downtown_storm_night` in the 21:30 thunderstorm (14 m/s; it replaces the
  mirrors scene, whose camera stood still). The paths are those of the
  first route (10 scenes, 192 s), which made stutter of its own: 54 and
  108 m/s, time and weather changed in mid-scene, measured from the first
  frame after a jump. `lead 2.0` is new in the route format: the first seconds
  of every zone are flown, not measured, while the camera picks up speed (a
  zone's seconds include them). Runs of the three routes do not compare: their
  `route_hash` differs.
  `LARP_BENCH_ROUTE=<file>` keeps working as before (QA mode: no recording,
  no screens).

## 3. The crate `crates/larp-bench`

Pure logic, no `windows` dependency, `serde` + `serde_json` only, usable by
the engine, the overlay crate and the launcher (`launcher/apps/seventh` adds
it by path `../../../crates/larp-bench`). Modules:

- `route`: the route text parser moved from `bench_route.rs` (the `Route`,
  `Zone`, `ClockEvent`, `WeatherEvent` types, `parse_route`, `joaat_lower`,
  `parse_weather_hash` and their tests; `bench_route.rs` re-exports them),
  plus `pub fn builtin() -> &'static [(&'static str, &'static str)]`
  (French name, text), `zone_label(name)` and `route_hash(text)` (FNV-1a of
  the text without line endings, the `route_hash` of a run).
- `flight`: what the flight and the recorder share: `Hooks` (section 4.1,
  with `Hooks::NONE` for QA mode), `FlightPhase` (`Waiting`, `Loading`,
  `Settling`, `Flying`, `Done`) and `Progress`.
- `load`: when a scene is loaded (`LoadGate`, section 4.0) and what its load
  came to (`LoadReport`, saved as `SceneRun::load`).
- `stats`: `Stats::of`, percentiles, 1 % and 0,1 % lows, `cap()`, `hitches`,
  `microstutters` (handed-over variant only: we have no screen times), as in
  VItals `stats.rs`; `p99(values)` for the CPU and GPU percentiles.
- `real`: joining presents into real frames, as in VItals `real.rs`, with
  `generated: Option<bool>` deciding before the pace heuristics. The engine
  does not need the join: its present sampling sits above the driver's pacer
  (R&D, `NvPresent64.dll`), so every `presented` call is one real frame
  (`generated: Some(false)`) and `shown_frames` only feeds `SceneRun::presents`
  and `fps_shown`. The join stays for files recorded elsewhere.
- `diagnosis`: `Cause` (`Inconnue`, `Shaders en cours de chargement`, `Copies
  mémoire`, `Carte graphique occupée`, `Processeur occupé`, `Attente
  d'affichage`), `Health`, `diagnose`, `suggestion`, `playback`, all texts in
  French (VItals `diagnosis.rs` rules), plus `phase_advice(run)` on the
  phases of section 5.1: more than 2 % of the frames on a missing pipeline
  says the shader cache was not complete (relaunch after the prewarm); a
  present wait that beats the game and submit times and takes over 40 % of
  the CPU side says pacing (V-Sync, limiter, frame generation) holds the
  rate, not the machine; a CPU-bound run (`Bound::Cpu`) says so with its
  game and submit times and says a lower resolution changes nothing; a
  GPU-bound run gets the usual resolution and upscaling advice; a balanced
  run says either side can gain. `diagnose` uses it in place of the
  resolution advice below 29 FPS, for hitches of no clear cause, and after
  the slowest scene of a smooth run; `suggestion` no longer advises a lower
  resolution when the CPU side holds the rate.
- `run`: `Run`, `SceneRun`, `Hitch`, `Microstutter`, `Detail`, `csv`
  (`CSV_HEADER`), `Store` (`latest(limit)`, `save`, `folder(id)`,
  `send_state(id)`, `request_send(id)`), `SCHEMA = 1`, plus `Hardware`,
  `Engine`, `Preset` (section 5), `stamp(unix_secs)`, `larp_env(vars)` (the
  `LARP_*` variables, secrets masked), `fr(v, decimals)` (decimal comma),
  `fr_int(n)` (`9 150`), `phases_of`, `memory_of`, `bound_of`,
  `phases_line_fr`, `memory_line_fr`, the send markers of section 8
  (`send_state_in`, `request_send_in`) and `report_fr(run, older) -> String`.
  Fields are only ever added to these types, never renamed or removed: the
  launcher reads the files.
- `ui`: the fixed-capacity types of `docs/ingame-ui-v3.md` section 7 and
  `impl From<&Run> for RunSummary` (time-bucketing the traces), plus
  `Phases`, `Memory`, `Bound` (`words()` in French), `SendState`, and the
  phase, memory, pipeline and draw fields of `BenchSnapshot`,
  `SceneSummary` and `RunSummary` (`folder`, `sent`).

Where VItals code is ported, the file header says so and `LICENSE-VITALS`
holds the MIT notice. Tests of the ported logic come along.

## 4. Engine flow

### 4.0 The load of a scene

A route with a `load <calm s> <longest s>` line has no settle. For each scene:

1. The loading screen covers the picture; the camera only jumps 0,35 s later.
2. Behind it the camera goes over the scene's whole path in 3 s and back in
   1,5 s, which asks the title for all the scene shows. Back is a flight too:
   a jump would load again.
3. At the start, it waits until the world is calm for the first number of
   seconds: the ground is there, no pipeline is being made or waiting, no
   hitch, and new textures come at under 5 % of the most seen in this load,
   at a rate that stopped falling (at least 60 % of the second before) or is
   under 40 a second. A loaded street always asks for some: 40 to 150 a second
   in run 20261231-112505.
4. The flight starts in that same tick, and the screen fades off while the
   camera picks up speed (`lead`), before anything is measured.

After the second number of seconds it leaves anyway; the run then says how
many scenes left early. Nothing of steps 1 to 3 is in any figure: the recorder
drops these presents, the live strip included. `play.log.err` has a
`bench_route: zone N '...' loaded in ...` line per scene.

Frame generation is held off for the run (`dlssfg::hold`) and given back when
it ends, stops or fails; the run is saved with it off and says so. The one
exception is the run that confirms frame generation as a proposed setting.

`crates/larp-gpu/src/overlay/bench.rs` (new, `pub mod bench` in
`overlay/mod.rs`, re-exported as `larp_gpu::bench`):

```rust
pub fn routes() -> &'static [(&'static str, &'static str)];      // French name, text
pub fn start(route: u8, compare: u8, live_graph: bool, target: u16, preset: larp_bench::run::Preset) -> Result<(), &'static str>;
pub fn pending_proposal() -> Option<Proposal>;                      // section 9
pub fn confirm(done: Vec<Change>, live_graph: bool, preset: Preset) -> Result<(), &'static str>;
pub fn stop();
pub fn snapshot() -> Option<larp_bench::ui::BenchSnapshot>;
pub fn last() -> Option<Box<larp_bench::ui::RunSummary>>;
pub fn compare(run: &RunSummary, compare: u8) -> Option<Box<RunSummary>>;
pub(crate) fn presented(dt_ms: f32, shown_frames: u32, cpu_ms: f32, gpu_busy: Option<f32>, draws: u64, dropped: u64, pso_blocked_us: u64);
```

- `larp-gpu` is a dependency of the engine binary, so the flight is reached
  through a `Driver` of function pointers: `pub struct Driver { start:
  fn(Route, Hooks) -> Result<(), String>, stop: fn(), progress: fn() ->
  Option<Progress> }`, handed over once by `spawn_spot::start_route` with
  `larp_gpu::bench::install_driver(bench_route::driver())`. Without a driver
  `start` says `Le benchmark n'est pas disponible dans ce build`.
  `pub fn set_preset_source(fn() -> Preset)` lets the overlay host give the
  live settings to a run started by `LARP_BENCH_START` (without it the
  preset reads `Réglages en cours`).
- `start` refuses while the pause state is `Loading` or `Frontend`
  (`Chargez une partie avant de lancer le benchmark`), parses the built-in
  route (`Parcours inconnu`, `Le parcours est invalide`), opens the recorder
  and asks the driver; the flight's own refusals read `Un benchmark est déjà
  en cours` and `Le jeu n'est pas prêt : la caméra scriptée n'est pas
  disponible` (the `PLAYER_PED_ID` detour is not bound).
- `presented` is called from `ingame::sample_present` (one line) with the
  present interval, the frames shown per present, `larp_core::flight::last_cpu_ms()`,
  `overlay::perf::busy_share()`, and the running totals of
  `crate::draw::drawn()`, `crate::draw::dropped_total()` and
  `crate::pipeline::make::blocked_us()`, which the recorder differences. It
  reads `progress()` and stores one `Detail` per present while
  `Progress::measuring()` (flying, not settling): `cpu_ms` as given,
  `gpu_ms = dt_ms * busy share` (as the F9 HUD derives it; `None` without a
  share), `draws`, `shader_misses` and `dropped` (dropped draws, the same
  delta) and `pso_blocked_ms` as deltas, `pos` the camera position, the
  latest memory and pipeline sample (below); nothing otherwise. It also
  reads `larp_core::flight::last_frame()`, the newest `FlightFrame` of the
  flight recorder's ring: the host pushes a present's frame
  (`Meter::frame` -> `on_present_end`) right *after* `plain_presented`, so
  at a present the newest frame is the previous present's. The recorder
  remembers which `present_id` ends with the record it just pushed
  (`last_frame_id + 1`) and fills that record's phases (section 5.1) when
  the frame with that id shows up at the next present, or at `zone_ends`
  for the zone's last record; a frame with another id (a seqlock read
  missed one) fills nothing, so a record's phases are either its own or
  absent. The ring is only filled while someone collects: `start` calls
  `larp_core::flight::want_frames(true)` (dumps stay off, see 4.2), `done`
  and `failed` call `want_frames(false)`.
  Every 0,25 s `presented` reads the memory and pipeline sample
  (`Sample::read`: `host.video_memory()` for the VRAM used and budget,
  `host::private_bytes()` for the process's private bytes,
  `pipeline::make::waiting()` and `making_now()`), never per present, and
  rebuilds the `BenchSnapshot` (phase, zone, French zone name, seconds,
  real and shown fps of the last second, the last 8 s of frame times with
  their hitches and microstutters, the phases, pipeline waits and mean
  draws of the last second's records, the sample's VRAM and RAM).
- `zone_ends` scores the zone (`SceneRun::new`, `set_shown`, `camera_held`
  from `Progress::missed`) and prints `bench: zone N '...' scored: ...`
  with the zone's CPU phases, GPU time, bound, frames on missing pipelines
  and memory.
  At `done` the recorder builds the `Run` (section 5) and writes it through
  `Store` from a thread of its own (`larp-bench-save`), the comparison
  (last, best or none, same route only) chosen among the saved runs; then it
  publishes `last()`, the history and the `Done` snapshot. At `failed` it
  keeps nothing and publishes the reason in French (`Benchmark arrêté`,
  `La caméra du benchmark n'a pas pu prendre la main`, `Aucun script du jeu
  n'a répondu : chargez une partie et réessayez`, `Erreur interne du
  benchmark`, else `Benchmark interrompu : <raison>`).
- `LARP_BENCH_START=1` (set by the launcher's "Lancer un benchmark") starts
  the built-in route with recording from `presented` once the pause state is
  `Playing` (the `WaitWorld` phase of `bench_route` then waits for the screen
  to fade in and the player ped), so the player only loads a save. The
  overlay stays usable afterwards (this variable is in the exceptions list
  of `ingame::bench_mode`).

### 4.1 `bench_route.rs` additions

- `pub fn start_runtime(route: Route, hooks: Hooks) -> Result<(), String>`:
  refuses while a run is active (boot route or runtime: `Un benchmark est
  déjà en cours`) or while the `PLAYER_PED_ID` detour is not bound (`Le jeu
  n'est pas prêt : la caméra scriptée n'est pas disponible`), else installs
  the hooks, `State::new(route)`, `ACTIVE` and a `Waiting` progress.
  `spawn_spot::start_route` stores `TITLE_BASE` and installs the driver even
  when no route is active at boot.
- `pub fn stop_runtime()`: raises a flag; the next script tick runs
  `mark_error_with_cleanup(.., "Benchmark arrêté")`, which releases
  everything and fires `hooks.failed("Benchmark arrêté")`.
- `pub struct Hooks { zone_begins: fn(usize, &str), zone_ends: fn(usize),
  done: fn(), failed: fn(&str) }` (`larp_bench::flight`), called from the
  state machine at the Settle→Fly transition (`begin_flight`), at a zone's
  end, at `Done` (`finish_route`) and at every `mark_error` (`failed`, once:
  the hooks are dropped with the run).
- `pub fn progress() -> Option<Progress>` (`phase`, `zone`, `zones`,
  `zone_name`, `seconds_in`, `seconds_total`, `settling`, `pos`, `missed`),
  published after every tick and at every phase change, read by the recorder.
  `pub fn driver() -> larp_gpu::bench::Driver` bundles the three functions.
- Runtime runs only (the QA boot route is unchanged, its exact clock and
  weather sequence is pinned by `spawn_spot` tests): before the first zone's
  conditions, `save_world` reads the clock (`GET_CLOCK_HOURS` /
  `GET_CLOCK_MINUTES` by hash, `larp_weather::game::scan_natives` as
  `crates/larp-online` does) and hides the game HUD with
  `SET_HUD_ENABLED(false)`; at `Done` or on any error, `restore_world` puts
  the clock back (`SET_CLOCK_TIME`, the RVA `bench_route` already has),
  clears the weather (`CLEAR_WEATHER`, `CLEAR_WEATHER_TYPE_PERSIST`) and
  shows the HUD again, then the camera, focus and ped are released as today.
  The 64-bit ids are VItals' (`vitals-asi/src/game.rs`, verified on build
  1.0.2.1); whatever does not resolve is skipped and said in the log
  (`bench_route: natives by hash: ...`). `DISPLAY_HUD` / `DISPLAY_RADAR`
  were not used: no verified ids for this build.
- The QA `eprintln!` lines stay.

### 4.2 `larp_core::flight` additions

The flight recorder (`crates/larp-core/src/flight.rs`) recorded its submit
and phase timestamps and pushed frames into its 64-slot ring only when
`LARP_FLIGHT_RECORDER` was set. The benchmark needs the frames without the
dumps, so the gate became `collecting() = enabled() || FRAMES_WANTED`, with
`pub fn want_frames(on: bool)` to raise the flag and `pub fn last_frame()
-> Option<FlightFrame>` to read the newest slot (seqlock, lock-free, no
allocation). `note_phases_begin`, `note_subrender_task`,
`note_submit_begin`, `note_submit_end` and the ring push in
`on_present_end` test `collecting()`; the dump dispatch still tests
`enabled()`, so nothing is written to the log or a file for a benchmark.
Two per-frame sources stay gated on `enabled()` elsewhere and read 0 in a
benchmark without `LARP_FLIGHT_RECORDER`: the texture drain timer
(`texevents.rs`, `flight::enabled()` or the `diagnostics` feature) and
Bink's env check (`larp-hle` `bink.rs`); `stream_ms` is then mips and
storage waits only.

### The camera's clock and the player's release

The camera is moved from game script ticks. One script thread owns the flight
(it made the camera, which dies with it), but it sleeps through some frames:
23 % of them in the run `20261227-164409`, isolated and unevenly spaced, which
read as stutter although the frame times were those of normal play. Any other
script thread that ticks in a frame before the owner now moves the camera in it
(`Tick::Carrier`); only the owner checks the camera, ends a zone and makes the
next camera. The zone's end line says how many frames were moved that way.

The player is frozen where they stand for the flight. At its end, a stop or a
failure, `Landing` keeps them frozen until the ground around them is loaded
again (10 s at most: the camera may be kilometres away), lets them go, puts
them back if they fell, ends the animation the freeze caught when they are on
foot, and checks for one second that the game reads them free. The log says
`bench_route: player let go` then `player free`.

## 5. The run model

`Run { schema, id, engine: Engine, hardware: Hardware, preset: Preset, route,
route_hash, overall: Stats, scenes: Vec<SceneRun>, notes: Vec<String>,
health, headline, advice, env: BTreeMap<String, String> }`.

- `Engine { name: "7th", version, build_stamp }`: `version` from
  `CARGO_PKG_VERSION`, `build_stamp` the first line of `bin\BUILD.txt` next
  to the executable when present.
- `Hardware { cpu, gpu, driver, vram_mib, ram_mib, width, height, refresh_hz,
  windows }`: CPU brand from `cpuid`, GPU description and driver version from
  the adapter the engine runs on (the engine already logs both at start: reuse
  what it has), RAM from `GlobalMemoryStatusEx`, the back buffer size, the
  display refresh the engine knows, `windows` from `RtlGetVersion`.
- `Preset { name, upscaler, quality, frame_gen, ray_reconstruction, rt,
  path_tracing, resolution_scale, reflex, vsync, cap_fps }`: the labels of the
  live overlay settings (`larp_hle::settings::overlay::OverlaySettings`
  snapshot, French option texts), `name` the preset row's text.
- `SceneRun` as VItals (`name`, `stats`, `fps_shown`, `presents`, `frames`,
  `hitches`, `microstutters`, `camera_held`), plus `zone_index`, and since
  the phases (all `serde(default)`, so older `run.json` still load):
  `phases`, `memory`, `cpu_p99_ms`, `gpu_p99_ms`, `pipelines_missing`,
  `draws_avg`, and `cpu_ms` / `gpu_ms` per real frame (0 when unknown,
  absent when empty), from which `Run::finish` takes the run's true
  percentiles. `Run` carries the same six aggregates: means weighted by
  frames, memory from the first scene's start to the last scene's end with
  the peak over all, `pipelines_missing` summed.
- `notes` in French: frame generation on (`Le score ne compte que les
  images réelles : la génération d'images était active`), window not focused
  (`La fenêtre du jeu n'avait pas le focus pendant n images`), camera held
  (`La caméra n'a pas pu bouger pendant n images (aucun tick de script)`),
  shader misses (`n pipelines manquaient pendant la mesure : relancez pour
  un score propre`), zones missing (`n zones sur m ont été mesurées`).
- `env`: the engine's `LARP_*` environment variables at `Done`, sorted by
  name, for A/B comparisons; a value whose name contains `TOKEN`, `SECRET`,
  `KEY`, `PASSWORD` or `WEBHOOK` is stored as `<masqué>` (`LARP_ONLINE_TOKEN`
  never reaches a file), and so is a folder path, which would name the
  Windows account. Absent from the JSON when empty.
- `frames.csv` columns (`run::CSV_HEADER`, one row per real frame, an
  empty cell where nothing was measured; columns are only appended):
  `scene,frame,at_s,present_interval_ms,real_frame_ms,generated,cpu_ms,
  gpu_ms,draws,shader_misses,pso_blocked_ms,x,y,z,game_ms,submit_ms,
  present_wait_ms,pso_ms,stream_ms,bink_ms,submits,dropped,vram_used_mib,
  ram_mib,pipelines_waiting,pipelines_making,max_submit_ms,fg_state,
  rt_compact,mips_deferred,vram_budget_mib`. `dropped` is the draws dropped
  since the last present for want of a pipeline, the same figure as
  `shader_misses` (kept under its old name). The memory and pipeline
  columns repeat the latest 0,25 s sample.
- `rapport.txt`: the headline, advice, playback and suggestion, the facts
  line, then (when phases were measured) the run's phase line and
  `  Mémoire : VRAM 9,2 -> 10,1 Go (budget 15,6), RAM 10,9 -> 11,2 Go`, one
  line per scene each followed by its indented phase line
  `    CPU 28,6 ms (jeu 12,1 · envoi 9,3 · attente present 4,2) · GPU 21,1
  ms · limité par le CPU · VRAM 9,8 Go (pic 10,1) · 0 image sur pipeline
  manquant · 9 150 draws` (`GPU non mesuré` / `VRAM non mesurée` when
  absent), the comparison with the older run (or why it is impossible:
  another route, resolution or PC), the engine, preset and hardware lines,
  the notes, then `Variables LARP_ : n` and the variables one per line,
  masked as in `env`.

### 5.1 Phases, memory, pipelines

Where a real frame's time went, from the `FlightFrame` that ended with its
present (`larp_core::flight`, QPC ticks turned into ms by the recorder):

- `game_ms`: `prev_present_end -> first_submit_begin`: the title's game,
  scripts, culling and command recording before the first submit.
- `submit_ms`: `first_submit_begin -> last_submit_end`: translation and
  queue work.
- `present_wait_ms`: `present_call -> present_end`: pacing, V-Sync,
  swap-chain waits.
- `cpu_ms`: `prev_present_end -> present_call`, the whole CPU side, taken
  from the same frame when it has one (the value passed to `presented`,
  `last_cpu_ms()`, is stored at present end and so belongs to the previous
  frame); roughly `game + submit + the gap between them and the call`.
- `pso_ms`: `pso_wait_us`, waits on pipelines still being made (the same
  source as `pso_blocked_ms`); `stream_ms`: `tex_drain_us + mips_us +
  ds_wait_us`; `bink_ms`; `submits`, `max_submit_ms`; `fg_state` (packed,
  `larp_core::flight::encode_fg_state`); `rt_compact_count`;
  `mips_deferred`.
- `gpu_ms` stays `dt_ms * busy share` (no per-frame GPU timestamps).

Aggregates (`run::phases_of`, `Phases` in `ui.rs`): the mean of each field
over the frames that have it; `bound` is `Cpu` when `cpu_ms > gpu_ms *
1,1`, `Gpu` when `gpu_ms > cpu_ms * 1,1`, `Balanced` in between, `Unknown`
without a GPU or CPU time. `Memory` (`run::memory_of`): start, end and
peak of the sampled VRAM used and process RAM in MiB, and the VRAM budget.
`pipelines_missing`: frames whose `pso_ms` (or `pso_blocked_ms`) is above
0. `cpu_p99_ms`, `gpu_p99_ms`: `stats::p99` over the known values.
`draws_avg`: the mean of `draws`.

## 6. Launcher

New sidebar tab `Benchmark` (`ph::CHART_LINE`) in `launcher/apps/seventh`:

- Top card: `Lancer un benchmark` (starts the game through `play::start`
  with a `bench: true` flag → `--bench` on the child → `LARP_BENCH_START=1`
  in the plan, logged in `launcher.log`), with the sentence `Le jeu démarre ;
  chargez une partie, le benchmark part tout seul une fois dans le monde et
  dure environ 2 minutes.` Disabled while the game runs.
- `Envoi des résultats` card: the name shown with the runs (`tester_name`),
  if any. No address and no key in the interface.
- The runs list (newest first) read from `benchmarks\*\run.json` through
  `larp_bench::run::Store`, refreshed when the folder changes: one card per
  run with the date, the headline (bad in `theme::BAD`), FPS, 1 % low, 0,1 %
  low, hitches, microstutters, a trace of the whole run (egui painter), the
  engine / preset / hardware lines, whether the run was sent, and the button
  `Ouvrir le dossier`. Nothing is sent from the launcher (section 8).

## 7. Tests and evidence

- `larp-bench`: the ported VItals tests, the route parser tests moved along,
  a `RunSummary` bucketing test, a `report_fr` test; for section 5.1 the
  bound rule and the phase means, memory start/end/peak, the CSV header
  and rows with the new columns, scene and run aggregates with the report
  lines, an old `run.json` without the new fields loading, the send
  markers in a temporary folder, the 10-zone route (names, 15 s each,
  109 s, labels, speeds of play and nothing changed in mid-scene), the phase advice.
- `larp-gpu` `overlay::bench`: the phases of a synthetic `FlightFrame` at
  10 MHz, the one-present lag and the id match, the snapshot's phases and
  sample, summaries with their folder and markers, a sample without a
  host. `larp-core` `flight`: `want_frames` fills the ring without dumps
  and `last_frame` is the newest.
- `bench_route`: its existing tests stay; new tests for `start_runtime`
  refusing a second run and for the hooks firing at zone boundaries (the
  state machine is already tested without the game).
- `larp_bench::send`: the upload protocol against a stub server, the markers,
  a refused key, no server.
- Evidence for the user: one run on the installed build, its `rapport.txt`,
  and the launcher card shown on screen.

## 8. Sending a run

Nothing leaves the machine unless the player accepts at the end of the run:
the results screen asks `Envoyer ce benchmark ?` above one button, `Envoyer à
notre serveur`. The run leaves at once and nothing is asked again. There is no
other way out, neither in the launcher nor for an older run, and no button on
a PC without a server.

`larp_bench::send::Sender::send_run(folder, id)` uses the server and key the
launcher passes (`LARP_BENCH_UPLOAD`, `LARP_BENCH_KEY`): `POST
/bench/upload?machine=&run=&file=` for `run.json`, `frames.csv` and
`rapport.txt`, then `POST /bench/done` with `{"tester","build"}`. The server
keeps the run for the developers and passes it to nobody. Plain HTTP; the key
travels in `X-Bench-Key`.

The machine id is 12 hex digits hashed from the PC name and the GPU. The key
never reaches a log, an error, a marker, a bug report or a screen; `run.json`
masks every variable named like a secret.

A public release carries a second key, which anyone can read in the download.
The server limits it (the online design notes (not published)): it only adds whole benchmarks, 12 a
day from one address, reads nothing and changes nothing already received.

The run's folder keeps the outcome: `envoi-serveur.envoye` (`2026-12-27
10:12:34 UTC`) or `envoi-serveur.refuse` (the French reason).
`RunSummary.sent` reads it back, and `Requested` while the send is in flight.

a private script copies the runs the server keeps to a local folder,
with the read key (the online design notes (not published)).

## 9. Target and proposed settings

The launcher's `Images par seconde visées` picker (none, 30, 40, 60, 90, 120
or 144; 60 by default; `[launcher] bench_target_fps`, passed as
`LARP_BENCH_TARGET_FPS`) sets a target. It says
that the higher it is, the lower the quality on this PC.

A run with a target ends with `Run.proposal`, from `larp_bench::tune::propose`:

- what limits (CPU or GPU, from the measured phases) picks the ladder steps
  that relieve that side, cheapest in quality first;
- each step's saving is an estimate, so the prediction is one too: the next
  run is the proof;
- `scores`: quality (100 minus the cost of every step taken in the session),
  performance (predicted rate over the target), fluidity (1 % low,
  micro-stutters, frame generation, cap);
- under a frame cap that held the rate (at least 85 % of it) the CPU time
  contains the limiter's wait, so the run says nothing about the PC: only the
  cap is proposed, and neither side is blamed;
- a row the menu cannot change on this PC (`Run.locked`) is never proposed;
- a target out of reach is said to be out of reach.

`Appliquer et confirmer` (last run only) applies and saves each change through
the menu's own path, so `lmb.toml` and the launcher show them, then flies the
confirmation run at once. If a change waits for a restart, the settings are
saved and the game says to restart. `Run.session`, `iteration` and `applied`
tie the runs together; a session stops at 6 (`tune::MAX_ITERATIONS`).
