//! The French Discord message of a run (`docs/benchmark.md`, section 8):
//! one source of truth for the launcher (its own webhook send) and for the
//! online server (the relay of an upload from the game). The per-scene and
//! per-run figures the message and the launcher's cards read are the
//! [`Extra`] / [`Details`] views over `run.json`.

use crate::run::{Run, SceneRun};
use crate::ui::{Bound, Memory, Phases};

/// Discord's limit on a message's `content`, in characters.
pub const DISCORD_LIMIT: usize = 2000;
/// The name shown when the tester gave none.
pub const ANONYMOUS: &str = "testeur anonyme";
/// The most characters of the tester's name kept in the first line.
const TESTER_MAX: usize = 48;

/// The phase, memory and pipeline figures of a run or of one scene, the
/// same shape for both so the message, the blocks and the comparison read
/// one type. The fields are serde defaults in `run.json`: a file written
/// before the engine recorded them loads with zeros, which the `has_*`
/// methods tell apart from a measurement.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Extra {
    pub phases: Phases,
    pub memory: Memory,
    pub cpu_p99_ms: f32,
    pub gpu_p99_ms: f32,
    pub pipelines_missing: u32,
    pub draws_avg: f32,
}

impl Extra {
    pub fn of_run(run: &Run) -> Self {
        Self {
            phases: run.phases,
            memory: run.memory,
            cpu_p99_ms: run.cpu_p99_ms,
            gpu_p99_ms: run.gpu_p99_ms,
            pipelines_missing: run.pipelines_missing,
            draws_avg: run.draws_avg,
        }
    }

    pub fn of_scene(scene: &SceneRun) -> Self {
        Self {
            phases: scene.phases,
            memory: scene.memory,
            cpu_p99_ms: scene.cpu_p99_ms,
            gpu_p99_ms: scene.gpu_p99_ms,
            pipelines_missing: scene.pipelines_missing,
            draws_avg: scene.draws_avg,
        }
    }

    pub fn has_phases(&self) -> bool {
        self.phases.cpu_ms > 0.0 || self.phases.gpu_ms > 0.0
    }

    pub fn has_memory(&self) -> bool {
        self.memory.vram_peak > 0 || self.memory.ram_peak > 0
    }
}

/// The [`Extra`] of the run and of each scene, in the scenes' order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Details {
    pub run: Extra,
    pub scenes: Vec<Extra>,
}

impl Details {
    pub fn of_run(run: &Run) -> Self {
        Self {
            run: Extra::of_run(run),
            scenes: run.scenes.iter().map(Extra::of_scene).collect(),
        }
    }

    /// The scene's figures, or defaults past the end.
    pub fn scene(&self, index: usize) -> Extra {
        self.scenes.get(index).copied().unwrap_or_default()
    }
}

/// `2026-12-27 10:12 UTC` from the run id `20261227-101200`; the id itself
/// when it has another shape.
pub fn date_label(id: &str) -> String {
    let b = id.as_bytes();
    let digits = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_digit);
    if b.len() >= 15 && b[8] == b'-' && digits(0..8) && digits(9..15) {
        format!(
            "{}-{}-{} {}:{} UTC",
            &id[0..4],
            &id[4..6],
            &id[6..8],
            &id[9..11],
            &id[11..13]
        )
    } else {
        id.to_string()
    }
}

/// `12,3` for 12.34: French decimals.
pub fn fr(v: f32, decimals: usize) -> String {
    format!("{v:.decimals$}").replace('.', ",")
}

pub fn gib(mib: u64) -> String {
    fr(mib as f32 / 1024.0, 0)
}

/// `7,4` Go for 7577 MiB: one decimal, for the phase and memory lines.
pub fn go(mib: u32) -> String {
    fr(mib as f32 / 1024.0, 1)
}

/// The sentence for a [`Bound`]; empty when unknown.
pub fn bound_word(bound: Bound) -> &'static str {
    match bound {
        Bound::Unknown => "",
        Bound::Cpu => "limité par le CPU",
        Bound::Gpu => "limité par le GPU",
        Bound::Balanced => "équilibré",
    }
}

