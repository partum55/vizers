//! Lines that follow a field of arrows, spread evenly over the chart.
//!
//! The way is that of matplotlib's `streamplot`, which goes back to Jobard and Lefer: a coarse mask over the chart remembers
//! where lines are, each new line starts in a cell that is free, spiralling in from the edge, and ends where it would enter a
//! cell that is taken. The steps are Heun's, as long as the error allows.

use crate::error::{Error, Result};
use crate::matrix::Matrix;

/// What is asked of the lines.
#[derive(Clone, Debug, PartialEq)]
pub struct Streaming {
    /// How close the lines are, across and up. 1 is 30 cells of the mask.
    pub density: [f64; 2],
    /// Lines shorter than this are left out, in sizes of the chart.
    pub least: f64,
    /// No line is longer.
    pub most: f64,
    /// Whether lines go against the arrows from where they start, and whether with them.
    pub ways: [bool; 2],
    /// Whether a line ends where it comes near another.
    pub broken: bool,
    /// Where lines start; `None` fills the chart.
    pub starts: Option<Vec<[f64; 2]>>,
    /// Longer steps, and steps that may be further off.
    pub step_scale: f64,
    pub error_scale: f64,
}

impl Default for Streaming {
    fn default() -> Self {
        Self {
            density: [1.0, 1.0],
            least: 0.1,
            most: 4.0,
            ways: [true, true],
            broken: true,
            starts: None,
            step_scale: 1.0,
            error_scale: 1.0,
        }
    }
}

/// Places that are evenly apart along both axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lattice {
    pub size: [usize; 2],
    pub start: [f64; 2],
    pub step: [f64; 2],
}

impl Lattice {
    pub fn new(x: &[f64], y: &[f64]) -> Result<Self> {
        let axis = |v: &[f64], name: &str| {
            let n = v.len();
            if n < 2 {
                return Err(Error::value(format!("{name} has at least two values")));
            }
            let mean = (v[n - 1] - v[0]) / (n - 1) as f64;
            let even = v
                .windows(2)
                .all(|w| w[1] > w[0] && (w[1] - w[0] - mean).abs() <= 1e-8 + 1e-5 * mean.abs());
            if !even {
                return Err(Error::value(format!(
                    "the values of {name} go up in equal steps"
                )));
            }
            Ok((n, v[0], v[1] - v[0]))
        };
        let ((nx, x0, dx), (ny, y0, dy)) = (axis(x, "x")?, axis(y, "y")?);
        Ok(Self {
            size: [nx, ny],
            start: [x0, y0],
            step: [dx, dy],
        })
    }

    /// A place counted in steps, in units of the data.
    pub fn data(&self, p: [f64; 2]) -> [f64; 2] {
        [0, 1].map(|i| self.start[i] + p[i] * self.step[i])
    }

    /// Where the lattice ends along an axis.
    pub fn ends(&self, axis: usize) -> [f64; 2] {
        let last = (self.size[axis] - 1) as f64;
        [self.start[axis], self.start[axis] + last * self.step[axis]]
    }

    fn holds(&self, p: [f64; 2]) -> bool {
        (0..2).all(|i| p[i] >= 0.0 && p[i] <= (self.size[i] - 1) as f64)
    }

    /// The value between the four around this place. NaN if one of them is missing.
    pub fn sample(&self, values: &[f64], p: [f64; 2]) -> f64 {
        let [nx, ny] = self.size;
        let (x, y) = ((p[0] as usize).min(nx - 1), (p[1] as usize).min(ny - 1));
        let (xn, yn) = ((x + 1).min(nx - 1), (y + 1).min(ny - 1));
        let (s, t) = (p[0] - x as f64, p[1] - y as f64);
        let row = |r: usize| values[r * nx + x] * (1.0 - s) + values[r * nx + xn] * s;
        row(y) * (1.0 - t) + row(yn) * t
    }
}

/// Why a line ends.
enum End {
    Outside,
    Still,
}

struct Mask {
    size: [usize; 2],
    taken: Vec<bool>,
    /// Steps of the lattice to cells of the mask.
    scale: [f64; 2],
    at: Option<[usize; 2]>,
    /// The cells of the line that is being made.
    own: Vec<usize>,
}

impl Mask {
    fn cell(&self, p: [f64; 2]) -> [usize; 2] {
        [0, 1].map(|i| (p[i] * self.scale[i]).round_ties_even() as usize)
    }

    /// Takes the cell of this place. `false` if another line has it.
    fn take(&mut self, p: [f64; 2], broken: bool) -> bool {
        let cell = self.cell(p);
        if self.at == Some(cell) {
            return true;
        }
        let i = cell[1] * self.size[0] + cell[0];
        if self.taken[i] {
            return !broken;
        }
        self.taken[i] = true;
        self.own.push(i);
        self.at = Some(cell);
        true
    }
}

