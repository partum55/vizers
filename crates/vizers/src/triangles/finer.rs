//! More triangles in place of few, and triangles that are too thin.

use super::Triangles;

impl Triangles {
    /// Parts every triangle into four by the middles of its sides, so many times. With each new point comes the number of a
    /// triangle that it was in. What was left out stays so.
    pub fn finer(&self, times: usize) -> (Self, Vec<usize>) {
        let mut found = self.clone();
        let mut from: Vec<usize> = (0..self.corners.len()).collect();
        for _ in 0..times {
            found = found.parted();
            from = from.iter().flat_map(|&i| [i; 4]).collect();
        }
        let mut owners = vec![0; found.points()];
        // A point between two triangles belongs to one that is shown, if one is.
        let hidden = |i: usize| self.hidden.get(i).copied().unwrap_or(false);
        for shown in [false, true] {
            for (corners, &i) in found.corners.iter().zip(&from) {
                if hidden(i) != shown {
                    corners.iter().for_each(|&p| owners[p] = i);
                }
            }
        }
        (found, owners)
    }

    fn parted(&self) -> Self {
        let whole = Self {
            hidden: Vec::new(),
            ..self.clone()
        };
        let beside = whole.neighbours();
        let (mut x, mut y) = (self.x.clone(), self.y.clone());
        let mut middles = vec![[0; 3]; self.corners.len()];
        // Of two triangles with one side, the later makes its middle.
        for side in 0..3 {
            for (i, c) in self.corners.iter().enumerate() {
                if beside[i][side].is_none_or(|other| other < i) {
                    let (a, b) = (c[side], c[(side + 1) % 3]);
                    middles[i][side] = x.len();
                    x.push((self.x[a] + self.x[b]) / 2.0);
                    y.push((self.y[a] + self.y[b]) / 2.0);
                }
            }
        }
        for i in 0..self.corners.len() {
            for side in 0..3 {
                if let Some(other) = beside[i][side].filter(|&other| other > i) {
                    let same = beside[other].iter().position(|n| *n == Some(i));
                    middles[i][side] = same.map_or(0, |s| middles[other][s]);
                }
            }
        }
        let parts = self.corners.iter().zip(&middles);
        let corners = parts.flat_map(|(&[a, b, c], &[ab, bc, ca])| {
            [[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]
        });
        let corners = corners.collect();
        let hidden = self.hidden.iter().flat_map(|&h| [h; 4]).collect();
        Self {
            x,
            y,
            corners,
            hidden,
        }
    }

    /// What `x` and `y` are multiplied with so that the triangles that are shown fill a square with sides of 1.
    pub fn to_unit(&self) -> [f64; 2] {
        let used = || self.shown().flat_map(|(_, c)| c);
        [&self.x, &self.y].map(|all| {
            let low = used().map(|i| all[i]).fold(f64::INFINITY, f64::min);
            let high = used().map(|i| all[i]).fold(f64::NEG_INFINITY, f64::max);
            1.0 / (high - low)
        })
    }

    /// How round each triangle is: the radius of the circle in it over that of the circle around it, which is 0.5 where all
    /// sides are equal, and 0 on a line. With `in_unit` they are measured as they are in a square that they fill.
    pub fn roundness(&self, in_unit: bool) -> Vec<f64> {
        let [kx, ky] = if in_unit { self.to_unit() } else { [1.0; 2] };
        let side =
            |a: usize, b: usize| ((self.x[a] - self.x[b]) * kx).hypot((self.y[a] - self.y[b]) * ky);
        let of = |&[a, b, c]: &[usize; 3]| {
            let (p, q, r) = (side(a, b), side(b, c), side(c, a));
            let found = (p + q - r) * (q + r - p) * (r + p - q) / (2.0 * p * q * r);
            if found.is_finite() {
                found.max(0.0)
            } else {
                0.0
            }
        };
        self.corners.iter().map(of).collect()
    }

    /// Which triangles to leave out so that none at the border is less round than this. Such a triangle bares those beside
    /// it, which are looked at in their turn; flat ones in the middle stay. What is left out already stays so.
    pub fn flat_at_border(&self, least: f64, in_unit: bool) -> Vec<bool> {
        let thin = self.roundness(in_unit);
        let thin: Vec<bool> = thin.into_iter().map(|r| r < least).collect();
        let mut out = self.hidden.clone();
        out.resize(self.corners.len(), false);
        let beside = self.neighbours();
        let bare = |i: usize| beside[i].iter().any(Option::is_none);
        let mut next: Vec<usize> = (0..thin.len())
            .filter(|&i| thin[i] && !out[i] && bare(i))
            .collect();
        while let Some(i) = next.pop() {
            if !out[i] && thin[i] {
                out[i] = true;
                next.extend(beside[i].iter().flatten());
            }
        }
        out
    }
}
