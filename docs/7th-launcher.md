# 7th launcher

The private fork's launcher: a new interface on the existing `larp-launcher`
library, built as `launcher/apps/seventh` (package `seventh-launcher`, binary
`7th-launcher.exe`). The old interface stays in the tree as the
`larp-launcher-legacy` binary of `launcher/apps/larp-launcher`; its library is
what the new launcher calls.

## Why a new interface and not a new launcher

The engine contract is small and the library already implements it:

| Need | Library call |
|---|---|
| find the title | `discover::game(root, &discover::steam_roots(), &discover::xbox_roots())` |
| verify `bin\7th.exe` and read its version | `discover::verify(root)` |
| hardware facts (GPU, VRAM, monitors, driver) | `discover::hardware()`, spawned as `7th-launcher.exe --hardware-json` by the play step |
| read and save `lmb.toml` with journal and snapshots | `store::load_lmb`, `store::save_lmb`, `store::list_snapshots`, `store::restore` |
| check a launch is possible | `launch::preflight(root, &hardware)` |
| start the game and wait for it | `launch::play_with_options(root, facts, profile, force_v3)`, run in a child `7th-launcher.exe --play --hardware <json>` |
| launch progress | `launch::read_prewarm_progress(root)` (`logs/prewarm-progress.json`) |
| crash meaning | `preflight::decode_crash(code, root)` |
| presets | `preset_library::discover`, `preset_library::apply`, `presets::detect_active_preset` |
| every setting with its type, choices and tab | `larp_settings_core::registry::REGISTRY` |

What the new interface drops, on purpose: updates from upstream (it has its
own, see "Updates"), the v0.6 migration, the mod and VISE manager, offline
achievements, Steam shortcuts, the in-house soft-rendered UI toolkit
(`larp-ui`, `larp-ui-d3d12`) and its Win32 window. None of it is deleted; it
is simply not linked from the new binary.

## Stack

`eframe` 0.38 with the `glow` backend (OpenGL through `glutin`), default
fonts, `links`. Chosen over the in-house toolkit because its widgets exist
(combo boxes, sliders, scroll areas, text edits, plotting through the
painter) and over `wgpu` because it compiles in a fraction of the time and the
launcher draws a few hundred rectangles. `rfd` for the folder picker.

## Screens

- **Jouer**: game folder (detected or picked), engine version and CPU variant,
  hardware line, preset picker, the Play button, launch progress (phase and
  shader prewarm fraction), the outcome after the game closes (clean exit,
  crash diagnosis with its summary, or the last error line of
  `logs/play.log.err`), and the shader cache line: its state for the installed
  engine (never prepared, prepared for this `bin\7th.exe`, or prepared for an
  earlier build) with the "Préparer le cache" button. That button runs the
  play child with `--preload` (`launch::play_with_mode`, `launch::preload_vars`:
  `LARP_PRELOAD=1`, `LARP_PREWARM_TIER=full`): the engine translates the
  shaders and makes every pipeline earlier runs listed, saves the list and the
  blobs, and leaves before the title takes input; the launcher window stays in
  front and shows the counter. The run is recorded in `logs/cache-prepare.json`
  with the engine's size and modification time, which is how a new build is
  told from the one the cache was prepared for.
- **Réglages**: every `REGISTRY` setting, grouped by its registry tab
  (Graphics, Display and HDR, Controls, Overlay and HUD, Experimental,
  Pre-launch), each drawn from its `Kind`: Bool as a toggle, Enum as a combo,
  IntRange as a slider, FloatStep as a combo, Text as a text field. Writes go
  through `LmbConfig::edit_document` and `LmbDoc::set` with the textual
  value, which is what the old launcher does: the shared migration normalizes
  the on-disk type. A filter box searches labels and keys. The raw-block
  registry (direct title settings-block writes) is not exposed in this
  version.
- **Performance**: the fork's CPU and VRAM knobs as `[overrides]` entries
  (see `docs/dohko-changes.md`), each with its default and a "défaut" state
  that removes the key, plus free-form extra overrides. Saving writes the
  same `lmb.toml` as the Réglages screen.
- **New engine**: made from the player's own game before the first start (`native_beside.rs`), with a
  switch in Réglages, Démarrage et labo. See `docs/dohko-changes.md`.
- **Benchmark**: the native benchmark's launcher side (`docs/benchmark.md`,
  section 6), described in its own section below.
