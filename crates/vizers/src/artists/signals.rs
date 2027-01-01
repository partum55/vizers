//! Spectra of signals and how alike signals are, drawn with the artists that there are.

use super::{Heat, Line, Stems};
use crate::axes::Axes;
use crate::error::{Error, Result};
use crate::matrix::Matrix;
use crate::stat::{
    Detrend, Lags, Mode, Spectra, Spectral, coherence, correlate, cross_spectrum, spectra,
};

/// What the numbers of a spectrum are. It decides the words at the axes, and whether the numbers are drawn in decibels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    Power,
    /// Power that is not divided by the rate.
    PowerInAll,
    Cross,
    Coherence,
    Magnitude,
    MagnitudeInDecibels,
    Angle,
    Phase,
}

impl Reading {
    /// Ten or twenty decibels for ten times as much, or nothing for the plain numbers.
    fn decibels(self) -> Option<f64> {
        match self {
            Self::Power | Self::PowerInAll | Self::Cross => Some(10.0),
            Self::MagnitudeInDecibels => Some(20.0),
            _ => None,
        }
    }

    fn words(self) -> &'static str {
        match self {
            Self::Power => "Power spectral density (dB/Hz)",
            Self::PowerInAll => "Power spectral density (dB)",
            Self::Cross => "Cross spectrum magnitude (dB)",
            Self::Coherence => "Coherence",
            Self::Magnitude => "Magnitude (energy)",
            Self::MagnitudeInDecibels => "Magnitude (dB)",
            Self::Angle => "Angle (radians)",
            Self::Phase => "Phase (radians)",
        }
    }

    /// Of the spectrum of a whole signal.
    fn of(mode: Mode) -> Self {
        match mode {
            Mode::Power => Self::Power,
            Mode::Magnitude => Self::Magnitude,
            Mode::Angle => Self::Angle,
            Mode::Phase => Self::Phase,
        }
    }
}

impl Axes {
    /// A spectrum that is counted already, with words at the axes.
    pub fn spectrum(
        &mut self,
        frequencies: &[f64],
        values: &[f64],
        reading: Reading,
    ) -> Result<&mut Line> {
        let values: Vec<f64> = match reading.decibels() {
            Some(tenfold) => values.iter().map(|v| tenfold * v.log10()).collect(),
            None => values.to_vec(),
        };
        self.x.label = "Frequency".into();
        self.y.label = reading.words().into();
        self.plot(frequencies, values)
    }

    /// The power of a signal at each frequency, as the mean over pieces of it, which is Welch's way.
    pub fn psd(&mut self, x: &[f64], how: &Spectral) -> Result<&mut Line> {
        let found = spectra(x, how)?;
        let reading = if how.by_rate {
            Reading::Power
        } else {
            Reading::PowerInAll
        };
        self.spectrum(&found.frequencies, &found.mean(), reading)
    }

    /// The power that two signals have together at each frequency.
    pub fn csd(&mut self, x: &[f64], y: &[f64], how: &Spectral) -> Result<&mut Line> {
        let (frequencies, both) = cross_spectrum(x, y, how)?;
        let sizes: Vec<f64> = both.iter().map(|[re, im]| re.hypot(*im)).collect();
        self.spectrum(&frequencies, &sizes, Reading::Cross)
    }

    /// How alike two signals are at each frequency, from 0 to 1.
    pub fn cohere(&mut self, x: &[f64], y: &[f64], how: &Spectral) -> Result<&mut Line> {
        let (frequencies, values) = coherence(x, y, how)?;
        self.spectrum(&frequencies, &values, Reading::Coherence)
    }

    /// The spectrum of a whole signal in one piece, which has `rate` samples in one unit of time.
    fn whole_spectrum(&mut self, x: &[f64], rate: f64, mode: Mode) -> Result<&mut Line> {
        let found = spectra(x, &Spectral::whole(x.len(), rate, mode))?;
        self.spectrum(&found.frequencies, &found.mean(), Reading::of(mode))
    }

    /// How much of each frequency is in a signal that has `rate` samples in one unit of time.
    pub fn magnitude_spectrum(&mut self, x: &[f64], rate: f64) -> Result<&mut Line> {
        self.whole_spectrum(x, rate, Mode::Magnitude)
    }

    /// Where in its turn each frequency starts, from -π to π.
    pub fn angle_spectrum(&mut self, x: &[f64], rate: f64) -> Result<&mut Line> {
        self.whole_spectrum(x, rate, Mode::Angle)
    }

    /// The same without jumps of a whole turn.
    pub fn phase_spectrum(&mut self, x: &[f64], rate: f64) -> Result<&mut Line> {
        self.whole_spectrum(x, rate, Mode::Phase)
    }

    /// The spectrum of a signal over time, as colours: time across and frequency up.
    pub fn specgram(&mut self, x: &[f64], how: &Spectral) -> Result<&mut Heat> {
        let found = spectra(x, how)?;
        let decibels = match how.mode {
            Mode::Power => Some(10.0),
            Mode::Magnitude => Some(20.0),
            Mode::Angle | Mode::Phase => None,
        };
        let half = (how.length - how.overlap) as f64 / how.rate / 2.0;
        let first = found.times.first().copied().unwrap_or(0.0);
        let last = found.times.last().copied().unwrap_or(0.0);
        self.specgram_of(&found, decibels, [first - half, last + half])
    }

    /// Spectra that are counted already, from one time to another. With `decibels` they are drawn as so many for ten times as
    /// much.
    pub fn specgram_of(
        &mut self,
        found: &Spectra,
        decibels: Option<f64>,
        [from, to]: [f64; 2],
    ) -> Result<&mut Heat> {
        let (rows, cols) = (found.frequencies.len(), found.pieces.len());
        let written = |v: f64| decibels.map_or(v, |tenfold| tenfold * v.log10());
        let values = (0..rows)
            .flat_map(|r| found.pieces.iter().map(move |piece| written(piece[r])))
            .collect();
        let [Some(low), Some(high)] =
            [found.frequencies.first(), found.frequencies.last()].map(|f| f.copied())
        else {
            return Err(Error::value("the signal is empty"));
        };
        let matrix = Matrix::new(rows, cols, values)?;
        // A picture has square cells unless something else was said before.
        let aspect = self.aspect;
        let at = self.artists.len();
        self.imshow_in(matrix, None, Some([from, to, low, high]), false)?;
        self.aspect = aspect;
        self.artist(at)
            .ok_or_else(|| Error::value("the picture was just added"))
    }

    /// How alike two signals are where one is moved by up to `most` samples, as lines from zero. See [`correlate`].
    pub fn xcorr(
        &mut self,
        x: &[f64],
        y: &[f64],
        most: Option<usize>,
        normed: bool,
        detrend: Detrend,
    ) -> Result<&mut Stems> {
        self.lags(&correlate(x, y, most, normed, detrend)?)
    }

    /// How alike a signal is to itself moved by up to `most` samples.
    pub fn acorr(
        &mut self,
        x: &[f64],
        most: Option<usize>,
        normed: bool,
        detrend: Detrend,
    ) -> Result<&mut Stems> {
        self.xcorr(x, x, most, normed, detrend)
    }

    /// Products of moved signals that are counted already, as lines from zero.
    pub fn lags(&mut self, found: &Lags) -> Result<&mut Stems> {
        let stems = self.stem(found.lags.as_slice(), found.values.as_slice())?;
        stems.heads = false;
        Ok(stems)
    }
}
