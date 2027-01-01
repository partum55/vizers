//! Counting: rules for bins, histograms of several data sets, counts on a grid and in hexagons, and shares up to a value.

use super::{finite, mean, quantile};
use crate::data::{Bins, bin_edges, histogram};
use crate::error::{Error, Result};
use crate::matrix::Matrix;

/// How wide the bins of a histogram are, by a rule of NumPy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BinRule {
    /// The narrower of `Fd` and `Sturges`.
    #[default]
    Auto,
    /// By the quartiles, so that outliers do not matter: Freedman and Diaconis.
    Fd,
    Doane,
    Scott,
    /// The number that leaves the least error, by trying: Stone.
    Stone,
    Rice,
    Sturges,
    Sqrt,
}

impl BinRule {
    pub fn parse(name: &str) -> Result<Self> {
        Ok(match name {
            "auto" => Self::Auto,
            "fd" => Self::Fd,
            "doane" => Self::Doane,
            "scott" => Self::Scott,
            "stone" => Self::Stone,
            "rice" => Self::Rice,
            "sturges" => Self::Sturges,
            "sqrt" => Self::Sqrt,
            _ => {
                return Err(Error::value(format!(
                    "{name:?} is no rule for bins: take 'auto', 'fd', 'doane', 'scott', 'stone', 'rice', 'sturges' or 'sqrt'"
                )));
            }
        })
    }

    /// The width of a bin, or 0 where the rule has none.
    fn width(self, data: &[f64], sorted: &[f64], ends: (f64, f64)) -> f64 {
        let n = data.len() as f64;
        let spread = sorted[sorted.len() - 1] - sorted[0];
        let deviation = || {
            let m = mean(data);
            (data.iter().map(|v| (v - m).powi(2)).sum::<f64>() / n).sqrt()
        };
        match self {
            Self::Sqrt => spread / n.sqrt(),
            Self::Sturges => spread / (n.log2() + 1.0),
            Self::Rice => spread / (2.0 * n.cbrt()),
            Self::Scott => (24.0 * std::f64::consts::PI.sqrt() / n).cbrt() * deviation(),
            Self::Fd => 2.0 * (quantile(sorted, 0.75) - quantile(sorted, 0.25)) / n.cbrt(),
            Self::Auto => {
                let sturges = Self::Sturges.width(data, sorted, ends);
                match Self::Fd.width(data, sorted, ends) {
                    0.0 => sturges,
                    fd => fd.min(sturges),
                }
            }
            Self::Doane => {
                let (m, s) = (mean(data), deviation());
                if data.len() < 3 || s <= 0.0 {
                    return 0.0;
                }
                let skew = data.iter().map(|v| ((v - m) / s).powi(3)).sum::<f64>() / n;
                let usual = (6.0 * (n - 2.0) / ((n + 1.0) * (n + 3.0))).sqrt();
                spread / (1.0 + n.log2() + (1.0 + skew.abs() / usual).log2())
            }
            Self::Stone => {
                if data.len() < 2 || spread == 0.0 {
                    return 0.0;
                }
                let error = |bins: usize| {
                    let counts = histogram(data, &Bins::Count(bins), Some(ends), false);
                    let squares = counts.map_or(0.0, |h| {
                        h.counts.iter().map(|c| (c / n).powi(2)).sum::<f64>()
                    });
                    (2.0 - (n + 1.0) * squares) / (spread / bins as f64)
                };
                let most = 100.max(n.sqrt() as usize);
                let tried = (1..=most).map(|bins| (error(bins), bins));
                let best = tried.reduce(|a, b| if b.0 < a.0 { b } else { a });
                spread / best.map_or(1, |b| b.1) as f64
            }
        }
    }

    /// How many bins there are between these ends. Whole numbers have no bin narrower than 1.
    pub(crate) fn count(self, data: &[f64], ends: (f64, f64)) -> usize {
        if data.is_empty() {
            return 1;
        }
        let mut sorted = data.to_vec();
        sorted.sort_by(f64::total_cmp);
        let mut width = self.width(data, &sorted, ends);
        if width < 1.0 && width > 0.0 && data.iter().all(|v| v.fract() == 0.0) {
            width = 1.0;
        }
        if width > 0.0 {
            ((ends.1 - ends.0) / width).ceil().clamp(1.0, 1e6) as usize
        } else {
            1
        }
    }
}

