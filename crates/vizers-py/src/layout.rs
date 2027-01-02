//! Where charts stand: cells of grids, panels, places of their own and places over other charts.

use pyo3::exceptions::{PyIndexError, PyValueError};
use pyo3::prelude::*;
use vizers::{Color, Gaps, GridSpec, Inset, Rect, Site, Subfigure, tiles};

use crate::Figure;
use crate::axes::guarded;
use crate::convert::{fixed, wrong};

/// Heights of the rows, widths of the columns, and the rows and columns of a cell.
pub type Cell = (Vec<f64>, Vec<f64>, (usize, usize), (usize, usize));

pub fn cell((heights, widths, rows, columns): Cell) -> PyResult<vizers::Cell> {
    GridSpec { heights, widths }
        .cell(rows.0..rows.1, columns.0..columns.1)
        .map_err(wrong)
}

pub fn rect((x, y, w, h): (f64, f64, f64, f64)) -> PyResult<Rect> {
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
    pub fn panel(&mut self, i: usize) -> PyResult<&mut Subfigure> {
        self.0
            .panels
            .get_mut(i)
            .ok_or_else(|| PyIndexError::new_err("the figure has no such panel"))
    }

    fn spacing(&mut self, panel: Option<usize>) -> PyResult<&mut Gaps> {
        Ok(match panel {
            Some(i) => &mut self.panel(i)?.spacing,
            None => &mut self.0.spacing,
        })
    }

    fn put(&mut self, spot: Site, panel: Option<usize>) -> PyResult<usize> {
        if let Some(i) = panel {
            self.panel(i)?;
        }
        self.0.add_axes(spot).panel = panel;
        Ok(self.0.axes.len() - 1)
    }
}

#[pymethods]
impl Figure {
    /// Puts the names of the axes of these charts on one line: of `x` (0) in each row, and of `y` (1) in each column.
    fn align_names(&mut self, axis: usize, charts: Vec<usize>) {
        self.0.aligned.push((axis, charts));
    }

    /// Another chart in a grid.
    #[pyo3(signature = (place, panel=None))]
    fn add_cell(&mut self, place: Cell, panel: Option<usize>) -> PyResult<usize> {
        self.put(cell(place)?.into(), panel)
    }

    /// Another chart at a place of its own, in parts of the figure or the panel from its left top corner.
    #[pyo3(signature = (place, panel=None))]
    fn add_at(&mut self, place: (f64, f64, f64, f64), panel: Option<usize>) -> PyResult<usize> {
        self.put(Site::At(rect(place)?), panel)
    }

    /// Another chart over chart `of`, in parts of that one.
    fn add_inset(&mut self, of: usize, place: (f64, f64, f64, f64)) -> PyResult<usize> {
        self.0.inset(of, rect(place)?).map_err(wrong)?;
        Ok(self.0.axes.len() - 1)
    }

    /// Frames the part of the chart under it that an inset shows.
    #[pyo3(signature = (ax, marked, color=None, alpha=None, width=None))]
    fn mark_inset(
        &mut self,
        ax: usize,
        marked: bool,
        color: Option<Bound<'_, PyAny>>,
        alpha: Option<f64>,
        width: Option<f64>,
    ) -> PyResult<()> {
        let muted = self.0.style.muted;
        let color = color.map(|c| fixed(&c)).transpose()?;
        let color = match alpha {
            Some(alpha) => Some(color.unwrap_or(muted).fade(alpha)),
            None => color,
        };
        match &mut self.axes(ax)?.place {
            Site::Inset(Inset {
                marked: m, look, ..
            }) => (*m, look.color, look.width) = (marked, color.map(Into::into), width),
            _ => return Err(PyValueError::new_err("this chart lies over no other")),
        }
        Ok(())
    }

    /// Takes a chart out of its grid, to a place of its own.
    fn move_axes(&mut self, ax: usize, place: (f64, f64, f64, f64)) -> PyResult<()> {
        self.axes(ax)?.place = Site::At(rect(place)?);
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
            .add_panel(Subfigure {
                parent,
                cell: cell(place)?,
                ..Subfigure::default()
            })
            .map_err(wrong)
    }

    /// Another place for a panel, with all that is in it.
    #[pyo3(signature = (panel, place, parent=None))]
    fn move_panel(&mut self, panel: usize, place: Cell, parent: Option<usize>) -> PyResult<()> {
        self.0
            .move_panel(panel, parent, cell(place)?)
            .map_err(wrong)?;
        Ok(())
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
            "outside" => {
                let [left, top, right, bottom]: [f64; 4] = value.extract()?;
                let all = [left, top, right, bottom];
                if !(left + right < 1.0 && top + bottom < 1.0 && all.iter().all(|v| *v >= 0.0)) {
                    return Err(PyValueError::new_err(
                        "a part of the page is from 0 to 1, left less than right, and bottom less than top",
                    ));
                }
                self.spacing(panel)?.outside = all;
            }
            "apart" => self.spacing(panel)?.apart = value.extract()?,
            "spread" => self.spacing(panel)?.spread = value.extract()?,
            "edge" => self.spacing(panel)?.edge = value.extract()?,
            "face" => {
                let face = match value.extract::<String>() {
                    _ if value.is_none() => None,
                    Ok(name) if name == "paper" => Some(self.0.style.paper),
                    _ => Some(fixed(value)?).filter(|c| c.a > 0),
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

    /// The colour behind all charts.
    #[getter]
    fn face(&self) -> Option<(f64, f64, f64, f64)> {
        self.0.face.map(parts)
    }

    /// Where the data of each chart is: left, top, width and height in parts of the page.
    fn places(&self, py: Python<'_>) -> PyResult<Vec<(f64, f64, f64, f64)>> {
        let (w, h) = (self.0.size.0 * 72.0, self.0.size.1 * 72.0);
        let figure = &self.0;
        let all = guarded(py, || figure.places())?.into_iter();
        Ok(all.map(|r| (r.x / w, r.y / h, r.w / w, r.h / h)).collect())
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
