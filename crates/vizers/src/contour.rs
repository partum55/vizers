//! Contour lines and the bands between them, on a grid of values.
//!
//! Each cell of the grid is walked around once. Where its edges cross a level, the curve inside
//! the cell joins the crossings; the mean of the corners decides which pairs of a saddle are
//! joined. Then the pieces of all cells are chained into whole curves. A cell with one corner
//! missing (NaN) counts as a triangle, one with more missing is left out.

use crate::error::{Error, Result};
use crate::matrix::Matrix;

/// Values on a grid, with where its columns and rows are.
#[derive(Clone, Copy, Debug)]
pub struct Grid<'a> {
    cols: usize,
    rows: usize,
    x: &'a [f64],
    y: &'a [f64],
    z: &'a [f64],
    /// Whether no value is missing.
    whole: bool,
    /// Whether a cell with one corner missing counts as a triangle, and not as missing too.
    pub corners: bool,
}

/// One curve. A closed one does not repeat its first point.
#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    pub points: Vec<[f64; 2]>,
    pub closed: bool,
}

/// What a walk along the edges of a cell meets.
#[derive(Clone, Copy)]
pub(crate) struct Stop {
    key: u64,
    /// The corner or edge of the cell where the walk is.
    side: usize,
    kind: Kind,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Corner,
    /// A crossing of the level, going above it or not.
    Low(bool),
    High(bool),
}

// A key names a point that neighbouring cells share: the grid point times 8, plus one of these.
const ACROSS: u64 = 1;
const UP: u64 = 3;
const DIAGONAL: u64 = 5;

/// Values with a place each that go evenly between neighbours.
pub trait Field {
    /// The pieces of curves in all cells: those where the values are `low`, and with `outline` all around where they are above
    /// `low` and not above `high`.
    fn pieces(&self, low: f64, high: f64, outline: bool) -> Vec<(u64, u64)>;

    /// The place that the key of an end of a piece stands for.
    fn end(&self, key: u64, low: f64, high: f64) -> [f64; 2];

    /// The same places as those of [`band`](Self::band) as polygons that do not bend inwards, for what has to be put in order
    /// piece by piece.
    fn tiles(&self, low: f64, high: f64) -> Vec<Vec<[f64; 2]>>;

    /// The curves where the values are `level`. Higher values are on the left of each, so a closed
    /// curve around a peak runs counterclockwise when x goes right and y up.
    fn lines(&self, level: f64) -> Vec<Curve> {
        if !level.is_finite() {
            return Vec::new();
        }
        let pieces = self.pieces(level, f64::INFINITY, false);
        chain(pieces, |key| self.end(key, level, f64::INFINITY))
    }

    /// The outline of where values are above `low` and not above `high`, as closed curves for a
    /// nonzero or even-odd fill: holes run the other way round than what is around them. The
    /// levels may be infinite.
    fn band(&self, low: f64, high: f64) -> Vec<Curve> {
        if low.is_nan() || high.is_nan() || low >= high {
            return Vec::new();
        }
        let pieces = self.pieces(low, high, true);
        let mut curves = chain(pieces, |key| self.end(key, low, high));
        for curve in &mut curves {
            drop_straight(&mut curve.points);
        }
        curves.retain(|c| c.points.len() > 2);
        curves
    }
}

