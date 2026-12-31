//! The camera route text format and its parser, moved here from
//! `apps/larp/src/bench_route.rs` (upstream 0.9.0) so that the engine, the
//! overlay and the launcher read the same routes. `bench_route` re-exports
//! these types; the flight itself stays there.
//!
//! Directives (`#` starts a comment):
//! - `route <name>`                             optional route label
//! - `start <sec>`                              optional post-fade delay before zone 0 (default 0)
//! - `settle <sec>`                             default settle time at top level, or per-zone override
//! - `hold <sec>`                               alias for per-zone `settle`
//! - `load <calm_sec> <max_sec>`                loading screen before every zone until the world is calm for
//!   `calm_sec`, `max_sec` at most; replaces `settle` (default none)
//! - `lead <sec>`                               first seconds of every zone, flown but not measured (default 0)
//! - `fov <deg>`                                camera vertical FOV in degrees (default 50)
//! - `fixed_dt <sec>`                           optional deterministic step: frame n -> t = n * fixed_dt
//! - `zone <name> [<duration_sec>]`             starts a zone (duration defaults to last point's t_sec)
//! - `clock <h>`                                sets zone clock at t=0 (m=0, s=0; integral floats like `12.0` accepted)
//! - `clock <at_sec> <h>`                       scheduled zone clock change (m=0, s=0)
//! - `clock <h> <m> <s>`                        sets zone clock at t=0
//! - `clock <at_sec> <h> <m> <s>`               scheduled zone clock change
//! - `weather <name_or_hash>`                   sets zone weather at t=0 (JOAAT name or u32/0x hash)
//! - `weather <at_sec> <name_or_hash>`          scheduled zone weather change
//! - `point <t_sec> <x> <y> <z> <pitch> <yaw>`  camera keyframe (`p` shorthand alias also accepted)
//!
//! A zone's name is one word in the file (ASCII, no spaces); the French
//! label the player sees is `zone_label`.

#[derive(Clone, Debug, PartialEq)]
pub struct ClockEvent {
    pub at_sec: f32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WeatherEvent {
    pub at_sec: f32,
    pub hash: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Zone {
    pub name: String,
    pub seconds: f32,
    pub settle: Option<f32>,
    pub clock: Vec<ClockEvent>,
    pub weather: Vec<WeatherEvent>,
    /// `[t_sec, x, y, z, pitch_deg, yaw_deg]`
    pub points: Vec<[f32; 6]>,
}

/// The two times of a `load` line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Load {
    /// The world is loaded once it was calm this long.
    pub calm: f32,
    /// The longest a zone may load.
    pub max: f32,
}

/// What a zone's load usually takes, for the length shown before a run: the
/// camera over the path and back, then the calm.
const LOAD_USUAL_S: f32 = LOAD_OUT_S + LOAD_BACK_S + 1.0;
/// Seconds the camera takes over a zone's whole path behind the loading
/// screen, and back to its start.
pub const LOAD_OUT_S: f32 = 3.0;
pub const LOAD_BACK_S: f32 = 1.5;

#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub name: String,
    pub start: f32,
    pub settle: f32,
    /// Every zone is loaded behind a loading screen first ([`crate::load`]).
    pub load: Option<Load>,
    /// The first seconds of every zone, flown but not measured: the camera
    /// picks up speed and what the jump to the zone left to load comes in.
    pub lead: f32,
    pub fov: f32,
    pub fixed_dt: Option<f32>,
    pub zones: Vec<Zone>,
}

impl Route {
    /// Load or settle plus flight of every zone, plus the start delay, in
    /// seconds; with a `load` line it is what a run usually takes.
    pub fn total_seconds(&self) -> f32 {
        let before = |z: &Zone| match self.load {
            Some(load) => LOAD_USUAL_S + load.calm,
            None => z.settle.unwrap_or(self.settle),
        };
        self.start
            + self
                .zones
                .iter()
                .map(|z| z.seconds + before(z))
                .sum::<f32>()
    }
}

/// The built-in routes: French name, route text (`routes/*.route`).
pub fn builtin() -> &'static [(&'static str, &'static str)] {
    &[("Leonida 7th", include_str!("../routes/leonida-7th.route"))]
}

