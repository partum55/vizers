//! The things in a chart. They hold data and what was asked of their look; what was not asked stays `None` and comes from
//! the style when the chart is drawn.
//!
//! A new kind of chart is a file here: a struct that implements [`Artist`], its setters, and an `impl Axes` with the function
//! that adds it. Nothing else in the core knows what kinds there are.

mod areas;
mod arrows;
mod bar_labels;
mod barbs;
mod bars;
mod bars3;
mod blend;
mod boxes;
mod color_bar;
mod contours;
mod error_bars;
mod events;
mod faces;
mod gone;
mod group;
mod guides;
mod heat;
mod hexes;
mod histograms;
mod line;
mod link;
mod mesh;
mod nest;
mod patch;
mod patches;
mod pie;
mod scale;
mod scatter;
mod segments;
mod shapes;
mod signals;
mod stairs;
mod stems;
mod strands;
mod streams;
mod surface;
mod table;
mod text;
mod violins;

use std::any::Any;
use std::fmt::Debug;
use std::sync::Arc;

pub use areas::Area;
pub use arrows::{ArrowHead, ArrowKey, ArrowUnit, Arrows, KeyGround, KeySide, Length, Pivot};
pub use bar_labels::BarLabels;
pub use barbs::Barbs;
pub use bars::Bars;
pub use bars3::Bars3;
pub use blend::Blend;
pub use boxes::{BoxPart, Boxes, LineLook};
pub use color_bar::{BarOf, BarPlace, ColorBar, Colors, Edge, SharedBar};
pub use contours::{Contours, Levels, LineLabels, Stand, grid_places};
pub use error_bars::ErrorBars;
pub use events::Events;
pub use faces::{Faces, Sides};
use gone::Gone;
pub(crate) use group::{ink_on, on};
pub use guides::{Endless, Guide, Toward};
pub use heat::Heat;
pub use hexes::{Hexes, Reduce};
pub use histograms::{HistKind, HistLook};
pub use line::{Every, Line};
pub use link::{Link, LinkWay};
pub use mesh::Mesh;
pub use nest::{Along, Item, Nest, Pack, Seat as NestSeat};
pub use patch::{DartSizes, Patch};
pub use patches::{ArrowHalf, Patches, Pointer};
pub use pie::{Pie, PieLabels, Shadow, Wedge, WedgeWords};
pub use scale::{Shaded, Shades};
pub use scatter::Scatter;
pub use segments::Segments;
pub use shapes::{ShapeUnit, Shapes};
pub use signals::Reading;
pub use stairs::Stairs;
pub use stems::Stems;
pub use strands::Strands;
pub use streams::Streams;
pub use surface::{Sheet, Surface, Wires};
pub use table::{Table, TableCell, TablePlace};
pub use text::{Across, Ground, Panel, Spot, Text, Up};
pub(crate) use text::{Set, find, on_figure, places, set_in, set_on_figure};
pub use violins::{Side, ViolinPart, Violins};

use crate::axes::Axes;
use crate::effects::Effect;
use crate::error::{Error, Result};
use crate::geom::{Path, Point, Rect};
use crate::hatch::Hatch;
use crate::layout::{Chart, Extent, Limits, Marks};
use crate::scale::Scale;
use crate::scene::Shape;
use crate::sketch::Sketch;
use crate::style::{Look, Style};
use crate::transform::Transform;

/// Something that can be in a chart.
pub trait Artist: Object + Debug + Send + Sync {
    fn common(&self) -> &Common;

    fn common_mut(&mut self) -> &mut Common;

    /// Tells how far the data goes along an axis: 0, 1 or 2. In a flat chart nobody asks for 2.
    fn extent(&self, axis: usize, scope: Scope, extent: &mut Extent);

    /// The points that say how far it goes, for one whose numbers are turned or moved before they are those of the data.
    /// Without them the corners of its box do.
    fn corners(&self) -> Option<Vec<[f64; 2]>> {
        None
    }