impl Field for Grid<'_> {
    fn pieces(&self, low: f64, high: f64, outline: bool) -> Vec<(u64, u64)> {
        let mut pieces = Vec::new();
        self.walk(low, high, &mut pieces, outline);
        pieces
    }

    fn end(&self, key: u64, low: f64, high: f64) -> [f64; 2] {
        self.point(key, low, high)
    }

    fn tiles(&self, low: f64, high: f64) -> Vec<Vec<[f64; 2]>> {
        let mut out = Vec::new();
        // Cells that are whole in the band, as runs from one column to another.
        let mut runs: Vec<Vec<(usize, usize)>> = vec![Vec::new(); self.rows - 1];
        let straight = self.is_straight();
        for (row, runs) in runs.iter_mut().enumerate() {
            for col in 0..self.cols - 1 {
                if !self.has_cell(col, row) {
                    continue;
                }
                let i = row * self.cols + col;
                let ring = [i, i + 1, i + self.cols + 1, i + self.cols];
                let ring = ring.iter().filter(|i| self.z[**i].is_finite());
                let ring: Vec<([f64; 2], f64)> =
                    ring.map(|&i| (self.place(i), self.z[i])).collect();
                if straight && ring.len() == 4 && ring.iter().all(|c| c.1 > low && c.1 <= high) {
                    match runs.last_mut() {
                        Some(run) if run.1 == col => run.1 = col + 1,
                        _ => runs.push((col, col + 1)),
                    }
                } else {
                    cut_ring(&ring, low, high, &mut out);
                }
            }
        }
        // Runs over each other that are as wide are one.
        for row in 0..runs.len() {
            for run in std::mem::take(&mut runs[row]) {
                let mut top = row + 1;
                while let Some(above) = runs.get_mut(top)
                    && let Some(k) = above.iter().position(|r| *r == run)
                {
                    above.remove(k);
                    top += 1;
                }
                let corner = |row: usize, col: usize| self.place(row * self.cols + col);
                out.push(vec![
                    corner(row, run.0),
                    corner(row, run.1),
                    corner(top, run.1),
                    corner(top, run.0),
                ]);
            }
        }
        out
    }
}

impl<'a> Grid<'a> {
    /// `x` and `y` have one value for each column and row, or as many as `z`.
    pub fn new(x: &'a [f64], y: &'a [f64], z: &'a Matrix) -> Result<Self> {
        let (rows, cols) = (z.rows, z.cols);
        if rows < 2 || cols < 2 {
            return Err(Error::value(format!(
                "contours need at least 2 by 2 values, not {rows} by {cols}"
            )));
        }
        let given = (x.len(), y.len());
        if given != (cols, rows) && given != (z.values.len(), z.values.len()) {
            return Err(Error::value(format!(
                "x and y have {} and {} values for {rows} rows and {cols} columns: give one for each column and row, or as many as z has",
                given.0, given.1
            )));
        }
        let z = &z.values;
        Ok(Self {
            cols,
            rows,
            x,
            y,
            z,
            whole: z.iter().all(|v| v.is_finite()),
            corners: true,
        })
    }

    /// Whether all rows and columns are straight lines along the axes.
    fn is_straight(&self) -> bool {
        self.x.len() != self.z.len()
            || self.y.len() != self.z.len()
            || (0..self.z.len()).all(|i| {
                self.x[i] == self.x[i % self.cols] && self.y[i] == self.y[i - i % self.cols]
            })
    }

    fn place(&self, i: usize) -> [f64; 2] {
        if self.x.len() == self.z.len() && self.y.len() == self.z.len() {
            [self.x[i], self.y[i]]
        } else {
            [self.x[i % self.cols], self.y[i / self.cols]]
        }
    }

    /// Whether the cell up and right from this grid point has three corners or more.
    fn has_cell(&self, col: usize, row: usize) -> bool {
        // `wrapping_sub(1)` of 0 ends up here too.
        if col >= self.cols - 1 || row >= self.rows - 1 {
            return false;
        }
        if self.whole {
            return true;
        }
        let i = row * self.cols + col;
        let corners = [i, i + 1, i + self.cols, i + self.cols + 1];
        corners.iter().filter(|c| self.z[**c].is_finite()).count()
            >= if self.corners { 3 } else { 4 }
    }