/// The French label of a zone, from its one-word file name. Unknown names
/// are shown with their underscores turned into spaces.
pub fn zone_label(name: &str) -> String {
    match name {
        "highway_cars_noon" => "Autoroute sous la pluie",
        "downtown_day_to_night" => "Centre-ville, jour vers nuit",
        "downtown_glass_noon" => "Centre-ville, vitres sous la pluie",
        "coast_beach_water_sand" => "Plage et océan",
        "port_harbor_boats" => "Port à l'aube",
        "urban_night_flicker" => "Ruelle de nuit, orage",
        "balcony_ferns_foliage" => "Balcon, fougères et arbres",
        "downtown_storm_night" => "Centre-ville, nuit d'orage",
        "downtown_rt_mirrors" => "Miroirs du centre-ville, orage",
        "overlook_sun_shadow" => "Belvédère, soleil et ombres",
        "nightclub_nine1nine_vault" => "Néons du club, nuit pluvieuse",
        "highway_speed" => "Autoroute à pleine vitesse",
        other => return other.replace('_', " "),
    }
    .to_owned()
}

/// A stable hash of the route text, so that two runs are compared only on
/// the same route (FNV-1a 64, hex). Line endings and trailing spaces do not
/// count.
pub fn route_hash(text: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for line in text.lines() {
        for b in line.trim_end().bytes().chain(std::iter::once(b'\n')) {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    format!("{h:016x}")
}

/// Jenkins one-at-a-time (JOAAT) case-insensitive ASCII hash used by RAGE weather names.
pub fn joaat_lower(name: &str) -> u32 {
    let mut h = 0u32;
    for b in name.bytes() {
        h = h.wrapping_add(u32::from(b.to_ascii_lowercase()));
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h = h.wrapping_add(h << 15);
    h
}

/// Parses a weather token as decimal `u32`, `0x` hex `u32`, or JOAAT weather name.
pub fn parse_weather_hash(token: &str) -> Result<u32, String> {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return Err(String::from("empty weather token"));
    }
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        return u32::from_str_radix(hex, 16)
            .map_err(|_| format!("invalid hex weather hash: {trimmed}"));
    }
    if let Ok(num) = trimmed.parse::<u32>() {
        return Ok(num);
    }
    Ok(joaat_lower(trimmed))
}

/// Parses a route text file into a validated [`Route`].
pub fn parse_route(text: &str) -> Result<Route, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut route = Route {
        name: String::from("route"),
        start: 0.0,
        settle: 3.0,
        load: None,
        lead: 0.0,
        fov: 50.0,
        fixed_dt: None,
        zones: Vec::new(),
    };
    let mut explicit_durations: Vec<Option<f32>> = Vec::new();

    for (line_idx, raw_line) in text.lines().enumerate() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut words = line.split_whitespace();
        let Some(key) = words.next() else { continue };
        let rest: Vec<&str> = words.collect();
        let bad = || format!("line {}: {line}", line_idx + 1);
        let parse_f32 = |i: usize| -> Result<f32, String> {
            rest.get(i)
                .and_then(|s| s.parse::<f32>().ok())
                .filter(|v| v.is_finite())
                .ok_or_else(bad)
        };
        let parse_u32 = |i: usize| -> Result<u32, String> {
            let tok = rest.get(i).ok_or_else(bad)?;
            if let Ok(n) = tok.parse::<u32>() {
                return Ok(n);
            }
            let f = tok
                .parse::<f64>()
                .ok()
                .filter(|v| {
                    v.is_finite() && *v >= 0.0 && *v <= f64::from(u32::MAX) && v.fract() == 0.0
                })
                .ok_or_else(bad)?;
            Ok(f as u32)
        };

        match key {
            "route" => {
                if rest.is_empty() {
                    return Err(bad());
                }
                route.name = rest.join(" ");
            }
            "start" => route.start = parse_f32(0)?.clamp(0.0, 600.0),
            "load" => {
                let (calm, max) = (parse_f32(0)?, parse_f32(1)?);
                if !(calm > 0.0 && max >= calm && max <= 120.0) {
                    return Err(bad());
                }
                route.load = Some(Load { calm, max });
            }
            "lead" => {
                route.lead = parse_f32(0)?;
                if !(0.0..=60.0).contains(&route.lead) {
                    return Err(bad());
                }
            }
            "fov" => route.fov = parse_f32(0)?.clamp(10.0, 120.0),
            "fixed_dt" => {
                let dt = parse_f32(0)?;
                if !(dt > 0.0 && dt <= 1.0) {
                    return Err(bad());
                }
                route.fixed_dt = Some(dt);
            }
            "settle" => {
                let sec = parse_f32(0)?.clamp(0.0, 600.0);
                if let Some(zone) = route.zones.last_mut() {
                    zone.settle = Some(sec);
                } else {
                    route.settle = sec;
                }
            }
            "hold" => {
                let zone = route.zones.last_mut().ok_or_else(bad)?;
                zone.settle = Some(parse_f32(0)?.clamp(0.0, 600.0));
            }
            "zone" => {
                let name = rest.first().ok_or_else(bad)?.to_string();
                let explicit = if rest.len() >= 2 {
                    let s = parse_f32(1)?;
                    if !(s > 0.0 && s <= 3600.0) {
                        return Err(bad());
                    }
                    Some(s)
                } else {
                    None
                };
                route.zones.push(Zone {
                    name,
                    seconds: explicit.unwrap_or(0.0),
                    settle: None,
                    clock: Vec::new(),
                    weather: Vec::new(),
                    points: Vec::new(),
                });
                explicit_durations.push(explicit);
            }
            "clock" => {
                let zone = route.zones.last_mut().ok_or_else(bad)?;
                let ev = match rest.len() {
                    // `clock <h>`
                    1 => ClockEvent {
                        at_sec: 0.0,
                        hour: parse_u32(0)?.min(23),
                        minute: 0,
                        second: 0,
                    },
                    // `clock <at_sec> <h>` (Frontier format)
                    2 => ClockEvent {
                        at_sec: parse_f32(0)?.max(0.0),
                        hour: parse_u32(1)?.min(23),
                        minute: 0,
                        second: 0,
                    },
                    // `clock <h> <m> <s>` (clean format)
                    3 => ClockEvent {
                        at_sec: 0.0,
                        hour: parse_u32(0)?.min(23),
                        minute: parse_u32(1)?.min(59),
                        second: parse_u32(2)?.min(59),
                    },
                    // `clock <at_sec> <h> <m> <s>`
                    4 => ClockEvent {
                        at_sec: parse_f32(0)?.max(0.0),
                        hour: parse_u32(1)?.min(23),
                        minute: parse_u32(2)?.min(59),
                        second: parse_u32(3)?.min(59),
                    },
                    _ => return Err(bad()),
                };
                zone.clock.push(ev);
            }
            "weather" => {
                let zone = route.zones.last_mut().ok_or_else(bad)?;
                let ev = match rest.len() {
                    // `weather <name_or_hash>`
                    1 => WeatherEvent {
                        at_sec: 0.0,
                        hash: parse_weather_hash(rest[0]).map_err(|_| bad())?,
                    },
                    // `weather <at_sec> <name_or_hash>`
                    2 => WeatherEvent {
                        at_sec: parse_f32(0)?.max(0.0),
                        hash: parse_weather_hash(rest[1]).map_err(|_| bad())?,
                    },
                    _ => return Err(bad()),
                };
                zone.weather.push(ev);
            }
            "point" | "p" => {
                let zone = route.zones.last_mut().ok_or_else(bad)?;
                if rest.len() != 6 {
                    return Err(bad());
                }
                zone.points.push([
                    parse_f32(0)?,
                    parse_f32(1)?,
                    parse_f32(2)?,
                    parse_f32(3)?,
                    parse_f32(4)?,
                    parse_f32(5)?,
                ]);
            }
            _ => return Err(bad()),
        }
    }

    if route.zones.is_empty() {
        return Err(String::from("route has no zones"));
    }
    for (z, explicit) in route.zones.iter_mut().zip(explicit_durations) {
        if z.points.len() < 2 || z.points.windows(2).any(|w| w[1][0] < w[0][0]) {
            return Err(format!(
                "zone {}: needs at least 2 points in non-decreasing t_sec order",
                z.name
            ));
        }
        if explicit.is_none() {
            let last_t = z.points.last().map_or(0.0, |p| p[0]);
            if !(last_t > 0.0 && last_t <= 3600.0) {
                return Err(format!(
                    "zone {}: last point t_sec ({last_t}) must be in (0, 3600]",
                    z.name
                ));
            }
            z.seconds = last_t;
        }
        if route.lead >= z.seconds {
            return Err(format!("zone {}: no longer than the lead of {} s", z.name, route.lead));
        }
        z.clock.sort_by(|a, b| a.at_sec.total_cmp(&b.at_sec));
        z.weather.sort_by(|a, b| a.at_sec.total_cmp(&b.at_sec));
    }
    Ok(route)
}

