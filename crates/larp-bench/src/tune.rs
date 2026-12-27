//! Proposed settings: from a measured run and a target frame rate, the
//! changes that should reach the target on the player's machine, with
//! quality, performance and fluidity scores (`docs/benchmark.md`, section 9).
//!
//! Every tunable is a ladder of levels from the best picture to the fastest
//! (`LADDERS`). Each step down carries the share of the CPU and of the GPU
//! frame time it is believed to remove and a quality cost in points. The
//! coefficients are estimates from the reference machine and common
//! knowledge, kept in one table so that A/B runs can calibrate them.
//!
//! Model: the real frame time is `max(cpu, gpu) * overhead`, where
//! `overhead` calibrates the model to the measured frame rate; a step
//! multiplies the CPU and GPU times by `1 - cut`; frame generation shows
//! `multiplier * FG_SHOWN_EFFICIENCY` frames per real one and costs the GPU
//! `FG_GPU_COST`. A gain on the side that does not limit the frame is no
//! gain at all, which is what makes a CPU-bound machine get frame
//! generation and a GPU-bound one an upscaler step.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::run::{Run, fr};
use crate::ui::Bound;

/// The targets the player can pick before a run.
pub const TARGETS: &[u16] = &[30, 40, 60, 90, 120, 144];
/// Runs of one tuning session at most: the first measure, then confirmations.
pub const MAX_ITERATIONS: u8 = 6;
/// The measured rate counts as reached from this share of the target.
pub const REACHED: f32 = 0.97;
/// The 1 % low must hold this share of the target for the target to count.
pub const LOW_HOLD: f32 = 0.6;
/// Headroom over the target from which one quality step is given back.
pub const RELAX_HEADROOM: f32 = 1.2;
/// From this share of a frame cap the measured rate is the cap's, not the
/// machine's: slower passages pull the average under the cap (35,8 FPS
/// measured under 40 on the reference, 38,9 without a cap).
pub const CAP_HOLD: f32 = 0.85;
/// Frames shown per real frame and per unit of multiplier: 2x shows 1,9
/// frames per real one, the rest is pacing loss.
pub const FG_SHOWN_EFFICIENCY: f32 = 0.95;
/// Share of GPU time frame generation adds when turned on (2x).
pub const FG_GPU_COST: f32 = 0.10;
/// Share of GPU time each generated frame beyond 2x adds.
pub const FG_GPU_COST_EXTRA: f32 = 0.03;
/// Fluidity points a frame generation that is on adds (the shown rate goes
/// up; the latency it costs is said in the text).
pub const FG_FLUIDITY_BONUS: f32 = 10.0;
/// Fluidity points a cap at the target adds (an even rhythm).
pub const CAP_FLUIDITY_BONUS: f32 = 5.0;
/// Fluidity points lost per percent of frames that microstuttered, capped.
pub const MICRO_PENALTY_PER_PERCENT: f32 = 2.0;
pub const MICRO_PENALTY_MAX: f32 = 30.0;
/// Quality cost a zero-cost step is divided by when ranking (cap, V-Sync).
const FREE_STEP_COST: f32 = 0.5;

pub const FG_KEY: &str = "graphics.fg_multiplier";
pub const UPSCALER_KEY: &str = "graphics.upscaler";
pub const UPSCALER_MODE_KEY: &str = "graphics.upscaler_mode";
pub const CAP_KEY: &str = "display.frame_rate";
const CAP_LABEL_FR: &str = "Limite d'images par seconde";
const CAP_REASON_FR: &str = "une limite à la cible régularise le rythme";
pub const REFLEX_KEY: &str = "graphics.latency_mode";
pub const VSYNC_KEY: &str = "display.vsync";

/// The caps the in-game row offers (`canon.rs`, `SettingId::Refresh`): only
/// these can be applied live.
pub const CAP_TOKENS: &[u16] = &[30, 40, 60, 120, 240];

/// What the player asks before the run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Goal {
    pub target_fps: u16,
}

impl Goal {
    pub const fn new(target_fps: u16) -> Self {
        Self { target_fps }
    }

    /// Shown next to the target picker.
    pub fn notice_fr() -> &'static str {
        "Plus la cible est haute, plus la qualité baissera sur votre configuration."
    }

    /// `60 FPS visés`.
    pub fn label_fr(self) -> String {
        format!("{} FPS visés", self.target_fps)
    }
}

/// Which frame-time side a ladder step relieves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Gpu,
    Cpu,
    Both,
    /// Not a cut: more frames shown per real frame, and some GPU time.
    FrameGen,
}

/// One level of a ladder. The cuts and the cost belong to the step *into*
/// this level from the one above it (the first level's are zero).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    /// The `lmb.toml` token (`launcher/crates/larp-settings-core/src/registry.rs`).
    pub token: &'static str,
    /// Share of the CPU frame time removed.
    pub cpu_cut: f32,
    /// Share of the GPU frame time removed.
    pub gpu_cut: f32,
    /// Quality points.
    pub cost: u8,
}

const fn lv(token: &'static str, cpu_cut: f32, gpu_cut: f32, cost: u8) -> Level {
    Level { token, cpu_cut, gpu_cut, cost }
}

/// A tunable, from the best picture to the fastest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ladder {
    /// `section.key` as `lmb.toml` and the in-game catalog's `Canon` name it.
    pub key: &'static str,
    /// The in-game row's label (`crates/larp-ingame-ui/src/settings.rs`).
    pub label_fr: &'static str,
    pub side: Side,
    pub levels: &'static [Level],
    /// Tokens that are not a level of their own and the level they stand for
    /// (`default` inherits the game preset, about `high`; `auto`, `raw` and
    /// `rr` ray tracing cost about what `crisp` does).
    pub aliases: &'static [(&'static str, usize)],
    /// The registry's default, assumed when the run does not say the value.
    pub default: &'static str,
    /// Why a step down helps, as the report says it.
    pub reason_fr: &'static str,
}

