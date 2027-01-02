use std::f64::consts::{FRAC_PI_2, PI};
use std::sync::Arc;

use crate::artists::{Artist, Colors, Line, Panel, Patch, Up, same_length};
use crate::axis::Axis;
use crate::color::{Color, Paint};
use crate::data::Data;
use crate::divider::{Anchored, Divided, Zoomed};
use crate::error::{Error, Result};
use crate::font::{Font, FontSize};
use crate::geom::Rect;
use crate::grid::GridSpec;
use crate::legend::Legend;
use crate::plane::{Globe, Projection};
use crate::rail::{Course, Curves, Extremes, Rail};
use crate::scale::{Scale, Warp};
use crate::space::{Polar, View};
use crate::style::{Dash, Look, Style, Turn};
use crate::text::Weight;
use crate::transform::Transform;

/// One chart of a figure.
#[derive(Clone, Debug, Default)]
pub struct Axes {
    pub title: String,
    /// `None` leaves it to the style.
    pub title_align: Option<Align>,
    pub title_font: Font,
    /// Points between the title and the chart or its legend.
    pub title_gap: Option<f64>,
    /// Where the title is, and what is behind it, if it does not stand above the chart as others do.
    pub title_look: TitleLook,
    /// More titles beside the first one, each at a side of its own.
    pub more_titles: Vec<Title>,
    pub x: Axis,
    pub y: Axis,
    /// Up, in a 3D chart.
    pub z: Axis,
    pub view: View,
    /// What `x` and `y` go through in a flat chart that is not one of straight lines, such as a map of the earth.
    pub projection: Option<Arc<Projection>>,
    /// Lines with marks, numbers and names, in place of the usual axes.
    pub rails: Option<Vec<Rail>>,
    /// A grid of curves in place of the usual one. See [`set_curves`](Self::set_curves).
    pub curves: Option<Arc<Curves>>,
    /// What the data goes through before it is in the numbers of the chart that this one lies over.
    pub(crate) through: Option<Through>,
    pub legend: Option<Legend>,
    /// Others that lie on the chart besides it.
    pub more_legends: Vec<Legend>,
    /// Whether the axes and the grid are drawn.
    pub hide_axes: bool,
    /// How long one unit of `y` is, in units of `x`; `None` fills the room that there is. 1 makes circles round.
    pub aspect: Option<f64>,
    /// Whether the limits give way to the aspect, and not the chart: then it fills the room that there is.
    pub loose: bool,
    /// The lines around the chart: at the left, at the right, below and above.
    pub frame: [Spine; 4],
    /// Charts with more are drawn over those with less. Of two with the same the later one is above.
    pub zorder: f64,
    /// How high the chart is, in widths of it, whatever its units are; it goes before [`aspect`](Self::aspect). 1 is a square.
    pub box_aspect: Option<f64>,
    /// Whether the grid is over the data, and not behind it.
    pub grid_over: bool,
    /// Cycles of its own, each from a series on.
    pub(crate) cycles: Vec<(usize, Vec<Turn>)>,
    /// In the order they came.
    pub artists: Vec<Box<dyn Artist>>,
    /// The axes, by its place in the figure, whose limits these are too.
    pub(crate) share: [Option<usize>; 3],
    /// The axes over which this one lies.
    pub(crate) over: Option<Over>,
    pub place: Site,
    /// Frames the part of another chart that this one shows.
    pub zoomed: Option<Zoomed>,
    /// The [`Subfigure`](crate::Subfigure) that it is in, or `None` for the figure itself.
    pub panel: Option<usize>,
    /// Where a chart that has an aspect or a shape of its own is in its room: 0 is left and above, 1 right and below. `None` is
    /// at the left, under its title, and in the middle from above to below.
    pub anchor: Option<[f64; 2]>,
    /// Takes up its place, and shows nothing.
    pub hidden: bool,
    /// What is behind the data: nothing, unless the chart lies over another one.
    pub face: Option<Color>,
    /// Whether what is under it shows through, with no colour behind the data.
    pub see_through: bool,
    /// Whether the pointer leaves it as it is in a window.
    pub still: bool,
    /// Whether the charts under it move too when the pointer moves it. `None` is as [`see_through`](Self::see_through) has it.
    pub forwards: Option<bool>,
    /// The look from the style's cycle that the next artist takes.
    pub next_series: usize,
    /// Artists from this one on may still turn out to have a colour of their own, and then give their looks back.
    pub(crate) fresh: usize,
}

