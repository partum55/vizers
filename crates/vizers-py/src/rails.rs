//! Axes along lines of their own, grids of curves, and charts whose numbers go through a function of the plane.

use pyo3::exceptions::{PyIndexError, PyValueError};
use pyo3::prelude::*;
use vizers::{
    Course, Curves, Extremes, Found, Globe, GridEnds, Lead, Marking, Projection, Rail, RailMarks,
    RailTip, RailWords, TickWay,
};

use crate::Figure;
use crate::axes::{font, note};
use crate::convert::{Floats, Painted, wrong};
use crate::transform::{Transform, pairs};

fn lead(name: &str) -> PyResult<Lead> {
    Ok(match name {
        "left" => Lead::Left,
        "right" => Lead::Right,
        "bottom" => Lead::Below,
        "top" => Lead::Above,
        _ => {
            return Err(PyValueError::new_err(format!(
                "{name:?} is no direction of an axis: take 'left', 'right', 'bottom' or 'top'"
            )));
        }
    })
}

/// Where a rail runs: `("side", side, marks)`, `("through", axis, value)` or `("curve", fixed, value, from, to)`.
fn course(value: &Bound<'_, PyAny>) -> PyResult<Course> {
    let kind: String = value.get_item(0)?.extract()?;
    let (first, number): (usize, _) = (value.get_item(1)?.extract()?, |i: usize| {
        value.get_item(i)?.extract::<f64>()
    });
    if first > if kind == "side" { 3 } else { 1 } {
        return Err(PyIndexError::new_err("there are two axes, and four sides"));
    }
    Ok(match kind.as_str() {
        "side" => Course::Side {
            side: first,
            marks: value.get_item(2)?.extract()?,
        },
        "through" => Course::Through {
            axis: first,
            value: number(2)?,
        },
        "curve" => Course::Curve {
            fixed: first,
            value: number(2)?,
            ends: (number(3)?, number(4)?),
        },
        _ => return Err(PyValueError::new_err(format!("no axis runs {kind:?}"))),
    })
}

