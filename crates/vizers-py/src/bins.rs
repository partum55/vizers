//! Histograms of every kind, hexagons, stairs, rows of events and wind barbs.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use vizers::{
    Artist, Barbs, BinRule, Bins, Counting, Cumulative, Events, Hexes, HistKind, HistLook, Matrix,
    Pivot, Reduce, Stairs, histogram2, histograms,
};

use crate::convert::{Floats, Painted, Values, dash, fixed, paints, size, wrong};
use crate::{Figure, added};

/// A number of bins, their edges, or the name of a rule.
pub struct AnyBins(pub Bins);

impl<'py> FromPyObject<'_, 'py> for AnyBins {
    type Error = PyErr;

    fn extract(obj: Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        if let Ok(count) = obj.extract() {
            return Ok(Self(Bins::Count(count)));
        }
        if let Ok(name) = obj.extract::<String>() {
            return BinRule::parse(&name)
                .map(|r| Self(Bins::Rule(r)))
                .map_err(wrong);
        }
        Ok(Self(Bins::Edges(obj.extract::<Floats>()?.0)))
    }
}

fn all(rows: Vec<Floats>) -> Vec<Vec<f64>> {
    rows.into_iter().map(|r| r.0).collect()
}

pub fn hexes(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<Hexes>() else {
        return Ok(false);
    };
    match key {
        "values" => drop(a.set_values(value.extract::<Floats>()?.0).map_err(wrong)?),
        "edge" => a.edge = Some((fixed(value)?, a.edge.map_or(1.0, |e| e.1))).filter(|e| e.0.a > 0),
        "edge_width" => {
            let width = size(value)?;
            if let Some(edge) = &mut a.edge {
                edge.1 = width;
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

pub fn stairs(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<Stairs>() else {
        return Ok(false);
    };
    match key {
        "color" => a.color = Some(value.extract::<Painted>()?.0),
        "edge" => a.edge = Some(fixed(value)?),
        "width" => a.width = Some(size(value)?),
        "dash" => a.dash = Some(dash(value)?),
        "filled" => {
            a.filled = value.extract()?;
            a.common.zorder = if a.filled { 1.0 } else { 2.0 };
        }
        "base" => drop(a.base(value.extract::<Floats>()?.0).map_err(wrong)?),
        "sideways" => a.sideways = value.extract()?,
        "stairs" => {
            let (values, edges): (Floats, Option<Floats>) = value.extract()?;
            a.set_data(values.0, edges.map(|e| e.0)).map_err(wrong)?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

pub fn events(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<Events>() else {
        return Ok(false);
    };
    match key {
        "color" => a.color = Some(value.extract::<Painted>()?.0),
        "width" => a.width = Some(size(value)?),
        "dash" => a.dash = dash(value)?,
        "upright" => a.upright = value.extract()?,
        "positions" => a.at = value.extract::<Floats>()?.0,
        "offset" => a.offset = value.extract()?,
        "length" => a.length = value.extract()?,
        _ => return Ok(false),
    }
    Ok(true)
}

pub fn barbs(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<Barbs>() else {
        return Ok(false);
    };
    match key {
        "color" => a.color = Some(value.extract::<Painted>()?.0),
        "colors" => a.colors = paints(value)?,
        "flag_color" => a.flag_color = Some(value.extract::<Painted>()?.0),
        "width" => a.width = Some(size(value)?),
        "length" => a.length = Some(size(value)?),
        "numbers" => drop(a.set_numbers(value.extract::<Floats>()?.0).map_err(wrong)?),
        "wind" => {
            let (u, v): (Floats, Floats) = value.extract()?;
            a.set_wind(u.0, v.0).map_err(wrong)?;
        }
        "pivot" => {
            a.pivot = match value.extract::<String>()?.as_str() {
                "tip" => Pivot::Tip,
                "mid" | "middle" => Pivot::Middle,
                other => {
                    return Err(PyValueError::new_err(format!(
                        "{other:?} is not one of 'tip' and 'middle'"
                    )));
                }
            }
        }
        "steps" => {
            let steps: [f64; 3] = value.extract()?;
            if !steps.iter().all(|s| s.is_finite() && *s > 0.0) {
                return Err(PyValueError::new_err(
                    "a half barb, a barb and a flag stand for numbers over zero",
                ));
            }
            a.steps = steps;
        }
        "parts" => a.parts = value.extract()?,
        "rounding" => a.rounding = value.extract()?,
        "fill_calm" => a.fill_calm = value.extract()?,
        "flip" => a.flip = value.extract()?,
        _ => return Ok(false),
    }
    Ok(true)
}

fn drop<T>(_: &mut T) {}

#[pymethods]
impl Figure {
    /// Counts data sets in the same bins and draws them. Gives the counts, the edges and the number of the first artist.
    #[expect(clippy::too_many_arguments)]
    #[pyo3(signature = (ax, groups, bins, range, density, stacked, cumulative, weights, kind, width, align, sideways, base))]
    fn hist(
        &mut self,
        ax: usize,
        groups: Vec<Floats>,
        bins: AnyBins,
        range: Option<(f64, f64)>,
        density: bool,
        stacked: bool,
        cumulative: i32,
        weights: Vec<Floats>,
        kind: &str,
        width: Option<f64>,
        align: f64,
        sideways: bool,
        base: Floats,
    ) -> PyResult<(Vec<Vec<f64>>, Vec<f64>, usize)> {
        let how = Counting {
            range,
            density,
            stacked,
            cumulative: match cumulative {
                0 => Cumulative::No,
                n if n > 0 => Cumulative::Up,
                _ => Cumulative::Down,
            },
            weights: all(weights),
        };
        let counted = histograms(&all(groups), &bins.0, &how).map_err(wrong)?;
        let look = HistLook {
            kind: match kind {
                "step" => HistKind::Outline,
                "stepfilled" => HistKind::Filled,
                _ => HistKind::Bars,
            },
            stacked,
            width,
            align,
            sideways,
            base: base.0,
        };
        let ax = self.axes(ax)?;
        let made = ax.hist_groups(&counted, &look).map_err(wrong)?;
        Ok((counted.tops, counted.edges, made.start))
    }

    /// The number of the first series. The others follow.
    fn grouped_bar(
        &mut self,
        ax: usize,
        places: Floats,
        series: Vec<Floats>,
        between: f64,
        gap: f64,
        sideways: bool,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        let made = ax
            .grouped_bar(&places.0, &all(series), between, gap, sideways)
            .map_err(wrong)?;
        Ok(made.start)
    }

    #[expect(clippy::too_many_arguments)]
    fn hexbin(
        &mut self,
        ax: usize,
        x: Values,
        y: Values,
        count: [usize; 2],
        extent: Option<[f64; 4]>,
        numbers: Option<Floats>,
        how: &str,
        at_least: usize,
        strips: bool,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        let hexes = ax.hexbin(x.0, y.0, count, extent).map_err(wrong)?;
        let how = match how {
            "sum" => Reduce::Sum,
            "min" => Reduce::Least,
            "max" => Reduce::Greatest,
            "median" => Reduce::Median,
            _ => Reduce::Mean,
        };
        if let Some(numbers) = &numbers {
            hexes.reduce(&numbers.0, how).map_err(wrong)?;
        }
        if strips {
            let numbers = numbers.as_ref().map(|n| n.0.as_slice());
            hexes.strips(numbers, how).map_err(wrong)?;
        }
        if at_least > 1 {
            hexes.at_least(at_least).map_err(wrong)?;
        }
        Ok(ax.artists.len() - 1)
    }

    /// The middles of the hexagons, and their numbers.
    fn hexagons(&mut self, ax: usize, artist: usize) -> PyResult<(Vec<[f64; 2]>, Vec<f64>)> {
        let hexes = self.axes(ax)?.artist::<Hexes>(artist);
        let hexes = hexes.ok_or_else(|| PyValueError::new_err("these are no hexagons"))?;
        let all = hexes.middles().zip(hexes.values());
        Ok(all
            .filter(|(_, v)| !v.is_nan())
            .map(|(m, v)| (m, *v))
            .unzip())
    }

    /// The points in each hexagon that has some, by their number.
    fn hexagon_points(&mut self, ax: usize, artist: usize) -> PyResult<Vec<Vec<usize>>> {
        let hexes = self.axes(ax)?.artist::<Hexes>(artist);
        let hexes = hexes.ok_or_else(|| PyValueError::new_err("these are no hexagons"))?;
        Ok(hexes.points().to_vec())
    }

    fn stairs(&mut self, ax: usize, values: Floats, edges: Floats) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.stairs(values.0, edges.0).map_err(wrong)?;
        Ok(added(ax))
    }

    /// The share of values that are not above each, as a line.
    fn ecdf(
        &mut self,
        ax: usize,
        data: Floats,
        weights: Option<Floats>,
        above: bool,
        sideways: bool,
        compress: bool,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        let weights = weights.as_ref().map(|w| w.0.as_slice());
        ax.ecdf_in(&data.0, weights, above, sideways, compress)
            .map_err(wrong)?;
        Ok(added(ax))
    }

    /// The cells that are further from zero than `precision`.
    fn spy(
        &mut self,
        ax: usize,
        rows: usize,
        cols: usize,
        cells: Floats,
        precision: f64,
        down: bool,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        let matrix = Matrix::new(rows, cols, cells.0).map_err(wrong)?;
        ax.spy_in(matrix, precision, down).map_err(wrong)?;
        Ok(added(ax))
    }

    fn stairs_data(&mut self, ax: usize, artist: usize) -> PyResult<(Vec<f64>, Vec<f64>)> {
        let stairs = self.axes(ax)?.artist::<Stairs>(artist);
        let stairs = stairs.ok_or_else(|| PyValueError::new_err("these are no stairs"))?;
        let (values, edges) = stairs.data();
        Ok((values.to_vec(), edges.to_vec()))
    }

    /// The number of the first row. The others follow.
    fn events(
        &mut self,
        ax: usize,
        rows: Vec<Floats>,
        offsets: Floats,
        lengths: Floats,
    ) -> PyResult<usize> {
        let made = self
            .axes(ax)?
            .eventplot_rows(all(rows), &offsets.0, &lengths.0);
        Ok(made.map_err(wrong)?.start)
    }

    fn barbs(&mut self, ax: usize, x: Values, y: Values, u: Floats, v: Floats) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.barbs(x.0, y.0, u.0, v.0).map_err(wrong)?;
        Ok(added(ax))
    }

    #[expect(clippy::too_many_arguments)]
    fn barbs_grid(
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
        ax.barbs_grid(&x.0, &y.0, u?, v?).map_err(wrong)?;
        Ok(added(ax))
    }
}

/// Rows, columns, counts and the edges along x and y.
type Counted2 = (usize, usize, Vec<f64>, Vec<f64>, Vec<f64>);

#[pyfunction]
fn histogram_2d(
    x: Floats,
    y: Floats,
    bins: (AnyBins, AnyBins),
    range: [Option<(f64, f64)>; 2],
    density: bool,
    weights: Option<Floats>,
) -> PyResult<Counted2> {
    let weights = weights.as_ref().map(|w| w.0.as_slice());
    let h =
        histogram2(&x.0, &y.0, [&bins.0.0, &bins.1.0], range, density, weights).map_err(wrong)?;
    Ok((
        h.counts.rows(),
        h.counts.cols(),
        h.counts.values().to_vec(),
        h.x_edges,
        h.y_edges,
    ))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(histogram_2d, m)?)?;
    Ok(())
}