/// The short tag for a table cell.
pub fn bound_tag(bound: Bound) -> &'static str {
    match bound {
        Bound::Unknown => "n/d",
        Bound::Cpu => "CPU",
        Bound::Gpu => "GPU",
        Bound::Balanced => "équilibré",
    }
}

pub fn join(parts: &[String]) -> String {
    parts
        .iter()
        .filter(|p| !p.trim().is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(" · ")
}

pub fn engine_line(run: &Run) -> String {
    let e = &run.engine;
    let name = if e.name.is_empty() {
        "7th"
    } else {
        e.name.as_str()
    };
    let stamp = if e.build_stamp.is_empty() {
        String::new()
    } else {
        format!(" ({})", e.build_stamp)
    };
    let route = if run.route.is_empty() {
        String::new()
    } else {
        format!("route {}", run.route)
    };
    join(&[format!("Moteur : {name} {}{stamp}", e.version), route])
}

pub fn preset_line(run: &Run) -> String {
    let p = &run.preset;
    let label = |what: &str, v: &str| {
        if v.is_empty() {
            String::new()
        } else if what.is_empty() {
            v.to_string()
        } else {
            format!("{what} {v}")
        }
    };
    join(&[
        format!(
            "Réglages : {}",
            if p.name.is_empty() { "?" } else { &p.name }
        ),
        label(
            "",
            &format!("{} {}", p.upscaler, p.quality).trim().to_string(),
        ),
        label("génération d'images", &p.frame_gen),
        label("RR", &p.ray_reconstruction),
        label("RT", &p.rt),
        label("path tracing", &p.path_tracing),
        label("échelle", &p.resolution_scale),
        label("Reflex", &p.reflex),
        label("VSync", &p.vsync),
        label("plafond", &p.cap_fps),
    ])
}

pub fn pc_line(run: &Run) -> String {
    let h = &run.hardware;
    let gpu = if h.driver.is_empty() {
        h.gpu.clone()
    } else {
        format!("{} ({})", h.gpu, h.driver)
    };
    let screen = if h.width > 0 && h.height > 0 {
        match h.refresh_hz {
            Some(hz) if hz > 0.0 => format!("{}x{} à {} Hz", h.width, h.height, fr(hz, 0)),
            _ => format!("{}x{}", h.width, h.height),
        }
    } else {
        String::new()
    };
    join(&[
        format!("PC : {}", h.cpu),
        gpu,
        if h.vram_mib > 0 {
            format!("{} Gio VRAM", gib(h.vram_mib))
        } else {
            String::new()
        },
        if h.ram_mib > 0 {
            format!("{} Gio RAM", gib(h.ram_mib))
        } else {
            String::new()
        },
        screen,
        h.windows.clone(),
    ])
}

pub fn facts_line(run: &Run) -> String {
    let s = &run.overall;
    let micro: usize = run.scenes.iter().map(|z| z.microstutters.len()).sum();
    format!(
        "{} FPS · 1 % low {} · 0,1 % low {} · p99 {} ms · {} accrocs · {} micro-saccades",
        fr(s.fps, 0),
        fr(s.low_1, 0),
        fr(s.low_01, 0),
        fr(s.p99_ms, 1),
        s.hitches,
        micro
    )
}

fn scene_line(scene: &SceneRun) -> String {
    let name: String = scene.name.chars().take(18).collect();
    let shown = scene
        .fps_shown
        .map(|f| format!("  ({} affichées)", fr(f, 0)))
        .unwrap_or_default();
    format!(
        "{name:<18} {:>4} FPS  1 % low {:>4}  p99 {:>5} ms  {} accrocs{shown}",
        fr(scene.stats.fps, 0),
        fr(scene.stats.low_1, 0),
        fr(scene.stats.p99_ms, 1),
        scene.hitches.len()
    )
}

/// Under a scene's line: `CPU 12,3 ms · GPU 9,8 ms · VRAM 7,4 Go · limité par le CPU`.
fn scene_detail_line(x: &Extra) -> String {
    let p = &x.phases;
    let mut parts = vec![
        format!("CPU {} ms", fr(p.cpu_ms, 1)),
        format!("GPU {} ms", fr(p.gpu_ms, 1)),
    ];
    if x.memory.vram_peak > 0 {
        parts.push(format!("VRAM {} Go", go(x.memory.vram_peak)));
    }
    if x.pipelines_missing > 0 {
        parts.push(format!("{} pipelines manquants", x.pipelines_missing));
    }
    parts.push(bound_word(p.bound).to_string());
    format!("{:<18} {}", "", join(&parts))
}

/// `Phases : CPU 12,3 ms (jeu 6,1 · soumission 3,0 · attente present 3,2) ·
/// GPU 9,8 ms · pipelines 0,4 ms · streaming 0,2 ms · p99 CPU 18,2 ms / GPU
/// 14,0 ms · limité par le CPU`; empty when nothing was measured.
pub fn phases_line(x: &Extra) -> String {
    if !x.has_phases() {
        return String::new();
    }
    let p = &x.phases;
    let mut parts = vec![
        format!(
            "Phases : CPU {} ms (jeu {} · soumission {} · attente present {})",
            fr(p.cpu_ms, 1),
            fr(p.game_ms, 1),
            fr(p.submit_ms, 1),
            fr(p.present_wait_ms, 1)
        ),
        format!("GPU {} ms", fr(p.gpu_ms, 1)),
    ];
    if p.pso_ms > 0.0 {
        parts.push(format!("pipelines {} ms", fr(p.pso_ms, 1)));
    }
    if p.stream_ms > 0.0 {
        parts.push(format!("streaming {} ms", fr(p.stream_ms, 1)));
    }
    if x.cpu_p99_ms > 0.0 || x.gpu_p99_ms > 0.0 {
        parts.push(format!(
            "p99 CPU {} ms / GPU {} ms",
            fr(x.cpu_p99_ms, 1),
            fr(x.gpu_p99_ms, 1)
        ));
    }
    if x.pipelines_missing > 0 {
        parts.push(format!("{} pipelines manquants", x.pipelines_missing));
    }
    if x.draws_avg > 0.0 {
        parts.push(format!("{} draws par image", fr(x.draws_avg, 0)));
    }
    parts.push(bound_word(p.bound).to_string());
    join(&parts)
}

/// `Mémoire : VRAM 6,1 -> 7,4 Go, pic 7,9 sur 14,0 de budget · RAM 8,2 ->
/// 9,1 Go, pic 9,3`; empty when nothing was measured.
pub fn memory_line(x: &Extra) -> String {
    if !x.has_memory() {
        return String::new();
    }
    let m = &x.memory;
    let mut parts = Vec::new();
    if m.vram_peak > 0 {
        let mut s = format!(
            "VRAM {} -> {} Go, pic {}",
            go(m.vram_start),
            go(m.vram_end),
            go(m.vram_peak)
        );
        if m.vram_budget > 0 {
            s.push_str(&format!(" sur {} de budget", go(m.vram_budget)));
        }
        parts.push(s);
    }
    if m.ram_peak > 0 {
        parts.push(format!(
            "RAM {} -> {} Go, pic {}",
            go(m.ram_start),
            go(m.ram_end),
            go(m.ram_peak)
        ));
    }
    format!("Mémoire : {}", join(&parts))
}

/// One line of text: no line breaks, trimmed, at most `max` characters.
fn one_line(s: &str, max: usize) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(max)
        .collect()
}

