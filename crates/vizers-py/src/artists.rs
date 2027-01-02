//! Lines, points and bars. Another kind of artist is a file like this: functions of `Figure` that add it, and a setter that is
//! listed in [`SETTERS`].

use pyo3::exceptions::PyIndexError;
use pyo3::prelude::*;
use vizers::{Artist, Bars, Line, Paint, Scatter, Sketch, Text};

use crate::convert::{Floats, Painted, Values, dash, fixed, in_style, paints, size, wrong};
use crate::signs::{cap, effects, join, marker};
use crate::{Figure, added, fields, marks, stats, transform};

/// Sets one thing of an artist. Gives `false` if it has no such thing, or is of another kind.
pub type Setter = fn(&mut (dyn Artist + 'static), &str, &Bound<'_, PyAny>) -> PyResult<bool>;

pub const SETTERS: &[Setter] = &[
    crate::text::text,
    crate::nests::nest,
    marks::table,
    marks::patterns,
    common,
    line,
    scatter,
    bars,
    marks::guides,
    marks::segments,
    marks::patches,
    marks::pointer,
    marks::pie_labels,
    fields::shades,
    fields::heat,
    fields::contours,
    fields::arrows,
    stats::boxes,
    stats::violins,
    stats::error_bars,
    stats::area,
    stats::stems,
    stats::wedge,
    crate::space::bodies,
    crate::bins::hexes,
    crate::bins::stairs,
    crate::bins::events,
    crate::bins::barbs,
    crate::streams::streams,
    crate::triangles::mesh,
    crate::state::patch,
    crate::shapes::link,
    crate::shapes::shapes,
];

fn common(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    if key == "transform" {
        let given = transform::transform(value)?;
        if given.is_some() && !artist.is_free() {
            let message = "this goes by the axes of its chart: it has no transform";
            return Err(pyo3::exceptions::PyNotImplementedError::new_err(message));
        }
        artist.common_mut().transform = given;
        return Ok(true);
    }
    // Words have them for their letters alone, and not for what is around those.
    if key == "effects" && artist.get::<Text>().is_none() {
        artist.common_mut().effects = effects(value)?;
        return Ok(true);
    }
    let a = artist.common_mut();
    match key {
        "label" => a.label = value.extract::<crate::text::Words>()?.0,
        "alpha" => a.alpha = value.extract()?,
        "zorder" => a.zorder = value.extract()?,
        "visible" => a.visible = value.extract()?,
        "sketch" => {
            let given: Option<(f64, f64, f64)> = value.extract()?;
            a.sketch = given.map(|(scale, length, randomness)| Sketch {
                scale,
                length,
                randomness,
            });
        }
        "link" => a.link = value.extract::<Option<String>>()?.map(Into::into),
        "id" => a.id = value.extract()?,
        "sticky" => {
            let (x, y): (Floats, Floats) = value.extract()?;
            a.sticky = [x.0, y.0];
        }
        _ => return transform::clipping(&mut a.clipping, key, value),
    }
    Ok(true)
}

fn line(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    match artist.get_mut::<Line>() {
        Some(a) => set_line(a, key, value),
        None => Ok(false),
    }
}

/// Sets one thing of a line, which may be a part of another artist.
pub fn set_line(a: &mut Line, key: &str, value: &Bound<'_, PyAny>) -> PyResult<bool> {
    match key {
        "color" => a.color = Some(value.extract::<Painted>()?.0),
        "width" => a.width = Some(size(value)?),
        "dash" => a.dash = Some(dash(value)?),
        "marker" => a.marker = Some(marker(value)?),
        "size" => a.marker_size = Some(size(value)?),
        "steps" if value.is_none() => a.steps = None,
        "steps" => a.steps = stats::steps(value)?,
        "solid_cap" => a.ends.cap = Some(cap(&value.extract::<String>()?)?),
        "solid_join" => a.ends.join = Some(join(&value.extract::<String>()?)?),
        "dashed_cap" => a.broken_ends.cap = Some(cap(&value.extract::<String>()?)?),
        "dashed_join" => a.broken_ends.join = Some(join(&value.extract::<String>()?)?),
        "data" => {
            let (x, y): (Floats, Floats) = value.extract()?;
            a.set_data(x.0, y.0).map_err(wrong)?;
        }
        _ => return crate::state::markers(a, key, value),
    }
    Ok(true)
}

fn scatter(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<Scatter>() else {
        return Ok(false);
    };
    match key {
        "color" => a.colors = vec![value.extract::<Painted>()?.0],
        "colors" => drop_ref(a.colors(paints(value)?).map_err(wrong)?),
        "numbers" => drop_ref(a.set_numbers(value.extract::<Floats>()?.0).map_err(wrong)?),
        "sizes" => drop_ref(a.sizes(value.extract::<Floats>()?.0).map_err(wrong)?),
        "alphas" => drop_ref(a.set_alphas(value.extract::<Floats>()?.0).map_err(wrong)?),
        "marker" => a.marker = Some(marker(value)?),
        "edge" => a.edge = Some(fixed(value)?),
        "edge_width" => a.edge_width = Some(size(value)?),
        "edges" => drop_ref(a.edges(edges(value)?).map_err(wrong)?),
        "links" => {
            let links: Vec<Option<String>> = value.extract()?;
            a.links = links.into_iter().map(|l| l.map(Into::into)).collect();
        }
        "data" => {
            let (x, y): (Floats, Floats) = value.extract()?;
            a.set_data(x.0, y.0).map_err(wrong)?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// Colours and widths of lines around things: one of each for all, or one for each.
fn edges(value: &Bound<'_, PyAny>) -> PyResult<Vec<(vizers::Color, f64)>> {
    let (colors, widths): (Vec<Painted>, Floats) = value.extract()?;
    let n = colors.len().max(widths.0.len());
    let of = |i: usize, len: usize| if len == 1 { 0 } else { i };
    let mut edges = Vec::new();
    for i in 0..n {
        let color = colors.get(of(i, colors.len())).map(|c| c.0);
        let width = widths.0.get(of(i, widths.0.len()));
        let (Some(vizers::Paint::Fixed(color)), Some(width)) = (color, width) else {
            let message = "edges take a colour and a width for each, or one";
            return Err(pyo3::exceptions::PyValueError::new_err(message));
        };
        edges.push((color, *width));
    }
    Ok(edges)
}

fn bars(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<Bars>() else {
        return Ok(false);
    };
    match key {
        "color" => a.colors = vec![value.extract::<Painted>()?.0],
        "colors" => drop_ref(a.colors(paints(value)?).map_err(wrong)?),
        "one_color" => {
            let (i, color): (usize, Painted) = value.extract()?;
            let usual = Paint::Cycle(a.common.series);
            stats::set_one(&mut a.colors, a.x.len(), usual, i, color.0)?;
        }
        "bottom" => drop_ref(a.bottom(value.extract::<Floats>()?.0).map_err(wrong)?),
        "widths" => drop_ref(a.widths(value.extract::<Floats>()?.0).map_err(wrong)?),
        "from_edge" => a.from_edge = value.extract()?,
        "heights" => a.set_heights(value.extract::<Floats>()?.0).map_err(wrong)?,
        "edge" => marks::set_edge(&mut a.edge, value)?,
        "edge_width" => marks::set_edge_width(&mut a.edge, value)?,
        "edges" => drop_ref(a.edges(edges(value)?).map_err(wrong)?),
        "hollow" => a.hollow = value.extract()?,
        "dash" => a.dash = dash(value)?,
        _ => return Ok(false),
    }
    Ok(true)
}

pub fn drop_ref<T>(_: &mut T) {}

#[pymethods]
impl Figure {
    fn line(&mut self, ax: usize, x: Values, y: Values) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.plot(x.0, y.0).map_err(wrong)?;
        Ok(added(ax))
    }

    fn scatter(&mut self, ax: usize, x: Values, y: Values) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.scatter(x.0, y.0).map_err(wrong)?;
        Ok(added(ax))
    }

    fn bars(&mut self, ax: usize, x: Values, height: Values) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.bar(x.0, height.0).map_err(wrong)?;
        Ok(added(ax))
    }

    fn bars_across(&mut self, ax: usize, y: Values, width: Values) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.barh(y.0, width.0).map_err(wrong)?;
        Ok(added(ax))
    }

    /// Gives an artist the look of another one.
    fn look_like(&mut self, ax: usize, artist: usize, of: usize, of_artist: usize) -> PyResult<()> {
        let of = self.axes(of)?.artists.get(of_artist).cloned();
        let of = of.ok_or_else(|| PyIndexError::new_err("the other was removed from its chart"))?;
        self.axes(ax)?.look_like(artist, &*of).map_err(wrong)
    }

    /// Sets one thing of an artist.
    fn set_artist(
        &mut self,
        ax: usize,
        artist: usize,
        key: &str,
        value: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        let style = self.0.style.clone();
        let ax = self.axes(ax)?;
        if key == "id" && matches!(ax.view, vizers::View::Orbit(_)) && value.is_truthy()? {
            let message = "in space the parts of things are in the order of their depth: they have no name in an SVG";
            return Err(pyo3::exceptions::PyNotImplementedError::new_err(message));
        }
        let artists = &mut ax.artists;
        let artist = artists
            .get_mut(artist)
            .ok_or_else(|| PyIndexError::new_err("this was removed from the chart"))?;
        let found = in_style(&style, || -> PyResult<bool> {
            for setter in SETTERS {
                if setter(&mut **artist, key, value)? {
                    return Ok(true);
                }
            }
            Ok(false)
        });
        if found? {
            return Ok(());
        }
        Err(pyo3::exceptions::PyValueError::new_err(format!(
            "this has no {key:?}"
        )))
    }
}
