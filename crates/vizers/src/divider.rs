//! Charts in rows and columns whose sizes are lengths: inches, shares of the room, or as long as an axis of a chart goes.
//!
//! A grid of `subplots` gives every chart its part of the page. A [`Divider`] goes the other way: it knows how large each thing
//! has to be, such as pictures that keep their shape with a colour bar as high as they are, and finds where that fits.

use crate::artists::Edge;
use crate::axes::{Align, Axes, Corner, Site};
use crate::axis::AxisSide;
use crate::color::Color;
use crate::error::{Error, Result};
use crate::figure::Figure;
use crate::space::View;
use crate::style::Dash;
use crate::transform::Transform;

/// How wide a column is, or how high a row.
#[derive(Clone, Debug, PartialEq)]
pub enum Track {
    /// In inches, whatever the size of the page.
    Inches(f64),
    /// A share of the room that is left, beside the other shares and the axes of charts.
    Share(f64),
    /// As long as an axis of a chart goes: `x` (0) or `y` (1) of chart `of`.
    Axis {
        of: usize,
        axis: usize,
        unit: TrackUnit,
    },
    /// A part of another length.
    Part(f64, Box<Track>),
    /// Several lengths, one after another.
    Sum(Vec<Track>),
    /// As much as is written beside these charts at one side.
    Words { of: Vec<usize>, side: Edge },
}

/// How long a unit of the axis of a chart is, beside the units of the others.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TrackUnit {
    Times(f64),
    /// As the aspect of the chart makes it, where the units of `x` in this other chart are 1 long.
    Aspect(usize),
}

impl Track {
    /// A part of this one.
    pub fn times(self, part: f64) -> Self {
        Self::Part(part, Box::new(self))
    }
}

/// How the shares of a [`Divider`] become lengths.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scaling {
    /// Rows and columns each fill the room that there is.
    #[default]
    Free,
    /// A share is equally long in both directions, so that pictures keep their shape.
    Even,
    /// `Even` if this chart has an aspect, such as one with a picture, and `Free` if not.
    Like(usize),
    /// The charts of one row are equally high, each as wide as its shape makes it. There is a length in `rows` for each column.
    EqualHeights,
    /// The charts of one column are equally wide. There is a length in `columns` for each row.
    EqualWidths,
}

/// Rows and columns whose sizes are found when the figure is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Divider {
    /// The room that is divided: a cell of a grid, or an exact place.
    pub place: Site,
    /// The panel that it is in, or `None` for the figure itself.
    pub panel: Option<usize>,
    /// From the left.
    pub columns: Vec<Track>,
    /// From below, as `y` goes.
    pub rows: Vec<Track>,
    /// Which column and which row have the number 0: what is put before them has numbers below it.
    pub first: [usize; 2],
    pub scaling: Scaling,
    /// Where all of it is, if it does not fill its room: from 0 at the left or above to 1.
    pub anchor: [f64; 2],
}

/// The cells of a [`Divider`] that a chart is in, from the first up to the last, which is not one of them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Divided {
    pub divider: usize,
    pub columns: (i32, i32),
    pub rows: (i32, i32),
}

/// A chart over another one whose size is a length, in a corner of a box.
#[derive(Clone, Debug, PartialEq)]
pub struct Anchored {
    /// The number of the other chart.
    pub of: usize,
    /// Where the box begins and ends, across and up, in the numbers of `by`.
    pub within: [(f64, f64); 2],
    /// What these numbers mean: parts of the other chart, unless told otherwise.
    pub by: Transform,
    /// How wide it is, and how high.
    pub size: [Reach; 2],
    pub corner: Corner,
    /// Between the box and the chart, in points.
    pub pad: f64,
}

/// How long a side of a chart over another one is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reach {
    Inches(f64),
    /// A part of the box that it is in.
    Part(f64),
    /// So that a unit is so many times as long as in the other chart.
    Zoom(f64),
}

