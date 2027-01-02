//! Where the seats of an object really are. Its size says little of that: a sofa's back can take a
//! tenth of its depth or half of it. So the object itself is felt in the game, by lines cast down
//! on it all over, then from its front to its back: the heights they end at show the cushion, the
//! face of the back, the arms, and the other side of a sofa with a corner.
//!
//! No game here: [`Scan::next`] says which line to cast and [`Scan::take`] is told what it hit, both
//! from the object's own point and not turned, in centimetres.

use super::{own, sofa, Held, Known, Room, Sort, Spot, BEFORE_BACK, BENCH, BENCH_NO_BACK, LOW, STOOL, THIGH};
use super::{named, sort, Does, Move};
use crate::edit::Size;

/// Lines without a hit after which nothing is there to be felt.
const VAIN: usize = 160;
/// What is as high as the seat, give or take a cushion's form.
const FLAT: f32 = 8.0;
/// A back is this much higher than the seat at least; that of the other side of a corner more, or
/// it would be an arm.
const BACK: f32 = 14.0;
const HIGH_BACK: f32 = 24.0;
/// The room one takes on a seat, and the least of it.
const SEAT: f32 = 65.0;
const NARROW: f32 = 46.0;

/// A line to cast.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub from: [f32; 3],
    pub to: [f32; 3],
}

/// What was found of an object.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// Its places from its own point, as [`super::stand`] takes them.
    pub spots: Vec<Spot>,
    /// Lines cast, and how many of them hit it.
    pub cast: usize,
    pub hits: usize,
    /// For the log: how high it is from its front to its back, through its first place.
    pub profile: Vec<i32>,
}

/// Which way a side of it is sat on.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Way {
    /// As an object looks, its back at the high y.
    Front,
    /// The back at the high x, and at the low one.
    Left,
    Right,
}

impl Way {
    fn turn(self) -> i32 {
        match self {
            Way::Front => 0,
            Way::Left => -90,
            Way::Right => 90,
        }
    }

    /// From along the seat and toward its back.
    fn point(self, u: f32, v: f32) -> [f32; 2] {
        match self {
            Way::Front => [u, v],
            Way::Left => [v, u],
            Way::Right => [-v, u],
        }
    }
}

/// How the places of an object are looked for.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Look {
    /// One in its middle.
    One,
    /// Side by side, so many if the name says so; whether it can have another side.
    Row { n: Option<i32>, corner: bool },
    /// Where the guess has them, only how high that is; whether a headboard is behind.
    Under { head: bool },
}

/// The seat through one line along its depth.
#[derive(Debug, Clone, Copy)]
struct Col {
    u: f32,
    front: f32,
    end: f32,
    /// Where the back begins, and its top.
    back: Option<f32>,
    top: f32,
}

#[derive(Debug, Clone, Copy)]
struct Seat {
    way: Way,
    u: f32,
    /// Over the lowest point, as all heights here.
    high: f32,
    front: f32,
    end: f32,
    back: Option<f32>,
    top: f32,
    moves: &'static [Move],
}

impl Seat {
    /// How far back the hips are.
    fn hips(&self) -> f32 {
        let far = self.front + THIGH as f32;
        match self.back {
            Some(b) => (b - BEFORE_BACK as f32).min(far).max(self.front + 18.0),
            None => ((self.front + self.end) / 2.0).min(far),
        }
    }
}

pub struct Scan {
    size: Size,
    guess: Vec<Spot>,
    sort: Sort,
    look: Look,
    /// The seat's height is between these.
    band: [f32; 2],
    /// The lines down: where, and the heights they ended at, a whole depth after the other.
    xs: Vec<f32>,
    ys: Vec<f32>,
    tops: Vec<Option<f32>>,
    seats: Vec<Seat>,
    /// The lines from the front, and how far back they ended.
    level: Vec<(Way, Line)>,
    faces: Vec<Option<f32>>,
    hits: usize,
    vain: bool,
}