    fn walk(&self, low: f64, high: f64, pieces: &mut Vec<(u64, u64)>, outline: bool) {
        let mut stops: Vec<Stop> = Vec::with_capacity(12);
        for row in 0..self.rows - 1 {
            for col in 0..self.cols - 1 {
                let i = row * self.cols + col;
                let square = [i, i + 1, i + self.cols + 1, i + self.cols];
                let values = square.map(|c| self.z[c]);
                let missing = if self.whole {
                    0
                } else {
                    values.iter().filter(|v| !v.is_finite()).count()
                };
                if missing > usize::from(self.corners) {
                    continue;
                }
                let (min, max) = values
                    .iter()
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
                        (a.min(*v), b.max(*v))
                    });
                if max <= low || min > high {
                    continue;
                }
                let crossed = min <= low || max > high;
                let inner = (1..self.rows - 2).contains(&row) && (1..self.cols - 2).contains(&col);
                if !crossed && (!outline || (self.whole && inner)) {
                    continue;
                }
                let lonely = [
                    (col, row.wrapping_sub(1)),
                    (col + 1, row),
                    (col, row + 1),
                    (col.wrapping_sub(1), row),
                ]
                .map(|(c, r)| !self.has_cell(c, r));
                if !crossed && missing == 0 && !lonely.contains(&true) {
                    continue;
                }

                // The edge after each corner: its key, and whether no other cell has it.
                let edges = [
                    (i as u64 * 8 + ACROSS, lonely[0]),
                    ((i + 1) as u64 * 8 + UP, lonely[1]),
                    ((i + self.cols) as u64 * 8 + ACROSS, lonely[2]),
                    (i as u64 * 8 + UP, lonely[3]),
                ];
                let mut ring = [(0, 0.0, (0, false)); 4];
                let mut sides = 0;
                for k in 0..4 {
                    if values[k].is_finite() {
                        let edge = if values[(k + 1) % 4].is_finite() {
                            edges[k]
                        } else {
                            // Past the missing corner, straight to the one after it.
                            (i as u64 * 8 + DIAGONAL, true)
                        };
                        ring[sides] = (square[k] as u64 * 8, values[k], edge);
                        sides += 1;
                    }
                }
                ring_pieces(&ring[..sides], low, high, outline, &mut stops, pieces);
            }
        }
    }

    fn point(&self, key: u64, low: f64, high: f64) -> [f64; 2] {
        let (i, kind) = ((key / 8) as usize, key % 8);
        if kind == 0 {
            return self.place(i);
        }
        let (a, b) = match kind - (kind - 1) % 2 {
            ACROSS => (i, i + 1),
            UP => (i, i + self.cols),
            // The diagonal that joins the two corners next to the missing one.
            _ if self.z[i].is_finite() && self.z[i + self.cols + 1].is_finite() => {
                (i, i + self.cols + 1)
            }
            _ => (i + 1, i + self.cols),
        };
        let level = if kind % 2 == 1 { low } else { high };
        let t = ((level - self.z[a]) / (self.z[b] - self.z[a])).clamp(0.0, 1.0);
        let (p, q) = (self.place(a), self.place(b));
        [p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])]
    }
}

/// Cuts out of a cell, by its corners and their values, what is above `low` and not above `high`.
pub(crate) fn cut_ring(
    ring: &[([f64; 2], f64)],
    low: f64,
    high: f64,
    out: &mut Vec<Vec<[f64; 2]>>,
) {
    let ends = ring
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |e, c| {
            (e.0.min(c.1), e.1.max(c.1))
        });
    if ring.len() < 3 || ends.1 <= low || ends.0 > high {
        return;
    }
    // Between two hills and two hollows there can be two pieces: then by way of the middle, and so for all bands.
    if let [a, b, c, d] = ring
        && (a.1.min(c.1) > b.1.max(d.1) || b.1.min(d.1) > a.1.max(c.1))
    {
        let n = ring.len() as f64;
        let middle = |k: usize| ring.iter().map(|c| c.0[k]).sum::<f64>() / n;
        let middle = (
            [middle(0), middle(1)],
            ring.iter().map(|c| c.1).sum::<f64>() / n,
        );
        for (i, &corner) in ring.iter().enumerate() {
            let part = [corner, ring[(i + 1) % ring.len()], middle];
            cut_ring(&part, low, high, out);
        }
        return;
    }
    let mut left = ring.to_vec();
    for (level, above) in [(low, true), (high, false)] {
        if !level.is_finite() {
            continue;
        }
        let over = |v: f64| if above { v - level } else { level - v };
        let mut kept = Vec::with_capacity(left.len() + 2);
        for (i, &(q, b)) in left.iter().enumerate() {
            let (p, a) = left[(i + left.len() - 1) % left.len()];
            if (over(a) < 0.0) != (over(b) < 0.0) {
                let t = over(a) / (over(a) - over(b));
                let at = [p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])];
                kept.push((at, level));
            }
            if over(b) >= 0.0 {
                kept.push((q, b));
            }
        }
        left = kept;
    }
    let mut corners: Vec<[f64; 2]> = left.into_iter().map(|c| c.0).collect();
    corners.dedup();
    if corners.len() > 1 && corners.first() == corners.last() {
        corners.pop();
    }
    if corners.len() > 2 {
        out.push(corners);
    }
}

