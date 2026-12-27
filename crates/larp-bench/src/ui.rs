//! What the in-game overlay shows of a benchmark: fixed-capacity, so that
//! `OverlayShell::build()` never allocates (`docs/ingame-ui-v3.md`, section 7).

use core::fmt;

pub const MAX_SCENES: usize = 12;
/// Frame-time buckets of one trace.
pub const TRACE_POINTS: usize = 240;
pub const MAX_HISTORY: usize = 12;
pub const MAX_MARKS: usize = 16;
/// Changes a proposal shows; the count says how many there are in all.
pub const MAX_CHANGES: usize = 10;

/// A fixed-capacity UTF-8 string, truncated at a character boundary.
#[derive(Clone, Copy)]
pub struct Text<const N: usize> {
    bytes: [u8; N],
    len: u16,
}

impl<const N: usize> Text<N> {
    pub const fn new() -> Self {
        Self { bytes: [0; N], len: 0 }
    }

    pub fn from_str(s: &str) -> Self {
        let mut t = Self::new();
        t.push_str(s);
        t
    }

    pub fn format(args: fmt::Arguments) -> Self {
        let mut t = Self::new();
        let _ = fmt::Write::write_fmt(&mut t, args);
        t
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len as usize]).unwrap_or("")
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn clear(&mut self) {
        self.len = 0;
    }

    /// Appends what fits, whole characters only.
    pub fn push_str(&mut self, s: &str) {
        let room = N.saturating_sub(self.len as usize);
        let mut take = s.len().min(room);
        while take > 0 && !s.is_char_boundary(take) {
            take -= 1;
        }
        let at = self.len as usize;
        self.bytes[at..at + take].copy_from_slice(&s.as_bytes()[..take]);
        self.len += take as u16;
    }
}

impl<const N: usize> fmt::Write for Text<N> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.push_str(s);
        Ok(())
    }
}

impl<const N: usize> Default for Text<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> fmt::Debug for Text<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

impl<const N: usize> PartialEq for Text<N> {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl<const N: usize> Eq for Text<N> {}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BenchPhase {
    #[default]
    Idle,
    /// The route is loaded; waiting for the world to be up.
    Waiting,
    /// The camera is in place and the scene loads around it.
    Settling,
    Flying,
    Saving,
    Done,
    Failed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Health {
    Good,
    Fair,
    #[default]
    Poor,
}

/// Why a frame was late. Words in `larp_bench::diagnosis`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cause {
    #[default]
    Unknown,
    Shaders,
    Copies,
    Gpu,
    Cpu,
    Display,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarkKind {
    #[default]
    Hitch,
    Microstutter,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mark {
    pub at_bucket: u16,
    pub ms: f32,
    pub kind: MarkKind,
    pub cause: Cause,
    pub pos: [f32; 3],
}

/// Which side held the frame back, from `cpu_ms` against `gpu_ms`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bound {
    #[default]
    Unknown,
    Cpu,
    Gpu,
    /// Within 10 % of each other.
    Balanced,
}

impl Bound {
    /// French, as the report and the results screen print it.
    pub fn words(self) -> &'static str {
        match self {
            Self::Unknown => "limite inconnue",
            Self::Cpu => "limité par le CPU",
            Self::Gpu => "limité par le GPU",
            Self::Balanced => "CPU et GPU à égalité",
        }
    }
}

/// Where a real frame's time went, averaged over a scene or a run, in ms.
/// `cpu_ms` is the whole CPU side (`game_ms + submit_ms + present_wait_ms`
/// roughly); `gpu_ms` the GPU busy time of the same frames.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Phases {
    pub cpu_ms: f32,
    /// From the previous present to the first command list submit: game,
    /// scripts, culling, recording.
    pub game_ms: f32,
    /// First submit to last submit: translation and queue work.
    pub submit_ms: f32,
    /// Present call to present return: pacing, vsync, swap-chain waits.
    pub present_wait_ms: f32,
    pub gpu_ms: f32,
    /// Time the frame waited on pipelines still being made.
    pub pso_ms: f32,
    /// Texture drain, mip uploads and DirectStorage waits.
    pub stream_ms: f32,
    pub bound: Bound,
}