- **Logs**: tail of `logs/play.log.err` with a level filter, the parsed
  `vram_minute_summary` and `cpu_minute_summary` lines as two sparklines
  (card memory in use and cores busy, per minute) and the last minute's
  details (spare released, top threads). Refreshes every second while the
  game runs or the tab is shown.
- **Outils**: open the install, logs and game folders, open `lmb.toml`, run
  `bin\7th.exe zip-logs`, list and restore settings snapshots.

## First-launch configuration (2026-12-27)

`src/setup.rs`, drawn alone in the window until it is over. Three steps:

1. **The game folder.** Proposes what `discover::game` found; takes a folder or
   the `.exe`. `check_game` wants an executable and at least one of
   `discover::GAME_FILES` beside it, and lists the missing ones.
2. **Saves.** Lists `saves::discover_save_sources`, or takes a `data` or
   `saves` folder or a `.zip`. `looks_like_saves` refuses an unrelated folder,
   because `saves::import_saves` takes everything in it. The import backs up
   saves already in this install and leaves the source alone.
3. **Shaders.** Recommends the `--preload` run ("Préparer maintenant").

`[launcher] first_run_done` in `lmb.toml`: absent and no `[meta] game_dir`, the
screen shows; `false`, it was left half-way and shows again; `true`, never
again. An install that already named its game folder is not asked. Outils,
"Refaire la configuration", opens it on demand.

## "Touches" screen (2026-12-27)

`keys.rs`, over `larp_settings_core::controls`: the same actions, French
labels, groups, key names and one-action-per-context rule as the F10 panel,
from one source file both programs compile. Profile (Moderne, Vodka,
Classique, Personnalisé), the two mouse sensitivities, a search field, and two
key plates per action: a click listens for the next key, mouse button or wheel
notch; Esc cancels, Suppr empties the slot. Every change is written to
`lmb.toml` at once. While the game runs the page only says to use F10.

The keys are also kept outside the install, in
`%LOCALAPPDATA%\7th\touches.toml` (`[controls]` only), written whenever the
launcher loads or saves the settings and when the game closes. A new install
folder starts from that copy, and `Reprendre mes touches` brings it back. A
preset never replaces custom keys in the copy.

## Updates (2026-12-27)

`update.rs`, over `larp_launcher::updater`. At start and every two hours the
launcher reads the releases of `Dohko-sw/7th` on GitHub (`[updates]
check_on_startup`, on by default; nothing about the PC is sent). A newer one
opens a window with its notes: `Installer`, `Plus tard` or `Ignorer cette
version`. Nothing is downloaded before `Installer`.

- The archive is the `7th-<version>-windows-x64.zip` of the release; source and
  symbol archives are never taken. Every address must be under this project's
  downloads, and the file must match the release's `SHA256SUMS.txt`.
- Files are staged, swapped with a backup and put back if anything fails.
  `lmb.toml`, `data`, saves, `mods`, `logs`, `benchmarks` and the caches are
  never touched. The game must be closed.
