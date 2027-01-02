//! What an axis is: its scale, its marks and what is written at them, its dates and its place. Scales, locators and formatters
//! come from Python as tuples, the name first, or as functions.

use std::sync::Mutex;

use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;
use vizers::{
    Axis, AxisSide, Beyond, Calendar, Date, EdgeAt, Finder, Font, FontSize, GridLook, Often, Paint,
    Polar, Rhythm, Round, Rule, Scale, Spine, TickMarks, TickWay, Ticks, Unit, View, Warp, Words,
    Writer, Writing, Zone,
};

use crate::Figure;
use crate::convert::{Floats, Painted, dash, fixed, size, wrong};

/// What went wrong in a function of the person while the chart was drawn. The core can't know of Python's errors.
static TROUBLE: Mutex<Option<PyErr>> = Mutex::new(None);

pub fn note(e: PyErr) {
    if let Ok(mut trouble) = TROUBLE.lock() {
        trouble.get_or_insert(e);
    }
}

/// Does something of the core that may call functions from Python, on threads of its own.
pub fn guarded<T: Send>(py: Python<'_>, work: impl FnOnce() -> T + Send) -> PyResult<T> {
    if let Ok(mut trouble) = TROUBLE.lock() {
        *trouble = None;
    }
    let found = py.detach(work);
    match TROUBLE.lock().ok().and_then(|mut t| t.take()) {
        Some(e) => Err(e),
        None => Ok(found),
    }
}

/// A function of one number.
fn function(f: &Bound<'_, PyAny>) -> PyResult<impl Fn(f64) -> f64 + Send + Sync + 'static> {
    let f = callable(f)?;
    Ok(move |v: f64| {
        Python::attach(|py| {
            let found = f.call1(py, (v,)).and_then(|v| v.extract::<f64>(py));
            found.unwrap_or_else(|e| {
                note(e);
                f64::NAN
            })
        })
    })
}

fn callable(f: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    if f.is_callable() {
        Ok(f.clone().unbind())
    } else {
        Err(PyTypeError::new_err("this has to be a function"))
    }
}

/// The name of something that comes as a tuple, and the tuple.
fn named<'py>(value: &Bound<'py, PyAny>) -> PyResult<(String, Bound<'py, PyAny>)> {
    Ok((value.get_item(0)?.extract()?, value.clone()))
}

fn part<'py, T>(value: &Bound<'py, PyAny>, i: usize) -> PyResult<T>
where
    T: for<'a> FromPyObject<'a, 'py, Error = PyErr>,
{
    value.get_item(i)?.extract()
}

fn number(value: &Bound<'_, PyAny>, i: usize) -> PyResult<f64> {
    value.get_item(i)?.extract()
}

pub fn warp(value: &Bound<'_, PyAny>, i: usize) -> PyResult<Warp> {
    let (forward, back) = (
        function(&value.get_item(i)?)?,
        function(&value.get_item(i + 1)?)?,
    );
    Ok(Warp::new(forward, back))
}

fn scale(value: &Bound<'_, PyAny>) -> PyResult<Scale> {
    let (name, all) = named(value)?;
    let beyond = |i: usize| -> PyResult<Beyond> {
        match all.get_item(i)?.extract::<String>()?.as_str() {
            "clip" => Ok(Beyond::Far),
            "mask" => Ok(Beyond::Gap),
            _ => Err(PyValueError::new_err("nonpositive is 'clip' or 'mask'")),
        }
    };
    let scale = match name.as_str() {
        "linear" => Scale::Linear,
        "log" => Scale::Log {
            base: number(&all, 1)?,
            beyond: beyond(2)?,
        },
        "symlog" => Scale::SymLog {
            base: number(&all, 1)?,
            linear: number(&all, 2)?,
            stretch: number(&all, 3)?,
        },
        "asinh" => Scale::Asinh {
            linear: number(&all, 1)?,
        },
        "logit" => Scale::Logit { beyond: beyond(1)? },
        "function" => Scale::Custom(warp(&all, 1)?),
        _ => {
            return Err(PyValueError::new_err(format!("there is no scale {name:?}")));
        }
    };
    scale.check().map_err(wrong)?;
    Ok(scale)
}

