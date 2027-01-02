//! Matrices as colours, contours and arrows, and how numbers become colours.

use pyo3::exceptions::{PyIndexError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict};
use vizers::{
    ArrowHead, ArrowUnit, Arrows, Artist, BarOf, BarPlace, Barbs, Blend, Color, ColorBar, Colormap,
    Contours, Edge, Faces, Heat, Hexes, Length, Levels, LineLabels, Matrix, Mesh, Norm, Paint,
    Pivot, Scatter, Shaded, Shades, Strands, Streams, Surface, Turns, grid_places,
};

use crate::Figure;
use crate::added;
use crate::axes::{font, guarded, ticks};
use crate::convert::{Floats, Painted, Values, align, dash, fixed, paints, size, wrong};
use crate::text::known;

/// The artist as one that draws numbers as colours, if its kind is in this list.
fn shaded<'a>(artist: &'a mut (dyn Artist + 'static)) -> Option<&'a mut dyn Shaded> {
    macro_rules! first {
        ($($kind:ty),*) => {$(
            if artist.get::<$kind>().is_some() {
                return artist.get_mut::<$kind>().map(|a| a as _);
            }
        )*};
    }
    first!(
        Heat,
        Contours,
        Arrows,
        Scatter,
        Hexes,
        Barbs,
        Streams,
        Mesh,
        Surface,
        Faces,
        Strands,
        vizers::Shapes
    );
    None
}

/// Colours from the lowest number to the highest. Called with numbers from 0 to 1, it gives their colours.
#[pyclass(name = "Colormap", module = "vizers._vizers", subclass)]
pub struct Map {
    map: vizers::Colormap,
    /// Who is told when it changes.
    told: Option<Py<PyAny>>,
}

impl From<vizers::Colormap> for Map {
    fn from(map: vizers::Colormap) -> Self {
        Self { map, told: None }
    }
}

/// Red, green, blue and alpha from 0 to 1.
type Parts = (f64, f64, f64, f64);
type Band = (f64, f64, Parts);

pub fn parts(c: Color) -> Parts {
    let part = |v: u8| f64::from(v) / 255.0;
    (part(c.r), part(c.g), part(c.b), part(c.a))
}

/// One colour for each number, as red, green, blue and alpha.
type Row = (f64, f64, f64, f64);

/// The turns of red, green, blue and opacity of a map.
type Curves = (Turns, Turns, Turns, Turns);

#[pymethods]
impl Map {
    /// A map of just these colours, with sharp steps between them.
    #[new]
    #[pyo3(signature = (name, colors, under=None, over=None, bad=None))]
    fn new(
        name: &str,
        colors: Vec<Bound<'_, PyAny>>,
        under: Option<&Bound<'_, PyAny>>,
        over: Option<&Bound<'_, PyAny>>,
        bad: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let colors = colors.iter().map(fixed).collect::<PyResult<Vec<_>>>()?;
        let map = Colormap::listed(name, colors).map_err(wrong)?;
        Self::from(map).with_extremes(bad, under, over, None)
    }

    /// A built-in map, or one that was registered.
    #[staticmethod]
    fn named(name: &str) -> PyResult<Self> {
        let mut map = Colormap::named(name).map_err(wrong)?;
        map.name = name.into();
        Ok(map.into())
    }

    /// A map that blends from each colour to the next, each at its place from 0 to 1.
    #[staticmethod]
    fn through(name: &str, stops: Vec<(f64, Bound<'_, PyAny>)>, steps: usize) -> PyResult<Self> {
        let stops = stops.iter().map(|(t, c)| Ok((*t, fixed(c)?)));
        let stops = stops.collect::<PyResult<Vec<_>>>()?;
        Colormap::through(name, &stops, steps)
            .map(Self::from)
            .map_err(wrong)
    }

    /// A map whose parts turn at places of their own.
    #[staticmethod]
    fn by_parts(name: &str, parts: Curves, steps: usize, gamma: f64) -> PyResult<Self> {
        let parts = [&parts.0, &parts.1, &parts.2, &parts.3];
        Colormap::by_parts(name, parts, steps, gamma)
            .map(Self::from)
            .map_err(wrong)
    }

    /// Makes its name lead to it.
    fn register(&self, name: &str, again: bool) -> PyResult<()> {
        let map = Colormap {
            name: name.into(),
            ..self.map.clone()
        };
        map.register(again).map_err(wrong)
    }

    #[getter]
    fn name(&self) -> &str {
        &self.map.name
    }

    #[setter]
    fn set_name(&mut self, name: String) {
        self.map.name = name;
    }

    #[getter(N)]
    fn len(&self) -> usize {
        self.map.stops.len()
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other.cast::<Self>().is_ok_and(|o| match o.try_borrow() {
            Ok(o) => o.map == self.map,
            Err(_) => false,
        })
    }

    /// The colours of numbers: a whole number counts them, and others go from 0 to 1.
    fn colors_of(&self, x: Floats, whole: bool) -> Vec<Row> {
        let n = self.map.stops.len() as f64;
        let place = |v: f64| match whole {
            true if v < 0.0 => -1.0,
            true if v >= n => 2.0,
            true => (v + 0.5) / n,
            false => v,
        };
        x.0.iter().map(|v| parts(self.map.at(place(*v)))).collect()
    }

    /// The same as bytes of `float64`, for arrays.
    fn bytes_of<'py>(&self, py: Python<'py>, x: Floats, whole: bool) -> Bound<'py, PyBytes> {
        let rows = self.colors_of(x, whole).into_iter();
        let bytes = rows.flat_map(|(r, g, b, a)| [r, g, b, a].map(f64::to_ne_bytes));
        PyBytes::new(py, &bytes.flatten().collect::<Vec<u8>>())
    }

    /// The colours of numbers from 0 to 1, or of whole numbers, which count its colours: red, green, blue and alpha of one
    /// number, and for an array of numbers an array with these in its last direction.
    #[pyo3(signature = (X, alpha=None, bytes=false))]
    #[allow(non_snake_case)] // it is called so in matplotlib
    fn __call__<'py>(
        slf: PyRef<'py, Self>,
        X: &Bound<'py, PyAny>,
        alpha: Option<&Bound<'py, PyAny>>,
        bytes: bool,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = X.py();
        let mapped = py.import("vizers.colors")?.getattr("_mapped")?;
        mapped.call1((slf, X, alpha, bytes))
    }

    #[pyo3(signature = (name=None))]
    fn reversed(&self, name: Option<String>) -> Self {
        let mut map = self.map.clone().reversed();
        map.name = name.unwrap_or(map.name);
        map.into()
    }

    /// Its colours as rows of red, green, blue and alpha.
    #[getter]
    fn colors(&self) -> Vec<Row> {
        self.map.stops.iter().map(|c| parts(*c)).collect()
    }

    /// The same map in this many steps.
    fn resampled(&self, lutsize: usize) -> Self {
        self.map.clone().resampled(lutsize).into()
    }

    fn copy(&self) -> Self {
        self.map.clone().into()
    }

    fn __copy__(&self) -> Self {
        self.copy()
    }

    fn __deepcopy__(&self, _memo: &Bound<'_, PyAny>) -> Self {
        self.copy()
    }

    /// The same map with other colours for gaps, and for values below and above the limits.
    #[pyo3(signature = (*, bad=None, under=None, over=None, alpha=None))]
    fn with_extremes(
        &self,
        bad: Option<&Bound<'_, PyAny>>,
        under: Option<&Bound<'_, PyAny>>,
        over: Option<&Bound<'_, PyAny>>,
        alpha: Option<f64>,
    ) -> PyResult<Self> {
        let [bad, under, over] = [bad, under, over].map(|c| c.map(fixed).transpose());
        let mut map = self.map.clone();
        map.bad = bad?.unwrap_or(map.bad);
        (map.under, map.over) = (under?.or(map.under), over?.or(map.over));
        if let Some(alpha) = alpha {
            map.stops
                .iter_mut()
                .for_each(|c| *c = Color { a: 255, ..*c }.fade(alpha));
        }
        Ok(map.into())
    }

    fn with_alpha(&self, alpha: f64) -> PyResult<Self> {
        self.with_extremes(None, None, None, Some(alpha))
    }

    /// Sets one of these colours on the map itself, and on what is drawn with it if it came from there.
    #[pyo3(signature = (*, bad=None, under=None, over=None))]
    fn set_extremes(
        slf: &Bound<'_, Self>,
        bad: Option<&Bound<'_, PyAny>>,
        under: Option<&Bound<'_, PyAny>>,
        over: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        let map = slf.borrow().with_extremes(bad, under, over, None)?.map;
        slf.borrow_mut().map = map;
        let told = slf.borrow().told.as_ref().map(|t| t.clone_ref(slf.py()));
        match told {
            Some(told) => told.call1(slf.py(), (slf,)).map(|_| ()),
            None => Ok(()),
        }
    }

    #[pyo3(signature = (color, alpha=None))]
    fn set_bad(
        slf: &Bound<'_, Self>,
        color: &Bound<'_, PyAny>,
        alpha: Option<f64>,
    ) -> PyResult<()> {
        Self::set_extremes(slf, Some(&faded(color, alpha)?), None, None)
    }

    #[pyo3(signature = (color, alpha=None))]
    fn set_under(
        slf: &Bound<'_, Self>,
        color: &Bound<'_, PyAny>,
        alpha: Option<f64>,
    ) -> PyResult<()> {
        Self::set_extremes(slf, None, Some(&faded(color, alpha)?), None)
    }

    #[pyo3(signature = (color, alpha=None))]
    fn set_over(
        slf: &Bound<'_, Self>,
        color: &Bound<'_, PyAny>,
        alpha: Option<f64>,
    ) -> PyResult<()> {
        Self::set_extremes(slf, None, None, Some(&faded(color, alpha)?))
    }

    fn get_bad(&self) -> Row {
        parts(self.map.bad)
    }

    fn get_under(&self) -> Row {
        parts(self.map.at(-1.0))
    }

    fn get_over(&self) -> Row {
        parts(self.map.at(2.0))
    }

    /// Calls this with the map after each change of it.
    fn _tell(&mut self, told: Py<PyAny>) {
        self.told = Some(told);
    }
}

