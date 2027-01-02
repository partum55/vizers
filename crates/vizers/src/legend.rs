//! What a legend says and where it is. How it is laid out is in `layout/legend.rs`.

use crate::artists::{Artist, Edge};
use crate::axes::Corner;
use crate::color::{Color, Paint};
use crate::effects::Effect;
use crate::font::Font;

/// The names of the series.
#[derive(Clone, Debug, Default)]
pub struct Legend {
    /// The corner of the chart that it is in. `None` is above the chart, where it covers nothing.
    pub inside: Option<Corner>,
    /// Where that corner of the legend goes, in parts of the chart: across and up from its left lower corner. Beyond 0 and 1
    /// it is outside, and has room made for it.
    pub anchor: Option<[f64; 2]>,
    /// What is drawn of its frame besides or in place of it.
    pub effects: Vec<Effect>,
    /// In a legend of a whole figure, the side where it has room of its own. Without one it has that above the charts, and
    /// beside them if `inside` is the middle of a side.
    pub outside: Option<Edge>,
    /// In how many columns the names stand; by itself one inside a chart, and as many as fit above it.
    pub columns: Option<usize>,
    /// What is named, and how. `None` is everything that has a name.
    pub handles: Option<Vec<Handle>>,
    pub reversed: bool,
    pub title: String,
    pub title_font: Font,
    pub font: Font,
    /// A colour for each name, in their order, where they are not all alike.
    pub colors: Vec<Paint>,
    /// What is under the names. `None` is the colour of the slide, if the legend is inside.
    pub fill: Option<Color>,
    /// How opaque that is.
    pub opacity: Option<f64>,
    /// A thin line around it.
    pub edge: Option<Color>,
    /// Whether it has neither.
    pub bare: bool,
    /// What its frame throws on the chart.
    pub shadow: Option<Dropped>,
    /// Where it is among the artists of its chart, if it is inside: over those with less. `None` is over all.
    pub zorder: Option<f64>,
    pub spacing: Spacing,
}

/// The shadow of a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dropped {
    pub color: Option<Paint>,
    /// How dense it is, from 0 to 1.
    pub alpha: f64,
    /// Points that it is moved by, to the right and up.
    pub by: [f64; 2],
}

impl Default for Dropped {
    fn default() -> Self {
        Self {
            color: None,
            alpha: 0.25,
            by: [1.5, -1.5],
        }
    }
}

/// Lengths in a legend, in sizes of its text. What is `None` is as the style has it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spacing {
    /// Between two rows.
    pub rows: Option<f64>,
    /// Between two columns.
    pub columns: Option<f64>,
    /// How long the samples are.
    pub sample: Option<f64>,
    /// How high they are; `None` is as high as a capital letter.
    pub high: Option<f64>,
    /// Between a sample and its name.
    pub beside: Option<f64>,
    /// Around all of it.
    pub around: Option<f64>,
}

/// One line of a legend.
#[derive(Clone, Debug)]
pub struct Handle {
    pub label: String,
    pub sample: Sample,
}

/// What stands beside a name.
#[derive(Clone, Debug)]
pub enum Sample {
    /// The artist with this number.
    Artist(usize),
    /// The one with the second number, of the axes with the first. For a legend of the whole figure.
    Of(usize, usize),
    /// Something that is not in a chart.
    Own(Box<dyn Artist>),
    /// Several in one place. It is parted into so many pieces with `apart` sizes of the text between them, and they stand in
    /// those in turn: with one piece they lie over each other.
    Several {
        samples: Vec<Sample>,
        pieces: usize,
        apart: f64,
    },
    /// Artists of the axes with this number, drawn in points from the left lower corner of the place for the sample.
    Sheet(usize, Vec<usize>),
}
