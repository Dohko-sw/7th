//! A finished run and its files (`docs/benchmark.md`, sections 2 and 5).
//! The JSON schema below is shared by the engine (writer) and the launcher
//! (reader): fields are only added, never renamed; `SCHEMA` rises when a
//! score changes meaning. The engine lot adds `csv`, `Store` and
//! `report_fr` here; the launcher reads `Store::latest`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::real::{Count, join};
use crate::stats::{hitches, microstutters, p99};
use crate::ui::{Bound, Cause, Health, Memory, Phases, SendState, SendTarget};

pub const SCHEMA: u32 = 1;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Run {
    pub schema: u32,
    /// UTC stamp `YYYYMMDD-HHMMSS`, also the folder's name.
    pub id: String,
    pub engine: Engine,
    pub hardware: Hardware,
    pub preset: Preset,
    pub route: String,
    pub route_hash: String,
    pub overall: Stats,
    pub scenes: Vec<SceneRun>,
    /// French sentences about what could make the score mislead.
    pub notes: Vec<String>,
    /// Filled by `diagnosis` when the run is finished.
    #[serde(default)]
    pub health: Health,
    #[serde(default)]
    pub headline: String,
    #[serde(default)]
    pub advice: String,
    /// The engine's `LARP_*` environment variables at the end of the run,
    /// sorted, secrets masked (`larp_env`); for A/B comparisons.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub env: BTreeMap<String, String>,
    /// Where the real frames' time went, averaged over the run (section 5.1).
    /// Zero in runs written before the phases existed.
    #[serde(default)]
    pub phases: Phases,
    #[serde(default)]
    pub memory: Memory,
    #[serde(default)]
    pub cpu_p99_ms: f32,
    #[serde(default)]
    pub gpu_p99_ms: f32,
    /// Real frames that waited on a pipeline still being made.
    #[serde(default)]
    pub pipelines_missing: u32,
    #[serde(default)]
    pub draws_avg: f32,
    /// The live settings as `section.key` -> `lmb.toml` token, from the
    /// in-game catalog, when the engine fills them; the proposal reads them
    /// over `preset` (section 9). Empty in older runs.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub settings: BTreeMap<String, String>,
    /// The keys the in-game menu cannot change on this PC or in this
    /// session (`section.key`): never proposed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub locked: Vec<String>,
    /// The frame rate the player asked for before the run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_fps: Option<u16>,
    /// What `tune::propose` said of this run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal: Option<crate::tune::Proposal>,
    /// The run's rank in its tuning session, from 1; 0 outside a session.
    #[serde(default)]
    pub iteration: u8,
    /// Shared by the runs of one tuning session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// The changes applied before this run in its session, in order, so
    /// that a later proposal never undoes them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub applied: Vec<crate::tune::Change>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Engine {
    /// `7th`.
    pub name: String,
    /// `CARGO_PKG_VERSION` of the engine.
    pub version: String,
    /// The first line of `bin\BUILD.txt` next to the executable, when present.
    pub build_stamp: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Hardware {
    pub cpu: String,
    pub gpu: String,
    pub driver: String,
    pub vram_mib: u64,
    pub ram_mib: u64,
    pub width: u32,
    pub height: u32,
    pub refresh_hz: Option<f32>,
    pub windows: String,
}

/// The live overlay settings at the start of the run, as the French option
/// texts the player sees. Built by the host (`larp-hle`), stored as given.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Preset {
    pub name: String,
    pub upscaler: String,
    pub quality: String,
    pub frame_gen: String,
    pub ray_reconstruction: String,
    pub rt: String,
    pub path_tracing: String,
    pub resolution_scale: String,
    pub reflex: String,
    pub vsync: String,
    pub cap_fps: String,
}

/// Figures over frame times, all in milliseconds unless named otherwise.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Stats {
    pub frames: usize,
    pub seconds: f32,
    /// Frames divided by time.
    pub fps: f32,
    /// The average FPS of the slowest 1 % of frames.
    pub low_1: f32,
    /// The average FPS of the slowest 0,1 % of frames.
    pub low_01: f32,
    pub p50_ms: f32,
    pub p95_ms: f32,
    pub p99_ms: f32,
    pub worst_ms: f32,
    pub hitches: usize,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct SceneRun {
    pub name: String,
    pub zone_index: u32,
    /// Real frames only, like `frames` and `hitches`.
    pub stats: Stats,
    /// Presents per second, when frame generation made it more than `stats.fps`.
    pub fps_shown: Option<f32>,
    /// Includes frames made by frame generation.
    pub presents: usize,
    /// ms per real frame, in order.
    pub frames: Vec<f32>,
    pub hitches: Vec<Hitch>,
    pub microstutters: Vec<Microstutter>,
    /// Frames in which the camera could not move because no script tick ran.
    pub camera_held: usize,
    /// Where the real frames' time went, averaged over the scene; zero in
    /// runs written before the phases existed.
    #[serde(default)]
    pub phases: Phases,
    #[serde(default)]
    pub memory: Memory,
    #[serde(default)]
    pub cpu_p99_ms: f32,
    #[serde(default)]
    pub gpu_p99_ms: f32,
    /// Real frames that waited on a pipeline still being made (`pso_ms > 0`).
    #[serde(default)]
    pub pipelines_missing: u32,
    #[serde(default)]
    pub draws_avg: f32,
    /// ms of CPU per real frame, in order, 0 when unknown; empty in older runs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cpu_ms: Vec<f32>,
    /// ms of GPU per real frame, in order, 0 when unknown; empty in older runs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gpu_ms: Vec<f32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Hitch {
    /// Seconds into the scene.
    pub at: f32,
    pub ms: f32,
    pub pos: [f32; 3],
    pub cause: Cause,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Microstutter {
    pub at: f32,
    pub ms: f32,
    pub late_ms: f32,
}

/// Everything known about one present, or about one real frame once joined.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Detail {
    /// Seconds into the scene.
    pub at: f32,
    /// Time since the last present.
    pub ms: f32,
    /// The time of the real frame this present completed; `None` for the others.
    pub real_ms: Option<f32>,
    /// Known from the engine's frames-shown-per-present; `None` when unknown.
    pub generated: Option<bool>,
    pub cpu_ms: Option<f32>,
    pub gpu_ms: Option<f32>,
    pub draws: Option<u32>,
    pub shader_misses: Option<u32>,
    pub pso_blocked_ms: Option<f32>,
    pub pos: [f32; 3],
    /// The phases of the engine's flight frame that ended with this present
    /// (section 5.1): the previous present's end to the first command-list
    /// submit (game, scripts, culling, recording). `None` when not seen.
    pub game_ms: Option<f32>,
    /// First submit to last submit.
    pub submit_ms: Option<f32>,
    /// Present call to present return: pacing, V-Sync, swap-chain waits.
    pub present_wait_ms: Option<f32>,
    /// Waits on pipelines still being made, this frame.
    pub pso_ms: Option<f32>,
    /// Texture drain, mip uploads and storage waits.
    pub stream_ms: Option<f32>,
    pub bink_ms: Option<f32>,
    pub submits: Option<u32>,
    pub max_submit_ms: Option<f32>,
    /// Packed frame-generation state (`larp_core::flight::encode_fg_state`).
    pub fg_state: Option<u32>,
    pub rt_compact_count: Option<u32>,
    pub mips_deferred: Option<u32>,
    /// Draws dropped since the last present because their pipeline was not ready.
    pub dropped: Option<u32>,
    /// Memory and pipeline queues, sampled at most every 0,25 s and repeated per frame.
    pub vram_used_mib: Option<u32>,
    pub vram_budget_mib: Option<u32>,
    pub ram_mib: Option<u32>,
    pub pipelines_waiting: Option<u32>,
    pub pipelines_making: Option<u32>,
}

