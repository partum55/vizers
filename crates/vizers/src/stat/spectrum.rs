//! What frequencies a signal is made of, and how alike two signals are at each distance: the numbers of matplotlib's `mlab`.

use std::f64::consts::{PI, TAU};

use crate::error::{Error, Result};

/// A complex number.
pub(crate) type Complex = [f64; 2];

fn times(a: Complex, b: Complex) -> Complex {
    [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]]
}

fn turn(part: f64) -> Complex {
    let (sin, cos) = (TAU * part).sin_cos();
    [cos, sin]
}

/// The discrete Fourier transform, of any length.
fn fourier(x: &[Complex]) -> Vec<Complex> {
    let n = x.len();
    if n.is_power_of_two() {
        let mut out = x.to_vec();
        halves(&mut out);
        return out;
    }
    if n == 0 {
        return Vec::new();
    }
    // Bluestein: a convolution with a chirp, which a longer transform of a power of two does.
    let m = (2 * n - 1).next_power_of_two();
    // k * k / 2n turns; whole turns are left out, since large numbers lose digits.
    let chirp: Vec<Complex> = (0..n)
        .map(|k| turn(-((k as u128 * k as u128 % (2 * n as u128)) as f64) / (2 * n) as f64))
        .collect();
    let mut a = vec![[0.0; 2]; m];
    let mut b = vec![[0.0; 2]; m];
    for k in 0..n {
        a[k] = times(x[k], chirp[k]);
        let back = [chirp[k][0], -chirp[k][1]];
        b[k] = back;
        b[(m - k) % m] = back;
    }
    halves(&mut a);
    halves(&mut b);
    // The inverse transform by the transform of the conjugate.
    for (a, b) in a.iter_mut().zip(&b) {
        let [re, im] = times(*a, *b);
        *a = [re, -im];
    }
    halves(&mut a);
    (0..n)
        .map(|k| times([a[k][0] / m as f64, -a[k][1] / m as f64], chirp[k]))
        .collect()
}

/// The transform in place, for a power of two.
fn halves(x: &mut [Complex]) {
    let n = x.len();
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = if bits == 0 {
            0
        } else {
            i.reverse_bits() >> (usize::BITS - bits)
        };
        if i < j {
            x.swap(i, j);
        }
    }
    let turns: Vec<Complex> = (0..n / 2).map(|k| turn(-(k as f64) / n as f64)).collect();
    let mut long = 2;
    while long <= n {
        let (half, step) = (long / 2, n / long);
        for block in x.chunks_mut(long) {
            for k in 0..half {
                let (a, b) = (block[k], times(block[k + half], turns[k * step]));
                block[k] = [a[0] + b[0], a[1] + b[1]];
                block[k + half] = [a[0] - b[0], a[1] - b[1]];
            }
        }
        long *= 2;
    }
}

/// What is taken out of each piece of a signal first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Detrend {
    #[default]
    Nothing,
    Mean,
    /// The straight line that fits best.
    Line,
}

impl Detrend {
    pub fn parse(name: &str) -> Result<Self> {
        match name {
            "none" | "default" => Ok(Self::Nothing),
            "mean" | "constant" => Ok(Self::Mean),
            "linear" => Ok(Self::Line),
            _ => Err(Error::value(format!(
                "detrend is 'none', 'mean' or 'linear', not {name:?}"
            ))),
        }
    }

    pub(crate) fn from(self, x: &mut [f64]) {
        let n = x.len() as f64;
        if self == Self::Nothing || x.is_empty() {
            return;
        }
        let mean = x.iter().sum::<f64>() / n;
        let middle = (n - 1.0) / 2.0;
        let slope = if self == Self::Line && x.len() > 1 {
            let (mut along, mut across) = (0.0, 0.0);
            for (i, v) in x.iter().enumerate() {
                let d = i as f64 - middle;
                along += d * (v - mean);
                across += d * d;
            }
            along / across
        } else {
            0.0
        };
        for (i, v) in x.iter_mut().enumerate() {
            *v -= mean + slope * (i as f64 - middle);
        }
    }
}

/// What a spectrum is a number of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// The power at each frequency, by its density.
    #[default]
    Power,
    Magnitude,
    /// From -π to π.
    Angle,
    /// The angle without jumps.
    Phase,
}