/// `Benchmark 7th de <tester> · <build>`: the tester's display name (or
/// [`ANONYMOUS`]) and the build stamp (`build`, else the run's own, else
/// nothing).
pub fn first_line(run: &Run, tester: &str, build: &str) -> String {
    let tester = one_line(tester, TESTER_MAX);
    let tester = if tester.is_empty() {
        ANONYMOUS
    } else {
        tester.as_str()
    };
    let build = one_line(build, 64);
    let build = if build.is_empty() {
        one_line(&run.engine.build_stamp, 64)
    } else {
        build
    };
    if build.is_empty() {
        format!("Benchmark 7th de {tester}")
    } else {
        format!("Benchmark 7th de {tester} · {build}")
    }
}

/// The Discord message: the first line naming the tester and the build, a
/// bold headline, the advice, a code block with the facts, one line per
/// scene and under it the scene's phase line when the engine measured one,
/// then the engine, settings and PC lines, the `Phases` and `Mémoire`
/// paragraph and the notes. To stay under [`DISCORD_LIMIT`] characters the
/// scene phase lines go first (from the end), then scenes, then the notes,
/// then the paragraph. When the run carries no headline, the first
/// non-empty line of `rapport.txt` stands in.
pub fn discord(run: &Run, rapport: Option<&str>, tester: &str, build: &str) -> String {
    let details = Details::of_run(run);
    let first = first_line(run, tester, build);
    let headline = if !run.headline.trim().is_empty() {
        run.headline.trim().to_string()
    } else if let Some(line) = rapport.and_then(|r| r.lines().find(|l| !l.trim().is_empty())) {
        line.trim().to_string()
    } else {
        format!("Benchmark 7th du {}", date_label(&run.id))
    };
    let s = &run.overall;
    let second = format!(
        "{} images en {} s · pire image {} ms · {}",
        s.frames,
        fr(s.seconds, 0),
        fr(s.worst_ms, 0),
        date_label(&run.id)
    );
    let tail_lines = [engine_line(run), preset_line(run), pc_line(run)];
    let paragraph: Vec<String> = [phases_line(&details.run), memory_line(&details.run)]
        .into_iter()
        .filter(|l| !l.is_empty())
        .collect();
    let build_text =
        |scenes: usize, detail_lines: usize, notes: bool, paragraph_on: bool| -> String {
            let mut out = format!("{first}\n**{headline}**\n");
            if !run.advice.trim().is_empty() {
                out.push_str(run.advice.trim());
                out.push('\n');
            }
            out.push_str("```\n");
            out.push_str(&facts_line(run));
            out.push('\n');
            out.push_str(&second);
            out.push('\n');
            for (i, scene) in run.scenes.iter().take(scenes).enumerate() {
                out.push_str(&scene_line(scene));
                out.push('\n');
                let x = details.scene(i);
                if i < detail_lines && x.has_phases() {
                    out.push_str(&scene_detail_line(&x));
                    out.push('\n');
                }
            }
            if scenes < run.scenes.len() {
                out.push_str(&format!("… {} scènes de plus\n", run.scenes.len() - scenes));
            }
            out.push_str("```\n");
            for line in &tail_lines {
                out.push_str(line);
                out.push('\n');
            }
            if paragraph_on {
                for line in &paragraph {
                    out.push_str(line);
                    out.push('\n');
                }
            }
            if notes {
                for note in &run.notes {
                    out.push_str("- ");
                    out.push_str(note.trim());
                    out.push('\n');
                }
            }
            out.trim_end().to_string()
        };
    let mut scenes = run.scenes.len();
    let mut detail_lines = scenes;
    let mut notes = !run.notes.is_empty();
    let mut paragraph_on = !paragraph.is_empty();
    loop {
        let text = build_text(scenes, detail_lines, notes, paragraph_on);
        if text.chars().count() <= DISCORD_LIMIT {
            return text;
        }
        if detail_lines > 0 {
            detail_lines -= 1;
        } else if scenes > 0 {
            scenes -= 1;
        } else if notes {
            notes = false;
        } else if paragraph_on {
            paragraph_on = false;
        } else {
            // The lines themselves are too long: cut the tail, keep the code block closed.
            let mut cut: String = text.chars().take(DISCORD_LIMIT - 8).collect();
            if cut.matches("```").count() % 2 == 1 {
                cut.push_str("\n```");
            }
            return cut;
        }
    }
}