struct Field<'a> {
    grid: Lattice,
    /// The arrows in steps of the lattice, and their length in sizes of the chart.
    u: Vec<f64>,
    v: Vec<f64>,
    speed: Vec<f64>,
    how: &'a Streaming,
}

impl Field<'_> {
    fn way(&self, p: [f64; 2], sign: f64) -> std::result::Result<[f64; 2], End> {
        if !self.grid.holds(p) {
            return Err(End::Outside);
        }
        let speed = self.grid.sample(&self.speed, p);
        if speed.is_nan() || speed == 0.0 {
            return Err(End::Still);
        }
        let per = 1.0 / speed;
        Ok([&self.u, &self.v].map(|w| sign * self.grid.sample(w, p) * per))
    }

    /// From `start` along the arrows or against them: how long the line is, and its points.
    fn follow(
        &self,
        start: [f64; 2],
        sign: f64,
        most: f64,
        mask: &mut Mask,
    ) -> (f64, Vec<[f64; 2]>) {
        let allowed = 0.003 * self.how.error_scale;
        let longest = (1.0 / mask.size[0] as f64)
            .min(1.0 / mask.size[1] as f64)
            .min(0.1)
            * self.how.step_scale;
        let last = self.grid.size.map(|n| (n - 1) as f64);
        let (mut ds, mut total, mut at, mut line) = (longest, 0.0, start, Vec::new());
        loop {
            if self.grid.holds(at) {
                line.push(at);
            }
            let ways = self.way(at, sign).and_then(|a| {
                let next = [0, 1].map(|i| at[i] + ds * a[i]);
                self.way(next, sign).map(|b| (a, b))
            });
            let (a, b) = match ways {
                Ok(ways) => ways,
                Err(End::Still) => break,
                Err(End::Outside) => {
                    // Straight on to the edge.
                    if let Some(&end) = line.last()
                        && let Ok(way) = self.way(end, sign)
                    {
                        let to_edge = |i: usize| match way[i] {
                            0.0 => f64::INFINITY,
                            w if w < 0.0 => end[i] / -w,
                            w => (last[i] - end[i]) / w,
                        };
                        let ds = to_edge(0).min(to_edge(1));
                        line.push([0, 1].map(|i| end[i] + way[i] * ds));
                        total += ds;
                    }
                    break;
                }
            };
            let first = [0, 1].map(|i| ds * a[i]);
            let second = [0, 1].map(|i| ds * 0.5 * (a[i] + b[i]));
            let error = ((second[0] - first[0]) / last[0]).hypot((second[1] - first[1]) / last[1]);
            if error < allowed {
                at = [0, 1].map(|i| at[i] + second[i]);
                if !self.grid.holds(at) || !mask.take(at, self.how.broken) || total + ds > most {
                    break;
                }
                total += ds;
            }
            ds = if error == 0.0 {
                longest
            } else {
                longest.min(0.85 * ds * (allowed / error).sqrt())
            };
        }
        (total, line)
    }

    fn line(&self, start: [f64; 2], mask: &mut Mask) -> Option<Vec<[f64; 2]>> {
        mask.own.clear();
        if !mask.take(start, self.how.broken) {
            return None;
        }
        let both = self.how.ways == [true, true];
        let most = self.how.most / if both { 2.0 } else { 1.0 };
        let (mut total, mut line) = (0.0, Vec::new());
        if self.how.ways[0] {
            (total, line) = self.follow(start, -1.0, most, mask);
            line.reverse();
        }
        if self.how.ways[1] {
            mask.at = Some(mask.cell(start));
            let (more, rest) = self.follow(start, 1.0, most, mask);
            total += more;
            line.extend(rest.into_iter().skip(usize::from(self.how.ways[0])));
        }
        if total > self.how.least && line.len() > 1 {
            return Some(line);
        }
        for i in std::mem::take(&mut mask.own) {
            mask.taken[i] = false;
        }
        None
    }
}

/// The cells of a mask from the left bottom corner around the edge and on inwards.
fn inwards([nx, ny]: [usize; 2]) -> Vec<[usize; 2]> {
    let (nx, ny) = (nx as i64, ny as i64);
    let (mut first, mut last) = ([0, 1], [nx - 1, ny - 1]);
    let (mut at, mut side) = ([0, 0], 0);
    (0..nx * ny)
        .map(|_| {
            let cell = at;
            match side {
                0 => {
                    at[0] += 1;
                    if at[0] >= last[0] {
                        last[0] -= 1;
                        side = 1;
                    }
                }
                1 => {
                    at[1] += 1;
                    if at[1] >= last[1] {
                        last[1] -= 1;
                        side = 2;
                    }
                }
                2 => {
                    at[0] -= 1;
                    if at[0] <= first[0] {
                        first[0] += 1;
                        side = 3;
                    }
                }
                _ => {
                    at[1] -= 1;
                    if at[1] <= first[1] {
                        first[1] += 1;
                        side = 0;
                    }
                }
            }
            cell
        })
        .filter(|c| c[0] >= 0 && c[1] >= 0 && c[0] < nx && c[1] < ny)
        .map(|c| c.map(|v| v as usize))
        .collect()
}