/// Joins pieces end to start into curves.
fn chain(mut pieces: Vec<(u64, u64)>, place: impl Fn(u64) -> [f64; 2]) -> Vec<Curve> {
    pieces.sort_unstable();
    let mut ends: Vec<u64> = pieces.iter().map(|p| p.1).collect();
    ends.sort_unstable();
    let mut used = vec![false; pieces.len()];
    let next = |from: u64, used: &[bool]| {
        let first = pieces.partition_point(|p| p.0 < from);
        (first..pieces.len())
            .take_while(|k| pieces[*k].0 == from)
            .find(|k| !used[*k])
    };
    let mut curves = Vec::new();
    let mut follow = |start: usize, used: &mut Vec<bool>| {
        let mut points = vec![place(pieces[start].0)];
        let mut at = start;
        let closed = loop {
            used[at] = true;
            let to = pieces[at].1;
            if to == pieces[start].0 {
                break true;
            }
            let point = place(to);
            if points.last() != Some(&point) {
                points.push(point);
            }
            match next(to, used) {
                Some(k) => at = k,
                None => break false,
            }
        };
        if closed && points.len() > 1 && points.first() == points.last() {
            points.pop();
        }
        if points.len() > 1 {
            curves.push(Curve { points, closed });
        }
    };
    // Open curves first, from where nothing leads.
    for k in 0..pieces.len() {
        if !used[k] && ends.binary_search(&pieces[k].0).is_err() {
            follow(k, &mut used);
        }
    }
    for k in 0..pieces.len() {
        if !used[k] {
            follow(k, &mut used);
        }
    }
    curves
}

/// Walks around one cell, whose corners are a key, a value, and the key of the edge after it with whether no other cell has it.
/// Adds the pieces of the curves in it, and with `outline` those of the edge between the levels.
pub(crate) fn ring_pieces(
    ring: &[(u64, f64, (u64, bool))],
    low: f64,
    high: f64,
    outline: bool,
    stops: &mut Vec<Stop>,
    pieces: &mut Vec<(u64, u64)>,
) {
    let sides = ring.len();
    let center = ring.iter().map(|c| c.1).sum::<f64>() / sides as f64;
    stops.clear();
    for (side, &(corner, from, (edge, _))) in ring.iter().enumerate() {
        let to = ring[(side + 1) % sides].1;
        stops.push(Stop {
            key: corner,
            side,
            kind: Kind::Corner,
        });
        let rises = to > from;
        let low_stop = ((from > low) != (to > low)).then_some(Stop {
            key: edge,
            side,
            kind: Kind::Low(rises),
        });
        let high_stop = ((from > high) != (to > high)).then_some(Stop {
            key: edge + 1,
            side,
            kind: Kind::High(rises),
        });
        let (first, second) = if rises {
            (low_stop, high_stop)
        } else {
            (high_stop, low_stop)
        };
        stops.extend(first);
        stops.extend(second);
    }

    if outline {
        let (mut above_low, mut above_high) = (ring[0].1 > low, ring[0].1 > high);
        for (k, stop) in stops.iter().enumerate() {
            match stop.kind {
                Kind::Corner => {}
                Kind::Low(up) => above_low = up,
                Kind::High(up) => above_high = up,
            }
            if above_low && !above_high && ring[stop.side].2.1 {
                pieces.push((stop.key, stops[(k + 1) % stops.len()].key));
            }
        }
    }
    // Inside the cell the outline goes on where it leaves the edge: below `low`, above `high`.
    let leaves_low = |kind| match kind {
        Kind::Low(up) => Some(!up),
        _ => None,
    };
    let leaves_high = |kind| match kind {
        Kind::High(up) => Some(up),
        _ => None,
    };
    join(stops, leaves_low, center > low, pieces);
    join(stops, leaves_high, center <= high, pieces);
}

