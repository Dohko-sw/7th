use super::*;
use std::path::PathBuf;

const SCREEN: f32 = 16.0 / 9.0;

/// Vehicles by their boxes: a bike, a small one, a sedan, a pick-up, a camper.
const SIZES: [Bounds; 5] = [
    ([-0.4, -1.1, -0.5], [0.4, 1.1, 0.7]),
    ([-0.8, -1.6, -0.5], [0.8, 1.6, 0.9]),
    ([-1.0, -2.4, -0.5], [1.0, 2.4, 0.9]),
    ([-1.1, -3.0, -0.7], [1.1, 3.0, 1.2]),
    ([-1.2, -3.8, -0.9], [1.2, 3.8, 2.2]),
];

fn standing(b: &Bounds) -> Bounds {
    ([b.0[0], b.0[1], 0.0], [b.1[0], b.1[1], b.1[2] - b.0[2]])
}

fn less(a: V, b: V) -> V {
    sum(a, 1.0, b, -1.0, [0.0; 3], 0.0)
}

/// Where a ray meets the room, turned around its middle as it is, and the way it looks there.
fn wall(from: V, way: V) -> (f32, V) {
    let mut best = (f32::MAX, [0.0; 3]);
    let outline = outline();
    for pair in outline.windows(2) {
        let [(a, n), (b, m)] = [pair[0], pair[1]];
        let mut take = |far: f32| {
            let at = sum(from, 1.0, way, far, [0.0; 3], 0.0);
            let r = at[0].hypot(at[1]);
            let (dr, dz) = (b[0] - a[0], b[1] - a[1]);
            let part = ((r - a[0]) * dr + (at[2] - a[1]) * dz) / (dr * dr + dz * dz);
            if far > 1e-3 && far < best.0 && (-1e-3..=1.001).contains(&part) {
                let [out, up] = [0, 1].map(|k| n[k] * (1.0 - part) + m[k] * part);
                best = (far, unit([at[0] / r.max(1e-3) * out, at[1] / r.max(1e-3) * out, up]));
            }
        };
        if (b[1] - a[1]).abs() < 1e-5 {
            take((a[1] - from[2]) / way[2]);
            continue;
        }
        // A cone: how far it is goes evenly with the height.
        let k = (b[0] - a[0]) / (b[1] - a[1]);
        let r0 = a[0] + k * (from[2] - a[1]);
        let (qa, qb, qc) = (
            way[0] * way[0] + way[1] * way[1] - k * k * way[2] * way[2],
            from[0] * way[0] + from[1] * way[1] - k * way[2] * r0,
            from[0] * from[0] + from[1] * from[1] - r0 * r0,
        );
        let d = qb * qb - qa * qc;
        if d >= 0.0 && qa.abs() > 1e-9 {
            [-1.0, 1.0].into_iter().for_each(|s| take((-qb + s * d.sqrt()) / qa));
        }
    }
    best
}

/// What a box shows to a ray.
fn on_box(from: V, way: V, low: V, high: V) -> Option<(f32, V)> {
    let (mut near, mut far, mut normal) = (0.0f32, f32::MAX, [0.0; 3]);
    for k in 0..3 {
        let (a, b) = ((low[k] - from[k]) / way[k], (high[k] - from[k]) / way[k]);
        if a.min(b) > near {
            near = a.min(b);
            normal = [0.0; 3];
            normal[k] = -way[k].signum();
        }
        far = far.min(a.max(b));
    }
    (near > 0.0 && near < far).then_some((near, normal))
}

struct Look {
    paint: Rgb,
    /// How much of what is around it a body shows, as chrome does.
    shine: f32,
    /// What one unit of light is written down as, before the end of the scale.
    exposure: f32,
    /// The game draws a shadow under the vehicle.
    shadow: bool,
    car: bool,
}

const USUAL: Look = Look { paint: [0.4; 3], shine: 0.1, exposure: 0.36, shadow: false, car: true };