/// A title that stands beside the first one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Title {
    pub words: String,
    pub align: Align,
    pub font: Font,
    /// Points under it; `None` leaves it to the style.
    pub gap: Option<f64>,
    pub look: TitleLook,
}

/// What a title has that is not usual.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TitleLook {
    /// Where it is across, as a part of the chart, in place of its side.
    pub x: Option<f64>,
    /// How high the line that it stands on is, as a part of the chart; the points under it come on top. Without it, the title
    /// has room of its own above everything.
    pub y: Option<f64>,
    /// Which part of it is at `y`; `None` is the line that it stands on.
    pub up: Option<Up>,
    pub panel: Option<Panel>,
    /// Where short lines of it stand under long ones, from 0 at the left to 1. `None` goes by its side.
    pub lines: Option<f64>,
}

/// One of the lines around a chart. The numbers of an axis go with the line at their side.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spine {
    /// Whether it is drawn; `None` leaves it to the style, which has one line under the chart at most.
    pub shown: Option<bool>,
    pub color: Option<Paint>,
    /// In points.
    pub width: Option<f64>,
    pub at: EdgeAt,
    /// Where it begins and ends, as values of its axis. `None` goes along the whole side.
    pub bounds: Option<(f64, f64)>,
}

/// Where a line around a chart is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum EdgeAt {
    /// At its side of the chart.
    #[default]
    Side,
    /// So many points outside of it.
    Out(f64),
    /// At this part of the chart, from 0 at the left or below to 1.
    Part(f64),
    /// Where the other axis has this value.
    Value(f64),
}

/// How a chart lies over another one.
#[derive(Clone, Debug)]
pub(crate) struct Over {
    pub of: usize,
    /// The axis that it has for itself: 0 or 1. The other is that of the chart under it. With 2 both are.
    pub axis: usize,
    /// From the numbers of the chart under it to its own, if it is the same axis in other units.
    pub warp: Option<Warp>,
}

/// What the data of a chart goes through to the numbers of the one that it lies over.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Through {
    pub by: Transform,
    /// Whether its axes say where the chart is in its own numbers, and not in those of the other one.
    pub own_numbers: bool,
}

/// Where a chart is.
#[derive(Clone, Debug, PartialEq)]
pub enum Site {
    /// Among others, with room for all that is written around them.
    Cell(Cell),
    /// Exactly here, in parts of the panel that it is in, from its left top corner. What is written around it may cover others.
    At(Rect),
    /// Over another chart.
    Inset(Inset),
    /// Over another chart, in a corner of it or beside it, with sides of their own.
    Anchored(Anchored),
    /// In rows and columns of their own sizes: see [`Divider`](crate::Divider).
    Divided(Divided),
}

impl Default for Site {
    fn default() -> Self {
        Self::Cell(Cell::default())
    }
}

impl From<Cell> for Site {
    fn from(cell: Cell) -> Self {
        Self::Cell(cell)
    }
}

impl From<Rect> for Site {
    fn from(rect: Rect) -> Self {
        Self::At(rect)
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
    /// The look of these lines; only colour and width matter.
    pub look: Spine,
}

/// A part of the page: where it begins and ends, from 0 to 1, from the top and from the left. Charts that begin or end at the
/// same line are lined up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    pub rows: (f64, f64),
    pub columns: (f64, f64),
    /// Rows and columns of the grid that it is in.
    pub grid: [usize; 2],
    /// Row and column of its left top corner there.
    pub at: [usize; 2],
    /// How many rows and columns it takes there.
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
        let right = a[1].max(b[1]);
        GridSpec::new(rows, columns).cell(a[0]..b[0] + 1, left..right + 1)
    }

    /// Whether it is at the edge of its grid where the words of an axis are: below for `x` (0), at the left for `y` (1).
    pub fn is_outer(&self, axis: usize) -> bool {
        if axis == 0 {
            self.at[0] + self.span[0] == self.grid[0]
        } else {
            self.at[1] == 0
        }
    }
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            rows: (0.0, 1.0),
            columns: (0.0, 1.0),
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

