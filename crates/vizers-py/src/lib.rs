//! `vizers._vizers`: the Python face of the `vizers` core. It converts arguments; matplotlib's names are in Python.
#![forbid(unsafe_code)]

mod animation;
mod artists;
mod axes;
mod convert;
mod fields;
mod layout;
mod space;
mod state;
mod stats;

use pyo3::exceptions::{PyIndexError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyBytes;
use vizers::{Axes, Axis, Background, FileFormat, Legend, LineFormat, Output, Scene, Share, Style};

use crate::axes::guarded;
use crate::convert::{Floats, align, background, fixed, size, style, wrong};

#[pyclass(module = "vizers._vizers")]
pub struct Figure(pub vizers::Figure);

impl Figure {
    pub fn axes(&mut self, i: usize) -> PyResult<&mut Axes> {
        // Charts that lie over each other share the cycle of colours.
        self.0.go_on(i);
        self.0
            .axes
            .get_mut(i)
            .ok_or_else(|| PyIndexError::new_err("the figure has no such axes"))
    }

    pub fn axis(&mut self, ax: usize, i: usize) -> PyResult<&mut Axis> {
        let ax = self.axes(ax)?;
        Ok(match i {
            0 => &mut ax.x,
            1 => &mut ax.y,
            _ => &mut ax.z,
        })
    }

    /// What is drawn, in another style and on another background if they are given.
    fn scene(
        &self,
        py: Python<'_>,
        look: Option<&Bound<'_, PyAny>>,
        behind: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Scene> {
        let (figure, output) = (&self.0, output(look, behind)?);
        guarded(py, || figure.render(&output))
    }
}

/// What a file has that the figure does not say itself.
fn output(look: Option<&Bound<'_, PyAny>>, behind: Option<&Bound<'_, PyAny>>) -> PyResult<Output> {
    Ok(Output {
        style: look.map(style).transpose()?,
        background: behind.map_or(Ok(Background::Own), background)?,
        ..Output::default()
    })
}

/// The number of the last artist.
pub fn added(ax: &Axes) -> usize {
    ax.artists.len() - 1
}

#[pymethods]
impl Figure {
    #[new]
    fn new() -> Self {
        Self(vizers::Figure::new())
    }

    /// Sets one thing of the figure.
    fn set(&mut self, key: &str, value: &Bound<'_, PyAny>) -> PyResult<()> {
        match key {
            "size" => {
                let (w, h): (f64, f64) = value.extract()?;
                if !(w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0) {
                    return Err(PyValueError::new_err("figsize is two numbers over zero"));
                }
                self.0.size = (w, h);
            }
            "dpi" => self.0.dpi = size(value)?,
            "style" => self.0.style = style(value)?,
            _ => return Err(PyValueError::new_err(format!("a figure has no {key:?}"))),
        }
        Ok(())
    }

    #[getter]
    fn size(&self) -> (f64, f64) {
        self.0.size
    }

    #[getter]
    fn dpi(&self) -> f64 {
        self.0.dpi
    }

    #[getter]
    fn style(&self) -> String {
        self.0.style.name.clone()
    }

    /// Empties the figure.
    fn clear(&mut self) {
        self.0.axes.clear();
        self.0.panels.clear();
        self.0.title.clear();
        self.0.labels = Default::default();
        self.0.legend = None;
        self.0.spacing = Default::default();
    }

    /// Empties one axes, which keeps its place.
    fn clear_axes(&mut self, ax: usize) -> PyResult<()> {
        self.axes(ax)?.clear();
        Ok(())
    }

    /// Gives the charts of the grid that begins with `first` their axes together: 0 for `x`, 1 for `y`.
    fn share_grid(&mut self, first: usize, axis: usize, share: &str) -> PyResult<()> {
        let share = match share {
            "none" => Share::None,
            "all" => Share::All,
            "row" => Share::Rows,
            "col" => Share::Columns,
            _ => {
                return Err(PyValueError::new_err(
                    "sharex and sharey are True, False, 'all', 'none', 'row' or 'col'",
                ));
            }
        };
        self.0.share_grid(first, axis, share);
        Ok(())
    }

    /// Ends a call that added artists: what has a colour of its own by now gives its look back to the style's cycle.
    fn settle(&mut self, ax: usize) -> PyResult<()> {
        self.axes(ax)?.settle();
        Ok(())
    }

    /// Sets one thing of an axes.
    fn set_axes(&mut self, ax: usize, key: &str, value: &Bound<'_, PyAny>) -> PyResult<()> {
        let ax = self.axes(ax)?;
        match key {
            "title" => ax.title = value.extract()?,
            "title_align" => ax.title_align = align(&value.extract::<String>()?)?,
            "hide_axes" => ax.hide_axes = value.extract()?,
            "zorder" => ax.zorder = value.extract()?,
            "grid_over" => ax.grid_over = value.extract()?,
            "aspect" => ax.aspect = value.extract()?,
            "hidden" => ax.hidden = value.extract()?,
            "face" => {
                ax.face = match value.is_none() {
                    true => None,
                    false => Some(fixed(value)?).filter(|c| c.a > 0),
                }
            }
            "legend" => {
                ax.legend = Some(Legend::named(&value.extract::<String>()?).map_err(wrong)?);
            }
            _ => return Err(PyValueError::new_err(format!("an axes has no {key:?}"))),
        }
        Ok(())
    }

    /// Sets one thing of an axis: 0 for `x`, 1 for `y`, 2 for `z`.
    fn set_axis(
        &mut self,
        ax: usize,
        axis: usize,
        key: &str,
        value: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        let axis = self.axis(ax, axis)?;
        match key {
            "label" => axis.label = value.extract()?,
            "limits" => {
                let (first, last) = value.extract()?;
                axis.set_limits(first, last);
            }
            "inverted" => axis.inverted = value.extract()?,
            "ticks" => {
                axis.set_ticks(value.extract::<Floats>()?.0);
            }
            "rotation" => axis.rotation = value.extract()?,
            "hide_labels" => axis.hide_labels = value.extract()?,
            "grid" => axis.grid = value.extract()?,
            _ if axes::set(axis, key, value)? => {}
            _ => return Err(PyValueError::new_err(format!("an axis has no {key:?}"))),
        }
        Ok(())
    }

    /// Words in place of the numbers at the ticks that an axis has.
    fn set_tick_labels(&mut self, ax: usize, axis: usize, names: Vec<String>) -> PyResult<()> {
        self.axes(ax)?.set_tick_labels(axis, names).map_err(wrong)?;
        Ok(())
    }

    fn is_inverted(&mut self, ax: usize, axis: usize) -> PyResult<bool> {
        Ok(self.axis(ax, axis)?.is_inverted())
    }

    /// Where an axis ends.
    fn limits(&self, py: Python<'_>, ax: usize, axis: usize) -> PyResult<(f64, f64)> {
        let figure = &self.0;
        let all = guarded(py, || figure.ends())?;
        all.get(ax)
            .map(|ends| ends[axis.min(2)])
            .ok_or_else(|| PyIndexError::new_err("the figure has no such axes"))
    }

    /// The bytes of a file: see `FORMATS`.
    #[pyo3(signature = (format, dpi=None, style=None, background=None, quality=None, info=Vec::new()))]
    #[allow(clippy::too_many_arguments)] // they are those of `savefig`
    fn file<'py>(
        &self,
        py: Python<'py>,
        format: &str,
        dpi: Option<f64>,
        style: Option<&Bound<'py, PyAny>>,
        background: Option<&Bound<'py, PyAny>>,
        quality: Option<u8>,
        info: Vec<(String, String)>,
    ) -> PyResult<Bound<'py, PyBytes>> {
        let format = FileFormat::named(format).map_err(wrong)?;
        let output = Output {
            dpi,
            quality,
            info,
            ..output(style, background)?
        };
        let figure = &self.0;
        let bytes = guarded(py, || figure.to_bytes(format, &output))?.map_err(wrong)?;
        Ok(PyBytes::new(py, &bytes))
    }
}

