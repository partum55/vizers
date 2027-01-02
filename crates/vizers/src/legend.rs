//! What a legend says and where it is. How it is laid out is in `layout/legend.rs`.

use crate::artists::Artist;
use crate::axes::Corner;
use crate::color::Color;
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
    /// In how many columns the names stand; by itself one inside a chart, and as many as fit above it.
    pub columns: Option<usize>,
    /// What is named, and how. `None` is everything that has a name.
    pub handles: Option<Vec<Handle>>,
    pub reversed: bool,
    pub title: String,
    pub title_font: Font,
    pub font: Font,
    /// What is under the names. `None` is the colour of the slide, if the legend is inside.
    pub fill: Option<Color>,
    /// How opaque that is.
    pub opacity: Option<f64>,
    /// A thin line around it.
    pub edge: Option<Color>,
    /// Whether it has neither.
    pub bare: bool,
    pub spacing: Spacing,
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
    /// How high they are.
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