// Coefficient table. Reference machine (i9-10900K, RTX 5070 Ti, 1080p, DLSS
// quality + RR, FG off): 34,2 fps, CPU 28,4 ms against GPU 20,2 ms, bound by
// the submit window; a lower resolution changes nothing there; frame
// generation doubles the shown rate without changing the real one.
//
// | key                                 | step into                 | cpu  | gpu  | cost | basis                                                        |
// |-------------------------------------|---------------------------|------|------|------|--------------------------------------------------------------|
// | graphics.upscaler_mode              | native -> ultra-quality   | 0    | 0,25 | 4    | 59 % of the pixels; ~60 % of GPU time scales with pixels      |
// |                                     | -> quality                | 0    | 0,15 | 6    | 75 % of the pixels                                           |
// |                                     | -> balanced               | 0    | 0,15 | 8    | 76 % of the pixels                                           |
// |                                     | -> perf                   | 0    | 0,15 | 12   | 74 % of the pixels                                           |
// |                                     | -> ultra-perf             | 0    | 0,33 | 20   | 44 % of the pixels; soft picture                             |
// | graphics.path_tracing               | full -> lite              | 0    | 0,25 | 10   | PT is the heaviest GPU pass                                  |
// |                                     | lite -> off               | 0    | 0,30 | 15   |                                                              |
// | graphics.rt_gi_ultra                | on -> off                 | 0    | 0,12 | 6    | GI rays per pixel                                            |
// | graphics.rt_ultra                   | max -> crisp              | 0    | 0,10 | 6    | fewer RT samples; auto/raw/rr counted as crisp               |
// |                                     | crisp -> off (stock)      | 0    | 0,08 | 8    |                                                              |
// | graphics.directional_shadow_quality | ultra -> high -> medium -> low | 0 | 0,04 / 0,04 / 0,03 | 3 / 4 / 5 | cascade resolution; default counted as high      |
// | graphics.local_shadow_quality       | same                      | 0    | 0,03 / 0,03 / 0,02 | 3 / 4 / 5 | local shadow maps                                  |
// | graphics.soft_shadows               | same                      | 0    | 0,03 / 0,02 / 0,02 | 2 / 3 / 4 | PCSS filter                                        |
// | graphics.volumetrics_quality        | same                      | 0    | 0,03 / 0,03 / 0,02 | 3 / 4 / 5 | ray-march steps                                    |
// | graphics.reflection_quality         | same                      | 0    | 0,03 / 0,03 / 0,02 | 3 / 4 / 5 | reflection probes and SSR                          |
// | graphics.water_quality              | same                      | 0    | 0,02 / 0,02 / 0,02 | 2 / 3 / 4 | water simulation                                   |
// | graphics.view_distance              | 1.5 -> 1.25 -> 1 -> 0.75  | 0,08 each | 0,05 each | 4 / 5 / 8 | fewer draws (the submit window) and less to shade |
// | graphics.lod_scale                  | 4 -> 2 -> 1.5 -> 1 -> 0.75 -> 0.5 -> 0.25 | 0,06 (0,05 last) | 0,03 (0,02 last) | 3 / 3 / 4 / 6 / 8 / 12 | object detail distance; default counted as 1 |
// | graphics.texture_detail             | full -> 1 -> 2 levels down | 0   | 0,02 each | 4 / 6 | mostly VRAM, a little bandwidth                          |
// | display.vsync                       | on -> off                 | 0,05 | 0    | 0    | no present wait                                              |
// | graphics.fg_multiplier              | off -> 2x -> 3x           | FG   | FG   | 5 / 8 | shown x1,9 / x2,85; 3x needs a multi-frame GPU (RTX 50)      |
// | display.frame_rate = target         | hygiene                   | 0    | 0    | 0    | an even rhythm                                               |
// | graphics.latency_mode off -> reflex | hygiene                   | 0    | 0    | 0    | latency                                                      |
pub const LADDERS: &[Ladder] = &[
    Ladder {
        key: UPSCALER_MODE_KEY,
        label_fr: "Qualité d'upscaling",
        side: Side::Gpu,
        levels: &[
            lv("native", 0.0, 0.0, 0),
            lv("ultra-quality", 0.0, 0.25, 4),
            lv("quality", 0.0, 0.15, 6),
            lv("balanced", 0.0, 0.15, 8),
            lv("perf", 0.0, 0.15, 12),
            lv("ultra-perf", 0.0, 0.33, 20),
        ],
        aliases: &[],
        default: "quality",
        reason_fr: "moins de pixels à calculer pour la carte graphique",
    },
    Ladder {
        key: "graphics.path_tracing",
        label_fr: "Path tracing",
        side: Side::Gpu,
        levels: &[lv("full", 0.0, 0.0, 0), lv("lite", 0.0, 0.25, 10), lv("off", 0.0, 0.30, 15)],
        aliases: &[],
        default: "off",
        reason_fr: "le path tracing est le poste le plus lourd de la carte graphique",
    },
    Ladder {
        key: "graphics.rt_gi_ultra",
        label_fr: "GI ray tracing Ultra",
        side: Side::Gpu,
        levels: &[lv("on", 0.0, 0.0, 0), lv("off", 0.0, 0.12, 6)],
        aliases: &[],
        default: "off",
        reason_fr: "moins de rayons d'éclairage global par pixel",
    },
    Ladder {
        key: "graphics.rt_ultra",
        label_fr: "Qualité du ray tracing",
        side: Side::Gpu,
        levels: &[lv("max", 0.0, 0.0, 0), lv("crisp", 0.0, 0.10, 6), lv("off", 0.0, 0.08, 8)],
        aliases: &[("auto", 1), ("raw", 1), ("rr", 1)],
        default: "off",
        reason_fr: "moins d'échantillons de ray tracing par pixel",
    },
    Ladder {
        key: "graphics.directional_shadow_quality",
        label_fr: "Qualité des ombres du soleil",
        side: Side::Gpu,
        levels: &[lv("ultra", 0.0, 0.0, 0), lv("high", 0.0, 0.04, 3), lv("medium", 0.0, 0.04, 4), lv("low", 0.0, 0.03, 5)],
        aliases: &[("default", 1)],
        default: "default",
        reason_fr: "ombres du soleil moins fines",
    },
    Ladder {
        key: "graphics.local_shadow_quality",
        label_fr: "Qualité des ombres locales",
        side: Side::Gpu,
        levels: &[lv("ultra", 0.0, 0.0, 0), lv("high", 0.0, 0.03, 3), lv("medium", 0.0, 0.03, 4), lv("low", 0.0, 0.02, 5)],
        aliases: &[("default", 1)],
        default: "default",
        reason_fr: "ombres des lampes moins fines",
    },
    Ladder {
        key: "graphics.soft_shadows",
        label_fr: "Ombres douces",
        side: Side::Gpu,
        levels: &[lv("ultra", 0.0, 0.0, 0), lv("high", 0.0, 0.03, 2), lv("medium", 0.0, 0.02, 3), lv("low", 0.0, 0.02, 4)],
        aliases: &[("default", 1)],
        default: "default",
        reason_fr: "filtrage des ombres plus simple",
    },
    Ladder {
        key: "graphics.volumetrics_quality",
        label_fr: "Qualité des volumétriques",
        side: Side::Gpu,
        levels: &[lv("ultra", 0.0, 0.0, 0), lv("high", 0.0, 0.03, 3), lv("medium", 0.0, 0.03, 4), lv("low", 0.0, 0.02, 5)],
        aliases: &[("default", 1)],
        default: "default",
        reason_fr: "brouillard et rayons lumineux moins détaillés",
    },
    Ladder {
        key: "graphics.reflection_quality",
        label_fr: "Qualité des reflets",
        side: Side::Gpu,
        levels: &[lv("ultra", 0.0, 0.0, 0), lv("high", 0.0, 0.03, 3), lv("medium", 0.0, 0.03, 4), lv("low", 0.0, 0.02, 5)],
        aliases: &[("default", 1)],
        default: "default",
        reason_fr: "reflets moins détaillés",
    },
    Ladder {
        key: "graphics.water_quality",
        label_fr: "Qualité de l'eau",
        side: Side::Gpu,
        levels: &[lv("ultra", 0.0, 0.0, 0), lv("high", 0.0, 0.02, 2), lv("medium", 0.0, 0.02, 3), lv("low", 0.0, 0.02, 4)],
        aliases: &[("default", 1)],
        default: "default",
        reason_fr: "simulation de l'eau plus simple",
    },
    Ladder {
        key: "graphics.view_distance",
        label_fr: "Distance d'affichage",
        side: Side::Both,
        levels: &[lv("1.5", 0.0, 0.0, 0), lv("1.25", 0.08, 0.05, 4), lv("1", 0.08, 0.05, 5), lv("0.75", 0.08, 0.05, 8)],
        aliases: &[],
        default: "1",
        reason_fr: "moins d'objets à envoyer à la carte graphique, ce qui soulage le processeur",
    },
    Ladder {
        key: "graphics.lod_scale",
        label_fr: "Échelle du niveau de détail",
        side: Side::Both,
        levels: &[
            lv("4", 0.0, 0.0, 0),
            lv("2", 0.06, 0.03, 3),
            lv("1.5", 0.06, 0.03, 3),
            lv("1", 0.06, 0.03, 4),
            lv("0.75", 0.06, 0.03, 6),
            lv("0.5", 0.06, 0.03, 8),
            lv("0.25", 0.05, 0.02, 12),
        ],
        aliases: &[("default", 3)],
        default: "default",
        reason_fr: "les objets passent plus tôt en version simplifiée",
    },
    Ladder {
        key: "graphics.texture_detail",
        label_fr: "Détail des textures",
        side: Side::Gpu,
        levels: &[lv("full", 0.0, 0.0, 0), lv("1 level down", 0.0, 0.02, 4), lv("2 levels down", 0.0, 0.02, 6)],
        aliases: &[],
        default: "full",
        reason_fr: "moins de mémoire vidéo et de bande passante",
    },
    Ladder {
        key: VSYNC_KEY,
        label_fr: "VSync",
        side: Side::Cpu,
        levels: &[lv("on", 0.0, 0.0, 0), lv("off", 0.05, 0.0, 0)],
        aliases: &[],
        default: "off",
        reason_fr: "le processeur n'attend plus l'écran",
    },
    Ladder {
        key: FG_KEY,
        label_fr: "Génération d'images",
        side: Side::FrameGen,
        levels: &[lv("off", 0.0, 0.0, 0), lv("2x", 0.0, 0.0, 5), lv("3x", 0.0, 0.0, 8)],
        aliases: &[("4x", 2), ("5x", 2), ("6x", 2)],
        default: "off",
        reason_fr: "double les images affichées sans charger le processeur",
    },
];

/// Keys whose change takes a restart: `When::Restart` rows of
/// `launcher/crates/larp-settings-core/src/registry.rs` (the graphics,
/// display and raw-block ones that a proposal could touch, plus the others
/// of the registry so the list is complete).
pub const RESTART_KEYS: &[&str] = &[
    "graphics.fg_backend",
    "graphics.aim_vignette",
    "graphics.aniso_16",
    "graphics.hair_tile_shadows",
    "graphics.tree_tessellation",
    "graphics.stream_budget",
    "display.resolution",
    "display.hdr",
    "display.hdr_auto",
    "controls.ds_ps5_feel",
    "graphics.dlss_nr",
    "graphics.dlss_nr_build",
    "graphics.mfg_unlocker",
    "graphics.weather_fix",
    "graphics.water_disturber_order",
    "audio.legacy_audio_clamp",
    "meta.console",
    "display.monitor",
    "graphics.low_memory",
    "graphics.shader_replace",
    "graphics.sm86_fg",
    "graphics.sm86_fg_engine",
    "graphics.sm86_fg_hud",
    "graphics.ui_half",
    "raw_block.desired_fps",
    "raw_block.tessellation",
    "raw_block.texture_quality",
    "raw_block.async_compute_enabled",
    "raw_block.bvh_quality",
    "raw_block.hair_gpu_memory_budget",
    "raw_block.rt_directional_shadows",
    "raw_block.rt_local_shadows",
    "raw_block.rt_lod_light_shadows",
    "raw_block.rt_dynamic_shadows",
    "raw_block.transfer_queues_enabled",
    "raw_block.water_tessellation_quality",
    "raw_block.map_msaa",
    "raw_block.vrs_enabled",
];

pub fn needs_restart(key: &str) -> bool {
    RESTART_KEYS.contains(&key)
}

