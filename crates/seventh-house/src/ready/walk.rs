//! Whether a body gets everywhere on a floor: through every door, to the stairs, to the storage and
//! to all that one sits on, lies on or uses.

use super::Rect;

/// Half of what a passage must have: with less than 90 cm between two pieces, the game's characters
/// get stuck.
pub(super) const HALF: i32 = 45;
const STEP: i32 = 5;
/// What one uses is within reach of someone who stands so far from it.
const REACH: i32 = HALF + 15;

/// The floor of a storey as squares, and what must be reached on it.
pub(super) struct Walk {
    low: [i32; 2],
    size: [usize; 2],
    shut: Vec<bool>,
    from: [i32; 2],
    to: Vec<[i32; 2]>,
}

/// A piece that stands on the floor: its place in the list, what it takes, and whether one uses it.
pub(super) struct Block {
    pub(super) piece: usize,
    pub(super) rect: Rect,
    pub(super) used: bool,
}

impl Walk {
    /// `solid`: walls, stairs and holes. `from`: where one comes in.
    pub(super) fn new(all: Rect, solid: &[Rect], from: [i32; 2], to: Vec<[i32; 2]>) -> Walk {
        let size = [0, 1].map(|i| ((all.high[i] - all.low[i]) / STEP + 1).max(1) as usize);
        let mut w = Walk { low: all.low, size, shut: vec![false; size[0] * size[1]], from, to };
        let mut shut = std::mem::take(&mut w.shut);
        solid.iter().for_each(|r| w.close(&mut shut, r));
        w.shut = shut;
        w
    }

    fn around(&self, r: &Rect, by: i32) -> [std::ops::Range<usize>; 2] {
        [0, 1].map(|i| {
            let cell = |v: i32| ((v - self.low[i]) / STEP).clamp(0, self.size[i] as i32) as usize;
            cell(r.low[i] - by)..(cell(r.high[i] + by) + 1).min(self.size[i])
        })
    }

    /// The square of how far a cell is from a rectangle.
    fn away(&self, r: &Rect, x: usize, y: usize) -> i32 {
        let off = |i: usize, c: usize| {
            let v = self.low[i] + c as i32 * STEP;
            (r.low[i] - v).max(v - r.high[i]).max(0)
        };
        off(0, x).pow(2) + off(1, y).pow(2)
    }

    /// No one's middle comes nearer to it than [`HALF`].
    fn close(&self, shut: &mut [bool], r: &Rect) {
        let [xs, ys] = self.around(r, HALF);
        for y in ys {
            for x in xs.clone() {
                if self.away(r, x, y) < HALF * HALF {
                    shut[y * self.size[0] + x] = true;
                }
            }
        }
    }

    /// Where one gets to with these pieces there.
    fn reached(&self, blocks: &[&Block]) -> Vec<bool> {
        let mut shut = self.shut.clone();
        blocks.iter().for_each(|b| self.close(&mut shut, &b.rect));
        let [wide, high] = self.size;
        let mut seen = vec![false; shut.len()];
        let mut next: Vec<usize> = self.at(self.from).filter(|c| !shut[*c]).into_iter().collect();
        while let Some(c) = next.pop() {
            if std::mem::replace(&mut seen[c], true) {
                continue;
            }
            let (x, y) = (c % wide, c / wide);
            let beside = [(x > 0, c.wrapping_sub(1)), (x + 1 < wide, c + 1), (y > 0, c.wrapping_sub(wide)), (y + 1 < high, c + wide)];
            next.extend(beside.into_iter().filter(|&(there, n)| there && !shut[n] && !seen[n]).map(|b| b.1));
        }
        seen
    }

    fn at(&self, p: [i32; 2]) -> Option<usize> {
        let [x, y] = [0, 1].map(|i| (p[i] - self.low[i] + STEP / 2) / STEP);
        ((0..self.size[0] as i32).contains(&x) && (0..self.size[1] as i32).contains(&y)).then(|| y as usize * self.size[0] + x as usize)
    }

    /// Of the pieces before `n`, whether they leave the way free to everything.
    fn free(&self, blocks: &[Block], n: usize) -> bool {
        let there: Vec<&Block> = blocks.iter().filter(|b| b.piece < n).collect();
        let seen = self.reached(&there);
        let near = |b: &&Block| {
            let [xs, ys] = self.around(&b.rect, REACH);
            ys.into_iter().any(|y| xs.clone().any(|x| seen[y * self.size[0] + x] && self.away(&b.rect, x, y) <= REACH * REACH))
        };
        self.to.iter().all(|p| self.at(*p).is_some_and(|c| seen[c])) && there.iter().filter(|b| b.used).all(near)
    }

    /// The first piece that is in the way, `most` being how many there are in the list.
    pub(super) fn in_the_way(&self, blocks: &[Block], most: usize) -> Option<usize> {
        if self.free(blocks, most) {
            return None;
        }
        // More pieces never leave more room, so what goes wrong first is found by halves.
        let (mut good, mut bad) = (0, most);
        while good + 1 < bad {
            let middle = (good + bad) / 2;
            if self.free(blocks, middle) {
                good = middle;
            } else {
                bad = middle;
            }
        }
        Some(bad - 1)
    }

    /// Without any furniture, what one does not get to.
    #[cfg(test)]
    pub(super) fn lost(&self) -> Vec<[i32; 2]> {
        let seen = self.reached(&[]);
        self.to.iter().filter(|p| !self.at(**p).is_some_and(|c| seen[c])).copied().collect()
    }
}