- The launcher then restarts; a cut update is finished or undone at the next
  start (`--finish-update` is that helper's own argument).
- The private build (`online` feature) only links to the release.
- `cargo test -p seventh-launcher real_release -- --ignored` installs the
  published release over a fake older install.

## Online mode in a public build (2026-12-28)

The published zip is the story mode alone: its engine is built without the
`online` feature of `larp`, and it has no phone page. The "En ligne" screen
offers to turn the mode on (`src/pack.rs`):

- "Activer" downloads `online-<version>-windows-x64.zip` from the release of
  the installed version, checks it against `SHA256SUMS.txt` and puts it in place
  through the updater. It holds `bin/7th.exe` with the online client,
  `bin/phone/` and `bin/online.json` (version, SHA-256 of the engine, files).
- The engine keeps its name, so the driver profile, the caches and every check
  of a running game stay the same. The story engine waits in `story-engine/`.
- `pack::state` reads the files: `Off`, `On`, or `Stale` when they are of
  another version (an update of 7th puts a story engine back). Stale files are
  fetched again by themselves once per start; joining waits for them.
- "Désactiver" puts the story engine back and removes the files.
- `--play --online` is refused unless the state is `On`.

The server's address, certificate and invite come from the environment at build
time (`SEVENTH_ONLINE_API`, `_SERVER`, `_CERT`, `_INVITE`), never from the
source; a launcher built without them says it has no server. The address fields
are only in the private build (`--features online`), whose engine always has the
online client and which is not updated from GitHub.

`tools/release/online_pack.py` makes the archive;
`cargo test -p seventh-launcher real_pack -- --ignored` installs the published
one in a temporary folder.

## "En ligne" screen (redone 2026-12-28)

`src/online.rs` asks the server and does what is clicked; `src/world.rs` draws.

- **The character**: their photo, name, level (the game's own emblem,
  `seventh_proto::emblem`, painted by `src/emblem.rs`), money and time played.
  The one played last, or the one clicked among the account's five places. With
  none yet: "Crée ton premier personnage". Characters are made in the game only.
- **The photo** is taken by the game (the online design notes (not published), "The photo") and read
  from `<root>\online\photos`, the newest `<id>-<look>.png`; it never leaves
  this machine.
- **Nouveautés**: `GET /news`, written on the server, no launcher update needed.
- **The server's line** at the top: players, places and ping. Four probes on
  background threads every 20 s while the tab is shown and no game runs:
  `GET /status`, a UDP INFO round trip, `GET /news`, `GET /api/characters`.
  The gear (address) is in the private build only.
- **Nobody logged in** (`src/signin.rs`): two forms on the same card.
  "Connexion": pseudo, mot de passe, "Se connecter" (`POST /api/login`).
  "Créer un compte": the password twice, the server's rules under each field as
  one types, "Créer mon compte" (`POST /api/register`). Going from one to the
  other keeps the pseudo and wipes the passwords; so do a login that worked and
  another tab. The eye shows a password; Enter sends, or goes to the field that
  is not right yet. The token is kept, so one stays logged in; a 401 forgets it
  ("Session expirée"). The passwords are never kept nor logged.

`SEVENTH_SHOT=<file.png>` makes a debug build save a picture of this screen and
close (`src/shot.rs`); `SEVENTH_SHOT_FORM`, `_TYPED`, `_SHOWN` and `_SEND`, there,
choose a form, fill it and send it.

- **GO, LANCER**: enabled when a token is saved, the server
  answered and the engine is ready. `App::start_online` mirrors `start_game`
  and spawns the play child with `--online <json>` (an `OnlineLaunch`:
  `server`, `token_hex`, `data_dir`, `fresh`, `character`). The child
  (`launch::play_online_with_options`) seeds `<root>\data-online` from
  `<root>\data` once (everything but `SARC*`, `temp` and `*.inuse`;
  `launch::seed_online_data`) and adds to `plan.vars`: `LARP_ONLINE=1`,
  `LARP_ONLINE_SERVER`, `LARP_ONLINE_TOKEN`,
  `LARP_DATA_DIR=<root>\data-online`, `LARP_NO_MODS=1`, `LARP_ONLINE_PHOTOS`,
  `LARP_ONLINE_CHARACTER`.
  The token is never written to `launcher.log`, `session.json` or the
  progress file; `zip-logs` never takes `lmb.toml`, where it is kept.

Every HTTP and UDP call runs on its own thread and answers through an mpsc
channel the panel drains each frame: the window never waits on the network.
Errors show in red above the button.

`[online]` in `lmb.toml` (read and written through the document API, kept as
an unknown section by `LmbConfig`): `api` (default `http://127.0.0.1:7790`),
`server` (default `127.0.0.1:7790`), `login`, `token`. Defaults are not written. Note that the
settings journal (`settings-backup/*`) snapshots `lmb.toml` before each save,
so a saved token also lives in those snapshots until they are pruned.

## DLSS 5 Neural Rendering (2026-12-28)

The engine runs it by itself (`crates/larp-gpu/src/nr.rs`); it only lacks NVIDIA's file,
`nvngx_dlssnr.dll`. NVIDIA offers no download of it (its public Streamline and DLSS kits do not
have it): it comes with the games that use DLSS 5. So turning the setting on makes the launcher
look for it in the Steam, Xbox and Epic games of the PC (`apps/larp-launcher/src/dlss5.rs`), take
the newest that still bears NVIDIA's signature, and copy it to `bin/dlssnr/standard/`, the only
folder the engine reads on every card while the build is "Auto". Nothing is fetched from the
internet, no copy is in the repository or the downloads, and a file changed to run on other cards
is refused. Where no game has it, the screen says so and lets the player pick one. The folder is
left alone by updates. `cargo test -p larp-launcher dlss5 -- --include-ignored` also looks through
the games of this PC.

## "Benchmark" screen (2026-12-27)

`src/bench.rs`, the launcher lot of `docs/benchmark.md` (section 6). The
sidebar tab `Benchmark` (`ph::CHART_LINE`) sits between Performance and
Logs. Everything is in French, in the house cards.

- **Lancer un benchmark**: the story launch with one more flag.
  `play::start(root, hw, None, false, bench: true)` adds `--bench` to the
  play child; `main.rs` parses it into `Cli::Play { bench }` and calls
  `launch::play_with_flags`, which is `play_with_mode` plus the flag: when
  set it inserts `launch::bench_vars` (`LARP_BENCH_START=1`) into the plan's
  variables and writes `benchmark run: LARP_BENCH_START=1 ...` to
  `logs/launcher.log`. The engine then flies its built-in route with
  recording as soon as the player is in the world. The button is disabled
  while a launch is alive or the engine and hardware are not verified; the
  launch phase line reads `Benchmark : ...` for this kind of run.
- **Images par seconde visées**: a segmented picker (none, then
  `larp_bench::tune::TARGETS`), `[launcher] bench_target_fps`, passed to the
  game as `LARP_BENCH_TARGET_FPS` (`docs/benchmark.md`, section 9). A run
  with a target shows its `Réglages proposés` in its card: three scores in
  percent, the changes and why. They are applied from the game; the launcher
  reads `lmb.toml` again when the game closes.
- **Envoi des résultats**: the tester's name
  (`tester_name`). The interface never mentions an address or a key; when
  this PC has neither a server nor an address, it says that sending is
  unavailable. A public release may be compiled with a server and a limited
  upload key (`SEVENTH_BENCH_SERVER`, `SEVENTH_BENCH_KEY` at build time, never
  in the source). `[launcher] bench_server` and `bench_key` name the 7th server
  that keeps the runs; they are set by hand, `bench_key` is redacted in
  `launcher.log` and in bug reports.
- **Résultats**: `<root>\benchmarks\*\run.json` (only finished runs have one)
  read with serde into `larp_bench::run::Run`, newest id first. The folder is
  polled every 2 s (the set of run folders and their `run.json` mtimes), so a
  run written while the game runs shows up by itself. One card per run: the
  date from the id (`20261227-101200` shows as `2026-12-27 10:12 UTC`), a
  health pill and the headline (`theme::BAD` when poor, `theme::WARN` when
  fair), tiles for FPS, 1 % low, 0,1 % low, accrocs, micro-saccades, p99 and
  duration, the trace of the whole run drawn with the painter (each pixel
  column keeps the slowest frame of its slice of time, guide lines at 60 and
  30 FPS, scene names and boundaries, hitches as red dots), the engine,
  settings and PC lines, the notes, and the button `Ouvrir le dossier`
  (Explorer, through `tools::open`). A run the player sent says so. Nothing
  is sent from the launcher: the game asks at the end of the run.
- **Phases, Mémoire and the scene table** (2026-12-27): `Run` and
  `SceneRun` carry `phases: Phases`, `memory: Memory`, `cpu_p99_ms`,
  `gpu_p99_ms`, `pipelines_missing` and `draws_avg` (serde defaults, so a
  `run.json` from before them loads with zeros). `bench::Extra` reads them
  the same way for the run and for each scene (`Details::of_run`); the
  `has_phases` / `has_memory` checks tell a measurement from an old file,
  which shows `n/d`. Under the trace, two columns: **Phases** (a CPU bar
  split into jeu / soumission / attente present, a GPU busy bar on the
  same ms scale, the pipelines and streaming ms, the bound pill `limité par
  le CPU` / `limité par le GPU` / `équilibré`, the p99 of each side) and
  **Mémoire** (VRAM start -> end with the peak over the budget as a bar,
  `BAD_MUTED` when the peak goes over it; the RAM line). Then one row per
  scene: FPS, 1 % low, p99, CPU, GPU, VRAM pic, pipelines manquants, the
  bound tag.
- **Comparaison**: a check box on every card picks a run for the
  side-by-side (two at most, the oldest pick leaves). With two picked a
  `Comparaison` card sits above the list: `Ensemble`, then each scene of A
  with B's scene of the same name (or index), three rows each (A, B,
  écart = B moins A) over FPS, 1 % low, p99, CPU, GPU and VRAM pic.
  `bench::delta_label` signs the delta and says which side is better (FPS
  and 1 % low higher, the rest lower): better in `ACCENT`, worse in
  `theme::BAD_MUTED`, same or unmeasured in `MUTED`. `Run::mismatch`
  (another route, resolution or PC) is shown as a warning line.