fn unit(name: &str) -> PyResult<Unit> {
    Ok(match name {
        "year" => Unit::Year,
        "month" => Unit::Month,
        "day" => Unit::Day,
        "hour" => Unit::Hour,
        "minute" => Unit::Minute,
        "second" => Unit::Second,
        "micro" => Unit::Micro,
        _ => return Err(PyValueError::new_err(format!("there is no unit {name:?}"))),
    })
}

fn often(name: &str) -> PyResult<Often> {
    Ok(match name {
        "year" => Often::Yearly,
        "month" => Often::Monthly,
        "week" => Often::Weekly,
        "day" => Often::Daily,
        "hour" => Often::Hourly,
        "minute" => Often::Minutely,
        "second" => Often::Secondly,
        _ => return Err(PyValueError::new_err(format!("nothing is every {name:?}"))),
    })
}

/// A rule comes as its step and a dict of what it chooses.
fn rule(value: &Bound<'_, PyAny>) -> PyResult<Rule> {
    let mut rule = Rule {
        often: often(&part::<String>(value, 1)?)?,
        ..Rule::default()
    };
    for (key, v) in value.get_item(2)?.cast::<PyDict>()? {
        match key.extract::<String>()?.as_str() {
            "every" => rule.every = v.extract()?,
            "months" => rule.months = v.extract()?,
            "month_days" => rule.month_days = v.extract()?,
            "year_days" => rule.year_days = v.extract()?,
            "weeks" => rule.weeks = v.extract()?,
            "weekdays" => rule.weekdays = v.extract()?,
            "easter" => rule.easter = v.extract()?,
            "hours" => rule.hours = v.extract()?,
            "minutes" => rule.minutes = v.extract()?,
            "seconds" => rule.seconds = v.extract()?,
            "places" => rule.places = v.extract()?,
            "week_start" => rule.week_start = v.extract()?,
            "from" => rule.from = v.extract()?,
            "until" => rule.until = v.extract()?,
            "count" => rule.count = v.extract()?,
            key => {
                return Err(PyValueError::new_err(format!(
                    "rules of dates have no {key:?}"
                )));
            }
        }
    }
    Ok(rule)
}

pub fn ticks(value: &Bound<'_, PyAny>) -> PyResult<Ticks> {
    if value.is_callable() {
        let f = callable(value)?;
        return Ok(Ticks::Custom(Finder::new(move |lo, hi| {
            Python::attach(|py| {
                let found = f.call1(py, (lo, hi)).and_then(|v| v.extract::<Floats>(py));
                found.map(|v| v.0).unwrap_or_else(|e| {
                    note(e);
                    Vec::new()
                })
            })
        })));
    }
    let (name, all) = named(value)?;
    Ok(match name.as_str() {
        "auto" => Ticks::Auto,
        "none" => Ticks::None,
        "at" => Ticks::At(part::<Floats>(&all, 1)?.0),
        "every" => Ticks::Every {
            step: number(&all, 1)?,
            from: number(&all, 2)?,
        },
        "even" => Ticks::Even(part(&all, 1)?),
        "parts" => Ticks::Parts(part(&all, 1)?),
        "round" => {
            let of: Option<Floats> = part(&all, 2)?;
            let usual = Round::default();
            Ticks::Round(Round {
                steps: part(&all, 1)?,
                of: of.map_or(usual.of, |of| of.0),
                whole: part(&all, 3)?,
                prune: part(&all, 4)?,
                least: part(&all, 5)?,
            })
        }
        "powers" => Ticks::Powers {
            base: number(&all, 1)?,
            parts: part::<Floats>(&all, 2)?.0,
            most: part(&all, 3)?,
        },
        "mirrored" => Ticks::Mirrored {
            base: number(&all, 1)?,
            parts: part::<Floats>(&all, 2)?.0,
            linear: number(&all, 3)?,
            most: part(&all, 4)?,
        },
        "rule" => Ticks::Rule(Box::new(rule(&all)?)),
        "dates" => Ticks::Dates(Rhythm {
            only: part(&all, 3)?,
            weekdays: part(&all, 4)?,
            start: part(&all, 5)?,
            ..Rhythm::new(unit(&part::<String>(&all, 1)?)?, part(&all, 2)?)
        }),
        _ => {
            return Err(PyValueError::new_err(format!(
                "there are no ticks {name:?}"
            )));
        }
    })
}