fn marks(marks: &mut RailMarks, key: &str, value: &Bound<'_, PyAny>) -> PyResult<bool> {
    match key {
        "shown" => marks.shown = value.extract()?,
        "length" => marks.length = value.extract()?,
        "width" => marks.width = value.extract()?,
        "color" => marks.color = Some(value.extract::<Painted>()?.0),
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

fn words(words: &mut RailWords, key: &str, value: &Bound<'_, PyAny>) -> PyResult<bool> {
    match key {
        "hidden" => words.hidden = value.extract()?,
        "gap" => words.gap = value.extract()?,
        "lead" => words.lead = lead(&value.extract::<String>()?)?,
        "at_left" => words.at_left = value.extract()?,
        "turn" => words.turn = value.extract()?,
        "across" => words.anchor[0] = value.extract()?,
        "up" => words.anchor[1] = value.extract()?,
        _ => return font(&mut words.font, key, value),
    }
    Ok(true)
}

fn set(rail: &mut Rail, key: &str, value: &Bound<'_, PyAny>) -> PyResult<bool> {
    if let Some((of, key)) = key.split_once('.') {
        return match (of, key) {
            ("marks", _) => marks(&mut rail.marks, key, value),
            ("small_marks", _) => marks(&mut rail.small_marks, key, value),
            ("numbers", _) => words(&mut rail.numbers, key, value),
            ("name", _) => words(&mut rail.name, key, value),
            ("line", "shown") => {
                rail.line.shown = value.extract()?;
                Ok(true)
            }
            ("line", "color") => {
                rail.line.color = Some(value.extract::<Painted>()?.0);
                Ok(true)
            }
            ("line", "width") => {
                rail.line.width = value.extract()?;
                Ok(true)
            }
            ("line", "tip") => {
                let tip: Option<(String, f64, Option<Bound<'_, PyAny>>)> = value.extract()?;
                rail.line.tip = match tip {
                    None => None,
                    Some((name, size, face)) => Some(match name.as_str() {
                        "->" => RailTip::Open(size),
                        "-|>" => RailTip::Full(
                            size,
                            face.map(|face| face.extract::<Painted>())
                                .transpose()?
                                .map(|p| p.0),
                        ),
                        _ => {
                            return Err(PyValueError::new_err(format!(
                                "{name:?} is no style of an axis: take '->' or '-|>'"
                            )));
                        }
                    }),
                };
                Ok(true)
            }
            _ => Ok(false),
        };
    }
    match key {
        "hidden" => rail.hidden = value.extract()?,
        "offset" => rail.offset = value.extract()?,
        "zorder" => rail.zorder = value.extract()?,
        "axis" => rail.axis = value.extract::<usize>()?.min(1),
        "label" => rail.label = value.extract()?,
        "course" => rail.course = course(value)?,
        _ => return Ok(false),
    }
    Ok(true)
}

pub fn globe(name: &str, middle: (f64, f64)) -> PyResult<Globe> {
    Ok(match name {
        "aitoff" => Globe::Aitoff,
        "hammer" => Globe::Hammer,
        "lambert" => Globe::Lambert(middle.0, middle.1),
        "mollweide" => Globe::Mollweide,
        _ => return Err(PyValueError::new_err(format!("no map {name:?}"))),
    })
}

/// What a function of Python gives, or what it says is wrong with it, which comes up when the picture is done.
fn told<T: Default>(found: PyResult<T>) -> T {
    found.unwrap_or_else(|e| {
        note(e);
        T::default()
    })
}

/// How the places along a coordinate are found: `("round", n)`, `("at", places)`, `("angles", n, hours, least, last)` or a function of
/// the two ends; and how they are written: `None`, `"degrees"`, `"hours"` or a function of the factor and the marks.
fn marking(find: &Bound<'_, PyAny>, write: &Bound<'_, PyAny>) -> PyResult<Marking> {
    type FoundThere = (Floats, usize, f64);
    let found: Marking = if find.is_callable() {
        let find = find.clone().unbind();
        let look = move |lo: f64, hi: f64| {
            let (marks, count, factor) = told(Python::attach(|py| {
                let found: FoundThere = find.call1(py, (lo, hi))?.extract(py)?;
                Ok((found.0.0, found.1, found.2))
            }));
            let count = count.min(marks.len());
            Found {
                marks: marks[..count].to_vec(),
                factor: if factor == 0.0 { 1.0 } else { factor },
            }
        };
        Marking::new(look, Found::as_numbers)
    } else {
        let kind: String = find.get_item(0)?.extract()?;
        match kind.as_str() {
            "round" => Marking::round(find.get_item(1)?.extract()?),
            "at" => Marking::at(find.get_item(1)?.extract::<Floats>()?.0),
            "angles" => {
                let (_, n, hours, least, last): (String, usize, bool, f64, bool) =
                    find.extract()?;
                let look = move |lo, hi| Found::angles(lo, hi, n, hours, least, last);
                Marking::new(look, Found::as_numbers)
            }
            _ => return Err(PyValueError::new_err(format!("no places {kind:?}"))),
        }
    };
    if write.is_none() {
        return Ok(found);
    }
    if write.is_callable() {
        let write = write.clone().unbind();
        return Ok(found.written(move |found| {
            told(Python::attach(|py| {
                let words = write.call1(py, (found.factor, found.marks.clone()))?;
                words.extract::<Vec<String>>(py)
            }))
        }));
    }
    let hours = write.extract::<String>()? == "hours";
    Ok(found.written(move |found| found.as_angles(hours)))
}

type Wide = ([usize; 2], [Option<f64>; 2], [(f64, f64); 2]);

/// What a grid of curves shows: four ends, or how to look for them.
#[derive(FromPyObject)]
enum Shown {
    Fixed([(f64, f64); 2]),
    Seen(Wide),
}

impl Figure {
    fn rail(&mut self, ax: usize, i: usize) -> PyResult<&mut Rail> {
        let rails = self.axes(ax)?.rails.as_mut();
        let rail = rails.and_then(|rails| rails.get_mut(i));
        rail.ok_or_else(|| PyIndexError::new_err("the chart has no such axis"))
    }
}

/// The round parts of an angle from one end to another, as whole numbers of one of its units, and how many of these a degree has.
#[pyfunction]
fn angle_marks(lo: f64, hi: f64, n: usize, hours: bool, least: f64, last: bool) -> (Vec<f64>, f64) {
    let found = Found::angles(lo, hi, n, hours, least, last);
    (found.marks, found.factor)
}

/// The same marks as words.
#[pyfunction]
fn angle_words(factor: f64, marks: Floats, hours: bool) -> Vec<String> {
    let marks = marks.0;
    Found { marks, factor }.as_angles(hours)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(angle_marks, m)?)?;
    m.add_function(wrap_pyfunction!(angle_words, m)?)
}

#[pymethods]
impl Figure {
    /// Gives a chart axes along lines of their own in place of the usual ones, first those at its four sides, or takes them away.
    fn set_rails(&mut self, ax: usize, on: bool) -> PyResult<()> {
        self.axes(ax)?.rails = on.then(|| Rail::sides().into());
        Ok(())
    }

    /// Another one, and its number.
    fn add_rail(&mut self, ax: usize, at: &Bound<'_, PyAny>, direction: &str) -> PyResult<usize> {
        let rail = Rail::new(course(at)?, lead(direction)?);
        let rails = self.axes(ax)?.rails.get_or_insert_default();
        rails.push(rail);
        Ok(rails.len() - 1)
    }

    /// Sets one thing of an axis of a chart.
    fn set_rail(
        &mut self,
        ax: usize,
        i: usize,
        key: &str,
        value: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        if set(self.rail(ax, i)?, key, value)? {
            return Ok(());
        }
        Err(PyValueError::new_err(format!("an axis has no {key:?}")))
    }

    /// Puts a grid of curves under a chart. `steps` are two pairs: how places are found along a coordinate, and how they are written.
    fn set_curves(
        &mut self,
        ax: usize,
        through: &Transform,
        shown: Shown,
        steps: [(Bound<'_, PyAny>, Bound<'_, PyAny>); 2],
    ) -> PyResult<()> {
        let [x, y] = &steps;
        let curves = Curves {
            through: through.0.shared(),
            extremes: match shown {
                Shown::Fixed(ends) => Extremes::Fixed(ends),
                Shown::Seen((places, cycles, bounds)) => Extremes::Seen {
                    places,
                    cycles,
                    bounds,
                },
            },
            steps: [marking(&x.0, &x.1)?, marking(&y.0, &y.1)?],
        };
        self.axes(ax)?.set_curves(curves);
        Ok(())
    }

    /// Makes a chart a map of the earth.
    fn globe(&mut self, ax: usize, name: &str, middle: (f64, f64)) -> PyResult<()> {
        let globe = globe(name, middle)?;
        self.axes(ax)?.globe(globe);
        Ok(())
    }

    /// The latitudes that the meridians of a map end at.
    fn set_grid_ends(&mut self, ax: usize, ends: Option<(f64, f64)>) -> PyResult<()> {
        let ends = ends.map(|(from, to)| GridEnds::At(from, to));
        if let Some(projection) = &mut self.axes(ax)?.projection {
            std::sync::Arc::make_mut(projection).grid_ends = ends;
        }
        Ok(())
    }

    /// Lets the numbers of a chart go through a transform to parts of it. `outline` is the line around it, in these parts.
    fn project(
        &mut self,
        ax: usize,
        through: &Transform,
        outline: Option<Floats>,
        numbers_at: [Option<f64>; 2],
        grid_ends: Option<&Transform>,
    ) -> PyResult<()> {
        let outline = outline.map(|o| pairs(&o.0)).transpose()?;
        self.axes(ax)?.project(Projection {
            through: through.0.shared(),
            bounds: [0.0, 1.0, 0.0, 1.0],
            outline,
            grid_ends: grid_ends.map(|t| GridEnds::Of(t.0.shared())),
            numbers_at,
            angles: false,
        });
        Ok(())
    }

    /// A chart over chart `of`, with an axis of its own along `x` and `y` where `own` says so.
    #[pyo3(signature = (of, own, through=None, numbers=false))]
    fn lay_through(
        &mut self,
        of: usize,
        own: [bool; 2],
        through: Option<&Transform>,
        numbers: bool,
    ) -> PyResult<usize> {
        let through = through.map(|t| t.0.shared());
        self.0.lay_through(of, own, through, numbers).map_err(wrong)
    }
}
