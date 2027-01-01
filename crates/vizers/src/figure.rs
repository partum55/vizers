use std::path::Path as FilePath;

use crate::axes::{Axes, Cell, Inset, Spot};
use crate::backend::{FileFormat, Output};
use crate::color::Color;
use crate::error::{Error, Result};
use crate::geom::Rect;
use crate::grid::{GridSpec, Heading, Panel, Spacing, tiles};
use crate::layout::{self, Limits};
use crate::scene::Scene;
use crate::space::View;
use crate::style::Style;

/// A page with one or more charts.
#[derive(Clone, Debug)]
pub struct Figure {
    /// Width and height in inches.
    pub size: (f64, f64),
    /// Pixels per inch in a PNG.
    pub dpi: f64,
    pub style: Style,
    /// The words around all charts.
    pub heading: Heading,
    /// How the charts stand beside each other.
    pub spacing: Spacing,
    /// The colour behind all charts; `None` is transparent.
    pub face: Option<Color>,
    pub axes: Vec<Axes>,
    /// Parts of the page that divide their own room.
    pub panels: Vec<Panel>,
}

impl Default for Figure {
    fn default() -> Self {
        Self {
            size: (6.4, 4.0),
            dpi: 200.0,
            style: Style::default(),
            heading: Heading::default(),
            spacing: Spacing::default(),
            face: None,
            axes: Vec::new(),
            panels: Vec::new(),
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
        Self::in_grid(&GridSpec::new(rows, columns)).unwrap_or_default()
    }

    /// The same with rows and columns of their own sizes.
    pub fn in_grid(grid: &GridSpec) -> Result<Self> {
        let mut figure = Self::new();
        for r in 0..grid.heights.len() {
            for c in 0..grid.widths.len() {
                figure.add_axes(grid.cell(r..r + 1, c..c + 1)?);
            }
        }
        Ok(figure)
    }

    /// A page with a chart for each letter of a pattern, whose rows are lines: `"AAB\nCCB"`. They are counted in the order in
    /// which their letters come, and a point is an empty place.
    pub fn mosaic(pattern: &str) -> Result<Self> {
        let rows: Vec<Vec<Option<char>>> = pattern
            .split(['\n', ';'])
            .map(str::trim)
            .filter(|row| !row.is_empty())
            .map(|row| row.chars().map(|c| (c != '.').then_some(c)).collect())
            .collect();
        let tiles = tiles(&rows)?;
        let grid = GridSpec::new(rows.len(), rows[0].len());
        let mut figure = Self::new();
        for (_, tile) in tiles {
            figure.add_axes(grid.cell(tile.rows, tile.columns)?);
        }
        Ok(figure)
    }

    /// Another chart, in a cell of a [`GridSpec`] or at a [`Spot`] of its own.
    pub fn add_axes(&mut self, place: impl Into<Spot>) -> &mut Axes {
        self.axes.push(Axes {
            place: place.into(),
            ..Axes::default()
        });
        let last = self.axes.len() - 1;
        &mut self.axes[last]
    }

    /// A chart over chart `of`, at a rectangle in parts of it from its left top corner.
    pub fn inset(&mut self, of: usize, rect: Rect) -> Result<&mut Axes> {
        if of >= self.axes.len() {
            return Err(Error::value("the figure has no such chart to lie over"));
        }
        let (view, panel) = (self.axes[of].view, self.axes[of].panel);
        if view != View::Flat {
            return Err(Error::value("a chart can't lie over one in space"));
        }
        let ax = self.add_axes(Spot::Inset(Inset {
            of,
            rect,
            marked: false,
        }));
        ax.panel = panel;
        Ok(ax)
    }

    /// Another part of the page that divides its own room, and its number. Charts are put into it by [`Axes::panel`].
    pub fn add_panel(&mut self, panel: Panel) -> Result<usize> {
        if panel.parent.is_some_and(|p| p >= self.panels.len()) {
            return Err(Error::value("the figure has no such panel"));
        }
        self.panels.push(panel);
        Ok(self.panels.len() - 1)
    }

    /// Whether a panel is another one or somewhere in it.
    pub(crate) fn is_within(&self, mut panel: Option<usize>, other: Option<usize>) -> bool {
        loop {
            if panel == other {
                return true;
            }
            // A parent comes before what is in it.
            match panel.and_then(|i| self.panels.get(i).map(|p| (i, p.parent))) {
                Some((i, parent)) if parent.is_none_or(|p| p < i) => panel = parent,
                _ => return false,
            }
        }
    }

    /// The figure itself and its panels, in the order in which the layout comes to them.
    pub(crate) fn panels_in_order(&self) -> Vec<Option<usize>> {
        fn down(figure: &Figure, panel: Option<usize>, out: &mut Vec<Option<usize>>) {
            out.push(panel);
            for (i, p) in figure.panels.iter().enumerate() {
                if p.parent == panel && panel.is_none_or(|p| p < i) {
                    down(figure, Some(i), out);
                }
            }
        }
        let mut out = Vec::new();
        down(self, None, &mut out);
        out
    }

    /// About how much of the page a chart has, across and down.
    pub(crate) fn part_of(&self, ax: &Axes) -> (f64, f64) {
        let size = |cell: Cell| (cell.columns.1 - cell.columns.0, cell.rows.1 - cell.rows.0);
        let (mut w, mut h) = match ax.place {
            Spot::Cell(cell) => size(cell),
            Spot::At(rect) => (rect.w, rect.h),
            Spot::Inset(inset) => (0.5 * inset.rect.w, 0.5 * inset.rect.h),
        };
        let mut panel = ax.panel;
        while let Some((i, p)) = panel.and_then(|i| self.panels.get(i).map(|p| (i, p))) {
            (w, h) = (w * size(p.cell).0, h * size(p.cell).1);
            panel = p.parent.filter(|p| *p < i);
        }
        (w, h)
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

    /// Where the data of each chart is on the page, in points.
    pub fn places(&self) -> Vec<Rect> {
        layout::places(self, &self.limits(&self.style), &self.style)
    }

    /// The numbers along the `x`, `y` and `z` axes of each chart, and what is written at them.
    pub fn ticks(&self) -> Vec<[Vec<(f64, String)>; 3]> {
        layout::ticks(self, &self.limits(&self.style), &self.style)
    }

    /// Where the `x`, `y` and `z` axes of each chart end.
    pub fn ends(&self) -> Vec<[(f64, f64); 3]> {
        self.limits(&self.style).iter().map(|l| l.ends).collect()
    }

    pub(crate) fn limits(&self, style: &Style) -> Vec<Limits> {
        layout::limits(self, style)
    }

    /// Writes a file of the kind that its name ends in: see [`FileFormat`]. The background is transparent where the format can
    /// be; for another, set [`Scene::background`] and write that.
    pub fn save(&self, path: impl AsRef<FilePath>) -> Result<()> {
        let path = path.as_ref();
        let output = Output {
            dpi: self.dpi,
            paper: self.style.paper,
            ..Output::default()
        };
        let bytes = self.scene().to_bytes(FileFormat::of(path)?, &output)?;
        Ok(std::fs::write(path, bytes)?)
    }
}
