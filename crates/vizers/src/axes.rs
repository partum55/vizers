use crate::artists::{Artist, same_length};
use crate::axis::Axis;
use crate::data::Data;
use crate::error::{Error, Result};
use crate::space::View;
use crate::style::{Dash, Look, Style, Turn};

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
    /// Whether the grid is over the data, and not behind it.
    pub grid_over: bool,
    /// Cycles of its own, each from a series on.
    pub(crate) cycles: Vec<(usize, Vec<Turn>)>,
    /// In the order they came.
    pub artists: Vec<Box<dyn Artist>>,
    /// The axes, by its place in the figure, whose limits these are too.
    pub(crate) share: [Option<usize>; 2],
    pub(crate) cell: Cell,
    /// The look from the style's cycle that the next artist takes.
    pub next_series: usize,
    /// Artists from this one on may still turn out to have a colour of their own, and then give their looks back.
    pub(crate) fresh: usize,
}

/// The place of an axes in a grid over the figure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    /// Rows and columns of the grid.
    pub grid: [usize; 2],
    /// Row and column of the left top cell.
    pub at: [usize; 2],
    /// How many rows and columns it takes.
    pub span: [usize; 2],
}

/// Places of a grid, counted from 1: one, or from one to another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Places(usize, usize);

impl From<usize> for Places {
    fn from(place: usize) -> Self {
        Self(place, place)
    }
}

impl From<std::ops::RangeInclusive<usize>> for Places {
    fn from(places: std::ops::RangeInclusive<usize>) -> Self {
        Self(*places.start(), *places.end())
    }
}

impl Cell {
    /// The cell of a place, or the one that two places span.
    pub fn numbered(rows: usize, columns: usize, place: impl Into<Places>) -> Result<Self> {
        let Places(first, last) = place.into();
        if !(1 <= first && first <= last && last <= rows * columns) {
            return Err(Error::value(format!(
                "a grid of {rows} by {columns} has places 1 to {}",
                rows * columns
            )));
        }
        let at = |place: usize| [(place - 1) / columns, (place - 1) % columns];
        let (a, b) = (at(first), at(last));
        let left = a[1].min(b[1]);
        Ok(Self {
            grid: [rows, columns],
            at: [a[0], left],
            span: [b[0] - a[0] + 1, a[1].max(b[1]) - left + 1],
        })
    }
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            grid: [1, 1],
            at: [0, 0],
            span: [1, 1],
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
            cell: self.cell,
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

    /// The looks that the next artists take one after another, in place of those of the style. With none, the style's from its
    /// first on. What is there keeps its look.
    pub fn set_cycle<T: Into<Turn>>(&mut self, turns: impl IntoIterator<Item = T>) -> &mut Self {
        self.settle();
        let turns = turns.into_iter().map(Into::into).collect();
        self.cycles.push((self.next_series, turns));
        self
    }

    /// The look of series `i` in this style.
    pub fn look(&self, style: &Style, i: usize) -> Look {
        let Some((first, turns)) = self.cycles.iter().rfind(|c| c.0 <= i) else {
            return style.look(i);
        };
        if turns.is_empty() {
            return style.look(i - first);
        }
        let turn = turns[(i - first) % turns.len()].clone();
        let look = style.look(0);
        Look {
            color: turn.color.unwrap_or(look.color),
            area: turn.color.unwrap_or(look.area),
            dash: turn.dash.unwrap_or(Dash::Solid),
            marker: turn.marker.unwrap_or(look.marker),
            hollow: false,
        }
    }

    /// The axis in this direction: 0, 1 or 2.
    pub(crate) fn axis(&self, i: usize) -> &Axis {
        [&self.x, &self.y, &self.z][i]
    }

    /// Where the boxes, violins and the like of this chart stand along an axis, each with its name or its number.
    pub(crate) fn group_ticks(&self, axis: usize) -> Vec<(f64, String)> {
        let mut all: Vec<(f64, Option<String>)> = Vec::new();
        let shown = self.artists.iter().filter(|a| a.common().visible);
        for (at, name) in shown.flat_map(|a| a.group_ticks(axis)) {
            match all.iter_mut().find(|known| known.0 == at) {
                Some(known) => known.1 = name.or(known.1.take()),
                None => all.push((at, name)),
            }
        }
        let written =
            |(at, name): (f64, Option<String>)| (at, name.unwrap_or_else(|| format!("{at}")));
        all.into_iter().map(written).collect()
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
