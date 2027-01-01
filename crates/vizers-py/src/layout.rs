//! Where charts stand: cells of grids, panels, places of their own and places over other charts.

use pyo3::exceptions::{PyIndexError, PyValueError};
use pyo3::prelude::*;
use vizers::{Color, GridSpec, Heading, Inset, Panel, Rect, Shared, Spacing, Spot, tiles};

use crate::Figure;
use crate::convert::{fixed, wrong};

/// Heights of the rows, widths of the columns, and the rows and columns of a cell.
type Cell = (Vec<f64>, Vec<f64>, (usize, usize), (usize, usize));

/// Whether a legend is under the charts, and its series by chart, artist and name.
type Names = (bool, Vec<(usize, usize, String)>);

fn cell((heights, widths, rows, columns): Cell) -> PyResult<vizers::Cell> {
    GridSpec { heights, widths }
        .cell(rows.0..rows.1, columns.0..columns.1)
        .map_err(wrong)
}

fn rect((x, y, w, h): (f64, f64, f64, f64)) -> PyResult<Rect> {
    if [x, y, w, h].iter().all(|v| v.is_finite()) && w > 0.0 && h > 0.0 {
        return Ok(Rect::new(x, y, w, h));
    }
    Err(PyValueError::new_err(
        "a place is four numbers: where it begins, and a width and a height over zero",
    ))
}

/// A colour as four numbers from 0 to 1.
pub fn parts(c: Color) -> (f64, f64, f64, f64) {
    let part = |v: u8| f64::from(v) / 255.0;
    (part(c.r), part(c.g), part(c.b), part(c.a))
}

impl Figure {
    fn panel(&mut self, i: usize) -> PyResult<&mut Panel> {
        self.0
            .panels
            .get_mut(i)
            .ok_or_else(|| PyIndexError::new_err("the figure has no such panel"))
    }

    fn heading(&mut self, panel: Option<usize>) -> PyResult<&mut Heading> {
        Ok(match panel {
            Some(i) => &mut self.panel(i)?.heading,
            None => &mut self.0.heading,
        })
    }

    fn spacing(&mut self, panel: Option<usize>) -> PyResult<&mut Spacing> {
        Ok(match panel {
            Some(i) => &mut self.panel(i)?.spacing,
            None => &mut self.0.spacing,
        })
    }

    fn put(&mut self, spot: Spot, panel: Option<usize>) -> PyResult<usize> {
        if let Some(i) = panel {
            self.panel(i)?;
        }
        self.0.add_axes(spot).panel = panel;
        Ok(self.0.axes.len() - 1)
    }
}

#[pymethods]
impl Figure {
    /// Another chart in a grid.
    #[pyo3(signature = (place, panel=None))]
    fn add_cell(&mut self, place: Cell, panel: Option<usize>) -> PyResult<usize> {
        self.put(cell(place)?.into(), panel)
    }

    /// Another chart at a place of its own, in parts of the figure or the panel from its left top corner.
    #[pyo3(signature = (place, panel=None))]
    fn add_at(&mut self, place: (f64, f64, f64, f64), panel: Option<usize>) -> PyResult<usize> {
        self.put(Spot::At(rect(place)?), panel)
    }

    /// Another chart over chart `of`, in parts of that one.
    fn add_inset(&mut self, of: usize, place: (f64, f64, f64, f64)) -> PyResult<usize> {
        self.0.inset(of, rect(place)?).map_err(wrong)?;
        Ok(self.0.axes.len() - 1)
    }

    /// Frames the part of the chart under it that an inset shows.
    fn mark_inset(&mut self, ax: usize, marked: bool) -> PyResult<()> {
        match &mut self.axes(ax)?.place {
            Spot::Inset(Inset { marked: m, .. }) => *m = marked,
            _ => return Err(PyValueError::new_err("this chart lies over no other")),
        }
        Ok(())
    }

    /// Takes a chart out of its grid, to a place of its own.
    fn move_axes(&mut self, ax: usize, place: (f64, f64, f64, f64)) -> PyResult<()> {
        self.axes(ax)?.place = Spot::At(rect(place)?);
        Ok(())
    }

    /// Puts a chart into a cell of a grid.
    #[pyo3(signature = (ax, place, panel=None))]
    fn move_to_cell(&mut self, ax: usize, place: Cell, panel: Option<usize>) -> PyResult<()> {
        let ax = self.axes(ax)?;
        ax.place = cell(place)?.into();
        ax.panel = panel;
        Ok(())
    }

    /// Gives chart `i` the limits of chart `of`, along `x` (0) or `y` (1).
    fn share(&mut self, i: usize, of: usize, axis: usize) {
        self.0.share(i, of, axis);
    }

    /// Gives all these charts one axis.
    fn share_all(&mut self, charts: Vec<usize>, axis: usize) {
        self.0.share_all(&charts, axis);
    }

