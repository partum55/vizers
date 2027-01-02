//! Rows and columns with sizes of their own, and charts that are anchored to others.

use pyo3::exceptions::{PyIndexError, PyValueError};
use pyo3::prelude::*;
use vizers::{
    Anchored, BarsFor, Corner, Divided, Divider, Edge, GridBars, GridLabels, GridShare, Legend,
    PictureGrid, Reach, Scaling, Site, Track, TrackUnit, Zoomed,
};

use crate::Figure;
use crate::convert::{dash, fixed, wrong};
use crate::layout::{Cell, cell, rect};
use crate::transform::Transform;

/// A cell of a grid, or an exact place.
#[derive(FromPyObject)]
pub enum Spot {
    Cell(Cell),
    At((f64, f64, f64, f64)),
}

impl Spot {
    fn site(self) -> PyResult<Site> {
        Ok(match self {
            Self::Cell(place) => cell(place)?.into(),
            Self::At(place) => rect(place)?.into(),
        })
    }
}

fn side(name: &str) -> PyResult<Edge> {
    Ok(match name {
        "left" => Edge::Left,
        "top" => Edge::Above,
        "right" => Edge::Right,
        "bottom" => Edge::Below,
        _ => {
            return Err(PyValueError::new_err(format!(
                "{name:?} is no side: take 'left', 'right', 'bottom' or 'top'"
            )));
        }
    })
}

/// A corner by the name that it has in a legend.
fn corner(name: &str) -> PyResult<Corner> {
    let named = Legend::named(name).map_err(wrong)?.inside;
    named.ok_or_else(|| PyValueError::new_err(format!("{name:?} is no corner")))
}

/// A length as a tuple: its kind, and what belongs to it.
struct Given(Track);

impl<'py> FromPyObject<'_, 'py> for Given {
    type Error = PyErr;

    fn extract(obj: Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        let kind: String = obj.get_item(0)?.extract()?;
        let number = |i: usize| -> PyResult<f64> { obj.get_item(i)?.extract() };
        Ok(Self(match kind.as_str() {
            "inches" => Track::Inches(number(1)?),
            "share" => Track::Share(number(1)?),
            "axis" => {
                let (_, of, axis, unit): (String, usize, usize, Bound<'_, PyAny>) =
                    obj.extract()?;
                let unit = match unit.extract::<f64>() {
                    Ok(times) => TrackUnit::Times(times),
                    Err(_) => TrackUnit::Aspect(unit.get_item(0)?.extract()?),
                };
                Track::Axis { of, axis, unit }
            }
            "part" => {
                let of: Self = obj.get_item(2)?.extract()?;
                of.0.times(number(1)?)
            }
            "sum" => {
                let all: Vec<Self> = obj.get_item(1)?.extract()?;
                Track::Sum(all.into_iter().map(|t| t.0).collect())
            }
            "words" => {
                let (_, of, name): (String, Vec<usize>, String) = obj.extract()?;
                Track::Words {
                    of,
                    side: side(&name)?,
                }
            }
            _ => {
                return Err(PyValueError::new_err(format!(
                    "there is no length {kind:?}"
                )));
            }
        }))
    }
}

/// Inches as a number, or a part as `("part", 0.3)`, or `("zoom", 2)`.
fn reach(value: &Bound<'_, PyAny>) -> PyResult<Reach> {
    if let Ok(inches) = value.extract::<f64>() {
        return Ok(Reach::Inches(inches));
    }
    let (kind, v): (String, f64) = value.extract()?;
    Ok(match kind.as_str() {
        "zoom" => Reach::Zoom(v),
        _ => Reach::Part(v),
    })
}

impl Figure {
    fn divider(&mut self, i: usize) -> PyResult<&mut Divider> {
        self.0
            .dividers
            .get_mut(i)
            .ok_or_else(|| PyIndexError::new_err("the figure has no such divider"))
    }
}

#[pymethods]
impl Figure {
    #[pyo3(signature = (place, panel=None))]
    fn add_divider(&mut self, place: Spot, panel: Option<usize>) -> PyResult<usize> {
        let divider = Divider {
            panel,
            ..Divider::new(place.site()?)
        };
        self.0.add_divider(divider).map_err(wrong)
    }

    /// Divides the room of a chart, or gives the divider that it is in.
    fn divide(&mut self, ax: usize) -> PyResult<usize> {
        self.0.divide(ax).map_err(wrong)
    }

    /// Sets one thing of a divider.
    fn set_divider(&mut self, i: usize, key: &str, value: &Bound<'_, PyAny>) -> PyResult<()> {
        let tracks = || -> PyResult<Vec<Track>> {
            let all: Vec<Given> = value.extract()?;
            Ok(all.into_iter().map(|t| t.0).collect())
        };
        let divider = self.divider(i)?;
        match key {
            "columns" => divider.columns = tracks()?,
            "rows" => divider.rows = tracks()?,
            "first" => divider.first = value.extract()?,
            "anchor" => divider.anchor = value.extract()?,
            "place" => divider.place = value.extract::<Spot>()?.site()?,
            "scaling" => {
                divider.scaling = match value.extract::<String>().as_deref() {
                    Ok("free") => Scaling::Free,
                    Ok("even") => Scaling::Even,
                    Ok("heights") => Scaling::EqualHeights,
                    Ok("widths") => Scaling::EqualWidths,
                    _ => Scaling::Like(value.extract()?),
                }
            }
            _ => return Err(PyValueError::new_err(format!("a divider has no {key:?}"))),
        }
        Ok(())
    }

