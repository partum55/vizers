//! Values between the points of triangles: flat in each, or smooth over all of them.

use rayon::prelude::*;

use super::Triangles;
use super::finder::{TriangleFinder, parts};
use crate::error::{Error, Result};

/// How steep smooth heights are at the points.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Slopes {
    /// So that the whole is bent as little as it can be.
    #[default]
    LeastBent,
    /// The mean of the flat triangles around the point, by their angles there. It is faster.
    Mean,
    /// These, along `x` and along `y`.
    Given(Vec<f64>, Vec<f64>),
}

/// Heights at the points of triangles, and what lies between them.
///
/// Smooth ones are those of Hsieh, Clough and Tocher: three cubic pieces in each triangle that meet without a fold, and no fold
/// at the sides either.
#[derive(Clone, Debug)]
pub struct Heights {
    finder: TriangleFinder,
    /// One for each triangle; none for those that are left out.
    pieces: Vec<Option<Piece>>,
    /// What `x` and `y` are multiplied with before all else.
    unit: [f64; 2],
}

#[derive(Clone, Debug)]
struct Piece {
    corners: [[f64; 2]; 3],
    values: [f64; 3],
    smooth: Option<Smooth>,
}

/// The heights of a net over a triangle that pulls the cubic pieces to itself.
#[derive(Clone, Copy, Debug, Default)]
struct Smooth {
    /// On side `i`, from corner `i` to the next: a third of it from its beginning, and a third from its end.
    sides: [[f64; 2]; 3],
    /// From corner `i` to the middle, a third and two thirds of the way.
    inward: [[f64; 2]; 3],
    /// Over each piece, which has the side with this number.
    over: [f64; 3],
    middle: f64,
}

