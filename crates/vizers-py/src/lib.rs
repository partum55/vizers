//! `vizers._vizers`: the Python face of the `vizers` core. It converts arguments; matplotlib's names are in Python.
#![forbid(unsafe_code)]

mod animation;
mod artists;
mod axes;
mod bins;
mod convert;
mod dividers;
mod fields;
mod fonts;
mod images;
mod layout;
mod marks;
mod nests;
mod rails;
mod settings;
mod shapes;
mod signals;
mod signs;
mod space;
mod state;
mod stats;
mod streams;
mod text;
mod transform;
mod triangles;
mod window;

use std::path::PathBuf;

use pyo3::exceptions::{PyIndexError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyBytes;
use vizers::{
    Axes, Axis, Background, FileFormat, Font, FontSize, Legend, LineFormat, Output, Paint, Scene,
    Share, Style,
};

use crate::axes::guarded;
use crate::convert::{Floats, align, background, fixed, size, style, wrong};
use crate::text::Words;

#[pyclass(module = "vizers._vizers")]
pub struct Figure(pub vizers::Figure);

/// In place of the number of a chart: what is on the page and in none.
pub const PAGE: usize = usize::MAX >> 1;

impl Figure {
    pub fn axes(&mut self, i: usize) -> PyResult<&mut Axes> {
        if i == PAGE {
            return Ok(&mut self.0.sheet);
        }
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

    /// What a file has that the figure does not say itself.
    fn output(
        &self,
        look: Option<&Bound<'_, PyAny>>,
        behind: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Output> {
        let look = look.map(|look| style(look, &self.0.style));
        Ok(Output {
            style: look.transpose()?,
            background: behind.map_or(Ok(Background::Own), background)?,
            ..Output::default()
        })
    }

    /// What is drawn, in another style and on another background if they are given.
    fn scene(
        &self,
        py: Python<'_>,
        look: Option<&Bound<'_, PyAny>>,
        behind: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Scene> {
        let (figure, output) = (&self.0, self.output(look, behind)?);
        guarded(py, || figure.render(&output))
    }
}

/// The number of the last artist.
pub fn added(ax: &Axes) -> usize {
    ax.artists.len() - 1
}

#[pymethods]
impl Figure {
    /// An empty figure with these settings, in a style of its own if it is given.
    #[new]
    #[pyo3(signature = (settings=None, style=None))]
    fn new(
        settings: Option<PyRef<'_, settings::Settings>>,
        style: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let mut settings = settings.map_or_else(Default::default, |s| s.0.clone());
        if let Some(style) = style {
            convert::take_style(&mut settings, style)?;
        }
        Ok(Self(settings.figure()))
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
            "style" => self.0.style = style(value, &self.0.style)?,
            "title" => self.0.title = value.extract::<Words>()?.0,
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

    /// The colour and the size in points that words have by themselves: titles, names of axes, or others.
    fn letters(&self, which: &str) -> (String, f64) {
        let (style, fonts) = (&self.0.style, &self.0.style.fonts);
        let (usual, color, size) = match which {
            "title" => (&fonts.title, style.ink, style.title_size),
            "suptitle" => (&fonts.figure_title, style.ink, 1.15 * style.title_size),
            "xlabel" | "ylabel" | "zlabel" => (&fonts.label, style.muted, style.text_size),
            "xticks" => (&fonts.ticks[0], style.muted, style.text_size),
            "yticks" => (&fonts.ticks[1], style.muted, style.text_size),
            _ => (&Font::default(), style.ink, style.text_size),
        };
        let size = match usual.size {
            Some(FontSize::Points(points)) => points,
            Some(FontSize::Times(times)) => times * style.text_size,
            None => size,
        };
        let color = match usual.color {
            Some(Paint::Fixed(color)) => color,
            Some(Paint::Cycle(i)) => style.look(i).color,
            None => color,
        };
        let words = format!("#{:02x}{:02x}{:02x}", color.r, color.g, color.b);
        (words, size)
    }

    /// Empties the figure.
    fn clear(&mut self) {
        self.0 = vizers::Figure {
            size: self.0.size,
            dpi: self.0.dpi,
            style: self.0.style.clone(),
            face: self.0.face,
            ..vizers::Figure::new()
        };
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

    /// Makes the last artist one series with another.
    fn follow(&mut self, ax: usize, artist: usize) -> PyResult<()> {
        self.axes(ax)?.follow(artist);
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
            "title" => ax.title = value.extract::<Words>()?.0,
            "title_align" => {
                ax.title_align = match value.extract::<Option<String>>()? {
                    Some(place) => Some(align(&place)?),
                    None => None,
                }
            }
            "hide_axes" => ax.hide_axes = value.extract()?,
            "zorder" => ax.zorder = value.extract()?,
            "grid_over" => ax.grid_over = value.extract()?,
            "aspect" => ax.aspect = value.extract()?,
            "loose" => ax.loose = value.extract()?,
            "box_aspect" => ax.box_aspect = value.extract()?,
            "anchor" => ax.anchor = value.extract()?,
            "see_through" => ax.see_through = value.extract()?,
            "still" => ax.still = value.extract()?,
            "forwards" => ax.forwards = value.extract()?,
            "hidden" => ax.hidden = value.extract()?,
            "face" => {
                ax.face = match value.is_none() {
                    true => None,
                    false => Some(fixed(value)?),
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
        // Charts that share an axis have its marks together.
        const TOGETHER: [&str; 5] = ["ticks", "find", "find_minor", "write", "write_minor"];
        if TOGETHER.contains(&key) && axis < 2 {
            let own = self.axis(ax, axis)?;
            let mut changed = own.clone();
            if key == "ticks" {
                changed.set_ticks(value.extract::<Floats>()?.0);
            } else {
                axes::set(&mut changed, key, value)?;
            }
            self.0.on_axis(ax, axis, |axis| {
                axis.ticks = changed.ticks.clone();
                axis.minor = changed.minor.clone();
                axis.writing = changed.writing.clone();
                axis.minor_writing = changed.minor_writing.clone();
            });
            return Ok(());
        }
        if matches!(key, "limits" | "inverted") && axis < 2 {
            let mut changed = self.axis(ax, axis)?.clone();
            match key {
                "limits" => {
                    let (first, last) = value.extract()?;
                    changed.set_limits(first, last);
                }
                _ => changed.inverted = value.extract()?,
            }
            self.0.on_axis(ax, axis, |axis| {
                (axis.limits, axis.inverted) = (changed.limits, changed.inverted);
            });
            return Ok(());
        }
        let axis = self.axis(ax, axis)?;
        match key {
            "label" => axis.label = value.extract::<Words>()?.0,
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
        let own = self.axis(ax, axis)?.clone();
        self.0.on_axis(ax, axis, |axis| {
            (axis.ticks, axis.writing) = (own.ticks.clone(), own.writing.clone());
        });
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
            ..self.output(style, background)?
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

/// The names of the built-in styles and of your own.
#[pyfunction]
fn style_names() -> Vec<String> {
    let built_in = Style::NAMES.iter().map(|name| name.to_string());
    built_in.chain(Style::own_names()).collect()
}

/// The names of matplotlib's styles that vizers has too.
#[pyfunction]
fn their_styles() -> Vec<&'static str> {
    Style::their_names()
}

/// Where your own styles are.
#[pyfunction]
fn style_folders() -> Vec<PathBuf> {
    Style::folders()
}

#[pymodule]
fn _vizers(m: &Bound<'_, PyModule>) -> PyResult<()> {
    // The crate's version, as Python spells pre-releases: `0.1.0-rc.1` is `0.1.0rc1`.
    let version = env!("CARGO_PKG_VERSION")
        .replace("-alpha.", "a")
        .replace("-beta.", "b")
        .replace("-rc.", "rc");
    m.add("__version__", version)?;
    m.add("FORMATS", FileFormat::NAMES)?;
    m.add("PAGE", PAGE)?;
    m.add_class::<Figure>()?;
    m.add_class::<triangles::Triangles>()?;
    m.add_class::<triangles::Heights>()?;
    m.add_class::<settings::Settings>()?;
    m.add_class::<animation::Film>()?;
    m.add_class::<fonts::Font>()?;
    m.add_class::<signs::Sign>()?;
    m.add_function(wrap_pyfunction!(fonts::known_fonts, m)?)?;
    m.add_function(wrap_pyfunction!(fonts::words_outline, m)?)?;
    m.add_class::<shapes::Surround>()?;
    fields::register(m)?;
    bins::register(m)?;
    images::register(m)?;
    signals::register(m)?;
    stats::register(m)?;
    space::register(m)?;
    state::register(m)?;
    transform::register(m)?;
    rails::register(m)?;
    m.add_function(wrap_pyfunction!(split_format, m)?)?;
    m.add_function(wrap_pyfunction!(pdf, m)?)?;
    m.add_function(wrap_pyfunction!(axes::tick_values, m)?)?;
    m.add_function(wrap_pyfunction!(axes::written, m)?)?;
    m.add_function(wrap_pyfunction!(axes::scaled, m)?)?;
    m.add_function(wrap_pyfunction!(axes::check_language, m)?)?;
    m.add_function(wrap_pyfunction!(style_names, m)?)?;
    m.add_function(wrap_pyfunction!(their_styles, m)?)?;
    m.add_function(wrap_pyfunction!(style_folders, m)?)?;
    m.add_function(wrap_pyfunction!(layout::mosaic, m)?)?;
    m.add_function(wrap_pyfunction!(animation::check_easing, m)?)?;
    m.add_function(wrap_pyfunction!(window::find_screen, m)?)?;
    m.add_function(wrap_pyfunction!(window::show_figure, m)?)?;
    m.add_function(wrap_pyfunction!(window::show_frames, m)?)?;
    m.add_function(wrap_pyfunction!(window::run_windows, m)?)?;
    m.add_function(wrap_pyfunction!(window::closed_windows, m)?)?;
    m.add_function(wrap_pyfunction!(window::close_window, m)?)?;
    m.add_function(wrap_pyfunction!(window::listen_to_window, m)?)?;
    m.add_function(wrap_pyfunction!(window::play_window, m)?)?;
    m.add_function(wrap_pyfunction!(window::window_events, m)?)?;
    m.add_function(wrap_pyfunction!(window::transition_frames, m)?)?;
    Ok(())
}