#[cfg(test)]
mod tests {
    use super::*;

    // The 1.0.2.1 weather hashes (`larp_weather::brain::hash`), spelled out
    // because this crate depends on nothing of the engine.
    const SUNNY: u32 = 0x614A_1F91;
    const CLEAR: u32 = 0x36A8_3D84;
    const CLOUDS: u32 = 0x30FD_AF5C;
    const OVERCAST: u32 = 0xBB89_8D2D;
    const RAIN: u32 = 0x54A6_9840;
    const THUNDER: u32 = 0xB677_829F;
    const THUNDERSTORM: u32 = 0x7C1C_4A13;

    #[test]
    fn parse_clean_route_with_fixed_dt_clock_weather_and_points() {
        let src = r#"
            # QA camera rail
            route downtown_rail
            fov 55
            fixed_dt 0.016666668
            settle 2.5

            zone vice_beach
            settle 1.5
            clock 12 30 45
            weather SUNNY
            point 0.0 100.0 200.0 15.0 -5.0 170.0
            point 10.0 150.0 200.0 25.0 5.0 -170.0

            zone night_rain 20.0
            clock 22 15 0
            weather RAIN
            p 0.0 -10.0 20.0 30.0 0.0 350.0
            p 20.0 10.0 40.0 30.0 0.0 10.0
        "#;
        let r = parse_route(src).expect("valid route");
        assert_eq!(r.name, "downtown_rail");
        assert_eq!(r.fov, 55.0);
        assert_eq!(r.settle, 2.5);
        assert!((r.fixed_dt.unwrap() - (1.0 / 60.0)).abs() < 1e-6);
        assert_eq!(r.zones.len(), 2);

        let z0 = &r.zones[0];
        assert_eq!(z0.name, "vice_beach");
        assert_eq!(z0.seconds, 10.0);
        assert_eq!(z0.settle, Some(1.5));
        assert_eq!(
            z0.clock,
            vec![ClockEvent {
                at_sec: 0.0,
                hour: 12,
                minute: 30,
                second: 45
            }]
        );
        assert_eq!(
            z0.weather,
            vec![WeatherEvent {
                at_sec: 0.0,
                hash: SUNNY
            }]
        );

        let z1 = &r.zones[1];
        assert_eq!(z1.name, "night_rain");
        assert_eq!(z1.seconds, 20.0);
        assert_eq!(z1.settle, None);
        assert_eq!(
            z1.weather,
            vec![WeatherEvent {
                at_sec: 0.0,
                hash: RAIN
            }]
        );
        assert!((r.total_seconds() - (1.5 + 10.0 + 2.5 + 20.0)).abs() < 1e-4);
    }

