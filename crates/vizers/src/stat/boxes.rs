//! Quartiles, whiskers, notches and outliers of a box plot.

use super::{finite, mean, quantile};
use crate::error::{Error, Result};

/// How far the whiskers reach.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Whiskers {
    /// To the last point within this many interquartile ranges of the box.
    Iqr(f64),
    /// To these two percentiles (`0..=100`) of the data.
    Percentiles(f64, f64),
}

impl Default for Whiskers {
    fn default() -> Self {
        Self::Iqr(1.5)
    }
}

/// What a box plot draws for one group.
#[derive(Clone, Debug, PartialEq)]
pub struct BoxStats {
    pub mean: f64,
    pub median: f64,
    pub q1: f64,
    pub q3: f64,
    pub whisker_low: f64,
    pub whisker_high: f64,
    /// The ends of the notch: about a 95% confidence interval of the median.
    pub notch_low: f64,
    pub notch_high: f64,
    /// The points beyond the whiskers: the low ones first, each part in the order of the data.
    pub outliers: Vec<f64>,
}

/// Where the medians of 95% of samples drawn again from the data are, for a notch. The same data gives the same answer.
pub fn median_again(data: &[f64], times: usize) -> Option<(f64, f64)> {
    let data = finite(data);
    if data.is_empty() || times == 0 {
        return None;
    }
    // Marsaglia's xorshift, which is random enough to draw with.
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let mut draw = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        data[((u128::from(state) * data.len() as u128) >> 64) as usize]
    };
    let mut medians: Vec<f64> = (0..times)
        .map(|_| {
            let mut sample: Vec<f64> = data.iter().map(|_| draw()).collect();
            sample.sort_by(f64::total_cmp);
            quantile(&sample, 0.5)
        })
        .collect();
    medians.sort_by(f64::total_cmp);
    Some((quantile(&medians, 0.025), quantile(&medians, 0.975)))
}

/// The statistics of one group, or `None` when it has no finite value. Values that are not finite are left out.
pub fn box_stats(data: &[f64], whiskers: Whiskers) -> Result<Option<BoxStats>> {
    match whiskers {
        Whiskers::Iqr(k) if k.is_nan() || k < 0.0 => {
            return Err(Error::value("whis must not be negative"));
        }
        Whiskers::Percentiles(lo, hi) if !(0.0 <= lo && lo <= hi && hi <= 100.0) => {
            return Err(Error::value(
                "whis percentiles must be ordered and between 0 and 100",
            ));
        }
        _ => {}
    }
    let data = finite(data);
    if data.is_empty() {
        return Ok(None);
    }
    let mut sorted = data.clone();
    sorted.sort_by(f64::total_cmp);
    let [q1, median, q3] = [0.25, 0.5, 0.75].map(|q| quantile(&sorted, q));
    let iqr = q3 - q1;
    let (low, high) = match whiskers {
        Whiskers::Iqr(k) => (q1 - k * iqr, q3 + k * iqr),
        Whiskers::Percentiles(lo, hi) => {
            (quantile(&sorted, lo / 100.0), quantile(&sorted, hi / 100.0))
        }
    };
    // A whisker ends on a data point, and never inside the box.
    let first = sorted.partition_point(|&v| v < low);
    let past = sorted.partition_point(|&v| v <= high);
    let whisker_low = sorted.get(first).map_or(q1, |&v| v.min(q1));
    let whisker_high = past.checked_sub(1).map_or(q3, |i| sorted[i].max(q3));
    let mut outliers: Vec<f64> = data.iter().copied().filter(|&v| v < whisker_low).collect();
    outliers.extend(data.iter().copied().filter(|&v| v > whisker_high));
    let half_notch = 1.57 * iqr / (data.len() as f64).sqrt();
    Ok(Some(BoxStats {
        mean: mean(&data),
        median,
        q1,
        q3,
        whisker_low,
        whisker_high,
        notch_low: median - half_notch,
        notch_high: median + half_notch,
        outliers,
    }))
}

/// How the statistics of a box plot are found.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BoxRule {
    pub whiskers: Whiskers,
    /// Whether the whiskers go to the ends of a group whose quartiles are equal.
    pub whole_if_flat: bool,
    /// How many times samples are drawn again to find the notches; 0 takes them from the quartiles.
    pub drawn_again: usize,
}

impl BoxRule {
    /// The statistics of one group, or `None` when it has no finite value.
    pub fn stats(&self, data: &[f64]) -> Result<Option<BoxStats>> {
        let mut found = box_stats(data, self.whiskers)?;
        if self.whole_if_flat && found.as_ref().is_some_and(|s| s.q1 == s.q3) {
            found = box_stats(data, Whiskers::Percentiles(0.0, 100.0))?;
        }
        if let (Some(s), Some(ends)) = (&mut found, median_again(data, self.drawn_again)) {
            (s.notch_low, s.notch_high) = ends;
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whiskers_stop_at_data_and_the_rest_are_outliers() {
        let s = box_stats(
            &[9.0, 1.0, 2.0, 30.0, 3.0, 4.0, 5.0, f64::NAN, -20.0],
            Whiskers::default(),
        );
        let s = s.unwrap().unwrap();
        // sorted: -20 1 2 3 4 5 9 30, q1 = 1.75, q3 = 6, fences -4.625 and 12.375
        assert_eq!((s.q1, s.median, s.q3), (1.75, 3.5, 6.0));
        assert_eq!((s.whisker_low, s.whisker_high), (1.0, 9.0));
        assert_eq!(s.outliers, [-20.0, 30.0]);
        assert_eq!(s.mean, 4.25);
    }

    #[test]
    fn medians_drawn_again_are_about_the_median() {
        let data: Vec<f64> = (0..400).map(|i| f64::from(i) / 4.0).collect();
        let (low, high) = median_again(&data, 2000).unwrap();
        // The median of n even values strays by about 1.25 deviations over the root of n.
        assert!(
            (low - (49.9 - 1.96 * 2.5)).abs() < 1.5 && (high - (49.9 + 1.96 * 2.5)).abs() < 1.5
        );
        assert_eq!(median_again(&data, 2000), Some((low, high)));
        assert_eq!(median_again(&[f64::NAN], 9), None);
    }

    #[test]
    fn whiskers_never_end_inside_the_box() {
        let s = box_stats(&[0.0, 0.0, 10.0, 10.0], Whiskers::Percentiles(40.0, 60.0))
            .unwrap()
            .unwrap();
        assert!(s.whisker_low <= s.q1 && s.whisker_high >= s.q3);
    }

    #[test]
    fn one_value_and_none() {
        let s = box_stats(&[7.0], Whiskers::default()).unwrap().unwrap();
        assert_eq!(
            (s.q1, s.q3, s.whisker_low, s.whisker_high),
            (7.0, 7.0, 7.0, 7.0)
        );
        assert!(s.outliers.is_empty());
        assert_eq!(box_stats(&[f64::NAN], Whiskers::default()).unwrap(), None);
    }

    #[test]
    fn bad_whiskers_are_refused() {
        for w in [
            Whiskers::Iqr(-1.0),
            Whiskers::Iqr(f64::NAN),
            Whiskers::Percentiles(90.0, 10.0),
        ] {
            assert!(box_stats(&[1.0], w).is_err());
        }
    }
}