/// From `low` to `high` at about so much apart, half of it from both ends.
fn even(low: i32, high: i32, apart: f32) -> Vec<f32> {
    let n = ((high - low) as f32 / apart).round().max(1.0);
    (0..n as usize).map(|i| low as f32 + (high - low) as f32 * (i as f32 + 0.5) / n).collect()
}

fn median(all: impl Iterator<Item = f32>) -> Option<f32> {
    let mut all: Vec<f32> = all.collect();
    all.sort_by(f32::total_cmp);
    all.get(all.len() / 2).copied()
}

/// Runs of numbers that follow each other, but for one missing at most.
fn runs(all: &[usize]) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    for &i in all {
        match out.last_mut() {
            Some(r) if i - r[r.len() - 1] <= 2 => r.push(i),
            _ => out.push(vec![i]),
        }
    }
    out
}

impl Scan {
    /// `None`: there is nothing to feel at such an object, or its places are told exactly.
    pub fn of(model: &str, size: Size) -> Option<Scan> {
        Scan::with(model, size, own(model, &size))
    }

    fn with(model: &str, size: Size, guess: Vec<Spot>) -> Option<Scan> {
        let sort = sort(model)?;
        if guess.iter().any(|s| s.room.known == Known::Stated || s.does.held() == Held::Floor) {
            return None;
        }
        let [wide, deep] = [0, 1].map(|k| size.max[k] - size.min[k]);
        let (look, band) = match sort {
            Sort::Seat(_) => (Look::One, [30.0, 62.0]),
            Sort::Deck => (Look::One, [20.0, 60.0]),
            Sort::Block(_) | Sort::Stool => (Look::One, [25.0, 90.0]),
            Sort::Sofa(_) => {
                let corner = model.contains("corner") || model.ends_with("_l") || deep >= 140;
                (Look::Row { n: named(model), corner }, [25.0, 60.0])
            }
            Sort::Bench | Sort::BenchNoBack => (Look::Row { n: Some((wide / 60).max(1)), corner: false }, [30.0, 62.0]),
            Sort::Bed => (Look::Under { head: true }, [12.0, 90.0]),
            Sort::WeightBench | Sort::Cabana | Sort::Lounger => (Look::Under { head: false }, [12.0, 75.0]),
            _ => return None,
        };
        let mid = (size.min[0] + size.max[0]) as f32 / 2.0;
        let across = |step: f32, n: i32| (-n..=n).map(move |i| i as f32 * step);
        let xs = match look {
            Look::One => across(7.0, 2).map(|d| mid + d).collect(),
            Look::Row { corner, .. } => even(size.min[0], size.max[0], if corner { 7.0 } else { 9.0 }),
            Look::Under { .. } => guess.iter().flat_map(|s| across(12.0, 1).map(|d| s.at[0] as f32 + d)).collect(),
        };
        let ys = even(size.min[1], size.max[1], if matches!(look, Look::Row { corner: true, .. }) { 7.0 } else { 5.0 });
        Some(Scan { size, guess, sort, look, band, xs, ys, tops: Vec::new(), seats: Vec::new(), level: Vec::new(), faces: Vec::new(), hits: 0, vain: false })
    }

    /// The line to cast now; `None`: all is known.
    pub fn next(&self) -> Option<Line> {
        if self.vain {
            return None;
        }
        let (n, deep) = (self.tops.len(), self.ys.len());
        if n < self.xs.len() * deep {
            let (x, y) = (self.xs[n / deep], self.ys[n % deep]);
            return Some(Line { from: [x, y, self.size.max[2] as f32 + 4.0], to: [x, y, self.size.min[2] as f32 + 2.0] });
        }
        self.level.get(self.faces.len()).map(|l| l.1)
    }