/// The bare picture the engine would leave: the room, its lamps, and a vehicle of a few boxes.
fn picture(b: &Bounds, s: &Sight, lamps: &[Light], aspect: f32, high: usize, l: &Look) -> Vec<u8> {
    let f = frame(aspect);
    let wide = (high as f32 * f.width / (f.bottom - f.top)).round() as usize;
    let lit = |at: V, normal: V| {
        let of = |l: &Light| {
            let d = less(l.at.map(|v| v as f32 / 100.0), at);
            f32::from(l.power) / 100.0 * FULL * (dot(d, normal) / dot(d, d).sqrt()).max(0.0) / dot(d, d)
        };
        // And what comes back from all the white around.
        lamps.iter().map(of).sum::<f32>() + 0.6
    };
    let size = less(b.1, b.0);
    let part = |x: [f32; 2], y: [f32; 2], z: [f32; 2]| {
        let at = |k: usize, v: f32| b.0[k] + size[k] * v;
        ([at(0, x[0]), at(1, y[0]), at(2, z[0])], [at(0, x[1]), at(1, y[1]), at(2, z[1])])
    };
    let mut boxes = vec![(part([0.03, 0.97], [0.0, 1.0], [0.16, 0.6]), l.paint), (part([0.1, 0.9], [0.2, 0.66], [0.6, 1.0]), [0.05, 0.06, 0.07])];
    boxes.push((part([0.12, 0.88], [0.24, 0.62], [0.96, 1.001]), l.paint));
    for (x, y) in [(0.0, 0.1), (0.82, 0.1), (0.0, 0.7), (0.82, 0.7)] {
        boxes.push((part([x, x + 0.18], [y, y + 0.2], [0.0, 0.36]), [0.03; 3]));
    }
    let room = |from: V, way: V| -> Rgb {
        let (far, normal) = wall(from, way);
        let at = sum(from, 1.0, way, far, [0.0; 3], 0.0);
        let under = if l.shadow && at[2] < 0.01 { 0.35 + 0.65 * smooth(0.0, 0.8, s.floor(at)) } else { 1.0 };
        [0.84, 0.83, 0.81].map(|v| v * lit(at, normal) * under)
    };
    let [right, ahead, up] = s.axes();
    let mut raw = [wide as u32, high as u32].map(u32::to_le_bytes).concat();
    for i in 0..wide * high {
        let x = (((i % wide) as f32 + 0.5) / wide as f32 - 0.5) * f.width * 2.0 * half_view();
        let y = (0.5 - ((i / wide) as f32 + 0.5) / high as f32) * (f.bottom - f.top) * 2.0 * half_view();
        let way = unit(sum(ahead, 1.0, right, x, up, y));
        let hit = boxes.iter().filter(|_| l.car).filter_map(|((low, high), c)| Some((on_box(s.eye, way, *low, *high)?, c))).min_by(|a, b| a.0.0.total_cmp(&b.0.0));
        let c = match hit {
            Some(((far, normal), c)) => {
                let at = sum(s.eye, 1.0, way, far, normal, 0.01);
                let back = room(at, sum(way, 1.0, normal, -2.0 * dot(way, normal), [0.0; 3], 0.0));
                std::array::from_fn(|k| c[k] * lit(at, normal) + back[k] * l.shine)
            }
            None => room(s.eye, way),
        };
        raw.extend(c.map(|v| ((v * l.exposure).min(1.0).powf(1.0 / 2.2) * 255.0).round() as u8));
    }
    raw
}

fn photo(raw: &[u8], s: &Sight, strict: bool) -> Seen<Vec<u8>> {
    let mut d = cut(raw, frame(SCREEN), s, strict).unwrap();
    assert!(d.blank.is_none(), "{}", d.says);
    d.photos.remove(0).1
}

fn of(raw: &[u8], s: &Sight) -> Vec<u8> {
    match photo(raw, s, true) {
        Seen::Photo(p) => p,
        s => panic!("{s:?}"),
    }
}

/// `LARP_STUDIO_SHOTS=<dir>`: them to look at.
fn keep(name: &str, rgb: &[u8], w: usize) {
    let Some(dir) = std::env::var_os("LARP_STUDIO_SHOTS").map(PathBuf::from) else { return };
    let h = rgb.len() / 3 / w;
    let rgba = rgb.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
    let image = larp_ui::raster::Image { width: w as u32, height: h as u32, rgba };
    larp_ui::soft::encode_png(&image, std::fs::File::create(dir.join(name)).unwrap()).unwrap();
}

/// The four corners and the middles of the sides of a photo.
fn edges(p: &[u8]) -> Vec<[u8; 3]> {
    let at = |x: usize, y: usize| std::array::from_fn(|c| p[(y * WIDE + x) * 3 + c]);
    let (r, b) = (WIDE - 1, TALL - 1);
    vec![at(0, 0), at(r, 0), at(0, b), at(r, b), at(WIDE / 2, 0), at(WIDE / 2, b), at(0, TALL / 2), at(r, TALL / 2)]
}