/// What is asked of a histogram beyond its bins.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Counting {
    /// Where the first bin begins and the last one ends; `None` is the data.
    pub range: Option<(f64, f64)>,
    /// Makes the area of all bars 1, of each data set or of all if they are `stacked`.
    pub density: bool,
    /// Counts each data set on top of those before it.
    pub stacked: bool,
    pub cumulative: Cumulative,
    /// What each value counts for, for each data set; empty for 1.
    pub weights: Vec<Vec<f64>>,
}

/// Whether a bin holds what is in those beside it too.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cumulative {
    #[default]
    No,
    /// All before it.
    Up,
    /// All after it.
    Down,
}

/// Counts of several data sets in the same bins.
#[derive(Clone, Debug, PartialEq)]
pub struct Histograms {
    /// The counts of each data set. If they are stacked, those before it are in them.
    pub tops: Vec<Vec<f64>>,
    pub edges: Vec<f64>,
}

/// Which of these bins a value is in. Every bin has its left edge, and the last one both.
fn bin_of(edges: &[f64], v: f64) -> Option<usize> {
    let last = edges.len() - 1;
    (v >= edges[0] && v <= edges[last])
        .then(|| (edges.partition_point(|&e| e <= v) - 1).min(last - 1))
}

/// Histograms of several data sets in bins that all share, as matplotlib's `hist` counts them.
pub fn histograms(groups: &[Vec<f64>], bins: &Bins, how: &Counting) -> Result<Histograms> {
    if !how.weights.is_empty() {
        let same = |(g, w): (&Vec<f64>, &Vec<f64>)| g.len() == w.len();
        if how.weights.len() != groups.len() || !groups.iter().zip(&how.weights).all(same) {
            return Err(Error::value("there are as many weights as data"));
        }
        if matches!(bins, Bins::Rule(_)) {
            return Err(Error::value("no rule finds the bins of data with weights"));
        }
    }
    let all: Vec<f64> = groups.iter().flatten().copied().collect();
    let edges = bin_edges(&all, bins, how.range)?;
    let n = edges.len() - 1;
    let wide = |i: usize| edges[i + 1] - edges[i];
    let count = |(g, data): (usize, &Vec<f64>)| {
        let mut counts = vec![0.0; n];
        for (k, &v) in data.iter().enumerate() {
            if let Some(i) = bin_of(&edges, v) {
                counts[i] += how.weights.get(g).map_or(1.0, |w| w[k]);
            }
        }
        counts
    };
    let mut tops: Vec<Vec<f64>> = groups.iter().enumerate().map(count).collect();
    if how.stacked {
        for g in 1..tops.len() {
            for i in 0..n {
                tops[g][i] += tops[g - 1][i];
            }
        }
    }
    if how.density {
        let sums: Vec<f64> = tops.iter().map(|t| t.iter().sum()).collect();
        let last = sums.last().copied().unwrap_or(0.0);
        for (top, own) in tops.iter_mut().zip(sums) {
            let total = if how.stacked { last } else { own };
            for (i, v) in top.iter_mut().enumerate() {
                *v = if total != 0.0 && wide(i) > 0.0 {
                    *v / total / wide(i)
                } else {
                    0.0
                };
            }
        }
    }
    if how.cumulative != Cumulative::No {
        for top in &mut tops {
            let mut sum = 0.0;
            for k in 0..n {
                let i = if how.cumulative == Cumulative::Up {
                    k
                } else {
                    n - 1 - k
                };
                sum += top[i] * if how.density { wide(i) } else { 1.0 };
                top[i] = sum;
            }
        }
    }
    Ok(Histograms { tops, edges })
}

/// Counts of pairs on a grid.
#[derive(Clone, Debug, PartialEq)]
pub struct Histogram2 {
    /// A row for each bin of `y`, and a column for each of `x`.
    pub counts: Matrix,
    pub x_edges: Vec<f64>,
    pub y_edges: Vec<f64>,
}

