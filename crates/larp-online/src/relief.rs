//! The map of the character menu, drawn from the land itself: the coarse height the game knows of
//! its whole map without loading any of it (`GET_APPROX_HEIGHT_FOR_POINT`, found by FasterMP,
//! GPL-3.0) is read on a grid, a little each frame, and drawn as a coast and its high ground.

use std::time::{Duration, Instant};

/// The corner in the south-west, and how far apart the points of the grid are.
pub const WEST: f32 = -9_300.0;
pub const SOUTH: f32 = -8_300.0;
pub const STEP_M: f32 = 100.0;
pub const COLUMNS: usize = 146;
pub const LINES: usize = 176;
/// Open sea reads 2.55 and heights go by steps of 2.77.
const SHORE: f32 = 3.9;
/// Hills, and the towers of the city.
const HIGH: f32 = 22.0;
/// Of a frame, and how many points are read between two looks at the clock.
const READING: Duration = Duration::from_micros(700);
const AT_ONCE: usize = 32;
/// Lines drawn for one of the grid.
const FINE: usize = 3;
/// No more than this is drawn of one height, whatever is read.
const MOST: usize = 5_000;

/// What is drawn, in metres: runs of land from west to east, each `y` the middle of a line of
/// [`LINE_M`], and the pieces of the coast.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawing {
    pub land: Vec<[f32; 3]>,
    pub high: Vec<[f32; 3]>,
    pub coast: Vec<[f32; 4]>,
}

pub const LINE_M: f32 = STEP_M / FINE as f32;

#[derive(Debug, Default)]
pub struct Relief {
    /// From the north, line by line.
    heights: Vec<f32>,
    /// Of the lines read so far.
    drawn: usize,
    pub drawing: std::sync::Arc<Drawing>,
}

impl Relief {
    pub fn is_whole(&self) -> bool {
        self.heights.len() == COLUMNS * LINES
    }

    /// Reads on for a part of a frame.
    pub fn step(&mut self, read: impl FnMut(f32, f32) -> Option<f32>) {
        let from = Instant::now();
        self.read(read, || from.elapsed() < READING);
    }

    fn read(&mut self, mut read: impl FnMut(f32, f32) -> Option<f32>, mut time: impl FnMut() -> bool) {
        while !self.is_whole() && time() {
            for _ in 0..AT_ONCE.min(COLUMNS * LINES - self.heights.len()) {
                let (x, y) = point(self.heights.len() % COLUMNS, self.heights.len() / COLUMNS);
                let h = read(x, y).filter(|h| h.is_finite());
                self.heights.push(h.unwrap_or(0.0));
            }
        }
        let lines = self.heights.len() / COLUMNS;
        if lines > self.drawn && (lines == LINES || lines >= self.drawn + 8) {
            self.drawn = lines;
            self.drawing = std::sync::Arc::new(draw(&self.heights[..lines * COLUMNS]));
        }
    }
}

fn point(column: usize, line: usize) -> (f32, f32) {
    (WEST + column as f32 * STEP_M, SOUTH + (LINES - 1 - line) as f32 * STEP_M)
}

fn draw(heights: &[f32]) -> Drawing {
    let lines = heights.len() / COLUMNS;
    let mut d = Drawing::default();
    let mut row = vec![0.0; COLUMNS];
    for line in 0..lines.saturating_sub(1) {
        let (above, below) = (&heights[line * COLUMNS..][..COLUMNS], &heights[(line + 1) * COLUMNS..][..COLUMNS]);
        for fine in 0..FINE {
            let t = (fine as f32 + 0.5) / FINE as f32;
            for (r, (a, b)) in row.iter_mut().zip(above.iter().zip(below)) {
                *r = a + (b - a) * t;
            }
            let y = point(0, line).1 - t * STEP_M;
            runs(&row, SHORE, y, &mut d.land);
            runs(&row, HIGH, y, &mut d.high);
        }
        for c in 0..COLUMNS - 1 {
            coast([above[c], above[c + 1], below[c + 1], below[c]], c, line, &mut d.coast);
        }
    }
    d
}

/// Where the line between two heights passes `level`, 0 to 1.
fn pass(a: f32, b: f32, level: f32) -> f32 {
    ((level - a) / (b - a)).clamp(0.0, 1.0)
}

