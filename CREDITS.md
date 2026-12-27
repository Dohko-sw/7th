# Credits and Build Lineage

## 7th: what this build is

7th (0.9.5) is a fork of **Larp More Better 0.9.0 "Moonshot"** (upstream commit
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
| Native benchmark | A camera flight over ten zones (192 s) started from the launcher; one record per present, real frames joined into scenes scored the VItals way (FPS, 1 % low, p99, hitches with causes, microstutters), and per frame the CPU phase split from the flight ring (game, submit window, present wait, pipeline waits, streaming), GPU busy, draws, VRAM, RAM, pipelines waiting. `run.json`, `frames.csv`, `rapport.txt` in `benchmarks\<stamp>\`. | Numbers instead of a stopwatch: the reference 1.0 (DLSS quality + RR, FG off, 1080p, RTX 5070 Ti, i9-10900K) reads 34.2 fps, CPU 28.4 ms per frame against GPU 20.2 ms, 96 % of the CPU inside the submit window; that is what the 1.0 work aims at (60 fps native). |
| In-game interface | The F10 panel redone in French in the VItals style (opaque panel on the left edge, tabs, toggles, steppers), a live strip and a results screen for the benchmark, a key-binding panel that takes every key and mouse button with the two mouse sensitivities, new bindable controls, a full-screen pipeline compilation screen. | Everything the fork adds is reachable in the game, in French, without the launcher. |
| Launcher | A new store-style launcher (`7th-launcher.exe`): home with play and preset, grouped settings with French titles and help, Mods tab (VISE installed from its releases on request), Benchmark tab (runs, comparison of two runs, Discord posting only on a click, the webhook never shown), pipeline cache preparation, a first-launch configuration (game folder, saves, shaders), one window at a time, round icon on both executables. | One place for the whole install; nothing is sent anywhere without the user's click. |
| Online mode | In preparation, locked in public builds (`--features online` of the launcher). | Not a shipped feature yet. |

Not changed on purpose: shader translation, pipeline blob scoping, the
texture compaction and trimmer tiers, upstream's platform gates (`is_amd()`,
`on_wine()`). The 7th changes are gated per feature and each has its off
switch in `docs/environment-variables.md`.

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