- **No dialog after a run**: the game's results screen offers both sends and a
  click there is enough (`docs/benchmark.md`, section 8).
- **Background polling**: `app.rs` calls `bench.tick` then
  `ctx.request_repaint_after(bench.wakeup())`: the time to the next poll
  (at most `POLL`, 2 s), 200 ms while a send runs.
- **The message and the send** are `larp_bench::message` and
  `larp_bench::send`, the same as the game's (`docs/benchmark.md`, section 8).
  The launcher brings the HTTPS post (`ureq`), on a thread. The run's card
  reads the marker the send leaves.

Unit tests cover the URL check, the `[launcher]` toggle round trip, the run
loader (ordering, unfinished folders skipped, traces and scene starts, the
markers in the signature, an old `run.json`), the delta labels, and the offer
(once per run, nothing sent before the click).

## "Mods" screen (2026-12-26)

`src/mods.rs`. Replaces the sidebar's info block. Three cards: the
`clean_launch` switch; VISE (status from `inventory::scan`, latest release
from `vise::check_latest_vise` on a thread, `vise::install_vise_online` with
its `AtomicUsize` progress, `toggle_vise_master`, `rollback_vise`); the
installed entries (`toggle_mod`, `remove_mod` with a confirm click, a file
picker copying a `.dll`/`.asi` into `mods\`, open folder, rescan). All disk
and network work goes through the `larp-launcher` library; the screen only
draws and dispatches.

## Process model

The window process never runs the engine itself. Play saves pending edits,
calls `launch::preflight`, deletes the progress file and spawns
`7th-launcher.exe --play --hardware <json>` with `LMB_LAUNCHER_PARENT=1`,
exactly like the old `window.rs` handoff. The child runs
`launch::play_with_options`, which starts `bin\7th.exe run ...` and waits; the
window polls the child every 125 ms and reads the progress file. When the
child exits, settings are reloaded through `store::reload_after_game`.

`--hardware-json` prints `discover::hardware()` as JSON; the play step spawns
it to probe hardware in a process that can die without taking the game down.

## Files

- `src/main.rs`: command line (`--hardware-json`, `--play [--profile NAME]
  [--hardware JSON] [--force-v3] [--online JSON] [--preload] [--bench]`, else
  the window), root = the exe's folder, error box.
- `src/app.rs`: the `App` state, background jobs (hardware, verify, child
  process), tabs and the top bar.
- `src/play.rs`: launch state machine and outcome.
- `src/online.rs`: the HTTP and UDP client of the online mode, the `[online]`
  settings; `src/world.rs`: its screen; `src/emblem.rs`: the level's emblem.
- `src/setup.rs`: the first-launch configuration.
- `src/settings.rs`: the registry-driven settings screen.
- `src/perf.rs`: knob table and the Performance screen.
- `src/bench.rs`: the Benchmark screen and the run reader.
- `src/logs.rs`: log tail, minute-line parser, sparklines.
- `src/tools.rs`: the Outils screen.
- `src/theme.rs`: egui visuals.

Pure logic (knob table, minute-line parser, outcome mapping, CLI parsing) has
unit tests; the screens do not.

## Second interface (2026-12-26): store-style shell

The window is undecorated and drawn by the launcher itself: a frosted
backdrop (the current banner picture, downscaled, blurred and darkened,
stretched over the window), a left sidebar with the logo, five icon items
(Accueil, Réglages, Performance, Logs, Outils), the profile / VRAM /
console lines and the engine status at the bottom, and a top bar with a
search field (jumps to Réglages with the text as filter), a reload button,
Enregistrer / Annuler when the config is dirty, and the
minimise / close controls. The bars drag the window, a double click
maximises it, and the window edges resize it (`ViewportCommand::StartDrag`
/ `BeginResize`).

Accueil (third pass, same day, at the user's request) carries no
pictures: the title's name read from its `MicrosoftGame.config`, the engine
/ profile / GPU line, a "Preset graphique" card with one pill per preset
(`preset_library::apply` on click), a "Réglages rapides" card with four
combos (upscaler, upscaling quality, frame generation multiplier, ray
tracing quality) written through the shared registry, then two large
buttons: "Jouer en mode histoire" (the launch) and "Jouer en ligne",
which opens the "En ligne" screen. The launch
progress and the last outcome show under them. Only one photo remains in
the binary, for the blurred backdrop.

Fonts: Poppins (OFL) for text, Phosphor (via `egui-phosphor`) for icons.
Palette: black `#080A0E`, white text, blue accent `#3D8BFF`. Pictures and
their licences are listed in `launcher/apps/seventh/assets/CREDITS.md`;
a `hero.jpg` or `title.txt` placed next to `7th-launcher.exe` overrides the
bundled picture and the displayed title.
