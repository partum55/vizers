//! Boxes, arrows between places, and many shapes as one artist.

use pyo3::prelude::*;
use pyo3::types::PyDict;
use vizers::{
    Affine, Artist, Link, LinkWay, Outline, Path, Rect, ShapeUnit, Shapes, SurroundShape,
};

use crate::axes::note;
use crate::convert::{Floats, Painted, dash, fixed, paints, wrong};
use crate::text::{Place, arrow};
use crate::transform::{self, pairs};
use crate::{Figure, added};

/// A box around something, by one of matplotlib's names or as a function of your own.
#[pyclass(module = "vizers._vizers", frozen)]
pub struct Surround(pub vizers::Surround);

#[pymethods]
impl Surround {
    #[staticmethod]
    fn parse(text: &str) -> PyResult<Self> {
        vizers::Surround::parse(text).map(Self).map_err(wrong)
    }

    /// The function gets the left lower corner of what is in it, its width, its height and a size, and gives a path.
    #[staticmethod]
    fn own(f: Py<PyAny>) -> Self {
        let draw = move |r: Rect, size: f64| {
            Python::attach(|py| {
                let found = f.call1(py, (r.x, r.y, r.w, r.h, size));
                let path = found.and_then(|p| {
                    let path = p.bind(py).cast::<transform::Path>()?.get();
                    Ok(path.0.clone())
                });
                path.unwrap_or_else(|e| {
                    note(e);
                    Path::new()
                })
            })
        };
        Self(vizers::Surround {
            shape: SurroundShape::Own(Outline::new(draw)),
            pad: 0.0,
        })
    }

    /// Around a rectangle, in numbers where `y` counts up.
    fn outline(&self, x: f64, y: f64, w: f64, h: f64, size: f64) -> transform::Path {
        transform::Path(self.0.outline(Rect::new(x, y, w, h), size, false))
    }
}

/// Sets one thing of an arrow between two places.
pub fn link(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<Link>() else {
        return Ok(false);
    };
    match key {
        "arrow" => a.arrow = arrow(value.cast::<PyDict>()?)?,
        "counts" => a.counts = value.extract()?,
        "only_inside" => a.only_inside = value.extract()?,
        "along" => a.way = LinkWay::Along(path(value)?),
        _ => return Ok(false),
    }
    Ok(true)
}

/// A path, or a shape by its name and its numbers.
fn path(value: &Bound<'_, PyAny>) -> PyResult<Path> {
    Ok(crate::state::outline(value)?.outline)
}

fn paths(value: &Bound<'_, PyAny>) -> PyResult<Vec<Path>> {
    value.try_iter()?.map(|p| path(&p?)).collect()
}

/// Sets one thing of many shapes.
pub fn shapes(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<Shapes>() else {
        return Ok(false);
    };
    match key {
        "color" => a.colors = vec![value.extract::<Painted>()?.0],
        "colors" => a.colors = paints(value)?,
        "edge" => a.edges = vec![value.extract::<Painted>()?.0],
        "edges" => a.edges = paints(value)?,
        "edge_width" => {
            a.edge_widths = match value.extract::<f64>() {
                Ok(width) => vec![width],
                Err(_) => value.extract::<Floats>()?.0,
            }
        }
        "dash" => a.dashes = vec![dash(value)?],
        "dashes" => {
            let all = value.try_iter()?;
            a.dashes = all.map(|d| dash(&d?)).collect::<PyResult<_>>()?;
        }
        "filled" => a.filled = value.extract()?,
        "numbers" => {
            a.set_numbers(value.extract::<Floats>()?.0).map_err(wrong)?;
        }
        "alphas" => {
            a.set_alphas(value.extract::<Floats>()?.0).map_err(wrong)?;
        }
        "outlines" => a.outlines = paths(value)?,
        "turns" => {
            let turns: Vec<[f64; 6]> = value.extract()?;
            a.turns = turns.into_iter().map(Affine).collect();
        }
        "unit" => {
            let name: Option<String> = value.extract()?;
            let unit = name.map(|n| ShapeUnit::parse(&n).map_err(wrong));
            a.unit = unit.transpose()?;
        }
        "places" => a.places = pairs(&value.extract::<Floats>()?.0)?,
        "places_through" => a.places_through = transform::transform(value)?,
        "hatch" => a.hatch = crate::marks::hatch(value)?,
        "face" => a.colors = vec![fixed(value)?.into()],
        _ => return Ok(false),
    }
    Ok(true)
}

#[pymethods]
impl Figure {
    /// An arrow between two places.
    fn link(&mut self, ax: usize, from: Place<'_>, to: Place<'_>) -> PyResult<usize> {
        let (from, to) = (self.spot(ax, from)?, self.spot(ax, to)?);
        let ax = self.axes(ax)?;
        ax.add_link(Link::between(from, to));
        Ok(added(ax))
    }

    /// An arrow along a path.
    fn link_along(&mut self, ax: usize, line: &Bound<'_, PyAny>) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.add_link(Link::along(path(line)?));
        Ok(added(ax))
    }

    /// Other places for it.
    fn move_link(
        &mut self,
        ax: usize,
        artist: usize,
        from: Place<'_>,
        to: Place<'_>,
    ) -> PyResult<()> {
        let way = LinkWay::Between(self.spot(ax, from)?, self.spot(ax, to)?);
        let artist = self.axes(ax)?.artists.get_mut(artist);
        if let Some(link) = artist.and_then(|a| a.get_mut::<Link>()) {
            link.way = way;
        }
        Ok(())
    }

    /// Many shapes.
    fn shapes(&mut self, ax: usize, outlines: &Bound<'_, PyAny>) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.add_shapes(Shapes::new(paths(outlines)?));
        Ok(added(ax))
    }

    /// How many shapes there are in an artist, and the places of them in a row.
    fn shapes_of(&mut self, ax: usize, artist: usize) -> PyResult<(usize, Vec<f64>)> {
        let found = self.axes(ax)?.artists.get(artist);
        let found = found.and_then(|a| a.get::<Shapes>());
        Ok(found.map_or((0, Vec::new()), |a| (a.len(), a.places.concat())))
    }
}