/// Counts pairs as `numpy.histogram2d` does, with the rows and columns of a picture.
pub fn histogram2(
    x: &[f64],
    y: &[f64],
    bins: [&Bins; 2],
    range: [Option<(f64, f64)>; 2],
    density: bool,
    weights: Option<&[f64]>,
) -> Result<Histogram2> {
    if x.len() != y.len() || weights.is_some_and(|w| w.len() != x.len()) {
        return Err(Error::value("x, y and the weights are equally long"));
    }
    let x_edges = bin_edges(x, bins[0], range[0])?;
    let y_edges = bin_edges(y, bins[1], range[1])?;
    let mut counts = Matrix::from_fn(y_edges.len() - 1, x_edges.len() - 1, |_, _| 0.0);
    for i in 0..x.len() {
        if let (Some(c), Some(r)) = (bin_of(&x_edges, x[i]), bin_of(&y_edges, y[i])) {
            counts.values[r * counts.cols + c] += weights.map_or(1.0, |w| w[i]);
        }
    }
    if density {
        let total: f64 = counts.values.iter().sum();
        for r in 0..counts.rows {
            for c in 0..counts.cols {
                let area = (x_edges[c + 1] - x_edges[c]) * (y_edges[r + 1] - y_edges[r]);
                let v = &mut counts.values[r * counts.cols + c];
                *v = if total > 0.0 && area > 0.0 {
                    *v / total / area
                } else {
                    0.0
                };
            }
        }
    }
    Ok(Histogram2 {
        counts,
        x_edges,
        y_edges,
    })
}

/// Points sorted into hexagons.
#[derive(Clone, Debug, PartialEq)]
pub struct HexBins {
    /// The middle of each hexagon that has a point.
    pub middles: Vec<[f64; 2]>,
    /// The points in each, by their number.
    pub points: Vec<Vec<usize>>,
    /// From one middle to the next, across and up.
    pub step: [f64; 2],
}

/// Ends that are not one point.
fn apart(lo: f64, hi: f64) -> (f64, f64) {
    if lo == hi {
        let more = if lo == 0.0 { 0.1 } else { 0.1 * lo.abs() };
        return (lo - more, hi + more);
    }
    (lo, hi)
}

/// Sorts points into hexagons, `count` of them across and up, as matplotlib's `hexbin` does. `extent` is left, right, bottom
/// and top; `None` is where the data ends.
pub fn hex_bins(
    x: &[f64],
    y: &[f64],
    count: [usize; 2],
    extent: Option<[f64; 4]>,
) -> Result<HexBins> {
    if x.len() != y.len() {
        return Err(Error::value("x and y are equally long"));
    }
    let [nx, ny] = count;
    if nx == 0 || ny == 0 {
        return Err(Error::value("there is at least one hexagon each way"));
    }
    let ends = |v: &[f64]| {
        let v = finite(v);
        if v.is_empty() {
            return (0.0, 1.0);
        }
        let (lo, hi) = (
            v.iter().copied().fold(f64::INFINITY, f64::min),
            v.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        );
        apart(lo, hi)
    };
    let [x0, x1, y0, y1] = extent.unwrap_or_else(|| {
        let ((a, b), (c, d)) = (ends(x), ends(y));
        [a, b, c, d]
    });
    if !(x0 < x1 && y0 < y1 && [x0, x1, y0, y1].iter().all(|v| v.is_finite())) {
        return Err(Error::value(
            "the extent of hexagons is left, right, bottom and top, in rising order",
        ));
    }
    // So that the last point is not lost to rounding.
    let more = 1e-9 * (x1 - x0);
    let (x0, x1) = (x0 - more, x1 + more);
    let step = [(x1 - x0) / nx as f64, (y1 - y0) / ny as f64];
    // Two grids of middles: one from the corner, the other half a step further both ways.
    let first = (nx + 1) * (ny + 1);
    let mut found: Vec<Vec<usize>> = vec![Vec::new(); first + nx * ny];
    for i in 0..x.len() {
        let (u, v) = ((x[i] - x0) / step[0], (y[i] - y0) / step[1]);
        if !(u.is_finite() && v.is_finite()) {
            continue;
        }
        let (a, b) = (u.round_ties_even(), v.round_ties_even());
        let (c, d) = (u.floor(), v.floor());
        let near = (u - a).powi(2) + 3.0 * (v - b).powi(2);
        let other = (u - c - 0.5).powi(2) + 3.0 * (v - d - 0.5).powi(2);
        let (col, row, cols, rows, from) = if near < other {
            (a, b, nx + 1, ny + 1, 0)
        } else {
            (c, d, nx, ny, first)
        };
        if col >= 0.0 && row >= 0.0 && col < cols as f64 && row < rows as f64 {
            found[from + col as usize * rows + row as usize].push(i);
        }
    }
    let middle = |k: usize| {
        let (k, rows, half) = if k < first {
            (k, ny + 1, 0.0)
        } else {
            (k - first, ny, 0.5)
        };
        [
            x0 + ((k / rows) as f64 + half) * step[0],
            y0 + ((k % rows) as f64 + half) * step[1],
        ]
    };
    let (middles, points) = found
        .into_iter()
        .enumerate()
        .filter(|f| !f.1.is_empty())
        .map(|(k, points)| (middle(k), points))
        .unzip();
    Ok(HexBins {
        middles,
        points,
        step,
    })
}

