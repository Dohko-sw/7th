# Credits and Build Lineage

## 7th: what this build is

7th (0.9.9.9) is a fork of **Larp More Better 0.9.0 "Moonshot"** (upstream commit
`033aa7c`, GPL-3.0-or-later), itself the chain of releases below. Every
upstream credit stands; this section says only what 7th changed on top and
what was gained, with the measurement behind each figure when there is one.
The full record, with files and switches, is `docs/dohko-changes.md`; the
engine research with its numbers is `docs/rd-v1.md`.

| Area | What 7th changed | What it gives |
|---|---|---|
| Video memory on long sessions | Under 19.5 GB the upstream anti-thrash law kept every empty heap while the card was under its target, so the layer's own free space grew for hours. 7th bounds that free space (`SpareUnderTarget`, budget/32 clamped to 256 MiB to 1 GiB, released after a hold) and trims empty card heaps beyond a spare per kind; `vram_minute_summary` reports what is held and what was released. | On a 50-minute session of the base the layer had grown by 2.8 GB, 1.6 GB of it free space inside its heaps; that part is now capped, and the log says how much was released. |
| CPU waits | The title's own fence wait is a busy loop; upstream's detour (spin, then `WaitOnAddress`) is now on by default. The frame-generation pacer waits on a wake event instead of polling every 250 us. The frame limiter spins only what its timer's measured lateness needs (150 us to 1.2 ms) instead of 1.2 ms before every deadline. The rumble and SDL input threads wake 2 to 25 times less often. | Fewer cores burnt in waits at the same frame rate; the gain is in CPU busy time, not in a measured fps delta: the benchmark below exists to measure the next steps. |
| Translation threads (R&D lot 4) | `LARP_DEFER_LISTS` defaults to `auto`: command-list translation leaves the title's threads for translation threads of our own when a one-second-per-side trial says so; `LARP_EVEN_FRAMES` then evens out the time between frames. Upstream shipped the mechanism off. | No gain shown in `auto`, the shipped mode: 35.8 and 36.1 fps against 36.2 with it off (RTX 5070 Ti, i9-10900K, one or two runs each, the same build varies from 36 to 39 fps). Forced on with 4 threads it reads 40.5 fps, with less even frames. |
| Ray Reconstruction on the hosted layout | G-buffer guides handed to Ray Reconstruction on the hosted layout, so the reference runs with RR are valid; native PC bindless stays off by default on the hosted layout (0.9.0's path drew nothing there). | RR usable on the hosted layout; a first-launch black screen on 0.9.0 fixed. |
| Native benchmark | A camera flight over seven scenes (109 s) started from the launcher; one record per present, real frames joined into scenes scored the VItals way (FPS, 1 % low, p99, hitches with causes, microstutters), and per frame the CPU phase split from the flight ring (game, submit window, present wait, pipeline waits, streaming), GPU busy, draws, VRAM, RAM, pipelines waiting. `run.json`, `frames.csv`, `rapport.txt` in `benchmarks\<stamp>\`. | Numbers instead of a stopwatch: the reference 1.0 (DLSS quality + RR, FG off, 1080p, RTX 5070 Ti, i9-10900K) reads 34.2 fps, CPU 28.4 ms per frame against GPU 20.2 ms, 96 % of the CPU inside the submit window; that is what the 1.0 work aims at (60 fps native). |
| In-game interface | The F10 panel redone in French in the VItals style (opaque panel on the left edge, tabs, toggles, steppers), a live strip and a results screen for the benchmark, a key-binding panel that takes every key and mouse button with the two mouse sensitivities, new bindable controls, a full-screen pipeline compilation screen. | Everything the fork adds is reachable in the game, in French, without the launcher. |
| Launcher | A new store-style launcher (`7th-launcher.exe`): home with play and preset, grouped settings with French titles and help, Mods tab (VISE installed from its releases on request), Benchmark tab (runs, comparison of two runs), pipeline cache preparation, a first-launch configuration (game folder, saves, shaders), one window at a time, round icon on both executables. | One place for the whole install; nothing is sent anywhere without the user's click. |
| Deferred lists (engine D) | The engine prepares the pictures on threads of its own from the start of the session; before, a trial could leave it in the slow mode for a minute or two. | No separate figure. The 38.7 fps against 36.3 once given here (frame generation off, RTX 5070 Ti, i9-10900K) compared a build with fat LTO to one without, so it mixes this change with the compiler's. The published 0.9.9 was built without fat LTO; the later ones have it, and their published files were not measured. Not compared with upstream 0.9.0. |
| Native engine | The launcher converts the player's own copy of the title with upstream's converter and starts that, with 7th's engine as its library; `7th.exe` stays as the way back. | No figure for the published files. One run each on one PC gave 43.0 against 38.7 fps before the online mode was added. |
| Online mode | One open world for several players, its files installed by the launcher on request. The people behind the counters are told by their models, from Kerosene's list of people (MIT, by way of FasterMP). | Optional; the story mode is the same without it. |

The online mode's arrival in freeroam, its map and its ped creation follow
methods worked out by others, adapted here under GPL-3.0-or-later:

- [VI:MP](https://github.com/VI-MP/VI-MP) (GPL-3.0): ending the story by
  request, the release of the player, the full map and its fog, the story's
  icons and missions, the held pause, the change of body, the polling of the
  creation task. Parts of `crates/larp-online/src/guard.c` and `engine.rs`
  are adapted from its client.
- ViceHook (MIT, Copyright (c) 2026 Ethan Aldrich): the ped creation task,
  through VI:MP.
- [FasterMP](https://git.gtahub.st/FasterMP/FasterMP) (GPL-3.0): refusing the
  start of the story's scripts, which ones a shared world keeps, and reading
  and changing what a person wears (outfit code, parts by TideOPL), showing
  the map's places, reading and changing the player's money, making a ped in a
  look put together from pieces (`faces.rs`), and a body's build and size
  (`shape.rs`).
- The body's build, through VI:MP and FasterMP: KLVS and Z-ROX (body shape),
  SixNG by holdmysocks (size), Kerosene (MIT) and the Modmee character editor
  (GPL-3.0) (the names of the controls).
- FasterMP also for turning the game's own phone off (`apps/larp/src/online.rs`) and
  for showing a web page over the game's window (`crates/larp-phone`).
- [Sky Phone](https://github.com/sky-systems/sky_phone) (GPL-3.0, Sky-Systems): the
  interface kit, fonts (Inter, OFL-1.1) and frame of the online phone, taken when its
  page is built (`phone/build.py`).
- Pascal Editor (MIT, Copyright (c) Pascal Group Inc.): how the interior editor's walls meet,
  cut each other and carry their openings and objects (`crates/seventh-house/src/edit`).
- threejs-sims-house-builder (MIT, Copyright (c) Bassem Chagra): the interior editor's way of
  working, its arrows on the walls and its catalogue below the picture.
- [Kerosene](https://github.com/ACDevkit/Kerosene) (MIT, ACDevkit): the names of the game's objects
  the interiors are furnished with (`crates/seventh-house/data/catalogue.txt`), and of
  its vehicles (`crates/seventh-house/src/vehicles.txt`).
- [Lucide](https://lucide.dev) (ISC): the line drawings of the homes' page (`home/`), whose font is
  Inter (OFL-1.1).
- FasterMP also for the calls that give a weapon, rounds and health and repair a
  vehicle (`shops.rs`; the filling of rounds after Kerosene, MIT), ViceLink for the
  weapons' names and the bank's script, and the Leonidapedia script listing for how
  the game opens its shops.
- FasterMP also for how the cash machines of the streets are found (`machines.rs`; their
  models from Kerosene's object database, MIT), the game's marks on the ground (`circle.rs`) and the icons that stay
  on the map at every zoom (`atlas.rs`).
- FasterMP also for the bones of the other players: which functions of the game they go
  through, which of them an animation moves, how they are written and played on the sender's
  clock (`crates/larp-online/src/pose`, `crates/seventh-proto/src/pose.rs`, after its
  `mods/sixm/src/pose.rs`), and for the weapon in a copy's hand (`arms.rs`).
- Fights between players (`crates/larp-online/src/fight`, `online/server/src/fights.rs`), all
  modified: FasterMP (`mods/sixm/src/{combat,world,health_baseline}.rs`: a copy that can be fought,
  hits read from its health, what the game leaves out of a hurt, the shots shown and with which
  weapons), VI:MP (`client/{combat.h,combatsync.h}`: whose doing a hit is, one blow once, a copy
  only the player hurts, the knockout, the guard against the copies' own harm). The server's
  limits: Based on ReVIvedMP (https://revive.mp).
- FasterMP also for the player's inventory: how it is laid out, how a count in it is changed or a
  new thing booked, and the order in which belongings are given back
  (`crates/larp-online/src/bag.rs` and `things.rs`, after `mods/sixm/src/items.rs` and `bank.rs`,
  GPL-3.0), these after VISE and Kerosene (MIT); and that a mark in the inventory's wardrobe
  draws nothing on a body (`marks.rs`).
- FasterMP also for how the story shows a race (`crates/larp-online/src/race.rs`, `race_paint.rs` and
  `natives.rs`, after `mods/sixm/src/race.rs`, `mods/sixm/src/ui/race_hud.rs` and
  `apps/sixm-server/resources/race`, GPL-3.0-or-later): the checkpoint and what it is given, the
  place and the measures of the numbers.
- The weapons' names (`crates/seventh-proto/src/weapons.tsv`): Menyoo DX12 (MIT, joeplenty),
  through ReVIved.
- The map's icons (`crates/larp-online/src/legend.rs` and its part of `guard.c`): VI:MP
  (`client/blip_scale.h`, `client/blip_legend.h`, GPL-3.0), modified: how an icon's size is worked
  out, and how one is put in the list beside the map, which it has after VISE (MIT). FasterMP
  (GPL-3.0) for the one that does not stay at the minimap's edge.
- Trailers (`crates/larp-online/src/tow.rs`): VI:MP (`client/tow.h`, `client/towsync.h`,
  GPL-3.0-or-later), modified: the game's calls that hook one on and off and tell what hangs behind a
  truck, and that both are placed by their poses, going through each other, on the other screens.
- The game's gun shop online (`crates/larp-online/src/gunshop.rs`, `fittings.rs`): the Leonidapedia
  script listing for how the game comes to start its shops and changes a weapon's parts, and
  FasterMP for its table of the game's commands.
- FasterMP also for how the game counts a player out of its map and is told otherwise
  (`house/shapes/bounds.rs`, from its `stock_world.rs`).
- FasterMP also for how a robbery is told (`deeds.rs`) and the numbers of the
  player's own actions (`natives.rs`).
- FasterMP also for the call that raises the player's stars (`natives.rs`), and Kerosene (MIT, ACDevkit)
  for which banks can be walked into (`crates/seventh-house/src/rob.rs`) and the ways of standing (`yas.rs`).
- FasterMP also for an icon of our own on the map (`crates/larp-online/src/letter.rs`, after
  `mods/sixm/src/map_numbers.rs` and `game_picture.rs`, GPL-3.0, modified; the list of icons and the
  record of one are VISE's findings, MIT) and for the styles that give an icon its colour (`atlas.rs`).
- FasterMP also for shapes of our own in the game: a model under a key of ours filled with our
  corners while the game loads it, its collision and its picture (`crates/larp-online/src/house/shapes`,
  adapted from `mods/sixm/src/own_models`, GPL-3.0), and for how objects are placed and lights
  drawn (`house/scene.rs`) and the clock is set and held (`house/night.rs`).
- The homes players draw (`crates/seventh-house`): Pascal Editor (MIT,
  Pascal Group Inc.) for how walls, openings and items hang together, and
  threejs-sims-house-builder (MIT, Bassem Chagra) for the build mode; no code taken in the
  shapes. The names of the game's objects: Kerosene (MIT, ACDevkit).
- FasterMP also for how an ambient animation or a clip is started on a body (`homes/act.rs`);
  the list of these animations: Kerosene (MIT, ACDevkit).
- SixMP's research notes (Kane & Kai, CC BY 4.0), through FasterMP: the
  personalities of the game's own two that a player's body needs (`body.rs`).
- [VI:MP](https://github.com/VI-MP/VI-MP) and FasterMP's sixm (GPL-3.0), which measured
  how other people's peds are walked and their vehicles driven: the rules and numbers of
  `walk.rs` and `cars.rs`, after VI:MP's `follow.h`, `gait.h`, `passenger.h` and
  `driveVehicle`, and sixm's `walk.rs` and `ride.rs`; GotTwoApples by TideOPL, through them.
- VI:MP also for the game's own actions in the world, where they are and what pauses one
  (`grasp.rs`, after `client/native_interactions.cpp`); FasterMP for the button they are on.
- FasterMP also for how the map opens on its own tab with its input (`solo.rs`, after `money_hud.rs`).
- FasterMP also for the wheel and pedals of the others' vehicles and what keeps those whole
  (`pedals.rs`, `shield.rs`, `guest.rs`, `cars.rs`, after `carinput.rs`, `puppets.rs`, `race.rs`,
  `crossings.rs` and `world.rs`; portions based on GotTwoApples by TideOPL and contributors), with
  VI:MP (`animsync.h`, `drivetrainread.h`, `boomshield.h`) and ViceLink (`vehicles.rs`: the proofs).
- FasterMP also for the shared weather (`sky.rs`: its names, what may follow what, a change by
  parts) and the players' dots on the map (`whereabouts.rs`, after `playerblips.rs`).
- FasterMP also for the one clock of the traffic lights (`house/shapes/signals.rs`), who makes the
  street of a place and how a passer-by goes on in another player's game (`street.rs`).
- VISE (MIT, `core/src/cash.cpp`): the money functions, through FasterMP.
- ReVIved (GPL-3.0): the positions of the shops and activities
  (`crates/larp-online/src/atlas_places.rs`) and of three places a new character may begin at
  (`online/server/src/starts.rs`).
- FasterMP also for the coarse height of the whole map (`relief.rs`).
- ViceLink (GPL-3.0): the list of the looks a person's model has, and the names of
  the switch and temperament commands (`solo.rs`).
- FasterMP also for the seven speeds of time, the focus and its bar (this last after
  KeepMyHUD by neocromicon, MIT), and VI:MP for the settings of the notices
  (`crates/larp-online/src/solo.rs`).
- The people and traffic of the streets (`crates/larp-online/src/crowd.rs`), all
  modified: VI:MP (how the streets are emptied, whose game makes those of a place, a
  car's preset and paint), FasterMP (the entity pools, the paint's list) and ViceLink
  (the population types, the density caps, the records of what the game is deleting).
  The preset: Based on ReVIvedMP (https://revive.mp). The paint's list and the
  traffic: Based on GotTwoApples by TideOPL and contributors:
  https://github.com/TideOPL/GotTwoApples
- [VISE](https://github.com/letilav0/VISE) UI kit (MIT) and FasterMP: the measures of
  the game's menus and of its small map, which the online interface follows
  (`look.rs`; no code taken).
- [Kerosene](https://github.com/ACDevkit/Kerosene) (MIT): taking clothes off by
  category, the list of people and the list of tattoos.
- [Menyoo DX12](https://github.com/joeplenty/menyoo-dx12) (MIT), as published in
  [x3Vice](https://github.com/Alexr03/x3Vice) (MIT): the names of the clothes.
  Notice in `crates/seventh-proto/LICENSE-WARDROBE.txt`.

Not changed on purpose: shader translation, pipeline blob scoping, the
texture compaction and trimmer tiers, upstream's platform gates (`is_amd()`,
`on_wine()`). The 7th changes are gated per feature and each has its off
switch in `docs/environment-variables.md`.

### Fixes taken from open larp-more-better pull requests (GPL-3.0-or-later)

- BUZZARDGTA: the null kind on the title screen (PR 1402), the frame pool asked before its set-up and
  the frame-stall break (1370), scripts that ask an object that is gone (1389), more room for the
  world's objects (1388), the locks of the motion tasks (1401).
- Misteriouce: the weather watchdog (1182). 3xbz: recording threads on processors of 8 cores (1107,
  1045). sikrohytv125: the colours of the in-game videos (1335). davemathews12: damaged game files
  named after a crash (880). The Radeon RX 6000 setting is after PR 874.
- The graphics and streaming fixes of 31 December: BUZZARDGTA (1371, 1412, 1413, 1414, the last after work
  of Sinkleberg and Rssln-0o0), davemathews12 (876, 878, 879, 884, 885, 890), Misteriouce (1184, 1186),
  sikrohytv125 (1339, after VIctory Suspect 2.2.1 by DKSus17), LaciaMemeFrame (854), Anon0ne (868), Vemast
  (998), binu3b3 (1142), ItsJustAGameG (1274), MoncefAfif (1346). Parts of 854 and 884 are after
  relaymlg's work in GTA Hub (pull requests 146 and 152).

## Upstream foundation

This project is a branch from [larp-frontier](https://git.gtahub.st/cuddlyblanket/larp-frontier) from CuddlyBlanket on Forgejo (not on github, but it is GPL-3.0-or-later). It is specifically on the 0.6 branch and is trying to be compatible with the 0.6 launcher specifically from larp-frontier (`3355eda`). It includes the Xbox Series GDK loader, some host modules, a d3d12 translation layer and a shader compiler.

## Release chain from `larp-frontier` (`3355eda`) to `v0.6.3`

The larp-more-better repository is a set of larp-frontier changes recorded in a series of commits from the base 3355eda commit.

Every tagged release, the full engine source is committed at the root of the repository and the launcher source is at launcher/

The BUILD.txt file is a text file that is included in Windows archived files that details the engine commit and SHA256SUMS.txt is another text file that has checksums of binaries.

| Release | Engine / tag commit | Crates and paths | Recorded changes on top of `larp-frontier` (`3355eda`) |
|---|---|---|---|
| `v0.6.0` | `fe98c7b` | `crates/larp-gpu/`, `crates/larp-shader/`, `crates/larp-hle/`, `launcher/` | Parallel four-packfile `cache-v06` precompilation, 8 to 10 GB VRAM streaming cap with WDDM spill guard, planar and interior mirror constant-binding recovery (`#22`), free core placement on Intel hybrid CPUs (`f10205c`), DLAA mip-bias cap (`#46`, `ea948d4`), submerged-volume column-partition fix (`#90`, `moistman7`), native `5120x2160` ultrawide (`#124`, `33b5dfc`), and standalone Rust Desktop Launcher (`launcher/`) |
| `v0.6.1` | `5d9aea1` | `crates/larp-gpu/`, `crates/larp-ingame-ui/`, `packaging/frontier-launcher/` | Dedicated present-queue and 10-bit HDR10 Quick Side Panel and HUD rendering, wrapping menu navigation, `tree_tessellation_enabled` defaulting to `off` (`030a9dd`), and live presented FPS with active frame generator in the compact HUD (`04952d1`) |
| `v0.6.2` | `47542cc` (`a712fff`) | `crates/larp-shader/`, `crates/larp-ingame-ui/`, `packaging/frontier-launcher/` | Opt-in controller `Start+Select` chord (`a88b126`), live-lane gating and 32-bit tile-flag reads in the four tiled shadow classifiers (`490c1c5`), single-wave shared-memory merge barriers (`4d2ba45`), `LARP_TILED_SHADOWS=stripped` dispatch order (`cfdb762`), and `shader_replace = auto` (`406c3b8`) |
| `v0.6.3` | `5c6340c` (`e605cbd`) | `crates/larp-shader/src/emit/`, `crates/larp-gpu/src/perf_flags.rs`, `launcher/compat/v0.6/` | Zero bundled replacement shaders (`bin\shader-replace\` removed), native `CS_SortRayTiles` (`a1bf269d5b19f025`) and `b1317a69b11072be` radix-sort translation (`c4b86a9`, `64b80db`, verified with `zecadinha` and `skodar`), and conservative default-off `LARP_HEAP_PASS_CLAIM`, `LARP_DEEP_BARRIERS` and `LARP_COPY_BATCH_BARRIERS` across engine and launchers (`e605cbd`) |
| `v0.8.0` | `4f79012` / launcher `f2d40e6` | `crates/`, `apps/`, `launcher/` | Fat-LTO + PGO portable `x86-64-v3` and Zen 5 builds, 2 MB Large Pages (`MIMALLOC_ALLOW_LARGE_OS_PAGES=1` + Win32 LSA helper + UAC split-token detection), VBS/HVCI & Power Saver preflight warnings, NVIDIA Streamline FG (`skodar`), Beer RR raw reflections & varied weather (`Beer`), Vodka shader optimizations & `#4044`/`#4224`/`#4312` fixes (`Vodka`), DualSense USB/Bluetooth PS5 haptics (`dualsense-ps5-compatibility`, `DualSense PS5 Parity`, `SAxense`), NVIDIA foliage flicker (`alfredhermesthethird`), far-lamp `TextureCubeArray` (`#248`/`#129`), Vignette-OFF bilateral-grid fix, DLSS SR idle-release hitch fix, live DLSS mode switch (`#305`, `EmanuelErnesto`), 5K/ultrawide lighting tiles (`#284`, `plt-ops`), PS5 Pro preset (`Feroz`), water disturber order (`#217`, `@Phantom`), Intel XeSS 3.0.2 bundling, and unified `lmb.toml` settings/presets |
| `v0.8.1` | `ec5b73a` / launcher `dae869d` | `crates/`, `apps/`, `launcher/` | Beer RR ray capture after culling and restored water/glass guide layers (`Beer`), Beer RR on in the PS5 Pro and High End PC presets, `D16_S8` depth-bias scaling for headlight shadow ripples (`Beer`), `#4020` mip-streaming repair and complete-texture guard (`Vodka`), 12 GiB+ mip-pressure recovery, MVFG backend, RTX 40-series `3x`-`6x` MFG and RTX 20/30-series external MFG proxy rule, FG Camera Mode with non-16:9 Synced (GPU) fix, `Streamline (Skodar)` label (`skodar`), Sony-only DualSense haptics with Xbox rumble restored, personal `card_budget`, v0.6.3 frosted-glass HUD and 27 advanced F10 rows (RenoDX HDR sliders), and launcher self-contained Large Pages setup, bounded cache carry, DLC reconciliation, strict NVIDIA profile probe, one-click pagefile fix and PS5 Pro preset parity |

## Reproducing a release from source

Building from source is possible but it does require some specific things:
windows 10 or 11 64 bit
Visual studio 2022 build tools with c++ support
The windows sdk
rust 1.98.1. You can pin this version in rust-toolchain.toml file.

It seems that the bin/larp.exe binary is built for x86-64-v3 with the dist Cargo profile and the bin/larp-znver5.exe is built with znver5 and the release-znver5 profile.

This file is used to ensure parity between launcher/compat/v0.6/ and Desktop Launcher settings as well as pinning engine shas.

```powershell
# 1. Verify workspace tests
cargo test --workspace --locked

# 2. Build bin\larp.exe (x86-64-v3 Fat-LTO profile)
$env:RUSTFLAGS = "-C target-cpu=x86-64-v3"
cargo build --profile dist --locked --target x86_64-pc-windows-msvc -p larp

# 3. Build bin\larp-znver5.exe (AMD Zen 5 Fat-LTO profile)
$env:RUSTFLAGS = "-C target-cpu=znver5"
cargo build --profile release-znver5 --locked --target x86_64-pc-windows-msvc -p larp

# 4. Test and build larp-launcher.exe
Set-Location launcher
Remove-Item Env:RUSTFLAGS -ErrorAction SilentlyContinue
cargo test --locked --release
cargo build --locked --release --target x86_64-pc-windows-msvc -p larp-launcher
```

## Third-party notices

See [`LICENSE`](LICENSE) for the `GPL-3.0-or-later` license text and [`packaging/frontier-launcher/THIRD-PARTY.txt`](packaging/frontier-launcher/THIRD-PARTY.txt) for unmodified redistributable runtime libraries, statically linked open-source libraries (`libdeflate` 1.27 under `MIT`, `libopus` 1.5.2 under `BSD-3-Clause`) and `RenoDX` (`MIT`, Carlos Lopez / `clshortfuse` and contributors).

## Third-party code added by the 7th fork

- `third-party/vitals-host-0.3.4/`: the `vitals-host` crate of [VItals](https://github.com/MistaOmega/VItals) by MistaOmega, MIT (licence in the folder). Publishes per-frame facts to the VItals benchmark.