/// A place inside a chart: across and down, each at the start, the middle or the end.
pub type Corner = (Align, Align);

impl Axes {
    /// Where it is over chart `of`, if it reaches out of that.
    pub(crate) fn outside_of(&self, of: usize) -> Option<Rect> {
        match self.place {
            Site::Inset(Inset { of: o, rect, .. }) if o == of && !self.hidden => {
                let beyond = |from: f64, to: f64| from < -1e-9 || to > 1.0 + 1e-9;
                let out = beyond(rect.x, rect.right()) || beyond(rect.y, rect.bottom());
                out.then_some(rect)
            }
            _ => None,
        }
    }

    /// Gives artist `i` the look of artist `of`, and its name. Both are lines or both are shapes.
    pub fn look_like(&mut self, i: usize, of: &(dyn Artist + 'static)) -> Result<()> {
        let artist = self.artists.get_mut(i);
        let artist = artist.ok_or_else(|| Error::value("there is no such artist"))?;
        if let (Some(a), Some(b)) = (artist.get_mut::<Line>(), of.get::<Line>()) {
            a.look_like(b);
        } else if let (Some(a), Some(b)) = (artist.get_mut::<Patch>(), of.get::<Patch>()) {
            a.look_like(b);
        } else {
            return Err(Error::value(
                "a line takes the look of a line, and a shape that of a shape",
            ));
        }
        Ok(())
    }

    /// Takes everything out. The place in the figure stays.
    pub fn clear(&mut self) {
        *self = Self {
            place: self.place.clone(),
            panel: self.panel,
            share: self.share,
            over: self.over.clone(),
            through: self.through.clone(),
            projection: self.projection.clone(),
            view: match self.view {
                View::Orbit(_) => View::Flat,
                view => view,
            },
            ..Self::default()
        };
    }

    /// The cell of a grid that it is in, if it has no place of its own.
    pub fn cell(&self) -> Option<Cell> {
        match self.place {
            Site::Cell(cell) => Some(cell),
            _ => None,
        }
    }

    /// Leaves the numbers and labels of the axes to the charts at the edges of the grid.
    pub fn label_outer(&mut self) -> &mut Self {
        for i in 0..2 {
            if self.cell().is_some_and(|c| !c.is_outer(i)) {
                let axis = self.axis_mut(i);
                axis.hide_labels = true;
                axis.label.clear();
            }
        }
        self
    }

    /// Names the series, above the chart.
    pub fn legend(&mut self) -> &mut Legend {
        self.legend.get_or_insert_default()
    }

    /// Whether values go across in this chart, and what they are for stands on `y`.
    pub(crate) fn is_sideways(&self) -> bool {
        self.artists
            .iter()
            .any(|a| a.common().is_seen() && a.is_sideways())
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

    /// What a colour bar of artist `i` shows.
    pub(crate) fn colors_of(&self, i: usize, style: &Style) -> Option<Colors<'_>> {
        let artist = self.artists.get(i)?;
        artist.colors(style, &self.look(style, artist.common().series))
    }

    /// All titles as they are in this style. One that was not told where to stand leaves its side to others that were.
    pub(crate) fn titles(&self, style: &Style) -> Vec<Title> {
        let asked: Vec<Align> = self.more_titles.iter().map(|t| t.align).collect();
        let usual = style.title_align;
        let free = [usual, Align::Center, Align::Left, Align::Right];
        let free = free.into_iter().find(|a| !asked.contains(a));
        let first = Title {
            words: self.title.clone(),
            align: self.title_align.or(free).unwrap_or(usual),
            font: self.title_font.clone(),
            gap: self.title_gap,
            look: self.title_look.clone(),
        };
        let all = std::iter::once(first).chain(self.more_titles.iter().cloned());
        let all = all.filter(|t| !t.words.is_empty()).map(|mut t| {
            t.font = t.font.over(&style.fonts.title);
            t.font.weight.get_or_insert(Weight::SemiBold);
            t.look.y = t.look.y.or(style.title_y);
            let size = t.font.points(style.title_size, style);
            t.font.size = Some(FontSize::Points(size));
            t.gap = t.gap.or(style.title_gap);
            t
        });
        all.collect()
    }

    /// The axis in this direction: 0, 1 or 2.
    pub(crate) fn axis(&self, i: usize) -> &Axis {
        [&self.x, &self.y, &self.z][i]
    }

    /// Where the boxes, violins and the like of this chart stand along an axis, each with its name or its number.
    pub(crate) fn group_ticks(&self, axis: usize) -> Vec<(f64, String)> {
        let mut all: Vec<(f64, Option<String>)> = Vec::new();
        let shown = self.artists.iter().filter(|a| a.common().is_seen());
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

    /// Data as numbers, with names put on their axis, and the axis told of dates.
    pub(crate) fn numbers(&mut self, x: Data, y: Data) -> Result<(Vec<f64>, Vec<f64>)> {
        same_length(("x", x.len()), ("y", y.len()))?;
        Ok((self.x.place(x), self.y.place(y)))
    }

    pub(crate) fn heights(&mut self, z: Data, n: usize) -> Result<Vec<f64>> {
        same_length(("x", n), ("z", z.len()))?;
        if !matches!(self.view, View::Orbit(_)) {
            self.view = View::Orbit(Default::default());
        }
        Ok(self.z.place(z))
    }

    /// Makes it a polar chart: `x` is an angle in radians, against the clock from three o'clock, and `y` is how far from the
    /// middle.
    pub fn polar(&mut self) -> &mut Polar {
        if !matches!(self.view, View::Polar(_)) {
            self.view = View::Polar(Polar::default());
        }
        match &mut self.view {
            View::Polar(polar) => polar,
            _ => unreachable!("it was just made one"),
        }
    }

    /// Makes it a chart whose `x` and `y` go through a function of the plane.
    pub fn project(&mut self, projection: Projection) -> &mut Self {
        self.view = View::Flat;
        self.projection = Some(Arc::new(projection));
        self
    }

    /// Makes it a map of the whole earth: `x` is a longitude and `y` a latitude, both in radians.
    pub fn globe(&mut self, globe: Globe) -> &mut Self {
        self.project(Projection::globe(globe));
        self.x.limits = (Some(-PI), Some(PI));
        self.y.limits = (Some(-FRAC_PI_2), Some(FRAC_PI_2));
        self.box_aspect = Some(globe.aspect());
        self
    }

    /// Puts a grid of curves under the chart, and rails along its four sides that say where they are. A grid with fixed ends gives
    /// the chart its shape and its limits, and the rails run along its curved sides.
    pub fn set_curves(&mut self, curves: Curves) -> &mut Self {
        // Another grid in place of the first one leaves the look of the rails.
        let known = self
            .rails
            .take()
            .filter(|r| self.curves.is_some() && r.len() >= 4);
        let mut rails = known.unwrap_or_else(|| Rail::sides().into());
        if let (Extremes::Fixed([a, b]), Ok([x, y])) = (&curves.extremes, curves.limits()) {
            self.x.limits = (Some(x.0), Some(x.1));
            self.y.limits = (Some(y.0), Some(y.1));
            // Left, right, below and above.
            let sides = [(0, a.0), (0, a.1), (1, b.0), (1, b.1)];
            for (rail, (fixed, value)) in rails.iter_mut().zip(sides) {
                rail.course = Course::Curve {
                    fixed,
                    value,
                    ends: (f64::NEG_INFINITY, f64::INFINITY),
                };
            }
        }
        self.rails = Some(rails);
        self.curves = Some(Arc::new(curves));
        self
    }

    /// What the numbers of its data go through to the page, if not that of most charts.
    pub(crate) fn bend(&self) -> Option<Transform> {
        if let (Some(through), Some(over)) = (&self.through, &self.over) {
            return Some(through.by.shared().then(Transform::Data(Some(over.of))));
        }
        self.projection.as_ref().map(|p| p.to_page())
    }

    /// Whether `x` goes across and `y` up, as in most charts, with the usual axes beside it.
    pub(crate) fn is_plain(&self) -> bool {
        self.view == View::Flat && self.projection.is_none() && self.rails.is_none()
    }

    /// Makes `x` and `y` logarithmic.
    pub fn log_log(&mut self) -> &mut Self {
        self.x.scale = Scale::log(10.0);
        self.y.scale = Scale::log(10.0);
        self
    }
}