/// How a signal is cut and what of it is counted.
#[derive(Clone, Debug, PartialEq)]
pub struct Spectral {
    /// How many samples a piece has.
    pub length: usize,
    /// How many samples of a piece are in the one before too.
    pub overlap: usize,
    /// Pieces are made this long with zeros; `None` leaves them.
    pub pad_to: Option<usize>,
    /// Samples in one unit of time.
    pub rate: f64,
    pub detrend: Detrend,
    /// What the samples of a piece are weighed by; `None` is Hann's window.
    pub window: Option<Vec<f64>>,
    /// Whether frequencies under zero are there too.
    pub both_sides: bool,
    /// Whether power is that in one unit of frequency.
    pub by_rate: bool,
    pub mode: Mode,
}

impl Default for Spectral {
    fn default() -> Self {
        Self {
            length: 256,
            overlap: 0,
            pad_to: None,
            rate: 2.0,
            detrend: Detrend::Nothing,
            window: None,
            both_sides: false,
            by_rate: true,
            mode: Mode::Power,
        }
    }
}

/// Spectra of the pieces of a signal.
#[derive(Clone, Debug, PartialEq)]
pub struct Spectra {
    pub frequencies: Vec<f64>,
    /// The middle of each piece.
    pub times: Vec<f64>,
    /// For each piece, a number for each frequency.
    pub pieces: Vec<Vec<f64>>,
}

impl Spectra {
    /// The mean over all pieces: a number for each frequency.
    pub fn mean(&self) -> Vec<f64> {
        let count = self.pieces.len() as f64;
        let sum = |k: usize| self.pieces.iter().map(|p| p[k]).sum::<f64>();
        (0..self.frequencies.len())
            .map(|k| sum(k) / count)
            .collect()
    }
}

impl Spectral {
    /// A whole signal of this length as one piece.
    pub fn whole(length: usize, rate: f64, mode: Mode) -> Self {
        Self {
            length,
            rate,
            mode,
            ..Self::default()
        }
    }

    fn padded(&self) -> usize {
        self.pad_to.unwrap_or(self.length)
    }

    fn weights(&self) -> Result<Vec<f64>> {
        let n = self.length;
        let weights = match &self.window {
            Some(w) => w.clone(),
            None if n == 1 => vec![1.0],
            None => (0..n)
                .map(|i| 0.5 - 0.5 * (TAU * i as f64 / (n - 1) as f64).cos())
                .collect(),
        };
        if weights.len() != n {
            return Err(Error::value(format!(
                "the window has {} values for pieces of {n}",
                weights.len()
            )));
        }
        Ok(weights)
    }

    fn check(&self) -> Result<()> {
        if self.length == 0 || self.overlap >= self.length {
            return Err(Error::value(
                "pieces have samples, and the overlap is shorter than a piece",
            ));
        }
        if self.padded() == 0 {
            return Err(Error::value("pad_to is a number over zero"));
        }
        if !(self.rate.is_finite() && self.rate > 0.0) {
            return Err(Error::value("the sampling rate is a number over zero"));
        }
        Ok(())
    }

    /// The transforms of all pieces, from the lowest frequency that is counted to the highest.
    fn pieces(&self, x: &[f64]) -> Result<Vec<Vec<Complex>>> {
        self.check()?;
        let weights = self.weights()?;
        let (n, m) = (self.length, self.padded());
        let mut x = x.to_vec();
        if x.len() < n {
            x.resize(n, 0.0);
        }
        let step = n - self.overlap;
        let one = |piece: &[f64]| {
            let mut piece = piece.to_vec();
            self.detrend.from(&mut piece);
            let mut values: Vec<Complex> = piece
                .iter()
                .zip(&weights)
                .map(|(v, w)| [v * w, 0.0])
                .collect();
            values.resize(m, [0.0; 2]);
            let all = fourier(&values);
            if self.both_sides {
                // From half way round, where the frequencies under zero begin.
                let center = m.div_ceil(2);
                all[center..]
                    .iter()
                    .chain(&all[..center])
                    .copied()
                    .collect()
            } else {
                all[..m / 2 + 1].to_vec()
            }
        };
        Ok(x.windows(n).step_by(step).map(one).collect())
    }