/// The files a message carries, in order.
pub const ATTACHED: [&str; 3] = ["run.json", "frames.csv", "rapport.txt"];
/// A file above this size is left out: Discord refuses the whole message.
const ATTACH_LIMIT: u64 = 8 << 20;

/// The multipart body that posts the run saved in `folder`: the message and
/// its files. `None` when `run.json` or `rapport.txt` cannot be read. No
/// mention in the texts may ping anyone.
pub fn multipart(folder: &std::path::Path, tester: &str, build: &str, boundary: &str) -> Option<Vec<u8>> {
    let run: Run = serde_json::from_slice(&std::fs::read(folder.join("run.json")).ok()?).ok()?;
    let rapport = std::fs::read_to_string(folder.join("rapport.txt")).ok()?;
    let content = discord(&run, Some(&rapport), tester, build);
    let payload = serde_json::json!({ "content": content, "allowed_mentions": { "parse": [] } }).to_string();
    let mut out = Vec::new();
    let mut part = |disposition: &str, content_type: &str, body: &[u8]| {
        out.extend_from_slice(
            format!("--{boundary}\r\nContent-Disposition: form-data; {disposition}\r\nContent-Type: {content_type}\r\n\r\n").as_bytes(),
        );
        out.extend_from_slice(body);
        out.extend_from_slice(b"\r\n");
    };
    part("name=\"payload_json\"", "application/json", payload.as_bytes());
    for (i, name) in ATTACHED.iter().enumerate() {
        let path = folder.join(name);
        if std::fs::metadata(&path).map_or(true, |m| m.len() > ATTACH_LIMIT) {
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else { continue };
        let kind = match *name {
            "run.json" => "application/json",
            "frames.csv" => "text/csv",
            _ => "text/plain; charset=utf-8",
        };
        part(&format!("name=\"files[{i}]\"; filename=\"{name}\""), kind, &bytes);
    }
    out.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    Some(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_multipart_body_carries_the_message_the_files_and_no_ping() {
        let dir = std::env::temp_dir().join(format!("larp-bench-multipart-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(super::multipart(&dir, "Ana", "b", "x").is_none(), "nothing to send");
        std::fs::write(dir.join("run.json"), serde_json::to_vec(&super::Run::default()).unwrap()).unwrap();
        std::fs::write(dir.join("rapport.txt"), "Fluide").unwrap();
        let body = String::from_utf8(super::multipart(&dir, "@everyone", "b", "lim").unwrap()).unwrap();
        assert!(body.starts_with("--lim\r\nContent-Disposition: form-data; name=\"payload_json\"\r\n"), "{body}");
        assert!(body.contains("\"allowed_mentions\":{\"parse\":[]}"), "{body}");
        assert!(body.contains("name=\"files[0]\"; filename=\"run.json\"") && body.contains("filename=\"rapport.txt\""));
        assert!(!body.contains("frames.csv\""), "a missing file is left out");
        assert!(body.ends_with("\r\nFluide\r\n--lim--\r\n"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    use super::*;
    use crate::run::{Engine, Hardware, Hitch, Microstutter, Preset, Stats};
    use crate::ui::{Cause, Health};

    /// A run with phase and memory figures, as the engine will write them.
    fn extra() -> Extra {
        Extra {
            phases: Phases {
                cpu_ms: 12.3,
                game_ms: 6.1,
                submit_ms: 3.0,
                present_wait_ms: 3.2,
                gpu_ms: 9.8,
                pso_ms: 0.4,
                stream_ms: 0.2,
                bound: Bound::Cpu,
            },
            memory: Memory {
                vram_start: 6246,
                vram_end: 7578,
                vram_peak: 8090,
                vram_budget: 14336,
                ram_start: 8397,
                ram_end: 9318,
                ram_peak: 9523,
            },
            cpu_p99_ms: 18.2,
            gpu_p99_ms: 14.0,
            pipelines_missing: 3,
            draws_avg: 1840.0,
        }
    }

    /// The run with `x` written into it and into every scene.
    fn with_details(mut run: Run, x: &Extra) -> Run {
        run.phases = x.phases;
        run.memory = x.memory;
        run.cpu_p99_ms = x.cpu_p99_ms;
        run.gpu_p99_ms = x.gpu_p99_ms;
        run.pipelines_missing = x.pipelines_missing;
        run.draws_avg = x.draws_avg;
        for s in &mut run.scenes {
            s.phases = x.phases;
            s.memory = x.memory;
            s.cpu_p99_ms = x.cpu_p99_ms;
            s.gpu_p99_ms = x.gpu_p99_ms;
            s.pipelines_missing = x.pipelines_missing;
            s.draws_avg = x.draws_avg;
        }
        run
    }

    pub(crate) fn sample() -> Run {
        let stats = Stats {
            frames: 7200,
            seconds: 120.0,
            fps: 60.4,
            low_1: 41.2,
            low_01: 28.9,
            p50_ms: 16.2,
            p95_ms: 22.1,
            p99_ms: 31.7,
            worst_ms: 112.0,
            hitches: 2,
        };
        let scene = |name: &str, index: u32| SceneRun {
            name: name.into(),
            zone_index: index,
            stats: stats.clone(),
            fps_shown: if index == 0 { Some(118.0) } else { None },
            presents: 14400,
            frames: vec![16.0, 17.0, 50.0, 16.0],
            hitches: vec![Hitch {
                at: 1.0,
                ms: 50.0,
                pos: [0.0; 3],
                cause: Cause::Shaders,
            }],
            microstutters: vec![Microstutter {
                at: 0.5,
                ms: 24.0,
                late_ms: 8.0,
            }],
            camera_held: 0,
            ..Default::default()
        };
        Run {
            schema: 1,
            env: Default::default(),
            id: "20261227-101200".into(),
            engine: Engine {
                name: "7th".into(),
                version: "0.9.0".into(),
                build_stamp: "1b".into(),
            },
            hardware: Hardware {
                cpu: "AMD Ryzen 7 9800X3D".into(),
                gpu: "NVIDIA GeForce RTX 5080".into(),
                driver: "595.84".into(),
                vram_mib: 16384,
                ram_mib: 32768,
                width: 2560,
                height: 1440,
                refresh_hz: Some(240.0),
                windows: "Windows 11 26300".into(),
            },
            preset: Preset {
                name: "Ultra".into(),
                upscaler: "DLSS".into(),
                quality: "Qualité".into(),
                frame_gen: "x2".into(),
                ray_reconstruction: "activée".into(),
                rt: "ultra".into(),
                path_tracing: "désactivé".into(),
                resolution_scale: "100 %".into(),
                reflex: "boost".into(),
                vsync: "désactivée".into(),
                cap_fps: "aucun".into(),
            },
            route: "leonida-7th".into(),
            route_hash: "abc".into(),
            overall: stats.clone(),
            scenes: vec![scene("Plage de nuit", 0), scene("Autoroute", 1)],
            notes: vec!["Le score ne compte que les images réelles".into()],
            health: Health::Fair,
            headline: "Fluide avec quelques accrocs".into(),
            advice: "Relancez après le préchauffage des shaders.".into(),
            ..Default::default()
        }
    }

    #[test]
    fn the_message_is_discord_markdown_under_the_limit() {
        let run = sample();
        let text = discord(&run, None, "Ana", "lot4-5973760");
        assert!(
            text.starts_with(
                "Benchmark 7th de Ana · lot4-5973760\n**Fluide avec quelques accrocs**\n"
            ),
            "{text}"
        );
        assert!(
            text.contains("Relancez après le préchauffage des shaders.\n```\n"),
            "{text}"
        );
        assert!(
            text.contains(
                "60 FPS · 1 % low 41 · 0,1 % low 29 · p99 31,7 ms · 2 accrocs · 2 micro-saccades"
            ),
            "{text}"
        );
        assert!(
            text.contains("7200 images en 120 s · pire image 112 ms · 2026-12-27 10:12 UTC"),
            "{text}"
        );
        assert!(
            text.contains("Plage de nuit        60 FPS  1 % low   41  p99  31,7 ms  1 accrocs  (118 affichées)"),
            "{text}"
        );
        assert!(text.contains("Autoroute"), "{text}");
        assert!(
            text.contains("```\nMoteur : 7th 0.9.0 (1b) · route leonida-7th\n"),
            "{text}"
        );
        assert!(text.contains("Réglages : Ultra · DLSS Qualité · génération d'images x2 · RR activée · RT ultra · path tracing désactivé · échelle 100 % · Reflex boost · VSync désactivée · plafond aucun"), "{text}");
        assert!(text.contains("PC : AMD Ryzen 7 9800X3D · NVIDIA GeForce RTX 5080 (595.84) · 16 Gio VRAM · 32 Gio RAM · 2560x1440 à 240 Hz · Windows 11 26300"), "{text}");
        assert!(
            text.ends_with("- Le score ne compte que les images réelles"),
            "{text}"
        );
        assert_eq!(text.matches("```").count(), 2);
        assert!(text.chars().count() <= DISCORD_LIMIT);
        // No phase figures in the sample: no phase lines.
        assert!(!text.contains("Phases :") && !text.contains("limité par"));
    }

    #[test]
    fn the_first_line_names_the_tester_and_the_build() {
        let run = sample();
        assert_eq!(
            first_line(&run, "", ""),
            "Benchmark 7th de testeur anonyme · 1b"
        );
        assert_eq!(
            first_line(&run, "  Ana\nB  ", "lot 4"),
            "Benchmark 7th de Ana B · lot 4"
        );
        let mut bare = run.clone();
        bare.engine.build_stamp.clear();
        assert_eq!(first_line(&bare, "Ana", ""), "Benchmark 7th de Ana");
        let long = "x".repeat(100);
        assert_eq!(
            first_line(&bare, &long, "").chars().count(),
            "Benchmark 7th de ".len() + TESTER_MAX
        );
        assert!(
            discord(&run, None, "", "").starts_with("Benchmark 7th de testeur anonyme · 1b\n**")
        );
    }

    #[test]
    fn a_long_run_drops_scenes_then_notes_to_fit() {
        let mut run = sample();
        let scene = run.scenes[1].clone();
        for i in 0..60 {
            let mut s = scene.clone();
            s.name = format!("Scène numéro {i} avec un nom long");
            run.scenes.push(s);
        }
        let text = discord(&run, None, "", "");
        assert!(
            text.chars().count() <= DISCORD_LIMIT,
            "{}",
            text.chars().count()
        );
        assert!(text.contains("scènes de plus"), "{text}");
        assert_eq!(text.matches("```").count(), 2);
        run.notes = (0..200)
            .map(|i| format!("Note {i} assez longue pour peser dans le message"))
            .collect();
        run.scenes.truncate(1);
        let text = discord(&run, None, "", "");
        assert!(text.chars().count() <= DISCORD_LIMIT);
        assert!(!text.contains("Note 199"), "{text}");
    }

    #[test]
    fn without_a_headline_the_report_s_first_line_stands_in() {
        let mut run = sample();
        run.headline.clear();
        let text = discord(
            &run,
            Some("\n  Saccadé : accrocs toutes les 10 s\nreste\n"),
            "",
            "",
        );
        assert!(
            text.contains("\n**Saccadé : accrocs toutes les 10 s**"),
            "{text}"
        );
        let text = discord(&run, None, "", "");
        assert!(
            text.contains("\n**Benchmark 7th du 2026-12-27 10:12 UTC**"),
            "{text}"
        );
    }

    #[test]
    fn dates_come_from_the_id() {
        assert_eq!(date_label("20261227-101200"), "2026-12-27 10:12 UTC");
        assert_eq!(date_label("garbage"), "garbage");
        assert_eq!(date_label("2026122x-101200"), "2026122x-101200");
    }

    #[test]
    fn details_come_from_the_run_and_old_files_still_load() {
        let x = extra();
        let run = with_details(sample(), &x);
        let d = Details::of_run(&run);
        assert_eq!(d.run, x);
        assert_eq!(d.scenes.len(), 2);
        assert_eq!(d.scene(1), x);
        assert_eq!(d.scene(7), Extra::default());
        assert!(d.run.has_phases() && d.run.has_memory());
        let plain = Details::of_run(&sample());
        assert_eq!(plain.run, Extra::default());
        assert_eq!(plain.scenes, vec![Extra::default(); 2]);
        // A run.json from before the phase and memory fields: the keys are
        // not there at all, at the run level nor in the scenes.
        let mut v = serde_json::to_value(&run).unwrap();
        let strip = |o: &mut serde_json::Value| {
            let map = o.as_object_mut().unwrap();
            for key in [
                "phases",
                "memory",
                "cpu_p99_ms",
                "gpu_p99_ms",
                "pipelines_missing",
                "draws_avg",
                "cpu_ms",
                "gpu_ms",
            ] {
                map.remove(key);
            }
        };
        strip(&mut v);
        for s in v["scenes"].as_array_mut().unwrap() {
            strip(s);
        }
        let old = serde_json::to_vec(&v).unwrap();
        assert!(!String::from_utf8_lossy(&old).contains("phases"));
        let back: Run = serde_json::from_slice(&old).unwrap();
        assert_eq!(back, sample());
        let d = Details::of_run(&back);
        assert_eq!(d, plain);
        assert!(!d.run.has_phases() && !d.run.has_memory());
    }

    #[test]
    fn the_message_carries_the_phases_and_drops_their_lines_first() {
        let run = with_details(sample(), &extra());
        let text = discord(&run, None, "", "");
        assert!(
            text.contains(
                "Plage de nuit        60 FPS  1 % low   41  p99  31,7 ms  1 accrocs  (118 affichées)\n                   CPU 12,3 ms · GPU 9,8 ms · VRAM 7,9 Go · 3 pipelines manquants · limité par le CPU\n"
            ),
            "{text}"
        );
        assert!(
            text.contains(
                "\nPhases : CPU 12,3 ms (jeu 6,1 · soumission 3,0 · attente present 3,2) · GPU 9,8 ms · pipelines 0,4 ms · streaming 0,2 ms · p99 CPU 18,2 ms / GPU 14,0 ms · 3 pipelines manquants · 1840 draws par image · limité par le CPU\n"
            ),
            "{text}"
        );
        assert!(
            text.contains(
                "\nMémoire : VRAM 6,1 -> 7,4 Go, pic 7,9 sur 14,0 de budget · RAM 8,2 -> 9,1 Go, pic 9,3\n- Le score"
            ),
            "{text}"
        );
        assert!(text.chars().count() <= DISCORD_LIMIT);
        // Ten scenes with their phase lines do not fit: the phase lines go
        // first, from the end, and every scene line stays.
        let mut run = run;
        let scene = run.scenes[1].clone();
        for i in 0..8 {
            let mut s = scene.clone();
            s.name = format!("Scène numéro {i}");
            run.scenes.push(s);
        }
        assert_eq!(Details::of_run(&run).scenes.len(), 10);
        let text = discord(&run, None, "", "");
        assert!(
            text.chars().count() <= DISCORD_LIMIT,
            "{}",
            text.chars().count()
        );
        assert!(text.contains("Scène numéro 7"), "{text}");
        assert!(!text.contains("scènes de plus"), "{text}");
        let detail_lines = text.matches("                   CPU ").count();
        assert!(
            detail_lines > 0 && detail_lines < 10,
            "{detail_lines}: {text}"
        );
        assert!(text.contains("\nPhases : "), "{text}");
        assert_eq!(text.matches("```").count(), 2);
    }

    #[test]
    fn bound_words_and_tags() {
        assert_eq!(bound_word(Bound::Gpu), "limité par le GPU");
        assert_eq!(bound_word(Bound::Balanced), "équilibré");
        assert_eq!(bound_word(Bound::Unknown), "");
        assert_eq!(bound_tag(Bound::Unknown), "n/d");
        assert_eq!(bound_tag(Bound::Cpu), "CPU");
    }
}