/// Memory seen during a scene or a run, in MiB.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Memory {
    pub vram_start: u32,
    pub vram_end: u32,
    pub vram_peak: u32,
    pub vram_budget: u32,
    pub ram_start: u32,
    pub ram_end: u32,
    pub ram_peak: u32,
}

/// Whether the run's report was handed to the launcher for Discord.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SendState {
    #[default]
    NotSent,
    /// The request file is written; the launcher picks it up.
    Requested,
    Sent,
    /// The launcher has no webhook, or the request could not be written.
    Failed,
}

/// The two places a run can be sent to, each with its own button and its own state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendTarget {
    Discord,
    /// The 7th server, which keeps the run for the developers and posts nothing.
    Server,
}

impl SendTarget {
    pub const ALL: [SendTarget; 2] = [SendTarget::Discord, SendTarget::Server];
}

/// The live state of a run, polled every tick while the phase is not `Idle`.
#[derive(Clone, Copy, Debug)]
pub struct BenchSnapshot {
    pub phase: BenchPhase,
    pub scene: u8,
    pub scenes: u8,
    pub scene_name: Text<40>,
    /// Seconds into the current scene; below 0 while it settles.
    pub seconds_in: f32,
    pub seconds_total: f32,
    /// Over the last second.
    pub fps_real: f32,
    pub fps_shown: Option<f32>,
    /// The last 8 s: ms per real frame, oldest first.
    pub recent: [f32; TRACE_POINTS],
    pub recent_len: u16,
    /// `(index into recent, ms)`.
    pub recent_hitches: [(u16, f32); MAX_MARKS],
    pub recent_hitch_len: u8,
    pub recent_micro: [u16; MAX_MARKS],
    pub recent_micro_len: u8,
    /// Set when `Failed`.
    pub error: Text<120>,
    /// Over the last second.
    pub phases: Phases,
    pub vram_used_mib: u32,
    pub vram_budget_mib: u32,
    pub ram_mib: u32,
    /// Pipelines the frames of the last second waited for.
    pub pipelines_missing: u16,
    pub draws: u32,
}

