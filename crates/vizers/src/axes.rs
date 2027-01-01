use crate::artists::{Artist, same_length};
use crate::axis::Axis;
use crate::color::Color;
use crate::data::Data;
use crate::error::Result;
use crate::geom::Rect;
use crate::space::View;

/// One chart of a figure.
#[derive(Clone, Debug, Default)]
pub struct Axes {
    pub title: String,
    pub title_align: Align,
    pub x: Axis,
    pub y: Axis,
    /// Up, in a 3D chart.
    pub z: Axis,
    pub view: View,
    pub legend: Option<Legend>,
    /// Whether the axes and the grid are drawn.
    pub hide_axes: bool,
    /// How long one unit of `y` is, in units of `x`; `None` fills the room that there is. 1 makes circles round.
    pub aspect: Option<f64>,
    /// In the order they came.
    pub artists: Vec<Box<dyn Artist>>,
    /// The axes, by its place in the figure, whose limits these are too.
    pub(crate) share: [Option<usize>; 2],
    pub place: Spot,
    /// The [`Panel`](crate::Panel) that it is in, or `None` for the figure itself.
    pub panel: Option<usize>,
    /// Takes up its place, and shows nothing.
    pub hidden: bool,
    /// What is behind the data: nothing, unless the chart lies over another one.
    pub face: Option<Color>,
    /// The look from the style's cycle that the next artist takes.
    pub next_series: usize,
}

/// Where a chart is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    /// Among others, with room for all that is written around them.
    Cell(Cell),
    /// Exactly here, in parts of the panel that it is in, from its left top corner. What is written around it may cover others.
    At(Rect),
    /// Over another chart.
    Inset(Inset),
}

impl Default for Spot {
    fn default() -> Self {
        Self::Cell(Cell::default())
    }
}

impl From<Cell> for Spot {
    fn from(cell: Cell) -> Self {
        Self::Cell(cell)
    }
}

/// The place of a chart over another one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inset {
    /// The number of the other one.
    pub of: usize,
    /// In parts of the other one, from its left top corner.
    pub rect: Rect,
    /// Frames the part of the other one that this shows, and joins the two by lines.
    pub marked: bool,
}

/// A part of the page: where it begins and ends, from 0 to 1, from the top and from the left. Charts that begin or end at the
/// same line are lined up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    pub rows: (f64, f64),
    pub columns: (f64, f64),
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            rows: (0.0, 1.0),
            columns: (0.0, 1.0),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// The names of the series.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Legend {
    /// `None` is above the chart, where it covers nothing.
    pub inside: Option<Corner>,
}

/// A place inside a chart: across and down, each at the start, the middle or the end.
pub type Corner = (Align, Align);

impl Axes {
    /// Takes everything out. The place in the figure stays.
    pub fn clear(&mut self) {
        *self = Self {
            place: self.place,
            panel: self.panel,
            share: self.share,
            ..Self::default()
        };
    }

    /// Names the series, above the chart.
    pub fn legend(&mut self) -> &mut Legend {
        self.legend.get_or_insert_default()
    }

    /// Whether values go across in this chart, and what they are for stands on `y`.
    pub(crate) fn is_sideways(&self) -> bool {
        self.artists
            .iter()
            .any(|a| a.common().visible && a.is_sideways())
    }

    /// The axis in this direction: 0, 1 or 2.
    pub(crate) fn axis(&self, i: usize) -> &Axis {
        [&self.x, &self.y, &self.z][i]
    }

    /// Data as numbers, with names put on their axis.
    pub(crate) fn numbers(&mut self, x: Data, y: Data) -> Result<(Vec<f64>, Vec<f64>)> {
        same_length(("x", x.len()), ("y", y.len()))?;
        let place = |data, axis: &mut Axis| match data {
            Data::Numbers(v) => v,
            Data::Names(names) => names.iter().map(|n| axis.place_of(n)).collect(),
        };
        Ok((place(x, &mut self.x), place(y, &mut self.y)))
    }

    pub(crate) fn heights(&mut self, z: Data, n: usize) -> Result<Vec<f64>> {
        same_length(("x", n), ("z", z.len()))?;
        if self.view == View::Flat {
            self.view = View::Orbit(Default::default());
        }
        Ok(match z {
            Data::Numbers(z) => z,
            Data::Names(names) => names.iter().map(|n| self.z.place_of(n)).collect(),
        })
    }
}