/// A page of a PDF: a figure, and the style and the background that it is drawn with.
type Page<'py> = (
    PyRef<'py, Figure>,
    Option<Bound<'py, PyAny>>,
    Option<Bound<'py, PyAny>>,
);

/// A PDF with a page for each figure.
#[pyfunction]
fn pdf<'py>(
    py: Python<'py>,
    pages: Vec<Page<'py>>,
    info: Vec<(String, String)>,
) -> PyResult<Bound<'py, PyBytes>> {
    let scenes = pages
        .iter()
        .map(|(figure, style, background)| figure.scene(py, style.as_ref(), background.as_ref()))
        .collect::<PyResult<Vec<Scene>>>()?;
    let bytes = py.detach(|| vizers::pdf(&scenes, &info)).map_err(wrong)?;
    Ok(PyBytes::new(py, &bytes))
}

/// The colour, the line style and the marker of a format such as `"r--o"`, as they are written there.
#[pyfunction]
fn split_format(text: &str) -> PyResult<[Option<&str>; 3]> {
    LineFormat::split(text).map_err(wrong)
}

/// Raises if this is not a style.
#[pyfunction]
fn check_style(value: &Bound<'_, PyAny>) -> PyResult<()> {
    style(value).map(|_| ())
}

#[pymodule]
fn _vizers(m: &Bound<'_, PyModule>) -> PyResult<()> {
    // The crate's version, as Python spells pre-releases: `0.1.0-rc.1` is `0.1.0rc1`.
    let version = env!("CARGO_PKG_VERSION")
        .replace("-alpha.", "a")
        .replace("-beta.", "b")
        .replace("-rc.", "rc");
    m.add("__version__", version)?;
    m.add("STYLES", Style::NAMES)?;
    m.add("FORMATS", FileFormat::NAMES)?;
    m.add_class::<Figure>()?;
    m.add_class::<animation::Film>()?;
    fields::register(m)?;
    state::register(m)?;
    m.add_function(wrap_pyfunction!(split_format, m)?)?;
    m.add_function(wrap_pyfunction!(check_style, m)?)?;
    m.add_function(wrap_pyfunction!(pdf, m)?)?;
    m.add_function(wrap_pyfunction!(axes::tick_values, m)?)?;
    m.add_function(wrap_pyfunction!(axes::written, m)?)?;
    m.add_function(wrap_pyfunction!(axes::scaled, m)?)?;
    m.add_function(wrap_pyfunction!(axes::check_language, m)?)?;
    m.add_function(wrap_pyfunction!(layout::mosaic, m)?)?;
    m.add_function(wrap_pyfunction!(animation::check_easing, m)?)?;
    m.add_function(wrap_pyfunction!(space::mapped, m)?)?;
    Ok(())
}
