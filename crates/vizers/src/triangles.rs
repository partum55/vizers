//! Points joined to triangles, contours of values on them, and what lies between the values.

mod finder;
mod finer;
mod heights;

pub use finder::TriangleFinder;
pub use heights::{Heights, Slopes};

use crate::contour::{Field, Stop, cut_ring, ring_pieces};
use crate::error::{Error, Result};

/// Points with triangles between them.
#[derive(Clone, Debug, PartialEq)]
pub struct Triangles {
    pub(crate) x: Vec<f64>,
    pub(crate) y: Vec<f64>,
    /// The corners of each by the numbers of the points, against the clock where `x` goes right and `y` up.
    corners: Vec<[usize; 3]>,
    /// The triangles that are left out; empty for none.
    hidden: Vec<bool>,
}

impl Triangles {
    /// Joins points so that no circle around a triangle holds another point, as Delaunay does.
    pub fn between(x: Vec<f64>, y: Vec<f64>) -> Result<Self> {
        check(&x, &y)?;
        let points: Vec<delaunator::Point> = x
            .iter()
            .zip(&y)
            .map(|(&x, &y)| delaunator::Point { x, y })
            .collect();
        let found = delaunator::triangulate(&points).triangles;
        let (corners, _) = found.as_chunks::<3>();
        if corners.is_empty() {
            return Err(Error::value(
                "triangles need at least three points that are not on one line",
            ));
        }
        Self::new(x, y, corners.to_vec())
    }

    /// These triangles, by the numbers of their corners.
    pub fn new(x: Vec<f64>, y: Vec<f64>, mut corners: Vec<[usize; 3]>) -> Result<Self> {
        check(&x, &y)?;
        if let Some(i) = corners.iter().flatten().find(|i| **i >= x.len()) {
            return Err(Error::value(format!(
                "a triangle has the point {i}, and there are {}",
                x.len()
            )));
        }
        for c in &mut corners {
            let [a, b, d] = *c;
            if (x[b] - x[a]) * (y[d] - y[a]) - (x[d] - x[a]) * (y[b] - y[a]) < 0.0 {
                *c = [a, d, b];
            }
        }
        Ok(Self {
            x,
            y,
            corners,
            hidden: Vec::new(),
        })
    }

    /// Leaves out the triangles for which this holds.
    pub fn hide(&mut self, hidden: Vec<bool>) -> Result<&mut Self> {
        if !hidden.is_empty() && hidden.len() != self.corners.len() {
            return Err(Error::value(format!(
                "the mask has {} values for {} triangles",
                hidden.len(),
                self.corners.len()
            )));
        }
        self.hidden = hidden;
        Ok(self)
    }

    /// How many points there are.
    pub fn points(&self) -> usize {
        self.x.len()
    }

    pub fn place(&self, i: usize) -> [f64; 2] {
        [self.x[i], self.y[i]]
    }

    /// All triangles, also those that are left out.
    pub fn corners(&self) -> &[[usize; 3]] {
        &self.corners
    }

    /// The triangles that are shown, with their numbers.
    pub fn shown(&self) -> impl Iterator<Item = (usize, [usize; 3])> {
        let all = self.corners.iter().copied().enumerate();
        all.filter(|(i, _)| !self.hidden.get(*i).copied().unwrap_or(false))
    }

    /// The sides of all triangles that are shown, each once.
    pub fn edges(&self) -> Vec<[usize; 2]> {
        let sides = self
            .shown()
            .flat_map(|(_, [a, b, c])| [[a, b], [b, c], [c, a]]);
        let mut all: Vec<[usize; 2]> = sides.map(|[a, b]| [a.min(b), a.max(b)]).collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    /// What finds the triangle of a point.
    pub fn finder(&self) -> TriangleFinder {
        TriangleFinder::new(self)
    }

    /// The triangle beyond each side: after the first corner, the second and the third.
    pub fn neighbours(&self) -> Vec<[Option<usize>; 3]> {
        let mut sides: Vec<([usize; 2], usize, usize)> = self
            .shown()
            .flat_map(|(i, c)| {
                [0, 1, 2].map(|k| {
                    let (a, b) = (c[k], c[(k + 1) % 3]);
                    ([a.min(b), a.max(b)], i, k)
                })
            })
            .collect();
        sides.sort_unstable();
        let mut found = vec![[None; 3]; self.corners.len()];
        for pair in sides.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if a.0 == b.0 {
                found[a.1][a.2] = Some(b.1);
                found[b.1][b.2] = Some(a.1);
            }
        }
        found
    }
}

fn check(x: &[f64], y: &[f64]) -> Result<()> {
    if x.len() != y.len() {
        return Err(Error::value(format!(
            "x has {} values and y has {}",
            x.len(),
            y.len()
        )));
    }
    if x.iter().chain(y).any(|v| !v.is_finite()) {
        return Err(Error::value("the points of triangles have no gaps"));
    }
    Ok(())
}

/// A value for each point of triangles.
pub struct Sloped<'a> {
    triangles: &'a Triangles,
    values: &'a [f64],
    /// The sides of the triangles in order, and how many have each.
    edges: Vec<[usize; 2]>,
    uses: Vec<u8>,
}