/// Joins each crossing where the outline leaves the edge of a cell to the one where it comes back.
/// `leaves` says which a stop is, if it is one; `inside` is whether the middle of the cell is in.
fn join(
    stops: &[Stop],
    leaves: impl Fn(Kind) -> Option<bool>,
    inside: bool,
    pieces: &mut Vec<(u64, u64)>,
) {
    let mut found = [(0, false); 4];
    let mut n = 0;
    for stop in stops {
        if let Some(out) = leaves(stop.kind) {
            found[n] = (stop.key, out);
            n += 1;
        }
    }
    for k in 0..n {
        if found[k].1 {
            // Around the corner that is out, if the middle is in; around the one that is in, if not.
            let other = if inside { (k + 1) % n } else { (k + n - 1) % n };
            pieces.push((found[k].0, found[other].0));
        }
    }
}

/// Drops points in the middle of a level or upright straight run; the edge of the grid is full of them.
fn drop_straight(points: &mut Vec<[f64; 2]>) {
    let n = points.len();
    let on_run = |k: usize| {
        let (a, b, c) = (points[(k + n - 1) % n], points[k], points[(k + 1) % n]);
        (0..2)
            .any(|d| a[d] == b[d] && b[d] == c[d] && (a[1 - d] < b[1 - d]) == (b[1 - d] < c[1 - d]))
    };
    let keep: Vec<bool> = (0..n).map(|k| !on_run(k)).collect();
    let mut keep = keep.into_iter();
    points.retain(|_| keep.next().unwrap_or(true));
}

/// Round numbers that cover `min..=max` in at most `count + 1` steps, for levels nobody chose.
///
/// The first is the last one not above `min` and the last is the first one not below `max`.
pub fn round_levels(min: f64, max: f64, count: usize) -> Vec<f64> {
    if !(min.is_finite() && max.is_finite()) || min > max {
        return Vec::new();
    }
    // Flat data gets a small range around its value.
    let (min, max) = if max - min <= 1e-13 * min.abs().max(max.abs()) {
        let half = if min == 0.0 { 0.05 } else { 0.05 * min.abs() };
        (min - half, max + half)
    } else {
        (min, max)
    };
    // Around 1000.5, steps are counted from 1000 and not from zero.
    let middle = (min + max) / 2.0;
    let base = if middle.abs() >= 100.0 * (max - min) {
        10f64.powf(middle.abs().log10().floor()).copysign(middle)
    } else {
        0.0
    };
    let (min, max) = (min - base, max - base);
    let raw = (max - min) / (count + 1) as f64;
    let power = 10f64.powf(raw.log10().floor());
    const NICE: [f64; 11] = [1.0, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 15.0];
    let nice = NICE
        .iter()
        .find(|n| **n * power >= raw * (1.0 - 1e-10))
        .unwrap_or(&10.0);
    // Dividing by the inverse gives 0.3 and not 0.30000000000000004.
    let multiple = |k: f64| {
        if power < 1.0 {
            k * nice / (1.0 / power).round()
        } else {
            k * nice * power
        }
    };
    let step = nice * power;
    let first = (min / step + 1e-10).floor();
    let last = (max / step - 1e-10).ceil().max(first + 1.0);
    (0..=(last - first) as usize)
        .map(|k| base + multiple(first + k as f64))
        .collect()
}

/// Powers of ten that cover `min..=max`; every n-th one if there are more than `count + 2`.
pub fn log_levels(min: f64, max: f64, count: usize) -> Vec<f64> {
    if !(min > 0.0 && max.is_finite()) || min > max {
        return Vec::new();
    }
    let first = (min.log10() + 1e-10).floor() as i32;
    let last = ((max.log10() - 1e-10).ceil() as i32).max(first + 1);
    let stride = (last - first) as usize / (count + 2) + 1;
    let mut levels: Vec<f64> = (first..=last)
        .step_by(stride)
        .map(|k| 10f64.powi(k))
        .collect();
    if levels.last().is_some_and(|l| *l < max) {
        levels.push(10f64.powi(first + (levels.len() * stride) as i32));
    }
    levels
}