fn dot(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn less(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

fn middle(c: &[[f64; 2]; 3]) -> [f64; 2] {
    [0, 1].map(|k| (c[0][k] + c[1][k] + c[2][k]) / 3.0)
}

/// How each part of a corner changes along `x` and along `y`.
fn changes(c: &[[f64; 2]; 3]) -> [[f64; 2]; 3] {
    let (a, b) = (less(c[1], c[0]), less(c[2], c[0]));
    let area = a[0] * b[1] - a[1] * b[0];
    let second = [b[1] / area, -b[0] / area];
    let third = [-a[1] / area, a[0] / area];
    [
        [-second[0] - third[0], -second[1] - third[1]],
        second,
        third,
    ]
}

impl Smooth {
    /// From the heights and the slopes at the corners. Across a side the slope goes evenly from one end to the other.
    fn new(c: &[[f64; 2]; 3], z: [f64; 3], slopes: [[f64; 2]; 3]) -> Self {
        let center = middle(c);
        let mut net = Self::default();
        for i in 0..3 {
            let j = (i + 1) % 3;
            let along = less(c[j], c[i]);
            net.sides[i] = [
                z[i] + dot(slopes[i], along) / 3.0,
                z[j] - dot(slopes[j], along) / 3.0,
            ];
            net.inward[i][0] = z[i] + dot(slopes[i], less(center, c[i])) / 3.0;
        }
        for i in 0..3 {
            let j = (i + 1) % 3;
            let along = less(c[j], c[i]);
            let across = [-along[1], along[0]];
            let own = changes(&[c[i], c[j], center]).map(|d| dot(d, across));
            let slope = (dot(slopes[i], across) + dot(slopes[j], across)) / 2.0;
            let [a, b] = net.sides[i];
            net.over[i] = (slope / 3.0 - own[0] * a - own[1] * b) / own[2];
        }
        for i in 0..3 {
            let before = (i + 2) % 3;
            net.inward[i][1] = (net.over[i] + net.over[before] + net.inward[i][0]) / 3.0;
        }
        net.middle = net.inward.iter().map(|n| n[1]).sum::<f64>() / 3.0;
        net
    }

    /// The net over the piece at side `i`, by how many thirds of the way each point is from the corners `i`, the next and the
    /// middle: `[300, 030, 003, 210, 120, 201, 021, 102, 012, 111]`.
    fn net(&self, z: &[f64; 3], i: usize) -> [f64; 10] {
        let j = (i + 1) % 3;
        let ([a, b], from, to) = (self.sides[i], self.inward[i], self.inward[j]);
        [
            z[i],
            z[j],
            self.middle,
            a,
            b,
            from[0],
            to[0],
            from[1],
            to[1],
            self.over[i],
        ]
    }
}

/// The place in such a net of what lies between three of its corners.
fn place(of: [usize; 3]) -> usize {
    let count = |k: usize| of.iter().filter(|c| **c == k).count();
    match [count(0), count(1), count(2)] {
        [3, ..] => 0,
        [_, 3, _] => 1,
        [_, _, 3] => 2,
        [2, 1, _] => 3,
        [1, 2, _] => 4,
        [2, _, 1] => 5,
        [_, 2, 1] => 6,
        [1, _, 2] => 7,
        [_, 1, 2] => 8,
        _ => 9,
    }
}

impl Piece {
    fn value(&self, p: [f64; 3]) -> f64 {
        let Some(smooth) = &self.smooth else {
            return p.iter().zip(&self.values).map(|(a, b)| a * b).sum();
        };
        let (i, w) = within(p);
        let net = smooth.net(&self.values, i);
        let mut sum = 0.0;
        for (a, u) in w.iter().enumerate() {
            for (b, v) in w.iter().enumerate() {
                for (c, t) in w.iter().enumerate() {
                    sum += u * v * t * net[place([a, b, c])];
                }
            }
        }
        sum
    }

    fn slope(&self, p: [f64; 3]) -> [f64; 2] {
        let Some(smooth) = &self.smooth else {
            let d = changes(&self.corners);
            return [0, 1].map(|k| (0..3).map(|i| d[i][k] * self.values[i]).sum());
        };
        let (i, w) = within(p);
        let net = smooth.net(&self.values, i);
        let d = changes(&[
            self.corners[i],
            self.corners[(i + 1) % 3],
            middle(&self.corners),
        ]);
        let mut sum = [0.0; 2];
        for (a, along) in d.iter().enumerate() {
            for (b, v) in w.iter().enumerate() {
                for (c, t) in w.iter().enumerate() {
                    let pull = 3.0 * v * t * net[place([a, b, c])];
                    sum = [sum[0] + along[0] * pull, sum[1] + along[1] * pull];
                }
            }
        }
        sum
    }
}

/// The piece of a triangle that holds a point, by the side that it is at, and the parts of its corners in the point.
fn within(p: [f64; 3]) -> (usize, [f64; 3]) {
    let far = (0..3).fold(0, |k, i| if p[i] < p[k] { i } else { k });
    let i = (far + 1) % 3;
    (i, [p[i] - p[far], p[(i + 1) % 3] - p[far], 3.0 * p[far]])
}

impl Heights {
    /// Each triangle is flat.
    pub fn flat(triangles: &Triangles, z: &[f64]) -> Result<Self> {
        Self::new(triangles, z, [1.0; 2], |_, _| Ok(None))
    }

    /// Without a fold anywhere.
    pub fn smooth(triangles: &Triangles, z: &[f64], slopes: &Slopes) -> Result<Self> {
        let unit = triangles.to_unit();
        Self::new(triangles, z, unit, |pieces, n| {
            let found = match slopes {
                Slopes::Given(x, y) => {
                    if x.len() != n || y.len() != n {
                        return Err(Error::value("there is one slope for each point"));
                    }
                    let pairs = x.iter().zip(y);
                    pairs.map(|(x, y)| [x / unit[0], y / unit[1]]).collect()
                }
                Slopes::Mean => mean(pieces, n),
                Slopes::LeastBent => least_bent(pieces, mean(pieces, n)),
            };
            Ok(Some(found))
        })
    }

    fn new(
        triangles: &Triangles,
        z: &[f64],
        unit: [f64; 2],
        slopes: impl Fn(&[([usize; 3], Piece)], usize) -> Result<Option<Vec<[f64; 2]>>>,
    ) -> Result<Self> {
        if z.len() != triangles.points() {
            return Err(Error::value(format!(
                "there are {} values for {} points",
                z.len(),
                triangles.points()
            )));
        }
        if z.iter().any(|v| !v.is_finite()) {
            return Err(Error::value("heights between triangles have no gaps"));
        }
        let (numbers, mut shown): (Vec<usize>, Vec<([usize; 3], Piece)>) = triangles
            .shown()
            .map(|(number, c)| {
                let corners = c.map(|i| {
                    let [x, y] = triangles.place(i);
                    [x * unit[0], y * unit[1]]
                });
                let values = c.map(|i| z[i]);
                let piece = Piece {
                    corners,
                    values,
                    smooth: None,
                };
                (number, (c, piece))
            })
            .unzip();
        if let Some(slopes) = slopes(&shown, z.len())? {
            for (c, piece) in &mut shown {
                let own = c.map(|i| slopes[i]);
                piece.smooth = Some(Smooth::new(&piece.corners, piece.values, own));
            }
        }
        let mut pieces = vec![None; triangles.corners().len()];
        for (number, (_, piece)) in numbers.into_iter().zip(shown) {
            pieces[number] = Some(piece);
        }
        Ok(Self {
            finder: triangles.finder(),
            pieces,
            unit,
        })
    }

    /// The height at a point, or nothing outside of the triangles.
    pub fn at(&self, x: f64, y: f64) -> Option<f64> {
        self.in_triangle(self.finder.find(x, y)?, x, y)
    }

    /// The height at a point of which it is known in what triangle it is.
    pub fn in_triangle(&self, triangle: usize, x: f64, y: f64) -> Option<f64> {
        let (piece, p) = self.piece(triangle, x, y)?;
        Some(piece.value(p))
    }

    /// How steep it is at a point along `x` and along `y`.
    pub fn slope_at(&self, x: f64, y: f64) -> Option<[f64; 2]> {
        let (piece, p) = self.piece(self.finder.find(x, y)?, x, y)?;
        let [dx, dy] = piece.slope(p);
        Some([dx * self.unit[0], dy * self.unit[1]])
    }

    /// The heights at many points, `NaN` outside. `triangles` says in which each point is, if that is known.
    pub fn all_at(&self, x: &[f64], y: &[f64], triangles: Option<&[usize]>) -> Vec<f64> {
        let all = x.par_iter().zip(y).enumerate();
        all.map(|(i, (&x, &y))| match triangles {
            Some(of) => of.get(i).and_then(|&t| self.in_triangle(t, x, y)),
            None => self.at(x, y),
        })
        .map(|v| v.unwrap_or(f64::NAN))
        .collect()
    }

    /// How steep it is at many points, along `x` and along `y`.
    pub fn slopes_at(&self, x: &[f64], y: &[f64]) -> (Vec<f64>, Vec<f64>) {
        let all = x.par_iter().zip(y);
        all.map(|(&x, &y)| self.slope_at(x, y).unwrap_or([f64::NAN; 2]))
            .map(|[dx, dy]| (dx, dy))
            .unzip()
    }

    fn piece(&self, triangle: usize, x: f64, y: f64) -> Option<(&Piece, [f64; 3])> {
        let piece = self.pieces.get(triangle)?.as_ref()?;
        let at = [x * self.unit[0], y * self.unit[1]];
        Some((piece, parts(&piece.corners, at)?))
    }
}

/// The mean slope at each point of the flat triangles around it. A right angle counts most, and flatter ones less again.
fn mean(pieces: &[([usize; 3], Piece)], n: usize) -> Vec<[f64; 2]> {
    let (mut sums, mut weights) = (vec![[0.0; 2]; n], vec![0.0; n]);
    for (c, piece) in pieces {
        let slope = piece.slope([1.0, 0.0, 0.0]);
        for i in 0..3 {
            let to = |j: usize| {
                let [x, y] = less(piece.corners[(i + j) % 3], piece.corners[i]);
                y.atan2(x)
            };
            let angle = ((to(2) - to(1)) / std::f64::consts::PI).rem_euclid(1.0);
            let weight = 0.5 - (angle - 0.5).abs();
            weights[c[i]] += weight;
            let sum = &mut sums[c[i]];
            *sum = [sum[0] + weight * slope[0], sum[1] + weight * slope[1]];
        }
    }
    let each = sums.into_iter().zip(weights);
    each.map(|(s, w)| if w > 0.0 { s.map(|v| v / w) } else { [0.0; 2] })
        .collect()
}

/// How much a triangle is bent by every pair of nine things: the height, and the slopes along `x` and `y`, at each corner.
fn bending(corners: &[[f64; 2]; 3]) -> [[f64; 9]; 9] {
    // For each of the nine the curves at the corners of the three pieces: across, up, and both with the weight of two.
    let mut curves = [[[[0.0; 3]; 3]; 3]; 9];
    let mut areas = [0.0; 3];
    for (k, curves) in curves.iter_mut().enumerate() {
        let (mut z, mut slopes) = ([0.0; 3], [[0.0; 2]; 3]);
        match k % 3 {
            0 => z[k / 3] = 1.0,
            way => slopes[k / 3][way - 1] = 1.0,
        }
        let smooth = Smooth::new(corners, z, slopes);
        for side in 0..3 {
            let own = [corners[side], corners[(side + 1) % 3], middle(corners)];
            let (a, b) = (less(own[1], own[0]), less(own[2], own[0]));
            areas[side] = (a[0] * b[1] - a[1] * b[0]).abs() / 2.0;
            let (net, d) = (smooth.net(&z, side), changes(&own));
            for (corner, curve) in curves[side].iter_mut().enumerate() {
                let along = |u: usize, v: usize| {
                    let pairs = (0..9).map(|i| (i / 3, i % 3));
                    let pull = pairs.map(|(r, s)| d[r][u] * d[s][v] * net[place([corner, r, s])]);
                    6.0 * pull.sum::<f64>()
                };
                *curve = [
                    along(0, 0),
                    along(1, 1),
                    std::f64::consts::SQRT_2 * along(0, 1),
                ];
            }
        }
    }
    // They change evenly over a piece, and so do their products by the rule for two such.
    let both = |p: &[[[f64; 3]; 3]; 3], q: &[[[f64; 3]; 3]; 3]| -> f64 {
        let of = |side: usize, way: usize| {
            let (p, q) = (&p[side], &q[side]);
            let sum = |c: &[[f64; 3]; 3]| c.iter().map(|v| v[way]).sum::<f64>();
            let same: f64 = p.iter().zip(q).map(|(a, b)| a[way] * b[way]).sum();
            areas[side] / 12.0 * (sum(p) * sum(q) + same)
        };
        (0..9).map(|i| of(i / 3, i % 3)).sum()
    };
    std::array::from_fn(|i| std::array::from_fn(|j| both(&curves[i], &curves[j])))
}

/// The slopes with which the whole is bent the least, found step by step from a first guess.
fn least_bent(pieces: &[([usize; 3], Piece)], guess: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    let stiff: Vec<[[f64; 9]; 9]> = pieces
        .par_iter()
        .map(|(_, piece)| bending(&piece.corners))
        .collect();
    let n = 2 * guess.len();
    // Each triangle has six unknown slopes: this is where they are among its nine things, and among all.
    let ours = |c: &[usize; 3], k: usize| (3 * (k / 2) + 1 + k % 2, 2 * c[k / 2] + k % 2);
    let pull = |v: &[f64]| {
        let mut out = vec![0.0; n];
        for ((c, _), m) in pieces.iter().zip(&stiff) {
            for (i, to) in (0..6).map(|k| ours(c, k)) {
                let row = (0..6).map(|k| ours(c, k));
                out[to] += row.map(|(j, from)| m[i][j] * v[from]).sum::<f64>();
            }
        }
        out
    };
    let (mut rest, mut own) = (vec![0.0; n], vec![0.0; n]);
    for ((c, piece), m) in pieces.iter().zip(&stiff) {
        for (i, to) in (0..6).map(|k| ours(c, k)) {
            rest[to] -= (0..3).map(|j| m[i][3 * j] * piece.values[j]).sum::<f64>();
            own[to] += m[i][i];
        }
    }
    let size = |v: &[f64]| v.iter().map(|a| a * a).sum::<f64>();
    let whole = size(&rest).max(f64::MIN_POSITIVE);
    let mut found: Vec<f64> = guess.into_iter().flatten().collect();
    for (r, p) in rest.iter_mut().zip(pull(&found)) {
        *r -= p;
    }
    let eased = |rest: &[f64]| -> Vec<f64> {
        let each = rest.iter().zip(&own);
        each.map(|(r, d)| if *d > 0.0 { r / d } else { 0.0 })
            .collect()
    };
    let product = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
    let mut way = eased(&rest);
    let mut force = product(&rest, &way);
    for _ in 0..(4 * n).max(100) {
        if size(&rest) <= 1e-24 * whole {
            break;
        }
        let pulled = pull(&way);
        let against = product(&way, &pulled);
        if against <= 0.0 {
            break;
        }
        let step = force / against;
        for i in 0..n {
            found[i] += step * way[i];
            rest[i] -= step * pulled[i];
        }
        let next = eased(&rest);
        let stronger = product(&rest, &next);
        let keep = stronger / force;
        force = stronger;
        way.iter_mut()
            .zip(next)
            .for_each(|(w, e)| *w = e + keep * *w);
    }
    found.as_chunks::<2>().0.to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scattered() -> Triangles {
        let all = (0..60).map(|i| f64::from(i) * 0.618_034);
        let x: Vec<f64> = all.clone().map(|a| (a * 1.7).fract()).collect();
        let y = all.map(|a| 3.0 * (a * 2.9).fract()).collect();
        Triangles::between(x, y).unwrap()
    }

    fn of(t: &Triangles, f: impl Fn([f64; 2]) -> f64) -> Vec<f64> {
        (0..t.points()).map(|i| f(t.place(i))).collect()
    }

    #[test]
    fn a_plane_stays_a_plane() {
        let t = scattered();
        let z = of(&t, |[x, y]| 2.0 * x - y + 3.0);
        let all = [
            Heights::flat(&t, &z).unwrap(),
            Heights::smooth(&t, &z, &Slopes::LeastBent).unwrap(),
            Heights::smooth(&t, &z, &Slopes::Mean).unwrap(),
        ];
        for h in all {
            assert!((h.at(0.5, 1.5).unwrap() - 2.5).abs() < 1e-9);
            let [dx, dy] = h.slope_at(0.4, 1.2).unwrap();
            assert!((dx - 2.0).abs() < 1e-7 && (dy + 1.0).abs() < 1e-7);
            assert_eq!(h.at(50.0, 0.0), None);
        }
    }

    #[test]
    fn smooth_heights_have_no_fold_at_a_side() {
        let t = scattered();
        let z = of(&t, |[x, y]| (3.0 * x).sin() * y);
        let h = Heights::smooth(&t, &z, &Slopes::LeastBent).unwrap();
        let (number, [a, b, _]) = t.shown().nth(7).unwrap();
        let (p, q) = (t.place(a), t.place(b));
        let at = |s: f64| {
            let side = [p[0] + 0.3 * (q[0] - p[0]), p[1] + 0.3 * (q[1] - p[1])];
            let across = [q[1] - p[1], p[0] - q[0]];
            [side[0] + s * across[0], side[1] + s * across[1]]
        };
        let (inside, outside) = (at(-1e-6), at(1e-6));
        assert_eq!(t.finder().find(inside[0], inside[1]), Some(number));
        if let Some(steep) = h.slope_at(outside[0], outside[1]) {
            let own = h.slope_at(inside[0], inside[1]).unwrap();
            assert!((steep[0] - own[0]).abs() < 1e-3 && (steep[1] - own[1]).abs() < 1e-3);
        }
    }

    #[test]
    fn what_does_not_fit_is_refused() {
        let t = scattered();
        assert!(Heights::flat(&t, &[1.0]).is_err());
        let mut z = of(&t, |p| p[0]);
        z[3] = f64::NAN;
        assert!(Heights::smooth(&t, &z, &Slopes::Mean).is_err());
        let few = Slopes::Given(vec![0.0], vec![0.0]);
        assert!(Heights::smooth(&t, &of(&t, |p| p[1]), &few).is_err());
    }
}