    /// Whether it asks for its transform by itself. For all others [`Chart::place`] does what it says.
    fn places_itself(&self) -> bool {
        false
    }

    /// Whether its numbers can mean something other than the data. Some are about the axes of the chart themselves.
    fn is_free(&self) -> bool {
        true
    }

    /// Draws it. [`Chart::place`] says where the data is, in a flat chart and in space.
    fn draw(&self, chart: &Chart, marks: &mut Marks);

    /// What is drawn of one of its shapes besides or in place of it.
    fn effects_on(&self, _shape: &Shape) -> &[Effect] {
        &self.common().effects
    }

    /// Draws a sample of it for a legend into `area`, which is as high as a capital letter.
    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>);

    /// How wide the sample is, for text of this size.
    fn sample_width(&self, text_size: f64) -> f64 {
        0.75 * text_size
    }

    /// Whether the grid should have lines up as well as across.
    fn wants_full_grid(&self) -> bool {
        false
    }

    /// Whether it stands on zero, so that the line under the chart belongs there.
    fn stands_on_zero(&self) -> bool {
        false
    }

    /// Whether its values go across and what they are for stands on `y`, as with bars that lie.
    fn is_sideways(&self) -> bool {
        false
    }

    /// How far its words reach beyond the chart: left, above, right and below. `size` is that of the chart, both in points.
    fn room(&self, _limits: &Limits, _style: &Style, _size: (f64, f64)) -> [f64; 4] {
        [0.0; 4]
    }

    /// Whether it was given a colour. It then takes no look from the style's cycle, and the next artist gets that one.
    fn has_own_color(&self) -> bool {
        false
    }

    /// Where its groups stand along an axis, with their names if they have some. An axis without ticks of its own has marks
    /// there.
    fn group_ticks(&self, _axis: usize) -> Vec<(f64, Option<String>)> {
        Vec::new()
    }

    /// Whether it covers the chart like a picture, so that there is no grid and no line under it.
    fn covers(&self) -> bool {
        false
    }

    /// What a colour bar of it shows, if it draws numbers as colours.
    fn colors(&self, _style: &Style, _look: &Look) -> Option<Colors<'_>> {
        None
    }

    /// The room that it needs under everything that is written below a chart of this width, such as for a table.
    fn below(&self, _style: &Style, _width: f64) -> f64 {
        0.0
    }

    /// The numbers at the ends of its colours, if they come from its data.
    fn shades_end(&self) -> Option<(f64, f64)> {
        None
    }

    /// Takes these ends in place of those of its own data. In an animation all frames get the same, so that a colour is the
    /// same number from the first to the last.
    fn end_shades(&mut self, _ends: (f64, f64)) {}

    /// It on its way to another artist of its kind, with `t` from 0 to 1. `None` if it has no way, and then one fades out and
    /// the other in.
    fn between(
        &self,
        _to: &(dyn Artist + 'static),
        _t: f64,
        _style: &Style,
    ) -> Option<Box<dyn Artist>> {
        None
    }

    /// Whether it says something about the chart and is not its data, such as words or a line at a limit.
    fn is_note(&self) -> bool {
        false
    }

    /// What words that look for a place should not cover, as boxes on the page.
    fn obstacles(&self, _chart: &Chart, _out: &mut Vec<Rect>) {}

    /// The middles of its markers on the page. Words beside one of them are read as its name.
    fn points(&self, _chart: &Chart, _out: &mut Vec<Point>) {}
}

/// What an artist may ask about where it is before anything has a place.
#[derive(Clone, Copy, Debug)]
pub struct Scope<'a> {
    pub style: &'a Style,
    /// Whether the chart is flat, and not in space.
    pub flat: bool,
    /// The scale of the axis that is asked about.
    pub scale: &'a Scale,
    /// The number of the chart that the artist is in.
    pub own: usize,
}

/// What every type that can be copied gets by itself.
pub trait Object {
    fn boxed(&self) -> Box<dyn Artist>;
    fn any(&self) -> &dyn Any;
    fn any_mut(&mut self) -> &mut dyn Any;
}