/// The box of what is much darker than the paper.
fn dark(p: &[u8], under: u8) -> [usize; 4] {
    let on = |i: &usize| p[*i * 3 + 1] < under;
    (0..WIDE * TALL).filter(on).fold([WIDE, TALL, 0, 0], |b, i| {
        let (x, y) = (i % WIDE, i / WIDE);
        [b[0].min(x), b[1].min(y), b[2].max(x + 1), b[3].max(y + 1)]
    })
}

#[test]
fn the_room_is_closed_smooth_and_shows_its_face_whichever_way_one_looks() {
    let part = around();
    assert!(part.corners.len() < 65_000 && part.solids.len() == 1);
    let hit = |from: V, way: V| {
        let of = |f: &[u32; 3]| {
            let c = f.map(|i| part.corners[i as usize]);
            let (u, v, s) = (less(c[1].at, c[0].at), less(c[2].at, c[0].at), less(from, c[0].at));
            let (h, q) = (cross(way, v), cross(s, u));
            let det = dot(u, h);
            let (x, y, far) = (dot(s, h) / det, dot(way, q) / det, dot(v, q) / det);
            (far > 1e-3 && x >= -1e-3 && y >= -1e-3 && x + y <= 1.002).then(|| {
                let normal = sum(c[0].normal, 1.0 - x - y, c[1].normal, x, c[2].normal, y);
                (far, dot(cross(v, u), way) < 0.0, normal)
            })
        };
        part.faces.iter().filter_map(of).min_by(|a, b| a.0.total_cmp(&b.0))
    };
    for i in 0..500 {
        let (a, z) = (i as f32 * 0.61, (i as f32 / 250.0 - 1.0) * 0.995);
        let r = (1.0 - z * z).sqrt();
        let (from, way) = ([1.0, 2.0, 1.5], [a.cos() * r, a.sin() * r, z]);
        let (far, front, normal) = hit(from, way).unwrap_or_else(|| panic!("a hole at {way:?}"));
        assert!(front && dot(normal, way) < 0.0 && dot(normal, normal) > 0.98, "{way:?}: {far} {normal:?}");
        // From outside, where the sun is, its back.
        let out = sum(from, 1.0, way, 60.0, [0.0; 3], 0.0);
        let (back, front, _) = hit(out, way.map(|v| -v)).unwrap();
        assert!(front && back < 60.0 - far - 0.1, "{back} and {far}");
    }
    // Nothing turns by more than a few degrees from one ring to the next.
    let outline = outline();
    assert!(outline.windows(2).all(|p| p[0].1[0] * p[1].1[0] + p[0].1[1] * p[1].1[1] > 0.96));
    for c in &part.corners {
        assert!(c.uv.iter().all(|v| (0.0..1.0).contains(v)) && c.at[2] < 15.0 && (dot(c.normal, c.normal) - 1.0).abs() < 1e-3);
    }
}

#[test]
fn the_lamps_light_the_vehicle_and_what_is_behind_it_alike() {
    for back in [false, true] {
        let lamps = lamps(back, 1.0);
        assert!(lamps.len() <= seventh_house::plan::MOST_LIGHTS && lamps.len() <= 32);
        let inside = |l: &Light| {
            let at = l.at.map(|v| v as f32 / 100.0);
            at[0].hypot(at[1]) < RADIUS - 2.0 && at[2] < HIGH - 0.5
        };
        assert!(lamps.iter().all(inside));
        let lit = |at: V, normal: V| -> f32 {
            let of = |l: &Light| {
                let d = less(l.at.map(|v| v as f32 / 100.0), at);
                f32::from(l.power) * 0.2 * dot(d, normal).max(0.0) / dot(d, d).powf(1.5)
            };
            lamps.iter().map(of).sum()
        };
        // The backdrop of the photo: from the floor by the camera to the wall across from it.
        let away = towards(side(back) + 180.0);
        let behind: Vec<f32> = outline().iter().take(20).skip(1).map(|([r, z], [out, up])| {
            lit([away[0] * r, away[1] * r, *z], [away[0] * out, away[1] * out, *up])
        }).collect();
        let (low, high) = behind.iter().fold((f32::MAX, 0.0f32), |(a, b), v| (a.min(*v), b.max(*v)));
        assert!(low > 1.2 && high < low * 1.5, "{low} to {high}");
        let top = lit([0.0, 0.0, 1.5], [0.0, 0.0, 1.0]);
        assert!(top > low * 0.8 && top < high * 1.4, "{top}");
        // Its two sides that are seen are told from one another.
        let nose = towards(if back { 180.0 } else { 0.0 });
        let flank = towards(if back { 270.0 } else { 90.0 });
        let [nose, flank] = [nose, flank].map(|n| lit([n[0], n[1], 0.8], n));
        assert!(nose > flank * 1.25 && flank > 0.5, "{nose} and {flank}");
    }
    let sum = |light: f32| lamps(false, light).iter().map(|l| u32::from(l.power)).sum::<u32>();
    assert!(sum(0.4) * 2 < sum(1.0));
}

