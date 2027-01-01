//! Says what the figures mean, in words a player can use. French.
//!
//! Ported from the VItals mod (`vitals-core/src/diagnosis.rs`, MIT, see
//! `LICENSE-VITALS`): the rules are VItals', the texts are translated. The
//! engine has no memory-copy or present-call times per frame, so `Copies`
//! and `Display` stay in the schema but are never diagnosed here.
//!
//! On top of VItals' hitch rules, `phase_advice` reads the run's phases
//! (`docs/benchmark.md`, section 5.1): a CPU-bound run is told so, with its
//! game and submit times, and is not advised a lower resolution.

use crate::run::{Detail, Run, SceneRun, fr};
pub use crate::ui::{Bound, Cause, Health};

impl Cause {
    /// A wrong cause is worse than none, so one part has to fill most of the frame. The card is
    /// busy for most of a frame the processor was slow to send, too: the longer of the two is it.
    pub fn of(d: &Detail) -> Self {
        let most = |part: Option<f32>| part.is_some_and(|p| p > d.ms * 0.6);
        if d.shader_misses.is_some_and(|n| n > 0) || most(d.pso_blocked_ms) {
            Self::Shaders
        } else if most(d.gpu_ms) && d.gpu_ms >= d.cpu_ms {
            Self::Gpu
        } else if most(d.cpu_ms) {
            Self::Cpu
        } else {
            Self::Unknown
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Self::Unknown => "Inconnue",
            Self::Shaders => "Shaders en cours de chargement",
            Self::Copies => "Copies mémoire",
            Self::Gpu => "Carte graphique occupée",
            Self::Cpu => "Processeur occupé",
            Self::Display => "Attente d'affichage",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Diagnosis {
    pub health: Health,
    pub headline: String,
    pub advice: String,
}

/// Goes by time lost, because one long freeze feels worse than several small hitches.
fn bumpiest(scenes: &[SceneRun]) -> Option<&SceneRun> {
    let lost = |s: &SceneRun| s.hitches.iter().map(|h| h.ms - s.stats.p50_ms).sum::<f32>();
    scenes
        .iter()
        .filter(|s| s.stats.frames > 0)
        .max_by(|a, b| lost(a).total_cmp(&lost(b)))
}

fn main_cause(run: &Run) -> Cause {
    let known = [
        Cause::Shaders,
        Cause::Copies,
        Cause::Gpu,
        Cause::Cpu,
        Cause::Display,
    ];
    let count = |c: Cause| {
        run.scenes
            .iter()
            .flat_map(|s| &s.hitches)
            .filter(|h| h.cause == c)
            .count()
    };
    let top = known
        .into_iter()
        .max_by_key(|&c| count(c))
        .unwrap_or_default();
    if count(top) * 2 > run.overall.hitches {
        top
    } else {
        Cause::Unknown
    }
}

/// What the run's phases say to change, French. `None` without measured
/// phases, or when nothing stands out (the GPU side is covered by the
/// hitch advice already).
pub fn phase_advice(run: &Run) -> Option<String> {
    let p = &run.phases;
    let frames = run.overall.frames;
    if frames == 0 || (p.cpu_ms <= 0.0 && p.gpu_ms <= 0.0) {
        return None;
    }
    // Many frames waited on a pipeline: the cache was not complete, the
    // score says little about the build.
    if run.pipelines_missing as f32 > frames as f32 * 0.02 {
        return Some(format!(
            "{} images sur {frames} ont attendu un pipeline : le cache de shaders n'était pas complet. Laissez le préchauffage finir, puis relancez pour un score propre.",
            run.pipelines_missing
        ));
    }
    // The CPU side spent most of its time inside Present: pacing holds the
    // frame rate, not the machine.
    if p.present_wait_ms > p.game_ms && p.present_wait_ms > p.submit_ms && p.present_wait_ms > p.cpu_ms * 0.4 {
        return Some(format!(
            "Le processeur attend surtout l'affichage ({} ms par image) : la V-Sync, la limite d'images ou la génération d'images tiennent le rythme, pas la puissance de la machine.",
            fr(p.present_wait_ms, 1)
        ));
    }
    if let Some(cap) = run.held_by_cap() {
        return Some(format!(
            "La limite de {cap} FPS tient le rythme, pas la puissance de la machine. Passez la fréquence d'images sur illimité pour mesurer ce que le PC peut faire."
        ));
    }
    match p.bound {
        Bound::Cpu => Some(format!(
            "Le processeur limite : {} ms par image contre {} ms pour la carte graphique (jeu et scripts {} ms, envoi des commandes {} ms). Une résolution plus basse ne changera rien.",
            fr(p.cpu_ms, 1),
            fr(p.gpu_ms, 1),
            fr(p.game_ms, 1),
            fr(p.submit_ms, 1)
        )),
        Bound::Gpu => Some(format!(
            "La carte graphique limite : {} ms par image contre {} ms pour le processeur. Essayez une résolution plus basse ou plus d'upscaling.",
            fr(p.gpu_ms, 1),
            fr(p.cpu_ms, 1)
        )),
        Bound::Balanced => Some(format!(
            "Processeur et carte graphique sont à égalité ({} et {} ms par image) : l'un comme l'autre peut gagner.",
            fr(p.cpu_ms, 1),
            fr(p.gpu_ms, 1)
        )),
        Bound::Unknown => None,
    }
}

/// Whether the phases say the CPU side, not the picture, holds the frame rate.
fn cpu_holds(run: &Run) -> bool {
    let p = &run.phases;
    if run.held_by_cap().is_some() {
        return false;
    }
    p.bound == Bound::Cpu || (p.cpu_ms > 0.0 && p.present_wait_ms > p.game_ms && p.present_wait_ms > p.submit_ms && p.present_wait_ms > p.cpu_ms * 0.4)
}

pub fn diagnose(run: &Run) -> Diagnosis {
    let all = &run.overall;
    let say = |health, headline: String, advice: String| Diagnosis {
        health,
        headline,
        advice,
    };
    let (Some(bumpy), Some(slowest)) = (
        bumpiest(&run.scenes),
        run.scenes
            .iter()
            .filter(|s| s.stats.frames > 0)
            .min_by(|a, b| a.stats.fps.total_cmp(&b.stats.fps)),
    ) else {
        return say(
            Health::Poor,
            "Aucune image enregistrée.".into(),
            "Relancez le benchmark en gardant la fenêtre du jeu active.".into(),
        );
    };
    let per_minute = all.hitches as f32 * 60.0 / all.seconds.max(1.0);
    let because = match main_cause(run) {
        Cause::Shaders => {
            "La plupart des accrocs viennent de shaders encore en cours de chargement. Relancez : le prochain passage devrait être plus fluide."
        }
        Cause::Copies => {
            "La plupart des accrocs viennent de copies mémoire entre le jeu et la carte graphique."
        }
        Cause::Gpu => {
            "La plupart des accrocs viennent de la carte graphique. Essayez une résolution plus basse ou plus d'upscaling."
        }
        Cause::Cpu => {
            "La plupart des accrocs viennent du processeur. Fermez les autres programmes et réessayez."
        }
        Cause::Display => {
            "La plupart des accrocs sont survenus en attendant d'afficher une image. Vérifiez la V-Sync, la limite d'images et la génération d'images."
        }
        Cause::Unknown => {
            "La cause n'a pas pu être trouvée. Ouvrez le détail pour voir où les accrocs sont survenus."
        }
    };
    if per_minute >= 6.0 {
        return say(
            Health::Poor,
            format!("Irrégulier. Le jeu saccade surtout dans {}.", bumpy.name),
            because.into(),
        );
    }
    if all.fps < 29.0 {
        let change = phase_advice(run)
            .unwrap_or_else(|| String::from("Essayez une résolution plus basse ou plus d'upscaling."));
        return say(
            Health::Poor,
            format!(
                "Souffle court. Le jeu tourne à {:.0} FPS en moyenne.",
                all.fps
            ),
            format!(
                "{} est la scène la plus lente, à {:.0} FPS. {change}",
                slowest.name, slowest.stats.fps
            ),
        );
    }
    if all.hitches > 0 {
        let (health, headline) = if per_minute < 2.0 {
            (Health::Good, "Fluide, mais quelques accrocs dans")
        } else {
            (Health::Fair, "Correct. Des accrocs dans")
        };
        // Hitches of no clear cause: the phases may still say what holds the run.
        let advice = match (main_cause(run), phase_advice(run)) {
            (Cause::Unknown, Some(phase)) => phase,
            _ => because.into(),
        };
        return say(
            health,
            format!("{headline} {}.", bumpy.name),
            advice,
        );
    }
    if let Some(cap) = all.cap() {
        return say(
            Health::Good,
            format!("Stable, tenu à {cap} FPS."),
            "Le jeu, la V-Sync ou une limite d'images le tient là.".into(),
        );
    }
    if all.low_1 < all.fps * 0.6 {
        return say(
            Health::Fair,
            format!("Correct. Le rythme est inégal dans {}.", slowest.name),
            "Aucun accroc, mais les images les plus lentes prennent bien plus de temps que les autres.".into(),
        );
    }
    let phase = phase_advice(run).map(|p| format!(" {p}")).unwrap_or_default();
    say(
        Health::Good,
        "Fluide. Un rythme solide et régulier.".into(),
        format!(
            "{} est la scène la plus lente, à {:.0} FPS.{phase}",
            slowest.name, slowest.stats.fps
        ),
    )
}

/// Whether the game could keep up with this cap. Judging frames one by one would be too strict:
/// at a cap, the time that a quick frame leaves over makes up for the slow one after it.
fn can_hold(run: &Run, cap: u32) -> bool {
    const MOST_LATE: f32 = 0.1;
    let slot = 1000.0 / cap as f32;
    let mut late_frames = 0;
    for scene in &run.scenes {
        let mut behind = 0.0_f32;
        for ms in &scene.frames {
            // A limiter doesn't rush to win back a long freeze.
            behind = (behind + ms - slot).clamp(0.0, slot);
            late_frames += usize::from(behind > slot * 0.5);
        }
    }
    late_frames as f32 <= run.overall.frames as f32 * MOST_LATE
}

/// What to change next. `None` when nothing was measured.
pub fn suggestion(run: &Run) -> Option<String> {
    const USUAL_CAPS: [u32; 9] = [30, 40, 60, 72, 90, 120, 144, 165, 240];
    let all = &run.overall;
    if all.frames == 0 {
        return None;
    }
    if all.cap().is_some() {
        return Some(
            "Pour voir jusqu'où votre PC peut aller, relevez la limite d'images dans le menu F10 et relancez le benchmark.".into(),
        );
    }
    Some(match USUAL_CAPS.into_iter().rev().find(|&cap| can_hold(run, cap)) {
        Some(cap) => format!("Limite d'images conseillée : {cap} FPS. Votre PC la tient, et le rythme gagne en régularité."),
        None if cpu_holds(run) => {
            "Conseil : c'est le processeur qui tient le rythme, une résolution plus basse n'y changera rien. Fermez les autres programmes, puis relancez.".into()
        }
        None => "Conseil : une résolution plus basse ou plus d'upscaling, pour que le jeu reste au-dessus de 30 FPS.".into(),
    })
}

/// Describes the microstutter. Screen times are not measured by the engine,
/// so only frames handed over late are counted.
pub fn playback(run: &Run) -> String {
    let mut late: Vec<f32> = run
        .scenes
        .iter()
        .flat_map(|s| &s.microstutters)
        .map(|m| m.late_ms)
        .collect();
    late.sort_by(f32::total_cmp);
    let (Some(&middle), Some(&worst)) = (late.get(late.len() / 2), late.last()) else {
        return "Aucune micro-saccade détectée.".into();
    };
    const NOTICEABLE: f32 = 0.03;
    const SMALL_MS: f32 = 8.0;
    let often = late.len() as f32 > run.overall.frames as f32 * NOTICEABLE;
    let size = if middle > 12.0 || (often && middle > SMALL_MS) {
        "Micro-saccades sensibles"
    } else {
        "Micro-saccades légères"
    };
    // Frames that miss the refresh rate are late often, but never by more than about one refresh.
    let misfit = run.hardware.refresh_hz.filter(|hz| {
        let refreshes = hz / run.overall.fps.max(1.0);
        often && middle < 1100.0 / hz && (refreshes - refreshes.round()).abs() > 0.15
    });
    let why = misfit
        .map(|hz| {
            format!(
                " {:.0} FPS ne divise pas les {hz:.0} Hz de votre écran.",
                run.overall.fps
            )
        })
        .unwrap_or_default();
    format!(
        "{size} : {} images sur {} en retard, en général de {middle:.0} ms et au plus de {worst:.0} ms.{why}",
        late.len(),
        run.overall.frames
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(scenes: Vec<(&str, Vec<Detail>)>) -> Run {
        let scenes = scenes
            .into_iter()
            .enumerate()
            .map(|(i, (name, mut d))| SceneRun::new(name, i as u32, &mut d, &[]))
            .collect();
        let mut run = Run {
            scenes,
            ..Default::default()
        };
        run.finish();
        run
    }

    fn uneven(n: usize) -> Vec<Detail> {
        (0..n)
            .map(|i| Detail {
                ms: 9.0 + (i % 5) as f32 * 0.5,
                ..Default::default()
            })
            .collect()
    }

    #[test]
    fn headline_fits_the_run() {
        assert_eq!(diagnose(&run(vec![])).health, Health::Poor);
        assert_eq!(
            diagnose(&run(vec![("Plage", uneven(3000))])).headline,
            "Fluide. Un rythme solide et régulier."
        );
        let mut rain = uneven(4000);
        rain[2000] = Detail {
            ms: 90.0,
            shader_misses: Some(3),
            ..Default::default()
        };
        let d = diagnose(&run(vec![("Plage", uneven(3000)), ("Pluie", rain)]));
        assert_eq!(d.headline, "Fluide, mais quelques accrocs dans Pluie.");
        assert!(d.advice.contains("shaders"));
        let mut beach = uneven(3000);
        [500, 1000, 1500]
            .into_iter()
            .for_each(|i| beach[i].ms = 30.0);
        let mut rain = uneven(4000);
        rain[2000].ms = 200.0;
        assert!(
            diagnose(&run(vec![("Plage", beach), ("Pluie", rain)]))
                .headline
                .ends_with("dans Pluie.")
        );
        let capped = vec![
            Detail {
                ms: 33.333,
                ..Default::default()
            };
            900
        ];
        assert_eq!(
            diagnose(&run(vec![("Plage", capped)])).headline,
            "Stable, tenu à 30 FPS."
        );
        let capped = vec![
            Detail {
                ms: 33.35,
                ..Default::default()
            };
            900
        ];
        assert_eq!(
            diagnose(&run(vec![("Plage", capped)])).headline,
            "Stable, tenu à 30 FPS."
        );
    }

    /// `n` frames of `ms` with the given phases, every frame the same.
    fn phased(n: usize, ms: f32, cpu: f32, gpu: Option<f32>, game: f32, submit: f32, wait: f32, pso_frames: usize) -> Vec<Detail> {
        (0..n)
            .map(|i| Detail {
                ms,
                cpu_ms: Some(cpu),
                gpu_ms: gpu,
                game_ms: Some(game),
                submit_ms: Some(submit),
                present_wait_ms: Some(wait),
                pso_ms: Some(if i < pso_frames { 3.0 } else { 0.0 }),
                ..Default::default()
            })
            .collect()
    }

    #[test]
    fn the_phases_say_which_side_holds_the_run() {
        // CPU-bound at 28 ms: no word about resolution.
        let cpu = run(vec![("Autoroute", phased(900, 36.0, 28.6, Some(21.1), 12.1, 9.3, 4.2, 0))]);
        assert_eq!(cpu.phases.bound, Bound::Cpu);
        assert!(cpu.headline.starts_with("Souffle court."), "{}", cpu.headline);
        assert!(cpu.advice.contains("Le processeur limite : 28,6 ms par image contre 21,1 ms"), "{}", cpu.advice);
        assert!(cpu.advice.contains("jeu et scripts 12,1 ms, envoi des commandes 9,3 ms"), "{}", cpu.advice);
        assert!(!cpu.advice.contains("Essayez une résolution"), "{}", cpu.advice);
        assert!(suggestion(&cpu).unwrap().starts_with("Conseil : c'est le processeur qui tient le rythme"), "{:?}", suggestion(&cpu));

        // GPU-bound: the usual advice.
        let gpu = run(vec![("Autoroute", phased(900, 36.0, 15.0, Some(34.0), 8.0, 5.0, 1.0, 0))]);
        assert!(gpu.advice.contains("La carte graphique limite : 34,0 ms par image contre 15,0 ms"), "{}", gpu.advice);
        assert!(gpu.advice.contains("résolution plus basse"), "{}", gpu.advice);
        assert!(suggestion(&gpu).unwrap().contains("résolution plus basse"));

        // Many frames waited on pipelines: the cache advice comes first.
        let pso = run(vec![("Autoroute", phased(900, 36.0, 28.6, Some(21.1), 12.1, 9.3, 4.2, 40))]);
        assert_eq!(pso.pipelines_missing, 40);
        assert!(pso.advice.contains("40 images sur 900 ont attendu un pipeline : le cache de shaders"), "{}", pso.advice);

        // The CPU side waits inside Present: pacing, not power.
        let wait = run(vec![("Autoroute", phased(900, 16.7, 15.0, Some(6.0), 4.0, 2.5, 8.0, 0))]);
        assert!(wait.headline.starts_with("Stable, tenu à 60 FPS."), "{}", wait.headline);
        assert!(phase_advice(&wait).unwrap().starts_with("Le processeur attend surtout l'affichage (8,0 ms par image)"), "{:?}", phase_advice(&wait));

        // A smooth run names the slowest scene, then the phase sentence.
        let smooth = run(vec![("Plage", phased(3000, 10.0, 9.0, Some(6.0), 5.0, 3.0, 0.5, 0))]);
        assert!(smooth.advice.starts_with("Plage est la scène la plus lente, à 100 FPS. Le processeur limite : 9,0 ms"), "{}", smooth.advice);
        let even = run(vec![("Plage", phased(3000, 10.0, 9.0, Some(9.5), 5.0, 3.0, 0.5, 0))]);
        assert!(even.advice.ends_with("sont à égalité (9,0 et 9,5 ms par image) : l'un comme l'autre peut gagner."), "{}", even.advice);

        // No phases: nothing is claimed.
        assert_eq!(phase_advice(&run(vec![("Plage", uneven(3000))])), None);
        assert_eq!(phase_advice(&run(vec![])), None);
    }

    #[test]
    fn the_run_carries_its_diagnosis_after_finish() {
        let r = run(vec![("Plage", uneven(3000))]);
        assert_eq!(r.health, Health::Good);
        assert_eq!(r.headline, "Fluide. Un rythme solide et régulier.");
        assert!(r.advice.starts_with("Plage est la scène la plus lente"));
    }

    #[test]
    fn playback_says_how_bad_and_why() {
        let frame = |ms| Detail {
            ms,
            ..Default::default()
        };
        let mut d = vec![frame(33.3); 1000];
        assert_eq!(
            playback(&run(vec![("Plage", d.clone())])),
            "Aucune micro-saccade détectée."
        );
        (d[100], d[500]) = (frame(38.3), frame(44.3));
        assert!(
            playback(&run(vec![("Plage", d.clone())]))
                .starts_with("Micro-saccades légères : 2 images sur 1000 en retard")
        );
        (0..100).for_each(|i| d[i * 10] = frame(44.0));
        assert!(playback(&run(vec![("Plage", d)])).starts_with("Micro-saccades sensibles"));
        let misfit: Vec<Detail> = (0..600)
            .map(|i| frame(if i % 10 == 0 { 37.0 } else { 33.33 }))
            .collect();
        let mut r = run(vec![("Plage", misfit)]);
        assert!(
            !playback(&r).contains("Hz"),
            "no refresh known, no blame on it"
        );
        r.hardware.refresh_hz = Some(165.0);
        let said = playback(&r);
        assert!(
            said.starts_with("Micro-saccades légères")
                && said.ends_with("30 FPS ne divise pas les 165 Hz de votre écran."),
            "{said}"
        );
    }

    #[test]
    fn suggests_a_cap_that_hitches_do_not_change() {
        let suggest = |details| suggestion(&run(vec![("Plage", details)]));
        let mut fast = uneven(3000);
        assert!(
            suggest(fast.clone())
                .unwrap()
                .contains("conseillée : 90 FPS.")
        );
        [100, 900, 1700]
            .into_iter()
            .for_each(|i| fast[i].ms = 400.0);
        assert!(suggest(fast).unwrap().contains("conseillée : 90 FPS."));
        let swinging = (0..900)
            .map(|i| Detail {
                ms: [18.0, 40.0, 20.0, 28.0][i % 4],
                ..Default::default()
            })
            .collect();
        assert!(suggest(swinging).unwrap().contains("conseillée : 30 FPS."));
        assert!(
            suggest(vec![
                Detail {
                    ms: 33.333,
                    ..Default::default()
                };
                900
            ])
            .unwrap()
            .contains("relevez la limite d'images")
        );
        let slow = (0..900)
            .map(|i| Detail {
                ms: 38.0 + (i % 5) as f32,
                ..Default::default()
            })
            .collect();
        assert!(suggest(slow).unwrap().contains("résolution plus basse"));
        assert_eq!(suggestion(&run(vec![])), None);
    }

    #[test]
    fn cause_needs_most_of_the_frame() {
        assert_eq!(
            Cause::of(&Detail {
                ms: 80.0,
                ..Default::default()
            }),
            Cause::Unknown
        );
        assert_eq!(
            Cause::of(&Detail {
                ms: 80.0,
                gpu_ms: Some(20.0),
                ..Default::default()
            }),
            Cause::Unknown
        );
        assert_eq!(
            Cause::of(&Detail {
                ms: 80.0,
                gpu_ms: Some(70.0),
                ..Default::default()
            }),
            Cause::Gpu
        );
        assert_eq!(
            Cause::of(&Detail {
                ms: 80.0,
                cpu_ms: Some(70.0),
                ..Default::default()
            }),
            Cause::Cpu
        );
        assert_eq!(
            Cause::of(&Detail {
                ms: 80.0,
                pso_blocked_ms: Some(60.0),
                ..Default::default()
            }),
            Cause::Shaders
        );
        // Frames of run 20261231-112505: the first waited for its commands, the second for the card.
        for (ms, cpu, gpu, cause) in [(45.8, 42.9, 34.5, Cause::Cpu), (40.0, 37.7, 38.8, Cause::Gpu)] {
            let d = Detail { ms, cpu_ms: Some(cpu), gpu_ms: Some(gpu), ..Default::default() };
            assert_eq!(Cause::of(&d), cause, "{ms}");
        }
        assert_eq!(Cause::Shaders.words(), "Shaders en cours de chargement");
    }
}
