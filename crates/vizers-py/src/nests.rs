//! Boxes with other artists in them, and samples in a legend that are made of several.

use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};
use vizers::{Align, Along, Artist, Item, Nest, NestSeat, Pack, Panel, Sample};

use crate::convert::wrong;
use crate::text::{Place, arrow, missing, panel};
use crate::transform::Transform;
use crate::{Figure, added};

/// What a row has at a place.
macro_rules! of {
    ($row:expr, $i:expr) => {
        $row.get_item($i)?.extract()?
    };
}

fn frame(given: &Bound<'_, PyAny>) -> PyResult<Option<Panel>> {
    if given.is_none() {
        return Ok(None);
    }
    Ok(Some(panel(given.cast::<PyDict>()?)?))
}

/// What is in a box: its kind and what goes with that.
fn item(given: &Bound<'_, PyAny>) -> PyResult<Item> {
    let given = given.cast::<PyTuple>()?;
    Ok(match given.get_item(0)?.extract::<String>()?.as_str() {
        "sheet" => Item::Sheet {
            size: of!(given, 1),
            before: of!(given, 2),
            cut: of!(given, 3),
            artists: of!(given, 4),
        },
        "through" => Item::Through {
            way: given
                .get_item(1)?
                .extract::<PyRef<'_, Transform>>()?
                .0
                .shared(),
            artists: of!(given, 2),
        },
        "words" => Item::Words(of!(given, 1)),
        "pack" => {
            let items = given.get_item(1)?;
            let items: PyResult<Vec<Item>> = items.try_iter()?.map(|i| item(&i?)).collect();
            Item::Pack(Pack {
                items: items?,
                down: of!(given, 2),
                pad: of!(given, 3),
                apart: of!(given, 4),
                align: match given.get_item(5)?.extract::<String>()?.as_str() {
                    "baseline" => None,
                    "left" | "bottom" => Some(Align::Left),
                    "center" => Some(Align::Center),
                    "right" | "top" => Some(Align::Right),
                    _ => {
                        return Err(PyValueError::new_err(
                            "align is 'left', 'right', 'top', 'bottom', 'center' or 'baseline'",
                        ));
                    }
                },
                spread: match given.get_item(6)?.extract::<String>()?.as_str() {
                    "fixed" => Along::Packed,
                    "expand" => Along::Spread,
                    "equal" => Along::Equal,
                    _ => {
                        return Err(PyValueError::new_err(
                            "mode is 'fixed', 'expand' or 'equal'",
                        ));
                    }
                },
                size: of!(given, 7),
            })
        }
        "padded" => Item::Padded {
            item: Box::new(item(&given.get_item(1)?)?),
            pad: of!(given, 2),
            frame: frame(&given.get_item(3)?)?,
        },
        kind => return Err(PyTypeError::new_err(format!("no box has {kind:?} in it"))),
    })
}

pub fn nest(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<Nest>() else {
        return Ok(false);
    };
    match key {
        "frame" => a.frame = frame(value)?,
        "pad" => a.pad = value.extract()?,
        "only_inside" => a.only_inside = value.extract()?,
        "size" => a.size = value.extract()?,
        "arrow" => match &mut a.seat {
            NestSeat::At { arrow: own, .. } => {
                *own = Some(Box::new(arrow(value.cast::<PyDict>()?)?));
            }
            NestSeat::Corner { .. } => return Ok(false),
        },
        _ => return Ok(false),
    }
    Ok(true)
}