impl<'a> Sloped<'a> {
    /// There are as many values as points.
    pub fn new(triangles: &'a Triangles, values: &'a [f64]) -> Self {
        let edges = triangles.edges();
        let mut uses = vec![0; edges.len()];
        for (_, [a, b, c]) in triangles.shown() {
            if [a, b, c].iter().all(|i| values[*i].is_finite()) {
                for (a, b) in [(a, b), (b, c), (c, a)] {
                    if let Ok(e) = edges.binary_search(&[a.min(b), a.max(b)]) {
                        uses[e] += 1;
                    }
                }
            }
        }
        Self {
            triangles,
            values,
            edges,
            uses,
        }
    }
}

// A key is that of a point, or after all points two for each side: where it crosses the lower level, and the higher one.
impl Field for Sloped<'_> {
    fn pieces(&self, low: f64, high: f64, outline: bool) -> Vec<(u64, u64)> {
        let n = self.triangles.points() as u64;
        let (mut pieces, mut stops) = (Vec::new(), Vec::<Stop>::with_capacity(12));
        for (_, corners) in self.triangles.shown() {
            let values = corners.map(|i| self.values[i]);
            if values.iter().any(|v| !v.is_finite()) {
                continue;
            }
            let (min, max) = (
                values.iter().copied().fold(f64::INFINITY, f64::min),
                values.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            );
            if max <= low || min > high {
                continue;
            }
            let ring = [0, 1, 2].map(|k| {
                let (a, b) = (corners[k], corners[(k + 1) % 3]);
                let edge = self
                    .edges
                    .binary_search(&[a.min(b), a.max(b)])
                    .unwrap_or_default();
                let key = n + 2 * edge as u64;
                (a as u64, values[k], (key, self.uses[edge] < 2))
            });
            ring_pieces(&ring, low, high, outline, &mut stops, &mut pieces);
        }
        pieces
    }

    fn end(&self, key: u64, low: f64, high: f64) -> [f64; 2] {
        let n = self.triangles.points() as u64;
        if key < n {
            return self.triangles.place(key as usize);
        }
        let [a, b] = self.edges[((key - n) / 2) as usize];
        let level = if (key - n).is_multiple_of(2) {
            low
        } else {
            high
        };
        let t = ((level - self.values[a]) / (self.values[b] - self.values[a])).clamp(0.0, 1.0);
        let (p, q) = (self.triangles.place(a), self.triangles.place(b));
        [p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])]
    }

    fn tiles(&self, low: f64, high: f64) -> Vec<Vec<[f64; 2]>> {
        let mut out = Vec::new();
        for (_, corners) in self.triangles.shown() {
            let ring = corners.map(|i| (self.triangles.place(i), self.values[i]));
            if ring.iter().all(|c| c.1.is_finite()) {
                cut_ring(&ring, low, high, &mut out);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Triangles {
        Triangles::between(vec![0.0, 1.0, 1.0, 0.0, 0.5], vec![0.0, 0.0, 1.0, 1.0, 0.5]).unwrap()
    }

    fn area(points: &[[f64; 2]]) -> f64 {
        let n = points.len();
        let cross = |i: usize| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a[0] * b[1] - a[1] * b[0]
        };
        (0..n).map(cross).sum::<f64>() / 2.0
    }

    #[test]
    fn a_point_in_a_square_makes_four() {
        let t = square();
        assert_eq!((t.corners().len(), t.edges().len()), (4, 8));
        for (_, c) in t.shown() {
            assert!(area(&c.map(|i| t.place(i))) > 0.0);
        }
        let beside = t.neighbours();
        assert!(beside.iter().all(|n| n.iter().flatten().count() == 2));
    }

    #[test]
    fn points_on_a_line_have_no_triangles() {
        let line = vec![0.0, 1.0, 2.0];
        assert!(Triangles::between(line.clone(), line).is_err());
        assert!(Triangles::between(vec![0.0, 1.0], vec![0.0, 1.0]).is_err());
        assert!(Triangles::new(vec![0.0; 3], vec![0.0; 3], vec![[0, 1, 3]]).is_err());
        assert!(Triangles::between(vec![0.0, f64::NAN, 1.0], vec![0.0, 1.0, 0.0]).is_err());
    }

    #[test]
    fn bands_fill_what_lies_between() {
        let t = square();
        // A pyramid: 1 in the middle, 0 around.
        let z = [0.0, 0.0, 0.0, 0.0, 1.0];
        let sloped = Sloped::new(&t, &z);
        let lines = sloped.lines(0.5);
        assert!(lines.len() == 1 && lines[0].closed);
        assert!((area(&lines[0].points) - 0.25).abs() < 1e-12);
        let sum = |low, high| -> f64 {
            let band = sloped.band(low, high);
            band.iter().map(|c| area(&c.points)).sum()
        };
        assert!((sum(0.5, 1.0) - 0.25).abs() < 1e-12);
        assert!((sum(-1.0, 0.5) - 0.75).abs() < 1e-12);
        assert!((sum(f64::NEG_INFINITY, f64::INFINITY) - 1.0).abs() < 1e-12);
        for (low, high) in [(0.5, 1.0), (0.2, 0.6), (-1.0, 0.5)] {
            let tiles: f64 = sloped.tiles(low, high).iter().map(|t| area(t)).sum();
            assert!((tiles - sum(low, high)).abs() < 1e-12);
        }
    }

    #[test]
    fn hidden_triangles_leave_a_hole() {
        let mut t = square();
        t.hide(vec![true, false, false, false]).unwrap();
        let z = [1.0; 5];
        let band = Sloped::new(&t, &z).band(0.0, 2.0);
        let all: f64 = band.iter().map(|c| area(&c.points)).sum();
        assert!((all - 0.75).abs() < 1e-12);
        assert!(t.hide(vec![true]).is_err());
    }
}