/// The changes in the order to apply them: live ones first, those that
/// take a restart last, each group in its given order.
pub fn apply_order(changes: &[Change]) -> Vec<&Change> {
    let live = changes.iter().filter(|c| !needs_restart(&c.key));
    let restart = changes.iter().filter(|c| needs_restart(&c.key));
    live.chain(restart).collect()
}

pub fn ladder(key: &str) -> Option<&'static Ladder> {
    LADDERS.iter().find(|l| l.key == key)
}

/// The level a token stands for on a ladder, aliases included.
pub fn level_of(ladder: &Ladder, token: &str) -> Option<usize> {
    ladder
        .levels
        .iter()
        .position(|l| l.token == token)
        .or_else(|| ladder.aliases.iter().find(|(t, _)| *t == token).map(|&(_, i)| i))
}

/// One setting to change, as the engine applies it: `section.key` and tokens.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub key: String,
    pub label_fr: String,
    pub from: String,
    pub to: String,
    pub reason_fr: String,
}

impl Change {
    pub fn new(key: &str, label_fr: &str, from: &str, to: &str, reason_fr: &str) -> Self {
        Self {
            key: key.to_owned(),
            label_fr: label_fr.to_owned(),
            from: from.to_owned(),
            to: to.to_owned(),
            reason_fr: reason_fr.to_owned(),
        }
    }

    /// `Génération d'images : Désactivé -> 2× (double les images affichées ...)`.
    pub fn line_fr(&self) -> String {
        format!(
            "{} : {} -> {} ({})",
            self.label_fr,
            token_fr(&self.key, &self.from),
            token_fr(&self.key, &self.to),
            self.reason_fr
        )
    }
}

/// Percentages, 0 to 100.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scores {
    /// 100 minus the quality cost of every step taken in the session.
    pub quality: u8,
    /// Predicted shown rate over the target, capped at 100.
    pub performance: u8,
    /// From the 1 % low, the microstutters, frame generation and the cap.
    pub fluidity: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// The target is reached: nothing to change.
    ReachedKeep,
    /// Settings go down to reach the target.
    #[default]
    Proposed,
    /// Among them, frame generation.
    ProposedWithFrameGen,
    /// Even the fastest settings would not reach it.
    Unreachable,
    /// Reached with headroom: one quality step given back.
    Relax,
}

impl Verdict {
    pub fn words_fr(self) -> &'static str {
        match self {
            Self::ReachedKeep => "cible atteinte, réglages conservés",
            Self::Proposed => "réglages proposés",
            Self::ProposedWithFrameGen => "réglages proposés, avec génération d'images",
            Self::Unreachable => "cible hors de portée",
            Self::Relax => "cible dépassée, un cran de qualité rendu",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Proposal {
    pub target_fps: u16,
    /// Shown rate when frame generation was on, else the real one.
    pub measured_fps: f32,
    /// Shown rate after the changes (real when no frame generation).
    pub predicted_fps: f32,
    #[serde(default)]
    pub predicted_real_fps: f32,
    pub bound: Bound,
    pub changes: Vec<Change>,
    pub scores: Scores,
    pub verdict: Verdict,
    /// Two to four sentences: what limits, what changes, what to expect.
    pub text_fr: String,
    pub iteration: u8,
}

impl Proposal {
    pub fn uses_frame_gen(&self) -> bool {
        self.changes.iter().any(|c| c.key == FG_KEY && c.to != "off")
    }

    /// Whether the session may run again after this one.
    pub fn may_continue(&self) -> bool {
        self.iteration < MAX_ITERATIONS && !self.changes.is_empty() && matches!(self.verdict, Verdict::Proposed | Verdict::ProposedWithFrameGen | Verdict::Relax)
    }
}

/// French texts of the preset rows, back to their tokens (the in-game
/// catalog, `crates/larp-ingame-ui/src/settings.rs`, and `canon.rs`).
const UPSCALER_FR: &[(&str, &str)] = &[
    ("dlss", "DLSS"),
    ("fsr", "FSR"),
    ("xess", "XeSS"),
    ("off", "Désactivé"),
    ("dittosr", "DittoSR"),
];
const MODE_FR: &[(&str, &str)] = &[
    ("perf", "Performance"),
    ("balanced", "Équilibré"),
    ("quality", "Qualité"),
    ("ultra-quality", "Ultra qualité"),
    ("native", "DLAA"),
    ("ultra-perf", "Ultra performance"),
];
const FG_FR: &[(&str, &str)] =
    &[("off", "Désactivé"), ("2x", "2×"), ("3x", "3×"), ("4x", "4×"), ("5x", "5×"), ("6x", "6×")];
const ON_OFF_FR: &[(&str, &str)] = &[("off", "Désactivé"), ("on", "Activé")];
const RT_FR: &[(&str, &str)] = &[
    ("off", "Par défaut (origine)"),
    ("crisp", "Net"),
    ("max", "Max"),
    ("auto", "Auto"),
    ("raw", "Brut"),
    ("rr", "RR"),
];
const PT_FR: &[(&str, &str)] = &[("off", "Désactivé"), ("lite", "Allégé"), ("full", "Complet")];
const REFLEX_FR: &[(&str, &str)] = &[
    ("off", "Désactivé"),
    ("reflex", "Activé"),
    ("reflex_boost", "Activé + Boost"),
    ("frame_warp", "Frame Warp"),
];
const QUALITY_FR: &[(&str, &str)] =
    &[("default", "Par défaut"), ("low", "Bas"), ("medium", "Moyen"), ("high", "Élevé"), ("ultra", "Ultra")];
const TEXTURE_FR: &[(&str, &str)] =
    &[("full", "Complet"), ("1 level down", "Un niveau de moins"), ("2 levels down", "Deux niveaux de moins")];

fn table_of(key: &str) -> Option<&'static [(&'static str, &'static str)]> {
    Some(match key {
        UPSCALER_KEY => UPSCALER_FR,
        UPSCALER_MODE_KEY => MODE_FR,
        FG_KEY => FG_FR,
        "graphics.rt_ultra" => RT_FR,
        "graphics.path_tracing" => PT_FR,
        REFLEX_KEY => REFLEX_FR,
        "graphics.texture_detail" => TEXTURE_FR,
        "graphics.ray_reconstruction" | "graphics.rt_gi_ultra" | "graphics.hair_tile_shadows" | VSYNC_KEY => ON_OFF_FR,
        "graphics.directional_shadow_quality"
        | "graphics.local_shadow_quality"
        | "graphics.soft_shadows"
        | "graphics.volumetrics_quality"
        | "graphics.reflection_quality"
        | "graphics.water_quality" => QUALITY_FR,
        _ => return None,
    })
}

/// The French text of a token, as the in-game row shows it; numbers get a
/// comma, the frame cap its unit, an unknown token passes through.
pub fn token_fr(key: &str, token: &str) -> String {
    if key == CAP_KEY {
        return match token {
            "0" | "" => "Illimité".to_owned(),
            n => format!("{n} FPS"),
        };
    }
    if let Some(table) = table_of(key) {
        if let Some((_, text)) = table.iter().find(|(t, _)| *t == token) {
            return (*text).to_owned();
        }
    }
    if token == "default" {
        return "Par défaut".to_owned();
    }
    token.replace('.', ",")
}

/// The token of a French row text, `None` when the text is not in the table.
fn token_of(table: &'static [(&'static str, &'static str)], text: &str) -> Option<&'static str> {
    table.iter().find(|(_, t)| *t == text).map(|(token, _)| *token)
}

/// The settings a proposal works on: `section.key` -> token. Built from the
/// run's `settings` (the live catalog, when the engine filled it) over what
/// the `Preset` texts say; a key neither gives is read as the registry's
/// default when a ladder is walked.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Current(pub BTreeMap<String, String>);

impl Current {
    pub fn from_run(run: &Run) -> Self {
        let mut map = BTreeMap::new();
        let p = &run.preset;
        let mut put = |key: &str, token: Option<&str>| {
            if let Some(t) = token.filter(|t| !t.is_empty()) {
                map.insert(key.to_owned(), t.to_owned());
            }
        };
        put(UPSCALER_KEY, token_of(UPSCALER_FR, &p.upscaler).or((p.upscaler == "DLSS RR").then_some("dlss")));
        put(UPSCALER_MODE_KEY, token_of(MODE_FR, &p.quality));
        put(FG_KEY, token_of(FG_FR, &p.frame_gen));
        put(
            "graphics.ray_reconstruction",
            token_of(ON_OFF_FR, &p.ray_reconstruction).or((p.upscaler == "DLSS RR").then_some("on")),
        );
        put("graphics.rt_ultra", token_of(RT_FR, &p.rt));
        put("graphics.path_tracing", token_of(PT_FR, &p.path_tracing));
        put(REFLEX_KEY, token_of(REFLEX_FR, &p.reflex));
        put(VSYNC_KEY, token_of(ON_OFF_FR, &p.vsync));
        let cap = match p.cap_fps.as_str() {
            "" => None,
            "Illimité" => Some("0".to_owned()),
            s => s.strip_suffix(" FPS").map(str::to_owned),
        };
        if let Some(cap) = cap {
            map.insert(CAP_KEY.to_owned(), cap);
        }
        match p.resolution_scale.as_str() {
            "" => {}
            "Par défaut" => {
                map.insert("graphics.scaling_mode".to_owned(), "default".to_owned());
            }
            s => {
                map.insert("graphics.scaling_mode".to_owned(), s.to_owned());
            }
        }
        for (k, v) in &run.settings {
            map.insert(k.clone(), v.clone());
        }
        Self(map)
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }

    /// The token of a ladder's key, the registry default when unknown.
    pub fn token(&self, ladder: &Ladder) -> &str {
        self.get(ladder.key).unwrap_or(ladder.default)
    }

    /// Where the current value sits on the ladder; an unknown token is read
    /// as the registry default's level.
    pub fn level(&self, ladder: &Ladder) -> usize {
        level_of(ladder, self.token(ladder)).or_else(|| level_of(ladder, ladder.default)).unwrap_or(0)
    }

    /// The frame cap in force, `None` when unlimited or unknown.
    pub fn cap(&self) -> Option<u16> {
        self.get(CAP_KEY).and_then(|c| c.parse::<u16>().ok()).filter(|&c| c > 0)
    }
}

/// Whether the GPU drives multi-frame generation (3x) natively: NVIDIA
/// GeForce RTX 50 series (5050 to 5090); the 40 series stops at 2x, and the
/// "RTX 5000 Ada" workstation cards are of that generation. Read from
/// `Hardware.gpu`.
pub fn multi_frame_gen(gpu: &str) -> bool {
    let upper = gpu.to_ascii_uppercase();
    let Some(at) = upper.find("RTX") else {
        return false;
    };
    let digits: String = upper[at + 3..].chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect();
    digits.len() == 4 && digits.starts_with("50") && digits != "5000"
}

fn is_nvidia(gpu: &str) -> bool {
    let upper = gpu.to_ascii_uppercase();
    upper.contains("NVIDIA") || upper.contains("GEFORCE") || upper.contains("RTX")
}

/// The frame-time model, calibrated to the run.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Model {
    cpu_ms: f32,
    gpu_ms: f32,
    /// Measured real frame time over `max(cpu, gpu)`.
    overhead: f32,
    /// Frame generation multiplier, 1 when off.
    fg: u8,
}

fn fg_shown(fg: u8) -> f32 {
    if fg <= 1 { 1.0 } else { f32::from(fg) * FG_SHOWN_EFFICIENCY }
}

impl Model {
    /// `cap_hold`: the measured rate sat on a cap below the target, so the
    /// present wait is not the machine's time.
    fn from_run(run: &Run, current: &Current, cap_hold: bool) -> Self {
        let real_ms = if run.overall.fps > 0.0 { 1000.0 / run.overall.fps } else { 0.0 };
        let p = &run.phases;
        let (mut cpu, mut gpu, mut overhead) = match (p.cpu_ms > 0.0, p.gpu_ms > 0.0) {
            (true, true) => (p.cpu_ms, p.gpu_ms, real_ms / p.cpu_ms.max(p.gpu_ms)),
            (true, false) => (p.cpu_ms, p.cpu_ms, real_ms / p.cpu_ms),
            (false, true) => (p.gpu_ms, p.gpu_ms, real_ms / p.gpu_ms),
            (false, false) => (real_ms, real_ms, 1.0),
        };
        if cap_hold {
            cpu = (cpu - p.present_wait_ms).max(gpu.min(cpu) * 0.5).max(1.0);
            gpu = gpu.max(1.0);
            overhead = 1.0;
        }
        if !overhead.is_finite() || overhead <= 0.0 {
            overhead = 1.0;
        }
        let fg = match current.get(FG_KEY) {
            Some("2x") => 2,
            Some("3x") => 3,
            Some("4x") => 4,
            Some("5x") => 5,
            Some("6x") => 6,
            _ => 1,
        };
        Self { cpu_ms: cpu.max(0.01), gpu_ms: gpu.max(0.01), overhead, fg }
    }