#[test]
fn every_vehicle_is_as_large_in_its_photo_seen_from_a_little_above() {
    for b in SIZES.map(|b| standing(&b)) {
        for (back, aspect) in [(false, SCREEN), (true, SCREEN), (false, 4.0 / 3.0), (true, 21.0 / 9.0), (false, 1.25)] {
            let (s, f) = (sight(1, &b, back, aspect), frame(aspect));
            assert!((f.width / (f.bottom - f.top) - 1.6).abs() < 1e-3 && f.width < aspect && f.bottom < 0.88);
            let e = s.edges(&s.bounds);
            let share = [(e[1] - e[0]) / f.width, (e[3] - e[2]) / (f.bottom - f.top)].map(|v| v / 2.0 / half_view());
            assert!((share[0].max(share[1]) - FILLS).abs() < 0.01, "{share:?} of {b:?}");
            assert!((e[0] + e[1]).abs() < 0.01 && (e[2] + e[3]).abs() < 0.01, "in the middle");
            // Over its bonnet, inside the room, on the right side.
            assert!(s.eye[2] > b.1[2] * 0.5 && s.eye[2] < b.1[2] + 2.0, "{}", s.eye[2]);
            assert!(s.eye[0].hypot(s.eye[1]) <= RADIUS - WALL_M + 0.01 && (s.eye[1] > 0.0) != back);
            let shot = s.shot([0.0; 3]);
            let (sin, cos) = shot.yaw.to_radians().sin_cos();
            assert!(dot([-sin, cos, 0.0], [s.eye[0], s.eye[1], 0.0]) < 0.0 && shot.pitch == -DOWN && shot.yaw.abs() <= 180.0);
        }
    }
}

#[test]
fn the_backdrop_comes_out_white_and_even_and_the_vehicle_keeps_its_tones() {
    let paints = [("black", [0.03; 3]), ("grey", [0.3; 3]), ("red", [0.5, 0.05, 0.04]), ("white", [0.8; 3])];
    let mut middles = Vec::new();
    for (n, (name, paint)) in paints.into_iter().enumerate() {
        let (b, back) = (standing(&SIZES[n % SIZES.len()]), n % 2 == 1);
        let s = sight(1, &b, back, SCREEN);
        // The game's own exposure differs from one to the next.
        let look = Look { paint, exposure: [0.36, 0.2, 0.3, 0.36][n], ..USUAL };
        let raw = picture(&b, &s, &lamps(back, 1.0), SCREEN, 420, &look);
        keep(&format!("{name}-raw.png"), &raw[8..], u32::from_le_bytes(raw[..4].try_into().unwrap()) as usize);
        let p = of(&raw, &s);
        keep(&format!("{name}.png"), &p, WIDE);
        assert!(edges(&p).iter().flatten().all(|v| (243..=251).contains(v)), "{name}: {:?}", edges(&p));
        let on = dark(&p, 225);
        let most = ((on[2] - on[0]) as f32 / WIDE as f32).max((on[3] - on[1]) as f32 / TALL as f32);
        assert!((0.8..0.93).contains(&most), "{name}: {most}, {on:?}");
        assert!((on[0] + on[2]).abs_diff(WIDE) < 24 && (on[1] + on[3]).abs_diff(TALL) < 40, "{name}: {on:?}");
        // The end of it that is nearest, by the light it has.
        let end = b.0[1] + (b.1[1] - b.0[1]) * if back { 0.0 } else { 1.0 };
        let [x, y] = s.see([0.0, end, b.1[2] * 0.4]);
        let whole = photo_at(&raw, &s, [x, y]);
        middles.push((name, whole));
        assert!(p.chunks_exact(3).filter(|c| c.iter().all(|v| *v == 255)).count() < WIDE * TALL / 50, "{name} is burnt");
    }
    let green = |i: usize| middles[i].1[1];
    assert!(green(0) < 110 && (110..225).contains(&green(1)) && green(3) > green(1) + 25 && green(3) < 247, "{middles:?}");
    let red = middles[2].1;
    assert!(red[0] > red[1] + 70, "{red:?}");
}

