//! What stands in an open fridge, as it is: bottles in its door, the rest on its shelves. Of each
//! food a few pieces at most, one sees that there is some.

use super::kitchen::{FRIDGE, INSIDE, SHELVES, ball};
use super::mesh::{Mesh, NORTH, UNDER, ring};
use super::paint::Mat;
use crate::food::{Food, Look};

/// Of one food.
const SEEN: u32 = 3;
/// Side by side on a shelf, and along one of the door's.
const BAYS: usize = 4;
const BOTTLES: usize = 6;
/// The shelves of the door, as [`super::kitchen::door_shelves`] has them.
const DOOR: [f64; 3] = [85.0, 121.0, 153.0];

/// On the shelves, around the fridge's own point; and in its door, around its hinge.
pub fn stock(foods: &[(Food, u32)]) -> [Mesh; 2] {
    let (mut body, mut door) = (Mesh::default(), Mesh::default());
    let (drinks, rest): (Vec<_>, Vec<_>) = foods.iter().filter(|f| f.1 > 0).partition(|f| f.0.drink);
    let mut bottles = drinks.iter().flat_map(|(f, n)| (0..(*n).min(SEEN)).map(move |_| f.look));
    let wide = FRIDGE[0] * 2.0;
    for z in DOOR {
        for (i, look) in bottles.by_ref().take(BOTTLES).enumerate() {
            piece(&mut door, look, [-wide + 12.8 + i as f64 * 8.9, 4.6, z]);
        }
    }
    let [low, high] = INSIDE;
    let bay = (high[0] - low[0]) / BAYS as f64;
    // From the height of the eyes down.
    for (k, (f, n)) in rest.iter().take(BAYS * SHELVES.len()).enumerate() {
        let shelf = [2, 1, 3, 0][k / BAYS];
        let x = low[0] + bay * ((k % BAYS) as f64 + 0.5);
        for i in 0..(*n).min(SEEN) {
            let (y, z) = if flat(f.look) { (-9.0, f64::from(i) * tall(f.look)) } else { (-15.0 + f64::from(i) * 15.0, 0.0) };
            piece(&mut body, f.look, [x, y, SHELVES[shelf] + 0.1 + z]);
        }
    }
    [body, door]
}

/// Piled up, where others stand one behind the other.
fn flat(look: Look) -> bool {
    matches!(look, Look::Pizza | Look::Eggs | Look::Ready)
}

fn tall(look: Look) -> f64 {
    match look {
        Look::Eggs => 7.5,
        Look::Ready => 6.0,
        _ => 4.0,
    }
}