    fn frequencies(&self) -> Vec<f64> {
        let m = self.padded();
        let at = |k: f64| k * self.rate / m as f64;
        if self.both_sides {
            let under = m / 2;
            (0..m).map(|k| at(k as f64 - under as f64)).collect()
        } else {
            (0..m / 2 + 1).map(|k| at(k as f64)).collect()
        }
    }

    /// What power has to be multiplied by, at each of the frequencies.
    fn scales(&self) -> Result<Vec<f64>> {
        let weights = self.weights()?;
        let whole = if self.by_rate {
            1.0 / self.rate / weights.iter().map(|w| w * w).sum::<f64>()
        } else {
            1.0 / weights.iter().sum::<f64>().powi(2)
        };
        let n = self.frequencies().len();
        // Each frequency stands for the one under zero too, but for zero and the last.
        let last = self.length.is_multiple_of(2);
        let scale = |k: usize| {
            let alone = self.both_sides || k == 0 || last && k + 1 == n;
            if alone { whole } else { 2.0 * whole }
        };
        Ok((0..n).map(scale).collect())
    }
}

/// The spectra of a signal, piece by piece.
pub fn spectra(x: &[f64], how: &Spectral) -> Result<Spectra> {
    let pieces = how.pieces(x)?;
    let scales = how.scales()?;
    let sum: f64 = how.weights()?.iter().sum();
    let value = |piece: &Vec<Complex>| -> Vec<f64> {
        let mut out: Vec<f64> = match how.mode {
            Mode::Power => piece
                .iter()
                .zip(&scales)
                .map(|([re, im], s)| (re * re + im * im) * s)
                .collect(),
            Mode::Magnitude => piece.iter().map(|[re, im]| re.hypot(*im) / sum).collect(),
            Mode::Angle | Mode::Phase => piece.iter().map(|[re, im]| im.atan2(*re)).collect(),
        };
        if how.mode == Mode::Phase {
            unwrap(&mut out);
        }
        out
    };
    let (n, step) = (how.length as f64, (how.length - how.overlap) as f64);
    Ok(Spectra {
        frequencies: how.frequencies(),
        times: (0..pieces.len())
            .map(|i| (n / 2.0 + i as f64 * step) / how.rate)
            .collect(),
        pieces: pieces.iter().map(value).collect(),
    })
}

/// Takes out jumps of more than half a turn, as `numpy.unwrap` does.
fn unwrap(angles: &mut [f64]) {
    let mut add = 0.0;
    let mut last = match angles.first() {
        Some(a) => *a,
        None => return,
    };
    for a in angles.iter_mut().skip(1) {
        let by = *a - last;
        last = *a;
        if by.abs() >= PI {
            let mut within = (by + PI).rem_euclid(TAU) - PI;
            if within == -PI && by > 0.0 {
                within = PI;
            }
            add += within - by;
        }
        *a += add;
    }
}

/// The mean over all pieces of the product of two spectra: frequencies, and complex numbers.
pub fn cross_spectrum(x: &[f64], y: &[f64], how: &Spectral) -> Result<(Vec<f64>, Vec<[f64; 2]>)> {
    // The shorter one goes on with zeros.
    let n = x.len().max(y.len());
    let long = |v: &[f64]| {
        let mut v = v.to_vec();
        v.resize(n, 0.0);
        v
    };
    let (a, b) = (how.pieces(&long(x))?, how.pieces(&long(y))?);
    let scales = how.scales()?;
    let count = a.len() as f64;
    let mut sum = vec![[0.0; 2]; scales.len()];
    for (a, b) in a.iter().zip(&b) {
        for (k, s) in sum.iter_mut().enumerate() {
            let [re, im] = times([a[k][0], -a[k][1]], b[k]);
            *s = [s[0] + re, s[1] + im];
        }
    }
    let scaled = sum
        .iter()
        .zip(&scales)
        .map(|(s, scale)| s.map(|v| v * scale / count));
    Ok((how.frequencies(), scaled.collect()))
}

/// How alike two signals are at each frequency, from 0 to 1.
pub fn coherence(x: &[f64], y: &[f64], how: &Spectral) -> Result<(Vec<f64>, Vec<f64>)> {
    if x.len().min(y.len()) < 2 * how.length {
        return Err(Error::value(
            "coherence is a mean over pieces: the signals are at least two pieces long",
        ));
    }
    let (frequencies, both) = cross_spectrum(x, y, how)?;
    let (own_x, own_y) = (cross_spectrum(x, x, how)?.1, cross_spectrum(y, y, how)?.1);
    let value = |k: usize| {
        let [re, im] = both[k];
        (re * re + im * im) / (own_x[k][0] * own_y[k][0])
    };
    let values = (0..both.len()).map(value).collect();
    Ok((frequencies, values))
}

