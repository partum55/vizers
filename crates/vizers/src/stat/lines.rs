//! Steps, error bars and the points they are drawn from.

use crate::error::{Error, Result};

/// Where a line that goes by steps jumps from one value to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Steps {
    /// At the earlier point: each value holds to the left of its `x`.
    #[default]
    Before,
    /// At the later point: each value holds to the right of its `x`.
    After,
    /// Halfway.
    Middle,
}

impl Steps {
    /// The corners of the line through points that there are as many `x` as `y` of.
    pub fn corners(self, x: &[f64], y: &[f64]) -> (Vec<f64>, Vec<f64>) {
        let (mut xs, mut ys) = (Vec::new(), Vec::new());
        xs.extend(x.first());
        ys.extend(y.first());
        for (x, y) in x.windows(2).zip(y.windows(2)) {
            let (at, level) = match self {
                Self::Before => ([x[0], x[1]], [y[1], y[1]]),
                Self::After => ([x[1], x[1]], [y[0], y[1]]),
                Self::Middle => ([0.5 * (x[0] + x[1]); 2], [y[0], y[1]]),
            };
            xs.extend(at);
            ys.extend(level);
        }
        if self == Self::Middle && x.len() > 1 {
            xs.extend(x.last());
            ys.extend(y.last());
        }
        (xs, ys)
    }
}

/// The two ends of each error bar around `values`. `low` and `high` are distances, one for all points or one each; NaN
/// leaves that point without a bar.
pub fn error_ends(values: &[f64], low: &[f64], high: &[f64]) -> Result<Vec<(f64, f64)>> {
    for e in [low, high] {
        if e.len() != 1 && e.len() != values.len() {
            return Err(Error::value(
                "an error must be one number or one for each point",
            ));
        }
        if e.iter().any(|v| *v < 0.0) {
            return Err(Error::value("errors must not be negative"));
        }
    }
    let of = |e: &[f64], i: usize| if e.len() == 1 { e[0] } else { e[i] };
    Ok(values
        .iter()
        .enumerate()
        .map(|(i, v)| (v - of(low, i), v + of(high, i)))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_turn_where_asked() {
        let (x, y) = ([0.0, 2.0, 4.0], [1.0, 5.0, 3.0]);
        let s = |at: Steps| at.corners(&x, &y);
        assert_eq!(
            s(Steps::Before),
            (vec![0.0, 0.0, 2.0, 2.0, 4.0], vec![1.0, 5.0, 5.0, 3.0, 3.0])
        );
        assert_eq!(
            s(Steps::After),
            (vec![0.0, 2.0, 2.0, 4.0, 4.0], vec![1.0, 1.0, 5.0, 5.0, 3.0])
        );
        assert_eq!(
            s(Steps::Middle),
            (
                vec![0.0, 1.0, 1.0, 3.0, 3.0, 4.0],
                vec![1.0, 1.0, 5.0, 5.0, 3.0, 3.0]
            )
        );
        assert_eq!(Steps::Middle.corners(&[], &[]), (vec![], vec![]));
    }

    #[test]
    fn errors_are_shared_or_one_each() {
        assert_eq!(
            error_ends(&[1.0, 2.0], &[0.5], &[1.0, 2.0]).unwrap(),
            [(0.5, 2.0), (1.5, 4.0)]
        );
        assert!(error_ends(&[1.0, 2.0], &[0.5], &[1.0, 2.0, 3.0]).is_err());
        assert!(error_ends(&[1.0], &[-0.5], &[1.0]).is_err());
        assert!(
            error_ends(&[1.0], &[f64::NAN], &[1.0]).unwrap()[0]
                .0
                .is_nan()
        );
    }
}