fn piece(m: &mut Mesh, look: Look, [x, y, z]: [f64; 3]) {
    let up = |r: &[(f64, f64)]| r.iter().map(|(r, h)| (*r, z + h)).collect::<Vec<_>>();
    let cube = |m: &mut Mesh, mat, a: [f64; 3], b: [f64; 3]| m.cube_but(mat, [x + a[0], y + a[1], z + a[2]], [x + b[0], y + b[1], z + b[2]], UNDER);
    let bottle = |m: &mut Mesh, glass, label, cap| {
        m.lathe(glass, [x, y], &up(&[(3.2, 0.0), (3.4, 1.0), (3.4, 15.0), (1.4, 20.0), (1.4, 22.0)]), 10);
        m.lathe(label, [x, y], &up(&[(3.5, 6.0), (3.5, 12.0)]), 10);
        m.lathe(cap, [x, y], &up(&[(1.6, 21.5), (1.6, 23.5), (0.0, 23.6)]), 8);
    };
    let carton = |m: &mut Mesh, side, band| {
        cube(m, side, [-3.5, -3.5, 0.0], [3.5, 3.5, 17.0]);
        cube(m, band, [-3.6, -3.6, 4.0], [3.6, 3.6, 10.0]);
        // Its roof.
        let (a, b, top) = (z + 17.0, z + 20.5, [x, y]);
        for s in [-1.0, 1.0] {
            m.sheet(side, [[x - 3.5, y + s * 3.5, a], [x + 3.5, y + s * 3.5, a], [top[0] + 3.5, top[1], b], [top[0] - 3.5, top[1], b]]);
        }
    };
    match look {
        Look::Water => bottle(m, Mat::Frost, Mat::Blue, Mat::Blue),
        Look::Soda => bottle(m, Mat::Shadow, Mat::Red, Mat::Red),
        Look::Juice => carton(m, Mat::Orange, Mat::LeafLight),
        Look::Milk => carton(m, Mat::Milk, Mat::Blue),
        Look::Can => m.lathe(Mat::Silver, [x, y], &up(&[(2.6, 0.0), (3.1, 0.8), (3.1, 11.0), (2.6, 12.0), (0.0, 12.0)]), 10),
        Look::Apple => {
            for (dx, dy, mat) in [(-3.6, -2.0, Mat::Red), (3.4, -1.0, Mat::Red), (0.0, 4.0, Mat::LeafLight)] {
                ball(m, mat, [x + dx, y + dy, z + 3.4], 3.4);
            }
        }
        Look::Sandwich => {
            // Half of one, on its side: bread, what is in it, bread.
            for (k, mat) in [Mat::Bread, Mat::Leaf, Mat::Meat, Mat::Yellow, Mat::Bread].into_iter().enumerate() {
                let (a, b) = ([0.0, 2.2, 2.8, 3.6, 4.2][k], [2.2, 2.8, 3.6, 4.2, 6.4][k]);
                let over = if k == 0 || k == 4 { 0.0 } else { 0.4 };
                cube(m, mat, [-5.5 - over, -5.5 - over, a], [5.5 + over, 5.5, b]);
            }
        }
        Look::Pizza => {
            cube(m, Mat::Card, [-7.3, -12.0, 0.0], [7.3, 12.0, 3.6]);
            cube(m, Mat::Red, [-4.0, -12.1, 0.8], [4.0, -11.9, 2.8]);
        }
        Look::Salad => {
            bowl(m, Mat::Frost, [x, y, z]);
            for (k, mat) in [Mat::Leaf, Mat::LeafLight, Mat::Red, Mat::Leaf, Mat::LeafLight].into_iter().enumerate() {
                let (s, c) = (k as f64 * 1.3).sin_cos();
                ball(m, mat, [x + 3.0 * s, y + 3.0 * c, z + 6.0], 2.4);
            }
        }
        Look::Yoghurt => {
            m.lathe(Mat::Milk, [x, y], &up(&[(2.7, 0.0), (3.5, 7.0)]), 12);
            m.lathe(Mat::Silver, [x, y], &up(&[(3.7, 7.0), (3.7, 7.4), (0.0, 7.5)]), 12);
            m.lathe(Mat::Pink, [x, y], &up(&[(3.1, 2.4), (3.4, 5.2)]), 12);
        }
        Look::Eggs => {
            m.bevel(Mat::Card, [x - 7.0, y - 10.0, z], [x + 7.0, y + 10.0, z + 7.0], 1.4);
            cube(m, Mat::Yellow, [-4.0, -10.1, 2.0], [4.0, -9.9, 5.0]);
        }
        Look::Cheese => {
            // A wedge, its point to the front.
            let (a, b, c) = ([x, y - 7.0], [x + 5.5, y + 5.0], [x - 5.5, y + 5.0]);
            let at = |p: [f64; 2], h: f64| [p[0], p[1], z + h];
            for (p, q) in [(a, b), (b, c), (c, a)] {
                m.sheet(Mat::Yellow, [at(p, 0.0), at(q, 0.0), at(q, 5.5), at(p, 5.5)]);
            }
            m.cap(Mat::Yellow, &[at(a, 5.5), at(b, 5.5), at(c, 5.5)], [0.0, 0.0, 1.0]);
        }
        Look::Ready => {
            cube(m, Mat::PotBlack, [-7.0, -10.0, 0.0], [7.0, 10.0, 4.4]);
            cube(m, Mat::Orange, [-6.2, -9.2, 4.4], [6.2, 9.2, 5.2]);
        }
        Look::Dish => {
            bowl(m, Mat::PotWhite, [x, y, z]);
            for (k, mat) in [Mat::Orange, Mat::Meat, Mat::Yellow, Mat::Leaf].into_iter().enumerate() {
                let (s, c) = (k as f64 * 1.6).sin_cos();
                ball(m, mat, [x + 2.8 * s, y + 2.8 * c, z + 5.6], 2.6);
            }
        }
        Look::Pack => {
            cube(m, Mat::Blue, [-5.0, -3.0, 0.0], [5.0, 3.0, 13.0]);
            m.cube_but(Mat::Yellow, [x - 3.4, y - 3.1, z + 4.0], [x + 3.4, y - 2.9, z + 9.0], UNDER | NORTH);
        }
    }
}

fn bowl(m: &mut Mesh, mat: Mat, [x, y, z]: [f64; 3]) {
    let at = |r: f64, h: f64| ring(r, r, z + h).by(x, y);
    m.rings(mat, &[at(3.0, 0.0), at(4.0, 0.6), at(7.0, 6.0), at(6.6, 6.0), at(3.6, 3.0), at(0.0, 3.0)], 2.0, 12);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::food::{self, FOODS};
    use crate::made::MOST_FACES;

    #[test]
    fn what_a_fridge_holds_stands_in_it_and_is_never_too_much_to_draw() {
        let all: Vec<(Food, u32)> = FOODS.iter().map(|f| (*f, 60)).chain((0..40).map(|i| (food::other(1000 + i, if i % 2 == 0 { "Soda" } else { "Pain" }), 9))).collect();
        for foods in [&all[..], &all[..13], &all[13..]] {
            let [body, door] = stock(foods);
            assert!(!body.faces.is_empty() && !door.faces.is_empty());
            assert!(body.faces.len() < 2 * MOST_FACES && door.faces.len() < MOST_FACES, "{} {}", body.faces.len(), door.faces.len());
            let [low, high] = body.bounds();
            assert!((0..3).all(|k| low[k] >= INSIDE[0][k] - 0.1 && high[k] <= INSIDE[1][k] + 0.1), "{low:?} {high:?}");
            // Shut, what is in the door does not touch what is on the shelves.
            let [low, high] = door.bounds();
            assert!(low[0] >= -62.5 && high[0] <= -7.5 && low[1] >= 0.0 && high[1] < 9.0, "{low:?} {high:?}");
        }
        let [none, no] = stock(&[(FOODS[0], 0)]);
        assert!(none.faces.is_empty() && no.faces.is_empty());
        // One more apple is seen, a fourth is not.
        let count = |n| stock(&[(FOODS[4], n)])[0].faces.len();
        assert!(count(1) < count(2) && count(3) == count(4));
    }
}
