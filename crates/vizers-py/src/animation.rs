//! Figures that follow each other, and the files they become.

use pyo3::exceptions::{PyIndexError, PyTypeError};
use pyo3::prelude::*;
use pyo3::types::PyBytes;
use vizers::{Background, Bars, Easing, Format, Line, Scatter, Transition};

use crate::Figure;
use crate::artists::drop_ref;
use crate::axes::guarded;
use crate::convert::{style, wrong};

/// Frames with their times.
#[pyclass(module = "vizers._vizers", frozen)]
pub struct Film(vizers::Film);

fn in_style(
    figures: &[PyRef<'_, Figure>],
    look: Option<&Bound<'_, PyAny>>,
) -> PyResult<Vec<vizers::Figure>> {
    let own = |f: &PyRef<'_, Figure>| {
        let mut figure = f.0.clone();
        if let Some(look) = look {
            figure.style = style(look, &figure.style)?;
        }
        Ok(figure)
    };
    figures.iter().map(own).collect()
}

#[pymethods]
impl Film {
    /// Figures that follow each other, `fps` of them in a second. The last one stays `rest` seconds longer.
    #[staticmethod]
    #[pyo3(signature = (figures, fps, rest, style=None))]
    fn of_frames(
        py: Python<'_>,
        figures: Vec<PyRef<'_, Figure>>,
        fps: f64,
        rest: f64,
        style: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let figures = in_style(&figures, style)?;
        let film = guarded(py, || vizers::Film::new(&figures, fps))?;
        let mut film = film.map_err(wrong)?;
        film.rest(rest);
        Ok(Self(film))
    }

    /// States that go over into each other.
    #[staticmethod]
    #[pyo3(signature = (states, seconds, hold, easing, fps, style=None))]
    fn of_states(
        py: Python<'_>,
        states: Vec<PyRef<'_, Figure>>,
        seconds: f64,
        hold: f64,
        easing: &str,
        fps: f64,
        style: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let transition = Transition {
            states: in_style(&states, style)?,
            seconds,
            hold,
            easing: Easing::named(easing).map_err(wrong)?,
            fps,
        };
        guarded(py, || transition.film())?.map(Self).map_err(wrong)
    }

    fn __len__(&self) -> usize {
        self.0.shots.len()
    }

    /// The seconds that it takes.
    #[getter]
    fn seconds(&self) -> f64 {
        self.0.shots.iter().map(|s| s.1).sum()
    }

    /// The bytes of a file: `gif`, `mp4`, `png` or `html`, or an `mp4` inside the HTML of a page: `html5`.
    #[pyo3(signature = (format, repeat, dpi=None, background=None))]
    fn write<'py>(
        &self,
        py: Python<'py>,
        format: &str,
        repeat: bool,
        dpi: Option<f64>,
        background: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyBytes>> {
        let video = format == "html5";
        let format = if video { "mp4" } else { format };
        let format = Format::named(format).map_err(wrong)?;
        let mut film = self.0.clone();
        film.repeat = repeat;
        film.dpi = dpi.unwrap_or(film.dpi);
        match background.map_or(Ok(Background::Own), crate::convert::background)? {
            Background::Paper => drop_ref(film.background(film.paper)),
            Background::Color(color) if color.a > 0 => drop_ref(film.background(color)),
            Background::Own => {}
            Background::Clear | Background::Color(_) => {
                film.shots.iter_mut().for_each(|s| s.0.background = None);
            }
        }
        let bytes = py.detach(|| match video {
            true => film.to_html5_video().map(String::into_bytes),
            false => film.to_bytes(format),
        });
        let bytes = bytes.map_err(wrong)?;
        Ok(PyBytes::new(py, &bytes))
    }
}

/// Raises if this is not an easing.
#[pyfunction]
pub fn check_easing(name: &str) -> PyResult<()> {
    Easing::named(name).map(|_| ()).map_err(wrong)
}

#[pymethods]
impl Figure {
    /// The figure as it is now.
    fn snapshot(&self) -> Self {
        Self(self.0.clone())
    }

    /// The numbers of a line or of points, or the places and heights of bars.
    fn data(&mut self, ax: usize, artist: usize) -> PyResult<(Vec<f64>, Vec<f64>)> {
        let artist = (self.axes(ax)?.artists.get(artist))
            .ok_or_else(|| PyIndexError::new_err("this was removed from the chart"))?;
        if let Some(a) = artist.get::<Line>() {
            Ok((a.x.clone(), a.y.clone()))
        } else if let Some(a) = artist.get::<Scatter>() {
            Ok((a.x.clone(), a.y.clone()))
        } else if let Some(a) = artist.get::<Bars>() {
            Ok((a.x.clone(), a.height.clone()))
        } else {
            Err(PyTypeError::new_err("this has no data of two rows"))
        }
    }
}