/// Lines along the arrows `u` and `v`, in steps of the lattice: [`Lattice::data`] makes places of the data of them.
pub fn stream_lines(
    grid: Lattice,
    u: &Matrix,
    v: &Matrix,
    how: &Streaming,
) -> Result<Vec<Vec<[f64; 2]>>> {
    let [nx, ny] = grid.size;
    if [u, v].iter().any(|w| (w.cols, w.rows) != (nx, ny)) {
        return Err(Error::value(format!(
            "u and v have {ny} rows and {nx} columns, as y and x have"
        )));
    }
    if !(how.step_scale > 0.0 && how.error_scale > 0.0) {
        return Err(Error::value("the scales of steps and errors are over zero"));
    }
    if how
        .density
        .iter()
        .any(|d| !(d.is_finite() && *d * 30.0 >= 2.0))
    {
        return Err(Error::value(
            "the density is a number over zero, and not under 0.07",
        ));
    }
    let size = how.density.map(|d| (30.0 * d) as usize);
    let steps = |w: &Matrix, axis: usize| -> Vec<f64> {
        w.values
            .iter()
            .map(|v| v * (1.0 / grid.step[axis]))
            .collect()
    };
    let (u, v) = (steps(u, 0), steps(v, 1));
    let speed = u.iter().zip(&v).map(|(u, v)| {
        let (a, b) = (u / (nx - 1) as f64, v / (ny - 1) as f64);
        (a * a + b * b).sqrt()
    });
    let field = Field {
        grid,
        speed: speed.collect(),
        u,
        v,
        how,
    };
    let scale = [0, 1].map(|i| (size[i] - 1) as f64 / (grid.size[i] - 1) as f64);
    let mut mask = Mask {
        size,
        taken: vec![false; size[0] * size[1]],
        scale,
        at: None,
        own: Vec::new(),
    };
    let mut lines = Vec::new();
    if let Some(starts) = &how.starts {
        for &start in starts {
            let inside = |i: usize| {
                let [lo, hi] = grid.ends(i);
                (lo..=hi).contains(&start[i])
            };
            if !(inside(0) && inside(1)) {
                return Err(Error::value(format!(
                    "a line can't start at ({}, {}), which is beyond the data",
                    start[0], start[1]
                )));
            }
            let at = [0, 1].map(|i| {
                let steps = (start[i] - grid.start[i]) * (1.0 / grid.step[i]);
                steps.clamp(0.0, (grid.size[i] - 1) as f64)
            });
            lines.extend(field.line(at, &mut mask));
        }
        return Ok(lines);
    }
    for cell in inwards(size) {
        if !mask.taken[cell[1] * size[0] + cell[0]] {
            let start = [0, 1].map(|i| cell[i] as f64 * (1.0 / scale[i]));
            lines.extend(field.line(start, &mut mask));
        }
    }
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_go_around_a_whirl() {
        let x: Vec<f64> = (0..21).map(|i| f64::from(i) / 10.0 - 1.0).collect();
        let grid = Lattice::new(&x, &x).unwrap();
        let u = Matrix::from_fn(21, 21, |r, _| -x[r]);
        let v = Matrix::from_fn(21, 21, |_, c| x[c]);
        let lines = stream_lines(grid, &u, &v, &Streaming::default()).unwrap();
        assert!(lines.len() > 10);
        for line in &lines {
            let far = |p: &[f64; 2]| {
                let [x, y] = grid.data(*p);
                x.hypot(y)
            };
            let first = far(&line[0]);
            // The last piece may go straight to the edge.
            for p in &line[1..line.len() - 1] {
                assert!((far(p) - first).abs() < 0.12, "{first} {}", far(p));
            }
        }
    }

    #[test]
    fn gaps_and_calm_end_a_line() {
        let x: Vec<f64> = (0..5).map(f64::from).collect();
        let grid = Lattice::new(&x, &x).unwrap();
        let calm = Matrix::from_fn(5, 5, |_, _| 0.0);
        let gaps = Matrix::from_fn(5, 5, |_, _| f64::NAN);
        for w in [&calm, &gaps] {
            assert!(
                stream_lines(grid, w, w, &Streaming::default())
                    .unwrap()
                    .is_empty()
            );
        }
        assert!(Lattice::new(&[0.0, 1.0, 3.0], &x).is_err());
        let beyond = Streaming {
            starts: Some(vec![[9.0, 0.0]]),
            ..Streaming::default()
        };
        assert!(stream_lines(grid, &calm, &calm, &beyond).is_err());
    }

    #[test]
    fn the_spiral_meets_every_cell() {
        for size in [[30, 30], [5, 9], [2, 3]] {
            let mut cells = inwards(size);
            cells.sort_unstable();
            cells.dedup();
            assert!(cells.len() + 2 >= size[0] * size[1], "{size:?}");
        }
    }
}
