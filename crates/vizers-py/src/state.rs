//! What a figure says about itself when it is asked: the other way of `set_artist`, `set_axes` and `set_axis`. Colours are those
//! of the figure's style.

use pyo3::IntoPyObjectExt;
use pyo3::exceptions::{PyIndexError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PySlice;
use vizers::{
    Area, Artist, Axes, Bars, Boxes, Color, Contours, DartSizes, Dash, Every, Faces, Guide, Line,
    Marker, Paint, Patch, Patches, Path, Point, Scatter, Steps, Strands, Style, Turn, Violins,
    Wedge,
};

use crate::artists::drop_ref;
use crate::convert::{Floats, Painted, dash, fixed, size};
use crate::fields::parts;
use crate::settings::Settings;
use crate::signs::marker;
use crate::{Figure, added, marks};

fn no_axes() -> PyErr {
    PyIndexError::new_err("the figure has no such axes")
}

/// The colour of an artist that was given none follows the style, unless the chart has a cycle of its own.
fn follows(ax: &Axes, style: &Style, series: usize) -> Paint {
    let color = ax.look(style, series).color;
    if style.look(series).color == color {
        Paint::Cycle(series)
    } else {
        Paint::Fixed(color)
    }
}

/// What is inside something, and around it.
#[derive(Default)]
struct Filling {
    faces: Vec<Color>,
    edges: Vec<Color>,
    widths: Vec<f64>,
}

fn filling(ax: &Axes, style: &Style, artist: &(dyn Artist + 'static)) -> Option<Filling> {
    let common = artist.common();
    let look = ax.look(style, common.series);
    let real = |paint: Paint, area: bool| {
        match (paint, area) {
            (Paint::Fixed(color), _) => color,
            (Paint::Cycle(i), true) => style.look(i).area,
            (Paint::Cycle(i), false) => style.look(i).color,
        }
        .fade(common.alpha)
    };
    let all = |colors: &[Paint], area: bool| -> Vec<Color> {
        if colors.is_empty() {
            return vec![if area { look.area } else { look.color }.fade(common.alpha)];
        }
        colors.iter().map(|c| real(*c, area)).collect()
    };
    let around = |edge: Option<(Color, f64)>| match edge {
        Some((color, width)) => (vec![color.fade(common.alpha)], vec![width]),
        None => Default::default(),
    };
    // Boxes and violins, of which each may have no edge.
    let groups = |colors: &[Paint], edges: &[Option<Color>], width: Option<f64>| {
        let clear = Color::hex(0).fade(0.0);
        let edge = |e: &Option<Color>| e.map_or(clear, |e| e.fade(common.alpha));
        let edges: Vec<Color> = edges.iter().map(edge).collect();
        (all(colors, true), (edges, vec![width.unwrap_or(1.0)]))
    };
    if let Some(a) = artist.get::<Faces>() {
        let n = if a.is_one_color() { 1 } else { a.things() };
        return Some(Filling {
            faces: (0..n).map(|i| a.color_of(i, style, &look)).collect(),
            edges: a.edges.iter().map(|e| e.fade(common.alpha)).collect(),
            widths: vec![a.edge_width],
        });
    }
    if let Some(a) = artist.get::<Contours>() {
        return Some(Filling {
            widths: a.widths_in(style),
            ..Filling::default()
        });
    }
    if let Some(a) = artist.get::<Strands>() {
        let n = if a.is_one_color() { 1 } else { a.lines().len() };
        let width = [0.65 * style.line_width];
        let widths = if a.widths.is_empty() {
            &width
        } else {
            a.widths.as_slice()
        };
        return Some(Filling {
            faces: Vec::new(),
            edges: (0..n).map(|i| a.color_of(i, style, &look)).collect(),
            widths: widths.to_vec(),
        });
    }
    if let Some(a) = artist.get::<vizers::Shapes>() {
        // As many as were given: one for all, or some that are taken in turn.
        let given = [a.colors.len(), a.edges.len(), a.edge_widths.len()];
        let n = match vizers::Shaded::numbers(a) {
            Some(numbers) => numbers.len(),
            None => given.into_iter().max().unwrap_or(0).max(1),
        };
        let looks: Vec<_> = (0..n).map(|i| a.look(i, style, &look)).collect();
        let edges = looks.iter().filter_map(|l| l.1);
        return Some(Filling {
            faces: looks.iter().map(|l| l.0).filter(|_| a.filled).collect(),
            edges: edges.clone().map(|e| e.0).collect(),
            widths: edges.map(|e| e.1).collect(),
        });
    }
    if let Some(a) = artist.get::<vizers::Link>() {
        let line = a.arrow.color.map_or(style.ink, |c| real(c, false));
        let filled = matches!(a.arrow.body, vizers::Body::Dart(_));
        let edge = if filled { a.arrow.edge } else { a.arrow.color };
        return Some(Filling {
            faces: vec![a.arrow.fill.map_or(line, |c| real(c, false))],
            edges: vec![edge.map_or(line, |c| real(c, false))],
            widths: vec![a.arrow.width.unwrap_or(0.55 * style.line_width)],
        });
    }
    let (faces, (edges, widths)) = if let Some(a) = artist.get::<Scatter>() {
        let width = a.edge_width.unwrap_or(1.2);
        (
            all(&a.colors, false),
            around(a.edge.map(|color| (color, width))),
        )
    } else if let Some(a) = artist.get::<Bars>() {
        let faces = all(&a.colors, true);
        let each = a.edges.iter().map(|e| (e.0.fade(common.alpha), e.1));
        match a.edges.is_empty() {
            true => (faces, around(a.edge)),
            false => (faces, each.unzip()),
        }
    } else if let Some(a) = artist.get::<Boxes>() {
        groups(&a.colors, &a.edges, a.edge_width)
    } else if let Some(a) = artist.get::<Violins>() {
        groups(&a.colors, &a.edges, a.edge_width)
    } else if let Some(a) = artist.get::<Patches>() {
        let faces = all(&a.colors, true);
        let edges = match (a.edge, a.hollow) {
            (None, true) => (faces.clone(), vec![1.2]),
            (edge, _) => around(edge),
        };
        (if a.hollow { Vec::new() } else { faces }, edges)
    } else if let Some(a) = artist.get::<Guide>() {
        let edge = a.edge.map(|edge| (edge, a.width.unwrap_or(1.0)));
        (all(a.color.as_slice(), true), around(edge))
    } else if let Some(a) = artist.get::<Area>() {
        (all(a.color.as_slice(), true), around(a.edge))
    } else if let Some(a) = artist.get::<Wedge>() {
        (all(a.color.as_slice(), true), around(a.edge))
    } else {
        let a = artist.get::<Patch>()?;
        let lined = a.edge.is_some() || a.edge_width.is_some() || !a.filled;
        let edge = lined.then(|| all(a.edge.or(a.color).as_slice(), false));
        let faces = all(a.color.as_slice(), true);
        (
            if a.filled { faces } else { Vec::new() },
            (edge.unwrap_or_default(), vec![a.edge_width.unwrap_or(1.0)]),
        )
    };
    Some(Filling {
        faces,
        edges,
        widths,
    })
}

fn line<'py>(
    py: Python<'py>,
    ax: &Axes,
    style: &Style,
    a: &Line,
    key: &str,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let color = a
        .color
        .unwrap_or_else(|| follows(ax, style, a.common.series));
    Ok(Some(match key {
        "color" => color.to_string().into_bound_py_any(py)?,
        "width" => a.width_in(style).into_bound_py_any(py)?,
        "dash" => a
            .dash
            .clone()
            .unwrap_or_else(|| ax.look(style, a.common.series).dash)
            .name()
            .into_bound_py_any(py)?,
        "marker" => a
            .marker
            .as_ref()
            .map_or("None", Marker::name)
            .into_bound_py_any(py)?,
        "size" => a.marker_size_in(style).into_bound_py_any(py)?,
        "face" => a
            .marker_face
            .unwrap_or(color)
            .to_string()
            .into_bound_py_any(py)?,
        "edge" => a
            .marker_edge
            .unwrap_or(Paint::Fixed(style.paper))
            .to_string()
            .into_bound_py_any(py)?,
        "edge_width" => a
            .marker_edge_width
            .unwrap_or(style.halo)
            .into_bound_py_any(py)?,
        "steps" => match a.steps {
            None => "default",
            Some(Steps::Before) => "steps-pre",
            Some(Steps::Middle) => "steps-mid",
            Some(Steps::After) => "steps-post",
        }
        .into_bound_py_any(py)?,
        "gap" => match a.gap_color {
            Some(paint) => paint.to_string().into_bound_py_any(py)?,
            None => py.None().into_bound(py),
        },
        "every" => match &a.every {
            Every::Nth { first: 0, step: 1 } => py.None().into_bound(py),
            Every::Nth { first: 0, step } => step.into_bound_py_any(py)?,
            Every::Nth { first, step } => (*first, *step).into_bound_py_any(py)?,
            Every::Slice { from, to, step } => {
                py.get_type::<PySlice>().call1((*from, *to, *step))?
            }
            Every::Along { first: 0.0, step } => step.into_bound_py_any(py)?,
            Every::Along { first, step } => (*first, *step).into_bound_py_any(py)?,
            Every::At(places) => places.into_bound_py_any(py)?,
        },
        _ => return Ok(None),
    }))
}

/// Sets what belongs to shapes alone.
pub fn patch(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<Patch>() else {
        return Ok(false);
    };
    match key {
        "color" => a.color = Some(value.extract::<Painted>()?.0),
        "edge" => a.edge = Some(value.extract::<Painted>()?.0),
        "edge_width" => a.edge_width = Some(size(value)?),
        "dash" => a.dash = dash(value)?,
        "filled" => a.filled = value.extract()?,
        "outline" => a.outline = outline(value)?.outline,
        _ => return Ok(false),
    }
    Ok(true)
}

/// Sets what is at the points of a line.
pub fn markers(a: &mut Line, key: &str, value: &Bound<'_, PyAny>) -> PyResult<bool> {
    let paint = || {
        let auto = value.is_none() || value.extract::<String>().is_ok_and(|v| v == "auto");
        (!auto)
            .then(|| value.extract::<Painted>().map(|p| p.0))
            .transpose()
    };
    match key {
        "face" => a.marker_face = paint()?,
        "edge" => a.marker_edge = paint()?,
        "edge_width" => a.marker_edge_width = Some(size(value)?),
        "gap_color" => a.gap_color = paint()?,
        "hollow" => {
            if value.extract()? {
                a.marker_face = Some(Paint::Fixed(crate::marks::CLEAR));
            }
        }
        "half" => {
            let name = value.extract::<Option<String>>()?;
            a.marker_half = name.map(|n| crate::signs::half(&n)).transpose()?;
        }
        "other" => a.marker_other = paint()?,
        "every" => {
            a.every = if value.is_none() {
                Every::default()
            } else if let Ok(step) = value.extract::<usize>() {
                every(0, step)?
            } else if let Ok((first, step)) = value.extract::<(usize, usize)>() {
                every(first, step)?
            } else if let Ok((from, to, step)) = value.extract() {
                if step == 0 {
                    return Err(PyValueError::new_err("markevery counts from 1"));
                }
                Every::Slice { from, to, step }
            } else if let Ok((first, step)) = value.extract::<(f64, f64)>() {
                if !(first.is_finite() && step.is_finite() && step > 0.0) {
                    return Err(PyValueError::new_err(
                        "markers are some way from each other",
                    ));
                }
                Every::Along { first, step }
            } else {
                Every::At(value.extract()?)
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

fn every(first: usize, step: usize) -> PyResult<Every> {
    if step == 0 {
        return Err(PyValueError::new_err("markevery counts from 1"));
    }
    Ok(Every::Nth { first, step })
}

/// The path of a shape.
#[pyfunction]
fn outline_of(shape: &Bound<'_, PyAny>) -> PyResult<crate::transform::Path> {
    Ok(crate::transform::Path(outline(shape)?.outline))
}

/// A shape by its name and its numbers, or a path of your own.
pub fn outline(value: &Bound<'_, PyAny>) -> PyResult<Patch> {
    if let Ok(path) = value.cast::<crate::transform::Path>() {
        return Ok(Patch::new(path.get().0.clone()));
    }
    let (kind, numbers): (String, Floats) = value.extract()?;
    let pairs = || numbers.0.as_chunks::<2>().0.iter().copied();
    Ok(match (kind.as_str(), numbers.0.as_slice()) {
        ("nothing", _) => Patch::new(Path::new()),
        ("rectangle", &[x, y, w, h, turn, ax, ay]) => {
            Patch::rectangle([x, y], w, h).turned(turn, [ax, ay])
        }
        ("ellipse", &[x, y, w, h, turn]) => Patch::ellipse([x, y], w, h).turned(turn, [x, y]),
        ("arc", &[x, y, w, h, turn, from, to]) => {
            Patch::arc([x, y], w, h, from, to).turned(turn, [x, y])
        }
        ("wedge", &[x, y, r, from, to, width]) => Patch::wedge([x, y], r, from, to, width),
        ("regular", &[x, y, corners, r, turn]) => {
            Patch::regular([x, y], corners as usize, r).turned(turn, [x, y])
        }
        ("ring", &[x, y, a, b, width, turn]) => {
            Patch::ring([x, y], [a, b], width).turned(turn, [x, y])
        }
        ("dart", &[x, y, dx, dy, shaft, head, long, half, back, inside, at_zero]) => {
            let flag = |v: f64| v != 0.0;
            let sizes = DartSizes {
                shaft,
                head,
                long,
                swept: back,
                half: [None, Some(true), Some(false)][half.rem_euclid(3.0) as usize],
                head_inside: flag(inside),
                head_at_start: flag(at_zero),
            };
            Patch::dart([x, y], [dx, dy], sizes)
        }
        ("polygon", _) => Patch::polygon(pairs()),
        ("line", _) => {
            let mut path = Path::new();
            let points: Vec<Point> = pairs().map(|[x, y]| Point::new(x, y)).collect();
            path.line_through(&points);
            Patch::new(path)
        }
        _ => {
            return Err(PyValueError::new_err(format!(
                "there is no shape {kind:?} with {} numbers",
                numbers.0.len()
            )));
        }
    })
}

/// A colour, a dash and a marker of a cycle, each of which may be missing.
type Step<'py> = (
    Option<Bound<'py, PyAny>>,
    Option<Bound<'py, PyAny>>,
    Option<Bound<'py, PyAny>>,
);

#[pymethods]
impl Figure {
    /// One thing of an artist, as `set_artist` takes it. What was not given is as the style has it.
    fn get_artist<'py>(
        &self,
        py: Python<'py>,
        ax: usize,
        artist: usize,
        key: &str,
    ) -> PyResult<Bound<'py, PyAny>> {
        let style = &self.0.style;
        let ax = match ax {
            crate::PAGE => &self.0.sheet,
            ax => self.0.axes.get(ax).ok_or_else(no_axes)?,
        };
        let artist = ax
            .artists
            .get(artist)
            .ok_or_else(|| PyIndexError::new_err("this was removed from the chart"))?;
        let common = artist.common();
        match key {
            "label" => return common.label.as_str().into_bound_py_any(py),
            "alpha" => return common.alpha.into_bound_py_any(py),
            "zorder" => return common.zorder.into_bound_py_any(py),
            "visible" => return common.visible.into_bound_py_any(py),
            "link" => return common.link.as_deref().into_bound_py_any(py),
            "sketch" => {
                let sketch = common.sketch.map(|s| (s.scale, s.length, s.randomness));
                return sketch.into_bound_py_any(py);
            }
            "id" => return common.id.as_str().into_bound_py_any(py),
            "hatches" => {
                let all = marks::hatches_of(&**artist);
                let all = all.iter().map(|h| {
                    let h = h.as_ref()?;
                    Some((h.signs().to_string(), h.color.map(parts)))
                });
                return all.collect::<Vec<_>>().into_bound_py_any(py);
            }
            "links" => {
                let links = artist.get::<Scatter>().map(|s| &s.links[..]);
                let links = links.unwrap_or_default().iter().map(|l| l.as_deref());
                return links.collect::<Vec<_>>().into_bound_py_any(py);
            }
            "wedge" => {
                if let Some(w) = artist.get::<Wedge>() {
                    let (from, to) = (w.start.to_degrees(), w.end.to_degrees());
                    return (w.center, w.radius, w.hole, from, to).into_bound_py_any(py);
                }
            }
            _ => {}
        }
        if let Some(a) = artist.get::<Line>()
            && let Some(found) = line(py, ax, style, a, key)?
        {
            return Ok(found);
        }
        if let Some(a) = artist.get::<Scatter>()
            && key == "sizes"
        {
            let usual = [style.marker_size];
            let sizes = if a.sizes.is_empty() {
                &usual[..]
            } else {
                &a.sizes
            };
            return sizes.to_vec().into_bound_py_any(py);
        }
        if let Some(a) = artist.get::<Scatter>()
            && key == "marker"
        {
            let usual = ax.look(style, a.common.series).marker;
            let marker = a.marker.as_ref().unwrap_or(&usual);
            return marker.name().into_bound_py_any(py);
        }
        if let Some(a) = artist.get::<Wedge>()
            && key == "sector"
        {
            let [x, y] = a.center;
            let (start, end) = (a.start.to_degrees(), a.end.to_degrees());
            let sector = (x, y, a.radius, start, end, a.hole * a.radius);
            return sector.into_bound_py_any(py);
        }
        if let Some(a) = artist.get::<vizers::Heat>()
            && key == "extent"
        {
            return a.extent().into_bound_py_any(py);
        }
        if let Some(a) = artist.get::<Bars>()
            && key == "sides"
        {
            let along = if a.sideways { &ax.y } else { &ax.x };
            return a.rects(style, &along.scale).into_bound_py_any(py);
        }
        if let Some(found) = filling(ax, style, &**artist) {
            let colors = |all: Vec<Color>| all.into_iter().map(parts).collect::<Vec<_>>();
            match key {
                "faces" => return colors(found.faces).into_bound_py_any(py),
                "edges" => return colors(found.edges).into_bound_py_any(py),
                "edge_widths" => return found.widths.into_bound_py_any(py),
                _ => {}
            }
        }
        Err(PyValueError::new_err(format!(
            "vizers does not say the {} of this",
            key.replace('_', " ")
        )))
    }

    /// Takes an artist out of its chart.
    fn remove(&mut self, ax: usize, artist: usize) -> PyResult<()> {
        match self.axes(ax)?.remove(artist) {
            Some(_) => Ok(()),
            None => Err(PyValueError::new_err("this was removed before")),
        }
    }

    /// Adds a shape.
    fn patch(&mut self, ax: usize, shape: &Bound<'_, PyAny>) -> PyResult<usize> {
        let patch = outline(shape)?;
        let ax = self.axes(ax)?;
        ax.add_patch(patch);
        Ok(added(ax))
    }

    /// One thing of an axes.
    fn get_axes<'py>(&self, py: Python<'py>, ax: usize, key: &str) -> PyResult<Bound<'py, PyAny>> {
        let ax = self.0.axes.get(ax).ok_or_else(no_axes)?;
        match key {
            "title" => ax.title.as_str().into_bound_py_any(py),
            "aspect" => ax.aspect.into_bound_py_any(py),
            "zorder" => ax.zorder.into_bound_py_any(py),
            "grid_over" => ax.grid_over.into_bound_py_any(py),
            "face" => {
                let style = self.0.style.face.filter(|_| ax.view == vizers::View::Flat);
                let face = ax.face.or(style);
                let face = face.map_or([0; 4], |c| [c.r, c.g, c.b, c.a]);
                face.map(|v| f64::from(v) / 255.0).into_bound_py_any(py)
            }
            "see_through" => ax.see_through.into_bound_py_any(py),
            "still" => ax.still.into_bound_py_any(py),
            "forwards" => ax.forwards.into_bound_py_any(py),
            "has_data" => ax.has_data().into_bound_py_any(py),
            _ => Err(PyValueError::new_err(format!("an axes has no {key:?}"))),
        }
    }

    /// What an axis is called: 0 for `x`, 1 for `y`, 2 for `z`.
    fn axis_label(&mut self, ax: usize, axis: usize) -> PyResult<String> {
        Ok(self.axis(ax, axis)?.label.clone())
    }

    /// Ends an axis here, whichever way it goes.
    fn set_bounds(
        &mut self,
        ax: usize,
        axis: usize,
        least: Option<f64>,
        most: Option<f64>,
    ) -> PyResult<()> {
        self.axis(ax, axis)?.set_bounds(least, most);
        Ok(())
    }

    fn set_inverted(&mut self, ax: usize, axis: usize, inverted: bool) -> PyResult<()> {
        self.axis(ax, axis)?.set_inverted(inverted);
        Ok(())
    }

    /// Gives one chart the limits of another.
    fn share_axis(&mut self, ax: usize, of: usize, axis: usize) -> PyResult<()> {
        self.axes(ax)?;
        self.axes(of)?;
        self.0.share(ax, of, axis);
        Ok(())
    }

    /// The looks that the next artists take in turn. With none, those of the style.
    fn set_cycle(&mut self, ax: usize, steps: Vec<Step<'_>>) -> PyResult<()> {
        let turns = steps
            .iter()
            .map(|(color, line, point)| {
                Ok(Turn {
                    color: color.as_ref().map(fixed).transpose()?,
                    dash: line.as_ref().map(dash).transpose()?,
                    marker: point.as_ref().map(marker).transpose()?,
                })
            })
            .collect::<PyResult<Vec<Turn>>>()?;
        drop_ref(self.axes(ax)?.set_cycle(turns));
        Ok(())
    }
}

/// Hue, saturation and value of rows of red, green and blue, or the other way.
#[pyfunction]
fn hsv(colors: Floats, back: bool) -> Vec<f64> {
    let turn = if back {
        Color::hsv_to_rgb
    } else {
        Color::rgb_to_hsv
    };
    let rows = colors.0.as_chunks::<3>().0;
    rows.iter().flat_map(|c| turn(*c)).collect()
}

/// A colour as the settings have it: red, green, blue and alpha from 0 to 1.
#[pyfunction]
fn color_in(color: Painted, settings: PyRef<'_, Settings>) -> (f64, f64, f64, f64) {
    parts(match color.0 {
        Paint::Fixed(color) => color,
        Paint::Cycle(i) => settings.0.style.look(i).color,
    })
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let names = Marker::ALL.map(|m| m.name());
    m.add("MARKERS", names)?;
    let dashes = [Dash::Solid, Dash::Dashed, Dash::DashDot, Dash::Dotted];
    m.add("DASHES", dashes.map(|d| d.name()))?;
    m.add_function(wrap_pyfunction!(outline_of, m)?)?;
    m.add_function(wrap_pyfunction!(hsv, m)?)?;
    m.add_function(wrap_pyfunction!(color_in, m)?)?;
    Ok(())
}