/// How alike two signals are where one is moved.
#[derive(Clone, Debug, PartialEq)]
pub struct Lags {
    /// By how many samples.
    pub lags: Vec<f64>,
    pub values: Vec<f64>,
}

/// Products of two signals, one moved by up to `most` samples both ways. `normed` makes that of a signal with itself 1 where it
/// is not moved.
pub fn correlate(
    x: &[f64],
    y: &[f64],
    most: Option<usize>,
    normed: bool,
    detrend: Detrend,
) -> Result<Lags> {
    let n = x.len();
    if y.len() != n || n == 0 {
        return Err(Error::value("x and y are equally long"));
    }
    let most = most.unwrap_or(n - 1);
    if most == 0 || most >= n {
        return Err(Error::value(format!("maxlags is over zero and below {n}")));
    }
    let (mut x, mut y) = (x.to_vec(), y.to_vec());
    detrend.from(&mut x);
    detrend.from(&mut y);
    let square = |v: &[f64]| v.iter().map(|v| v * v).sum::<f64>();
    let whole = if normed {
        (square(&x) * square(&y)).sqrt()
    } else {
        1.0
    };
    let most = most as i64;
    let value = |lag: i64| {
        let from = (-lag).max(0);
        let to = (n as i64 - lag).min(n as i64);
        (from..to)
            .map(|i| x[(i + lag) as usize] * y[i as usize])
            .sum::<f64>()
            / whole
    };
    Ok(Lags {
        lags: (-most..=most).map(|v| v as f64).collect(),
        values: (-most..=most).map(value).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_transform_of_any_length_is_the_sum_it_stands_for() {
        for n in [1, 2, 3, 5, 8, 12, 31, 64, 100] {
            let x: Vec<Complex> = (0..n)
                .map(|i| [f64::from(i * i % 7), f64::from(i % 3)])
                .collect();
            let fast = fourier(&x);
            for (k, got) in fast.iter().enumerate() {
                let mut sum = [0.0; 2];
                for (i, v) in x.iter().enumerate() {
                    let p = times(*v, turn(-((i * k) as f64) / n as f64));
                    sum = [sum[0] + p[0], sum[1] + p[1]];
                }
                assert!((sum[0] - got[0]).hypot(sum[1] - got[1]) < 1e-9, "{n} {k}");
            }
        }
        assert!(fourier(&[]).is_empty());
    }

    #[test]
    fn a_wave_is_at_its_frequency() {
        let wave: Vec<f64> = (0..1000)
            .map(|i| (TAU * 50.0 * f64::from(i) / 1000.0).sin())
            .collect();
        let how = Spectral {
            length: 200,
            rate: 1000.0,
            ..Spectral::default()
        };
        let s = spectra(&wave, &how).unwrap();
        assert_eq!(s.pieces.len(), 5);
        let top = (0..s.frequencies.len())
            .max_by(|a, b| s.pieces[0][*a].total_cmp(&s.pieces[0][*b]))
            .unwrap();
        assert_eq!(s.frequencies[top], 50.0);
        assert!(
            spectra(
                &wave,
                &Spectral {
                    overlap: 200,
                    ..how
                }
            )
            .is_err()
        );
    }

    #[test]
    fn a_line_has_no_trend_left() {
        let mut x: Vec<f64> = (0..10).map(|i| 3.0 + 0.5 * f64::from(i)).collect();
        Detrend::Line.from(&mut x);
        assert!(x.iter().all(|v| v.abs() < 1e-12));
    }

    #[test]
    fn a_signal_is_most_like_itself_where_it_is() {
        let x = [1.0, 3.0, -2.0, 0.5];
        let l = correlate(&x, &x, None, true, Detrend::Nothing).unwrap();
        assert_eq!(l.lags, [-3.0, -2.0, -1.0, 0.0, 1.0, 2.0, 3.0]);
        assert!((l.values[3] - 1.0).abs() < 1e-12 && l.values[0] == l.values[6]);
        assert!(correlate(&x, &x, Some(4), true, Detrend::Nothing).is_err());
    }
}