impl<T: Artist + Clone + 'static> Object for T {
    fn boxed(&self) -> Box<dyn Artist> {
        Box::new(self.clone())
    }

    fn any(&self) -> &dyn Any {
        self
    }

    fn any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl Clone for Box<dyn Artist> {
    fn clone(&self) -> Self {
        (**self).boxed()
    }
}

impl dyn Artist {
    /// This artist as the kind that it is, if it is of that kind.
    pub fn get<T: 'static>(&self) -> Option<&T> {
        self.any().downcast_ref()
    }

    pub fn get_mut<T: 'static>(&mut self) -> Option<&mut T> {
        self.any_mut().downcast_mut()
    }
}

/// What all artists have.
#[derive(Clone, Debug, PartialEq)]
pub struct Common {
    /// The name in the legend. Empty for none, and none is shown of those that start with `_`.
    pub label: String,
    pub alpha: f64,
    /// What is greater is drawn later. Bars are at 1, lines at 2, points at 3.
    pub zorder: f64,
    pub visible: bool,
    /// The place in the style's cycle.
    pub series: usize,
    /// What its numbers mean: those of the data, unless it says something else.
    pub transform: Option<Transform>,
    /// What it is cut off at.
    pub clipping: Clipping,
    /// The layers that are drawn of everything in it, in place of it alone.
    pub effects: Vec<Effect>,
    /// Whether a box of the chart draws it, or a legend, and the chart itself does not: see [`Nest`].
    pub hosted: bool,
    /// An address that it leads to, in an SVG or a PDF.
    pub link: Option<Arc<str>>,
    /// Lines as if drawn by hand.
    pub sketch: Option<Sketch>,
    /// Its name in an SVG, for a script or a style sheet that looks for it there. Empty for none.
    pub id: String,
    /// Numbers of `x` and of `y` that no room is left beyond, if it ends there, as bars stand on the axis.
    pub sticky: [Vec<f64>; 2],
}

/// What an artist is cut off at.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Clipping {
    /// Whether it ends where the chart does. Without an answer words go on, and all else ends.
    pub on: Option<bool>,
    /// A box in place of that of the chart.
    pub within: Option<Region>,
    /// What it has to be inside of as well.
    pub inside: Option<Region>,
}

/// An area by its outline, and what the numbers of that mean.
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    pub outline: Path,
    pub through: Transform,
}

impl Common {
    /// That of something that is not one of the series, and takes no look from the cycle.
    pub fn plain(zorder: f64) -> Self {
        Self {
            label: String::new(),
            alpha: 1.0,
            zorder,
            visible: true,
            series: 0,
            transform: None,
            clipping: Clipping::default(),
            effects: Vec::new(),
            hosted: false,
            link: None,
            sketch: None,
            id: String::new(),
            sticky: [Vec::new(), Vec::new()],
        }
    }

    /// Whether the chart draws it.
    pub fn is_seen(&self) -> bool {
        self.visible && !self.hosted
    }

    /// Takes over all but the place in the order and the series.
    fn like(&mut self, other: &Self) {
        *self = Self {
            zorder: self.zorder,
            ..other.clone()
        };
    }

    pub fn is_named(&self) -> bool {
        self.is_seen() && !self.label.is_empty() && !self.label.starts_with('_')
    }
}

impl Axes {
    /// What a new artist starts with. It takes the next look of the style's cycle, and gives it back if it gets a colour of its
    /// own before the next one comes.
    pub fn common(&mut self, zorder: f64) -> Common {
        self.settle();
        self.common_of_more(zorder)
    }

    /// The same for the second and later artists that one call adds.
    pub(crate) fn common_of_more(&mut self, zorder: f64) -> Common {
        self.next_series += 1;
        Common {
            series: self.next_series - 1,
            ..Common::plain(zorder)
        }
    }

    /// Decides which of the last artists take a look from the cycle. What gets its colour later than this keeps its look.
    pub fn settle(&mut self) {
        let fresh = self.artists.get(self.fresh..).unwrap_or_default();
        let own = fresh.iter().filter(|a| a.has_own_color()).count();
        self.next_series = self.next_series.saturating_sub(own);
        self.fresh = self.artists.len();
    }

