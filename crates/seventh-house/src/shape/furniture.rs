//! Furniture of ours ([`crate::made`]) put among the walls: all of a storey's goes in one part.

use super::{Build, Corner, MOST_CORNERS, Skin, Solid};
use crate::made::{self, paint};
use crate::plan::Item;

/// Parts of a home that its furniture may fill: what comes after is left out, for the walls are
/// what one stands on. More than a hundred of the largest plants.
const MOST_PARTS: usize = 16;
/// What hangs from a ceiling, in centimetres over the floor.
const HANGS: i32 = 120;

/// `solids`: where the boxes go, if one is to bump into it. `high`: only what hangs is seen.
pub(super) fn draw(b: &mut Build, items: &[Item], solids: Option<&mut Vec<Solid>>, high: bool) {
    let ours = || items.iter().filter_map(|i| Some((i, made::mesh(i.model)?)));
    for (item, mesh) in ours().filter(|(i, _)| !high || i.at[2] >= HANGS) {
        let (s, c) = f64::from(item.turn).to_radians().sin_cos();
        let spin = |p: [f64; 3]| [p[0] * c - p[1] * s, p[0] * s + p[1] * c, p[2]];
        let base = b.base;
        let put = |p: [f64; 3]| {
            let p = spin(p);
            [p[0] + f64::from(item.at[0]), p[1] + f64::from(item.at[1]), p[2] + f64::from(item.at[2]) + base].map(|v| (v * 0.01) as f32)
        };
        b.furniture += mesh.faces.len() * 4;
        if b.furniture > MOST_PARTS * MOST_CORNERS {
            return;
        }
        for f in &mesh.faces {
            // Under the storey one is on, all is grey.
            let (skin, uv) = match b.grey {
                true => (Skin::Grey(f.mat.tone()), [[0.5; 2]; 4]),
                false => (Skin::Made, paint::place(f)),
            };
            let part = b.part(skin, 4);
            let first = part.corners.len() as u32;
            let n = if f.is_triangle() { 3 } else { 4 };
            for k in 0..n {
                part.corners.push(Corner { at: put(f.at[k]), normal: spin(f.normal[k]).map(|v| v as f32), uv: uv[k] });
            }
            part.faces.push([first, first + 2, first + 1]);
            if n == 4 {
                part.faces.push([first, first + 3, first + 2]);
            }
        }
    }
    let Some(solids) = solids else { return };
    for (item, mesh) in ours() {
        let turn = f64::from(item.turn).to_radians();
        let (s, c) = turn.sin_cos();
        for [low, high] in &mesh.boxes {
            let [x, y, z] = [0, 1, 2].map(|i| (low[i] + high[i]) * 0.5);
            let at = [x * c - y * s + f64::from(item.at[0]), x * s + y * c + f64::from(item.at[1]), z + f64::from(item.at[2]) + b.base];
            solids.push(Solid {
                centre: at.map(|v| (v * 0.01) as f32),
                half: [0, 1, 2].map(|i| ((high[i] - low[i]) * 0.005) as f32),
                turn: turn as f32,
                tilt: 0.0,
            });
        }
    }
}