#[cfg(test)]
mod tests {
    use super::*;

    fn axis(n: usize) -> Vec<f64> {
        (0..n).map(|i| i as f64).collect()
    }

    fn matrix(cols: usize, z: &[f64]) -> Matrix {
        Matrix::new(z.len() / cols, cols, z.to_vec()).unwrap()
    }

    fn area(curves: &[Curve]) -> f64 {
        let one = |p: &[[f64; 2]]| {
            (0..p.len())
                .map(|i| (p[i], p[(i + 1) % p.len()]))
                .map(|(a, b)| (a[0] * b[1] - b[0] * a[1]) / 2.0)
                .sum::<f64>()
        };
        curves.iter().map(|c| one(&c.points)).sum()
    }

    /// Numbers with no pattern, the same on each run.
    fn noise(n: usize, seed: u64) -> Vec<f64> {
        let mut s = seed;
        let mut step = || {
            s = s
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (s >> 40) as f64 / (1u64 << 24) as f64
        };
        (0..n).map(|_| step()).collect()
    }

    #[test]
    fn a_peak_has_one_closed_line_with_it_on_the_left() {
        let (x, y) = (axis(3), axis(3));
        let z = Matrix::from([[0.0; 3], [0.0, 1.0, 0.0], [0.0; 3]]);
        let grid = Grid::new(&x, &y, &z).unwrap();
        let lines = grid.lines(0.5);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].closed && lines[0].points.contains(&[1.5, 1.0]));
        assert!(area(&lines) > 0.0);
        assert_eq!(grid.lines(2.0), []);
    }

    #[test]
    fn a_slope_has_one_open_line() {
        let (x, y) = (axis(4), axis(3));
        let z: Vec<f64> = (0..12).map(|i| (i % 4) as f64).collect();
        let lines = Grid::new(&x, &y, &matrix(4, &z)).unwrap().lines(1.25);
        assert_eq!(lines.len(), 1);
        assert!(!lines[0].closed);
        assert_eq!(lines[0].points, [[1.25, 2.0], [1.25, 1.0], [1.25, 0.0]]);
    }

    #[test]
    fn tiles_fill_what_bands_do() {
        let size = |tiles: &[Vec<[f64; 2]>]| -> f64 {
            let closed = true;
            let whole = tiles.iter().map(|t| Curve {
                points: t.clone(),
                closed,
            });
            area(&whole.collect::<Vec<_>>())
        };
        let (x, y) = (axis(9), axis(7));
        // A hill: the same as the band, and the cells inside it joined.
        let hill: Vec<f64> = (0..63)
            .map(|i| f64::from(i % 9 - 4).powi(2) + f64::from(i / 9 - 3).powi(2))
            .collect();
        let z = matrix(9, &hill);
        let grid = Grid::new(&x, &y, &z).unwrap();
        for (low, high) in [(f64::NEG_INFINITY, 3.5), (3.5, 9.5), (9.5, 30.0)] {
            let tiles = grid.tiles(low, high);
            assert!((size(&tiles) - area(&grid.band(low, high))).abs() < 1e-9);
        }
        assert_eq!(grid.tiles(f64::NEG_INFINITY, f64::INFINITY).len(), 1);
        // However wild, all bands together leave no hole and do not overlap.
        let z = matrix(9, &noise(63, 5));
        let grid = Grid::new(&x, &y, &z).unwrap();
        let all: f64 = [-1.0, 0.2, 0.4, 0.5, 0.8, 1.0]
            .windows(2)
            .map(|l| size(&grid.tiles(l[0], l[1])))
            .sum();
        assert!((all - 48.0).abs() < 1e-9, "{all}");
    }

    #[test]
    fn the_middle_decides_a_saddle() {
        let (x, y) = (axis(2), axis(2));
        let high = Matrix::from([[1.0, 0.0], [0.0, 1.0]]);
        let grid = Grid::new(&x, &y, &high).unwrap();
        // The middle is 0.5: above 0.4 the two high corners are joined, above 0.6 they are not.
        assert!((area(&grid.band(0.4, 9.0)) - (1.0 - 0.4 * 0.4)).abs() < 1e-12);
        assert!((area(&grid.band(0.6, 9.0)) - 0.4 * 0.4).abs() < 1e-12);
        assert_eq!((grid.lines(0.4).len(), grid.lines(0.6).len()), (2, 2));
    }

    #[test]
    fn bands_cover_the_grid_once() {
        for seed in 0..40 {
            let (cols, rows) = (9, 7);
            let (x, y, mut z) = (axis(cols), axis(rows), noise(cols * rows, seed));
            let levels = [f64::NEG_INFINITY, 0.1, 0.3, 0.5, 0.55, 0.9, f64::INFINITY];
            let whole = |z: &[f64]| {
                let z = matrix(cols, z);
                let grid = Grid::new(&x, &y, &z).unwrap();
                let sum: f64 = levels
                    .windows(2)
                    .map(|w| area(&grid.band(w[0], w[1])))
                    .sum();
                let all = area(&grid.band(f64::NEG_INFINITY, f64::INFINITY));
                assert!((sum - all).abs() < 1e-9, "{seed}: {sum} {all}");
                all
            };
            assert!((whole(&z) - 48.0).abs() < 1e-9);
            // A missing corner takes a triangle from each of its four cells.
            z[2 * cols + 3] = f64::NAN;
            assert!((whole(&z) - 46.0).abs() < 1e-9);
            // Two missing beside each other take their two common cells whole.
            z[2 * cols + 4] = f64::NAN;
            assert!((whole(&z) - 44.0).abs() < 1e-9);
        }
    }

    #[test]
    fn a_hole_runs_the_other_way() {
        let (x, y) = (axis(5), axis(5));
        let mut z = vec![1.0; 25];
        z[12] = 0.0;
        let band = Grid::new(&x, &y, &matrix(5, &z)).unwrap().band(0.5, 2.0);
        assert_eq!(band.len(), 2);
        let mut areas: Vec<f64> = band.iter().map(|c| area(std::slice::from_ref(c))).collect();
        areas.sort_by(f64::total_cmp);
        assert_eq!(areas, [-0.5, 16.0]);
        // The four corners are all that is left of the edge of the grid.
        assert!(band.iter().all(|c| c.points.len() == 4));
    }

    #[test]
    fn grids_may_be_bent() {
        let x = [0.0, 1.0, 1.0, 2.0];
        let y = [0.0, 0.0, 1.0, 1.0];
        let z = [0.0, 1.0, 0.0, 1.0];
        let lines = Grid::new(&x, &y, &matrix(2, &z)).unwrap().lines(0.5);
        assert_eq!(lines[0].points, [[1.5, 1.0], [0.5, 0.0]]);
    }

    #[test]
    fn wrong_shapes_are_refused() {
        let v = axis(6);
        let new = |x, y, rows, cols| {
            Grid::new(&v[..x], &v[..y], &Matrix::from_fn(rows, cols, |_, _| 0.0)).map(|_| ())
        };
        assert!(new(3, 2, 2, 3).is_ok() && new(6, 6, 2, 3).is_ok());
        for (x, y, rows, cols) in [(6, 1, 1, 6), (2, 3, 2, 3), (6, 2, 2, 3)] {
            assert!(new(x, y, rows, cols).is_err());
        }
    }

    #[test]
    fn levels_are_round_and_cover_the_data() {
        assert_eq!(
            round_levels(0.0, 1.0, 7),
            [0.0, 0.15, 0.3, 0.45, 0.6, 0.75, 0.9, 1.05]
        );
        assert_eq!(
            round_levels(-3.2, 4.1, 7),
            [-4.0, -3.0, -2.0, -1.0, 0.0, 1.0, 2.0, 3.0, 4.0, 5.0]
        );
        assert_eq!(
            round_levels(0.0, 80.0, 7),
            [0.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0]
        );
        let flat = round_levels(5.0, 5.0, 7);
        assert!(flat.len() > 2 && flat[0] < 5.0 && flat[flat.len() - 1] > 5.0);
        assert_eq!(round_levels(f64::NAN, 1.0, 7), []);
        assert_eq!(
            log_levels(0.02, 700.0, 7),
            [0.01, 0.1, 1.0, 10.0, 100.0, 1000.0]
        );
    }
}