    /// Makes the last artist one series with another one: it has the same look, and takes none from the cycle.
    pub fn follow(&mut self, artist: usize) {
        let Some(series) = self.artists.get(artist).map(|a| a.common().series) else {
            return;
        };
        if let Some(last) = self.artists.last_mut() {
            last.common_mut().series = series;
            self.next_series = self.next_series.saturating_sub(1);
            self.fresh = self.artists.len();
        }
    }

    /// Puts an artist into the chart.
    pub fn add<T: Artist + Clone + 'static>(&mut self, artist: T) -> &mut T {
        self.artists.push(Box::new(artist));
        self.artists
            .last_mut()
            .and_then(|a| a.get_mut())
            .expect("it was just added")
    }

    /// Takes an artist out. The numbers of the others stay, so nothing is left in its place.
    pub fn remove(&mut self, i: usize) -> Option<Box<dyn Artist>> {
        let artist = self
            .artists
            .get_mut(i)
            .filter(|a| a.get::<Gone>().is_none())?;
        Some(std::mem::replace(artist, Box::new(Gone::new())))
    }

    /// Whether something was drawn here.
    pub fn has_data(&self) -> bool {
        self.artists.iter().any(|a| a.get::<Gone>().is_none())
    }

    /// The artist with this number, if it is of this kind.
    pub fn artist<T: Artist + 'static>(&mut self, i: usize) -> Option<&mut T> {
        self.artists.get_mut(i)?.get_mut()
    }
}

/// The value for the `i`th of many where there is one for all or one for each.
pub(crate) fn pick<T: Copy>(values: &[T], i: usize) -> Option<T> {
    if values.len() == 1 {
        values.first().copied()
    } else {
        values.get(i).copied()
    }
}

/// The same for patterns, where some may have none.
pub(crate) fn pick_hatch(hatches: &[Option<Hatch>], i: usize) -> Option<&Hatch> {
    match hatches {
        [one] => one.as_ref(),
        each => each.get(i)?.as_ref(),
    }
}

/// Checks that there is one for all or one for each of `n`.
pub(crate) fn one_or_each(what: &str, len: usize, n: usize) -> Result<()> {
    if len <= 1 || len == n {
        return Ok(());
    }
    Err(Error::value(format!(
        "{len} {what} for {n} marks: give one for all or one for each"
    )))
}

pub(crate) fn same_length(a: (&str, usize), b: (&str, usize)) -> Result<()> {
    if a.1 == b.1 {
        return Ok(());
    }
    Err(Error::value(format!(
        "{} has {} values and {} has {}",
        a.0, a.1, b.0, b.1
    )))
}

/// Setters for what all artists have: `common_setters!(Line)`.
macro_rules! common_setters {
    ($t:ty) => {
        impl $t {
            /// The name in the legend.
            pub fn label(&mut self, label: impl Into<String>) -> &mut Self {
                self.common.label = label.into();
                self
            }

            /// How opaque it is, from 0 to 1.
            pub fn alpha(&mut self, alpha: f64) -> &mut Self {
                self.common.alpha = alpha;
                self
            }

            /// What is greater is drawn later.
            pub fn zorder(&mut self, zorder: f64) -> &mut Self {
                self.common.zorder = zorder;
                self
            }

            /// What its numbers mean, in place of those of the data: `line.transform(Transform::axes())`.
            pub fn transform(&mut self, transform: $crate::Transform) -> &mut Self {
                self.common.transform = Some(transform);
                self
            }

            /// Its name in an SVG.
            pub fn id(&mut self, id: impl Into<String>) -> &mut Self {
                self.common.id = id.into();
                self
            }

            /// Whether it ends where the chart does.
            pub fn clip_on(&mut self, on: bool) -> &mut Self {
                self.common.clipping.on = Some(on);
                self
            }
        }
    };
}
pub(crate) use common_setters;