    /// Where that line first met the object.
    pub fn take(&mut self, hit: Option<[f32; 3]>) {
        self.hits += usize::from(hit.is_some());
        let all = self.xs.len() * self.ys.len();
        if self.tops.len() < all {
            self.tops.push(hit.map(|h| h[2] - self.size.min[2] as f32));
            self.vain = self.hits == 0 && self.tops.len() >= VAIN.min(all);
            if self.tops.len() == all && !self.vain {
                self.seats = self.find();
                self.level = self.seats.iter().flat_map(|s| self.before(s)).collect();
            }
        } else if let Some((way, _)) = self.level.get(self.faces.len()) {
            let v = hit.map(|h| match way {
                Way::Front => h[1],
                Way::Left => h[0],
                Way::Right => -h[0],
            });
            self.faces.push(v);
        }
    }

    fn lines(&self, way: Way) -> (Vec<f32>, Vec<f32>) {
        match way {
            Way::Front => (self.xs.clone(), self.ys.clone()),
            Way::Left => (self.ys.clone(), self.xs.clone()),
            Way::Right => (self.ys.clone(), self.xs.iter().rev().map(|x| -x).collect()),
        }
    }

    fn top(&self, way: Way, u: usize, v: usize) -> Option<f32> {
        let (x, y) = match way {
            Way::Front => (u, v),
            Way::Left => (v, u),
            Way::Right => (self.xs.len() - 1 - v, u),
        };
        self.tops[x * self.ys.len() + y]
    }

    /// The height most of it has among those one sits at; of several, the lowest: arms are higher.
    fn seat_height(&self) -> Option<f32> {
        let mut all: Vec<f32> = self.tops.iter().flatten().copied().filter(|h| (self.band[0]..=self.band[1]).contains(h)).collect();
        all.sort_by(f32::total_cmp);
        let near = |c: f32| all.iter().filter(move |h| (*h - c).abs() <= 3.0);
        let most = all.iter().map(|c| near(*c).count()).max()?;
        let first = all.iter().copied().find(|c| near(*c).count() * 100 >= most * 45)?;
        median(all.iter().copied().filter(|h| (first - 3.0..=first + 9.0).contains(h)))
    }

    /// The seats seen from one side, `rise`: how much higher than them their back is at least.
    fn cols(&self, way: Way, high: f32, rise: f32) -> Vec<Option<Col>> {
        let (us, vs) = self.lines(way);
        let half = if vs.len() > 1 { (vs[1] - vs[0]) / 2.0 } else { 2.5 };
        let col = |(i, u): (usize, &f32)| {
            let h: Vec<Option<f32>> = (0..vs.len()).map(|k| self.top(way, i, k)).collect();
            let flat: Vec<usize> = (0..vs.len()).filter(|k| h[*k].is_some_and(|h| (h - high).abs() <= FLAT)).collect();
            let run = runs(&flat).into_iter().max_by_key(|r| r.len())?;
            let (a, b) = (run[0], run[run.len() - 1]);
            let (front, end) = (vs[a] - half, vs[b] + half);
            let behind = |k: &usize| h[*k].is_some_and(|h| h >= high + rise);
            // A back that leans rises slowly at first.
            let back = (b + 1..vs.len()).find(behind).filter(|k| vs[*k] - vs[b] <= 26.0);
            let top = back.map_or(0.0, |k| h[k..].iter().flatten().copied().fold(0.0, f32::max));
            (end - front >= 18.0).then_some(Col { u: *u, front, end, back: back.map(|k| vs[k] - half), top })
        };
        us.iter().enumerate().map(col).collect()
    }

