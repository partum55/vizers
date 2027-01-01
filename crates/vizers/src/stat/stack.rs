//! Where the layers of a stacked area chart lie.

use crate::error::{Error, Result};

/// What the bottom of the stack follows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Baseline {
    #[default]
    Zero,
    /// Symmetric around zero.
    Sym,
    /// The least total slope.
    Wiggle,
    /// The same, with each layer weighted by its size: a streamgraph.
    WeightedWiggle,
}

/// The `layers.len() + 1` edges of the stack, from the bottom up: layer `i` lies between edge `i` and edge `i + 1`.
pub fn stack(layers: &[Vec<f64>], baseline: Baseline) -> Result<Vec<Vec<f64>>> {
    let n = layers.first().map_or(0, Vec::len);
    if layers.iter().any(|l| l.len() != n) {
        return Err(Error::value(
            "every layer of a stack must have the same length",
        ));
    }
    if layers.iter().flatten().any(|v| !v.is_finite()) {
        return Err(Error::value("the layers of a stack must be finite"));
    }
    let m = layers.len() as f64;
    let total: Vec<f64> = (0..n).map(|j| layers.iter().map(|l| l[j]).sum()).collect();
    let bottom: Vec<f64> = match baseline {
        Baseline::Zero => vec![0.0; n],
        Baseline::Sym => total.iter().map(|t| -0.5 * t).collect(),
        Baseline::Wiggle => {
            let weighed = |j: usize| {
                layers
                    .iter()
                    .enumerate()
                    .map(|(i, l)| l[j] * (m - 0.5 - i as f64))
                    .sum::<f64>()
            };
            (0..n).map(|j| -weighed(j) / m).collect()
        }
        Baseline::WeightedWiggle => {
            let mut center = 0.0;
            (0..n)
                .map(|j| {
                    let mut above = total[j];
                    for l in layers {
                        // How much of the stack is above the middle of this layer, as a share.
                        above -= 0.5 * l[j];
                        let share = match total[j] {
                            _ if j == 0 => 0.5,
                            t if t > 0.0 => above / t,
                            _ => 0.0,
                        };
                        above -= 0.5 * l[j];
                        let before = if j == 0 { 0.0 } else { l[j - 1] };
                        center += (share - 0.5) * (l[j] - before);
                    }
                    center - 0.5 * total[j]
                })
                .collect()
        }
    };
    let mut edges = vec![bottom];
    for l in layers {
        let below = &edges[edges.len() - 1];
        edges.push(below.iter().zip(l).map(|(b, v)| b + v).collect());
    }
    Ok(edges)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layers() -> Vec<Vec<f64>> {
        vec![vec![1.0, 2.0, 0.0], vec![3.0, 1.0, 4.0]]
    }

    #[test]
    fn zero_is_a_running_sum() {
        let e = stack(&layers(), Baseline::Zero).unwrap();
        assert_eq!(e, [vec![0.0; 3], vec![1.0, 2.0, 0.0], vec![4.0, 3.0, 4.0]]);
    }

    #[test]
    fn sym_is_centred() {
        let e = stack(&layers(), Baseline::Sym).unwrap();
        for (lo, hi) in e[0].iter().zip(&e[2]) {
            assert_eq!(-lo, *hi);
        }
    }

    #[test]
    fn layers_keep_their_height_on_any_baseline() {
        for b in [
            Baseline::Zero,
            Baseline::Sym,
            Baseline::Wiggle,
            Baseline::WeightedWiggle,
        ] {
            let e = stack(&layers(), b).unwrap();
            for (i, l) in layers().iter().enumerate() {
                for j in 0..3 {
                    assert!((e[i + 1][j] - e[i][j] - l[j]).abs() < 1e-12, "{b:?}");
                }
            }
        }
    }

    #[test]
    fn uneven_or_broken_layers_are_refused() {
        assert!(stack(&[vec![1.0], vec![1.0, 2.0]], Baseline::Zero).is_err());
        assert!(stack(&[vec![f64::NAN]], Baseline::Zero).is_err());
        assert_eq!(stack(&[], Baseline::Zero).unwrap(), [Vec::<f64>::new()]);
    }
}