fn writing(value: &Bound<'_, PyAny>) -> PyResult<Writing> {
    if value.is_callable() {
        let f = callable(value)?;
        return Ok(Writing::Custom(Writer::new(move |v, i| {
            Python::attach(|py| {
                let found = f.call1(py, (v, i)).and_then(|w| w.extract::<String>(py));
                found.unwrap_or_else(|e| {
                    note(e);
                    String::new()
                })
            })
        })));
    }
    let (name, all) = named(value)?;
    Ok(match name.as_str() {
        "auto" => Writing::Auto,
        "plain" => Writing::Plain,
        "none" => Writing::None,
        "scientific" => Writing::Scientific(part(&all, 1)?, part(&all, 2)?),
        "powers" => Writing::Powers(number(&all, 1)?),
        "percent" => Writing::Percent {
            whole: number(&all, 1)?,
            decimals: part(&all, 2)?,
            sign: part(&all, 3)?,
        },
        "engineering" => Writing::Engineering {
            unit: part(&all, 1)?,
            decimals: part(&all, 2)?,
            gap: part(&all, 3)?,
        },
        "date" => Writing::Date(part(&all, 1)?),
        _ => {
            return Err(PyValueError::new_err(format!(
                "there is no writing {name:?}"
            )));
        }
    })
}

/// The moments in days from which on clocks are so many hours ahead of UTC.
type Shifts = Vec<(f64, f64)>;

fn zone(shifts: Shifts) -> Zone {
    match shifts.as_slice() {
        [] => Zone::utc(),
        [(_, hours)] => Zone::hours(*hours),
        _ => {
            let moment = |(days, hours)| (Date::from_days(days), hours);
            Zone::changing(shifts.into_iter().map(moment).collect())
        }
    }
}

pub fn calendar(shifts: Shifts, language: &str) -> PyResult<Calendar> {
    Ok(Calendar {
        zone: zone(shifts),
        words: Words::named(language).map_err(wrong)?,
    })
}

fn side(value: &Bound<'_, PyAny>) -> PyResult<AxisSide> {
    Ok(match value.extract::<(bool, bool)>()? {
        (true, false) => AxisSide::Near,
        (false, true) => AxisSide::Far,
        (true, true) => AxisSide::Both,
        (false, false) => AxisSide::None,
    })
}