    /// A seat at `u` out of the lines near it.
    fn at(&self, way: Way, cols: &[Col], u: f32, high: f32, moves: &'static [Move]) -> Option<Seat> {
        let near = || cols.iter().filter(move |c| (c.u - u).abs() <= 17.0);
        let front = median(near().map(|c| c.front))?;
        let (end, back) = (median(near().map(|c| c.end))?, median(near().filter_map(|c| c.back)));
        let top = near().map(|c| c.top).fold(0.0, f32::max);
        let mut seat = Seat { way, u, high, front, end, back, top, moves };
        // How high it is where the hips go, a little more or less than all of it.
        let (us, vs) = self.lines(way);
        let under = (0..us.len()).flat_map(|i| (0..vs.len()).map(move |k| (i, k)));
        let under = under.filter(|(i, k)| (us[*i] - u).abs() <= 16.0 && (vs[*k] - seat.hips()).abs() <= 8.0);
        let under = under.filter_map(|(i, k)| self.top(way, i, k)).filter(|h| (h - high).abs() <= FLAT + 2.0);
        seat.high = median(under).unwrap_or(high);
        Some(seat)
    }

    fn find(&self) -> Vec<Seat> {
        let Some(high) = self.seat_height() else { return Vec::new() };
        let moves = self.guess.first().map_or(&LOW[..], |s| s.moves);
        match self.look {
            Look::Under { .. } => Vec::new(),
            Look::One => {
                let cols: Vec<Col> = self.cols(Way::Front, high, BACK).into_iter().flatten().collect();
                let mid = (self.size.min[0] + self.size.max[0]) as f32 / 2.0;
                let seat = if cols.len() >= 2 { self.at(Way::Front, &cols, mid, high, moves) } else { None };
                seat.into_iter().map(|s| self.whole(s)).collect()
            }
            Look::Row { n, corner } => self.rows(high, n, corner),
        }
    }

    /// A seat whose back was not seen although it is one that has one: where it is guessed.
    fn whole(&self, mut s: Seat) -> Seat {
        let backed = match self.sort {
            Sort::Stool => (self.size.max[2] - self.size.min[2]) as f32 > s.high + 20.0,
            Sort::BenchNoBack => s.back.is_some(),
            Sort::Block(_) => false,
            _ => true,
        };
        if !backed {
            s.back = None;
        } else if let (None, Some((g, [behind, _]))) = (s.back, self.guess.first().and_then(|g| Some((g, g.room.back?)))) {
            s.back = Some(((g.at[1] + behind) as f32).max(s.front + 30.0));
            s.top = s.high + g.room.top as f32;
        }
        match self.sort {
            Sort::Stool => s.moves = if s.high < 55.0 { &LOW } else { &STOOL },
            Sort::BenchNoBack => s.moves = if s.back.is_some() { &BENCH } else { &BENCH_NO_BACK },
            _ => {}
        }
        s
    }