/// A colour with its alpha, as it was given if there is none.
fn faded<'py>(color: &Bound<'py, PyAny>, alpha: Option<f64>) -> PyResult<Bound<'py, PyAny>> {
    let Some(alpha) = alpha else {
        return Ok(color.clone());
    };
    let (r, g, b, _) = parts(fixed(color)?);
    Ok((r, g, b, alpha).into_pyobject(color.py())?.into_any())
}

/// Takes the name from a map that was registered.
#[pyfunction]
fn unregister_colormap(name: &str) -> bool {
    Colormap::unregister(name).is_some()
}

#[pyfunction]
fn registered_colormaps() -> Vec<String> {
    Colormap::registered()
}

/// A name, or a map.
pub fn colormap(value: &Bound<'_, PyAny>) -> PyResult<Colormap> {
    match value.cast::<Map>() {
        Ok(map) => Ok(map.borrow().map.clone()),
        Err(_) => Colormap::named(&value.extract::<String>()?).map_err(wrong),
    }
}

/// A kind with its numbers, the limits, and whether values are kept inside them.
pub fn norm(value: &Bound<'_, PyAny>) -> PyResult<Norm> {
    type Parts<'py> = (String, Bound<'py, PyAny>, Option<f64>, Option<f64>, bool);
    let (kind, numbers, min, max, clip): Parts<'_> = value.extract()?;
    if kind == "function" {
        let function = numbers.unbind();
        // It is asked only when the limits are known, from any thread. What is wrong in it is a number that there is not.
        let norm = Norm::by(move |v| {
            Python::attach(|py| {
                let found = function.bind(py).call1((v,)).and_then(|v| v.extract());
                found.unwrap_or(f64::NAN)
            })
        });
        return Ok(Norm {
            clip,
            ..norm.between(min, max)
        });
    }
    let numbers: Vec<f64> = numbers.extract()?;
    let norm = match (kind.as_str(), numbers.as_slice()) {
        ("linear", []) => Norm::default(),
        ("log", []) => Norm::log(),
        ("symlog", &[threshold, scale]) => Norm::symlog(threshold, scale),
        ("asinh", &[width]) => Norm::asinh(width),
        ("power", &[gamma]) => Norm::power(gamma),
        ("two slopes", &[center]) => Norm::two_slopes(center),
        ("centered", &[center]) => Norm::centered(center),
        ("bands", _) => Norm::bands(numbers),
        _ => return Err(PyValueError::new_err(format!("there is no norm {kind:?}"))),
    };
    Ok(Norm {
        clip,
        ..norm.between(min, max)
    })
}

