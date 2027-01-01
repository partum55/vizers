//! Boxes, violins, error bars, areas, stems and pies.

use pyo3::exceptions::{PyIndexError, PyValueError};
use pyo3::prelude::*;
use vizers::{
    Area, Artist, Bandwidth, Baseline, Boxes, Color, ErrorBars, Paint, Pie, Side, Stems, Steps,
    Violins, Wedge, Whiskers,
};

use crate::artists::{drop_ref, marker, set_line};
use crate::convert::{Floats, Painted, Values, dash, fixed, paints, size, wrong};
use crate::marks::{hatches, set_edge, set_edge_width, set_markers};
use crate::text::{font, known};
use crate::{Figure, added};

/// Where a line jumps, or `"default"` if it does not.
pub fn steps(value: &Bound<'_, PyAny>) -> PyResult<Option<Steps>> {
    match value.extract::<String>()?.as_str() {
        "pre" | "steps" | "steps-pre" => Ok(Some(Steps::Before)),
        "post" | "steps-post" => Ok(Some(Steps::After)),
        "mid" | "steps-mid" => Ok(Some(Steps::Middle)),
        "default" => Ok(None),
        other => Err(PyValueError::new_err(format!(
            "a step is 'pre', 'post' or 'mid', not {other:?}"
        ))),
    }
}

/// Sets the value of one mark of `n`, and keeps the others at what they were.
pub fn set_one<T: Clone>(all: &mut Vec<T>, n: usize, rest: T, i: usize, value: T) -> PyResult<()> {
    if all.len() != n {
        let rest = all.first().cloned().unwrap_or(rest);
        *all = vec![rest; n];
    }
    *all.get_mut(i)
        .ok_or_else(|| PyIndexError::new_err("there is no such mark"))? = value;
    Ok(())
}

fn seen(color: Color) -> Option<Color> {
    Some(color).filter(|c| c.a > 0)
}

fn many(value: &Bound<'_, PyAny>) -> PyResult<Vec<Vec<f64>>> {
    let rows: Vec<Floats> = value.extract()?;
    Ok(rows.into_iter().map(|r| r.0).collect())
}

