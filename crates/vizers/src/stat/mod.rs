//! The arithmetic behind the statistical charts: no drawing, no styles, plain slices in and numbers out.

mod bins;
mod boxes;
mod fill;
mod lines;
mod pie;
mod spectrum;
mod stack;
mod stream;
mod violin;

pub use bins::{
    BinRule, Counting, Cumulative, HexBins, Histogram2, Histograms, hex_bins, histogram2,
    histograms, shares_up_to,
};
pub use boxes::{BoxStats, Whiskers, box_stats, median_again};
pub use fill::between;
pub use lines::{Steps, error_ends};
pub use pie::{arc, wedges};
pub use spectrum::{
    Detrend, Lags, Mode, Spectra, Spectral, coherence, correlate, cross_spectrum, spectra,
};
pub use stack::{Baseline, stack};
pub use stream::{Lattice, Streaming, stream_lines};
pub use violin::{Bandwidth, ViolinStats, density, violin_stats};

/// The finite values of `data`, in order.
pub fn finite(data: &[f64]) -> Vec<f64> {
    data.iter().copied().filter(|v| v.is_finite()).collect()
}

pub fn mean(data: &[f64]) -> f64 {
    data.iter().sum::<f64>() / data.len() as f64
}

/// The `q`-th quantile (`0..=1`) of ascending `sorted`, with the linear interpolation NumPy uses by default. NaN when
/// there is no data.
pub fn quantile(sorted: &[f64], q: f64) -> f64 {
    let Some(last) = sorted.len().checked_sub(1) else {
        return f64::NAN;
    };
    let at = q.clamp(0.0, 1.0) * last as f64;
    let (lo, hi) = (at.floor() as usize, at.ceil() as usize);
    let (a, b, t) = (sorted[lo], sorted[hi], at - lo as f64);
    // From the nearer end, as NumPy does, so that the result never leaves [a, b].
    if t < 0.5 {
        a + (b - a) * t
    } else {
        b - (b - a) * (1.0 - t)
    }
}