/// Where numbers are between the limits of a norm, from 0 to 1, or with `back` the numbers that are there.
#[pyfunction]
fn normed(norm_: &Bound<'_, PyAny>, values: Floats, back: bool) -> PyResult<Vec<f64>> {
    let norm = norm(norm_)?;
    let data = if back { &[][..] } else { &values.0 };
    let fitted = norm.fit(data.iter().copied()).map_err(wrong)?;
    let one = |v: &f64| {
        if back {
            fitted.invert(*v)
        } else {
            fitted.apply(*v)
        }
    };
    Ok(values.0.iter().map(one).collect())
}

/// A colour bar by all that it has, or nothing.
fn bar(value: &Bound<'_, PyAny>) -> PyResult<Option<ColorBar>> {
    if value.is_none() {
        return Ok(None);
    }
    let mut bar = ColorBar::default();
    for (key, value) in value.cast::<PyDict>()? {
        match key.extract::<String>()?.as_str() {
            "label" => bar.label = value.extract()?,
            "ticks" => bar.ticks = value.extract::<Option<Floats>>()?.map(|t| t.0),
            "names" => bar.names = value.extract()?,
            "shrink" => bar.length = value.extract()?,
            "anchor" => bar.anchor = value.extract::<f64>()?.clamp(0.0, 1.0),
            "extend" => bar.pointed = value.extract()?,
            "side" => {
                bar.side = match value.extract::<String>()?.as_str() {
                    "left" => Edge::Left,
                    "top" => Edge::Above,
                    "right" => Edge::Right,
                    "bottom" => Edge::Below,
                    side => return Err(PyValueError::new_err(format!("no side {side:?}"))),
                }
            }
            "lines" => bar.lines = value.extract()?,
            "even" => bar.proportional = value.extract()?,
            "small_marks" => bar.small_marks = value.extract()?,
            "numbers" => bar.numbers = value.extract()?,
            "number_size" if !value.is_none() => drop(font(&mut bar.font, "size", &value)?),
            "number_color" if !value.is_none() => drop(font(&mut bar.font, "color", &value)?),
            "number_size" | "number_color" => {}
            "lean" => bar.lean = value.extract()?,
            "contours" => bar.contours = value.extract()?,
            "label_align" => bar.label_align = align(&value.extract::<String>()?)?,
            "label_down" => bar.label_down = value.extract()?,
            "label_gap" => bar.label_gap = value.extract()?,
            "label_font" => {
                for (key, value) in value.cast::<PyDict>()? {
                    let key = key.extract::<String>()?;
                    known(crate::text::font(&mut bar.label_font, &key, &value)?, &key)?;
                }
            }
            key => return Err(PyValueError::new_err(format!("a bar has no {key:?}"))),
        }
    }
    Ok(Some(bar))
}

