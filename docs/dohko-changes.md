# Portage Dohko: changes over larp-more-better v0.8.1

Private fork. Each entry says what changed, why, how to turn it off, and how to see it in the logs.

## VRAM

### Bounded spare heaps under the target (2026-12-26)

**Problem.** On a card under 19.5 GB (`crates/larp-gpu/src/heaps.rs` `LARGE_CARD_VRAM`), the anti-thrash law held every empty heap while the card was under its target (`texheap::holds_empty_heaps`, `heaps::card_pressure_spare_limit` answering `None`). A 16 GB card spends most of a session under its target, so the layer's free space only grew. Measured on a 50-minute v0.6.3 session (`%LOCALAPPDATA%\larp-more-better\logs\play-2.log`): the system's count of the card's memory went from 9.2 to 12.2 GB, of which 1.6 GB was free space inside the layer's heaps; 29 buffer heaps of 128 MiB were made and 1 released.

**Change.**
- `crates/larp-gpu/d3d12ma/shim.cpp`: `larp_d3d12ma_keep_empty_idle`, which releases empty texture heaps only while they are both past a ceiling and empty for a hold, the oldest first.
- `crates/larp-gpu/src/cardmem.rs`: `SpareUnderTarget` (`LARP_SPARE_UNDER_TARGET`, `LARP_SPARE_HOLD_S`, `LARP_SPARE_UNDER_TARGET_MB`) and `spare_under_target_ceiling_for` (budget/32 clamped to 256..512 MiB).
- `crates/larp-gpu/src/texheap.rs`: `keep_empty` follows an `EmptyPolicy`; under the target on a smaller card it is `IdleOverCeiling` instead of holding everything.
- `crates/larp-gpu/src/heaps.rs`: under the target the periodic sweep (`trim_idle`, once a second) trims empty card heaps beyond each kind's spares (one for `Kind::Card` on a 16 GB card) after the hold.

**Off switch.** `LARP_SPARE_UNDER_TARGET=0` restores the v0.8.1 behaviour exactly.

**In the logs.** The startup line `card memory: empty spare heaps bounded under the target`, and in `vram_minute_summary` the new fields `spare_released_tex_mib` and `spare_released_heaps_mib` (cumulative bytes given back by this policy), plus `layer_free_card_mib` and `texheap_free_mib` (what free space the layer still holds).

**Cache impact.** NONE (no shader, no pipeline key).

### Minute-line instrumentation for the remaining leak candidates (2026-12-26)

New `vram_minute_summary` fields, so a long session says which structure grows:

| Field | Candidate it watches |
|---|---|
| `layer_free_card_mib`, `layer_free_pc_mib`, `texheap_free_mib` | free space held in the layer's heaps (fragmentation and spares) |
| `staged_waiting`, `staged_live_lists`, `staged_oldest_live_lists` | ended views and sets held back by one command list that never ends (`descriptor/stage.rs` `Order`) |
| `owned_copies`, `owned_copies_mib`, `owned_windows` | host copies of GPU-owned memory kept for the run (`shadow.rs` `OWNED_LIVE`) |
| `rt_structures` | host acceleration structures named in `rt.rs` `MAP`; climbing with flat `rt_leased_bytes` means missed free notices |