fn marks(marks: &mut TickMarks, key: &str, value: &Bound<'_, PyAny>) -> PyResult<bool> {
    match key {
        "length" => marks.length = value.extract()?,
        "width" => marks.width = value.extract()?,
        "color" => marks.color = Some(value.extract::<Painted>()?.0),
        "side" => marks.side = Some(side(value)?),
        "way" => {
            marks.way = match value.extract::<String>()?.as_str() {
                "out" => TickWay::Out,
                "in" => TickWay::In,
                "inout" => TickWay::Both,
                _ => {
                    return Err(PyValueError::new_err("direction is 'in', 'out' or 'inout'"));
                }
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

fn grid(look: &mut GridLook, key: &str, value: &Bound<'_, PyAny>) -> PyResult<bool> {
    match key {
        "color" => look.color = Some(value.extract::<Painted>()?.0),
        "alpha" => look.alpha = value.extract()?,
        "width" => look.width = Some(size(value)?),
        "dash" => look.dash = Some(dash(value)?),
        _ => return Ok(false),
    }
    Ok(true)
}

pub fn font(font: &mut Font, key: &str, value: &Bound<'_, PyAny>) -> PyResult<bool> {
    match key {
        "color" => font.color = Some(value.extract::<Painted>()?.0),
        "size" => {
            font.size = Some(match value.extract::<String>() {
                Ok(name) => FontSize::parse(&name).map_err(wrong)?,
                Err(_) => FontSize::Points(size(value)?),
            });
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// Sets one thing of an axis. Gives `false` if it has no such thing.
pub fn set(axis: &mut Axis, key: &str, value: &Bound<'_, PyAny>) -> PyResult<bool> {
    if let Some((of, key)) = key.split_once('.') {
        return match of {
            "marks" => marks(&mut axis.marks, key, value),
            "minor_marks" => marks(&mut axis.minor_marks, key, value),
            "grid_look" => grid(&mut axis.grid_look[0], key, value),
            "minor_grid_look" => grid(&mut axis.grid_look[1], key, value),
            "numbers" => font(&mut axis.tick_font, key, value),
            "label" => font(&mut axis.label_font, key, value),
            _ => Ok(false),
        };
    }
    match key {
        "margin" => axis.margin = value.extract()?,
        "follow" => {
            axis.follow();
        }
        "find" => axis.ticks = ticks(value)?,
        "find_minor" => axis.minor = ticks(value)?,
        "write" => axis.writing = writing(value)?,
        "write_minor" => axis.minor_writing = Some(writing(value)?),
        "side" => axis.side = side(value)?,
        "label_side" => axis.label_side = Some(side(value)?),
        "gap" => axis.gap = value.extract()?,
        "label_gap" => axis.label_gap = value.extract()?,
        "minor_grid" => axis.minor_grid = value.extract()?,
        "dates" => {
            let (shifts, language): (Shifts, String) = value.extract()?;
            axis.dates = Some(calendar(shifts, &language)?);
        }
        "zone" => axis.dates.get_or_insert_default().zone = zone(value.extract()?),
        _ => return Ok(false),
    }
    Ok(true)
}

fn edge(edge: &mut Spine, key: &str, value: &Bound<'_, PyAny>) -> PyResult<()> {
    match key {
        "shown" => edge.shown = value.extract()?,
        "color" => {
            edge.color = Some(match value.extract::<Painted>()?.0 {
                Paint::Fixed(color) => color,
                Paint::Cycle(_) => fixed(value)?,
            });
        }
        "width" => edge.width = Some(size(value)?),
        "bounds" => edge.bounds = value.extract()?,
        "at" => {
            let (name, at): (String, f64) = value.extract()?;
            edge.at = match name.as_str() {
                "outward" => EdgeAt::Out(at),
                "axes" => EdgeAt::Part(at),
                "data" => EdgeAt::Value(at),
                _ => {
                    return Err(PyValueError::new_err(
                        "a spine is 'outward' by points, at a part of the 'axes', or at a value of the 'data'",
                    ));
                }
            };
        }
        _ => return Err(PyValueError::new_err(format!("a spine has no {key:?}"))),
    }
    Ok(())
}

#[pymethods]
impl Figure {
    /// Sets one thing of a line around a chart: 0 is the left one, 1 the right, 2 the lower and 3 the upper.
    fn set_edge(
        &mut self,
        ax: usize,
        side: usize,
        key: &str,
        value: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        edge(&mut self.axes(ax)?.frame[side.min(3)], key, value)
    }

    /// The scale of an axis, for all charts that have it together.
    fn set_scale(&mut self, ax: usize, axis: usize, value: &Bound<'_, PyAny>) -> PyResult<()> {
        self.axes(ax)?;
        self.0.set_scale(ax, axis, scale(value)?);
        Ok(())
    }

    /// Whether a line around the chart is asked for, by the chart or by the style: left, right, below and above.
    fn edge_shown(&mut self, ax: usize, side: usize) -> PyResult<bool> {
        let own = self.axes(ax)?.frame[side.min(3)].shown;
        let style = &self.0.style;
        let [left, right, above, below] = style.frame.sides;
        Ok(own.unwrap_or([left, right, below || style.axis_line, above][side.min(3)]))
    }

    /// Another chart over chart `of`, with an axis of its own: 0 for `x`, 1 for `y`.
    fn twin(&mut self, of: usize, own: usize) -> PyResult<usize> {
        match own {
            0 => self.0.twin_y(of),
            _ => self.0.twin_x(of),
        }
        .map_err(wrong)
    }

    /// A second axis of chart `of` in other units, with the functions there and back.
    fn second(&mut self, of: usize, axis: usize, warps: &Bound<'_, PyAny>) -> PyResult<usize> {
        let warp = warp(warps, 0)?;
        match axis {
            0 => self.0.second_x(of, warp),
            _ => self.0.second_y(of, warp),
        }
        .map_err(wrong)
    }

    /// Makes a chart polar, or sets one thing of a polar one.
    #[pyo3(signature = (ax, key=None, value=None))]
    fn polar(
        &mut self,
        ax: usize,
        key: Option<&str>,
        value: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        let polar: &mut Polar = self.axes(ax)?.polar();
        let (Some(key), Some(value)) = (key, value) else {
            return Ok(());
        };
        match key {
            "zero" => polar.zero = value.extract()?,
            "clockwise" => polar.clockwise = value.extract()?,
            "numbers_at" => polar.numbers_at = value.extract()?,
            "origin" => polar.origin = value.extract()?,
            _ => {
                return Err(PyValueError::new_err(format!(
                    "a polar chart has no {key:?}"
                )));
            }
        }
        Ok(())
    }

    /// Where the angle 0 is, whether angles go with the clock, where the numbers are and where the middle is.
    #[allow(clippy::type_complexity)] // it is only ever unpacked
    fn polar_look(&mut self, ax: usize) -> PyResult<(f64, bool, Option<f64>, Option<f64>)> {
        match self.axes(ax)?.view {
            View::Polar(p) => Ok((p.zero, p.clockwise, p.numbers_at, p.origin)),
            _ => Err(PyValueError::new_err("this chart is not polar")),
        }
    }

    /// The marks along an axis as they are drawn: where, with which words, and whether they are small.
    fn marks(&self, py: Python<'_>, ax: usize, axis: usize) -> PyResult<Vec<(f64, String, bool)>> {
        let figure = &self.0;
        let marks = guarded(py, || figure.marks(ax, axis))?;
        Ok(marks
            .into_iter()
            .map(|m| (m.value, m.words, m.minor))
            .collect())
    }

    /// Where names stand on an axis. Those that are new to it come after the others.
    fn name_places(&mut self, ax: usize, axis: usize, names: Vec<String>) -> PyResult<Vec<f64>> {
        Ok(self.axis(ax, axis)?.place(names.into()))
    }

    /// The name of the scale of an axis, and whether it has dates.
    fn axis_kind(&mut self, ax: usize, axis: usize) -> PyResult<(&'static str, bool)> {
        let axis = self.axis(ax, axis)?;
        Ok((axis.scale.name(), axis.dates.is_some()))
    }

    /// The room beyond the data.
    fn axis_margin(&mut self, ax: usize, axis: usize) -> PyResult<Option<f64>> {
        Ok(self.axis(ax, axis)?.margin)
    }

    /// The ends of an axis as they were set; `None` follows the data.
    fn set_ends(&mut self, ax: usize, axis: usize) -> PyResult<(Option<f64>, Option<f64>)> {
        Ok(self.axis(ax, axis)?.limits)
    }
}

/// The marks that a locator finds between two numbers.
#[pyfunction]
#[pyo3(signature = (find, lo, hi, shifts=Vec::new()))]
pub fn tick_values(
    py: Python<'_>,
    find: &Bound<'_, PyAny>,
    lo: f64,
    hi: f64,
    shifts: Shifts,
) -> PyResult<Vec<f64>> {
    let (ticks, calendar) = (ticks(find)?, calendar(shifts, "en")?);
    guarded(py, || ticks.find(lo, hi, &calendar))
}

/// What a formatter writes at numbers, on an axis with this scale or with dates.
#[pyfunction]
#[pyo3(signature = (write, at, scale=None, dates=None))]
pub fn written(
    py: Python<'_>,
    write: &Bound<'_, PyAny>,
    at: Floats,
    scale: Option<&Bound<'_, PyAny>>,
    dates: Option<(Shifts, String)>,
) -> PyResult<Vec<String>> {
    let scale = scale.map_or(Ok(Scale::Linear), self::scale)?;
    let dates = dates.map(|(shifts, language)| calendar(shifts, &language));
    let (writing, dates) = (writing(write)?, dates.transpose()?);
    guarded(py, || writing.words(&at.0, &scale, dates.as_ref()))
}

/// Where numbers are on a scale, or with `back` which numbers are at these places.
#[pyfunction]
#[pyo3(signature = (scale, at, back=false))]
pub fn scaled(scale: &Bound<'_, PyAny>, at: Floats, back: bool) -> PyResult<Vec<f64>> {
    let scale = self::scale(scale)?;
    let one = |v: &f64| {
        if back {
            scale.back(*v)
        } else {
            scale.forward(*v)
        }
    };
    Ok(at.0.iter().map(one).collect())
}

/// Raises if dates can't be written in this language.
#[pyfunction]
pub fn check_language(name: &str) -> PyResult<()> {
    Words::named(name).map(|_| ()).map_err(wrong)
}