    fn rows(&self, high: f32, n: Option<i32>, corner: bool) -> Vec<Seat> {
        let all = self.cols(Way::Front, high, BACK);
        let backed = all.iter().flatten().any(|c| c.back.is_some());
        let good = |c: &Col| !backed || c.back.is_some();
        // Where the side along the back ends; a side that goes on toward the front is not of it.
        let mut fronts: Vec<f32> = all.iter().flatten().filter(|c| good(c)).map(|c| c.front).collect();
        fronts.sort_by(f32::total_cmp);
        let Some(&edge) = fronts.get(fronts.len() * 65 / 100) else { return Vec::new() };
        let long = |c: &Col| corner && c.front < edge - 35.0;
        let pick = |want: &dyn Fn(&Col) -> bool, all: &[Option<Col>]| -> Vec<Vec<Col>> {
            let i: Vec<usize> = (0..all.len()).filter(|i| all[*i].as_ref().is_some_and(want)).collect();
            runs(&i).into_iter().map(|r| r.into_iter().filter_map(|i| all[i]).collect()).collect()
        };
        let seats = |way: Way, spans: Vec<Vec<Col>>, n: Option<i32>, left_first: bool, half: f32| -> Vec<Seat> {
            let ends = |s: &Vec<Col>| (s[0].u - half, s[s.len() - 1].u + half);
            let room: f32 = spans.iter().map(|s| ends(s).1 - ends(s).0).sum();
            let mut at: Vec<(f32, Vec<Col>)> = Vec::new();
            for s in spans {
                let ((a, b), fits) = (ends(&s), ((ends(&s).1 - ends(&s).0) / NARROW) as i32);
                let want = n.map_or((b - a) / SEAT, |n| n as f32 * (b - a) / room).round() as i32;
                let n = want.max(1).min(fits);
                at.extend((0..n).map(|i| (a + (b - a) * (2 * i + 1) as f32 / (2 * n) as f32, s.clone())));
            }
            at.sort_by(|a, b| if left_first { b.0.total_cmp(&a.0) } else { a.0.total_cmp(&b.0) });
            let n = at.len();
            at.iter().enumerate().filter_map(|(i, (u, s))| self.at(way, s, *u, high, sofa(i, n))).collect()
        };
        let half = |v: &[f32]| if v.len() > 1 { (v[1] - v[0]) / 2.0 } else { 2.5 };
        let (wide, deep) = (half(&self.xs), half(&self.ys));
        // Looking to y below 0, the left hand is at x above 0.
        let mut out = seats(Way::Front, pick(&|c| good(c) && !long(c), &all), n.filter(|_| !corner), true, wide);
        if !matches!(self.sort, Sort::Sofa(_)) {
            out.iter_mut().for_each(|s| s.moves = self.guess.first().map_or(s.moves, |g| g.moves));
        }
        out = out.into_iter().map(|s| self.whole(s)).collect();
        if !corner {
            return out;
        }
        for way in [Way::Left, Way::Right] {
            // Before the seats along the back, where no one's knees are.
            let side = self.cols(way, high, HIGH_BACK);
            let spans = pick(&|c| c.back.is_some() && c.u + deep < edge, &side);
            out.extend(seats(way, spans, None, way == Way::Right, deep));
        }
        // A side without a back of its own: one sits at its end.
        for s in pick(&|c| long(c), &all) {
            let (a, b) = (s[0].u - wide, s[s.len() - 1].u + wide);
            let u = (a + b) / 2.0;
            let Some(mut seat) = self.at(Way::Front, &s, u, high, &LOW).filter(|_| b - a >= NARROW) else { continue };
            (seat.back, seat.top) = (None, 0.0);
            let at = |s: &Seat| s.way.point(s.u, s.hips());
            let free = |o: &Seat| (at(o)[0] - at(&seat)[0]).hypot(at(o)[1] - at(&seat)[1]) >= SEAT;
            if out.iter().all(free) {
                out.push(seat);
            }
        }
        out
    }

    /// The lines toward a seat's back, at the hips and the shoulders, then under it.
    fn before(&self, s: &Seat) -> Vec<(Way, Line)> {
        let low = self.size.min[2] as f32;
        let end = match s.way {
            Way::Front => self.size.max[1],
            Way::Left => self.size.max[0],
            Way::Right => -self.size.min[0],
        } as f32;
        let over = [12.0, 28.0, shoulders(s)].map(|z| (s.front + 4.0, end + 2.0, s.high + z));
        let under = [9.0, 22.0].map(|z| (s.front - 12.0, s.front + 60.0, z));
        let line = |(from, to, z): (f32, f32, f32), u: f32| {
            let end = |v: f32| {
                let [x, y] = s.way.point(u, v);
                [x, y, low + z]
            };
            (s.way, Line { from: end(from), to: end(to) })
        };
        over.into_iter().chain(under).flat_map(|l| [-12.0, 0.0, 12.0].map(|d| line(l, s.u + d))).collect()
    }