    #[test]
    fn parse_frontier_alias_format_and_reject_invalid_routes() {
        let frontier = "\
            route test\n\
            start 5\n\
            zone a 60 # one\n\
            hold 30\n\
            clock 30 22\n\
            clock 0 12\n\
            weather 0 1632247697\n\
            p 0 1 2 3 0 170\n\
            p 60 11 2 3 0 -170\n";
        let r = parse_route(frontier).expect("frontier format parses");
        assert_eq!((r.name.as_str(), r.start, r.zones.len()), ("test", 5.0, 1));
        assert_eq!(r.zones[0].settle, Some(30.0));
        assert_eq!(r.zones[0].clock.len(), 2);
        assert_eq!(r.zones[0].clock[0].hour, 12);
        assert_eq!(r.zones[0].clock[1].hour, 22);
        assert_eq!(r.zones[0].weather[0].hash, SUNNY);

        assert!(parse_route("").is_err());
        assert!(parse_route("zone a 60\npoint 0 1 2 3 0 0\n").is_err());
        assert!(parse_route("point 0 1 2 3 0 0\n").is_err());
        assert!(parse_route("zone a\npoint 5 0 0 0 0 0\npoint 2 1 1 1 0 0\n").is_err());
        assert!(parse_route("fixed_dt 0\nzone a\npoint 0 0 0 0 0 0\npoint 1 1 0 0 0 0\n").is_err());
    }