    fn real_ms(&self) -> f32 {
        self.cpu_ms.max(self.gpu_ms) * self.overhead
    }

    fn real_fps(&self) -> f32 {
        1000.0 / self.real_ms()
    }

    fn shown_fps(&self) -> f32 {
        self.real_fps() * fg_shown(self.fg)
    }

    /// Takes the step from level `from` to level `to` of `ladder` (either
    /// direction).
    fn step(&mut self, ladder: &Ladder, from: usize, to: usize) {
        if ladder.side == Side::FrameGen {
            let new_fg = to as u8 + 1;
            // Undo the current FG cost, then charge the new one.
            self.gpu_ms /= fg_gpu_factor(self.fg);
            self.gpu_ms *= fg_gpu_factor(new_fg);
            self.fg = new_fg;
            return;
        }
        match from.cmp(&to) {
            Ordering::Less => {
                for level in &ladder.levels[from + 1..=to] {
                    self.cpu_ms *= 1.0 - level.cpu_cut;
                    self.gpu_ms *= 1.0 - level.gpu_cut;
                }
            }
            Ordering::Greater => {
                for level in ladder.levels[to + 1..=from].iter().rev() {
                    self.cpu_ms /= 1.0 - level.cpu_cut;
                    self.gpu_ms /= 1.0 - level.gpu_cut;
                }
            }
            Ordering::Equal => {}
        }
    }
}

/// GPU time factor of a frame-generation multiplier against off.
fn fg_gpu_factor(fg: u8) -> f32 {
    if fg <= 1 {
        1.0
    } else {
        (1.0 + FG_GPU_COST) * (1.0 + FG_GPU_COST_EXTRA).powi(i32::from(fg) - 2)
    }
}

/// Quality points between two levels of a ladder: positive going down.
fn cost_between(ladder: &Ladder, from: usize, to: usize) -> i32 {
    let (lo, hi) = (from.min(to), from.max(to));
    let sum: i32 = ladder.levels[lo + 1..=hi].iter().map(|l| i32::from(l.cost)).sum();
    if to > from { sum } else { -sum }
}

/// The direction of an earlier change of the session on `key`: `Less` when
/// it went down the ladder, `Greater` when it went up.
fn applied_direction(applied: &[Change], key: &str) -> Option<Ordering> {
    let ladder = ladder(key)?;
    let mut dir = None;
    for c in applied.iter().filter(|c| c.key == key) {
        if let (Some(f), Some(t)) = (level_of(ladder, &c.from), level_of(ladder, &c.to)) {
            dir = Some(t.cmp(&f).reverse());
        }
    }
    dir
}

/// One ladder of the walk: where the session started and where it is.
struct Slot {
    ladder: &'static Ladder,
    start: usize,
    now: usize,
}

/// Fluidity before any change: the 1 % low over the rate, minus the
/// microstutter share.
fn fluidity_base(run: &Run) -> f32 {
    let all = &run.overall;
    if all.fps <= 0.0 || all.frames == 0 {
        return 0.0;
    }
    let ratio = (all.low_1 / all.fps).clamp(0.0, 1.0);
    let micro_percent = run.microstutters() as f32 * 100.0 / all.frames as f32;
    let penalty = (micro_percent * MICRO_PENALTY_PER_PERCENT).min(MICRO_PENALTY_MAX);
    (ratio * 100.0 - penalty).clamp(0.0, 100.0)
}

fn percent(v: f32) -> u8 {
    v.round().clamp(0.0, 100.0) as u8
}

/// The proposal for `run`, measured with the settings `Current::from_run`
/// reads, toward `goal`; `iteration` counts the runs of the session from 1.
/// Earlier changes of the session (`run.applied`) are never undone: a key
/// walked down is not given back, a key given back is not walked down again.
pub fn propose(run: &Run, goal: Goal, iteration: u8) -> Proposal {
    let target = f32::from(goal.target_fps.max(1));
    let current = Current::from_run(run);
    let real = run.overall.fps;
    let shown = run.shown_fps();
    let measured = shown.unwrap_or(real);
    let low_1 = if real > 0.0 { run.overall.low_1 * measured / real } else { 0.0 };
    let held = run.held_by_cap();
    let bound = if held.is_some() { Bound::Unknown } else { run.phases.bound };
    let fluid = fluidity_base(run);
    let applied = run.applied.as_slice();
    let applied_cost: i32 = applied
        .iter()
        .filter_map(|c| {
            let l = ladder(&c.key)?;
            Some(cost_between(l, level_of(l, &c.from)?, level_of(l, &c.to)?))
        })
        .sum();
    let fg_on_now = current.get(FG_KEY).is_some_and(|t| t != "off");
    let cap = current.cap();
    let locked = |key: &str| run.locked.iter().any(|k| k == key);
    let cap_offered = CAP_TOKENS.contains(&goal.target_fps) && !locked(CAP_KEY);
    let cap_at_target = cap == Some(goal.target_fps);
    let limit_fr = limit_sentence_fr(run, measured, bound);

    let mut out = Proposal {
        target_fps: goal.target_fps,
        measured_fps: measured,
        predicted_fps: measured,
        predicted_real_fps: real,
        bound,
        changes: Vec::new(),
        scores: Scores::default(),
        verdict: Verdict::ReachedKeep,
        text_fr: String::new(),
        iteration,
    };
    let finish = |mut p: Proposal, quality_cost: i32, fg_after: bool, cap_after: bool, text: String| {
        let mut fluidity = fluid;
        if fg_after {
            fluidity += FG_FLUIDITY_BONUS;
        }
        if cap_after {
            fluidity += CAP_FLUIDITY_BONUS;
        }
        p.scores = Scores {
            quality: percent(100.0 - quality_cost as f32),
            performance: percent(p.predicted_fps / target * 100.0),
            fluidity: percent(fluidity),
        };
        p.text_fr = text;
        p
    };

    // Reached: keep, or give one step back when there is headroom.
    if real > 0.0 && measured >= target * REACHED && low_1 >= target * LOW_HOLD {
        let mut model = Model::from_run(run, &current, false);
        if measured >= target * RELAX_HEADROOM {
            let mut best: Option<(&'static Ladder, usize, f32, i32)> = None;
            for l in LADDERS {
                let now = current.level(l);
                if now == 0 || locked(l.key) || applied_direction(applied, l.key).is_some() {
                    continue;
                }
                if l.side == Side::FrameGen && now == 2 && !multi_frame_gen(&run.hardware.gpu) {
                    // 3x on a card without it was never ours; leave it.
                    continue;
                }
                let mut after = model;
                after.step(l, now, now - 1);
                let predicted = after.shown_fps();
                if predicted < target {
                    continue;
                }
                let regained = -cost_between(l, now, now - 1);
                if best.is_none_or(|b| regained > b.3) {
                    best = Some((l, now - 1, predicted, regained));
                }
            }
            if let Some((l, to, predicted, regained)) = best {
                let from = current.level(l);
                model.step(l, from, to);
                out.changes.push(Change::new(
                    l.key,
                    l.label_fr,
                    l.levels[from].token,
                    l.levels[to].token,
                    "la cible est dépassée, ce cran de qualité est rendu",
                ));
                out.predicted_fps = predicted;
                out.predicted_real_fps = model.real_fps();
                out.verdict = Verdict::Relax;
                let text = format!(
                    "{limit_fr} La cible de {} FPS est dépassée avec de la marge : {} remonte à {}. Attendez-vous à environ {} FPS{} ; le benchmark suivant le confirme (essai {} sur {}).",
                    goal.target_fps,
                    l.label_fr.to_lowercase(),
                    token_fr(l.key, l.levels[to].token),
                    fr(predicted, 0),
                    if model.fg > 1 { " affichés" } else { "" },
                    iteration.saturating_add(1).min(MAX_ITERATIONS),
                    MAX_ITERATIONS
                );
                return finish(out, applied_cost - regained, model.fg > 1, cap_at_target, text);
            }
        }
        let text = format!(
            "{limit_fr} La cible de {} FPS est atteinte ({} FPS{}, 1 % low {}) : rien à changer.{}",
            goal.target_fps,
            fr(measured, 1),
            if shown.is_some() { " affichés" } else { "" },
            fr(low_1, 1),
            if fg_on_now { " La génération d'images reste active : elle ajoute un peu de latence." } else { "" }
        );
        return finish(out, applied_cost, fg_on_now, cap_at_target, text);
    }

    // The average holds and the lows do not: no picture setting is known to
    // cure that, a cap at the target may.
    if real > 0.0 && measured >= target * REACHED {
        let facts = format!(
            "{limit_fr} La moyenne tient la cible de {} FPS, mais le 1 % low tombe à {} FPS.",
            goal.target_fps,
            fr(low_1, 1)
        );
        if cap_offered && !cap_at_target {
            let from = cap.map_or_else(|| "0".to_owned(), |c| c.to_string());
            out.changes.push(Change::new(CAP_KEY, CAP_LABEL_FR, &from, &goal.target_fps.to_string(), CAP_REASON_FR));
            out.verdict = Verdict::Proposed;
            let text = format!("{facts} Une limite à la cible peut régulariser le rythme ; baisser la qualité n'y changerait rien de sûr.");
            return finish(out, applied_cost, fg_on_now, true, text);
        }
        let text = format!("{facts} Ces creux viennent d'à-coups que les réglages d'image ne corrigent pas : les réglages sont conservés.");
        return finish(out, applied_cost, fg_on_now, cap_at_target, text);
    }

    // Not reached: walk the ladders down, best gain per quality point first.
    // Under a cap nothing says what the machine can do, so no other setting is
    // judged on this run: the cap goes first and the next run measures.
    if let Some(c) = held.filter(|_| !locked(CAP_KEY)) {
        if applied_direction(applied, CAP_KEY).is_some() || applied.iter().any(|a| a.key == CAP_KEY) {
            let text = format!("{limit_fr} Des passages plus lourds tirent la moyenne sous la cible de {} FPS : les réglages sont conservés.", goal.target_fps);
            out.verdict = Verdict::Unreachable;
            return finish(out, applied_cost, fg_on_now, cap_at_target, text);
        }
        // A target the row does not offer takes the next cap above it.
        let to = if f32::from(c) < target { CAP_TOKENS.iter().copied().find(|&t| t >= goal.target_fps).unwrap_or(0) } else { 0 };
        out.changes.push(Change::new(CAP_KEY, CAP_LABEL_FR, &c.to_string(), &to.to_string(), "la limite actuelle cache ce que le PC peut faire"));
        out.verdict = Verdict::Proposed;
        let text = format!("{limit_fr} Changez-la d'abord : le benchmark suivant mesurera la vraie marge avant de toucher à la qualité.");
        return finish(out, applied_cost, fg_on_now, false, text);
    }
    let mut model = Model::from_run(run, &current, held.is_some());
    let mut slots: Vec<Slot> = LADDERS
        .iter()
        .filter(|l| !locked(l.key) && applied_direction(applied, l.key) != Some(Ordering::Greater))
        .map(|l| Slot { ladder: l, start: current.level(l), now: current.level(l) })
        .collect();
    if locked(UPSCALER_KEY) && current.get(UPSCALER_KEY) == Some("off") {
        slots.retain(|s| s.ladder.key != UPSCALER_MODE_KEY);
    }
    let mfg = multi_frame_gen(&run.hardware.gpu);
    let mut cost = 0_i32;
    while model.shown_fps() < target {
        let before = model.shown_fps();
        let mut best: Option<(usize, f32, f32)> = None;
        let mut best_fg: Option<(usize, f32, f32)> = None;
        for (i, s) in slots.iter().enumerate() {
            let to = s.now + 1;
            let Some(level) = s.ladder.levels.get(to) else { continue };
            if s.ladder.side == Side::FrameGen && to >= 2 && !mfg {
                continue;
            }
            let mut after = model;
            after.step(s.ladder, s.now, to);
            let gain = after.shown_fps() - before;
            if gain <= 1e-3 {
                continue;
            }
            let eff = gain / f32::from(level.cost).max(FREE_STEP_COST);
            let slot = if s.ladder.side == Side::FrameGen { &mut best_fg } else { &mut best };
            if (*slot).is_none_or(|b| eff > b.1) {
                *slot = Some((i, eff, gain));
            }
        }
        // A GPU-bound machine gets its picture steps first; frame generation
        // is its last resort. Elsewhere it competes like any step.
        let pick = match bound {
            Bound::Gpu => best.or(best_fg),
            _ => match (best, best_fg) {
                (Some(b), Some(f)) => Some(if f.1 >= b.1 { f } else { b }),
                (b, f) => b.or(f),
            },
        };
        let Some((i, _, _)) = pick else { break };
        let s = &mut slots[i];
        model.step(s.ladder, s.now, s.now + 1);
        s.now += 1;
    }
    for s in &slots {
        if s.now > s.start {
            cost += cost_between(s.ladder, s.start, s.now);
            if s.ladder.key == UPSCALER_MODE_KEY && current.get(UPSCALER_KEY) == Some("off") {
                let to = if is_nvidia(&run.hardware.gpu) { "dlss" } else { "fsr" };
                out.changes.push(Change::new(UPSCALER_KEY, "Upscaler", "off", to, "l'upscaler doit être actif pour que sa qualité compte"));
            }
            out.changes.push(Change::new(
                s.ladder.key,
                s.ladder.label_fr,
                s.ladder.levels[s.start].token,
                s.ladder.levels[s.now].token,
                s.ladder.reason_fr,
            ));
        }
    }
    let reached = model.shown_fps() >= target;
    let fg_after = model.fg > 1;
    out.predicted_fps = model.shown_fps();
    out.predicted_real_fps = model.real_fps();
    // Hygiene: the cap at the target and Reflex, when something changes.
    let cap_after = if reached && cap_offered && !cap_at_target {
        let from = cap.map(|c| c.to_string()).unwrap_or_else(|| "0".to_owned());
        out.changes.push(Change::new(
            CAP_KEY,
            CAP_LABEL_FR,
            &from,
            &goal.target_fps.to_string(),
            CAP_REASON_FR,
        ));
        true
    } else {
        cap_at_target
    };
    if !out.changes.is_empty() && !locked(REFLEX_KEY) && current.get(REFLEX_KEY).is_some_and(|t| t == "off") {
        out.changes.push(Change::new(
            REFLEX_KEY,
            "NVIDIA Reflex",
            "off",
            "reflex",
            "réduit la latence, surtout avec la génération d'images",
        ));
    }
    let fg_change = out.changes.iter().find(|c| c.key == FG_KEY).cloned();
    out.verdict = if !reached {
        Verdict::Unreachable
    } else if fg_change.is_some() {
        Verdict::ProposedWithFrameGen
    } else {
        Verdict::Proposed
    };
    let shown_word = if fg_after { " affichés" } else { "" };
    let text = match out.verdict {
        Verdict::Unreachable => {
            let reachable = TARGETS.iter().rev().find(|&&t| f32::from(t) <= out.predicted_fps).copied();
            let advice = match reachable {
                Some(t) => format!(" Visez plutôt {t} FPS."),
                None => String::new(),
            };
            if out.changes.is_empty() {
                format!(
                    "{limit_fr} Même les réglages les plus rapides ne porteraient pas votre PC à {} FPS : il resterait vers {} FPS{shown_word}.{advice}",
                    goal.target_fps,
                    fr(out.predicted_fps, 0)
                )
            } else {
                format!(
                    "{limit_fr} Même en baissant tout ({}), votre PC resterait vers {} FPS{shown_word}, sous la cible de {} FPS.{advice}",
                    change_labels_fr(&out.changes),
                    fr(out.predicted_fps, 0),
                    goal.target_fps
                )
            }
        }
        Verdict::ProposedWithFrameGen => {
            let fg = fg_change.as_ref().map(|c| token_fr(FG_KEY, &c.to)).unwrap_or_default();
            let others: Vec<&Change> = out.changes.iter().filter(|c| c.key != FG_KEY && c.key != CAP_KEY && c.key != REFLEX_KEY).collect();
            let others_fr = if others.is_empty() {
                String::new()
            } else {
                format!(" S'y ajoutent : {}.", others.iter().map(|c| c.label_fr.to_lowercase()).collect::<Vec<_>>().join(", "))
            };
            format!(
                "{limit_fr} La génération d'images {fg} porte l'affichage à environ {} FPS pour {} FPS réels, sans alléger ce qui limite ; elle ajoute un peu de latence, que Reflex contient.{others_fr} Le benchmark suivant confirme (essai {} sur {}).",
                fr(out.predicted_fps, 0),
                fr(out.predicted_real_fps, 0),
                iteration.saturating_add(1).min(MAX_ITERATIONS),
                MAX_ITERATIONS
            )
        }
        _ => format!(
            "{limit_fr} Pour viser {} FPS : {}. Attendez-vous à environ {} FPS{shown_word} ; le benchmark suivant confirme (essai {} sur {}).",
            goal.target_fps,
            change_labels_fr(&out.changes),
            fr(out.predicted_fps, 0),
            iteration.saturating_add(1).min(MAX_ITERATIONS),
            MAX_ITERATIONS
        ),
    };
    finish(out, applied_cost + cost, fg_after, cap_after, text)
}

/// `qualité d'upscaling en Performance, ombres du soleil en Moyen`.
fn change_labels_fr(changes: &[Change]) -> String {
    let parts: Vec<String> = changes
        .iter()
        .filter(|c| c.key != CAP_KEY && c.key != REFLEX_KEY)
        .map(|c| format!("{} en {}", c.label_fr.to_lowercase(), token_fr(&c.key, &c.to)))
        .collect();
    if parts.is_empty() { "rien à baisser".to_owned() } else { parts.join(", ") }
}

/// The first sentence: what limits the frame rate.
fn limit_sentence_fr(run: &Run, measured: f32, bound: Bound) -> String {
    let p = &run.phases;
    let shown = if run.shown_fps().is_some() { " affichés" } else { "" };
    if let Some(cap) = run.held_by_cap() {
        return format!("La limite de {cap} FPS tient le rythme ({} FPS{shown}) : ce benchmark ne montre pas ce que le PC peut faire sans elle.", fr(measured, 1));
    }
    match bound {
        Bound::Cpu => format!(
            "Le processeur limite ({} ms par image contre {} ms pour la carte graphique) : {} FPS{shown}.",
            fr(p.cpu_ms, 1),
            fr(p.gpu_ms, 1),
            fr(measured, 1)
        ),
        Bound::Gpu => format!(
            "La carte graphique limite ({} ms par image contre {} ms pour le processeur) : {} FPS{shown}.",
            fr(p.gpu_ms, 1),
            fr(p.cpu_ms, 1),
            fr(measured, 1)
        ),
        Bound::Balanced => format!(
            "Processeur et carte graphique sont à égalité ({} et {} ms par image) : {} FPS{shown}.",
            fr(p.cpu_ms, 1),
            fr(p.gpu_ms, 1),
            fr(measured, 1)
        ),
        Bound::Unknown => format!("{} FPS{shown} mesurés, sans détail CPU/GPU.", fr(measured, 1)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::{Detail, Hardware, Preset, Run, SceneRun};
    use crate::ui::Phases;

    /// A run of `seconds` at `fps`, with the given CPU and GPU times per frame.
    fn run_at(fps: f32, cpu_ms: f32, gpu_ms: f32, gpu: &str) -> Run {
        let ms = 1000.0 / fps;
        let n = (fps * 20.0) as usize;
        let mut details: Vec<Detail> = (0..n)
            .map(|i| Detail {
                at: i as f32 * ms / 1000.0,
                ms,
                generated: Some(false),
                cpu_ms: Some(cpu_ms),
                gpu_ms: Some(gpu_ms),
                game_ms: Some(cpu_ms * 0.45),
                submit_ms: Some(cpu_ms * 0.35),
                present_wait_ms: Some(cpu_ms * 0.1),
                ..Default::default()
            })
            .collect();
        let mut run = Run {
            id: "20261227-120000".into(),
            hardware: Hardware {
                cpu: "Intel Core i9-10900K".into(),
                gpu: gpu.into(),
                width: 1920,
                height: 1080,
                ..Default::default()
            },
            preset: Preset {
                name: "Personnalisé".into(),
                upscaler: "DLSS".into(),
                quality: "Qualité".into(),
                frame_gen: "Désactivé".into(),
                ray_reconstruction: "Activé".into(),
                rt: "Par défaut (origine)".into(),
                path_tracing: "Désactivé".into(),
                resolution_scale: "Par défaut".into(),
                reflex: "Désactivé".into(),
                vsync: "Désactivé".into(),
                cap_fps: "Illimité".into(),
            },
            scenes: vec![SceneRun::new("Autoroute", 0, &mut details, &[])],
            ..Default::default()
        };
        run.finish();
        run
    }

    fn reference() -> Run {
        run_at(34.2, 28.4, 20.2, "NVIDIA GeForce RTX 5070 Ti")
    }

    #[test]
    fn the_goal_has_targets_a_notice_and_a_label() {
        assert_eq!(TARGETS, &[30, 40, 60, 90, 120, 144]);
        assert_eq!(Goal::new(60).label_fr(), "60 FPS visés");
        assert!(Goal::notice_fr().starts_with("Plus la cible est haute"));
        assert_eq!(MAX_ITERATIONS, 6);
    }

    #[test]
    fn ladders_are_consistent() {
        for l in LADDERS {
            assert!(l.levels.len() >= 2, "{}", l.key);
            assert_eq!((l.levels[0].cpu_cut, l.levels[0].gpu_cut, l.levels[0].cost), (0.0, 0.0, 0), "{}", l.key);
            assert!(level_of(l, l.default).is_some(), "{} default {} is on the ladder", l.key, l.default);
            for &(alias, at) in l.aliases {
                assert!(at < l.levels.len(), "{} alias {alias}", l.key);
                assert!(level_of(l, alias) == Some(at));
            }
            for lev in l.levels {
                assert!((0.0..1.0).contains(&lev.cpu_cut) && (0.0..1.0).contains(&lev.gpu_cut), "{}", l.key);
                assert!(!token_fr(l.key, lev.token).is_empty());
            }
            assert!(l.key.split_once('.').is_some(), "{}", l.key);
        }
        assert_eq!(LADDERS.iter().filter(|l| l.key == FG_KEY).count(), 1);
    }

    #[test]
    fn current_reads_the_preset_texts_as_tokens_and_settings_win() {
        let mut run = reference();
        let c = Current::from_run(&run);
        assert_eq!(c.get(UPSCALER_KEY), Some("dlss"));
        assert_eq!(c.get(UPSCALER_MODE_KEY), Some("quality"));
        assert_eq!(c.get(FG_KEY), Some("off"));
        assert_eq!(c.get("graphics.ray_reconstruction"), Some("on"));
        assert_eq!(c.get("graphics.rt_ultra"), Some("off"));
        assert_eq!(c.get(REFLEX_KEY), Some("off"));
        assert_eq!(c.get(CAP_KEY), Some("0"));
        assert_eq!(c.get("graphics.scaling_mode"), Some("default"));
        assert_eq!(c.cap(), None);
        // Unknown keys read as the registry default when a ladder is walked.
        let shadows = ladder("graphics.directional_shadow_quality").unwrap();
        assert_eq!(c.token(shadows), "default");
        assert_eq!(c.level(shadows), 1, "default inherits about high");
        run.settings.insert(UPSCALER_MODE_KEY.into(), "perf".into());
        run.settings.insert("graphics.directional_shadow_quality".into(), "ultra".into());
        run.preset.cap_fps = "60 FPS".into();
        run.preset.upscaler = "DLSS RR".into();
        run.preset.ray_reconstruction = String::new();
        let c = Current::from_run(&run);
        assert_eq!(c.get(UPSCALER_MODE_KEY), Some("perf"));
        assert_eq!(c.level(shadows), 0);
        assert_eq!(c.cap(), Some(60));
        assert_eq!((c.get(UPSCALER_KEY), c.get("graphics.ray_reconstruction")), (Some("dlss"), Some("on")));
    }

    #[test]
    fn a_cpu_bound_run_at_34_toward_60_gets_frame_generation_a_cap_and_reflex() {
        let run = reference();
        assert_eq!(run.phases.bound, Bound::Cpu);
        let p = propose(&run, Goal::new(60), 1);
        assert_eq!(p.verdict, Verdict::ProposedWithFrameGen, "{p:#?}");
        let keys: Vec<&str> = p.changes.iter().map(|c| c.key.as_str()).collect();
        assert_eq!(keys, [FG_KEY, CAP_KEY, REFLEX_KEY], "{p:#?}");
        let fg = &p.changes[0];
        assert_eq!((fg.from.as_str(), fg.to.as_str()), ("off", "2x"));
        assert_eq!((p.changes[1].from.as_str(), p.changes[1].to.as_str()), ("0", "60"));
        assert_eq!((p.changes[2].from.as_str(), p.changes[2].to.as_str()), ("off", "reflex"));
        assert!(p.predicted_fps >= 60.0, "{}", p.predicted_fps);
        assert!((p.predicted_real_fps - 34.2).abs() < 1.0, "the real rate does not move: {}", p.predicted_real_fps);
        assert_eq!(p.scores.quality, 95, "100 minus the 2x cost");
        assert_eq!(p.scores.performance, 100);
        assert!(p.text_fr.contains("latence"), "{}", p.text_fr);
        assert!(p.text_fr.contains("Le processeur limite (28,4 ms par image contre 20,2 ms"), "{}", p.text_fr);
        assert!(p.text_fr.contains("essai 2 sur 6"), "{}", p.text_fr);
        assert!(p.uses_frame_gen() && p.may_continue());
        assert_eq!(fg.line_fr(), "Génération d'images : Désactivé -> 2× (double les images affichées sans charger le processeur)");
        assert_eq!(p.changes[1].line_fr(), "Limite d'images par seconde : Illimité -> 60 FPS (une limite à la cible régularise le rythme)");
    }

    #[test]
    fn a_gpu_bound_run_at_45_toward_60_steps_the_upscaler_first() {
        let run = run_at(45.0, 15.0, 22.2, "NVIDIA GeForce RTX 4070");
        assert_eq!(run.phases.bound, Bound::Gpu);
        let p = propose(&run, Goal::new(60), 1);
        assert_eq!(p.verdict, Verdict::Proposed, "{p:#?}");
        assert_eq!(p.changes[0].key, UPSCALER_MODE_KEY, "{p:#?}");
        assert_eq!(p.changes[0].from, "quality");
        assert!(["balanced", "perf"].contains(&p.changes[0].to.as_str()), "{}", p.changes[0].to);
        assert!(!p.uses_frame_gen(), "no frame generation while picture steps remain: {p:#?}");
        assert!(p.predicted_fps >= 60.0, "{}", p.predicted_fps);
        assert!(p.scores.quality < 100 && p.scores.quality >= 70, "{}", p.scores.quality);
        assert!(p.text_fr.contains("La carte graphique limite"), "{}", p.text_fr);
        assert!(p.text_fr.contains("qualité d'upscaling en "), "{}", p.text_fr);
        assert!(p.changes.iter().any(|c| c.key == CAP_KEY && c.to == "60"));
    }

    #[test]
    fn an_upscaler_that_is_off_is_turned_on_with_its_first_step() {
        let mut run = run_at(45.0, 15.0, 22.2, "Radeon RX 7800 XT");
        run.preset.upscaler = "Désactivé".into();
        run.preset.quality = "DLAA".into();
        let p = propose(&run, Goal::new(60), 1);
        assert_eq!(p.changes[0].key, UPSCALER_KEY);
        assert_eq!(p.changes[0].to, "fsr", "not an NVIDIA card");
        assert_eq!(p.changes[1].key, UPSCALER_MODE_KEY);
        assert_eq!(p.changes[1].from, "native");
    }

    #[test]
    fn a_reached_run_keeps_its_settings() {
        let run = run_at(61.0, 14.0, 15.5, "NVIDIA GeForce RTX 5070 Ti");
        let p = propose(&run, Goal::new(60), 1);
        assert_eq!(p.verdict, Verdict::ReachedKeep, "{p:#?}");
        assert!(p.changes.is_empty());
        assert_eq!(p.scores.quality, 100);
        assert_eq!(p.scores.performance, 100);
        assert!(p.scores.fluidity >= 90, "{}", p.scores.fluidity);
        assert!(p.text_fr.contains("rien à changer"), "{}", p.text_fr);
        // Measured 0,97 of the target still counts, 0,96 does not.
        let p = propose(&run_at(58.3, 14.0, 17.0, "x"), Goal::new(60), 1);
        assert_eq!(p.verdict, Verdict::ReachedKeep);
        let p = propose(&run_at(57.5, 14.0, 17.3, "x"), Goal::new(60), 1);
        assert_ne!(p.verdict, Verdict::ReachedKeep);
    }

    #[test]
    fn headroom_gives_one_quality_step_back_but_never_undoes_the_session() {
        let mut run = run_at(80.0, 10.0, 12.5, "NVIDIA GeForce RTX 5070 Ti");
        run.settings.insert(UPSCALER_MODE_KEY.into(), "perf".into());
        let p = propose(&run, Goal::new(60), 1);
        assert_eq!(p.verdict, Verdict::Relax, "{p:#?}");
        assert_eq!(p.changes.len(), 1);
        assert_eq!((p.changes[0].key.as_str(), p.changes[0].from.as_str(), p.changes[0].to.as_str()), (UPSCALER_MODE_KEY, "perf", "balanced"));
        assert!(p.predicted_fps >= 60.0 && p.predicted_fps < 80.0, "{}", p.predicted_fps);
        assert_eq!(p.scores.quality, 100, "a step given back before any step taken does not cost");
        // The same headroom, but the upscaler step was this session's: untouched.
        run.applied = vec![Change::new(UPSCALER_MODE_KEY, "Qualité d'upscaling", "quality", "perf", "")];
        let p = propose(&run, Goal::new(60), 2);
        assert!(p.changes.iter().all(|c| c.key != UPSCALER_MODE_KEY), "{p:#?}");
        // Another key's step (ray tracing, 8 points) is given back instead.
        assert_eq!(p.changes.len(), 1);
        assert_eq!(p.scores.quality, 100 - 20 + 8, "the session's steps count against quality: {p:#?}");
    }

    #[test]
    fn iteration_two_never_undoes_iteration_one() {
        // Iteration 1 turned frame generation on; the confirmation run shows 65 FPS for 34 real.
        let mut run = reference();
        run.preset.frame_gen = "2×".into();
        run.preset.reflex = "Activé".into();
        run.preset.cap_fps = "60 FPS".into();
        for s in &mut run.scenes {
            s.set_shown(s.stats.frames * 19 / 10);
        }
        run.applied = vec![
            Change::new(FG_KEY, "Génération d'images", "off", "2x", ""),
            Change::new(CAP_KEY, "Limite d'images par seconde", "0", "60", ""),
            Change::new(REFLEX_KEY, "NVIDIA Reflex", "off", "reflex", ""),
        ];
        assert!(run.shown_fps().is_some());
        let p = propose(&run, Goal::new(60), 2);
        assert!(matches!(p.verdict, Verdict::ReachedKeep | Verdict::Relax), "{p:#?}");
        assert!(p.changes.iter().all(|c| c.key != FG_KEY), "frame generation stays: {p:#?}");
        assert_eq!(p.scores.quality, 95, "the session's 2x still counts");
        assert!(p.text_fr.contains("latence"), "{}", p.text_fr);
        assert!(p.measured_fps > 60.0);
        // A key given back in an earlier iteration is not walked down again.
        let mut run = run_at(45.0, 15.0, 22.2, "NVIDIA GeForce RTX 4070");
        run.applied = vec![Change::new(UPSCALER_MODE_KEY, "Qualité d'upscaling", "balanced", "quality", "")];
        let p = propose(&run, Goal::new(60), 3);
        assert!(p.changes.iter().all(|c| c.key != UPSCALER_MODE_KEY), "{p:#?}");
    }

    #[test]
    fn one_hundred_forty_four_is_out_of_reach_on_the_reference() {
        let run = reference();
        let p = propose(&run, Goal::new(144), 1);
        assert_eq!(p.verdict, Verdict::Unreachable, "{p:#?}");
        assert!(p.predicted_fps < 144.0);
        assert!(p.predicted_fps > 60.0, "frame generation 3x and less draw distance still help: {}", p.predicted_fps);
        assert!(p.changes.iter().any(|c| c.key == FG_KEY && c.to == "3x"), "{p:#?}");
        assert!(p.changes.iter().all(|c| c.key != CAP_KEY), "no cap when the target is out of reach");
        assert!(p.text_fr.contains("Visez plutôt"), "{}", p.text_fr);
        assert!(p.scores.performance < 100);
        assert!(!p.may_continue());
        // Without a multi-frame card, 3x is never proposed.
        let p = propose(&run_at(34.2, 28.4, 20.2, "NVIDIA GeForce RTX 3080"), Goal::new(144), 1);
        assert!(p.changes.iter().all(|c| !(c.key == FG_KEY && c.to == "3x")), "{p:#?}");
        assert!(multi_frame_gen("NVIDIA GeForce RTX 5090") && multi_frame_gen("RTX 5070 Ti"));
        assert!(!multi_frame_gen("NVIDIA GeForce RTX 4090") && !multi_frame_gen("NVIDIA RTX 5000 Ada Generation"));
        assert!(!multi_frame_gen("NVIDIA GeForce RTX 3080") && !multi_frame_gen("Radeon RX 7900 XTX") && !multi_frame_gen(""));
    }

    #[test]
    fn a_cap_below_the_target_is_lifted_first() {
        let mut run = run_at(30.0, 25.0, 15.0, "NVIDIA GeForce RTX 5070 Ti");
        run.preset.cap_fps = "30 FPS".into();
        let p = propose(&run, Goal::new(40), 1);
        assert_eq!(p.changes[0].key, CAP_KEY, "{p:#?}");
        assert_eq!((p.changes[0].from.as_str(), p.changes[0].to.as_str()), ("30", "40"));
        assert_eq!(p.changes.iter().filter(|c| c.key == CAP_KEY).count(), 1);
    }

    /// The run of 27/12 on the reference: 37,5 FPS under a 40 cap, whose wait
    /// the CPU time held (25,6 ms). It blamed the CPU and offered frame generation.
    #[test]
    fn a_capped_run_blames_nobody_and_only_moves_the_cap() {
        for (fps, cpu, target) in [(37.5, 25.6, 40), (35.8, 26.9, 40), (37.5, 25.6, 60)] {
            let mut run = run_at(fps, cpu, 18.0, "NVIDIA GeForce RTX 5070 Ti");
            assert_eq!(run.phases.bound, Bound::Cpu);
            run.preset.cap_fps = "40 FPS".into();
            run.finish();
            assert_eq!((run.phases.bound, run.scenes[0].phases.bound), (Bound::Unknown, Bound::Unknown));
            assert!(!run.advice.contains("processeur limite"), "{}", run.advice);
            let p = propose(&run, Goal::new(target), 1);
            assert_eq!(p.changes.iter().map(|c| c.key.as_str()).collect::<Vec<_>>(), [CAP_KEY], "{p:#?}");
            assert_eq!(p.changes[0].to, if target == 40 { "0" } else { "60" });
            assert!(p.text_fr.contains("La limite de 40 FPS") && !p.text_fr.contains("processeur"), "{}", p.text_fr);
            // A cap this session put there is not moved back and forth.
            run.applied = vec![Change::new(CAP_KEY, CAP_LABEL_FR, "0", "40", CAP_REASON_FR)];
            let p = propose(&run, Goal::new(target), 2);
            assert!(p.changes.is_empty() && !p.may_continue(), "{p:#?}");
        }
        // Far under the cap, the machine is what limits.
        let mut run = run_at(34.2, 28.4, 20.2, "NVIDIA GeForce RTX 5070 Ti");
        run.preset.cap_fps = "60 FPS".into();
        run.finish();
        assert_eq!(run.phases.bound, Bound::Cpu);
    }

    #[test]
    fn a_target_without_a_cap_of_its_own_gets_the_next_one_up_or_none() {
        let mut run = run_at(60.0, 9.0, 8.0, "NVIDIA GeForce RTX 5070 Ti");
        run.preset.cap_fps = "60 FPS".into();
        let p = propose(&run, Goal::new(90), 1);
        assert_eq!((p.changes[0].key.as_str(), p.changes[0].to.as_str()), (CAP_KEY, "120"), "{p:#?}");
        let p = propose(&run_at(70.0, 9.0, 14.2, "NVIDIA GeForce RTX 5070 Ti"), Goal::new(90), 1);
        assert!(p.changes.iter().all(|c| c.key != CAP_KEY), "the row has no 90: {p:#?}");
    }

    #[test]
    fn a_held_average_with_deep_lows_gets_a_cap_then_an_honest_word() {
        let mut run = run_at(61.0, 14.0, 15.5, "NVIDIA GeForce RTX 5070 Ti");
        run.overall.low_1 = 20.0;
        let p = propose(&run, Goal::new(60), 1);
        assert_eq!(p.verdict, Verdict::Proposed, "{p:#?}");
        assert_eq!(p.changes.len(), 1);
        assert_eq!(p.changes[0].key, CAP_KEY);
        assert!(p.text_fr.contains("1 % low tombe à 20,0 FPS") && !p.text_fr.contains("rien à baisser"), "{}", p.text_fr);
        run.preset.cap_fps = "60 FPS".into();
        let p = propose(&run, Goal::new(60), 2);
        assert_eq!(p.verdict, Verdict::ReachedKeep);
        assert!(p.changes.is_empty() && !p.may_continue());
        assert!(p.text_fr.contains("à-coups"), "{}", p.text_fr);
    }

    #[test]
    fn a_locked_row_is_never_proposed_and_every_ladder_is_live() {
        let mut run = reference();
        run.locked = vec![FG_KEY.into(), CAP_KEY.into(), REFLEX_KEY.into()];
        let p = propose(&run, Goal::new(60), 1);
        assert!(p.changes.iter().all(|c| !run.locked.contains(&c.key)), "{p:#?}");
        for l in LADDERS {
            assert!(!needs_restart(l.key), "{} takes a restart: the session could not confirm it", l.key);
        }
    }

    #[test]
    fn apply_order_puts_restart_keys_last_and_tokens_read_in_french() {
        let changes = vec![
            Change::new("graphics.hair_tile_shadows", "Ombres des cheveux", "on", "off", ""),
            Change::new(UPSCALER_MODE_KEY, "Qualité d'upscaling", "quality", "perf", ""),
            Change::new("display.resolution", "Résolution", "match_monitor", "1920x1080", ""),
            Change::new(FG_KEY, "Génération d'images", "off", "2x", ""),
        ];
        let order: Vec<&str> = apply_order(&changes).iter().map(|c| c.key.as_str()).collect();
        assert_eq!(order, [UPSCALER_MODE_KEY, FG_KEY, "graphics.hair_tile_shadows", "display.resolution"]);
        assert!(needs_restart("graphics.hair_tile_shadows") && needs_restart("raw_block.desired_fps"));
        assert!(!needs_restart(UPSCALER_MODE_KEY) && !needs_restart(CAP_KEY));
        assert_eq!(token_fr(UPSCALER_MODE_KEY, "ultra-perf"), "Ultra performance");
        assert_eq!(token_fr("graphics.view_distance", "0.75"), "0,75");
        assert_eq!(token_fr("graphics.lod_scale", "default"), "Par défaut");
        assert_eq!(token_fr("graphics.soft_shadows", "medium"), "Moyen");
        assert_eq!(token_fr(CAP_KEY, "0"), "Illimité");
        assert_eq!(token_fr(CAP_KEY, "144"), "144 FPS");
        assert_eq!(token_fr(REFLEX_KEY, "reflex"), "Activé");
        assert_eq!(token_fr("graphics.texture_detail", "1 level down"), "Un niveau de moins");
        assert_eq!(token_fr("x.y", "whatever"), "whatever");
    }

    #[test]
    fn the_model_calibrates_to_the_measured_rate_and_steps_both_ways() {
        let run = reference();
        let current = Current::from_run(&run);
        let mut m = Model::from_run(&run, &current, false);
        assert!((m.real_fps() - 34.2).abs() < 0.05, "{}", m.real_fps());
        assert_eq!(m.fg, 1);
        let l = ladder("graphics.view_distance").unwrap();
        let before = m;
        m.step(l, 2, 3);
        assert!((m.cpu_ms - 28.4 * 0.92).abs() < 1e-3);
        m.step(l, 3, 2);
        assert!((m.cpu_ms - before.cpu_ms).abs() < 1e-3 && (m.gpu_ms - before.gpu_ms).abs() < 1e-3);
        let fg = ladder(FG_KEY).unwrap();
        m.step(fg, 0, 1);
        assert_eq!(m.fg, 2);
        assert!((m.gpu_ms - 20.2 * 1.1).abs() < 1e-3);
        assert!((m.shown_fps() - 34.2 * 1.9).abs() < 0.1, "{}", m.shown_fps());
        m.step(fg, 1, 0);
        assert!((m.gpu_ms - 20.2).abs() < 1e-3 && m.fg == 1);
        assert_eq!(cost_between(l, 0, 3), 17);
        assert_eq!(cost_between(l, 3, 1), -13);
        // No phases: the frame is read as balanced and the fps still match.
        let mut bare = reference();
        bare.phases = Phases::default();
        let m = Model::from_run(&bare, &current, false);
        assert!((m.real_fps() - 34.2).abs() < 0.05);
        assert_eq!(m.cpu_ms, m.gpu_ms);
    }

    #[test]
    fn verdicts_and_proposals_serialize_in_snake_case_and_round_trip() {
        let p = propose(&reference(), Goal::new(60), 1);
        let json = serde_json::to_string(&p).unwrap();
        assert!(json.contains("\"verdict\":\"proposed_with_frame_gen\""), "{json}");
        assert!(json.contains("\"bound\":\"cpu\""));
        let back: Proposal = serde_json::from_str(&json).unwrap();
        assert_eq!(back, p);
        assert_eq!(Verdict::Unreachable.words_fr(), "cible hors de portée");
    }
}