/// The values in order, with the share of all that is not above each. `weights` are what each counts for. `compress` keeps one
/// of those that are equal.
pub fn shares_up_to(
    data: &[f64],
    weights: Option<&[f64]>,
    compress: bool,
) -> Result<(Vec<f64>, Vec<f64>)> {
    if data.is_empty() || data.iter().any(|v| v.is_nan()) {
        return Err(Error::value("shares need data without gaps"));
    }
    if weights.is_some_and(|w| w.len() != data.len()) {
        return Err(Error::value("there are as many weights as data"));
    }
    let mut order: Vec<usize> = (0..data.len()).collect();
    order.sort_by(|&a, &b| data[a].total_cmp(&data[b]));
    let n = data.len() as f64;
    let whole: f64 = weights.map_or(n, |w| w.iter().sum());
    let mut sum = 0.0;
    let mut shares: Vec<f64> = order
        .iter()
        .map(|&i| {
            sum += weights.map_or(1.0, |w| w[i]);
            sum / whole
        })
        .collect();
    let mut values: Vec<f64> = order.iter().map(|&i| data[i]).collect();
    if compress {
        // The last of each run has all of its share.
        let last: Vec<usize> = (0..values.len())
            .filter(|&i| values.get(i + 1) != Some(&values[i]))
            .collect();
        shares = last.iter().map(|&i| shares[i]).collect();
        values = last.iter().map(|&i| values[i]).collect();
    }
    Ok((values, shares))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stacked_counts_hold_those_below() {
        let groups = [vec![0.0, 1.0, 1.5], vec![1.0, 2.0]];
        let how = Counting {
            stacked: true,
            ..Counting::default()
        };
        let h = histograms(&groups, &Bins::Count(2), &how).unwrap();
        assert_eq!(h.edges, [0.0, 1.0, 2.0]);
        assert_eq!(h.tops, [[1.0, 2.0], [1.0, 4.0]]);
        let how = Counting {
            density: true,
            cumulative: Cumulative::Down,
            ..how
        };
        let h = histograms(&groups, &Bins::Count(2), &how).unwrap();
        assert!((h.tops[1][0] - 1.0).abs() < 1e-12 && (h.tops[1][1] - 0.8).abs() < 1e-12);
    }

    #[test]
    fn weights_are_as_many_as_data() {
        let how = Counting {
            weights: vec![vec![1.0]],
            ..Counting::default()
        };
        assert!(histograms(&[vec![1.0, 2.0]], &Bins::Count(2), &how).is_err());
        assert!(shares_up_to(&[], None, false).is_err());
        assert!(shares_up_to(&[1.0, f64::NAN], None, false).is_err());
    }

    #[test]
    fn every_point_is_in_one_hexagon() {
        let x: Vec<f64> = (0..500).map(|i| f64::from(i * 37 % 101)).collect();
        let y: Vec<f64> = (0..500).map(|i| f64::from(i * 53 % 97)).collect();
        let h = hex_bins(&x, &y, [12, 7], None).unwrap();
        let mut all = h.points.concat();
        all.sort_unstable();
        assert_eq!(all, (0..500).collect::<Vec<_>>());
        assert!(hex_bins(&x, &y, [0, 7], None).is_err());
        assert!(hex_bins(&[], &[], [3, 2], None).unwrap().middles.is_empty());
        // All in one place.
        assert_eq!(
            hex_bins(&[2.0; 3], &[1.0; 3], [3, 2], None)
                .unwrap()
                .points
                .len(),
            1
        );
    }

    #[test]
    fn shares_end_at_one() {
        let (v, s) = shares_up_to(&[3.0, 1.0, 1.0, 2.0], None, true).unwrap();
        assert_eq!((v, s), (vec![1.0, 2.0, 3.0], vec![0.5, 0.75, 1.0]));
    }
}