fn runs(row: &[f32], level: f32, y: f32, out: &mut Vec<[f32; 3]>) {
    let x = |c: f32| WEST + c * STEP_M;
    let mut from = (row[0] > level).then_some(0.0);
    for c in 1..=row.len() {
        let over = row.get(c).is_some_and(|h| *h > level);
        match from {
            None if over => from = Some((c - 1) as f32 + pass(row[c - 1], row[c], level)),
            Some(a) if !over => {
                let b = (c - 1) as f32 + row.get(c).map_or(0.0, |h| pass(row[c - 1], *h, level));
                if out.len() < MOST {
                    out.push([x(a), x(b), y]);
                }
                from = None;
            }
            _ => {}
        }
    }
}

/// The shore through a square of the grid, whose corners go round from the north-west.
fn coast(h: [f32; 4], column: usize, line: usize, out: &mut Vec<[f32; 4]>) {
    let (x, y) = point(column, line);
    let corners = [(x, y), (x + STEP_M, y), (x + STEP_M, y - STEP_M), (x, y - STEP_M)];
    let mut on = [(0.0, 0.0); 4];
    let mut n = 0;
    for i in 0..4 {
        let j = (i + 1) % 4;
        if (h[i] > SHORE) != (h[j] > SHORE) {
            let t = pass(h[i], h[j], SHORE);
            let (a, b) = (corners[i], corners[j]);
            on[n] = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            n += 1;
        }
    }
    for p in on[..n].chunks_exact(2) {
        if out.len() < MOST {
            out.push([p[0].0, p[0].1, p[1].0, p[1].1]);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A long island with a hill and a lake, and a small one beside it, for the pictures.
    pub(crate) fn island(x: f32, y: f32) -> Option<f32> {
        let bend = 900.0 * (y / 2_300.0).sin() + 500.0 * (y / 800.0).cos();
        let half = 3_800.0 - 0.000_045 * y * y;
        let off = (x + 1_900.0 + bend).abs();
        let hill = 60.0 - (x + 1_000.0).hypot(y + 900.0) / 25.0;
        let lake = (x + 3_400.0).hypot(y - 2_300.0) < 900.0;
        let small = (x + 6_500.0).hypot(y + 6_200.0) < 700.0;
        Some(if lake { 2.55 } else if off < half || small { hill.max(5.3) } else { 2.55 })
    }

    pub(crate) fn whole() -> Relief {
        let mut r = Relief::default();
        r.read(island, || true);
        r
    }

    #[test]
    fn the_land_is_read_a_little_at_a_time_and_drawn_where_it_is() {
        let mut r = Relief::default();
        let (mut asked, mut frames) = (0, 0);
        while !r.is_whole() {
            let mut left = 5;
            r.read(
                |x, y| {
                    asked += 1;
                    island(x, y)
                },
                || {
                    left -= 1;
                    left > 0
                },
            );
            frames += 1;
            assert!(frames < 1_000);
        }
        assert_eq!(asked, COLUMNS * LINES, "each point once");
        assert!(frames > 100);
        assert_eq!(r.drawing, whole().drawing, "the same however it was read");
        let d = &r.drawing;
        let on = |runs: &[[f32; 3]], x: f32, y: f32| runs.iter().any(|r| (r[2] - y).abs() <= LINE_M * 0.51 && r[0] <= x && x <= r[1]);
        assert!(on(&d.land, -1_000.0, -900.0) && on(&d.high, -1_000.0, -900.0));
        assert!(!on(&d.land, -3_400.0, 2_300.0), "the lake");
        assert!(!on(&d.land, 5_000.0, 0.0) && on(&d.land, -6_500.0, -6_200.0));
        assert!(!d.coast.is_empty() && d.land.len() < MOST && d.coast.len() < MOST);
        // Every piece of the coast is short: within one square.
        assert!(d.coast.iter().all(|s| (s[0] - s[2]).hypot(s[1] - s[3]) <= STEP_M * 1.5));
    }

    #[test]
    fn a_game_that_tells_no_height_leaves_an_empty_sea() {
        let mut r = Relief::default();
        r.read(|x, _| if x > 0.0 { None } else { Some(-302.0) }, || true);
        assert!(r.is_whole() && *r.drawing == Drawing::default());
    }

    #[test]
    fn broken_ground_is_never_more_than_can_be_drawn() {
        let mut r = Relief::default();
        r.read(|x, y| Some(if ((x / STEP_M) as i32 + (y / STEP_M) as i32) % 2 == 0 { 40.0 } else { 0.0 }), || true);
        let d = &r.drawing;
        assert!(d.land.len() + d.high.len() + d.coast.len() <= 3 * MOST);
    }
}