/// The mean of the known values, `None` when none is known.
fn mean(values: impl Iterator<Item = Option<f32>>) -> Option<f32> {
    let (sum, n) = values.flatten().fold((0.0_f64, 0_u32), |(s, n), v| (s + f64::from(v), n + 1));
    (n > 0).then(|| (sum / f64::from(n)) as f32)
}

/// Which side held the frames back: CPU when its time is 10 % over the
/// GPU's, GPU the other way round, balanced in between; unknown without a
/// GPU time or without a CPU time.
pub fn bound_of(cpu_ms: f32, gpu_ms: Option<f32>) -> Bound {
    match gpu_ms {
        Some(gpu) if gpu > 0.0 && cpu_ms > 0.0 => {
            if cpu_ms > gpu * 1.1 {
                Bound::Cpu
            } else if gpu > cpu_ms * 1.1 {
                Bound::Gpu
            } else {
                Bound::Balanced
            }
        }
        _ => Bound::Unknown,
    }
}

/// The phases averaged over real frames; a field nobody measured is 0.
pub fn phases_of(details: &[Detail]) -> Phases {
    let m = |part: fn(&Detail) -> Option<f32>| mean(details.iter().map(part)).unwrap_or(0.0);
    let cpu = mean(details.iter().map(|d| d.cpu_ms));
    let gpu = mean(details.iter().map(|d| d.gpu_ms));
    Phases {
        cpu_ms: cpu.unwrap_or(0.0),
        game_ms: m(|d| d.game_ms),
        submit_ms: m(|d| d.submit_ms),
        present_wait_ms: m(|d| d.present_wait_ms),
        gpu_ms: gpu.unwrap_or(0.0),
        pso_ms: m(|d| d.pso_ms),
        stream_ms: m(|d| d.stream_ms),
        bound: cpu.map_or(Bound::Unknown, |c| bound_of(c, gpu)),
    }
}

/// Start, end and peak of the sampled memory; 0 where nothing was sampled.
pub fn memory_of(details: &[Detail]) -> Memory {
    let span = |part: fn(&Detail) -> Option<u32>| {
        let mut known = details.iter().filter_map(part);
        let first = known.next().unwrap_or(0);
        let (last, peak) = known.fold((first, first), |(_, peak), v| (v, peak.max(v)));
        (first, last, peak)
    };
    let (vram_start, vram_end, vram_peak) = span(|d| d.vram_used_mib);
    let (ram_start, ram_end, ram_peak) = span(|d| d.ram_mib);
    Memory {
        vram_start,
        vram_end,
        vram_peak,
        vram_budget: details.iter().filter_map(|d| d.vram_budget_mib).max().unwrap_or(0),
        ram_start,
        ram_end,
        ram_peak,
    }
}

/// Whether the frame waited on a pipeline being made.
fn waited_on_pipeline(d: &Detail) -> bool {
    d.pso_ms.or(d.pso_blocked_ms).is_some_and(|ms| ms > 0.0)
}

/// `None` without frame generation. A few extra presents are normal and don't count as that.
fn shown_fps(presents: usize, real: &Stats) -> Option<f32> {
    (presents as f32 > real.frames as f32 * 1.1 && real.seconds > 0.0).then(|| presents as f32 / real.seconds)
}

impl SceneRun {
    /// Scores one zone from its presents (joined into real frames by
    /// `real::join`). `presents` is the count of frames shown, generated ones
    /// included; `camera_held` is left at 0 for the caller to fill.
    pub fn new(name: &str, zone_index: u32, presents: &mut [Detail], counts: &[Count]) -> Self {
        let details = join(presents, counts);
        let frames: Vec<f32> = details.iter().map(|d| d.ms).collect();
        let hitches = hitches(&frames)
            .into_iter()
            .map(|i| Hitch { at: details[i].at, ms: details[i].ms, pos: details[i].pos, cause: Cause::of(&details[i]) })
            .collect();
        let microstutters = microstutters(&frames)
            .into_iter()
            .map(|(i, late_ms)| Microstutter { at: details[i].at, ms: details[i].ms, late_ms })
            .collect();
        let stats = Stats::of(&[&frames]);
        let known: Vec<f32> = details.iter().filter_map(|d| d.cpu_ms).collect();
        let cpu_p99_ms = p99(&known);
        let known: Vec<f32> = details.iter().filter_map(|d| d.gpu_ms).collect();
        let gpu_p99_ms = p99(&known);
        Self {
            name: name.into(),
            zone_index,
            fps_shown: shown_fps(presents.len(), &stats),
            stats,
            presents: presents.len(),
            frames,
            hitches,
            microstutters,
            camera_held: 0,
            phases: phases_of(&details),
            memory: memory_of(&details),
            cpu_p99_ms,
            gpu_p99_ms,
            pipelines_missing: details.iter().filter(|d| waited_on_pipeline(d)).count() as u32,
            draws_avg: mean(details.iter().map(|d| d.draws.map(|n| n as f32))).unwrap_or(0.0),
            cpu_ms: details.iter().map(|d| d.cpu_ms.unwrap_or(0.0)).collect(),
            gpu_ms: details.iter().map(|d| d.gpu_ms.unwrap_or(0.0)).collect(),
        }
    }

    /// Replaces the present count with what the engine saw shown (frame
    /// generation makes it more than the presents it sampled).
    pub fn set_shown(&mut self, shown: usize) {
        self.presents = shown.max(self.stats.frames);
        self.fps_shown = shown_fps(self.presents, &self.stats);
    }

    pub fn shown_fps(&self) -> Option<f32> {
        shown_fps(self.presents, &self.stats)
    }

    /// Pipelines that were not ready during the scene, as the hitches' causes tell.
    pub fn shader_hitches(&self) -> usize {
        self.hitches.iter().filter(|h| h.cause == Cause::Shaders).count()
    }
}

impl Run {
    /// Call this once all scenes are in: fills `overall` and the diagnosis.
    pub fn finish(&mut self) {
        self.schema = SCHEMA;
        self.overall = Stats::of(&self.scenes.iter().map(|s| s.frames.as_slice()).collect::<Vec<_>>());
        self.aggregate_scenes();
        let d = crate::diagnosis::diagnose(self);
        self.health = d.health;
        self.headline = d.headline;
        self.advice = d.advice;
    }