pub fn boxes(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<Boxes>() else {
        return Ok(false);
    };
    let (n, series) = (a.at.len(), a.common.series);
    match key {
        "color" => a.colors = vec![value.extract::<Painted>()?.0],
        "colors" => drop_ref(a.colors(paints(value)?).map_err(wrong)?),
        "one_color" => {
            let (i, color): (usize, Painted) = value.extract()?;
            set_one(&mut a.colors, n, Paint::Cycle(series), i, color.0)?;
        }
        "edge" => a.edges = vec![seen(fixed(value)?)],
        "one_edge" => {
            let (i, color): (usize, Bound<'_, PyAny>) = value.extract()?;
            set_one(&mut a.edges, n, None, i, seen(fixed(&color)?))?;
        }
        "edge_width" => a.edge_width = Some(size(value)?),
        "names" => drop_ref(a.names(value.extract::<Vec<String>>()?).map_err(wrong)?),
        "ticks" => a.ticks = value.extract()?,
        "at" => drop_ref(a.at(value.extract::<Floats>()?.0).map_err(wrong)?),
        "widths" => drop_ref(a.widths(value.extract::<Floats>()?.0).map_err(wrong)?),
        "whiskers" => {
            let whiskers = match value.extract::<(f64, f64)>() {
                Ok((lo, hi)) => Whiskers::Percentiles(lo, hi),
                Err(_) => Whiskers::Iqr(value.extract()?),
            };
            a.whiskers(whiskers).map_err(wrong)?;
        }
        "sideways" => a.sideways = value.extract()?,
        "filled" => a.filled = value.extract()?,
        "notch" => a.notch = value.extract()?,
        "caps" => a.caps = value.extract()?,
        "outliers" => a.outliers = value.extract()?,
        "mean" => a.mean = value.extract()?,
        "width" => a.line_width = Some(size(value)?),
        "whisker_color" => a.whisker_look.color = Some(value.extract::<Painted>()?.0),
        "whisker_width" => a.whisker_look.width = Some(size(value)?),
        "whisker_dash" => a.whisker_look.dash = dash(value)?,
        "cap_color" => a.cap_look.color = Some(value.extract::<Painted>()?.0),
        "cap_line" => a.cap_look.width = Some(size(value)?),
        "cap_dash" => a.cap_look.dash = dash(value)?,
        "cap_widths" => a.cap_width = value.extract::<Floats>()?.0,
        "median_dash" => a.median_dash = dash(value)?,
        "bodies" => a.bodies = value.extract()?,
        "mean_line" => a.mean_line = value.extract()?,
        "mean_color" => a.mean_look.color = Some(value.extract::<Painted>()?.0),
        "mean_width" => a.mean_look.width = Some(size(value)?),
        "mean_dash" => a.mean_look.dash = dash(value)?,
        "mean_marker" => a.mean_marker = Some(marker(value)?),
        "mean_size" => a.mean_size = Some(size(value)?),
        "mean_fill" => drop(set_markers(&mut a.mean_markers, "marker_fill", value)?),
        "mean_edge" => drop(set_markers(&mut a.mean_markers, "marker_edge", value)?),
        "median_color" => a.median_color = Some(value.extract::<Painted>()?.0),
        "outlier_color" => a.outlier_color = Some(value.extract::<Painted>()?.0),
        "median_width" => a.median_width = Some(size(value)?),
        "marker" => a.marker = Some(marker(value)?),
        "size" => a.marker_size = Some(size(value)?),
        _ => return Ok(false),
    }
    Ok(true)
}

pub fn violins(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<Violins>() else {
        return Ok(false);
    };
    let (n, series) = (a.at.len(), a.common.series);
    match key {
        "color" => a.colors = vec![value.extract::<Painted>()?.0],
        "colors" => drop_ref(a.colors(paints(value)?).map_err(wrong)?),
        "one_color" => {
            let (i, color): (usize, Painted) = value.extract()?;
            set_one(&mut a.colors, n, Paint::Cycle(series), i, color.0)?;
        }
        "edge" => a.edges = vec![seen(fixed(value)?)],
        "one_edge" => {
            let (i, color): (usize, Bound<'_, PyAny>) = value.extract()?;
            set_one(&mut a.edges, n, None, i, seen(fixed(&color)?))?;
        }
        "edge_width" => a.edge_width = Some(size(value)?),
        "names" => drop_ref(a.names(value.extract::<Vec<String>>()?).map_err(wrong)?),
        "ticks" => a.ticks = value.extract()?,
        "at" => drop_ref(a.at(value.extract::<Floats>()?.0).map_err(wrong)?),
        "widths" => drop_ref(a.widths(value.extract::<Floats>()?.0).map_err(wrong)?),
        "line_color" => a.line_color = Some(value.extract::<Painted>()?.0),
        "bandwidth" => {
            let bandwidth = match value.extract::<String>().as_deref() {
                Ok("scott") => Bandwidth::Scott,
                Ok("silverman") => Bandwidth::Silverman,
                Ok(other) => {
                    return Err(PyValueError::new_err(format!(
                        "bw_method is 'scott', 'silverman' or a number, not {other:?}"
                    )));
                }
                Err(_) => Bandwidth::Factor(value.extract()?),
            };
            a.bandwidth(bandwidth).map_err(wrong)?;
        }
        "points" => drop_ref(a.points(value.extract()?).map_err(wrong)?),
        "quantiles" => drop_ref(a.quantiles(many(value)?).map_err(wrong)?),
        "sideways" => a.sideways = value.extract()?,
        "side" => {
            a.side = match value.extract::<String>()?.as_str() {
                "both" => Side::Both,
                "low" => Side::Low,
                "high" => Side::High,
                other => {
                    return Err(PyValueError::new_err(format!(
                        "side is 'both', 'low' or 'high', not {other:?}"
                    )));
                }
            }
        }
        "median" => a.median = value.extract()?,
        "mean" => a.mean = value.extract()?,
        "ends" => a.ends = value.extract()?,
        _ => return Ok(false),
    }
    Ok(true)
}

pub fn error_bars(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<ErrorBars>() else {
        return Ok(false);
    };
    match key {
        "x_errors" | "y_errors" => {
            let (down, up): (Floats, Floats) = value.extract()?;
            let set = if key == "x_errors" {
                a.x_errors(&down.0, &up.0)
            } else {
                a.y_errors(&down.0, &up.0)
            };
            set.map_err(wrong)?;
        }
        "error_color" => a.color = Some(value.extract::<Painted>()?.0),
        "ink" => a.ink = value.extract()?,
        "error_width" => a.width = Some(size(value)?),
        "cap" => a.cap = size(value)?,
        "cap_line" => a.cap_width = Some(size(value)?),
        "error_dash" => a.dash = dash(value)?,
        "x_lower" => a.lower[0] = value.extract()?,
        "x_upper" => a.upper[0] = value.extract()?,
        "y_lower" => a.lower[1] = value.extract()?,
        "y_upper" => a.upper[1] = value.extract()?,
        "errors_every" => a.every = value.extract()?,
        "above" => a.above = value.extract()?,
        // New points would leave the bars where they were.
        "data" => return Ok(false),
        _ => return set_line(&mut a.line, key, value),
    }
    Ok(true)
}

pub fn area(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<Area>() else {
        return Ok(false);
    };
    match key {
        "color" => a.color = Some(value.extract::<Painted>()?.0),
        "edge" => set_edge(&mut a.edge, value)?,
        "edge_width" => set_edge_width(&mut a.edge, value)?,
        "dash" => a.dash = dash(value)?,
        "only" => {
            let (only, to_crossings): (Vec<bool>, bool) = value.extract()?;
            a.only(only, to_crossings).map_err(wrong)?;
        }
        "steps" => a.steps = steps(value)?,
        _ => return Ok(false),
    }
    Ok(true)
}

pub fn stems(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<Stems>() else {
        return Ok(false);
    };
    match key {
        "color" => a.color = Some(value.extract::<Painted>()?.0),
        "width" => a.width = Some(size(value)?),
        "dash" => a.dash = dash(value)?,
        "marker" => a.marker = Some(marker(value)?),
        "marker_color" => a.marker_color = Some(value.extract::<Painted>()?.0),
        "size" => a.marker_size = Some(size(value)?),
        "bottom" => a.bottom = value.extract()?,
        "heads" => a.heads = value.extract()?,
        "base" => a.base = value.extract()?,
        "base_dash" => a.base_dash = dash(value)?,
        "base_color" => a.base_color = Some(value.extract::<Painted>()?.0),
        "sideways" => a.sideways = value.extract()?,
        _ => return Ok(false),
    }
    Ok(true)
}

pub fn wedge(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<Wedge>() else {
        return Ok(false);
    };
    match key {
        "color" => a.color = Some(value.extract::<Painted>()?.0),
        "edge" => set_edge(&mut a.edge, value)?,
        "edge_width" => set_edge_width(&mut a.edge, value)?,
        "dash" => a.dash = dash(value)?,
        _ => return Ok(false),
    }
    Ok(true)
}

#[pymethods]
impl Figure {
    fn boxes(&mut self, ax: usize, groups: Vec<Floats>) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.boxplot(groups.into_iter().map(|g| g.0).collect())
            .map_err(wrong)?;
        Ok(added(ax))
    }

    fn violins(&mut self, ax: usize, groups: Vec<Floats>) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.violinplot(groups.into_iter().map(|g| g.0).collect())
            .map_err(wrong)?;
        Ok(added(ax))
    }

    fn error_bars(&mut self, ax: usize, x: Values, y: Values) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.errorbar(x.0, y.0).map_err(wrong)?;
        Ok(added(ax))
    }

    /// A band has its colour from a cycle of its own.
    fn area(
        &mut self,
        ax: usize,
        x: Values,
        low: Values,
        high: Values,
        sideways: bool,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        if sideways {
            ax.fill_betweenx(x.0, low.0, high.0).map_err(wrong)?;
        } else {
            ax.fill_between(x.0, low.0, high.0).map_err(wrong)?;
        }
        Ok(added(ax))
    }

    /// The number of the first layer. The others follow.
    fn stack(
        &mut self,
        ax: usize,
        x: Values,
        layers: Vec<Floats>,
        baseline: &str,
    ) -> PyResult<usize> {
        let baseline = match baseline {
            "zero" => Baseline::Zero,
            "sym" => Baseline::Sym,
            "wiggle" => Baseline::Wiggle,
            "weighted_wiggle" => Baseline::WeightedWiggle,
            _ => {
                return Err(PyValueError::new_err(format!(
                    "baseline is 'zero', 'sym', 'wiggle' or 'weighted_wiggle', not {baseline:?}"
                )));
            }
        };
        let ax = self.axes(ax)?;
        let layers: Vec<Vec<f64>> = layers.into_iter().map(|l| l.0).collect();
        let first = ax.artists.len();
        ax.stackplot(x.0, &layers, baseline).map_err(wrong)?;
        Ok(first)
    }

    fn stems(&mut self, ax: usize, x: Values, y: Values) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.stem(x.0, y.0).map_err(wrong)?;
        Ok(added(ax))
    }

    /// The number of the first wedge. The others follow, and then what is written on the pie.
    fn pie(
        &mut self,
        ax: usize,
        values: Floats,
        options: &Bound<'_, pyo3::types::PyDict>,
    ) -> PyResult<usize> {
        let mut pie = Pie::new(values.0);
        for (key, value) in options {
            match key.extract::<String>()?.as_str() {
                "names" => pie.names = value.extract()?,
                "shares" => pie.shares = value.extract()?,
                "start" => pie.start = value.extract()?,
                "clockwise" => pie.clockwise = value.extract()?,
                "whole" => pie.whole = value.extract()?,
                "apart" => pie.apart = value.extract::<Floats>()?.0,
                "center" => pie.center = value.extract()?,
                "radius" => pie.radius = value.extract()?,
                "hole" => pie.hole = value.extract()?,
                "colors" => pie.colors = paints(&value)?,
                "name_distance" => pie.name_distance = value.extract()?,
                "hatches" => pie.hatches = hatches(&value)?,
                "turned" => pie.turned = value.extract()?,
                "share_distance" => pie.share_distance = value.extract()?,
                key => {
                    font(&mut pie.name_font, key, &value)?;
                    known(font(&mut pie.share_font, key, &value)?, key)?;
                }
            }
        }
        let ax = self.axes(ax)?;
        let wedges = ax.pie(pie).map_err(wrong)?;
        Ok(wedges.start)
    }

    /// What a box plot found in each group, by matplotlib's names.
    fn box_stats<'py>(
        &mut self,
        py: Python<'py>,
        ax: usize,
        artist: usize,
    ) -> PyResult<Vec<Option<Bound<'py, pyo3::types::PyDict>>>> {
        let boxes = self.axes(ax)?.artist::<Boxes>(artist);
        let boxes = boxes.ok_or_else(|| PyIndexError::new_err("this is no box plot"))?;
        let found = boxes.stats().iter().map(|s| {
            let Some(s) = s else { return Ok(None) };
            let d = pyo3::types::PyDict::new(py);
            for (key, value) in [
                ("mean", s.mean),
                ("med", s.median),
                ("q1", s.q1),
                ("q3", s.q3),
                ("whislo", s.whisker_low),
                ("whishi", s.whisker_high),
                ("cilo", s.notch_low),
                ("cihi", s.notch_high),
            ] {
                d.set_item(key, value)?;
            }
            d.set_item("fliers", s.outliers.clone())?;
            Ok(Some(d))
        });
        found.collect()
    }
}
