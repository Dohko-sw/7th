//! Tells the game's own frames from the ones frame generation adds.
//!
//! Ported from the VItals mod (`vitals-core/src/real.rs`, MIT, see
//! `LICENSE-VITALS`). In the engine each present that `larp_gpu` samples is
//! a real frame (its sampling sits above the driver's pacer), so `generated`
//! is known and decides first; the pace heuristics below are the fallback
//! for presents whose kind is unknown, as in VItals where the gaps alone say
//! little and the game's frame counter says how many were real.

use crate::run::Detail;

/// One reading of the game's frame counter, `at` seconds into the scene.
#[derive(Clone, Copy, Debug)]
pub struct Count {
    pub at: f32,
    pub frames: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Present {
    /// Seconds into the scene.
    pub at: f32,
    /// Time since the last present.
    pub ms: f32,
    /// Only known when the engine says so.
    pub generated: Option<bool>,
}

struct Pace {
    ms_per_frame: f32,
    presents_per_frame: f32,
    /// Whether each real frame's presents went out close together.
    in_bursts: bool,
}

/// Whether a present belongs to the same burst as the one before it. Even spacing with
/// three presents per frame also passes, so this only means something if `in_bursts` holds.
fn is_near(ms: f32, ms_per_frame: f32) -> bool {
    ms < ms_per_frame * 0.35
}

/// The pace around one moment, because frame generation can switch on and off within a scene.
fn pace(presents: &[Present], counts: &[Count], at: f32) -> Option<Pace> {
    const REACH: f32 = 1.0;
    const SHORTEST: f32 = 0.25;
    // A game that loads a save resets its counter.
    const MOST_FRAMES: u32 = 100_000;
    // Frames counted before our first present would look as if they had no presents.
    let known_from = presents.first()?.at;
    let from = counts.partition_point(|c| c.at < known_from.max(at - REACH));
    let to = counts.partition_point(|c| c.at <= at + REACH);
    let (first, last) = (counts.get(from)?, counts[..to].last()?);
    let frames = last.frames.wrapping_sub(first.frames);
    let seconds = last.at - first.at;
    if seconds < SHORTEST || frames == 0 || frames > MOST_FRAMES {
        return None;
    }
    let presents_until = |at: f32| presents.partition_point(|p| p.at <= at);
    let shown = &presents[presents_until(first.at)..presents_until(last.at)];
    let ms_per_frame = seconds * 1000.0 / frames as f32;
    let bursts = shown
        .iter()
        .filter(|p| !is_near(p.ms, ms_per_frame))
        .count();
    // The counter is read at uneven moments, so it can be a frame or two off.
    let tolerance = (frames as f32 * 0.1).max(2.0);
    Some(Pace {
        ms_per_frame,
        presents_per_frame: shown.len() as f32 / frames as f32,
        in_bursts: (bursts as f32 - frames as f32).abs() <= tolerance,
    })
}

/// The presents since the last real frame, up to and including this one.
struct Group {
    presents: u32,
    ms: f32,
}

fn completes_frame(pace: &Pace, group: &Group, present: &Present) -> bool {
    const NO_GENERATION: f32 = 1.1;
    if pace.presents_per_frame < NO_GENERATION {
        return true;
    }
    if pace.in_bursts {
        // Timed from the start of each burst. How long the rest of a burst takes to go out
        // varies by several ms, even at a steady frame rate.
        return !is_near(present.ms, pace.ms_per_frame);
    }
    let expected = pace.presents_per_frame.round().max(2.0);
    // Counting beats timing where it can: an uneven game makes real frames far shorter than the average.
    if (pace.presents_per_frame - expected).abs() < 0.1 {
        return group.presents as f32 >= expected;
    }
    // Half a present early still counts, because presents never land exactly on time.
    group.ms >= pace.ms_per_frame * (1.0 - 0.5 / expected)
}

/// Returns the index of each present that completes a real frame. The presents
/// between two of them belong to the later one.
pub fn real_frames(presents: &[Present], counts: &[Count]) -> Vec<usize> {
    let mut group = Group {
        presents: 0,
        ms: 0.0,
    };
    let mut found = Vec::with_capacity(presents.len());
    for (i, present) in presents.iter().enumerate() {
        group.presents += 1;
        group.ms += present.ms;
        let complete = match present.generated {
            Some(generated) => !generated,
            None => pace(presents, counts, present.at)
                .is_none_or(|pace| completes_frame(&pace, &group, present)),
        };
        if complete {
            found.push(i);
            group = Group {
                presents: 0,
                ms: 0.0,
            };
        }
    }
    found
}

/// Joins presents into real frames. Also writes each frame's time back to the
/// present that completed it, so that the CSV can show both.
pub fn join(details: &mut [Detail], counts: &[Count]) -> Vec<Detail> {
    let presents: Vec<Present> = details
        .iter()
        .map(|d| Present {
            at: d.at,
            ms: d.ms,
            generated: d.generated,
        })
        .collect();
    let mut group_start = 0;
    let mut frames = Vec::new();
    for i in real_frames(&presents, counts) {
        let group = &details[group_start..=i];
        let slowest =
            |part: fn(&Detail) -> Option<f32>| group.iter().filter_map(part).reduce(f32::max);
        let sum =
            |part: fn(&Detail) -> Option<f32>| group.iter().filter_map(part).reduce(|a, b| a + b);
        let frame = Detail {
            ms: group.iter().map(|d| d.ms).sum(),
            cpu_ms: slowest(|d| d.cpu_ms),
            gpu_ms: slowest(|d| d.gpu_ms),
            draws: group.iter().filter_map(|d| d.draws).max(),
            shader_misses: group
                .iter()
                .filter_map(|d| d.shader_misses)
                .reduce(|a, b| a + b),
            pso_blocked_ms: sum(|d| d.pso_blocked_ms),
            ..details[i]
        };
        details[i].real_ms = Some(frame.ms);
        group_start = i + 1;
        frames.push(frame);
    }
    frames
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(gaps: impl IntoIterator<Item = f32>, game_ms: f32) -> (Vec<Present>, Vec<Count>) {
        let mut at = 0.0;
        let presents: Vec<Present> = gaps
            .into_iter()
            .map(|ms| {
                at += ms / 1000.0;
                Present {
                    at,
                    ms,
                    generated: None,
                }
            })
            .collect();
        let counts = (0..(at * 1000.0 / game_ms) as u32)
            .map(|n| Count {
                at: n as f32 * game_ms / 1000.0,
                frames: n,
            })
            .collect();
        (presents, counts)
    }

    fn times(p: &[Present], c: &[Count]) -> Vec<f32> {
        let mut from = 0;
        real_frames(p, c)
            .into_iter()
            .map(|i| {
                let t = p[from..=i].iter().map(|p| p.ms).sum();
                from = i + 1;
                t
            })
            .collect()
    }

    #[test]
    fn bursts_and_even_pacing_are_one_frame() {
        for pattern in [
            vec![0.5, 32.8],
            vec![5.9, 27.4],
            vec![16.65, 16.65],
            vec![11.1; 3],
            vec![8.33; 4],
            vec![0.4, 0.4, 0.4, 32.1],
        ] {
            let (p, c) = scene(
                pattern.iter().copied().cycle().take(pattern.len() * 300),
                33.3,
            );
            let t = times(&p, &c);
            assert!(t.len().abs_diff(300) <= 1, "{pattern:?}: {}", t.len());
            assert!(t.iter().all(|t| (t - 33.3).abs() < 1.0), "{pattern:?}");
        }
    }

    #[test]
    fn frames_stay_whole_when_older_presents_are_dropped() {
        let (p, c) = scene([0.5, 32.8].repeat(600), 33.3);
        for cut in 900..940 {
            // The live graph drops old presents but keeps all counts.
            let t = times(&p[cut..], &c);
            assert!(
                t[1..].iter().all(|t| (t - 33.3).abs() < 1.0),
                "cut at {cut}: {:?}",
                &t[..6]
            );
        }
    }

    /// Real frames of 13 to 46 ms, as in an uncapped game.
    fn uneven() -> Vec<f32> {
        (0..600u32)
            .map(|n| 13.0 + (n.wrapping_mul(2654435761) >> 8) as f32 % 34.0)
            .collect()
    }

    #[test]
    fn a_short_frame_is_not_joined_to_the_next() {
        let real = uneven();
        let average = real.iter().sum::<f32>() / real.len() as f32;
        let (p, c) = scene(real.iter().flat_map(|ms| [0.5, ms - 0.5]), average);
        let t = times(&p, &c);
        assert_eq!(t.len(), real.len());
        assert!(t.iter().zip(&real).all(|(t, real)| (t - real).abs() < 0.1));
    }

    #[test]
    fn a_slow_second_present_does_not_make_a_steady_game_uneven() {
        let gaps = (0..400).flat_map(|n| if n % 4 == 0 { [5.5, 27.8] } else { [0.5, 32.8] });
        let (p, c) = scene(gaps, 33.3);
        assert!(times(&p, &c).iter().all(|t| (t - 33.3).abs() < 0.1));
    }

    #[test]
    fn evenly_spaced_presents_of_uneven_frames_keep_the_count() {
        let real = uneven();
        let average = real.iter().sum::<f32>() / real.len() as f32;
        let (p, c) = scene(real.iter().flat_map(|ms| [ms / 2.0; 2]), average);
        let found = times(&p, &c).len();
        assert!(found.abs_diff(real.len()) <= real.len() / 50, "{found}");
    }

    #[test]
    fn a_hitch_survives_and_generation_can_stop_halfway() {
        let mut gaps: Vec<f32> = [0.5, 32.8].repeat(200);
        gaps[201] = 110.0;
        gaps.extend([33.3; 200]);
        let (p, c) = scene(gaps, 33.3);
        let t = times(&p, &c);
        assert_eq!(t.iter().filter(|t| **t > 40.0).count(), 1);
        assert!(t.iter().all(|t| *t > 30.0));
    }

    #[test]
    fn without_generation_nothing_is_joined() {
        let (p, c) = scene((0..500).map(|i| if i % 7 == 0 { 14.0 } else { 6.0 }), 7.14);
        assert_eq!(real_frames(&p, &c).len(), 500);
        assert_eq!(real_frames(&p, &[]).len(), 500);
    }

    #[test]
    fn the_engine_flag_decides_before_the_pace_and_join_carries_the_facts() {
        // Three presents per frame, the last of each cycle marked real by the engine.
        let mut details: Vec<Detail> = (0..300)
            .map(|i| Detail {
                at: i as f32 * 0.0111,
                ms: 11.1,
                generated: Some(i % 3 != 2),
                cpu_ms: Some(if i % 3 == 0 { 20.0 } else { 5.0 }),
                gpu_ms: Some(8.0),
                draws: Some(1000 + (i % 3) as u32),
                shader_misses: Some(1),
                pso_blocked_ms: Some(0.5),
                ..Default::default()
            })
            .collect();
        let frames = join(&mut details, &[]);
        assert_eq!(frames.len(), 100);
        assert!(frames.iter().all(|f| (f.ms - 33.3).abs() < 0.01));
        assert_eq!(
            (frames[0].cpu_ms, frames[0].draws, frames[0].shader_misses),
            (Some(20.0), Some(1002), Some(3))
        );
        assert!((frames[0].pso_blocked_ms.unwrap() - 1.5).abs() < 1e-5);
        assert!(details[2].real_ms.is_some() && details[1].real_ms.is_none());
        // Without the flag the same spacing reads as one frame per present when no counter says otherwise.
        details.iter_mut().for_each(|d| d.generated = None);
        assert_eq!(join(&mut details, &[]).len(), 300);
    }
}