impl Default for BenchSnapshot {
    fn default() -> Self {
        Self {
            phase: BenchPhase::Idle,
            scene: 0,
            scenes: 0,
            scene_name: Text::new(),
            seconds_in: 0.0,
            seconds_total: 0.0,
            fps_real: 0.0,
            fps_shown: None,
            recent: [0.0; TRACE_POINTS],
            recent_len: 0,
            recent_hitches: [(0, 0.0); MAX_MARKS],
            recent_hitch_len: 0,
            recent_micro: [0; MAX_MARKS],
            recent_micro_len: 0,
            error: Text::new(),
            phases: Phases::default(),
            vram_used_mib: 0,
            vram_budget_mib: 0,
            ram_mib: 0,
            pipelines_missing: 0,
            draws: 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SceneSummary {
    pub name: Text<40>,
    pub fps: f32,
    pub low_1: f32,
    pub fps_shown: Option<f32>,
    pub p50_ms: f32,
    pub p95_ms: f32,
    pub p99_ms: f32,
    pub worst_ms: f32,
    pub frames: u32,
    pub seconds: f32,
    pub hitches: u16,
    pub micro: u16,
    /// ms per frame, time-bucketed over the scene.
    pub trace: [f32; TRACE_POINTS],
    pub marks: [Mark; MAX_MARKS],
    pub mark_len: u8,
    pub phases: Phases,
    pub memory: Memory,
    pub pipelines_missing: u16,
    pub draws: u32,
}

impl Default for SceneSummary {
    fn default() -> Self {
        Self {
            name: Text::new(),
            fps: 0.0,
            low_1: 0.0,
            fps_shown: None,
            p50_ms: 0.0,
            p95_ms: 0.0,
            p99_ms: 0.0,
            worst_ms: 0.0,
            frames: 0,
            seconds: 0.0,
            hitches: 0,
            micro: 0,
            trace: [0.0; TRACE_POINTS],
            marks: [Mark::default(); MAX_MARKS],
            mark_len: 0,
            phases: Phases::default(),
            memory: Memory::default(),
            pipelines_missing: 0,
            draws: 0,
        }
    }
}

/// One proposed change, in the words of the menu rows.
#[derive(Clone, Copy, Debug, Default)]
pub struct ChangeView {
    pub label: Text<48>,
    pub from: Text<32>,
    pub to: Text<32>,
    pub reason: Text<112>,
}

/// The settings proposed after a run (`docs/benchmark.md`, section 9).
#[derive(Clone, Copy, Debug, Default)]
pub struct ProposalView {
    pub target_fps: u16,
    /// 0 to 100.
    pub quality: u8,
    pub performance: u8,
    pub fluidity: u8,
    pub measured_fps: f32,
    pub predicted_fps: f32,
    pub reached: bool,
    pub verdict: Text<64>,
    pub text: Text<512>,
    pub changes: [ChangeView; MAX_CHANGES],
    pub change_len: u8,
    /// Every change, shown or not.
    pub change_count: u8,
    /// This run's rank in its session, from 1.
    pub iteration: u8,
    /// The changes can be applied and a confirmation run started.
    pub may_continue: bool,
}

impl ProposalView {
    pub fn changes(&self) -> &[ChangeView] {
        &self.changes[..usize::from(self.change_len).min(MAX_CHANGES)]
    }
}

impl From<&crate::tune::Proposal> for ProposalView {
    fn from(p: &crate::tune::Proposal) -> Self {
        use crate::tune::{Verdict, token_fr};
        let mut out = ProposalView {
            target_fps: p.target_fps,
            quality: p.scores.quality,
            performance: p.scores.performance,
            fluidity: p.scores.fluidity,
            measured_fps: p.measured_fps,
            predicted_fps: p.predicted_fps,
            reached: matches!(p.verdict, Verdict::ReachedKeep | Verdict::Relax),
            verdict: Text::from_str(p.verdict.words_fr()),
            text: Text::from_str(&p.text_fr),
            change_len: p.changes.len().min(MAX_CHANGES) as u8,
            change_count: p.changes.len().min(usize::from(u8::MAX)) as u8,
            iteration: p.iteration.max(1),
            may_continue: p.may_continue(),
            ..ProposalView::default()
        };
        for (slot, c) in out.changes.iter_mut().zip(&p.changes) {
            *slot = ChangeView {
                label: Text::from_str(&c.label_fr),
                from: Text::from_str(&token_fr(&c.key, &c.from)),
                to: Text::from_str(&token_fr(&c.key, &c.to)),
                reason: Text::from_str(&c.reason_fr),
            };
        }
        out
    }
}

#[derive(Clone, Debug)]
pub struct RunSummary {
    /// `20261227-101200`, UTC.
    pub id: Text<16>,
    pub health: Health,
    pub headline: Text<120>,
    pub advice: Text<160>,
    pub playback: Text<160>,
    pub fps: f32,
    pub fps_shown: Option<f32>,
    pub low_1: f32,
    pub low_01: f32,
    pub hitches: u16,
    pub micro: u16,
    pub frames: u32,
    pub seconds: f32,
    pub engine: Text<40>,
    pub preset: Text<32>,
    pub pc: Text<96>,
    pub scenes: [SceneSummary; MAX_SCENES],
    pub scene_len: u8,
    /// The whole run, time-bucketed.
    pub trace: [f32; TRACE_POINTS],
    pub phases: Phases,
    pub memory: Memory,
    pub pipelines_missing: u16,
    /// Where the files are, for the results screen.
    pub folder: Text<160>,
    /// By `SendTarget`.
    pub sent: [SendState; 2],
    /// What the run proposes for its target, when one was picked.
    pub proposal: Option<ProposalView>,
}

impl Default for RunSummary {
    fn default() -> Self {
        Self {
            id: Text::new(),
            health: Health::Poor,
            headline: Text::new(),
            advice: Text::new(),
            playback: Text::new(),
            fps: 0.0,
            fps_shown: None,
            low_1: 0.0,
            low_01: 0.0,
            hitches: 0,
            micro: 0,
            frames: 0,
            seconds: 0.0,
            engine: Text::new(),
            preset: Text::new(),
            pc: Text::new(),
            scenes: [SceneSummary::default(); MAX_SCENES],
            scene_len: 0,
            trace: [0.0; TRACE_POINTS],
            phases: Phases::default(),
            memory: Memory::default(),
            pipelines_missing: 0,
            folder: Text::new(),
            sent: [SendState::NotSent; 2],
            proposal: None,
        }
    }
}

impl RunSummary {
    pub fn scenes(&self) -> &[SceneSummary] {
        &self.scenes[..(self.scene_len as usize).min(MAX_SCENES)]
    }
}

/// Buckets frame times by time into `out`: each bucket holds the slowest
/// frame that ended inside its span of the whole duration, and an empty
/// bucket repeats the one before it. Returns how many buckets were filled
/// (all of them when there is at least one frame).
pub fn bucket_trace(frames: &[f32], out: &mut [f32; TRACE_POINTS]) -> usize {
    out.fill(0.0);
    let total: f32 = frames.iter().sum();
    if frames.is_empty() || total <= 0.0 {
        return 0;
    }
    let mut filled = [false; TRACE_POINTS];
    let mut t = 0.0;
    for &ms in frames {
        t += ms;
        let i = ((t / total) * TRACE_POINTS as f32) as usize;
        let i = i.min(TRACE_POINTS - 1);
        if !filled[i] || ms > out[i] {
            out[i] = ms;
            filled[i] = true;
        }
    }
    let mut last = frames[0];
    for i in 0..TRACE_POINTS {
        if filled[i] {
            last = out[i];
        } else {
            out[i] = last;
        }
    }
    TRACE_POINTS
}

/// The bucket a moment `at` seconds into a span of `seconds` falls in.
pub fn bucket_of(at: f32, seconds: f32) -> u16 {
    if seconds <= 0.0 {
        return 0;
    }
    (((at / seconds) * TRACE_POINTS as f32) as usize).min(TRACE_POINTS - 1) as u16
}

impl From<&crate::run::SceneRun> for SceneSummary {
    fn from(s: &crate::run::SceneRun) -> Self {
        let mut out = SceneSummary {
            name: Text::from_str(&s.name),
            fps: s.stats.fps,
            low_1: s.stats.low_1,
            fps_shown: s.fps_shown,
            p50_ms: s.stats.p50_ms,
            p95_ms: s.stats.p95_ms,
            p99_ms: s.stats.p99_ms,
            worst_ms: s.stats.worst_ms,
            frames: s.stats.frames as u32,
            seconds: s.stats.seconds,
            hitches: s.hitches.len().min(u16::MAX as usize) as u16,
            micro: s.microstutters.len().min(u16::MAX as usize) as u16,
            phases: s.phases,
            memory: s.memory,
            pipelines_missing: s.pipelines_missing.min(u32::from(u16::MAX)) as u16,
            draws: s.draws_avg.round().max(0.0) as u32,
            ..SceneSummary::default()
        };
        bucket_trace(&s.frames, &mut out.trace);
        // Every hitch first, then the worst microstutters, in order of time.
        let mut marks: Vec<Mark> = s
            .hitches
            .iter()
            .map(|h| Mark { at_bucket: bucket_of(h.at, s.stats.seconds), ms: h.ms, kind: MarkKind::Hitch, cause: h.cause, pos: h.pos })
            .collect();
        marks.truncate(MAX_MARKS);
        let mut worst: Vec<&crate::run::Microstutter> = s.microstutters.iter().collect();
        worst.sort_by(|a, b| b.late_ms.total_cmp(&a.late_ms));
        for m in worst.into_iter().take(MAX_MARKS.saturating_sub(marks.len())) {
            marks.push(Mark {
                at_bucket: bucket_of(m.at, s.stats.seconds),
                ms: m.ms,
                kind: MarkKind::Microstutter,
                cause: Cause::Unknown,
                pos: [0.0; 3],
            });
        }
        marks.sort_by_key(|m| m.at_bucket);
        for (slot, mark) in out.marks.iter_mut().zip(&marks) {
            *slot = *mark;
        }
        out.mark_len = marks.len() as u8;
        out
    }
}

impl From<&crate::run::Run> for RunSummary {
    fn from(run: &crate::run::Run) -> Self {
        let mut out = RunSummary {
            id: Text::from_str(&run.id),
            health: run.health,
            headline: Text::from_str(&run.headline),
            advice: Text::from_str(&run.advice),
            playback: Text::from_str(&crate::diagnosis::playback(run)),
            fps: run.overall.fps,
            fps_shown: run.shown_fps(),
            low_1: run.overall.low_1,
            low_01: run.overall.low_01,
            hitches: run.overall.hitches.min(u16::MAX as usize) as u16,
            micro: run.microstutters().min(u16::MAX as usize) as u16,
            frames: run.overall.frames as u32,
            seconds: run.overall.seconds,
            engine: Text::from_str(&run.engine_label()),
            preset: Text::from_str(&run.preset.name),
            pc: Text::format(format_args!("{} / {}", run.hardware.cpu, run.hardware.gpu)),
            phases: run.phases,
            memory: run.memory,
            pipelines_missing: run.pipelines_missing.min(u32::from(u16::MAX)) as u16,
            proposal: run.proposal.as_ref().map(ProposalView::from),
            ..RunSummary::default()
        };
        for (slot, scene) in out.scenes.iter_mut().zip(&run.scenes) {
            *slot = SceneSummary::from(scene);
        }
        out.scene_len = run.scenes.len().min(MAX_SCENES) as u8;
        let all: Vec<f32> = run.scenes.iter().flat_map(|s| s.frames.iter().copied()).collect();
        bucket_trace(&all, &mut out.trace);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_truncates_on_a_character_boundary() {
        let t = Text::<5>::from_str("héllo");
        assert_eq!(t.as_str(), "héll");
        let f = Text::<8>::format(format_args!("{} FPS", 63));
        assert_eq!(f.as_str(), "63 FPS");
    }

    #[test]
    fn a_trace_is_bucketed_by_time_and_keeps_the_slowest_frame() {
        let mut frames = vec![10.0; 1000];
        frames[500] = 100.0;
        let mut out = [0.0; TRACE_POINTS];
        assert_eq!(bucket_trace(&frames, &mut out), TRACE_POINTS);
        // 1000 frames of 10 ms plus one of 100 ms: the hitch lands just past half the time.
        let hitch_at = (5100.0 / 10090.0 * TRACE_POINTS as f32) as usize;
        assert_eq!(out[hitch_at], 100.0);
        assert!(out.iter().filter(|&&v| v == 100.0).count() == 1);
        assert!(out.iter().all(|&v| v == 10.0 || v == 100.0));
        // Fewer frames than buckets: empty buckets repeat the one before.
        let mut sparse = [0.0; TRACE_POINTS];
        bucket_trace(&[20.0, 40.0], &mut sparse);
        assert_eq!((sparse[0], sparse[TRACE_POINTS / 2 - 1], sparse[TRACE_POINTS - 1]), (20.0, 20.0, 40.0));
        assert_eq!(bucket_trace(&[], &mut sparse), 0);
        assert_eq!(bucket_of(7.5, 15.0), (TRACE_POINTS / 2) as u16);
    }

    #[test]
    fn a_run_summary_carries_scenes_marks_and_traces() {
        use crate::run::{Detail, Run, SceneRun};
        let mut details: Vec<Detail> = (0..900)
            .map(|i| Detail {
                at: i as f32 / 60.0,
                ms: if i == 450 { 90.0 } else if i % 100 == 20 { 21.0 } else { 16.7 },
                generated: Some(false),
                pos: [1.0, 2.0, 3.0],
                ..Default::default()
            })
            .collect();
        let scene = SceneRun::new("Autoroute", 0, &mut details, &[]);
        let mut run = Run {
            id: "20261227-101200".into(),
            scenes: vec![scene.clone(), SceneRun::new("Plage", 1, &mut details.clone(), &[])],
            ..Default::default()
        };
        run.engine.name = "7th".into();
        run.engine.version = "1.0.0".into();
        run.preset.name = "Qualité".into();
        run.hardware.cpu = "CPU".into();
        run.hardware.gpu = "GPU".into();
        run.finish();
        let s = RunSummary::from(&run);
        assert_eq!(s.id.as_str(), "20261227-101200");
        assert_eq!(s.scene_len, 2);
        assert_eq!(s.scenes()[0].name.as_str(), "Autoroute");
        assert_eq!(s.scenes()[0].hitches, 1);
        assert!(s.scenes()[0].micro >= 8, "{}", s.scenes()[0].micro);
        assert_eq!(s.hitches, 2);
        assert_eq!(s.frames, 1800);
        assert_eq!(s.engine.as_str(), "7th 1.0.0");
        assert_eq!(s.preset.as_str(), "Qualité");
        assert_eq!(s.pc.as_str(), "CPU / GPU");
        assert!(!s.headline.is_empty() && !s.playback.is_empty());
        let marks = &s.scenes()[0].marks[..s.scenes()[0].mark_len as usize];
        let hitch = marks.iter().find(|m| m.kind == MarkKind::Hitch).expect("the hitch is a mark");
        assert_eq!((hitch.ms, hitch.pos), (90.0, [1.0, 2.0, 3.0]));
        assert_eq!(hitch.at_bucket, bucket_of(450.0 / 60.0, scene.stats.seconds));
        assert!(marks.windows(2).all(|w| w[0].at_bucket <= w[1].at_bucket));
        assert!(marks.len() <= MAX_MARKS && marks.len() > 1);
        assert_eq!(s.trace.iter().filter(|&&v| v == 90.0).count(), 2, "both hitches in the run trace");
        assert_eq!(s.scenes()[0].trace.iter().filter(|&&v| v == 90.0).count(), 1);
        // Without phases nothing is claimed.
        assert_eq!((s.phases.bound, s.pipelines_missing, s.memory.vram_peak), (Bound::Unknown, 0, 0));
        assert_eq!((s.folder.as_str(), s.sent), ("", [SendState::NotSent; 2]));
    }

    #[test]
    fn a_summary_shows_the_proposal_in_the_menu_words() {
        use crate::run::Run;
        use crate::tune::{Change, FG_KEY, MAX_ITERATIONS, Proposal, Scores, Verdict};
        let change = Change {
            key: FG_KEY.into(),
            label_fr: "Génération d'images".into(),
            from: "off".into(),
            to: "2x".into(),
            reason_fr: "double les images affichées".into(),
        };
        let mut run = Run {
            proposal: Some(Proposal {
                target_fps: 60,
                changes: vec![change; MAX_CHANGES + 2],
                scores: Scores { quality: 95, performance: 100, fluidity: 82 },
                verdict: Verdict::ProposedWithFrameGen,
                iteration: 1,
                ..Default::default()
            }),
            ..Default::default()
        };
        let v = RunSummary::from(&run).proposal.unwrap();
        assert_eq!((v.quality, v.performance, v.fluidity, v.target_fps), (95, 100, 82, 60));
        assert_eq!((v.changes().len(), usize::from(v.change_count)), (MAX_CHANGES, MAX_CHANGES + 2));
        assert_eq!((v.changes()[0].from.as_str(), v.changes()[0].to.as_str()), ("Désactivé", "2×"));
        assert!(v.may_continue && !v.reached);
        run.proposal.as_mut().unwrap().iteration = MAX_ITERATIONS;
        assert!(!RunSummary::from(&run).proposal.unwrap().may_continue, "six runs at most");
        assert!(RunSummary::from(&Run::default()).proposal.is_none());
    }

    #[test]
    fn summaries_carry_phases_memory_pipelines_and_draws() {
        use crate::run::{Detail, Run, SceneRun};
        let mut details: Vec<Detail> = (0..300)
            .map(|i| Detail {
                at: i as f32 / 30.0,
                ms: 33.3,
                generated: Some(false),
                cpu_ms: Some(28.6),
                gpu_ms: Some(21.1),
                game_ms: Some(12.1),
                submit_ms: Some(9.3),
                present_wait_ms: Some(4.2),
                pso_ms: Some(if i < 3 { 1.0 } else { 0.0 }),
                draws: Some(9_150),
                vram_used_mib: Some(10_000 + i),
                vram_budget_mib: Some(15_995),
                ram_mib: Some(11_200),
                ..Default::default()
            })
            .collect();
        let mut run = Run { scenes: vec![SceneRun::new("Autoroute", 0, &mut details, &[])], ..Default::default() };
        run.finish();
        let s = RunSummary::from(&run);
        let scene = &s.scenes()[0];
        assert_eq!(scene.phases.bound, Bound::Cpu);
        assert!((scene.phases.game_ms - 12.1).abs() < 1e-4);
        assert_eq!((scene.pipelines_missing, scene.draws), (3, 9_150));
        assert_eq!((scene.memory.vram_start, scene.memory.vram_peak, scene.memory.vram_budget), (10_000, 10_299, 15_995));
        assert_eq!(s.phases.bound, Bound::Cpu);
        assert_eq!((s.pipelines_missing, s.memory.ram_end), (3, 11_200));
        assert_eq!(Bound::Balanced.words(), "CPU et GPU à égalité");
    }
}