    #[test]
    fn weather_joaat_matches_known_1021_hashes() {
        assert_eq!(parse_weather_hash("SUNNY").unwrap(), SUNNY);
        assert_eq!(parse_weather_hash("clear").unwrap(), CLEAR);
        assert_eq!(parse_weather_hash("Clouds").unwrap(), CLOUDS);
        assert_eq!(parse_weather_hash("OVERCAST").unwrap(), OVERCAST);
        assert_eq!(parse_weather_hash("rain").unwrap(), RAIN);
        assert_eq!(parse_weather_hash("thunder").unwrap(), THUNDER);
        assert_eq!(parse_weather_hash("thunderstorm").unwrap(), THUNDERSTORM);
        assert_eq!(parse_weather_hash("0x614A1F91").unwrap(), SUNNY);
        assert_eq!(parse_weather_hash("1632247697").unwrap(), SUNNY);
    }

    #[test]
    fn parse_route_strips_utf8_bom() {
        let src = "\u{feff}route bom\nzone z0\npoint 0 0 0 0 0 0\npoint 1 1 0 0 0 0\n";
        let r = parse_route(src).expect("BOM-prefixed route parses");
        assert_eq!(r.name, "bom");
        assert_eq!(r.zones.len(), 1);
    }

    #[test]
    fn parse_route_accepts_float_clock_values() {
        let src = "zone z0\nclock 12.0\nclock 2.0 13.0\nclock 7.0 8.0 9.0\nclock 4.0 23.0 59.0 15.0\npoint 0 0 0 0 0 0\npoint 1 1 0 0 0 0\n";
        let r = parse_route(src).expect("float clock values parse");
        let clocks = &r.zones[0].clock;
        assert_eq!(clocks.len(), 4);
        assert_eq!((clocks[0].at_sec, clocks[0].hour), (0.0, 12));
        assert_eq!(
            (clocks[1].hour, clocks[1].minute, clocks[1].second),
            (7, 8, 9)
        );
        assert!((clocks[2].at_sec - 2.0).abs() < 1e-4);
        assert_eq!(clocks[2].hour, 13);
        assert!((clocks[3].at_sec - 4.0).abs() < 1e-4);
        assert_eq!(
            (clocks[3].hour, clocks[3].minute, clocks[3].second),
            (23, 59, 15)
        );
        // Non-integral fractional clock hour must still be rejected.
        let bad_src = "zone z0\nclock 12.5\npoint 0 0 0 0 0 0\npoint 1 1 0 0 0 0\n";
        assert!(parse_route(bad_src).is_err());
    }

    #[test]
    fn the_builtin_route_is_seven_loaded_scenes_in_about_two_minutes() {
        let (name, text) = builtin()[0];
        assert_eq!(name, "Leonida 7th");
        let r = parse_route(text).expect("built-in route parses");
        assert_eq!(r.name, "leonida-7th-v3");
        assert_eq!((r.start, r.lead, r.fov), (1.0, 2.0, 55.0));
        assert_eq!(r.load, Some(Load { calm: 1.0, max: 25.0 }), "every scene is loaded before it is flown");
        let names: Vec<&str> = r.zones.iter().map(|z| z.name.as_str()).collect();
        assert_eq!(names, [
            "highway_cars_noon",
            "downtown_glass_noon",
            "coast_beach_water_sand",
            "balcony_ferns_foliage",
            "port_harbor_boats",
            "nightclub_nine1nine_vault",
            "downtown_storm_night",
        ]);
        assert!(r.zones.iter().all(|z| z.seconds == 12.0 && z.points.last().unwrap()[0] == 12.0));
        assert!((r.total_seconds() - 130.5).abs() < 1e-3, "{}", r.total_seconds());
        assert!(names.iter().all(|n| !zone_label(n).contains('_') && zone_label(n) != n.replace('_', " ")));
        assert_eq!(zone_label("some_new_zone"), "some new zone");
        // Runs of the older routes still read in French.
        assert_eq!(zone_label("downtown_rt_mirrors"), "Miroirs du centre-ville, orage");
        assert_eq!(zone_label("overlook_sun_shadow"), "Belvédère, soleil et ombres");
    }

