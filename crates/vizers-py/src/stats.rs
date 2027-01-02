//! Boxes, violins, error bars, areas, stems and pies.

use pyo3::exceptions::{PyIndexError, PyKeyError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;
use vizers::{
    Area, Artist, Bandwidth, Baseline, BoxPart, BoxRule, BoxStats, Boxes, Color, ErrorBars,
    LineLook, Paint, Pie, Shadow, Side, Stems, Steps, ViolinPart, ViolinStats, Violins, Wedge,
    Whiskers,
};

use crate::artists::{drop_ref, set_line};
use crate::convert::{Floats, Painted, Values, dash, fixed, paints, size, wrong};
use crate::marks::{hatches, set_edge, set_edge_width, set_markers};
use crate::signs::marker;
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

fn line_look(look: &mut LineLook, key: &str, value: &Bound<'_, PyAny>) -> PyResult<bool> {
    match key {
        "color" => look.color = Some(value.extract::<Painted>()?.0),
        "width" => look.width = Some(size(value)?),
        "dash" => look.dash = dash(value)?,
        _ => return Ok(false),
    }
    Ok(true)
}

/// How far whiskers reach: a number, or two percentiles.
fn whiskers(value: &Bound<'_, PyAny>) -> PyResult<Whiskers> {
    Ok(match value.extract::<(f64, f64)>() {
        Ok((lo, hi)) => Whiskers::Percentiles(lo, hi),
        Err(_) => Whiskers::Iqr(value.extract()?),
    })
}

/// How wide the kernels of violins are: the name of a rule, a number, or one for each.
fn bandwidths(value: &Bound<'_, PyAny>) -> PyResult<Vec<Bandwidth>> {
    match value.extract::<String>().as_deref() {
        Ok("scott") => Ok(vec![Bandwidth::Scott]),
        Ok("silverman") => Ok(vec![Bandwidth::Silverman]),
        Ok(other) => Err(PyValueError::new_err(format!(
            "bw_method is 'scott', 'silverman' or a number, not {other:?}"
        ))),
        Err(_) => Ok(match value.extract::<Vec<f64>>() {
            Ok(each) => each.into_iter().map(Bandwidth::Factor).collect(),
            Err(_) => vec![Bandwidth::Factor(value.extract()?)],
        }),
    }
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
        "edge_width" => {
            a.edge_width = Some(size(value)?);
            a.edge_widths.clear();
        }
        "one_edge_width" => {
            let (i, width): (usize, Bound<'_, PyAny>) = value.extract()?;
            set_one(&mut a.edge_widths, n, None, i, Some(size(&width)?))?;
        }
        "names" => drop_ref(a.names(value.extract::<Vec<String>>()?).map_err(wrong)?),
        "ticks" => a.ticks = value.extract()?,
        "at" => drop_ref(a.at(value.extract::<Floats>()?.0).map_err(wrong)?),
        "widths" => drop_ref(a.widths(value.extract::<Floats>()?.0).map_err(wrong)?),
        "whiskers" => drop_ref(a.whiskers(whiskers(value)?).map_err(wrong)?),
        "whole_if_flat" => drop_ref(a.whole_if_flat().map_err(wrong)?),
        "drawn_again" => drop_ref(a.draw_again(value.extract()?).map_err(wrong)?),
        "medians" => drop_ref(a.medians(value.extract()?).map_err(wrong)?),
        "notches" => drop_ref(a.notches(value.extract()?).map_err(wrong)?),
        "one_line" => {
            let (part, i, key, value): (String, usize, String, Bound<'_, PyAny>) =
                value.extract()?;
            let part = match part.as_str() {
                "whiskers" => BoxPart::Whisker,
                "caps" => BoxPart::Cap,
                "medians" => BoxPart::Median,
                "means" => BoxPart::Mean,
                _ => BoxPart::Outliers,
            };
            return line_look(a.part(part, i).map_err(wrong)?, &key, &value);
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
        "edge_dash" => a.edge_dash = dash(value)?,
        "one_hollow" => a.hollow.push(value.extract()?),
        "one_marker" => {
            let (i, kind): (usize, Bound<'_, PyAny>) = value.extract()?;
            a.own_markers.push((i, marker(&kind)?));
        }
        "outlier_fill" => drop(set_markers(&mut a.markers, "marker_fill", value)?),
        "outlier_edge" => drop(set_markers(&mut a.markers, "marker_edge", value)?),
        "outlier_edge_width" => drop(set_markers(&mut a.markers, "marker_edge_width", value)?),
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
        "edge_width" => {
            a.edge_width = Some(size(value)?);
            a.edge_widths.clear();
        }
        "one_edge_width" => {
            let (i, width): (usize, Bound<'_, PyAny>) = value.extract()?;
            set_one(&mut a.edge_widths, n, None, i, Some(size(&width)?))?;
        }
        "names" => drop_ref(a.names(value.extract::<Vec<String>>()?).map_err(wrong)?),
        "ticks" => a.ticks = value.extract()?,
        "at" => drop_ref(a.at(value.extract::<Floats>()?.0).map_err(wrong)?),
        "widths" => drop_ref(a.widths(value.extract::<Floats>()?.0).map_err(wrong)?),
        "line_color" => a.line_color = Some(value.extract::<Painted>()?.0),
        "bandwidth" => drop_ref(a.bandwidths(bandwidths(value)?).map_err(wrong)?),
        "one_line" => {
            let (part, key, value): (String, String, Bound<'_, PyAny>) = value.extract()?;
            let part = match part.as_str() {
                "cmedians" => ViolinPart::Median,
                "cmeans" => ViolinPart::Mean,
                "cquantiles" => ViolinPart::Quantiles,
                _ => ViolinPart::Ends,
            };
            return line_look(a.part(part), &key, &value);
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

/// One of several statistics.
fn number(stats: &Bound<'_, PyDict>, key: &str) -> PyResult<f64> {
    let value = stats.get_item(key)?;
    value
        .ok_or_else(|| PyKeyError::new_err(key.to_owned()))?
        .extract()
}

/// What was found in one group, by matplotlib's names.
fn told<'py>(py: Python<'py>, s: &BoxStats) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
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
    Ok(d)
}

/// What a box plot would draw for each group, without a chart. `None` is a group without a value.
#[pyfunction]
fn box_stats<'py>(
    py: Python<'py>,
    groups: Vec<Floats>,
    whis: &Bound<'py, PyAny>,
    drawn_again: Option<usize>,
    whole_if_flat: bool,
) -> PyResult<Vec<Option<Bound<'py, PyDict>>>> {
    let rule = BoxRule {
        whiskers: whiskers(whis)?,
        whole_if_flat,
        drawn_again: drawn_again.unwrap_or(0),
    };
    let found = groups.iter().map(|group| {
        let found = rule.stats(&group.0).map_err(wrong)?;
        found.map(|s| told(py, &s)).transpose()
    });
    found.collect()
}

/// What a violin would draw for one group, with its density as it is. `None` if the group has no value.
#[pyfunction]
fn violin_stats<'py>(
    py: Python<'py>,
    group: Floats,
    bandwidth: &Bound<'py, PyAny>,
    points: usize,
    quantiles: Floats,
) -> PyResult<Option<Bound<'py, PyDict>>> {
    let bandwidth = bandwidths(bandwidth)?[0];
    let found = vizers::violin_stats(&group.0, bandwidth, points, &quantiles.0).map_err(wrong)?;
    let Some(s) = found else { return Ok(None) };
    let d = PyDict::new(py);
    for (key, value) in [
        ("mean", s.mean),
        ("median", s.median),
        ("min", s.min),
        ("max", s.max),
    ] {
        d.set_item(key, value)?;
    }
    d.set_item("vals", s.density())?;
    d.set_item("coords", s.at)?;
    d.set_item("quantiles", s.quantiles)?;
    Ok(Some(d))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(box_stats, m)?)?;
    m.add_function(wrap_pyfunction!(violin_stats, m)?)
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

    /// Boxes of statistics by matplotlib's names for them.
    fn bxp(&mut self, ax: usize, stats: Vec<Bound<'_, PyDict>>) -> PyResult<usize> {
        let stats = stats.iter().map(|d| {
            let median = number(d, "med")?;
            let or = |key: &str, other: f64| number(d, key).or(Ok::<_, PyErr>(other));
            let fliers = d.get_item("fliers")?.map(|f| f.extract::<Floats>());
            Ok(BoxStats {
                mean: or("mean", f64::NAN)?,
                median,
                q1: number(d, "q1")?,
                q3: number(d, "q3")?,
                whisker_low: number(d, "whislo")?,
                whisker_high: number(d, "whishi")?,
                notch_low: or("cilo", median)?,
                notch_high: or("cihi", median)?,
                outliers: fliers.transpose()?.map_or_else(Vec::new, |f| f.0),
            })
        });
        let stats = stats.collect::<PyResult<_>>()?;
        let ax = self.axes(ax)?;
        ax.bxp(stats);
        Ok(added(ax))
    }

    /// Violins of statistics by matplotlib's names for them.
    fn violin(&mut self, ax: usize, stats: Vec<Bound<'_, PyDict>>) -> PyResult<usize> {
        let stats = stats.iter().map(|d| {
            let row = |key: &str| match d.get_item(key)? {
                Some(v) if !v.is_none() => Ok(v.extract::<Floats>()?.0),
                _ => Ok::<_, PyErr>(Vec::new()),
            };
            Ok(ViolinStats {
                at: row("coords")?,
                width: row("vals")?,
                peak: 1.0,
                mean: number(d, "mean")?,
                median: number(d, "median")?,
                q1: number(d, "q1").unwrap_or(f64::NAN),
                q3: number(d, "q3").unwrap_or(f64::NAN),
                min: number(d, "min")?,
                max: number(d, "max")?,
                quantiles: row("quantiles")?,
            })
        });
        let stats = stats.collect::<PyResult<_>>()?;
        let ax = self.axes(ax)?;
        ax.violin(stats).map_err(wrong)?;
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
                "shadow" => {
                    type Given<'a> = ([f64; 4], Option<Bound<'a, PyAny>>, f64);
                    let ([x, y, dark, alpha], edge, width): Given = value.extract()?;
                    let edge = edge.map(|e| fixed(&e)).transpose()?;
                    pie.shadow = Some(Shadow {
                        by: [x, y],
                        dark,
                        alpha,
                        edge: edge.map(|e| (e, width)),
                    });
                }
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

    /// Where each box stands, and half of the width of the box, of its median and of the ends of its whiskers.
    fn box_spans(&mut self, ax: usize, artist: usize) -> PyResult<Vec<[f64; 4]>> {
        let style = self.0.style.clone();
        let boxes = self.axes(ax)?.artist::<Boxes>(artist);
        let boxes = boxes.ok_or_else(|| PyIndexError::new_err("this is no box plot"))?;
        let of = |i: usize| {
            let [half, waist, cap] = boxes.spans(i, &style);
            [boxes.at[i], half, waist, cap]
        };
        Ok((0..boxes.at.len()).map(of).collect())
    }

    /// What a box plot found in each group, by matplotlib's names.
    fn box_stats<'py>(
        &mut self,
        py: Python<'py>,
        ax: usize,
        artist: usize,
    ) -> PyResult<Vec<Option<Bound<'py, PyDict>>>> {
        let boxes = self.axes(ax)?.artist::<Boxes>(artist);
        let boxes = boxes.ok_or_else(|| PyIndexError::new_err("this is no box plot"))?;
        let found = boxes.stats().iter();
        found
            .map(|s| s.as_ref().map(|s| told(py, s)).transpose())
            .collect()
    }
}