    /// The run's phases, memory, percentiles and pipeline count from its
    /// scenes: means weighted by frames, memory from the first to the last
    /// scene, percentiles over every frame's known value.
    fn aggregate_scenes(&mut self) {
        let scenes: Vec<&SceneRun> = self.scenes.iter().filter(|s| s.stats.frames > 0).collect();
        let total: f64 = scenes.iter().map(|s| s.stats.frames as f64).sum();
        let weighted = |part: fn(&SceneRun) -> f32| -> f32 {
            if total <= 0.0 {
                return 0.0;
            }
            (scenes.iter().map(|s| f64::from(part(s)) * s.stats.frames as f64).sum::<f64>() / total) as f32
        };
        let cpu = weighted(|s| s.phases.cpu_ms);
        let gpu = weighted(|s| s.phases.gpu_ms);
        self.phases = Phases {
            cpu_ms: cpu,
            game_ms: weighted(|s| s.phases.game_ms),
            submit_ms: weighted(|s| s.phases.submit_ms),
            present_wait_ms: weighted(|s| s.phases.present_wait_ms),
            gpu_ms: gpu,
            pso_ms: weighted(|s| s.phases.pso_ms),
            stream_ms: weighted(|s| s.phases.stream_ms),
            bound: bound_of(cpu, (gpu > 0.0).then_some(gpu)),
        };
        let first = |part: fn(&Memory) -> u32| scenes.iter().map(|s| part(&s.memory)).find(|&v| v > 0).unwrap_or(0);
        let last = |part: fn(&Memory) -> u32| scenes.iter().rev().map(|s| part(&s.memory)).find(|&v| v > 0).unwrap_or(0);
        let peak = |part: fn(&Memory) -> u32| scenes.iter().map(|s| part(&s.memory)).max().unwrap_or(0);
        self.memory = Memory {
            vram_start: first(|m| m.vram_start),
            vram_end: last(|m| m.vram_end),
            vram_peak: peak(|m| m.vram_peak),
            vram_budget: peak(|m| m.vram_budget),
            ram_start: first(|m| m.ram_start),
            ram_end: last(|m| m.ram_end),
            ram_peak: peak(|m| m.ram_peak),
        };
        let known = |part: fn(&SceneRun) -> &[f32]| -> Vec<f32> {
            scenes.iter().flat_map(|s| part(s).iter().copied()).filter(|&v| v > 0.0).collect()
        };
        self.cpu_p99_ms = p99(&known(|s| &s.cpu_ms));
        self.gpu_p99_ms = p99(&known(|s| &s.gpu_ms));
        self.pipelines_missing = scenes.iter().map(|s| s.pipelines_missing).sum();
        self.draws_avg = weighted(|s| s.draws_avg);
    }

    pub fn presents(&self) -> usize {
        self.scenes.iter().map(|s| s.presents).sum()
    }

    pub fn shown_fps(&self) -> Option<f32> {
        shown_fps(self.presents(), &self.overall)
    }

    pub fn microstutters(&self) -> usize {
        self.scenes.iter().map(|s| s.microstutters.len()).sum()
    }

    pub fn camera_held(&self) -> usize {
        self.scenes.iter().map(|s| s.camera_held).sum()
    }

    /// `7th 1.0.0 (stamp)`.
    pub fn engine_label(&self) -> String {
        let mut s = format!("{} {}", self.engine.name, self.engine.version);
        if !self.engine.build_stamp.is_empty() {
            s.push_str(&format!(" ({})", self.engine.build_stamp));
        }
        s.trim().to_owned()
    }

    /// Why comparing the two would mislead, or `None` when it's fair. French.
    pub fn mismatch(&self, other: &Run) -> Option<&'static str> {
        if self.route_hash != other.route_hash {
            Some("un autre parcours")
        } else if (self.hardware.width, self.hardware.height) != (other.hardware.width, other.hardware.height) {
            Some("une autre résolution")
        } else if (&self.hardware.gpu, &self.hardware.cpu) != (&other.hardware.gpu, &other.hardware.cpu) {
            Some("un autre PC")
        } else {
            None
        }
    }
}

/// The UTC stamp `YYYYMMDD-HHMMSS` of a Unix time, the run's id.
pub fn stamp(unix_secs: u64) -> String {
    let days = unix_secs / 86_400;
    let rem = unix_secs % 86_400;
    let (h, m, s) = (rem / 3600, rem % 3600 / 60, rem % 60);
    // Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if mo <= 2 { y + 1 } else { y };
    format!("{y:04}{mo:02}{d:02}-{h:02}{m:02}{s:02}")
}

/// What a variable's value is replaced with in the run files.
pub const MASKED: &str = "<masqué>";

/// The `LARP_*` variables of `vars`, sorted by name; a value whose name
/// contains `TOKEN`, `SECRET`, `KEY`, `PASSWORD` or `WEBHOOK` is replaced
/// with [`MASKED`], so that `LARP_ONLINE_TOKEN` never reaches a file.
pub fn larp_env(vars: impl Iterator<Item = (String, String)>) -> BTreeMap<String, String> {
    vars.filter(|(k, _)| k.starts_with("LARP_"))
        .map(|(k, v)| {
            let upper = k.to_ascii_uppercase();
            let secret = ["TOKEN", "SECRET", "KEY", "PASSWORD", "WEBHOOK"].iter().any(|w| upper.contains(w));
            (k, if secret { MASKED.to_owned() } else { v })
        })
        .collect()
}

/// The first line of `frames.csv`. Columns are only ever appended.
pub const CSV_HEADER: &str = "scene,frame,at_s,present_interval_ms,real_frame_ms,generated,cpu_ms,gpu_ms,draws,shader_misses,pso_blocked_ms,x,y,z,\
game_ms,submit_ms,present_wait_ms,pso_ms,stream_ms,bink_ms,submits,dropped,vram_used_mib,ram_mib,pipelines_waiting,pipelines_making,\
max_submit_ms,fg_state,rt_compact,mips_deferred,vram_budget_mib";

/// An empty cell means nobody measured it, which is not the same as 0.
pub fn csv(scenes: &[(String, Vec<Detail>)]) -> String {
    use std::fmt::Write;
    let mut out = String::from(CSV_HEADER);
    out.push('\n');
    let cell = |v: Option<f32>| v.map(|v| format!("{v:.3}")).unwrap_or_default();
    let count = |v: Option<u32>| v.map(|v| v.to_string()).unwrap_or_default();
    for (name, details) in scenes {
        let name = name.replace('"', "\"\"");
        for (i, d) in details.iter().enumerate() {
            let generated = d.generated.map(|g| u8::from(g).to_string()).unwrap_or_default();
            let _ = writeln!(
                out,
                "\"{name}\",{i},{:.4},{:.3},{},{generated},{},{},{},{},{},{:.2},{:.2},{:.2},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                d.at,
                d.ms,
                cell(d.real_ms),
                cell(d.cpu_ms),
                cell(d.gpu_ms),
                count(d.draws),
                count(d.shader_misses),
                cell(d.pso_blocked_ms),
                d.pos[0],
                d.pos[1],
                d.pos[2],
                cell(d.game_ms),
                cell(d.submit_ms),
                cell(d.present_wait_ms),
                cell(d.pso_ms),
                cell(d.stream_ms),
                cell(d.bink_ms),
                count(d.submits),
                count(d.dropped),
                count(d.vram_used_mib),
                count(d.ram_mib),
                count(d.pipelines_waiting),
                count(d.pipelines_making),
                cell(d.max_submit_ms),
                count(d.fg_state),
                count(d.rt_compact_count),
                count(d.mips_deferred),
                count(d.vram_budget_mib),
            );
        }
    }
    out
}

/// `<install>\benchmarks`, one folder per run.
pub struct Store(PathBuf);

impl Store {
    /// `root` is the install folder (the one above `bin\`).
    pub fn new(root: &Path) -> Self {
        Self(root.join("benchmarks"))
    }

