//! Which triangle a point is in.

use super::Triangles;

/// Finds the triangles in which points are. It is made once for many points: see [`Triangles::finder`].
#[derive(Clone, Debug)]
pub struct TriangleFinder {
    corners: Vec<[[f64; 2]; 3]>,
    numbers: Vec<usize>,
    /// The page of all of them, in cells with the triangles that reach into each.
    low: [f64; 2],
    step: [f64; 2],
    size: usize,
    cells: Vec<Vec<u32>>,
}

/// How much of a triangle a point may be outside of it: sides have no width, and points on them count as inside.
const NEAR: f64 = 1e-12;

impl TriangleFinder {
    pub(super) fn new(triangles: &Triangles) -> Self {
        let (numbers, corners): (Vec<usize>, Vec<[[f64; 2]; 3]>) = triangles
            .shown()
            .map(|(i, c)| (i, c.map(|p| triangles.place(p))))
            .unzip();
        let all = || corners.iter().flatten();
        let end = |k: usize, f: fn(f64, f64) -> f64, from: f64| all().map(|p| p[k]).fold(from, f);
        let low = [0, 1].map(|k| end(k, f64::min, f64::INFINITY));
        let high = [0, 1].map(|k| end(k, f64::max, f64::NEG_INFINITY));
        let size = (corners.len() as f64).sqrt().ceil().clamp(1.0, 1024.0) as usize;
        let step = [0, 1].map(|k| ((high[k] - low[k]) / size as f64).max(f64::MIN_POSITIVE));
        let mut found = Self {
            corners,
            numbers,
            low,
            step,
            size,
            cells: vec![Vec::new(); size * size],
        };
        for (i, c) in found.corners.iter().enumerate() {
            let reach = |k: usize| {
                let of = |f: fn(f64, f64) -> f64, from| c.iter().map(|p| p[k]).fold(from, f);
                let first = found.cell(k, of(f64::min, f64::INFINITY));
                (first, found.cell(k, of(f64::max, f64::NEG_INFINITY)))
            };
            let ((left, right), (below, above)) = (reach(0), reach(1));
            for row in below..=above {
                for column in left..=right {
                    found.cells[row * size + column].push(i as u32);
                }
            }
        }
        found
    }

    fn cell(&self, axis: usize, at: f64) -> usize {
        (((at - self.low[axis]) / self.step[axis]).max(0.0) as usize).min(self.size - 1)
    }

    /// The number of the triangle that holds the point, or nothing outside of all.
    pub fn find(&self, x: f64, y: f64) -> Option<usize> {
        if self.corners.is_empty() || !x.is_finite() || !y.is_finite() {
            return None;
        }
        let cell = &self.cells[self.cell(1, y) * self.size + self.cell(0, x)];
        let holds = |i: &&u32| {
            let least = |parts: [f64; 3]| parts.iter().copied().fold(f64::INFINITY, f64::min);
            parts(&self.corners[**i as usize], [x, y]).is_some_and(|p| least(p) >= -NEAR)
        };
        cell.iter().find(holds).map(|i| self.numbers[*i as usize])
    }
}

/// How much of each corner there is in a point; nothing in a triangle that has no area.
pub(super) fn parts(c: &[[f64; 2]; 3], [x, y]: [f64; 2]) -> Option<[f64; 3]> {
    let [a, b] = [1, 2].map(|i| [c[i][0] - c[0][0], c[i][1] - c[0][1]]);
    let area = a[0] * b[1] - a[1] * b[0];
    let p = [x - c[0][0], y - c[0][1]];
    let second = (p[0] * b[1] - p[1] * b[0]) / area;
    let third = (a[0] * p[1] - a[1] * p[0]) / area;
    let found = [1.0 - second - third, second, third];
    found.iter().all(|v| v.is_finite()).then_some(found)
}