/// A frame around the part of a chart that another one shows, with lines between the two.
#[derive(Clone, Debug, PartialEq)]
pub struct Zoomed {
    /// The chart with the frame.
    pub of: usize,
    /// The corners that are joined, in both alike.
    pub corners: Vec<Corner>,
    pub color: Option<Color>,
    /// Of the lines, in points.
    pub width: f64,
    pub dash: Dash,
    /// What is within the frame.
    pub fill: Option<Color>,
}

impl Divider {
    /// Nothing yet, in this room.
    pub fn new(place: impl Into<Site>) -> Self {
        Self {
            place: place.into(),
            panel: None,
            columns: Vec::new(),
            rows: Vec::new(),
            first: [0, 0],
            scaling: Scaling::Free,
            // Under the title, as a chart with an aspect is.
            anchor: [0.0, 0.5],
        }
    }

    /// Puts another row or column at a side, and gives its number.
    pub fn put(&mut self, side: Edge, length: Track) -> i32 {
        let upright = side.is_upright();
        let (all, first) = if upright {
            (&mut self.columns, &mut self.first[0])
        } else {
            (&mut self.rows, &mut self.first[1])
        };
        if matches!(side, Edge::Left | Edge::Below) {
            all.insert(0, length);
            *first += 1;
            -(*first as i32)
        } else {
            all.push(length);
            (all.len() - 1 - *first) as i32
        }
    }

    /// The numbers of a span in the lists.
    pub(crate) fn span(&self, axis: usize, (from, to): (i32, i32)) -> (usize, usize) {
        let count = [self.columns.len(), self.rows.len()][axis];
        let at = |i: i32| (i + self.first[axis] as i32).clamp(0, count as i32) as usize;
        (at(from), at(to).max(at(from)))
    }
}

impl Figure {
    /// Adds rows and columns for charts, and gives their number. Charts come into them by
    /// [`add_divided`](Self::add_divided).
    pub fn add_divider(&mut self, divider: Divider) -> Result<usize> {
        if !matches!(divider.place, Site::Cell(_) | Site::At(_)) {
            return Err(Error::value("a divider has a cell or a place of its own"));
        }
        self.dividers.push(divider);
        Ok(self.dividers.len() - 1)
    }

    /// Another chart in a cell of a divider.
    pub fn add_divided(&mut self, divider: usize, column: i32, row: i32) -> Result<&mut Axes> {
        let Some(own) = self.dividers.get(divider) else {
            return Err(Error::value("the figure has no such divider"));
        };
        let panel = own.panel;
        let ax = self.add_axes(Site::Divided(Divided {
            divider,
            columns: (column, column + 1),
            rows: (row, row + 1),
        }));
        ax.panel = panel;
        Ok(ax)
    }

    /// Lets chart `i` have neighbours at its sides that are exactly as high or as wide as it is. Gives the number of the divider
    /// that it is in from then on: it is the cell 0, 0 there.
    pub fn divide(&mut self, i: usize) -> Result<usize> {
        let Some(ax) = self.axes.get(i) else {
            return Err(Error::value("the figure has no such chart"));
        };
        if let Site::Divided(Divided { divider, .. }) = ax.place {
            return Ok(divider);
        }
        if !matches!(ax.place, Site::Cell(_) | Site::At(_)) || ax.over.is_some() {
            return Err(Error::value(
                "a chart that lies over another one can't be divided",
            ));
        }
        let axis = |axis, unit| Track::Axis { of: i, axis, unit };
        let divider = Divider {
            panel: ax.panel,
            columns: vec![axis(0, TrackUnit::Times(1.0))],
            rows: vec![axis(1, TrackUnit::Aspect(i))],
            scaling: Scaling::Like(i),
            ..Divider::new(ax.place.clone())
        };
        let number = self.add_divider(divider)?;
        self.axes[i].place = Site::Divided(Divided {
            divider: number,
            columns: (0, 1),
            rows: (0, 1),
        });
        Ok(number)
    }