/// What stands for an artist in a legend: an artist of a figure, several in one place, or some that are drawn for it.
pub fn sample(
    given: &Bound<'_, PyAny>,
    figure: &Bound<'_, Figure>,
    ax: Option<usize>,
) -> PyResult<Sample> {
    let given = given.cast::<PyTuple>()?;
    Ok(match given.get_item(0)?.extract::<String>()?.as_str() {
        "artist" => {
            let of_figure = given.get_item(1)?;
            let of_figure = of_figure.cast::<Figure>()?;
            let (chart, artist): (usize, usize) = (of!(given, 2), of!(given, 3));
            match ax {
                Some(ax) if of_figure.is(figure) && chart == ax => Sample::Artist(artist),
                None if of_figure.is(figure) && chart != crate::PAGE => Sample::Of(chart, artist),
                _ => {
                    let other = of_figure.borrow();
                    let axes = match chart {
                        crate::PAGE => Some(&other.0.sheet),
                        _ => other.0.axes.get(chart),
                    };
                    let found = axes.and_then(|a| a.artists.get(artist));
                    Sample::Own(found.ok_or_else(missing)?.clone())
                }
            }
        }
        "several" => {
            let samples = given.get_item(1)?;
            let samples: PyResult<Vec<Sample>> = samples
                .try_iter()?
                .map(|one| sample(&one?, figure, ax))
                .collect();
            Sample::Several {
                samples: samples?,
                pieces: of!(given, 2),
                apart: of!(given, 3),
            }
        }
        "sheet" => Sample::Sheet(of!(given, 1), of!(given, 2)),
        kind => return Err(PyTypeError::new_err(format!("no sample is {kind:?}"))),
    })
}

#[pymethods]
impl Figure {
    /// A box in a corner: of the chart, or of the box that a transform goes to from the square between 0 and 1.
    #[pyo3(signature = (ax, content, corner, border, within=None))]
    fn nest_in_corner(
        &mut self,
        ax: usize,
        content: &Bound<'_, PyAny>,
        corner: &str,
        border: f64,
        within: Option<PyRef<'_, Transform>>,
    ) -> PyResult<usize> {
        let corner = vizers::Legend::named(corner).map_err(wrong)?.inside;
        let corner = corner.ok_or_else(|| {
            PyValueError::new_err("such a box stands in a corner, and not at the best place")
        })?;
        let seat = NestSeat::Corner {
            corner,
            within: within.map(|way| way.0.shared()),
            border,
        };
        let content = item(content)?;
        let ax = self.axes(ax)?;
        ax.nest(content, seat);
        Ok(added(ax))
    }

    /// A box at a place. `part` of it is there, and it may have an arrow to what it is about.
    #[pyo3(signature = (ax, content, at, part, about))]
    fn nest_at(
        &mut self,
        ax: usize,
        content: &Bound<'_, PyAny>,
        at: Place<'_>,
        part: [f64; 2],
        about: Place<'_>,
    ) -> PyResult<usize> {
        let (at, about) = (self.spot(ax, at)?, self.spot(ax, about)?);
        let seat = NestSeat::At {
            at: Box::new(at),
            part,
            about: Some(Box::new(about)),
            arrow: None,
        };
        let content = item(content)?;
        let ax = self.axes(ax)?;
        ax.nest(content, seat);
        Ok(added(ax))
    }

    /// Changes what is in a box.
    fn nest_again(&mut self, ax: usize, i: usize, content: &Bound<'_, PyAny>) -> PyResult<()> {
        let content = item(content)?;
        let ax = self.axes(ax)?;
        ax.host(&content);
        let found = ax.artists.get_mut(i).and_then(|a| a.get_mut::<Nest>());
        found.ok_or_else(missing)?.content = content;
        Ok(())
    }

    /// Leaves it to something else to draw these artists, or has the chart draw them again.
    fn host(&mut self, ax: usize, artists: Vec<usize>, hosted: bool) -> PyResult<()> {
        let ax = self.axes(ax)?;
        for i in artists {
            let artist = ax.artists.get_mut(i).ok_or_else(missing)?;
            artist.common_mut().hosted = hosted;
        }
        Ok(())
    }

    /// Keeps the legend of a chart beside the next one. Gives its number.
    fn keep_legend(&mut self, ax: usize) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        let legend = ax.legend.take().ok_or_else(missing)?;
        ax.more_legends.push(legend);
        Ok(ax.more_legends.len() - 1)
    }
}