    fn label_outer(&mut self, ax: usize) -> PyResult<()> {
        self.axes(ax)?.label_outer();
        Ok(())
    }

    #[pyo3(signature = (place, parent=None))]
    fn add_panel(&mut self, place: Cell, parent: Option<usize>) -> PyResult<usize> {
        self.0
            .add_panel(Panel {
                parent,
                cell: cell(place)?,
                ..Panel::default()
            })
            .map_err(wrong)
    }

    /// Sets one thing of a panel, or of the figure itself.
    #[pyo3(signature = (panel, key, value))]
    fn set_panel(
        &mut self,
        panel: Option<usize>,
        key: &str,
        value: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        match key {
            "title" => self.heading(panel)?.title = value.extract()?,
            "xlabel" => self.heading(panel)?.labels[0] = value.extract()?,
            "ylabel" => self.heading(panel)?.labels[1] = value.extract()?,
            "legend" => {
                let shared: Option<Names> = value.extract()?;
                self.heading(panel)?.legend =
                    shared.map(|(below, entries)| Shared { below, entries });
            }
            "between" => {
                let between: [Option<f64>; 2] = value.extract()?;
                if between
                    .iter()
                    .flatten()
                    .any(|v| !(v.is_finite() && *v >= 0.0))
                {
                    return Err(PyValueError::new_err(
                        "hspace and wspace are numbers that are not negative",
                    ));
                }
                self.spacing(panel)?.between = between;
            }
            "around" => {
                let around: [Option<f64>; 4] = value.extract()?;
                let [left, top, right, bottom] = around.map(|v| v.unwrap_or(0.0));
                if !(left + right < 1.0 && top + bottom < 1.0) {
                    return Err(PyValueError::new_err(
                        "left is less than right, and bottom less than top",
                    ));
                }
                self.spacing(panel)?.around = around;
            }
            "face" => {
                let face = match value.is_none() {
                    true => None,
                    false => Some(fixed(value)?).filter(|c| c.a > 0),
                };
                match panel {
                    Some(i) => self.panel(i)?.face = face,
                    None => self.0.face = face,
                }
            }
            _ => return Err(PyValueError::new_err(format!("a panel has no {key:?}"))),
        }
        Ok(())
    }

    /// What was set of an axes, or `None`.
    fn get_axes<'py>(
        &mut self,
        py: Python<'py>,
        ax: usize,
        key: &str,
    ) -> PyResult<Bound<'py, PyAny>> {
        let ax = self.axes(ax)?;
        Ok(match key {
            "title" => ax.title.clone().into_pyobject(py)?.into_any(),
            "aspect" => ax.aspect.into_pyobject(py)?.into_any(),
            "hide_axes" => ax.hide_axes.into_pyobject(py)?.to_owned().into_any(),
            "hidden" => ax.hidden.into_pyobject(py)?.to_owned().into_any(),
            "face" => ax.face.map(parts).into_pyobject(py)?.into_any(),
            _ => return Err(PyValueError::new_err(format!("an axes has no {key:?}"))),
        })
    }

    /// The label of an axis.
    fn get_label(&mut self, ax: usize, axis: usize) -> PyResult<String> {
        Ok(self.axis(ax, axis)?.label.clone())
    }

    /// The numbers along an axis and what is written at them, as it is drawn.
    fn get_ticks(&self, ax: usize, axis: usize) -> PyResult<(Vec<f64>, Vec<String>)> {
        let all = self.0.ticks();
        let all = all
            .into_iter()
            .nth(ax)
            .ok_or_else(|| PyIndexError::new_err("the figure has no such axes"))?;
        let [x, y, z] = all;
        Ok([x, y, z][axis.min(2)].iter().cloned().unzip())
    }

    /// The colour behind all charts.
    #[getter]
    fn face(&self) -> Option<(f64, f64, f64, f64)> {
        self.0.face.map(parts)
    }

    /// Where the data of each chart is: left, top, width and height in parts of the page.
    fn places(&self) -> Vec<(f64, f64, f64, f64)> {
        let (w, h) = (self.0.size.0 * 72.0, self.0.size.1 * 72.0);
        let all = self.0.places().into_iter();
        all.map(|r| (r.x / w, r.y / h, r.w / w, r.h / h)).collect()
    }
}

/// Numbers in rows, `None` for an empty place: each number with the rows and the columns that it fills.
#[pyfunction]
#[allow(clippy::type_complexity)] // it is only ever unpacked
pub fn mosaic(
    pattern: Vec<Vec<Option<usize>>>,
) -> PyResult<Vec<(usize, (usize, usize), (usize, usize))>> {
    let all = tiles(&pattern).map_err(wrong)?;
    Ok(all
        .into_iter()
        .map(|(name, t)| {
            (
                name,
                (t.rows.start, t.rows.end),
                (t.columns.start, t.columns.end),
            )
        })
        .collect())
}