    /// The places of seats, once the lines from the front are known.
    fn sat(&self, n: usize, mut s: Seat) -> Spot {
        let row = |k: usize| {
            let from = (n * 5 + k) * 3;
            self.faces.get(from..from + 3).unwrap_or_default().iter().flatten().copied()
        };
        let mut shoulder = s.back;
        if let Some(seen) = s.back {
            // Not what stands on the seat before its back, nor nothing at all behind it.
            let face = |k: usize| median(row(k).filter(|v| (s.front + 24.0..=seen + 15.0).contains(v)));
            let hips = [face(0), face(1)].into_iter().flatten().reduce(f32::min).unwrap_or(seen);
            s.back = Some(hips);
            shoulder = Some(median(row(2).filter(|v| *v >= s.front + 24.0)).unwrap_or(hips));
        }
        let base = [row(3), row(4)].into_iter().filter(|r| r.clone().count() >= 2).filter_map(median).reduce(f32::min);
        let v = s.hips();
        let [x, y] = s.way.point(s.u, v);
        let cm = |v: f32| v.round() as i32;
        let back = s.back.zip(shoulder).map(|(a, b)| [cm(a - v), cm(b - v)]);
        // Feet go under it when what is there begins well behind its edge.
        let base = base.filter(|b| *b < s.front + 25.0).map(|b| cm(v - b));
        let room = Room { back, top: cm((s.top - s.high).max(0.0)), front: cm(v - s.front), base, known: Known::Measured };
        Spot { does: Does::Sit, at: [cm(x), cm(y), self.size.min[2] + cm(s.high)], turn: s.way.turn(), moves: s.moves, room }
    }

    /// The guessed places at the height the object has there, and off the head of a bed.
    fn under(&self, head: bool) -> Vec<Spot> {
        let low = self.size.min[2];
        let heights = |x: i32, y: f32, reach: f32| {
            let near = move |i: &usize| (self.xs[i / self.ys.len()] - x as f32).abs() <= 14.0 && (self.ys[i % self.ys.len()] - y).abs() <= reach;
            let all: Vec<f32> = (0..self.tops.len()).filter(near).filter_map(|i| self.tops[i]).collect();
            median(all.into_iter())
        };
        let one = |g: &Spot| {
            let mut s = *g;
            let Some(h) = heights(s.at[0], s.at[1] as f32, 10.0).filter(|h| (self.band[0]..=self.band[1]).contains(h)) else { return s };
            s.at[2] = low + h.round() as i32;
            s.room.known = Known::Height;
            let board = |y: &&f32| **y > s.at[1] as f32 + 40.0 && heights(g.at[0], **y, 3.0).is_some_and(|t| t >= h + 25.0);
            if let Some(y) = self.ys.iter().find(board).filter(|_| head) {
                let y = (*y - 2.5).round() as i32;
                // Room for the head behind the hips.
                s.at[1] = s.at[1].min(y - 95).max(self.size.min[1] + 50);
                let behind = y - s.at[1];
                let top = self.size.max[2] - s.at[2];
                s.room = Room { back: Some([behind; 2]), top, front: s.at[1] - self.size.min[1], base: None, known: Known::Measured };
            }
            s
        };
        self.guess.iter().map(one).collect()
    }

    /// What is known once there is no line left, or nothing was there to hit.
    pub fn found(&self) -> Found {
        let spots: Vec<Spot> = self.seats.iter().enumerate().map(|(n, s)| self.sat(n, *s)).collect();
        let spots = match self.look {
            _ if !spots.is_empty() => spots,
            _ if self.hits == 0 => self.guess.clone(),
            Look::Under { head } => self.under(head),
            _ => self.under(false),
        };
        let profile = spots.first().and_then(|s| {
            let far = |i: &usize| (self.xs[*i] - s.at[0] as f32).abs();
            let i = (0..self.xs.len()).min_by(|a, b| far(a).total_cmp(&far(b)))?;
            let col = self.tops.get(i * self.ys.len()..(i + 1) * self.ys.len())?;
            Some(col.iter().map(|h| h.map_or(0, |h| h.round() as i32)).collect())
        });
        Found { spots, cast: self.tops.len() + self.faces.len(), hits: self.hits, profile: profile.unwrap_or_default() }
    }
}

/// How high over the seat the back is felt at the shoulders, or as near to them as it goes.
fn shoulders(s: &Seat) -> f32 {
    48f32.min(s.top - s.high - 5.0).max(28.0)
}

#[cfg(test)]
mod tests;