    /// Another chart beside chart `i`, as high as that one at its left or right, or as wide as it above and below. `size` and `pad`
    /// are how far it goes and how far away it is; a part of [`Track::Axis`] of the chart is a part of its size.
    pub fn beside(
        &mut self,
        i: usize,
        side: Edge,
        size: Track,
        pad: Option<Track>,
    ) -> Result<&mut Axes> {
        let divider = self.divide(i)?;
        let Site::Divided(own) = self.axes[i].place else {
            unreachable!("it was just divided")
        };
        if let Some(pad) = pad {
            self.dividers[divider].put(side, pad);
        }
        let at = self.dividers[divider].put(side, size);
        let ax = self.add_divided(divider, 0, 0)?;
        let (columns, rows) = if side.is_upright() {
            ((at, at + 1), own.rows)
        } else {
            (own.columns, (at, at + 1))
        };
        ax.place = Site::Divided(Divided {
            divider,
            columns,
            rows,
        });
        Ok(ax)
    }

    /// A chart over chart `place.of`, in a corner of a box and with sides of their own.
    pub fn anchored(&mut self, place: Anchored) -> Result<&mut Axes> {
        let Some(under) = self.axes.get(place.of) else {
            return Err(Error::value("the figure has no such chart to lie over"));
        };
        let zoomed = place.size.iter().any(|s| matches!(s, Reach::Zoom(_)));
        if zoomed && under.view != View::Flat {
            return Err(Error::value(
                "only a flat chart can be shown as so many times as large",
            ));
        }
        let panel = under.panel;
        let ax = self.add_axes(Site::Anchored(place));
        ax.panel = panel;
        Ok(ax)
    }
}

impl Anchored {
    /// In a corner of the chart itself.
    pub fn new(of: usize, size: [Reach; 2], corner: Corner) -> Self {
        Self {
            of,
            within: [(0.0, 1.0); 2],
            by: Transform::Axes(Some(of)),
            size,
            corner,
            pad: 5.0,
        }
    }
}

/// The part of the free room that is before something in it.
pub(crate) fn part(align: Align) -> f64 {
    match align {
        Align::Left => 0.0,
        Align::Center => 0.5,
        Align::Right => 1.0,
    }
}

/// Charts in rows and columns with fixed distances, such as pictures of one kind, and colour bars that go with them.
///
/// ```
/// use vizers::{Figure, PictureGrid};
///
/// let mut figure = Figure::new();
/// let grid = figure.picture_grid(&PictureGrid::new(2, 2)).unwrap();
/// for chart in grid.charts {
///     figure.ax(chart).imshow([[1.0, 2.0], [3.0, 4.0]]).unwrap();
/// }
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct PictureGrid {
    pub place: Site,
    pub panel: Option<usize>,
    pub rows: usize,
    pub columns: usize,
    /// How many charts there are, if the grid is not full.
    pub count: Option<usize>,
    /// Whether they are counted down the columns, and not along the rows.
    pub down: bool,
    /// Between two columns and between two rows, in inches.
    pub pad: [f64; 2],
    pub share: GridShare,
    pub labels: GridLabels,
    /// Whether the columns are as wide and the rows as high as the axes of their charts go. If not, all are alike.
    pub by_data: bool,
    /// Whether units are equally long in both directions, as pictures need it.
    pub even: bool,
    pub bars: Option<GridBars>,
}

/// Which charts of a [`PictureGrid`] have an axis together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridShare {
    /// All of them both axes.
    All,
    /// The charts of a column `x`, and those of a row `y`.
    Lines { x: bool, y: bool },
}

/// Which charts of a [`PictureGrid`] have numbers and names at their axes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GridLabels {
    /// Those at the left and below.
    #[default]
    Edges,
    /// The one in the left lower corner.
    One,
    All,
}

/// The colour bars of a [`PictureGrid`].
#[derive(Clone, Debug, PartialEq)]
pub struct GridBars {
    pub each: BarsFor,
    pub side: Edge,
    /// How wide they are, in inches or as a part of a chart.
    pub size: Reach,
    /// How far they are from the charts.
    pub pad: Reach,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarsFor {
    /// One for each chart, beside it.
    Charts,
    /// One for each row or column, at the edge.
    Lines,
    /// One for all.
    Grid,
}

/// The numbers of what a [`PictureGrid`] has become.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pictures {
    pub divider: usize,
    /// In the order in which they are counted.
    pub charts: Vec<usize>,
    /// The charts that the colour bars fill, in the same order.
    pub bars: Vec<usize>,
}

