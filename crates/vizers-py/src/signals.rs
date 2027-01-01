//! Spectra of signals, and how alike signals are.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use vizers::{Detrend, Lags, Mode, Reading, Spectra, Spectral};

use crate::convert::{Floats, wrong};
use crate::{Figure, added};

/// Length and overlap of pieces, what they are padded to, the rate, what is taken out, the window, both sides, by rate, and
/// what is counted.
type How = (
    usize,
    usize,
    Option<usize>,
    f64,
    String,
    Option<Floats>,
    bool,
    bool,
    String,
);

fn mode(name: &str) -> PyResult<Mode> {
    match name {
        "psd" => Ok(Mode::Power),
        "magnitude" => Ok(Mode::Magnitude),
        "angle" => Ok(Mode::Angle),
        "phase" => Ok(Mode::Phase),
        _ => Err(PyValueError::new_err(format!(
            "mode is 'psd', 'magnitude', 'angle' or 'phase', not {name:?}"
        ))),
    }
}

fn how(given: How) -> PyResult<Spectral> {
    let (length, overlap, pad_to, rate, detrend, window, both_sides, by_rate, name) = given;
    Ok(Spectral {
        length,
        overlap,
        pad_to,
        rate,
        detrend: Detrend::parse(&detrend).map_err(wrong)?,
        window: window.map(|w| w.0),
        both_sides,
        by_rate,
        mode: mode(&name)?,
    })
}

/// Frequencies, the middles of the pieces, and a row for each piece.
type Pieces = (Vec<f64>, Vec<f64>, Vec<Vec<f64>>);

#[pyfunction]
fn spectra(x: Floats, given: How) -> PyResult<Pieces> {
    let found = vizers::spectra(&x.0, &how(given)?).map_err(wrong)?;
    Ok((found.frequencies, found.times, found.pieces))
}

/// Frequencies and the mean spectrum.
#[pyfunction]
fn mean_spectrum(x: Floats, given: How) -> PyResult<(Vec<f64>, Vec<f64>)> {
    let found = vizers::spectra(&x.0, &how(given)?).map_err(wrong)?;
    let mean = found.mean();
    Ok((found.frequencies, mean))
}

/// Frequencies and complex numbers, each as two.
#[pyfunction]
fn cross_spectrum(x: Floats, y: Floats, given: How) -> PyResult<(Vec<f64>, Vec<[f64; 2]>)> {
    vizers::cross_spectrum(&x.0, &y.0, &how(given)?).map_err(wrong)
}

#[pyfunction]
fn coherence(x: Floats, y: Floats, given: How) -> PyResult<(Vec<f64>, Vec<f64>)> {
    vizers::coherence(&x.0, &y.0, &how(given)?).map_err(wrong)
}

#[pyfunction]
fn correlate(
    x: Floats,
    y: Floats,
    most: Option<usize>,
    normed: bool,
    detrend: &str,
) -> PyResult<(Vec<f64>, Vec<f64>)> {
    let detrend = Detrend::parse(detrend).map_err(wrong)?;
    let found = vizers::correlate(&x.0, &y.0, most, normed, detrend).map_err(wrong)?;
    Ok((found.lags, found.values))
}

#[pymethods]
impl Figure {
    /// A spectrum as a line with words at the axes.
    fn spectrum(
        &mut self,
        ax: usize,
        frequencies: Floats,
        values: Floats,
        reading: &str,
    ) -> PyResult<usize> {
        let reading = match reading {
            "power" => Reading::Power,
            "power in all" => Reading::PowerInAll,
            "cross" => Reading::Cross,
            "coherence" => Reading::Coherence,
            "magnitude" => Reading::Magnitude,
            "magnitude dB" => Reading::MagnitudeInDecibels,
            "angle" => Reading::Angle,
            "phase" => Reading::Phase,
            _ => return Err(PyValueError::new_err(format!("no spectrum {reading:?}"))),
        };
        let ax = self.axes(ax)?;
        ax.spectrum(&frequencies.0, &values.0, reading)
            .map_err(wrong)?;
        Ok(added(ax))
    }

    fn specgram(
        &mut self,
        ax: usize,
        frequencies: Floats,
        pieces: Vec<Floats>,
        decibels: Option<f64>,
        ends: [f64; 2],
    ) -> PyResult<usize> {
        let found = Spectra {
            frequencies: frequencies.0,
            times: Vec::new(),
            pieces: pieces.into_iter().map(|p| p.0).collect(),
        };
        let ax = self.axes(ax)?;
        ax.specgram_of(&found, decibels, ends).map_err(wrong)?;
        Ok(added(ax))
    }

    fn lags(&mut self, ax: usize, lags: Floats, values: Floats) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        let found = Lags {
            lags: lags.0,
            values: values.0,
        };
        ax.lags(&found).map_err(wrong)?;
        Ok(added(ax))
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(spectra, m)?)?;
    m.add_function(wrap_pyfunction!(mean_spectrum, m)?)?;
    m.add_function(wrap_pyfunction!(cross_spectrum, m)?)?;
    m.add_function(wrap_pyfunction!(coherence, m)?)?;
    m.add_function(wrap_pyfunction!(correlate, m)?)?;
    Ok(())
}
