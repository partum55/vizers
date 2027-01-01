use std::path::Path as FilePath;

use crate::axes::{Align, Axes, Cell};
use crate::error::{Error, Result};
use crate::font::Font;
use crate::layout::{self, Limits};
use crate::legend::Legend;
use crate::scene::Scene;
use crate::style::Style;

/// A page with one or more charts.
#[derive(Clone, Debug)]
pub struct Figure {
    /// Width and height in inches.
    pub size: (f64, f64),
    /// Pixels per inch in a PNG.
    pub dpi: f64,
    pub style: Style,
    /// The title over all charts.
    pub title: String,
    pub title_font: Font,
    pub title_align: Align,
    /// The names in all charts, together over them or beside them.
    pub legend: Option<Legend>,
    pub axes: Vec<Axes>,
}

impl Default for Figure {
    fn default() -> Self {
        Self {
            size: (6.4, 4.0),
            dpi: 200.0,
            style: Style::default(),
            title: String::new(),
            title_font: Font::default(),
            title_align: Align::Left,
            legend: None,
            axes: Vec::new(),
        }
    }
}

impl Figure {
    /// An empty page of 6.4 by 4 inches.
    pub fn new() -> Self {
        Self::default()
    }

    /// A page with a grid of charts, which [`ax`](Self::ax) counts row by row.
    pub fn subplots(rows: usize, columns: usize) -> Self {
        let mut figure = Self::new();
        for i in 0..rows * columns {
            figure.axes.push(Axes {
                cell: Cell {
                    grid: [rows, columns],
                    at: [i / columns, i % columns],
                    span: [1, 1],
                },
                ..Axes::default()
            });
        }
        figure
    }

    /// Another chart, at a place of a grid. It may take several cells.
    pub fn add_axes(&mut self, cell: Cell) -> Result<&mut Axes> {
        let fits = |i: usize| cell.span[i] > 0 && cell.at[i] + cell.span[i] <= cell.grid[i];
        if !(fits(0) && fits(1)) {
            return Err(Error::value(format!(
                "the grid of {} by {} has no such cell",
                cell.grid[0], cell.grid[1]
            )));
        }
        self.axes.push(Axes {
            cell,
            ..Axes::default()
        });
        let last = self.axes.len() - 1;
        Ok(&mut self.axes[last])
    }

    /// The chart with this number, from 0.
    ///
    /// # Panics
    ///
    /// If there are not so many; [`axes`](Self::axes) can be asked without.
    pub fn ax(&mut self, i: usize) -> &mut Axes {
        &mut self.axes[i]
    }

    /// Gives chart `i` the limits of chart `of` too, along `x` (0) or `y` (1).
    pub fn share(&mut self, i: usize, of: usize, axis: usize) {
        if i != of && i < self.axes.len() && of < self.axes.len() {
            self.axes[i].share[axis] = Some(of);
        }
    }

    /// The figure as shapes, in its own style.
    pub fn scene(&self) -> Scene {
        self.scene_in(&self.style)
    }

    /// The figure as shapes, in another style.
    pub fn scene_in(&self, style: &Style) -> Scene {
        let limits = self.limits(style);
        layout::scenes(&[(self, &limits)], style)
            .pop()
            .unwrap_or_default()
    }

    /// Where the `x`, `y` and `z` axes of each chart end.
    pub fn ends(&self) -> Vec<[(f64, f64); 3]> {
        self.limits(&self.style).iter().map(|l| l.ends).collect()
    }

    pub(crate) fn limits(&self, style: &Style) -> Vec<Limits> {
        layout::limits(self, style)
    }

    /// Writes a file of the kind that its name ends in: `.png` or `.svg`. The background is transparent; for another, set
    /// [`Scene::background`] and write that.
    pub fn save(&self, path: impl AsRef<FilePath>) -> Result<()> {
        self.scene().save(path, self.dpi)
    }
}
