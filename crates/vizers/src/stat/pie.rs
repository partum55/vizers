//! The angles and outlines of pie wedges.

use std::f64::consts::{FRAC_PI_2, TAU};

use crate::error::{Error, Result};

/// One wedge: the angles are in radians, counterclockwise from the x axis, and `start <= end`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slice {
    /// The share of the whole circle.
    pub share: f64,
    pub start: f64,
    pub end: f64,
}

impl Slice {
    /// The direction the wedge points in.
    pub fn middle(&self) -> f64 {
        0.5 * (self.start + self.end)
    }
}

/// The wedges for `values`, the first one starting at `start_angle` degrees. With `normalize` the values are shares of
/// their sum; without it they are shares of the circle, and may leave a gap.
pub fn wedges(
    values: &[f64],
    start_angle: f64,
    counterclockwise: bool,
    normalize: bool,
) -> Result<Vec<Slice>> {
    if values.iter().any(|v| !v.is_finite() || *v < 0.0) {
        return Err(Error::value("wedge sizes must be finite and not negative"));
    }
    if !start_angle.is_finite() {
        return Err(Error::value("startangle must be finite"));
    }
    let sum: f64 = values.iter().sum();
    if sum == 0.0 {
        return Err(Error::value("all wedge sizes are zero"));
    }
    if !normalize && sum > 1.0 + 1e-9 {
        return Err(Error::value(
            "a pie with normalize=False needs values that sum to at most 1",
        ));
    }
    let whole = if normalize { sum } else { 1.0 };
    let (first, turn) = (
        start_angle.to_radians(),
        if counterclockwise { TAU } else { -TAU },
    );
    let mut before = 0.0;
    Ok(values
        .iter()
        .map(|v| {
            let a = first + turn * before / whole;
            before += v;
            let b = first + turn * before / whole;
            Slice {
                share: v / whole,
                start: a.min(b),
                end: a.max(b),
            }
        })
        .collect())
}

/// The first point, and the pieces as two control points and an end.
pub type Arc = ([f64; 2], Vec<[[f64; 2]; 3]>);

/// The arc on the unit circle from `a` to `b` as cubic curves. Each piece covers a quarter turn at most, which keeps it within 0.03% of the circle.
pub fn arc(a: f64, b: f64) -> Arc {
    let n = (((b - a).abs() / FRAC_PI_2) - 1e-9).ceil().max(1.0);
    let step = (b - a) / n;
    let k = 4.0 / 3.0 * (step / 4.0).tan();
    let on = |t: f64| [t.cos(), t.sin()];
    let pieces = (0..n as usize).map(|i| {
        let (p, q) = (on(a + step * i as f64), on(a + step * (i + 1) as f64));
        [
            [p[0] - k * p[1], p[1] + k * p[0]],
            [q[0] + k * q[1], q[1] - k * q[0]],
            q,
        ]
    });
    (on(a), pieces.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wedges_fill_the_circle() {
        for ccw in [true, false] {
            let w = wedges(&[1.0, 2.0, 0.0, 5.0], 90.0, ccw, true).unwrap();
            assert!((w.iter().map(|w| w.end - w.start).sum::<f64>() - TAU).abs() < 1e-12);
            assert_eq!(w[1].share, 0.25);
            let first = if ccw { w[0].start } else { w[0].end };
            assert!((first - FRAC_PI_2).abs() < 1e-12);
        }
    }

    #[test]
    fn a_partial_pie_leaves_a_gap() {
        let w = wedges(&[0.25, 0.25], 0.0, true, false).unwrap();
        assert!((w[1].end - TAU / 2.0).abs() < 1e-12);
        assert!(wedges(&[0.8, 0.8], 0.0, true, false).is_err());
    }

    #[test]
    fn bad_values_are_refused() {
        for v in [&[-1.0, 2.0][..], &[f64::NAN], &[0.0, 0.0], &[]] {
            assert!(wedges(v, 0.0, true, true).is_err());
        }
    }

    #[test]
    fn arcs_stay_on_the_circle() {
        let (mut p, pieces) = arc(0.3, 0.3 + TAU);
        assert_eq!(pieces.len(), 4);
        for [c, d, q] in pieces {
            for i in 0..=20 {
                let t = i as f64 / 20.0;
                let u = 1.0 - t;
                let at = |k: usize| {
                    u * u * u * p[k]
                        + 3.0 * u * u * t * c[k]
                        + 3.0 * u * t * t * d[k]
                        + t * t * t * q[k]
                };
                assert!((at(0).hypot(at(1)) - 1.0).abs() < 3e-4);
            }
            p = q;
        }
    }
}