impl PictureGrid {
    /// Pictures with a little room between them, and numbers at the edges.
    pub fn new(rows: usize, columns: usize) -> Self {
        Self {
            place: Site::default(),
            panel: None,
            rows,
            columns,
            count: None,
            down: false,
            pad: [0.05, 0.05],
            share: GridShare::Lines { x: true, y: true },
            labels: GridLabels::Edges,
            by_data: true,
            even: true,
            bars: None,
        }
    }

    /// Row and column, from the top, of the chart with this number.
    fn at(&self, i: usize) -> [usize; 2] {
        if self.down {
            [i % self.rows, i / self.rows]
        } else {
            [i / self.columns, i % self.columns]
        }
    }
}

/// How long something is beside a length that it may be a part of.
fn reach(size: Reach, of: &Track) -> Result<Track> {
    match size {
        Reach::Inches(inches) => Ok(Track::Inches(inches)),
        Reach::Part(part) => Ok(of.clone().times(part)),
        Reach::Zoom(_) => Err(Error::value(
            "a colour bar is so many inches wide, or a part of a chart",
        )),
    }
}

impl Figure {
    /// Puts a grid of pictures on the page.
    pub fn picture_grid(&mut self, grid: &PictureGrid) -> Result<Pictures> {
        let (rows, columns) = (grid.rows, grid.columns);
        let count = grid.count.unwrap_or(rows * columns);
        if count == 0 || count > rows * columns {
            return Err(Error::value(format!(
                "a grid of {rows} by {columns} has 1 to {} charts",
                rows * columns
            )));
        }
        let number = self.add_divider(Divider {
            panel: grid.panel,
            scaling: if grid.even {
                Scaling::Even
            } else {
                Scaling::Free
            },
            ..Divider::new(grid.place.clone())
        })?;
        let first = self.axes.len();
        let cells: Vec<[usize; 2]> = (0..count).map(|i| grid.at(i)).collect();
        let find = |cell: [usize; 2]| cells.iter().position(|c| *c == cell).map(|i| first + i);
        for _ in &cells {
            self.add_divided(number, 0, 0)?;
        }

        // The length of each column, and of each row from below, is that of its first chart.
        let long = |axis: usize, line: usize| {
            if !grid.by_data {
                return Track::Share(1.0);
            }
            let cell = if axis == 0 { [0, line] } else { [line, 0] };
            Track::Axis {
                of: find(cell).unwrap_or(first),
                axis,
                unit: TrackUnit::Aspect(first),
            }
        };
        let across = grid.bars.as_ref().is_some_and(|b| b.side.is_upright());
        // The columns of charts and of bars, and the rows of both, by their numbers.
        let mut charts_at = [Vec::new(), Vec::new()];
        let mut bars_at = [Vec::new(), Vec::new()];
        for axis in 0..2 {
            let lines = [columns, rows][axis];
            let mut tracks = Vec::new();
            let own = grid
                .bars
                .as_ref()
                .filter(|b| b.side.is_upright() == (axis == 0));
            // A bar that is before the charts is at the left, or below them.
            let before = own.is_some_and(|b| matches!(b.side, Edge::Left | Edge::Below));
            // All of them, for what is a part of that.
            let whole = || long(axis, if axis == 0 { 0 } else { rows - 1 }).times(lines as f64);
            let pair = |bar: &GridBars, of: &Track| -> Result<[Track; 2]> {
                let (size, pad) = (reach(bar.size, of)?, reach(bar.pad, of)?);
                Ok(if before { [size, pad] } else { [pad, size] })
            };
            let add = |tracks: &mut Vec<Track>, bars: &mut Vec<usize>, two: [Track; 2]| {
                bars.push(tracks.len() + usize::from(!before));
                tracks.extend(two);
            };
            let single = own.filter(|b| b.each == BarsFor::Grid);
            if let Some(bar) = single.filter(|_| before) {
                add(&mut tracks, &mut bars_at[axis], pair(bar, &whole())?);
            }
            for i in 0..lines {
                if i > 0 {
                    tracks.push(Track::Inches(grid.pad[axis]));
                }
                let length = long(axis, if axis == 0 { i } else { rows - 1 - i });
                let at_edge = if before { i == 0 } else { i + 1 == lines };
                let here = own.filter(|b| match b.each {
                    BarsFor::Charts => true,
                    BarsFor::Lines => at_edge,
                    BarsFor::Grid => false,
                });
                let bar = here.map(|bar| pair(bar, &length)).transpose()?;
                if let (Some(two), true) = (&bar, before) {
                    add(&mut tracks, &mut bars_at[axis], two.clone());
                }
                charts_at[axis].push(tracks.len());
                tracks.push(length);
                if let (Some(two), false) = (bar, before) {
                    add(&mut tracks, &mut bars_at[axis], two);
                }
            }
            if let Some(bar) = single.filter(|_| !before) {
                add(&mut tracks, &mut bars_at[axis], pair(bar, &whole())?);
            }
            let divider = &mut self.dividers[number];
            if axis == 0 {
                divider.columns = tracks;
            } else {
                divider.rows = tracks;
            }
        }

        let one = |at: usize| (at as i32, at as i32 + 1);
        let up = |row: usize| charts_at[1][rows - 1 - row];
        for (i, &[row, column]) in cells.iter().enumerate() {
            self.axes[first + i].place = Site::Divided(Divided {
                divider: number,
                columns: one(charts_at[0][column]),
                rows: one(up(row)),
            });
            let (x, y) = match grid.share {
                GridShare::All => (Some(first), Some(first)),
                GridShare::Lines { x, y } => (
                    find([0, column]).filter(|_| x),
                    find([row, 0]).filter(|_| y),
                ),
            };
            for (axis, of) in [x, y].into_iter().enumerate() {
                if let Some(of) = of.filter(|of| *of != first + i) {
                    self.share(first + i, of, axis);
                }
            }
            let lowest = find([row + 1, column]).is_none();
            let shown = match grid.labels {
                GridLabels::All => [true, true],
                GridLabels::Edges => [lowest, column == 0],
                GridLabels::One => [lowest && column == 0; 2],
            };
            for (axis, shown) in shown.into_iter().enumerate() {
                let own = self.axes[first + i].axis_mut(axis);
                own.hide_labels = !shown;
                own.label_side = (!shown).then_some(AxisSide::None);
            }
        }

        let mut bars = Vec::new();
        if let Some(bar) = &grid.bars {
            let all = |axis: usize| {
                let of = &charts_at[axis];
                (of[0] as i32, of[of.len() - 1] as i32 + 1)
            };
            let places: Vec<[(i32, i32); 2]> = match bar.each {
                BarsFor::Grid if across => vec![[one(bars_at[0][0]), all(1)]],
                BarsFor::Grid => vec![[all(0), one(bars_at[1][0])]],
                BarsFor::Lines if across => (0..rows)
                    .map(|row| [one(bars_at[0][0]), one(up(row))])
                    .collect(),
                BarsFor::Lines => (0..columns)
                    .map(|column| [one(charts_at[0][column]), one(bars_at[1][0])])
                    .collect(),
                BarsFor::Charts => cells
                    .iter()
                    .map(|&[row, column]| {
                        if across {
                            [one(bars_at[0][column]), one(up(row))]
                        } else {
                            [one(charts_at[0][column]), one(bars_at[1][rows - 1 - row])]
                        }
                    })
                    .collect(),
            };
            for [columns, rows] in places {
                self.add_divided(number, 0, 0)?.place = Site::Divided(Divided {
                    divider: number,
                    columns,
                    rows,
                });
                bars.push(self.axes.len() - 1);
            }
        }
        Ok(Pictures {
            divider: number,
            charts: (first..first + count).collect(),
            bars,
        })
    }
}