**How to read a session.** The scratch analyzer `vram_trend.py` (prints every field's first/last/slope) and `card_trend.py` (correlates the system's count with the layer's per-pool account) take `logs\play.log.err`.

## CPU

### Title fence wait detour on by default (2026-12-26)

**Problem.** The title's own fence wait (build 1.0.2.1, `+0x4FB0AD0`) is a busy wait: a render thread waiting for the GPU spins a core. Upstream ships a detour (`apps/larp/src/hooks.rs` `fence_wait_detour`: 64 spins, then `WaitOnAddress` woken by `fence::publish`) behind `LARP_OPT_FENCE_WAIT`, off by default.

**Change.** `crates/larp-gpu/src/perf_flags.rs` `opt_fence_wait` defaults on. The detour falls back to the original wait for anything it does not recognise, and its 25 ms `WaitOnAddress` timeout bounds a missed wake. Installed only when the title's BLAKE3 matches the hook table.

**Off switch.** `LARP_OPT_FENCE_WAIT=0`.

**In the logs.** `hook: installed title fence wait` at startup, then `hook: title fence wait counters` with `fast_hits`, `spin_hits`, `wake_hits`, `timeout_hits`, `timeouts`, `fallbacks`. `timeouts` climbing with `wake_hits` flat means wakes are missed: turn it off and report.

### Frame generation pacer no longer spins while a picture is made (2026-12-26)

**Problem.** `crates/larp-gpu/src/dlssfg.rs` `pacer()`: while a generated picture was being evaluated (`next_due` answering `Some(None)`), the pacer waited `MADE_POLL` (250 us) through `PacerTimer::wait`, whose sleep is the deadline less the 750 us spin tail: nothing. The thread (priority HIGHEST) spun a whole core for as long as every generated picture took, then polled `GetCompletedValue` again.

**Change.** Before that wait the pacer arms the fence to set its wake event when the picture's evaluation lands (`Presenting::arm_made_wake`, once per batch), and waits on the event (`wait_wake`, 4 ms safety cap) instead of spinning. The show deadline wait (`Some(Some(at))`) is unchanged: timer, then the `LARP_FG_SPIN_US` tail.

**Off switch.** None needed; the fallback path without a timer is unchanged.

### Adaptive spin tail in the frame limiter (2026-12-26)

**Problem.** `crates/larp-gpu/src/frame.rs` `sleep_precise` woke its high-resolution timer 1.2 ms before every deadline and spun the rest: 1.2 ms of a core per wait, 29% of a 240 Hz interval, for a timer whose jitter is nearer 50 to 200 us on Windows 11.

**Change.** Each waiting thread measures how late its timer woke on its last 16 waits (`SpinTail`) and spins only the latest of those plus 100 us, between 150 us and 1.2 ms. The first waits keep 1.2 ms until measured. `LARP_FRAME_SPIN_US` pins it.

### Fewer input-thread wakeups (2026-12-26)

- The rumble thread (`crates/larp-hle/src/modules/gameinput.rs`) woke every 2 ms to find empty mailboxes; now it sleeps on a condition variable the title's request signals, waking at most every 50 ms otherwise (a feedback mute edge is still sent within that). While levels are coming it polls at 2 ms as before.
- The SDL thread (`gameinput/sdl.rs`) ticked at 1 ms while the hub polls every 2 ms; now 2 ms (`LARP_SDL_TICK_MS`).

### CPU census in the logs (2026-12-26)

`cpu_minute_summary` (`crates/larp-gpu/src/cpu_census.rs`, target `cpu_telemetry`, `LARP_CPU_TELEMETRY=0` turns it off): once a minute, the process's CPU as cores busy, the thread count, and the twelve busiest threads by name (`top="larp-frame-pacer=612 tid4242=300 ..."`). The layer's threads carry their names; the title's are `tid<n>`.

### Knobs to A/B without a rebuild

In `lmb.toml` `[overrides]` (one at a time, 10 minutes each, compare `cpu_minute_summary` `process_cores` and the frame-time line):

| Variable | Try | What it does |
|---|---|---|
| `LARP_OPT_FENCE_WAIT` | `0` | back to the title's busy wait (the baseline) |
| `LARP_SUBRENDER_WORKERS` | `6` | fewer deferred-list translator threads than the 8 built in |
| `LARP_IN_PLAY_WORKERS` | `1` | fewer pipeline workers once in play (default 2) |
| `LARP_TTAS_SPIN_CAP` | `256` | shorter spins in the title's job lock |
| `LARP_FRAME_SPIN_US` | `300` | pin the limiter's spin tail |
| `LARP_FG_SPIN_US` | `400` | shorter spin before each generated picture's show (default 750) |

## Identity

### Executables named 7th (2026-12-26)

- Engine: `apps/larp/Cargo.toml` declares the bin target `7th` (the package stays `larp`, so `cargo build -p larp` still builds it); the output is `target/release/7th.exe`. Its clap name and the NVIDIA-heap advice fall back to `7th.exe`.
- Launcher: `launcher/apps/larp-launcher/Cargo.toml` declares the bin target `7th-launcher`; every `larp.exe` / `larp-launcher.exe` the launcher looked for or named is now `7th.exe` / `7th-launcher.exe` (all of `apps/larp-launcher/src` except `updater.rs`, which is upstream's updater and stays off, and the v0.6 legacy pins, which name the old files on purpose). The launch mutex is `Local\7th-start`, so an upstream launcher running beside it does not block it.
- The Zen 5 and Alder Lake variants (`larp-znver5.exe`, `larp-alderlake.exe`) are not built for this fork; the launcher still accepts them if present.

### Clean install layout

`C:\Game\7th`: `7th-launcher.exe`, `lmb.toml`, `data` (a junction to the real saves), `logs\`, `logs-archive\` (sessions kept for analysis), and `bin\` with `7th.exe`, `D3D12\`, `dlss\`, `streamline\`, `fsr\`, `xess\`, `SDL3.dll`, the VC runtime, `version.json`, `legal\`, `presets\`, `shader-replace\`. No mods, ReShade, VISE, FrameWarp or GITC: those confound every measurement. `lmb.toml` carries `[updates] check_on_startup = false` and `[launcher] allow_custom_binary = true`.

## Launcher

### 7th launcher (2026-12-26)

A new interface, `launcher/apps/seventh` (binary `7th-launcher.exe`), on the
existing `larp-launcher` library: game discovery, verification, `lmb.toml`
store and journal, presets, preflight and the play step are the library's;
the window is `eframe`/`egui` 0.38. Five screens: Jouer, Réglages (every
registry setting, drawn from its kind), Performance (the fork's CPU and VRAM
knobs as `[overrides]`), Logs (tail plus the two minute lines as sparklines),
Outils (folders, `zip-logs`, snapshots). Dropped from the new binary: the
upstream updater, v0.6 migration, mods and VISE, achievements, Steam
shortcuts, the soft-rendered toolkit. The old interface still builds as
`larp-launcher-legacy`. Design: `docs/7th-launcher.md`.

### Mods screen with VISE from GitHub (2026-12-26)

The sidebar's three info lines (profile, VRAM, console) are gone; a Mods
tab (`launcher/apps/seventh/src/mods.rs`) takes their place. It shows the
library's mod inventory (`mods\`, `bin\mods\`, `bin\plugins\`,
`bin\scripts\`), toggles or removes an entry, adds a `.dll`/`.asi` into
`mods\`, and carries the `[mods] clean_launch` switch. Its VISE card reads
the latest release of `letilav0/VISE` through the library's existing
checker (GitHub API, HTML fallback, SHA-256 of the Runner Bundle), installs
or updates it in the background with a progress bar, offers the rollback,
and a checkbox pauses or resumes VISE (`bin\xinput1_4.dll` to `.off`). A
warning appears when VISE is active but clean launch is on. Online play
always launches with `LARP_NO_MODS=1`, whatever this screen says.

### 7th launcher, store-style interface (2026-12-26)

Second pass on the launcher: undecorated window with a blurred photo
backdrop, icon sidebar, top search bar with avatar, a banner carousel with
the title's name and its configuration as tags, a row of picture cards,
and the four other screens restyled in black / white / blue with Poppins
and Phosphor icons. Assets and licences: `launcher/apps/seventh/assets/`.
Details: `docs/7th-launcher.md`.

### 7th launcher, Accueil without pictures (2026-12-26)

Accueil reduced to what is needed to play: title, preset pills, four
quick combos, "Jouer en mode histoire" and a disabled "Jouer en ligne"
placeholder. The banner carousel and the picture cards are gone; one
blurred photo remains as the window backdrop.

### 7th launcher: the shader cache prepared ahead of a launch (2026-12-27)

- **Why.** After a new engine build (or any change under `crates/larp-shader/`),
  the first launch translates every listed shader and compiles every listed
  pipeline with the title's input held: six to seven minutes in front of a
  counter. Upstream 0.9.0 prepares its shader pack from the launcher, but with
  `larp-shader-baker`, which builds the PC Bindless pack (`VPC9` records) the
  hosted layout does not read while `LARP_PC_BINDLESS` is off (see "Hosted
  layout: PC bindless off by default"). What the hosted engine does have is
  `LARP_PRELOAD=1`: a run that makes everything earlier runs listed and exits
  before any input (`crates/larp-gpu/src/pipeline/make.rs`, `preload_done`).
- **What.** `launch::play_with_mode(.., preload)` and `launch::preload_vars`
  (`LARP_PRELOAD=1`, `LARP_PREWARM_TIER=full`) in the library;
  `7th-launcher.exe --play --preload` as the child; in the window, a cache
  line under the play buttons (`home.rs`, `cache_line`) with the state and the
  "Préparer le cache" button, the progress card in preparation wording, the
  launcher not minimised during the run, the outcome "Cache de shaders prêt ·
  N pipelines · M min" and `logs/cache-prepare.json` (`play.rs`, `Prepared`,
  `EngineStamp`, `cache_state`). The stamp is `bin\7th.exe`'s size and
  modification time, so installing a new engine turns the line to "Nouveau
  moteur installé" until the cache is prepared again.
- **Not done.** The 0.9.0 shader baker is not wired in: its pack serves only
  the PC Bindless path. If the R&D round brings that path back on the hosted
  layout, the baker becomes the right tool and this run its complement.
- **Tests.** `preload_tests` (library), `the_cli_knows_the_three_entry_points`
  (the `--preload` flag), `the_cache_is_fresh_only_for_the_engine_it_was_prepared_for`.

## Online

### Launcher side of the online mode (2026-12-26)

The "En ligne" screen of the 7th launcher and the play path for it; the
engine client (`crates/larp-online`) and the server (not published) are separate
work. Design: the online design notes (not published); screen: `docs/7th-launcher.md`.

- `launcher/apps/larp-launcher/src/launch.rs`: `OnlineLaunch { server, name,
  token_hex, model_hex, data_dir }` and `play_online_with_options(..,
  Option<&OnlineLaunch>)` (`play_with_options` calls it with `None`). With an
  online launch the plan gets, after `frontier::v07_env`, `LARP_ONLINE=1`,
  `LARP_ONLINE_SERVER`, `LARP_ONLINE_NAME`, `LARP_ONLINE_TOKEN`,
  `LARP_ONLINE_MODEL`, `LARP_DATA_DIR=<root>\data-online` and
  `LARP_NO_MODS=1`. `seed_online_data(root)` copies `<root>\data` to
  `<root>\data-online` once (built under `data-online.seeding`, renamed when
  complete), skipping `SARC*`, `temp` and `*.inuse`, so story saves are never
  touched by the online profile. `redacted_vars` masks the token for any
  future log line; the launcher log records server, name, model and data
  folder only.
- `launcher/apps/larp-launcher/src/report.rs`: `zip-logs` redacts `[online]
  token` and `login` in the bundled `lmb.toml`.
- `launcher/apps/seventh`: `src/online.rs` (HTTP client on `ureq` 3 with a
  5 s timeout, UDP INFO ping through `seventh-proto`, background threads with
  an mpsc channel, the panel), `Tab::Online` in `app.rs` with
  `App::start_online`, `play::start(.., Option<&OnlineLaunch>)`, the
  `--online <json>` flag in `main.rs`, and the home button "Jouer en ligne"
  enabled (opens the tab). New dependencies: `ureq = "3"`, `seventh-proto`.
- `[online]` in `lmb.toml`: `api`, `server`, `login`, `token`, `character`,
  `character_name`, `character_model` (see `docs/7th-launcher.md`).

**Off switch.** None needed: without the tab's "Rejoindre" nothing changes
in the story launch, whose variables are untouched.

**In the logs.** `logs/launcher.log`: `online: server <host:port> as <name>
(model <hex>), data <path>` before the engine starts. Never the token.

**Cache impact.** NONE.

**Tests.** `launch::online_variables_join_the_plan_and_the_token_is_redacted`,
`launch::online_profile_is_seeded_from_data_once_without_archives_temp_or_inuse`,
and in `seventh-launcher` the `online::tests` (settings round trip through
`lmb.toml`, API shape parsing, offline reporting within the timeout, job
channel) plus the CLI test for `--online`.

### Engine side of the online mode (2026-12-26)

The in-engine client, `crates/larp-online` (new), installed from
`apps/larp/src/run.rs` through `apps/larp/src/online.rs` (new) only when
`LARP_ONLINE=1` and the build is 1.0.2.1; a no-op otherwise. Off: unset
`LARP_ONLINE`. Logs: lines prefixed `online:` (commands bound, socket,
welcomed/refused/lost, spawn, arrival, chat, script threads at arrival).
Design and implementation notes: the online design notes (not published) ("Game client").

- `crates/larp-online`: `net.rs` (UDP thread on `seventh-proto`'s `Client`,
  8 s silence reconnect), `tick.rs` (WaitWorld 3 s, Arrive 8 tries, Freeroam:
  police off, `LARP_ONLINE_KILL`, pose at 20 Hz), `remotes.rs` (remote peds,
  one creation per frame; creation itself behind `LARP_ONLINE_PEDS=1`, the
  `VI_CREATE_PED_ASYNC` layout being unverified), `ui.rs` (badge, chat,
  name tags), 21 unit tests on a fake game.
- `apps/larp/src/spawn_spot.rs`: the `PLAYER_PED_ID` detour also installs
  when `LARP_ONLINE` is on and calls `online::on_script_tick` on each call;
  `original_player_ped_id()` exposes the trampoline.
- `crates/larp-ingame-ui`: `ext.rs` (new), a registered extension painter;
  `shell.rs` `is_idle()` is false while it is active; `paint.rs` paints it in
  `SLOT_TOP` after the toasts. `crates/larp-gpu/src/overlay/ingame.rs`:
  `tick()` runs while the extension is active.
- `crates/larp-hle/src/modules/gameinput.rs`: `set_online_hooks(keys, chars, open)`;
  the poll hands held keys to the chat and drops them while its line is open;
  `mouse.rs` hands `WM_CHAR` to it and swallows `WM_KEYDOWN` (except F10)
  while open.
- Workspace: `larp-online` and `seventh-proto` in `[workspace.dependencies]`;
  `apps/larp` depends on `larp-online` and `larp-ingame-ui`.
- `crates/larp-weather` is unchanged (its `game` module was already public).

### Empty online world (2026-12-26, later still)

The online mode is a world with no story and no saves, for many players, as
VI:MP's freeroam: new game, prologue ended, then every game script but the
client's thread and the world's two (`LARP_ONLINE_SCRIPTS=only`), the tick
set not to pause with the game. The story-save choice is withdrawn from the
launcher (the library keeps it). Known limits, VI:MP's too without its own
memory patches: pause-menu map locked, player model not applied.
the online design notes (not published), "The empty world".

### Story-save world (2026-12-26, later)

Six in-game tests in: from a new game the game keeps its map locked and the
prologue's helper scripts keep resetting the player, exactly the two limits
VI:MP documents for its default and works around (own map key, player moved
into a new ped). The online world now starts from the story save by default
(`[online] start = save`), with the story script always ended by the client;
the new game stays as an option. the online design notes (not published), "Sixth test".

### Freeroam second pass (2026-12-26)

In-game tests landed in the prologue, then in story mode. Fix modelled on
VI:MP 0.3.8's log: the story's scripts (`F024C932`, `02FF4AE9`) are always
ended, every frame the player exists (`larp-online` `cut_story`), script
cameras are turned off at arrival, and the launcher clears the online
profile's `SARC*` save slots before each launch so every online start is a
new game whose prologue never runs. Launcher: character creation reduced to
name + model (default/Jason/Lucia), list reloaded after each change. Details
in the online design notes (not published), "Freeroam, second pass".

## Logs

### Per-frame raw-reflection verdict demoted to debug (2026-12-26)

`LARP_RR_RAW_STAMP_VERDICT` (`crates/larp-gpu/src/rrraw/state.rs`) was an
info line per frame once raw reflections ran: 25k of the 27k info lines of a
16-minute session. It is debug now; `RUST_LOG=larp_gpu::rrraw=debug` brings
it back when raw reflections need diagnosing.

## Engine R&D (2026-12-26)

A structured pass over four axes (reflections, shadows, general rendering,
performance), each change behind a `LARP_*` variable with the stock behaviour
as default unless said otherwise, so every item can be A/B tested from the
launcher's Performance tab (`[overrides]` in `lmb.toml`). Full report, with
the cause of each item, its control variable, measurements and the in-game
test protocol: `docs/rd-moteur.md`. Variables: `docs/environment-variables.md`,
section "7th fork: picture quality, shadows, reflections and R&D telemetry".

- **Reflections (lot A).** `LARP_RR_RAW_PEAK=clamp|zero` (default `clamp`):
  the raw-chain layer shader scales a water or glass sample peaking at or
  above 48 down to the bound instead of dropping it, and rejects non-finite
  samples (`rrraw/layers.rs`). `LARP_RR_RAW_TRACE_SCALE` (0.5..4, default 1 =
  no write) scales the title's reflection trace distance while the raw chain
  is asked (`larp-hle/rtultra.rs`). Raw-chain census counters (glass and
  water surfaces captured, recorded, dropped, frames raw or not) feed the
  minute line.
- **Shadows (lot B).** `LARP_SHADOW_BIAS_SCALE` and `LARP_SHADOW_SLOPE_SCALE`
  (0.25..4, default 1) scale the depth bias of the shadow pipelines only
  (`pipeline/host.rs`, after the D16 bias scaling); a census of the depth
  textures with unordered access (`resource.rs`) feeds the minute line.
- **Rendering (lot C).** `LARP_KEPT_MIPS_WIDE` (default on): on a 12 to 19 GiB
  card without `LARP_KEPT_MIPS_MB`, the kept-mips ceiling is the target over
  16 within 512..1024 MiB (950 MiB on a 16 GB card) instead of the stock tier
  (`mips.rs`); hits, misses, rereads and evictions of the kept store feed the
  minute line. The sharpener status names DLSS Ray Reconstruction
  (`sharpen.rs`).
- **Performance (lot D).** `translate` prints the DXIL bytes emitted and its
  wall time (`apps/larp/src/translate.rs`); `LARP_PSO_HYDRATE_GAP_MS`
  (1..1000, default 8) sets the gap between PSO hydration passes
  (`pipeline/make/hydrate.rs`); `LARP_ASYNC_METER` is on by default.
- **Telemetry (lots E1, E2).** The 5-second frame line ends with
  `focused=`, `cap=`, `fg=`, `lists/frame=` and `barriers/frame=`
  (`host.rs`, `barriers.rs`, `frame.rs`); `LARP_CARD_CLOCK` is on by default
  in this fork. `vram_minute_summary` carries the censuses above (23 fields
  before `pager_refusals=`, `hostmem.rs`). `tools/rd/rd_report.py` reads one
  or two `play.log.err` and prints per-window fps, p50/p95/p99, draws, CPU
  preparation, card busy share and the deltas of the cumulative counters.
- **Fixes found on the way.** The card-side copy barriers
  (`barriers::card_copy_barriers_before/after`) no longer name
  `ACCESS_UNORDERED_ACCESS` on a source made without
  `ALLOW_UNORDERED_ACCESS` (the Agility 1.620 runtime refuses to close such a
  list, which `host::fail` turned into a silent process abort); the water
  bias snapshot of the raw chain uses the new entry. The
  `texture::alias_refresh_tests` helper mapped past its readback buffer.
  `host::fail` also writes its text to stderr under `cfg(test)`. The
  allocator switches (`allocators.rs`) are read where a thread takes its
  first allocator, no longer in the drop of the thread's allocators at its
  end: that first reading logs, and a `tracing` line from a thread-local's
  destructor aborted the test process. `card_clock_line` says nothing when
  `LARP_CARD_CLOCK=0`, whatever other threads watched.

**Tests.** `pipeline::host` (shadow scales), `resource` (depth census),
`mips` (wide tier, kept census), `sharpen`, `rrraw` (peak clamp, census,
water snapshot), `rtultra` (trace scale), `hydrate`, `perf_flags`,
`translate`, `host::meter_tests` and `frame_line_tail_tests`, `frame`
(`cap_label`), `barriers` (card copy barriers of a plain source),
`texture::alias_refresh_tests`, `hostmem::telemetry_tests`, and
`tools/rd/test_rd_report.py` (10, `python -I -m unittest`).

## 7th on larp-more-better 0.9.0 (2026-12-26)

The fork moved from 0.8.1 to 0.9.0 by a three-way merge (base 0.8.1, ours,
upstream 0.9.0) in a scratch git repository; the sections above describe the
0.8.1 work, and what of it was dropped or replaced by 0.9.0's own is listed
at the end of this section.

### Steady GI resolve: no dark trail behind vehicles

0.9.0 ships an embedded "steady temporal GI resolve" (compute
`34fb51b8a0312e82`, `crates/larp-gpu/src/shaders/steady.hlsl`, on by
default, `LARP_GI_STEADY=0` off). It forces at least 8 frames of history
wherever the last frame reprojects onto the same surface. Geometry is not
light: the ground beside a moving vehicle reprojects perfectly while its
indirect light changes as the vehicle passes, so the history (dark, from
under the vehicle) is kept for 8 frames and more, a dark trail behind every
car (upstream issue 913, "Ghosting when driving v0.9.0"; users there remove
it with `LARP_GI_STEADY=0`, losing the resolve's benefits on foliage and in
shadow).

Fix in the shader: the reprojected history is put against the gather's own
5x5 same-class neighbourhood (the `steady_fill` footprint the resolve already
had), in the blend's compressed space: within a tolerance of 15% of the
neighbourhood mean plus 2.5 standard errors of that mean (one noisy sample
a pixel: a grainy neighbourhood is given more room) the whole floor stands;
at twice the tolerance none of it does and the title's own rule decides.
`STEADY_STALE_REL`, `STEADY_STALE_SIGMA` in the shader. Cost: the 5x5
neighbourhood is now read for every pixel with history, not only those with
3 frames or fewer (24 more loads a pixel, well cached). The three DXIL
variants (1M and 2M view heaps, PC root) were rebuilt with dxc 1.9
(Windows Kit 10.0.26100) and `SHA256SUMS` refreshed; the checksum test
covers them.

### Hosted layout: PC bindless off by default (2026-12-27)

- **Symptom.** First story launch on the 0.9.0 base: black screen, the log at
  30 fps with `0 draws/frame; dropped per frame: 12 without a host pipeline`,
  `pc draw: refused why=the bound view heap has no identity heap`, and the
  bindless recorder ending with `pc_draws=0 ... rejects=50180`.
- **Cause.** 0.9.0's "Phase 2 native PC bindless" (`LARP_PC_BINDLESS`,
  default on, identity mode) mirrors the title's view heap slot for slot. The
  identity heap is made only once the title's view census is published
  (`larp_gpu::pc_bindless::publish_title_census`), and the only publisher is
  the native layout's boot (`apps/larp/src/native/hooks.rs`,
  `publish_view_census`, hooked by `native/baked_v2.rs`). The hosted layout
  (`bin\7th.exe`, `apps/larp/src/hooks.rs`) never publishes it, so
  `cut_mode()` stays `Identity` with no census, `attach_identity` returns
  early, and every bindless draw is refused. Upstream ships 0.9.0 native-only
  (the Moonshot package has no hosted binary), which is why this went unseen.
- **Fix.** `apps/larp/src/run.rs` (hosted `run`): when the user set no
  `LARP_PC_BINDLESS`, the hosted layout sets it to `0` before anything reads
  it, with an info line. `LARP_PC_BINDLESS=identity` forces the old default.
  The legacy draw path is the one 0.8.1 used.
- **Later.** Publishing the census from the hosted frame-ring hook
  (`hooks.rs` `frame_ring_graphics_init`, same title globals as the native
  path) would give the hosted layout the bindless path too, but the native
  path also wires `larp_recomp` dynamic slots behind it (`name_slots`), which
  the hosted layout does not have. Needs a careful port, not a blind one.

### VItals benchmark: frame facts through vitals-host (2026-12-27)

- **Why.** The next R&D round needs numbers, not a stopwatch. VItals
  (https://github.com/MistaOmega/VItals, MIT) flies a fixed camera route and
  times the title's Presents through its own DXGI hook; a runtime that links
  `vitals-host` tells it why a frame was late, so hitches get a cause.
- **What.** `third-party/vitals-host-0.3.4/` is the crate as upstream ships it
  (MIT, no dependencies, workspace-inherited fields replaced by values; the
  commit it came from is `59bbea7`). `crates/larp-gpu/src/vitals.rs` owns the
  integration: `init(name, version)` opens the shared ring
  (`Local\VItals-1-<pid>`); `present_begins()` stamps the presenting thread
  right before each `Present` of the main path (`host.rs`, both the
  present-queue and the direct call); `frame(&Facts)` is called by the meter
  once per presented frame with the draws of the frame, the CPU time
  preparing it (`flight::last_cpu_ms`), the card's busy time where the card
  clock is watched, the memory-copy microseconds (`PREPARING[0]`, reset every
  second, so the record takes the delta or the accrual after a reset) and the
  dropped draws and dispatches since the frame before (`draw::dropped_total`),
  as `shader_misses`. Every present of ours is `Kind::Rendered`; the
  frames Streamline generates never pass through our Present, VItals tells
  them apart with the title's own frame counter anyway.
- **Where it starts.** Both entry points call
  `larp_gpu::vitals::init("7th", seventh_version())` before the title loads:
  the hosted `run.rs` and the native `native/run.rs`. The version label is
  `0.9.9.7-7th+<commit>`, so VItals' "compare with another runtime" tells
  builds apart. Log line at startup: `vitals: frame facts published ...`.
- **Install side.** VItals is a ViceHook `.asi`; it goes in `mods\` with VISE
  active (VISE carries the ViceHook compatibility). The launcher library got a
  command-line example, `examples/install_vise.rs`, that installs or updates
  VISE the way the Mods screen does (`cargo run -p larp-launcher --example
  install_vise -- <root> [bundle.zip]`).
- **Tests.** `vitals::tests` (record mapping, saturation, counter reset). Run
  the larp-gpu lib tests with `--features larp-formats/bcpack` when run alone:
  `nvtex_store` tests need it and only the full build enables it.

### In-game overlay v2: F10 panel and F9 HUD redone, key-binding panel (2026-12-27)

Design: `docs/ingame-ui-v2.md`. Maps of the code it rests on were taken
first; two findings corrected the docs on the way: Shift+F10 toggles the
Quick Side Panel like F10 (it never opened the Classic Menu, test
`shift_f10_toggles_the_drawer_like_f10`), and the only key rebinder lived in
the Classic Menu and refused the left and right mouse buttons and the wheel.

**Look** (`crates/larp-ui/src/theme.rs`, `crates/larp-ingame-ui/src/paint.rs`):
the 7th launcher's palette (surfaces 080A0E / 0E1118 / 161A23 / 1E2430, text
F2F4F8 / 9AA3B2, accent 3D8BFF, focus ring 7FB4FF), type scale 40 / 24 / 20 /
17 / 15 / 13 / 12, box 620..800 design px, 120 px header with the tab name as
title and the Simple / Avancé segmented control, tabs with a 3 px accent
underline, 72 px rows, 52x28 toggles, outlined footer pills, a 3 px scrollbar,
bottom-centre toasts. F9 HUD: compact 220x56 card (fps, frame time, a 2 px
health bar that turns amber when the 1 % low is under half the average) and a
320 px expanded card (1 % low, GPU / CPU ms, upscaler and frame generation,
VRAM bar, pipelines being made). `classic_hud` is untouched. Theme hex,
contrast, overlap and golden tests were rewritten on purpose;
`OverlayShell::build` still allocates nothing and stays inside the packet
limits at 1280x720, 1080p, 3440x1440 and 4K (showcase tests).

**Binding panel** (`Screen::Bindings`, opened from the first Controls row
"Touches clavier et souris"): every action of `CONTROLS` plus the hidden ones
(melee, confirm, cancel, pause, map) under "À pied", "Conduite", "Vol",
"Autres", two keycap slots per row (one for `SINGLE_KEY_CONTROLS`), French
labels (`FRENCH_CONTROL_LABELS` in `crates/larp-hle/src/settings/overlay.rs`).
Enter / A captures, Suppr / X clears, R / Y or the Réinit. pill re-applies the
current preset's table, Esc / B returns; mouse clicks do the same. A capture
takes the first non-modifier key, a modifier released alone, any of the five
mouse buttons, or a wheel notch; Esc cancels, Suppr clears, F10 still toggles
the sheet. The keys that lost the binding are named in a toast.

**Engine** (`crates/larp-hle/src/modules/gameinput/mouse.rs`, bridge
`gameinput/overlay.rs`): wheel pseudo-keys `WheelUp` = 0x0E and `WheelDown` =
0x0F (a notch is a one-poll press that the tap keeper holds 100 ms; the
built-in wheel -> D-pad cycling applies only while neither is bound); a mouse
button bound to an action no longer fires its stand-in too (left -> RT,
right -> LT, the same "unless claimed" rule the middle and X buttons had);
move keys and driving-time aim / shoot accept a bound mouse button; every
mouse button is swallowed while the modern sheet is open; `rebind_control_slot`
/ `clear_control_slot` keep the other slot and return the displaced labels.
Persistence is unchanged: `[controls.bindings]` in `lmb.toml`, preset marked
custom, the launcher re-reads the file when the game exits.

New host trait methods (`binding_rows`, `rebind`, `clear_binding`,
`reset_bindings`, `key_label`, `set_capture`) are defaulted, so the recording
and test hosts compile unchanged. `larp-ingame-ui/tests/showcase_shots.rs`
renders every showcase state to PNG with the software rasteriser when
`LARP_SHOWCASE_SHOTS=<dir>` is set, for a look without a GPU.

Tests: larp-ui 94 + 2 goldens, larp-ingame-ui 227 + 8 + 3 + 1, larp-hle 184 of
185 in the touched modules (the red one, `start_held_while_the_chord_is_turned_off...`,
fails on pure upstream 0.9.0 code and predates this work).

Out of scope, noted in the design: translating the settings rows, prompts
following a rebind (boot-time), AZERTY-aware key labels, a binding editor in
the launcher, the hard-coded keys (IJKL, 1-4, Shift lean, F5-F8).

### Merge ledger: what 0.9.0 replaced or removed

Kept from the 0.8.1 work (adapted to 0.9.0's code): bounded spare heaps
under the target (`LARP_SPARE_UNDER_TARGET*`, beside upstream's own
`LARP_HEAP_SPARES` and `LARP_TEXHEAP_COMPACT`), the kept-mip wide tier
(`LARP_KEPT_MIPS_WIDE`), the minute summaries and the CPU census, the
fence-wait default, the frame-generation pacer wake, the adaptive spin
tail, fewer input-thread wakeups, the shadow bias scales, the `7th` names,
the online mode (engine client, protocol, server, launcher tab), the 7th
launcher with its Mods and VISE screens, the R&D report and tools.

Dropped, because 0.9.0 removed or rewrote the code they patched:

- The whole raw-reflection chain of 0.8.1 (`crates/larp-gpu/src/rrraw/*`)
  is gone in 0.9.0, replaced by `rrdecode`, `rrhit`, `rr_sun` and the
  "reflection cut" to Ray Reconstruction. With it go the fork's
  `LARP_RR_RAW_PEAK` clamp, `LARP_RR_RAW_TRACE_SCALE`, the raw-chain census,
  the per-frame verdict log demotion (the "Logs" section above) and the
  `rr_*` fields of the minute summary. R&D lot A (reflections) is therefore
  void on 0.9.0; the in-game protocol of `docs/rd-moteur.md` section 9 no
  longer has those two knobs.
- The `(src, uav)` flag on card-copy barriers: its only caller was that
  chain, and 0.9.0 generalised the card copies to several sources.
- The 2048 MiB kept-mip ceiling on large cards: 0.9.0 lowered it to 768 MiB
  on purpose (VRAM work of the release); upstream's value stands.
- The `extra_ids` launcher setting: retired by 0.9.0, the 7th launcher no
  longer special-cases it.

Pre-existing on 0.9.0, not ours: the launcher test
`source_files_uses_microsoft_game_config_executable_name` fails on this
machine on the pristine tree too (file-name case on a case-insensitive
disk).

Layout: this build keeps the hosted layout (`bin\7th.exe` beside `image\`),
which 0.9.0 still runs. 0.9.0's new native layout (the title converted to
`larp.exe` loading `larp_hal.dll` and `larp_runtime.dll`, `.txp` texture
packs through DirectStorage, a first bake of about 65 GB) is a later step:
the online client is wired into the hosted binary only, and Native Setup
lives in the upstream launcher interface, not yet in the 7th launcher.

## Benchmark natif, overlay v3 et launcher (2026-12-27)

What the batch changes, as a 7th-only feature set on top of 0.9.0.

- **Native benchmark** (`crates/larp-bench`, `larp_gpu::bench`, `apps/larp/src/bench_route.rs`): a camera flight over the built-in route `leonida-7th` (7 scenes, each loaded behind a loading screen before it is flown, a little over two minutes in all) started from the launcher only (`LARP_BENCH_START=1`); when the game's script changes in mid-zone (seen at the day to night change) the zone is flown again, 5 times at most per run, instead of losing the run; one record per present while a zone flies; real frames joined into scenes scored the VItals way (FPS, 1 % low, p99, hitches with causes, microstutters); per frame the CPU phase split from the flight ring (game, submit, present wait, pipeline wait, streaming), GPU busy, draws, VRAM, RAM and pipelines waiting; per scene and run the averaged phases, p99, memory start/end/peak and the bound side. Files under `<install>\benchmarks\<id>\`: `run.json` (written last), `frames.csv` (31 columns), `rapport.txt` (French). `LARP_*` variables of the process go in `run.json` with any name containing TOKEN, SECRET, KEY, PASSWORD or WEBHOOK masked. `LARP_BENCH_START` is excepted from every `bench_mode` gate so the overlay, the spawn hook and the loading cap behave as a normal session. `larp_core::flight` fills its ring on request (`want_frames`) without the dump recorder.
- **Overlay v3** (`crates/larp-ingame-ui`, `crates/larp-hle/src/settings/overlay.rs`): the F10 panel is a full-height opaque right panel in the VItals style, all texts French with French decimals; a live strip during a benchmark (frame-time trace, FPS, zone and time left, CPU/GPU/VRAM facts), a results screen that opens on its own at the end (a short summary: the FPS against the target, the proposed settings, one button to send the run to our server; every other figure behind `Détails`); the key-binding panel takes every key and mouse button and carries the two mouse sensitivity sliders; new bindable controls (camera, lean, F5/F6/F8, sensitivity keys). The pipeline compilation screen is a full opaque screen (the 7th logo, wide accent bar, count, percent, help line).
- **Launcher**: Benchmark tab (runs list, detail card with phases, memory and per-scene table, comparison of two runs, target frame rate). One window at a time (named mutex, the existing window is brought to the front). Round logo as the icon of both executables; sidebar grouped under headings (Jouer, Configurer, Mesurer, Entretenir); the Réglages screen redone (groups, French titles and help, switches, segmented pills, stepped sliders).
- **Target and proposed settings**: a run aims at a frame rate and ends with the settings that should reach it, scored in percent for quality, performance and fluidity; one click applies them and flies the confirmation run, 6 at most (`docs/benchmark.md`, section 9).
- **Flight**: any game script moves the camera in the frames the flight's own script sleeps through (23 % of them before, read as stutter); the player is let go once the ground around them is loaded and checked free (`docs/benchmark.md`, section 4).
- **Collection**: the 7th server keeps the runs testers send, a private script brings them back (section 8).
- **Sending**: nothing leaves the machine without a click; at the end of a run the game asks whether to send it to our server, and that click is the only way out. The Discord webhook of the first builds is gone from the game, the launcher and the server.

## Touches, mises à jour et envois publics (2026-12-27)

- **Keys**: the aim sensitivity set in F10 was written and never read back, so it was lost at each start; every binding is now tested through a restart. The launcher has a `Touches` page and keeps a copy of the keys outside the install folder.
- **Updates**: the launcher finds a new release on GitHub and installs it only when the player agrees, checksum verified, settings and saves untouched.
- **Frame cap and benchmark**: a run held by its frame cap no longer blames the CPU nor proposes frame generation; it proposes to move the cap and measure again.
- **Public sends**: the collection server accepts a second, limited key meant for the public download.

## Un seul menu F10 (2026-12-28)

- **The upstream in-game menus are gone** from the story and the online mode: the Classic Menu, its look and its sharing page are deleted, not hidden. Before, F10 fell back to it whenever our panel could not be drawn (loading, for instance) or when `overlay_style = classic` was saved. `overlay_style`, `perf_overlay_style` and `LARP_OVERLAY_LEGACY` are still read without error and do nothing.
- **The panel is redone after the launcher** (`docs/ingame-ui-v3.md`, section 3): 6 categories in a side rail, at most 7 settings each, a title and one help line. The advanced settings are in the launcher only.

## Online, homes and DLSS 5 (0.9.8, 2026-12-28)

- **Synchronisation.** Moves and events go on at once instead of waiting for the server's next turn,
  close players get up to 60 poses a second, the bones of a body are those its own game draws, and
  the state of a vehicle (doors, windows, tyres, damage, lights, horn, siren) is one for everyone.
  The use key puts one beside another player, never at the wheel they hold.
- **Fights and belongings.** Blows, shots, falls and deaths between players. Weapons, ammunition and
  items are kept by the server.
- **Homes** (`docs/online-housing.md`): interiors drawn in the game by the administrators of the
  server and sold in the town. A player visits, buys, gives keys and answers the bell; everything
  that draws or places is refused by the server to anyone else.
- **DLSS 5 Neural Rendering.** Turned on in the launcher, it looks for the file NVIDIA signed in the
  games of the player and copies it. Nothing is downloaded, none is given.

## One street for all (0.9.8.1, 2026-12-28)

- **Traffic and walkers.** Two players near each other each had a street of their own and saw the
  other's on top of it. What a second player can see is now made by one game only, shared from
  farther away than it is seen, and handed over when its maker leaves (`docs/online.md`, "The
  street"). The traffic lights go by the server's clock.
- **Someone else's vehicle.** It is driven with its driver's wheel and pedals, so its wheels turn, and
  it takes no damage and no crash that its driver's game did not have.
- **The map** opened on a page without its input when the page about the two characters was left out.
- Protocol 14: an older game cannot join.

## Every bone of the others (0.9.8.2, 2026-12-29)

- **Movements.** More than 160 bones of a body can move; the rest were cut, fingers and face first.
  The main ones are now in every pose and the others take turns. The arms of a copy no longer stand
  still while the player here drives or lies on the ground.
- **Aiming behind** put an arm through the player's own body: the game took back the personality that
  makes the arms follow the camera. It is kept now, and the copies of players have it too.
- **Shots and blows** of the others come with the movement that makes them.
- **No wind inside a home**: the second of the game's two winds, on the graphics card, is off there.
- Protocol 14 still: 0.9.8.1 can join, but sees and sends less.

## Not changed on purpose

- Texture compaction (`LARP_MID_TIER_COMPACT`) was already on by default for cards under 16 GiB in v0.8.1 (32 MiB blocks on a 15,995 MiB card); the 50-minute measurement above came from v0.6.3, which had neither.
- The trimmer tiers (70/80/88/100 % of budget, `cardmem/trim.rs`) are untouched.

## What a group has (0.9.9, 2026-12-29)

- Seven roles with rights the chief sets, a reputation of seven tiers, a shared account
  beside one's own in the phone's bank, a base bought from a catalogue, and its chest
  of weapons (`docs/online.md`, "What a group has"). The protocol did not change.

## Furniture that meets, and that can be picked (0.9.9, 2026-12-29)

- **Side by side.** Pieces only fell on the grid, so two sofas 2.40 m wide could not meet on a grid of
  25 cm. A piece now goes against the one near it and level with it when both are turned alike
  (`seventh-house`, `edit/place.rs` `against`); what hangs on a wall does too. Alt still leaves it free.
- **Picking.** A click took the nearest box, and the box of a corner sofa holds the empty corner too.
  What stands in the box of a larger piece now goes first, and a second click on the same spot takes
  the next piece there (`edit/pick.rs` `items`).

## Bases with grounds and a garage (0.9.9, 2026-12-29)

- An administrator draws a base outside, seen from above: its zone, its door, where vehicles are put
  away and where they come out (`docs/online-housing.md`, "The outside of a base"). The protocol did
  not change; an older game does not see the grounds nor the garage.

## The engine's own threads from the start (0.9.9, 2026-12-29)

- Lists are recorded on the engine's threads as soon as a session starts instead of after a trial.
  38.7 fps against 36.3 with frame generation off, on one PC (`docs/rd-v1.md`), but the first was
  built with fat LTO (`--profile dist`) and the second without: the change alone has no figure, and
  the published 0.9.9 had no fat LTO. The time between two
  frames is as uneven as before (3.7 ms against 3.4 ms).
- The benchmark flies seven scenes, each loaded behind a loading screen first, in a little over two minutes. Runs made on the older route do not compare with it.
- A correction for the light squares in reflections on glass; not yet seen in the game.

## Online: what one does together (0.9.9, 2026-12-29)

- **Heist activity.** Two teams of 3 to 6, from a phone app; maps drawn by an administrator.
- **Dealer.** 181 vehicles bought on the phone, kept in the garage of a home or a base, or parked on
  a place of one's own in the street.
- **Bank app** with pockets and funds, **administrators' panel** on F6, storage points and furniture
  one uses, doors locked with a key, and a ready-made furnished flat in the editor
  (`docs/online-housing.md`).
- **Characters** are chosen and made in a lit room of ours.
- **Prompts.** No more button game to start or unlock a car; E, or the pad's left arrow.
- **Discord presence** (`docs/presence.md`) is in the code and off until an application id is set.
- The protocol is still 14.

## Online: one world, no traffic (0.9.9.1, 2026-12-30)

- **The published engines are built with `--profile dist`** (fat LTO) from this version on.
- **No traffic** online. Passers-by, parked vehicles and the game's street events stay.
- **A player's copy sets off at once** instead of waiting for the game's own walk to start.
- **The server decides the weather and the hour**, and a vehicle has the same variant and paints for all.
- **Every player is on the map** at any distance; the name over a head shows with one's own health.
- **Registering a vehicle** at a paint shop: only one in someone's name is kept in a garage or on a
  parking place.
- **Heists** of 1 to 6 on each side, as many or not, from two players on.
- **Administrators** give themselves money, things and vehicles, searched by name.
- The protocol is still 14.

## Online: police for robberies only, whole gunshots (0.9.9.2, 2026-12-30)

- **The police come for a robbery and its chase only**; a dear vehicle's GPS tracker does not call them.
- **A copy fires the weapon it holds**, where a bullet made between two places had its sound cut. When
  the game does not take it, the old way is used.
- **One late pose counts little**: it no longer delays all of a player's moves for seconds.
- **Others' vehicles are driven up to 60 m**, not placed, so their wheels turn.
- **The hour goes on evenly**, with the sun and the shadows.
- **Sitting and lying** start already in place.
- **The dealer's photos** come ahead of the page.
- None of it was seen in the game yet. The protocol is still 14.

## Online: homes to buy or rent on the phone (0.9.9.3, 2026-12-30)

- **The estate agent** on the phone: homes to buy or to rent by the day, visits, one's own homes, sold
  back at 70 %.
- **Houses that are already in the city** can be sold or rented: a zone, doors to lock, a price.
- **Every interior of the map is open** online, except where there is something to rob.
- **A new character chooses where it begins**, among seven places on a map drawn from the land's own
  heights. Afterwards it comes back where it was left.
- It needs the server of the same version. Not seen in the game yet. The protocol is still 14.

## Interior editor: one rail, several floors in a room, pictures that turn (0.9.9.3, 2026-12-30)

- **A mezzanine beside stairs has one rail with them**, in the finish of the stairs. Its corners go
  along the stairwell by themselves.
- **"Zone de sol"**: a part of a floor in another finish, without a wall, in five forms. Zones can be
  moved, reshaped, painted, and lie over one another.
- **The picture of a finish turns** by steps of 45 degrees, with R or its button: walls, floors,
  ceilings, zones. For the way of the planks.
- It needs the server of the same version: an older one drops the zones and the turns when it keeps a
  plan. An older game shows the room's own floor, not turned.

## Online: up to 512 players (0.9.9.3, 2026-12-30)

- **The server takes 512 players**, 32 before. It sends and receives on threads of its own, works out
  what each is shown on several cores, and shows each the nearest 64 players, their group first.
- **When much is going on**, what is far is told less often, and what is close stays quick.
- **A fault in one player's data** puts that one out, and the server goes on for the others.
- **The colour of a painted car** reaches the others: the server dropped it.
- The game makes the people nearest to the player first, and reads the shorter messages.
- 0.9.9.2 still plays on the new server, and this game on the old one. Simulated only. See
  `docs/online.md`, "Hundreds of players".

## The native engine, made on the player's PC (0.9.9.3, 2026-12-30)

- **What it is.** The title's own program converted to run by itself, with our engine as a library
  (`larp_runtime.dll`), in place of `7th.exe` loading it. The converter is upstream's
  (`tools/larp-convert`, `tools/scarlett-gut`).
- **It is never published.** The converted program is made from the title's. A release has the
  converter, its tables and our two libraries in `bin/native-tools`; the launcher makes
  `bin/7th-natif.exe` from the player's own copy before the first start, about 30 seconds
  (`native_beside.rs`). An update or the online files bring another library, so it is made again.
- **The way back.** `7th.exe` stays. It starts when the switch "Nouveau moteur" is off
  (`[launcher] native = "off"`), when the converter refuses the copy of the game (only 1.0.2.1 is
  accepted), under Wine, or after the native one ended with a fault before it ever ended well.
- **Its shaders are its own**, in `cache-native`: the first start prepares them again.
- **Not seen yet**: a long story session, frame generation with it, mods with it, another PC than
  ours, AMD or Intel cards. `water_order.rs` (foam that flickers on small waters) has no native
  counterpart.
- The figure of 43.0 against 38.7 fps in `docs/rd-v1.md` is one run each on one PC, before the
  online mode was added to it, with a shader heap of 2048 MiB in the NVIDIA profile. It is not
  the published files'.

## The native engine starts with a mod in the sound's way (0.9.9.4, 2026-12-30)

- The first start of 0.9.9.3 outside our trials stopped: `incorrect HAL IAT target for
  XApuDequeueResult`. A radio mod wraps the sound decoder's results, and the engine refused every
  call of the title that did not lead to its own library. The launcher went back to `7th.exe`.
- Now another function may stand there when mods are on (`native/run.rs`, `is_code`); the log says
  `a mod answers this call before the engine does`. With mods off it is still refused.
- The launcher tries the native engine again by itself, since the library is another.

## Shops in 3D, flats, benchmark with a loading screen (0.9.9.5, 2026-12-31)

- **Every shop's list** shows the thing itself, turned with the mouse, over the shop seen through a
  blurred glass (`larp_ui`: `Painter::glass_around`, `Painter::picture`). The cards take the photos an
  administrator had taken from F6. The game's own shop programs, tried for a day, stay off.
- **Homes**: a building split in flats given to one person each, storage points in the world, homes
  sold at their real doors, ten furnished interiors, any home deleted by an administrator.
- **Filming tools** for administrators: no interface (F7), a way for the camera, an hour, a weather.
- **Benchmark** (`larp-bench`, `load.rs`): each scene loads behind a loading screen before it is
  flown, frame generation is held off meanwhile. The route changed: older runs do not compare.
- **Picture**: raw reflection rays are no longer given to Ray Reconstruction, glass has a surface of its
  own, the fog's grid is evened out; on cards of 12 GB and more the shadows, the reflections and
  the streamed textures are held higher. The switches are in `docs/environment-variables.md`. No
  figure is claimed for any of it.

## Stability, small PCs (next version, from 2026-12-31)

Not seen in game yet. No figure is claimed.

- **Stops the game can go on from**, in both engines (`larp_loader::enable_title_guards`): the null kind
  on the title screen, a script asking an object that is gone, the frame pool asked before its set-up,
  the frame-stall break. Each resumes at exactly its known places after a check of the bytes; anything
  else still goes to the crash report. The log says `title guards` with what is on.
- **A frozen game**: the lock of a motion task that nobody gave back (`freeze.rs`), after which the
  title's own watchdog ended the session. Threads that sleep too long on one are named in the log.
- **Long sessions**: 3000 world objects in place of 1500, 60000 named ones in place of 40000
  (`object_room.rs`).
- **In-game videos** had no colour table and stayed black (`bink_native.rs`). Startup movies "off" no
  longer blanks the televisions of the world.
- **Processors**: 8 recording threads on those of 8 performance cores, and of 12 to 15 threads.
- **Launcher** (`advice.rs`): the preset for the card's memory is marked, and chosen on a new install; a
  heavier one says so; a page file too small, an old driver, the power saver are said. After a crash, a
  card at the top of the home screen says what happened and offers repairs: without mods, a lighter
  preset, the other engine, the shaders again, the settings of before, the logs.
- **Radeon RX 6000**: the launcher sets `LARP_NO_LIVE_QUADS=all` for these cards alone, under Windows
  (`launch.rs`, `card_vars`): their driver faults on killed pixels as the world loads. Their shaders
  are made again once. Not tried on such a card by us.
- **Graphics side** (R&D journal, 31/12 in `docs/rd-v1.md`): 19 fixes of open pull requests for hangs, 8 GB
  cards, saves refused for want of memory, and frame rates that stay low after a fire.
- **The logs' zip** now has `play.log.err`, the crashed session and the online crashes. It left them out,
  so a player's report did not say why the game stopped.
