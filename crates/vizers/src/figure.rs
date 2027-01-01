use std::path::Path as FilePath;

use crate::artists::Text;
use crate::axes::{Align, Axes, Cell, Places};
use crate::color::Color;
use crate::error::{Error, Result};
use crate::font::Font;
use crate::layout::{self, Limits};
use crate::legend::Legend;
use crate::scene::Scene;
use crate::style::Style;

/// Which charts of a grid have an axis together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Share {
    #[default]
    None,
    All,
    Rows,
    Columns,
}

/// What a file has that the figure does not say itself. Made step by step:
/// `Output::new().style(Style::dark()).paper()`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Output {
    /// Pixels per inch, in place of those of the figure.
    pub dpi: Option<f64>,
    /// Another style for this file.
    pub style: Option<Style>,
    pub background: Background,
}

/// What is behind the charts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Background {
    /// Nothing: the slide shows through.
    #[default]
    Clear,
    /// The colour of a slide that the style is made for.
    Paper,
    Color(Color),
}

impl Output {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn dpi(mut self, dpi: f64) -> Self {
        self.dpi = Some(dpi);
        self
    }

    pub fn style(mut self, style: Style) -> Self {
        self.style = Some(style);
        self
    }

    /// Puts the colour of a slide behind the charts.
    pub fn paper(mut self) -> Self {
        self.background = Background::Paper;
        self
    }

    pub fn background(mut self, color: Color) -> Self {
        self.background = Background::Color(color);
        self
    }
}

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
    /// What is written on it, over the charts.
    pub texts: Vec<Text>,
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
            texts: Vec::new(),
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

    /// Another chart at a place of a grid, counted from 1 row by row, as in matplotlib's `add_subplot(2, 3, 1)`. A chart from one
    /// place to another is `add_subplot(2, 3, 1..=2)`.
    pub fn add_subplot(
        &mut self,
        rows: usize,
        columns: usize,
        place: impl Into<Places>,
    ) -> Result<&mut Axes> {
        let cell = Cell::numbered(rows, columns, place)?;
        self.add_axes(cell)
    }

    /// Gives charts of the grid of [`subplots`](Self::subplots) their `x` axes together, and the numbers only to the lowest.
    pub fn sharex(&mut self, share: Share) -> &mut Self {
        self.share_grid(0, 0, share)
    }

    /// The same for `y`, where the numbers are only at the left.
    pub fn sharey(&mut self, share: Share) -> &mut Self {
        self.share_grid(0, 1, share)
    }

    /// The same for the grid that begins with chart `first`, along `x` (0) or `y` (1).
    pub fn share_grid(&mut self, first: usize, axis: usize, share: Share) -> &mut Self {
        let Some(grid) = self.axes.get(first).map(|ax| ax.cell.grid) else {
            return self;
        };
        if share == Share::None || axis > 1 {
            return self;
        }
        let [rows, columns] = grid;
        for i in first..self.axes.len().min(first + rows * columns) {
            let [row, column] = self.axes[i].cell.at;
            let of = match share {
                Share::Rows => row * columns,
                Share::Columns => column,
                _ => 0,
            };
            self.share(i, first + of, axis);
            // The numbers once for each column or row that they hold for.
            let (inner, along) = if axis == 0 {
                (row + 1 < rows, Share::Columns)
            } else {
                (column > 0, Share::Rows)
            };
            if inner && (share == Share::All || share == along) {
                self.axes[i].axis_mut(axis).hide_labels = true;
            }
        }
        self
    }

    /// The title over all charts.
    pub fn suptitle(&mut self, title: impl Into<String>) -> &mut Self {
        self.title = title.into();
        self
    }

    /// Gives a unit the same length along all three axes of a chart in space, as they are now.
    pub fn set_equal_box(&mut self, i: usize) -> Result<&mut Self> {
        let sides = self.ends().get(i).copied().unwrap_or([(0.0, 1.0); 3]);
        self.ax(i)
            .set_box_aspect(sides.map(|(a, b)| (b - a).abs()))?;
        Ok(self)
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
        if i >= self.axes.len() || of >= self.axes.len() {
            return;
        }
        // If that one has its limits from this one already, they have one axis.
        let mut leader = Some(of);
        while let Some(known) = leader {
            if known == i {
                return;
            }
            leader = self.axes[known].share[axis];
        }
        self.axes[i].share[axis] = Some(of);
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

    /// The figure as shapes, as a file with this has it.
    pub fn render(&self, output: &Output) -> Scene {
        let style = output.style.as_ref().unwrap_or(&self.style);
        let mut scene = self.scene_in(style);
        scene.background = match output.background {
            Background::Clear => None,
            Background::Paper => Some(style.paper),
            Background::Color(color) => Some(color).filter(|c| c.a > 0),
        };
        scene
    }

    /// Writes a file like [`save`](Self::save), in another style, on a background or with other pixels:
    /// `figure.save_as("slide.png", &Output::new().style(Style::dark()).paper())`.
    pub fn save_as(&self, path: impl AsRef<FilePath>, output: &Output) -> Result<()> {
        self.render(output)
            .save(path, output.dpi.unwrap_or(self.dpi))
    }

    /// Where the `x`, `y` and `z` axes of each chart end.
    pub fn ends(&self) -> Vec<[(f64, f64); 3]> {
        self.limits(&self.style).iter().map(|l| l.ends).collect()
    }

    pub(crate) fn limits(&self, style: &Style) -> Vec<Limits> {
        layout::limits(self, style)
    }

    /// Writes a file of the kind that its name ends in: `.png` or `.svg`. The background is transparent; for another, see
    /// [`save_as`](Self::save_as).
    pub fn save(&self, path: impl AsRef<FilePath>) -> Result<()> {
        self.scene().save(path, self.dpi)
    }
}
