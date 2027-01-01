//! What boxes, violins and other marks for groups of data share.

use super::{Artist, pick};
use crate::color::Color;
use crate::error::{Error, Result};
use crate::geom::Point;
use crate::layout::{Chart, Extent, Place};
use crate::scene::Stroke;
use crate::style::Style;

/// Marks that each stand for a group, side by side: `at` are their places, on `y` if they lie.
pub(super) struct Row<'a> {
    pub at: &'a [f64],
    pub sideways: bool,
}

impl Row<'_> {
    /// The least distance between two marks.
    pub fn step(&self) -> f64 {
        let mut at: Vec<f64> = self.at.iter().copied().filter(|v| v.is_finite()).collect();
        at.sort_by(f64::total_cmp);
        let steps = at.windows(2).map(|w| w[1] - w[0]).filter(|d| *d > 0.0);
        steps.reduce(f64::min).unwrap_or(1.0)
    }

    /// The marks at an axis: the places of the groups with their names, if this is the axis that they stand on.
    pub fn ticks(&self, axis: usize, names: &[String]) -> Vec<(f64, Option<String>)> {
        let at = self.at.iter().enumerate().filter(|_| axis == self.axis());
        at.map(|(i, at)| (*at, names.get(i).cloned())).collect()
    }

    /// The axis that the marks stand on.
    pub fn axis(&self) -> usize {
        usize::from(self.sideways)
    }

    /// Room for the marks along their axis: half a step beside the first and the last.
    pub fn extent(&self, extent: &mut Extent) {
        let half = self.step() / 2.0;
        for v in self.at {
            extent.add_whole(*v);
            extent.reach(v - half);
            extent.reach(v + half);
        }
        extent.room_for_names();
    }

    /// Where a value of a mark is on the page, `along` from the start of its axis.
    pub fn place(&self, chart: &Chart, along: f64, value: f64, zorder: f64) -> Option<Place> {
        let [x, y] = self.turn(along, value);
        chart.place([x, y, 0.0], zorder)
    }

    /// `x` and `y` of a value of a mark.
    pub fn turn(&self, along: f64, value: f64) -> [f64; 2] {
        if self.sideways {
            [value, along]
        } else {
            [along, value]
        }
    }

    /// The same for many, without what has no place.
    pub fn points(&self, chart: &Chart, line: &[[f64; 2]]) -> Vec<Point> {
        let place = |p: &[f64; 2]| self.place(chart, p[0], p[1], 0.0).map(|p| p.0);
        line.iter().filter_map(place).collect()
    }
}

pub(super) fn one_for_each_group(labels: usize, groups: usize) -> Result<()> {
    if labels == groups {
        return Ok(());
    }
    Err(Error::value(format!("{labels} labels for {groups} groups")))
}

/// The share of light that a colour gives back, and how far two of them are apart, as WCAG counts both.
fn contrast(a: Color, b: Color) -> f64 {
    let light = |c: Color| {
        let part = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(c.r) + 0.7152 * part(c.g) + 0.0722 * part(c.b)
    };
    let (a, b) = (light(a) + 0.05, light(b) + 0.05);
    a.max(b) / a.min(b)
}

/// A colour as it looks on the slide.
fn seen(area: Color, style: &Style) -> Color {
    let (paper, a) = (style.paper, f64::from(area.a) / 255.0);
    let mix = |c: u8, p: u8| (f64::from(c) * a + f64::from(p) * (1.0 - a)).round() as u8;
    Color {
        r: mix(area.r, paper.r),
        g: mix(area.g, paper.g),
        b: mix(area.b, paper.b),
        a: 255,
    }
}

/// The colour for what is drawn on an area of this colour: that of the slide where it can be seen, else the ink.
pub(crate) fn on(chart: &Chart, area: Color) -> Color {
    let style = chart.style;
    if contrast(seen(area, style), style.paper) >= 2.7 {
        style.paper
    } else {
        style.ink
    }
}

/// The colour for words on a ground that they brought themselves: the ink, unless it can't be read there.
pub(crate) fn ink_on(ground: Color, style: &Style) -> Color {
    let ground = seen(ground, style);
    let (ink, paper) = (contrast(ground, style.ink), contrast(ground, style.paper));
    if ink >= 3.0 || ink >= paper {
        style.ink
    } else {
        style.paper
    }
}

/// How many artists of this kind hold, so that bands have a cycle of their own.
pub(super) fn count<T: Artist + 'static>(
    artists: &[Box<dyn Artist>],
    which: impl Fn(&T) -> bool,
) -> usize {
    let kind = artists.iter().filter_map(|a| a.get::<T>());
    kind.filter(|a| which(a)).count()
}

/// The line around the `i`th mark, if it has one.
pub(super) fn edge(
    edges: &[Option<Color>],
    i: usize,
    width: Option<f64>,
    alpha: f64,
) -> Option<Stroke> {
    let color = pick(edges, i).flatten()?;
    Some(Stroke {
        round: true,
        ..Stroke::solid(color.fade(alpha), width.unwrap_or(1.2))
    })
}