    fn divider_is_even(&mut self, i: usize) -> PyResult<bool> {
        Ok(self.divider(i)?.scaling == Scaling::Even)
    }

    /// Puts a chart into cells of a divider.
    fn move_to_divider(
        &mut self,
        ax: usize,
        divider: usize,
        columns: (i32, i32),
        rows: (i32, i32),
    ) -> PyResult<()> {
        let panel = self.divider(divider)?.panel;
        let ax = self.axes(ax)?;
        ax.panel = panel;
        ax.place = Site::Divided(Divided {
            divider,
            columns,
            rows,
        });
        Ok(())
    }

    /// A chart over chart `of`, in a corner of a box whose ends are counted in `grounds`. `pad` is in points.
    #[allow(clippy::too_many_arguments)]
    fn add_anchored(
        &mut self,
        of: usize,
        by: Option<&Transform>,
        ends: [(f64, f64); 2],
        width: &Bound<'_, PyAny>,
        height: &Bound<'_, PyAny>,
        loc: &str,
        pad: f64,
    ) -> PyResult<usize> {
        let place = Anchored {
            of,
            within: ends,
            by: by.map_or(vizers::Transform::Axes(Some(of)), |t| t.0.shared()),
            size: [reach(width)?, reach(height)?],
            corner: corner(loc)?,
            pad,
        };
        self.0.anchored(place).map_err(wrong)?;
        Ok(self.0.axes.len() - 1)
    }

    /// Frames the part of chart `of` that chart `ax` shows, and joins corners of the two.
    #[allow(clippy::too_many_arguments)]
    fn set_zoomed(
        &mut self,
        ax: usize,
        of: usize,
        corners: Vec<String>,
        color: Option<Bound<'_, PyAny>>,
        width: f64,
        line: Option<Bound<'_, PyAny>>,
        fill: Option<Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        let corners: PyResult<Vec<Corner>> = corners.iter().map(|c| corner(c)).collect();
        let zoomed = Zoomed {
            of,
            corners: corners?,
            color: color.map(|c| fixed(&c)).transpose()?,
            width,
            dash: line.map(|d| dash(&d)).transpose()?.unwrap_or_default(),
            fill: fill.map(|c| fixed(&c)).transpose()?,
        };
        self.axes(ax)?.zoomed = Some(zoomed);
        Ok(())
    }

    /// A grid of pictures: the number of its divider, of its charts, and of those for colour bars.
    #[pyo3(signature = (place, panel, shape, *, count, down, pad, share, labels, by_data, even, bars=None))]
    #[allow(clippy::too_many_arguments, clippy::type_complexity)] // they are those of `ImageGrid`
    fn picture_grid(
        &mut self,
        place: Spot,
        panel: Option<usize>,
        shape: (usize, usize),
        count: Option<usize>,
        down: bool,
        pad: [f64; 2],
        share: (bool, bool, bool),
        labels: &str,
        by_data: bool,
        even: bool,
        bars: Option<(String, String, Bound<'_, PyAny>, Bound<'_, PyAny>)>,
    ) -> PyResult<(usize, Vec<usize>, Vec<usize>)> {
        let bars = bars.map(|(each, at, size, pad)| -> PyResult<GridBars> {
            Ok(GridBars {
                each: match each.as_str() {
                    "each" => BarsFor::Charts,
                    "edge" => BarsFor::Lines,
                    "single" => BarsFor::Grid,
                    _ => {
                        return Err(PyValueError::new_err(
                            "cbar_mode is 'each', 'edge', 'single' or None",
                        ));
                    }
                },
                side: side(&at)?,
                size: reach(&size)?,
                pad: reach(&pad)?,
            })
        });
        let grid = PictureGrid {
            place: place.site()?,
            panel,
            count,
            down,
            pad,
            share: match share {
                (true, ..) => GridShare::All,
                (_, x, y) => GridShare::Lines { x, y },
            },
            labels: match labels {
                "L" => GridLabels::Edges,
                "1" => GridLabels::One,
                "all" | "keep" => GridLabels::All,
                _ => {
                    return Err(PyValueError::new_err(
                        "label_mode is 'L', '1', 'all' or 'keep'",
                    ));
                }
            },
            by_data,
            even,
            bars: bars.transpose()?,
            ..PictureGrid::new(shape.0, shape.1)
        };
        let made = self.0.picture_grid(&grid).map_err(wrong)?;
        Ok((made.divider, made.charts, made.bars))
    }
}