    pub fn root(&self) -> &Path {
        &self.0
    }

    pub fn folder(&self, id: &str) -> PathBuf {
        self.0.join(id)
    }

    /// Writes `frames.csv`, `rapport.txt`, then `run.json` last, so that an
    /// unfinished run has no `run.json` and is never listed.
    pub fn save(&self, run: &Run, csv: &str, report: &str) -> std::io::Result<PathBuf> {
        let folder = self.folder(&run.id);
        std::fs::create_dir_all(&folder)?;
        std::fs::write(folder.join("frames.csv"), csv)?;
        std::fs::write(folder.join("rapport.txt"), report)?;
        std::fs::write(folder.join("run.json"), serde_json::to_vec_pretty(run)?)?;
        Ok(folder)
    }

    /// Whether the run's report was handed to the launcher for Discord, from
    /// the marker files in its folder (section 8).
    pub fn send_state(&self, id: &str) -> SendState {
        send_state_in(&self.folder(id))
    }

    /// Asks the launcher to send the run to Discord: writes the request
    /// marker (section 8). Fails when the run has no `run.json`.
    pub fn request_send(&self, id: &str) -> std::io::Result<()> {
        request_send_in(&self.folder(id))
    }

    /// Newest first. Leaves out runs that can't be read or have another schema.
    pub fn latest(&self, limit: usize) -> Vec<Run> {
        let Ok(entries) = std::fs::read_dir(&self.0) else {
            return Vec::new();
        };
        let mut folders: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        folders.sort();
        let read = |folder: &PathBuf| serde_json::from_slice::<Run>(&std::fs::read(folder.join("run.json")).ok()?).ok();
        folders.iter().rev().filter_map(read).filter(|r| r.schema == SCHEMA).take(limit).collect()
    }
}

/// The game asks the launcher to send a run: an empty file in the run's folder.
pub const SEND_REQUEST_MARKER: &str = "envoi-discord.demande";
/// The launcher sent the run (it deletes the request marker).
pub const SEND_DONE_MARKER: &str = "envoi-discord.envoye";
/// The launcher could not send the run: no webhook, or the webhook refused.
pub const SEND_FAILED_MARKER: &str = "envoi-discord.refuse";

/// The same two markers for the 7th server.
pub const SERVER_DONE_MARKER: &str = "envoi-serveur.envoye";
pub const SERVER_FAILED_MARKER: &str = "envoi-serveur.refuse";

/// The `(sent, refused)` markers of a target.
pub fn markers(target: SendTarget) -> (&'static str, &'static str) {
    match target {
        SendTarget::Discord => (SEND_DONE_MARKER, SEND_FAILED_MARKER),
        SendTarget::Server => (SERVER_DONE_MARKER, SERVER_FAILED_MARKER),
    }
}

/// The send states of a run folder, by `SendTarget`.
pub fn send_states_in(folder: &Path) -> [SendState; 2] {
    let server = if folder.join(SERVER_DONE_MARKER).is_file() {
        SendState::Sent
    } else if folder.join(SERVER_FAILED_MARKER).is_file() {
        SendState::Failed
    } else {
        SendState::NotSent
    };
    [send_state_in(folder), server]
}

/// The send state a run folder's markers say: sent, then failed, then
/// requested, else not sent.
pub fn send_state_in(folder: &Path) -> SendState {
    if folder.join(SEND_DONE_MARKER).is_file() {
        SendState::Sent
    } else if folder.join(SEND_FAILED_MARKER).is_file() {
        SendState::Failed
    } else if folder.join(SEND_REQUEST_MARKER).is_file() {
        SendState::Requested
    } else {
        SendState::NotSent
    }
}

/// Writes the request marker atomically (a temporary file, then a rename),
/// so the launcher never sees a half-written one. A failed marker from an
/// earlier attempt is removed, so the request reads `Requested`.
pub fn request_send_in(folder: &Path) -> std::io::Result<()> {
    if !folder.join("run.json").is_file() {
        return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "run.json"));
    }
    let tmp = folder.join(format!("{SEND_REQUEST_MARKER}.tmp"));
    std::fs::write(&tmp, b"")?;
    std::fs::rename(&tmp, folder.join(SEND_REQUEST_MARKER))?;
    let _ = std::fs::remove_file(folder.join(SEND_FAILED_MARKER));
    Ok(())
}

/// A number with a French decimal comma.
pub fn fr(v: f32, decimals: usize) -> String {
    format!("{v:.decimals$}").replace('.', ",")
}

