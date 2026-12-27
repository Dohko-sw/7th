//! The French words and lines of a run, for the launcher's cards. The per-scene
//! and per-run figures they read are the [`Extra`] / [`Details`] views over
//! `run.json`.

use crate::run::{Run, SceneRun};
use crate::ui::{Bound, Memory, Phases};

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

#[cfg(test)]
mod tests {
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
    fn bound_words_and_tags() {
        assert_eq!(bound_word(Bound::Gpu), "limité par le GPU");
        assert_eq!(bound_word(Bound::Balanced), "équilibré");
        assert_eq!(bound_word(Bound::Unknown), "");
        assert_eq!(bound_tag(Bound::Unknown), "n/d");
        assert_eq!(bound_tag(Bound::Cpu), "CPU");
    }
}