    /// What made the first route stutter by itself: 54 and 108 m/s, the time and the weather
    /// changed in mid-scene, speeds that jump.
    #[test]
    fn the_builtin_route_asks_nothing_that_play_does_not() {
        let r = parse_route(builtin()[0].1).unwrap();
        for z in &r.zones {
            assert!(z.clock.iter().all(|c| c.at_sec == 0.0) && z.weather.iter().all(|w| w.at_sec == 0.0), "{}", z.name);
            let speeds: Vec<(f32, f32)> = z
                .points
                .windows(2)
                .map(|w| {
                    let d = (1..4).map(|i| (w[1][i] - w[0][i]).powi(2)).sum::<f32>().sqrt();
                    (w[0][0], d / (w[1][0] - w[0][0]))
                })
                .collect();
            assert!(speeds[0].1 < 2.0, "{}: starts at {} m/s", z.name, speeds[0].1);
            let cruise = speeds.last().unwrap().1;
            assert!(cruise < 28.1, "{}: {cruise} m/s", z.name);
            // A camera that stands still measures one view, not the engine at play.
            let moves = cruise > 1.0 || z.points.windows(2).any(|w| (w[1][5] - w[0][5]).abs() / (w[1][0] - w[0][0]) > 1.0);
            assert!(moves, "{}: nothing moves", z.name);
            for (t, v) in speeds.iter().filter(|(t, _)| *t >= r.lead) {
                assert!((v - cruise).abs() < 0.3 + 0.02 * cruise, "{} at {t}: {v} against {cruise} m/s", z.name);
            }
            let turns = z.points.windows(2).map(|w| (w[1][5] - w[0][5]).abs() / (w[1][0] - w[0][0]));
            assert!(turns.fold(0.0, f32::max) < 2.0, "{}: turns too fast", z.name);
        }
    }

    #[test]
    fn a_load_line_replaces_the_settle_and_wants_two_times_in_order() {
        let zone = "zone z\npoint 0 0 0 0 0 0\npoint 5 1 0 0 0 0\n";
        assert_eq!(parse_route(zone).unwrap().load, None, "the QA routes settle as before");
        let r = parse_route(&format!("settle 60\nload 1.5 20\n{zone}")).unwrap();
        assert_eq!(r.load, Some(Load { calm: 1.5, max: 20.0 }));
        assert!(r.total_seconds() < 15.0, "{}", r.total_seconds());
        for bad in ["load 1", "load 0 20", "load 5 4", "load 1 600", "load a b"] {
            assert!(parse_route(&format!("{bad}\n{zone}")).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_lead_is_part_of_every_zone_and_shorter_than_it() {
        let zone = "zone z\npoint 0 0 0 0 0 0\npoint 5 1 0 0 0 0\n";
        assert_eq!(parse_route(zone).unwrap().lead, 0.0);
        let r = parse_route(&format!("lead 2\n{zone}")).unwrap();
        assert_eq!((r.lead, r.zones[0].seconds), (2.0, 5.0));
        assert!(parse_route(&format!("lead 5\n{zone}")).is_err());
        assert!(parse_route(&format!("lead -1\n{zone}")).is_err());
    }

    #[test]
    fn route_hash_ignores_line_endings_and_trailing_spaces() {
        let a = route_hash("route a\nzone z 1\n");
        assert_eq!(a, route_hash("route a  \r\nzone z 1\r\n"));
        assert_ne!(a, route_hash("route b\nzone z 1\n"));
        assert_eq!(a.len(), 16);
    }
}
