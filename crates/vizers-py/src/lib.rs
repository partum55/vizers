//! `vizers._vizers`: the Python face of the `vizers` core. It converts arguments; matplotlib's names are in Python.
#![forbid(unsafe_code)]

mod animation;
mod artists;
mod convert;
mod fields;
mod layout;
mod space;
mod stats;

use pyo3::exceptions::{PyIndexError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyBytes;
use vizers::{Axes, Axis, Bins, Color, FileFormat, Legend, Output, Scene, Style, Ticks};

use crate::convert::{Floats, align, fixed, size, style, wrong};

#[pyclass(module = "vizers._vizers")]
pub struct Figure(pub vizers::Figure);

impl Figure {
    pub fn axes(&mut self, i: usize) -> PyResult<&mut Axes> {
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

    /// What is drawn, and the colour of the slide that it is for.
    fn scene(
        &self,
        style_: Option<&Bound<'_, PyAny>>,
        background: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<(Scene, Color)> {
        let style = match style_ {
            Some(s) => style(s)?,
            None => self.0.style.clone(),
        };
        let mut scene = self.0.scene_in(&style);
        scene.background = match background {
            Some(b) if b.extract::<String>().is_ok_and(|b| b == "paper") => {
                scene.background.or(Some(style.paper))
            }
            Some(b) => Some(fixed(b)?).filter(|c| c.a > 0),
            None => scene.background,
        };
        Ok((scene, style.paper))
    }
}

/// Gives the last artist its place in the cycle back if it has a colour of its own, as matplotlib does.
pub fn added(ax: &mut Axes, own_color: bool) -> usize {
    if own_color {
        ax.next_series -= 1;
    }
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
        self.0.heading = Default::default();
        self.0.spacing = Default::default();
    }

    /// Empties one axes, which keeps its place.
    fn clear_axes(&mut self, ax: usize) -> PyResult<()> {
        self.axes(ax)?.clear();
        Ok(())
    }

    fn share(&mut self, ax: usize, of: usize, axis: usize) {
        self.0.share(ax, of, axis);
    }

    /// Sets one thing of an axes.
    fn set_axes(&mut self, ax: usize, key: &str, value: &Bound<'_, PyAny>) -> PyResult<()> {
        let ax = self.axes(ax)?;
        match key {
            "title" => ax.title = value.extract()?,
            "title_align" => ax.title_align = align(&value.extract::<String>()?)?,
            "hide_axes" => ax.hide_axes = value.extract()?,
            "aspect" => ax.aspect = value.extract()?,
            "hidden" => ax.hidden = value.extract()?,
            "face" => {
                ax.face = match value.is_none() {
                    true => None,
                    false => Some(fixed(value)?).filter(|c| c.a > 0),
                }
            }
            "legend" => {
                let place: Option<(String, String)> = value.extract()?;
                let inside = place
                    .map(|(x, y)| Ok::<_, PyErr>((align(&x)?, align(&y)?)))
                    .transpose()?;
                ax.legend = Some(Legend { inside });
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
            "limits" => axis.limits = value.extract()?,
            "ticks" => axis.ticks = Ticks::At(value.extract::<Floats>()?.0),
            "names" => {
                let (at, names): (Floats, Vec<String>) = value.extract()?;
                if at.0.len() != names.len() {
                    let message = format!("{} ticks and {} labels", at.0.len(), names.len());
                    return Err(PyValueError::new_err(message));
                }
                axis.ticks = Ticks::Named(at.0, names);
            }
            "rotation" => axis.rotation = value.extract()?,
            "hide_labels" => axis.hide_labels = value.extract()?,
            "grid" => axis.grid = value.extract()?,
            _ => return Err(PyValueError::new_err(format!("an axis has no {key:?}"))),
        }
        Ok(())
    }

    /// Where an axis ends.
    fn limits(&self, ax: usize, axis: usize) -> PyResult<(f64, f64)> {
        let all = self.0.ends();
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
        let (scene, paper) = self.scene(style, background)?;
        let usual = Output::default();
        let output = Output {
            dpi: dpi.unwrap_or(self.0.dpi),
            paper,
            quality: quality.unwrap_or(usual.quality),
            info,
        };
        let bytes = py
            .detach(|| scene.to_bytes(format, &output))
            .map_err(wrong)?;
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
        .map(|(figure, style, background)| {
            let drawn = figure.scene(style.as_ref(), background.as_ref())?;
            Ok(drawn.0)
        })
        .collect::<PyResult<Vec<Scene>>>()?;
    let bytes = py.detach(|| vizers::pdf(&scenes, &info)).map_err(wrong)?;
    Ok(PyBytes::new(py, &bytes))
}

/// Counts and edges, as `numpy.histogram` gives them.
#[pyfunction]
fn histogram(
    data: Floats,
    bins: &Bound<'_, PyAny>,
    range: Option<(f64, f64)>,
    density: bool,
) -> PyResult<(Vec<f64>, Vec<f64>)> {
    let bins = match bins.extract::<usize>() {
        Ok(n) => Bins::Count(n),
        Err(_) => Bins::Edges(bins.extract::<Floats>()?.0),
    };
    let h = vizers::histogram(&data.0, &bins, range, density).map_err(wrong)?;
    Ok((h.counts, h.edges))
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
    m.add_function(wrap_pyfunction!(histogram, m)?)?;
    m.add_function(wrap_pyfunction!(check_style, m)?)?;
    m.add_function(wrap_pyfunction!(pdf, m)?)?;
    m.add_function(wrap_pyfunction!(layout::mosaic, m)?)?;
    m.add_function(wrap_pyfunction!(animation::check_easing, m)?)?;
    m.add_function(wrap_pyfunction!(space::mapped, m)?)?;
    Ok(())
}
