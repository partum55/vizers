//! The Gaussian kernel density a violin plot is shaped by.

use std::f64::consts::TAU;

use super::{finite, mean, quantile};
use crate::error::{Error, Result};

/// How wide the kernels are, relative to the spread of the data.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Bandwidth {
    #[default]
    Scott,
    Silverman,
    /// This factor times the standard deviation.
    Factor(f64),
}

/// What a violin plot draws for one group.
#[derive(Clone, Debug, PartialEq)]
pub struct ViolinStats {
    /// Where the density was taken: evenly from the smallest value to the largest.
    pub at: Vec<f64>,
    /// The density there, scaled so that the widest place is 1.
    pub width: Vec<f64>,
    /// The density at the widest place.
    pub peak: f64,
    pub mean: f64,
    pub median: f64,
    pub q1: f64,
    pub q3: f64,
    pub min: f64,
    pub max: f64,
    pub quantiles: Vec<f64>,
}

impl ViolinStats {
    /// The density as it is: under it is an area of 1. Values that are all equal have none, and 1 stands for it.
    pub fn density(&self) -> Vec<f64> {
        self.width.iter().map(|w| w * self.peak).collect()
    }
}

/// The density of `data` at each of `at`, or `None` when the data has no spread to take a width from.
pub fn density(data: &[f64], at: &[f64], bandwidth: Bandwidth) -> Result<Option<Vec<f64>>> {
    let n = data.len() as f64;
    let factor = match bandwidth {
        Bandwidth::Scott => n.powf(-0.2),
        Bandwidth::Silverman => (n * 0.75).powf(-0.2),
        Bandwidth::Factor(f) if f > 0.0 && f.is_finite() => f,
        Bandwidth::Factor(_) => return Err(Error::value("bw_method must be a positive number")),
    };
    let m = mean(data);
    let variance = data.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (n - 1.0);
    let h = factor * variance.sqrt();
    if !(h > 0.0 && h.is_finite()) {
        return Ok(None);
    }
    let scale = 1.0 / (n * h * TAU.sqrt());
    let sum = |x: f64| {
        data.iter()
            .map(|v| (-0.5 * ((x - v) / h).powi(2)).exp())
            .sum::<f64>()
    };
    Ok(Some(at.iter().map(|&x| sum(x) * scale).collect()))
}

/// The statistics of one group, or `None` when it has no finite value. Values that are not finite are left out.
/// `points` is how many places the density is taken at, and `quantiles` (`0..=1`) which extra ones to return.
pub fn violin_stats(
    data: &[f64],
    bandwidth: Bandwidth,
    points: usize,
    quantiles: &[f64],
) -> Result<Option<ViolinStats>> {
    if points < 2 {
        return Err(Error::value("points must be at least 2"));
    }
    if quantiles.iter().any(|q| !(0.0..=1.0).contains(q)) {
        return Err(Error::value("quantiles must be between 0 and 1"));
    }
    let data = finite(data);
    if data.is_empty() {
        return Ok(None);
    }
    let mut sorted = data.clone();
    sorted.sort_by(f64::total_cmp);
    let (min, max) = (sorted[0], sorted[sorted.len() - 1]);
    let step = (max - min) / (points - 1) as f64;
    let mut at: Vec<f64> = (0..points).map(|i| min + step * i as f64).collect();
    at[points - 1] = max;
    // Without spread there is no density, and the violin is a flat line of full width.
    let mut width = density(&data, &at, bandwidth)?.unwrap_or_else(|| vec![1.0; points]);
    let widest = width.iter().copied().fold(0.0, f64::max);
    width.iter_mut().for_each(|w| *w /= widest);
    Ok(Some(ViolinStats {
        mean: mean(&data),
        median: quantile(&sorted, 0.5),
        q1: quantile(&sorted, 0.25),
        q3: quantile(&sorted, 0.75),
        min,
        max,
        quantiles: quantiles.iter().map(|&q| quantile(&sorted, q)).collect(),
        at,
        width,
        peak: widest,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn density_integrates_to_one() {
        let data = [1.0, 2.0, 2.5, 4.0, 7.0];
        let at: Vec<f64> = (0..4000).map(|i| -20.0 + i as f64 * 0.0125).collect();
        for bw in [
            Bandwidth::Scott,
            Bandwidth::Silverman,
            Bandwidth::Factor(0.3),
        ] {
            let d = density(&data, &at, bw).unwrap().unwrap();
            assert!(
                (d.iter().sum::<f64>() * 0.0125 - 1.0).abs() < 1e-6,
                "{bw:?}"
            );
        }
    }

    #[test]
    fn spans_the_data_and_peaks_at_one() {
        let v = violin_stats(
            &[3.0, 1.0, 2.0, f64::NAN, 2.0],
            Bandwidth::Scott,
            101,
            &[0.5],
        )
        .unwrap()
        .unwrap();
        assert_eq!((v.at[0], v.at[100], v.min, v.max), (1.0, 3.0, 1.0, 3.0));
        assert_eq!(v.width[50], 1.0);
        assert!((v.width[10] - v.width[90]).abs() < 1e-12);
        assert_eq!(v.quantiles, [2.0]);
    }

    #[test]
    fn equal_values_give_a_line_and_no_values_nothing() {
        let v = violin_stats(&[5.0, 5.0, 5.0], Bandwidth::Scott, 10, &[])
            .unwrap()
            .unwrap();
        assert!(v.width.iter().all(|&w| w == 1.0) && v.at.iter().all(|&y| y == 5.0));
        assert!(
            violin_stats(&[5.0], Bandwidth::Scott, 10, &[])
                .unwrap()
                .is_some()
        );
        assert_eq!(violin_stats(&[], Bandwidth::Scott, 10, &[]).unwrap(), None);
    }

    #[test]
    fn bad_arguments_are_refused() {
        assert!(violin_stats(&[1.0, 2.0], Bandwidth::Factor(0.0), 10, &[]).is_err());
        assert!(violin_stats(&[1.0, 2.0], Bandwidth::Scott, 1, &[]).is_err());
        assert!(violin_stats(&[1.0, 2.0], Bandwidth::Scott, 10, &[1.5]).is_err());
    }
}