/// A whole number with French thousands groups: `9 150`.
pub fn fr_int(v: u64) -> String {
    let digits = v.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// MiB as French gigabytes with one decimal: `9,8`.
fn gio(mib: u32) -> String {
    fr(mib as f32 / 1024.0, 1)
}

/// One line on where the time went, French, as the report prints it under
/// a scene or the run: `None` when nothing of it was measured.
pub fn phases_line_fr(p: &Phases, m: &Memory, pipelines_missing: u32, draws_avg: f32) -> Option<String> {
    if p.cpu_ms <= 0.0 && p.gpu_ms <= 0.0 {
        return None;
    }
    let gpu = if p.gpu_ms > 0.0 { format!("GPU {} ms", fr(p.gpu_ms, 1)) } else { String::from("GPU non mesuré") };
    let vram = if m.vram_end > 0 {
        format!("VRAM {} Go (pic {})", gio(m.vram_end), gio(m.vram_peak))
    } else {
        String::from("VRAM non mesurée")
    };
    let image = if pipelines_missing == 1 { "image" } else { "images" };
    Some(format!(
        "CPU {} ms (jeu {} · envoi {} · attente present {}) · {gpu} · {} · {vram} · {pipelines_missing} {image} sur pipeline manquant · {} draws",
        fr(p.cpu_ms, 1),
        fr(p.game_ms, 1),
        fr(p.submit_ms, 1),
        fr(p.present_wait_ms, 1),
        p.bound.words(),
        fr_int(draws_avg.round().max(0.0) as u64),
    ))
}

/// `Mémoire : VRAM 9,2 -> 10,1 Go (budget 15,6), RAM 10,9 -> 11,2 Go`, or `None` unsampled.
pub fn memory_line_fr(m: &Memory) -> Option<String> {
    if m.vram_end == 0 && m.ram_end == 0 {
        return None;
    }
    Some(format!(
        "Mémoire : VRAM {} -> {} Go (budget {}), RAM {} -> {} Go",
        gio(m.vram_start),
        gio(m.vram_end),
        gio(m.vram_budget),
        gio(m.ram_start),
        gio(m.ram_end)
    ))
}

/// The French summary: headline, advice, playback and suggestion, the facts
/// line, one line per scene, the engine, preset and hardware lines, the
/// notes, and the comparison with `older` when one is given.
pub fn report_fr(run: &Run, older: Option<&Run>) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    let _ = writeln!(out, "Benchmark 7th {} sur le parcours {}", run.id, run.route);
    let _ = writeln!(out, "{}", run.headline);
    let _ = writeln!(out, "{}", run.advice);
    let _ = writeln!(out, "{}", crate::diagnosis::playback(run));
    if let Some(s) = crate::diagnosis::suggestion(run) {
        let _ = writeln!(out, "{s}");
    }
    if let Some(p) = &run.proposal {
        out.push('\n');
        let _ = writeln!(
            out,
            "Réglages proposés (cible {} FPS, essai {} sur {}) : {}",
            p.target_fps,
            p.iteration.max(1),
            crate::tune::MAX_ITERATIONS,
            p.verdict.words_fr()
        );
        let _ = writeln!(out, "  Qualité {} % · Performance {} % · Fluidité {} %", p.scores.quality, p.scores.performance, p.scores.fluidity);
        for c in &p.changes {
            let _ = writeln!(out, "  {}", c.line_fr());
        }
        let _ = writeln!(out, "  {}", p.text_fr);
    }
    out.push('\n');
    let all = &run.overall;
    let shown = run.shown_fps().map(|f| format!(" ({} affichés avec la génération d'images)", fr(f, 1))).unwrap_or_default();
    let _ = writeln!(
        out,
        "{} FPS{shown}, 1 % low {}, 0,1 % low {}, p99 {} ms, {} accrocs, {} micro-saccades, {} images en {} s",
        fr(all.fps, 1),
        fr(all.low_1, 1),
        fr(all.low_01, 1),
        fr(all.p99_ms, 1),
        all.hitches,
        run.microstutters(),
        all.frames,
        fr(all.seconds, 0)
    );
    if let Some(line) = phases_line_fr(&run.phases, &run.memory, run.pipelines_missing, run.draws_avg) {
        let _ = writeln!(out, "  {line}");
    }
    if let Some(line) = memory_line_fr(&run.memory) {
        let _ = writeln!(out, "  {line}");
    }
    for s in &run.scenes {
        let _ = writeln!(
            out,
            "  {} : {} FPS, 1 % low {}, p99 {} ms, pire {} ms, {} accrocs, {} micro-saccades",
            s.name,
            fr(s.stats.fps, 1),
            fr(s.stats.low_1, 1),
            fr(s.stats.p99_ms, 1),
            fr(s.stats.worst_ms, 1),
            s.hitches.len(),
            s.microstutters.len()
        );
        if let Some(line) = phases_line_fr(&s.phases, &s.memory, s.pipelines_missing, s.draws_avg) {
            let _ = writeln!(out, "    {line}");
        }
    }
    if let Some(older) = older {
        match run.mismatch(older) {
            Some(why) => {
                let _ = writeln!(out, "Comparaison avec le benchmark {} impossible : {why}.", older.id);
            }
            None => {
                let dfps = run.overall.fps - older.overall.fps;
                let pct = if older.overall.fps > 0.0 { dfps * 100.0 / older.overall.fps } else { 0.0 };
                let dlow = run.overall.low_1 - older.overall.low_1;
                let _ = writeln!(
                    out,
                    "Par rapport au benchmark {} : {}{} FPS ({}{} %), 1 % low {}{}, accrocs {} contre {}",
                    older.id,
                    if dfps >= 0.0 { "+" } else { "" },
                    fr(dfps, 1),
                    if pct >= 0.0 { "+" } else { "" },
                    fr(pct, 1),
                    if dlow >= 0.0 { "+" } else { "" },
                    fr(dlow, 1),
                    run.overall.hitches,
                    older.overall.hitches
                );
            }
        }
    }
    out.push('\n');
    let _ = writeln!(out, "Moteur : {}", run.engine_label());
    let p = &run.preset;
    let _ = writeln!(
        out,
        "Réglages : {} ; upscaler {} ({}), génération d'images {}, ray reconstruction {}, ray tracing {}, path tracing {}, échelle {}, Reflex {}, V-Sync {}, limite {}",
        p.name, p.upscaler, p.quality, p.frame_gen, p.ray_reconstruction, p.rt, p.path_tracing, p.resolution_scale, p.reflex, p.vsync, p.cap_fps
    );
    let h = &run.hardware;
    let refresh = h.refresh_hz.map(|hz| format!(" à {} Hz", fr(hz, 0))).unwrap_or_default();
    let driver = if h.driver.is_empty() { String::new() } else { format!(", pilote {}", h.driver) };
    let _ = writeln!(
        out,
        "PC : {} ; {} ({} Mio{driver}) ; {} Mio de RAM ; {}x{}{refresh} ; {}",
        h.cpu, h.gpu, h.vram_mib, h.ram_mib, h.width, h.height, h.windows
    );
    for n in &run.notes {
        let _ = writeln!(out, "Note : {n}");
    }
    let _ = writeln!(out, "Variables LARP_ : {}", run.env.len());
    for (k, v) in &run.env {
        let _ = writeln!(out, "  {k}={v}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(name: &str, ms: &[f32]) -> SceneRun {
        let mut at = 0.0;
        let mut details: Vec<Detail> = ms
            .iter()
            .map(|&ms| {
                at += ms / 1000.0;
                Detail { at, ms, generated: Some(false), cpu_ms: Some(ms * 0.5), ..Default::default() }
            })
            .collect();
        SceneRun::new(name, 0, &mut details, &[])
    }

    fn a_run() -> Run {
        let mut frames = vec![16.7; 600];
        frames[300] = 80.0;
        let mut run = Run {
            id: "20261227-101200".into(),
            engine: Engine { name: "7th".into(), version: "1.0.0".into(), build_stamp: "7th private build".into() },
            hardware: Hardware {
                cpu: "CPU X".into(),
                gpu: "GPU Y".into(),
                driver: "621.47".into(),
                vram_mib: 16_384,
                ram_mib: 32_768,
                width: 2560,
                height: 1440,
                refresh_hz: Some(165.0),
                windows: "Windows 11 26100".into(),
            },
            preset: Preset { name: "Qualité".into(), upscaler: "DLSS".into(), quality: "Qualité".into(), ..Default::default() },
            route: "leonida-7th".into(),
            route_hash: "abc".into(),
            scenes: vec![scene("Autoroute", &frames), scene("Plage", &[20.0; 500])],
            notes: vec!["Le score ne compte que les images réelles".into()],
            ..Default::default()
        };
        run.finish();
        run
    }

    #[test]
    fn larp_env_keeps_larp_variables_sorted_and_masks_secrets() {
        let vars = [
            ("PATH", "C:\\x"),
            ("LARP_RR", "1"),
            ("LARP_ONLINE_TOKEN", "s3cret"),
            ("LARP_DISCORD_WEBHOOK", "https://x"),
            ("larp_lower", "kept"),
            ("LARP_API_KEY_FILE", "k"),
        ];
        let env = larp_env(vars.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        assert_eq!(env.keys().map(String::as_str).collect::<Vec<_>>(), ["LARP_API_KEY_FILE", "LARP_DISCORD_WEBHOOK", "LARP_ONLINE_TOKEN", "LARP_RR"]);
        assert_eq!(env["LARP_ONLINE_TOKEN"], MASKED);
        assert_eq!(env["LARP_DISCORD_WEBHOOK"], MASKED);
        assert_eq!(env["LARP_API_KEY_FILE"], MASKED);
        assert_eq!(env["LARP_RR"], "1");
        let mut run = a_run();
        run.env = env;
        let json = serde_json::to_string(&run).unwrap();
        assert!(!json.contains("s3cret") && json.contains("<masqué>"));
        let text = report_fr(&run, None);
        assert!(text.contains("Variables LARP_ : 4\n  LARP_API_KEY_FILE=<masqué>\n"), "{text}");
        assert!(text.contains("  LARP_RR=1\n") && !text.contains("s3cret"));
        let empty: Run = serde_json::from_str(&serde_json::to_string(&a_run()).unwrap()).unwrap();
        assert!(empty.env.is_empty());
        assert!(!serde_json::to_string(&a_run()).unwrap().contains("\"env\""));
    }

    #[test]
    fn stamp_is_utc_year_month_day_dash_time() {
        assert_eq!(stamp(0), "19700101-000000");
        // 2026-12-27 10:12:00 UTC.
        assert_eq!(stamp(1_798_366_320), "20261227-101200");
        assert_eq!(stamp(951_782_400), "20000229-000000");
    }

    #[test]
    fn a_scene_scores_real_frames_and_tells_shown_frames_apart() {
        let s = scene("Plage", &[16.7; 600]);
        assert_eq!((s.stats.frames, s.presents, s.fps_shown), (600, 600, None));
        assert!((s.stats.fps - 59.88).abs() < 0.1);
        let mut s = s;
        s.set_shown(1200);
        assert!((s.fps_shown.unwrap() - 2.0 * s.stats.fps).abs() < 0.5);
    }

    #[test]
    fn finish_fills_overall_and_the_diagnosis_and_json_round_trips() {
        let run = a_run();
        assert_eq!(run.schema, SCHEMA);
        assert_eq!(run.overall.frames, 1100);
        assert_eq!(run.overall.hitches, 1);
        assert!(!run.headline.is_empty() && run.health != Health::Poor, "{}", run.headline);
        let json = serde_json::to_string(&run).unwrap();
        let back: Run = serde_json::from_str(&json).unwrap();
        assert_eq!(back, run);
        assert_eq!(run.engine_label(), "7th 1.0.0 (7th private build)");
    }

    #[test]
    fn csv_has_the_contract_columns_and_empty_unknown_cells() {
        let details = vec![
            Detail { at: 0.0167, ms: 16.7, real_ms: Some(16.7), generated: Some(false), draws: Some(900), ..Default::default() },
            Detail {
                at: 0.0334,
                ms: 16.7,
                real_ms: Some(16.7),
                generated: Some(false),
                cpu_ms: Some(12.5),
                gpu_ms: Some(14.25),
                draws: Some(901),
                shader_misses: Some(0),
                pso_blocked_ms: Some(0.0),
                game_ms: Some(8.125),
                submit_ms: Some(3.5),
                present_wait_ms: Some(0.875),
                pso_ms: Some(0.0),
                stream_ms: Some(0.25),
                bink_ms: Some(0.0),
                submits: Some(6),
                max_submit_ms: Some(1.5),
                fg_state: Some(0),
                rt_compact_count: Some(2),
                mips_deferred: Some(1),
                dropped: Some(0),
                vram_used_mib: Some(9_830),
                vram_budget_mib: Some(15_995),
                ram_mib: Some(11_264),
                pipelines_waiting: Some(3),
                pipelines_making: Some(1),
                ..Default::default()
            },
        ];
        let text = csv(&[("Plage".into(), details)]);
        let mut lines = text.lines();
        let header = lines.next().unwrap();
        assert_eq!(header, CSV_HEADER);
        assert!(header.starts_with(
            "scene,frame,at_s,present_interval_ms,real_frame_ms,generated,cpu_ms,gpu_ms,draws,shader_misses,pso_blocked_ms,x,y,z,game_ms,submit_ms,present_wait_ms,pso_ms,stream_ms,bink_ms,submits,dropped,vram_used_mib,ram_mib,pipelines_waiting,pipelines_making,"
        ));
        let columns = header.split(',').count();
        let first = lines.next().unwrap();
        assert!(first.starts_with("\"Plage\",0,0.0167,16.700,16.700,0,,,900,,,0.00,0.00,0.00,"), "{first}");
        assert_eq!(first.split(',').count(), columns, "one cell per column, empty when unknown");
        assert!(first.ends_with(",,,,,,,,,,,,,,,,,"), "{first}");
        let second = lines.next().unwrap();
        assert_eq!(
            second,
            "\"Plage\",1,0.0334,16.700,16.700,0,12.500,14.250,901,0,0.000,0.00,0.00,0.00,8.125,3.500,0.875,0.000,0.250,0.000,6,0,9830,11264,3,1,1.500,0,2,1,15995"
        );
        assert_eq!(second.split(',').count(), columns);
    }

    #[test]
    fn phases_average_known_frames_and_the_bound_follows_the_ten_percent_rule() {
        assert_eq!(bound_of(28.6, Some(21.1)), Bound::Cpu);
        assert_eq!(bound_of(20.0, Some(25.0)), Bound::Gpu);
        assert_eq!(bound_of(20.0, Some(21.0)), Bound::Balanced);
        assert_eq!(bound_of(22.0, Some(20.0)), Bound::Balanced, "exactly 10 % over is still balanced");
        assert_eq!(bound_of(22.1, Some(20.0)), Bound::Cpu);
        assert_eq!(bound_of(20.0, None), Bound::Unknown);
        assert_eq!(bound_of(0.0, Some(20.0)), Bound::Unknown);
        let frame = |cpu: f32, gpu: Option<f32>, game: f32| Detail {
            ms: 30.0,
            cpu_ms: Some(cpu),
            gpu_ms: gpu,
            game_ms: Some(game),
            submit_ms: Some(9.0),
            present_wait_ms: Some(4.0),
            pso_ms: Some(0.0),
            stream_ms: Some(1.0),
            ..Default::default()
        };
        let details = [frame(28.0, Some(20.0), 12.0), frame(30.0, Some(22.0), 14.0), frame(29.0, None, 13.0), Detail { ms: 30.0, ..Default::default() }];
        let p = phases_of(&details);
        assert!((p.cpu_ms - 29.0).abs() < 1e-4 && (p.gpu_ms - 21.0).abs() < 1e-4, "{p:?}");
        assert!((p.game_ms - 13.0).abs() < 1e-4 && (p.submit_ms - 9.0).abs() < 1e-4 && (p.present_wait_ms - 4.0).abs() < 1e-4);
        assert!((p.stream_ms - 1.0).abs() < 1e-4 && p.pso_ms == 0.0);
        assert_eq!(p.bound, Bound::Cpu);
        assert_eq!(phases_of(&[]), Phases::default());
        assert_eq!(phases_of(&[Detail { ms: 30.0, cpu_ms: Some(10.0), ..Default::default() }]).bound, Bound::Unknown);
        assert_eq!(Bound::Cpu.words(), "limité par le CPU");
    }

    #[test]
    fn memory_keeps_start_end_peak_and_budget() {
        let sample = |vram: Option<u32>, ram: Option<u32>| Detail { ms: 16.0, vram_used_mib: vram, vram_budget_mib: vram.map(|_| 15_995), ram_mib: ram, ..Default::default() };
        let details = [sample(None, None), sample(Some(9_400), Some(11_100)), sample(Some(10_300), Some(11_400)), sample(Some(10_100), Some(11_200))];
        let m = memory_of(&details);
        assert_eq!((m.vram_start, m.vram_end, m.vram_peak, m.vram_budget), (9_400, 10_100, 10_300, 15_995));
        assert_eq!((m.ram_start, m.ram_end, m.ram_peak), (11_100, 11_200, 11_400));
        assert_eq!(memory_of(&[sample(None, None)]), Memory::default());
        assert_eq!(memory_line_fr(&m).unwrap(), "Mémoire : VRAM 9,2 -> 9,9 Go (budget 15,6), RAM 10,8 -> 10,9 Go");
        assert_eq!(memory_line_fr(&Memory::default()), None);
        assert_eq!(fr_int(9_150), "9 150");
        assert_eq!(fr_int(150), "150");
        assert_eq!(fr_int(1_234_567), "1 234 567");
    }

    #[test]
    fn a_scene_and_a_run_carry_phases_memory_percentiles_and_pipelines() {
        let mut details: Vec<Detail> = (0..200)
            .map(|i| Detail {
                at: i as f32 / 30.0,
                ms: 30.0,
                generated: Some(false),
                cpu_ms: Some(if i == 100 { 60.0 } else { 28.0 }),
                gpu_ms: Some(if i == 50 { 50.0 } else { 20.0 }),
                game_ms: Some(12.0),
                submit_ms: Some(9.0),
                present_wait_ms: Some(4.0),
                pso_ms: Some(if i % 50 == 0 { 2.0 } else { 0.0 }),
                stream_ms: Some(0.5),
                draws: Some(9_150),
                vram_used_mib: Some(9_830 + i),
                vram_budget_mib: Some(15_995),
                ram_mib: Some(11_000 + i),
                ..Default::default()
            })
            .collect();
        let scene = SceneRun::new("Autoroute", 0, &mut details, &[]);
        assert_eq!(scene.pipelines_missing, 4);
        assert_eq!(scene.phases.bound, Bound::Cpu);
        assert!((scene.phases.cpu_ms - 28.16).abs() < 0.01, "{}", scene.phases.cpu_ms);
        assert_eq!((scene.cpu_p99_ms, scene.gpu_p99_ms), (28.0, 20.0), "one frame in 200 is under the p99 rank");
        assert_eq!((scene.memory.vram_start, scene.memory.vram_end, scene.memory.vram_peak), (9_830, 10_029, 10_029));
        assert_eq!(scene.draws_avg, 9_150.0);
        assert_eq!((scene.cpu_ms.len(), scene.gpu_ms.len()), (200, 200));
        let mut second = scene.clone();
        second.name = "Plage".into();
        second.cpu_ms = vec![10.0; 200];
        second.gpu_ms = vec![40.0; 200];
        second.phases = Phases { cpu_ms: 10.0, gpu_ms: 40.0, bound: Bound::Gpu, ..Phases::default() };
        second.memory = Memory { vram_start: 10_000, vram_end: 10_500, vram_peak: 10_900, vram_budget: 15_995, ram_start: 11_300, ram_end: 11_400, ram_peak: 11_450 };
        second.pipelines_missing = 1;
        let mut run = Run { scenes: vec![scene, second], ..Default::default() };
        run.finish();
        assert!((run.phases.cpu_ms - 19.08).abs() < 0.01 && (run.phases.gpu_ms - 30.075).abs() < 0.01, "{:?}", run.phases);
        assert_eq!(run.phases.bound, Bound::Gpu);
        assert_eq!(run.pipelines_missing, 5);
        assert_eq!((run.memory.vram_start, run.memory.vram_end, run.memory.vram_peak, run.memory.vram_budget), (9_830, 10_500, 10_900, 15_995));
        assert_eq!((run.memory.ram_start, run.memory.ram_end, run.memory.ram_peak), (11_000, 11_400, 11_450));
        assert_eq!((run.cpu_p99_ms, run.gpu_p99_ms), (28.0, 40.0));
        assert_eq!(run.draws_avg, 9_150.0);
        let text = report_fr(&run, None);
        assert!(text.contains("\n    CPU 28,2 ms (jeu 12,0 · envoi 9,0 · attente present 4,0) · GPU 20,1 ms · limité par le CPU · VRAM 9,8 Go (pic 9,8) · 4 images sur pipeline manquant · 9 150 draws\n"), "{text}");
        assert!(text.contains("\n  Mémoire : VRAM 9,6 -> 10,3 Go (budget 15,6), RAM 10,7 -> 11,1 Go\n"), "{text}");
        assert!(text.contains("\n  CPU 19,1 ms (jeu 6,0 · envoi 4,5 · attente present 2,0) · GPU 30,1 ms · limité par le GPU · VRAM 10,3 Go (pic 10,6) · 5 images sur pipeline manquant · 9 150 draws\n"), "{text}");
        let json = serde_json::to_string(&run).unwrap();
        let back: Run = serde_json::from_str(&json).unwrap();
        assert_eq!(back, run);
    }

    #[test]
    fn a_run_json_from_before_the_phases_still_loads() {
        let old = r#"{"schema":1,"id":"20261227-103640","engine":{"name":"7th","version":"0.1.0","build_stamp":""},
            "hardware":{"cpu":"c","gpu":"g","driver":"","vram_mib":0,"ram_mib":0,"width":1920,"height":1080,"refresh_hz":null,"windows":"w"},
            "preset":{"name":"","upscaler":"","quality":"","frame_gen":"","ray_reconstruction":"","rt":"","path_tracing":"","resolution_scale":"","reflex":"","vsync":"","cap_fps":""},
            "route":"leonida-7th","route_hash":"abc",
            "overall":{"frames":2,"seconds":0.06,"fps":33.0,"low_1":30.0,"low_01":30.0,"p50_ms":30.0,"p95_ms":30.0,"p99_ms":30.0,"worst_ms":30.0,"hitches":0},
            "scenes":[{"name":"Autoroute sous la pluie","zone_index":0,
              "stats":{"frames":2,"seconds":0.06,"fps":33.0,"low_1":30.0,"low_01":30.0,"p50_ms":30.0,"p95_ms":30.0,"p99_ms":30.0,"worst_ms":30.0,"hitches":0},
              "fps_shown":null,"presents":2,"frames":[30.0,30.0],"hitches":[],"microstutters":[],"camera_held":0}],
            "notes":[],"health":"fair","headline":"h","advice":"a"}"#;
        let run: Run = serde_json::from_str(old).expect("the old schema loads");
        assert_eq!(run.scenes[0].phases, Phases::default());
        assert_eq!(run.scenes[0].memory, Memory::default());
        assert!(run.scenes[0].cpu_ms.is_empty() && run.scenes[0].gpu_ms.is_empty());
        assert_eq!((run.pipelines_missing, run.cpu_p99_ms, run.draws_avg), (0, 0.0, 0.0));
        assert_eq!(run.phases.bound, Bound::Unknown);
        let text = report_fr(&run, None);
        assert!(!text.contains("CPU 0,0 ms"), "no phase line without phases: {text}");
        assert!(!text.contains("Mémoire :"), "{text}");
    }

    #[test]
    fn the_send_request_marker_is_written_atomically_and_the_markers_are_read() {
        let dir = std::env::temp_dir().join(format!("larp-bench-send-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::new(&dir);
        let run = a_run();
        assert!(store.request_send(&run.id).is_err(), "no run.json yet");
        store.save(&run, "csv", "rapport").unwrap();
        let folder = store.folder(&run.id);
        assert_eq!(store.send_state(&run.id), SendState::NotSent);
        store.request_send(&run.id).unwrap();
        assert!(folder.join(SEND_REQUEST_MARKER).is_file());
        assert!(!folder.join(format!("{SEND_REQUEST_MARKER}.tmp")).exists(), "the temporary file is renamed");
        assert_eq!(store.send_state(&run.id), SendState::Requested);
        // Asking twice is fine.
        store.request_send(&run.id).unwrap();
        assert_eq!(store.send_state(&run.id), SendState::Requested);
        // The launcher refuses, then the player asks again, then it sends.
        std::fs::remove_file(folder.join(SEND_REQUEST_MARKER)).unwrap();
        std::fs::write(folder.join(SEND_FAILED_MARKER), b"").unwrap();
        assert_eq!(store.send_state(&run.id), SendState::Failed);
        store.request_send(&run.id).unwrap();
        assert_eq!(store.send_state(&run.id), SendState::Requested, "a new request clears the refusal");
        std::fs::remove_file(folder.join(SEND_REQUEST_MARKER)).unwrap();
        std::fs::write(folder.join(SEND_DONE_MARKER), b"").unwrap();
        assert_eq!(store.send_state(&run.id), SendState::Sent);
        std::fs::write(folder.join(SEND_FAILED_MARKER), b"").unwrap();
        assert_eq!(store.send_state(&run.id), SendState::Sent, "sent wins");
        assert_eq!(send_state_in(&dir.join("nowhere")), SendState::NotSent);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_report_is_french_and_names_everything() {
        let run = a_run();
        let text = report_fr(&run, None);
        assert!(text.starts_with("Benchmark 7th 20261227-101200 sur le parcours leonida-7th\n"));
        assert!(text.contains(&run.headline));
        assert!(text.contains("1 % low") && text.contains("accrocs") && text.contains("micro-saccades"));
        assert!(text.contains("  Autoroute : ") && text.contains("  Plage : "));
        assert!(text.contains("Moteur : 7th 1.0.0 (7th private build)"));
        assert!(text.contains("Réglages : Qualité ; upscaler DLSS (Qualité)"));
        assert!(text.contains("PC : CPU X ; GPU Y (16384 Mio, pilote 621.47) ; 32768 Mio de RAM ; 2560x1440 à 165 Hz ; Windows 11 26100"));
        assert!(text.contains("Note : Le score ne compte que les images réelles"));
        assert!(text.lines().any(|l| l.ends_with("images en 20 s") && l.contains(",8 FPS")), "decimals use a comma: {text}");

        let mut older = run.clone();
        older.id = "20261226-090000".into();
        older.overall.fps -= 5.0;
        let text = report_fr(&run, Some(&older));
        assert!(text.contains("Par rapport au benchmark 20261226-090000 : +5,0 FPS (+"), "{text}");
        older.hardware.gpu = "autre".into();
        assert!(report_fr(&run, Some(&older)).contains("impossible : un autre PC."));
    }

    #[test]
    fn the_report_prints_the_proposal_block_and_the_run_round_trips_with_it() {
        use crate::tune::{Goal, Verdict, propose};
        let mut details: Vec<Detail> = (0..600)
            .map(|i| Detail {
                at: i as f32 / 34.2,
                ms: 1000.0 / 34.2,
                generated: Some(false),
                cpu_ms: Some(28.4),
                gpu_ms: Some(20.2),
                game_ms: Some(12.1),
                submit_ms: Some(9.3),
                present_wait_ms: Some(4.2),
                ..Default::default()
            })
            .collect();
        let mut run = a_run();
        run.hardware.gpu = "NVIDIA GeForce RTX 5070 Ti".into();
        run.preset.reflex = "Désactivé".into();
        run.preset.frame_gen = "Désactivé".into();
        run.preset.cap_fps = "Illimité".into();
        run.scenes = vec![SceneRun::new("Autoroute", 0, &mut details, &[])];
        run.finish();
        run.target_fps = Some(60);
        run.iteration = 1;
        run.session = Some("20261227-101200".into());
        run.proposal = Some(propose(&run, Goal::new(60), 1));
        let p = run.proposal.as_ref().unwrap();
        assert_eq!(p.verdict, Verdict::ProposedWithFrameGen, "{p:#?}");
        let text = report_fr(&run, None);
        assert!(text.contains("\nRéglages proposés (cible 60 FPS, essai 1 sur 6) : réglages proposés, avec génération d'images\n"), "{text}");
        assert!(text.contains(&format!("\n  Qualité {} % · Performance {} % · Fluidité {} %\n", p.scores.quality, p.scores.performance, p.scores.fluidity)), "{text}");
        assert!(text.contains("\n  Génération d'images : Désactivé -> 2× (double les images affichées sans charger le processeur)\n"), "{text}");
        assert!(text.contains("\n  Limite d'images par seconde : Illimité -> 60 FPS ("), "{text}");
        assert!(text.contains("\n  NVIDIA Reflex : Désactivé -> Activé ("), "{text}");
        assert!(text.contains(&format!("\n  {}\n", p.text_fr)), "{text}");
        let block = text.find("Réglages proposés").unwrap();
        assert!(block < text.find("FPS, 1 % low").unwrap(), "the block follows the diagnosis and precedes the facts");
        // JSON round trip with the new fields.
        let json = serde_json::to_string(&run).unwrap();
        assert!(json.contains("\"target_fps\":60") && json.contains("\"proposal\":{") && json.contains("\"session\":\"20261227-101200\""), "{json}");
        assert!(!json.contains("\"applied\"") && !json.contains("\"settings\""), "empty ones are left out: {json}");
        let back: Run = serde_json::from_str(&json).unwrap();
        assert_eq!(back, run);
        // Without a proposal, no block.
        let plain = a_run();
        assert!(!report_fr(&plain, None).contains("Réglages proposés"));
        assert!(!serde_json::to_string(&plain).unwrap().contains("\"proposal\""));
    }

    #[test]
    fn a_run_json_from_before_the_proposal_still_loads() {
        let mut run = a_run();
        run.target_fps = None;
        run.proposal = None;
        let mut json: serde_json::Value = serde_json::to_value(&run).unwrap();
        let map = json.as_object_mut().unwrap();
        for k in ["settings", "target_fps", "proposal", "iteration", "session", "applied"] {
            map.remove(k);
        }
        let back: Run = serde_json::from_value(json).unwrap();
        assert_eq!((back.target_fps, back.iteration, back.session.as_deref()), (None, 0, None));
        assert!(back.proposal.is_none() && back.applied.is_empty() && back.settings.is_empty());
        assert_eq!(back, run);
    }

    #[test]
    fn the_store_writes_run_json_last_and_lists_newest_first() {
        let dir = std::env::temp_dir().join(format!("larp-bench-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::new(&dir);
        assert_eq!(store.root(), dir.join("benchmarks"));
        assert!(store.latest(5).is_empty());
        let mut run = a_run();
        store.save(&run, "csv", "rapport").unwrap();
        run.id = "20261228-000000".into();
        store.save(&run, "csv", "rapport").unwrap();
        // An unfinished run: a folder without run.json.
        std::fs::create_dir_all(store.folder("20261229-000000")).unwrap();
        std::fs::write(store.folder("20261229-000000").join("frames.csv"), "x").unwrap();
        let listed = store.latest(5);
        assert_eq!(listed.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["20261228-000000", "20261227-101200"]);
        assert_eq!(store.latest(1).len(), 1);
        assert_eq!(std::fs::read_to_string(store.folder("20261227-101200").join("rapport.txt")).unwrap(), "rapport");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