/// One object alone, around its own point: what moves by itself.
pub fn alone(mesh: &made::Mesh) -> super::Part {
    let mut part = super::Part::new(Skin::Made);
    for f in &mesh.faces {
        let uv = paint::place(f);
        let first = part.corners.len() as u32;
        part.corners.extend((0..4).map(|k| Corner { at: f.at[k].map(|v| (v * 0.01) as f32), normal: f.normal[k].map(|v| v as f32), uv: uv[k] }));
        part.faces.push([first, first + 2, first + 1]);
        if !f.is_triangle() {
            part.faces.push([first, first + 3, first + 2]);
        }
    }
    part
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue;
    use crate::plan::Plan;
    use crate::shape::{MOST_SOLIDS, build, build_on, build_under};

    fn ours() -> impl Iterator<Item = &'static catalogue::Object> {
        catalogue::all().iter().filter(|o| made::is_ours(o.key))
    }

    fn with(items: Vec<Item>) -> Plan {
        Plan { items, ..Default::default() }
    }

    #[test]
    fn all_of_it_is_one_part_of_a_home() {
        let bare = build(&with(vec![])).parts.len();
        let all: Vec<Item> = ours().enumerate().map(|(i, o)| Item { model: o.key, at: [i as i32 % 8 * 50 - 200, i as i32 / 8 * 40 - 150, 0], turn: i as i32 * 17 % 360 }).collect();
        assert!(all.len() > 50);
        let s = build(&with(all.clone()));
        assert_eq!(s.parts.iter().filter(|p| p.skin == Skin::Made).count(), 1 + all.iter().map(|i| made::mesh(i.model).unwrap().faces.len() * 4).sum::<usize>() / MOST_CORNERS);
        assert!(s.parts.len() <= bare + 3);
        for p in &s.parts {
            assert!(p.corners.len() <= MOST_CORNERS && p.solids.len() <= MOST_SOLIDS);
            assert!(p.faces.iter().flatten().all(|&i| (i as usize) < p.corners.len()));
        }
    }

    #[test]
    fn an_object_stands_where_its_item_is_and_turned_as_it_is() {
        let fridge = Item { model: made::FRIDGE, at: [100, -50, 20], turn: 90 };
        let s = build(&with(vec![fridge]));
        let part = s.parts.iter().find(|p| p.skin == Skin::Made).unwrap();
        let (low, high) = part.bounds();
        // Its front looks to the south: turned a quarter to the left, to the east.
        assert!((high[2] - low[2] - 1.9).abs() < 0.02 && (low[2] - 0.2).abs() < 0.01, "{low:?} {high:?}");
        assert!((high[1] - low[1] - 0.7).abs() < 0.02 && high[0] > 1.34 && (low[0] - 0.66).abs() < 0.01, "{low:?} {high:?}");
        let before = build(&with(vec![])).parts.iter().map(|p| p.solids.len()).sum::<usize>();
        assert_eq!(s.parts.iter().map(|p| p.solids.len()).sum::<usize>(), before + 1);
        // Everything turns clockwise for who has its normal towards them.
        for f in &part.faces {
            let [a, b, c] = f.map(|i| part.corners[i as usize]);
            let d = |p: [f32; 3], q: [f32; 3]| [0, 1, 2].map(|k| f64::from(p[k] - q[k]));
            let n = crate::made::mesh::cross(d(b.at, a.at), d(c.at, a.at));
            assert!(crate::made::mesh::dot(n, a.normal.map(f64::from)) < 1e-9, "{a:?}");
        }
    }

    #[test]
    fn an_editor_bumps_into_none_and_under_its_storey_all_is_grey() {
        let mut p = with(vec![Item { model: made::FRIDGE, at: [0, 0, 0], turn: 0 }]);
        let count = |s: &crate::shape::Shape| s.parts.iter().map(|p| p.solids.len()).sum::<usize>();
        let bare = count(&build_on(&with(vec![]), None, &[], true));
        assert_eq!(count(&build_on(&p, None, &[], true)), bare);
        p.above.push(Plan::default().into());
        let up = build_on(&p, Some(1), &[], true);
        assert!(up.parts.iter().all(|p| p.skin != Skin::Made) && up.parts.iter().any(|p| matches!(p.skin, Skin::Grey(_))));
        assert!(build_under(&p, 0, &[]).parts.iter().all(|p| p.skin != Skin::Made), "from under the floor nothing that stands is seen");
    }

    #[test]
    fn a_home_full_of_the_largest_still_has_its_walls() {
        let most = ours().max_by_key(|o| made::mesh(o.key).unwrap().faces.len()).unwrap();
        let s = build(&with((0..300).map(|i| Item { model: most.key, at: [i, 0, 0], turn: 0 }).collect()));
        assert!(s.parts.len() < 40, "{}", s.parts.len());
        assert!(s.parts.iter().any(|p| matches!(p.skin, Skin::Finish(_))));
    }
}