/// Sets one thing of an artist that draws numbers as colours.
pub fn shades(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = shaded(artist) else {
        return Ok(false);
    };
    match key {
        "map" => a.shades_mut().map = Some(colormap(value)?),
        "norm" => a.set_norm(norm(value)?).map_err(wrong)?,
        "bar" => a.shades_mut().bar = bar(value)?,
        _ => return Ok(false),
    }
    Ok(true)
}

pub fn heat(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<Heat>() else {
        return Ok(false);
    };
    match key {
        "blend" => {
            a.blend = Blend::named(&value.extract::<String>()?).map_err(wrong)?;
        }
        "reach" => a.reach = value.extract()?,
        "blend_colors" => a.blend_colors = value.extract()?,
        "alphas" => {
            a.set_alphas(value.extract::<Floats>()?.0).map_err(wrong)?;
        }
        "edge" => a.edge = Some((fixed(value)?, a.edge.map_or(1.0, |e| e.1))).filter(|e| e.0.a > 0),
        "edge_width" => {
            let width = size(value)?;
            if let Some(edge) = &mut a.edge {
                edge.1 = width;
            }
        }
        "values" => a.values = Some(value.extract()?),
        "extent" => a.set_extent(value.extract()?).map_err(wrong)?,
        "data" => {
            let (rows, cols, z): (usize, usize, Floats) = value.extract()?;
            a.set_data(Matrix::new(rows, cols, z.0).map_err(wrong)?)
                .map_err(wrong)?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

pub fn contours(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<Contours>() else {
        return Ok(false);
    };
    match key {
        "dashes" => {
            let all = value.try_iter()?.map(|v| dash(&v?));
            a.dashes = all.collect::<PyResult<_>>()?;
        }
        "corners" => a.corners = value.extract()?,
        "negative_dash" => a.negative_dash = Some(dash(value)?),
        "levels" => {
            let levels = match value.extract::<usize>() {
                Ok(count) => Levels::About(count),
                Err(_) => Levels::At(value.extract::<Floats>()?.0),
            };
            a.set_levels(levels).map_err(wrong)?;
        }
        "marks" => drop(a.set_levels(Levels::Marks(ticks(value)?)).map_err(wrong)?),
        "beyond" => {
            let (below, above) = value.extract()?;
            a.set_beyond(below, above).map_err(wrong)?;
        }
        "color" => a.colors = vec![value.extract::<Painted>()?.0],
        "colors" => a.colors = paints(value)?,
        "widths" => a.widths = value.extract::<Floats>()?.0,
        "dash" => a.dash = Some(dash(value)?),
        "line_labels" => {
            let (size, levels, words, near, colors) = value.extract()?;
            a.labels = Some(LineLabels {
                size,
                levels,
                words,
                effects: Vec::new(),
                near,
                colors: paints(&colors)?,
            });
        }
        "label_effects" => {
            let labels = a.labels.get_or_insert_default();
            labels.effects = crate::signs::effects(value)?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

pub fn arrows(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<Arrows>() else {
        return Ok(false);
    };
    match key {
        "color" => a.color = Some(value.extract::<Painted>()?.0),
        "numbers" => {
            a.set_numbers(value.extract::<Floats>()?.0).map_err(wrong)?;
        }
        "arrows" => {
            let (u, v): (Floats, Floats) = value.extract()?;
            a.set_arrows(u.0, v.0).map_err(wrong)?;
        }
        "along_axes" => a.along_axes = value.extract()?,
        "width" => {
            let (width, of): (f64, String) = value.extract()?;
            let of = match of.as_str() {
                "width" => ArrowUnit::Width,
                "height" => ArrowUnit::Height,
                "inches" => ArrowUnit::Inch,
                "x" => ArrowUnit::X,
                "y" => ArrowUnit::Y,
                "xy" => ArrowUnit::Both,
                _ => {
                    return Err(PyValueError::new_err(format!(
                        "{of:?} is not one of 'width', 'height', 'dots', 'inches', 'x', 'y' and 'xy'"
                    )));
                }
            };
            a.width = Some((width, of));
        }
        "turns" => a.turns = value.extract::<Floats>()?.0,
        "head" => {
            let (width, length, neck, least_shaft, least) = value.extract()?;
            a.head = ArrowHead {
                width,
                length,
                neck,
                least_shaft,
                least,
            };
        }
        "length" => {
            let (unit, scale): (String, f64) = value.extract()?;
            if !(scale.is_finite() && scale > 0.0) {
                return Err(PyValueError::new_err("the scale is a number over zero"));
            }
            a.length = match unit.as_str() {
                "xy" => Length::PerUnit(scale),
                "width" => Length::PerWidth(scale),
                "height" => Length::PerHeight(scale),
                "inches" => Length::PerInch(scale),
                "x" => Length::PerX(scale),
                "y" => Length::PerY(scale),
                _ => {
                    let message = format!(
                        "{unit:?} is not one of 'width', 'height', 'dots', 'inches', 'x', 'y' and 'xy'"
                    );
                    return Err(PyValueError::new_err(message));
                }
            };
        }
        "pivot" => {
            a.pivot = match value.extract::<String>()?.as_str() {
                "tail" => Pivot::Tail,
                "mid" | "middle" => Pivot::Middle,
                "tip" => Pivot::Tip,
                other => {
                    return Err(PyValueError::new_err(format!(
                        "{other:?} is not one of 'tail', 'mid' and 'tip'"
                    )));
                }
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

#[pymethods]
impl Figure {
    /// A bar beside `beside`, or that fills `inside`, of an artist or of a map and a norm. Gives its number.
    #[pyo3(signature = (*, artist=None, shades=None, beside=Vec::new(), inside=None))]
    fn add_bar(
        &mut self,
        artist: Option<(usize, usize)>,
        shades: Option<(Option<Bound<'_, PyAny>>, Bound<'_, PyAny>)>,
        beside: Vec<usize>,
        inside: Option<usize>,
    ) -> PyResult<usize> {
        let of = match (artist, shades) {
            (Some((chart, i)), _) => BarOf::Artist(chart, i),
            (None, Some((map, given))) => {
                let map = map.map(|m| colormap(&m)).transpose()?;
                let shades = Shades::of(map, norm(&given)?).map_err(wrong)?;
                BarOf::Shades(Box::new(shades))
            }
            (None, None) => return Err(PyTypeError::new_err("a bar is of something")),
        };
        let place = inside.map_or(BarPlace::Beside(beside), BarPlace::Inside);
        self.0.add_bar(of, place).map_err(wrong)?;
        Ok(self.0.bars.len() - 1)
    }

    /// What is on a bar, or `None` to hide it.
    fn set_bar(&mut self, index: usize, value: &Bound<'_, PyAny>) -> PyResult<()> {
        self.0.set_bar(index, bar(value)?).map_err(wrong)
    }

    /// A matrix as a picture. `extent` is left, right, bottom and top, and `down` puts the first row on top.
    #[allow(clippy::too_many_arguments)]
    fn image(
        &mut self,
        ax: usize,
        rows: usize,
        cols: usize,
        z: Floats,
        extent: Option<[f64; 4]>,
        down: bool,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        let z = Matrix::new(rows, cols, z.0).map_err(wrong)?;
        ax.imshow_in(z, None, extent, down).map_err(wrong)?;
        Ok(added(ax))
    }

    /// A picture that changes nothing of its chart: no limits and no shape. `parts` is 1 for numbers, and 4 for colours.
    #[allow(clippy::too_many_arguments)]
    fn picture(
        &mut self,
        ax: usize,
        rows: usize,
        cols: usize,
        parts: usize,
        z: Floats,
        extent: [f64; 4],
        down: bool,
    ) -> PyResult<usize> {
        let own = self.axes(ax)?;
        let kept = (own.x.limits, own.y.limits, own.aspect);
        let i = match parts {
            1 => self.image(ax, rows, cols, z, Some(extent), down),
            _ => self.image_colors(ax, rows, cols, z, Some(extent), down),
        };
        let own = self.axes(ax)?;
        (own.x.limits, own.y.limits, own.aspect) = kept;
        i
    }

    /// Red, green, blue and alpha of each cell, from 0 to 255.
    #[allow(clippy::too_many_arguments)]
    fn image_colors(
        &mut self,
        ax: usize,
        rows: usize,
        cols: usize,
        rgba: Floats,
        extent: Option<[f64; 4]>,
        down: bool,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        let byte = |v: f64| v.round().clamp(0.0, 255.0) as u8;
        let (colors, _) = rgba.0.as_chunks::<4>();
        let color = |c: &[f64; 4]| {
            let [r, g, b, a] = c.map(byte);
            Color { r, g, b, a }
        };
        let colors: Vec<Color> = colors.iter().map(color).collect();
        let z = Matrix::new(rows, cols, vec![0.0; colors.len()]).map_err(wrong)?;
        ax.imshow_in(z, Some(colors), extent, down).map_err(wrong)?;
        Ok(added(ax))
    }

    fn mesh(
        &mut self,
        ax: usize,
        x: Floats,
        y: Floats,
        rows: usize,
        cols: usize,
        z: Floats,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        let z = Matrix::new(rows, cols, z.0).map_err(wrong)?;
        ax.pcolormesh(&x.0, &y.0, z).map_err(wrong)?;
        Ok(added(ax))
    }

    #[allow(clippy::too_many_arguments)]
    fn contours(
        &mut self,
        ax: usize,
        x: Floats,
        y: Floats,
        rows: usize,
        cols: usize,
        z: Floats,
        filled: bool,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        let z = Matrix::new(rows, cols, z.0).map_err(wrong)?;
        if filled {
            ax.contourf(&x.0, &y.0, z).map_err(wrong)?;
        } else {
            ax.contour(&x.0, &y.0, z).map_err(wrong)?;
        }
        Ok(added(ax))
    }

    /// Contours of the same field as those of artist `i` in chart `of`.
    fn contours_of(&mut self, ax: usize, of: usize, i: usize, filled: bool) -> PyResult<usize> {
        let others = self.axes(of)?.artist::<Contours>(i).cloned();
        let others = others.ok_or_else(|| PyIndexError::new_err("these are no contours"))?;
        let ax = self.axes(ax)?;
        ax.contour_of(&others, filled).map_err(wrong)?;
        Ok(added(ax))
    }

    /// Where the colour bar of an artist is: left, top, width and height in parts of the page.
    fn bar_place(
        &self,
        py: Python<'_>,
        ax: usize,
        artist: usize,
    ) -> PyResult<Option<(f64, f64, f64, f64)>> {
        let (w, h) = (self.0.size.0 * 72.0, self.0.size.1 * 72.0);
        let figure = &self.0;
        let place = guarded(py, || figure.bar_place(ax, artist))?;
        Ok(place.map(|r| (r.x / w, r.y / h, r.w / w, r.h / h)))
    }

    /// Where the columns and rows of contours are, if they were given no places.
    #[staticmethod]
    fn contour_places(
        rows: usize,
        cols: usize,
        extent: Option<[f64; 4]>,
        down: Option<bool>,
    ) -> (Vec<f64>, Vec<f64>) {
        grid_places((rows, cols), extent, down)
    }

    fn arrows(&mut self, ax: usize, x: Values, y: Values, u: Floats, v: Floats) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.quiver(x.0, y.0, u.0, v.0).map_err(wrong)?;
        Ok(added(ax))
    }

    /// Arrows at the crossings of a grid, with `x` for each column and `y` for each row.
    #[allow(clippy::too_many_arguments)]
    fn arrows_grid(
        &mut self,
        ax: usize,
        x: Floats,
        y: Floats,
        rows: usize,
        cols: usize,
        u: Floats,
        v: Floats,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        let [u, v] = [u, v].map(|m| Matrix::new(rows, cols, m.0).map_err(wrong));
        ax.quiver_grid(&x.0, &y.0, u?, v?).map_err(wrong)?;
        Ok(added(ax))
    }

    /// The numbers that an artist draws as colours, and how many there are in a row if they are a table.
    fn color_numbers(
        &mut self,
        ax: usize,
        artist: usize,
    ) -> PyResult<(Option<Vec<f64>>, Option<usize>)> {
        let Some(artist) = self.axes(ax)?.artists.get_mut(artist) else {
            return Ok((None, None));
        };
        let columns = artist.get::<Heat>().map(|a| a.matrix().cols());
        let found = shaded(&mut **artist).and_then(|a| a.numbers().map(<[f64]>::to_vec));
        Ok((found, columns))
    }

    /// The map that an artist has, or that of the style.
    fn color_map(&mut self, ax: usize, artist: usize) -> PyResult<Map> {
        let style = self.0.style.clone();
        let artist = self.axes(ax)?.artists.get_mut(artist);
        let shaded = artist.and_then(|a| shaded(&mut **a));
        shaded
            .map(|a| Map::from(a.shades().map(&style)))
            .ok_or_else(|| PyTypeError::new_err("this does not draw numbers as colours"))
    }

    /// The limits of the norm of an artist, for the data that it has.
    fn color_limits(&mut self, ax: usize, artist: usize) -> PyResult<(f64, f64)> {
        let artist = self.axes(ax)?.artists.get_mut(artist);
        let shaded = artist.and_then(|a| shaded(&mut **a));
        let fitted = shaded.map(|a| a.shades().fitted().clone());
        fitted
            .map(|n| (n.min(), n.max()))
            .ok_or_else(|| PyTypeError::new_err("this does not draw numbers as colours"))
    }

    /// The bands of filled contours: where each begins and ends, and its colour.
    fn contour_bands(&mut self, ax: usize, artist: usize) -> PyResult<Vec<Band>> {
        let style = self.0.style.clone();
        let contours = self.axes(ax)?.artist::<Contours>(artist);
        let contours = contours.ok_or_else(|| PyIndexError::new_err("these are no contours"))?;
        let bands = contours.bands(&style).into_iter();
        Ok(bands.map(|(a, b, color)| (a, b, parts(color))).collect())
    }

    /// The lines of contours: their levels, colours, widths and dashes.
    fn contour_lines(
        &mut self,
        ax: usize,
        artist: usize,
    ) -> PyResult<Vec<(f64, Parts, f64, String)>> {
        let style = self.0.style.clone();
        let contours = self.axes(ax)?.artist::<Contours>(artist);
        let contours = contours.ok_or_else(|| PyIndexError::new_err("these are no contours"))?;
        let lines = contours.lines_in(&style).into_iter();
        Ok(lines
            .map(|(level, color, width, dash)| (level, parts(color), width, dash.name().into()))
            .collect())
    }

    fn contour_levels(&mut self, ax: usize, artist: usize) -> PyResult<Vec<f64>> {
        self.axes(ax)?
            .artist::<Contours>(artist)
            .map(|c| c.levels().to_vec())
            .ok_or_else(|| PyIndexError::new_err("these are no contours"))
    }
}

/// A colour as red, green, blue and alpha from 0 to 1.
#[pyfunction]
fn color_parts(color: Painted) -> PyResult<(f64, f64, f64, f64)> {
    match color.0 {
        Paint::Fixed(c) => Ok(parts(c)),
        Paint::Cycle(_) => Err(PyValueError::new_err(
            "a colour map has colours of its own, not those of a style",
        )),
    }
}

/// Round numbers between two, about so many, and how they are written.
#[pyfunction]
fn round_numbers(low: f64, high: f64, count: usize) -> (Vec<f64>, Vec<String>) {
    let inside = |v: &f64| (low..=high).contains(v);
    let found: Vec<f64> = vizers::round_ticks(low, high, count as f64, false)
        .into_iter()
        .filter(inside)
        .collect();
    let words = vizers::tick_labels(&found);
    (found, words)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("COLORMAPS", Colormap::names())?;
    m.add("COLOR_NAMES", Color::names().collect::<Vec<_>>())?;
    m.add_class::<Map>()?;
    m.add_function(wrap_pyfunction!(unregister_colormap, m)?)?;
    m.add_function(wrap_pyfunction!(registered_colormaps, m)?)?;
    m.add_function(wrap_pyfunction!(normed, m)?)?;
    m.add_function(wrap_pyfunction!(round_numbers, m)?)?;
    m.add_function(wrap_pyfunction!(color_parts, m)?)?;
    Ok(())
}