/// The colour in the photo of what is seen that way.
fn photo_at(raw: &[u8], s: &Sight, way: [f32; 2]) -> [u8; 3] {
    let f = frame(SCREEN);
    let bare = Bare::of(raw, f).unwrap();
    // As it is in the middle of the photo, whichever piece of the picture that is.
    let all = shrunk(&bare, [0.0, 0.0, 1.0, 1.0]);
    let at = [way[0] / (f.width * half_view()), -way[1] / ((f.bottom - f.top) * half_view())].map(|v| (v + 1.0) * 0.5);
    let i = (at[1] * TALL as f32) as usize * WIDE + (at[0] * WIDE as f32) as usize;
    let wanted = all[i];
    let wall = all[WIDE * 3 + 3];
    let p = of(raw, s);
    let near = |c: &&[u8]| (0..3).map(|k| (light(f32::from(c[k])) - (wanted[k] / wall[k]).powf(DEEP)).abs()).sum::<f32>();
    let c = p.chunks_exact(3).min_by(|a, b| near(a).total_cmp(&near(b))).unwrap();
    [c[0], c[1], c[2]]
}

#[test]
fn a_shadow_is_under_it_once_whoever_draws_it() {
    let b = standing(&SIZES[2]);
    let s = sight(1, &b, false, SCREEN);
    for shadow in [false, true] {
        let raw = picture(&b, &s, &lamps(false, 1.0), SCREEN, 420, &Look { shadow, ..USUAL });
        let d = cut(&raw, frame(SCREEN), &s, true).unwrap();
        assert_eq!(d.says.contains("a shadow of ours"), !shadow, "{}", d.says);
        let Seen::Photo(p) = &d.photos[0].1 else { panic!() };
        keep(&format!("shadow-{shadow}.png"), p, WIDE);
        let floor: Vec<u8> = (TALL * 3 / 5..TALL).flat_map(|y| (0..WIDE).map(move |x| y * WIDE + x)).map(|i| p[i * 3 + 1]).collect();
        let soft = floor.iter().filter(|v| (190..240).contains(*v)).count();
        assert!(soft > 600, "{soft} points of a shadow");
        assert!(edges(p).iter().flatten().all(|v| *v > 240));
    }
}

#[test]
fn a_picture_without_light_or_vehicle_or_too_bright_is_no_photo() {
    let b = standing(&SIZES[2]);
    let s = sight(9, &b, false, SCREEN);
    let lit = lamps(false, 1.0);
    let take = |l: Look| cut(&picture(&b, &s, &lit, SCREEN, 200, &l), frame(SCREEN), &s, true).unwrap();
    assert!(take(Look { exposure: 0.0, ..USUAL }).blank.unwrap().contains("noire"));
    assert!(take(Look { car: false, ..USUAL }).blank.unwrap().contains("ne se voit pas"));
    let white = || Look { paint: [0.85; 3], exposure: 1.6, ..USUAL };
    let d = take(white());
    assert_eq!(d.photos, [(9, Seen::Burnt)], "{}", d.says);
    // The last time it is kept as it is.
    let raw = picture(&b, &s, &lit, SCREEN, 200, &white());
    assert!(matches!(photo(&raw, &s, false), Seen::Photo(_)));
    assert!(cut(&raw[..90], frame(SCREEN), &s, true).is_err());
    // And as it goes to the server.
    let raw = picture(&b, &s, &lit, SCREEN, 300, &USUAL);
    let Seen::Photo(jpeg) = develop(&raw, frame(SCREEN), &s, true).unwrap().photos.remove(0).1 else { panic!() };
    assert!(jpeg.starts_with(&[0xFF, 0xD8]) && jpeg.len() <= MOST_PICTURE && jpeg.len() > 2_000, "{}", jpeg.len());
}
