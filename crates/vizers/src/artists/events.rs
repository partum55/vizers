use std::ops::Range;

use super::{Artist, Common, Scope, common_setters, one_or_each, pick};
use crate::axes::Axes;
use crate::color::Paint;
use crate::data::Data;
use crate::error::{Error, Result};
use crate::geom::{Path, Point, Rect};
use crate::layout::{Chart, Extent, Marks};
use crate::scene::{Shape, Stroke};
use crate::style::Dash;

/// A short line at each moment that something happened: one row of a raster of events.
#[derive(Clone, Debug, PartialEq)]
pub struct Events {
    pub at: Vec<f64>,
    /// The middle of the lines on the other axis, and how long they are there.
    pub offset: f64,
    pub length: f64,
    /// Whether the moments are on the `y` axis.
    pub upright: bool,
    pub color: Option<Paint>,
    pub width: Option<f64>,
    pub dash: Dash,
    /// Whether it is one series with the row before, in the same colour.
    follows: bool,
    pub common: Common,
}

common_setters!(Events);

impl Events {
    pub fn color(&mut self, color: impl Into<Paint>) -> &mut Self {
        self.color = Some(color.into());
        self
    }

    fn stroke(&self, chart: &Chart) -> Stroke {
        let width = self.width.unwrap_or(0.55 * chart.style.line_width);
        Stroke {
            dash: self.dash.lengths(width),
            ..Stroke::solid(chart.color(self.color, &self.common), width)
        }
    }
}

impl Axes {
    /// Several rows that are one series: what tells them apart is where they are. Offsets and lengths are one for all rows or one
    /// for each, and a single offset is how far the rows are apart. Gives the numbers of the artists.
    pub fn eventplot_rows(
        &mut self,
        rows: Vec<Vec<f64>>,
        offsets: &[f64],
        lengths: &[f64],
    ) -> Result<Range<usize>> {
        one_or_each("offsets", offsets.len(), rows.len())?;
        one_or_each("lengths", lengths.len(), rows.len())?;
        let (first, count) = (self.artists.len(), rows.len());
        for (i, at) in rows.into_iter().enumerate() {
            let length = pick(lengths, i).unwrap_or(1.0);
            let offset = match offsets {
                [] => i as f64,
                [step] if count > 1 => i as f64 * step,
                _ => offsets[i],
            };
            let series = self.artists.last().map(|a| a.common().series);
            let common = self.common_of_more(2.0);
            let row = self.add_events(at, offset, length, common);
            if let Some(series) = series.filter(|_| i > 0) {
                row.common.series = series;
                row.follows = true;
            }
        }
        Ok(first..first + count)
    }

    /// A row of lines at these places along `x`, each from `offset - length / 2` to `offset + length / 2`.
    pub fn eventplot(
        &mut self,
        at: impl Into<Data>,
        offset: f64,
        length: f64,
    ) -> Result<&mut Events> {
        let Data::Numbers(at) = at.into() else {
            return Err(Error::value("events are at numbers, not names"));
        };
        let common = self.common(2.0);
        Ok(self.add_events(at, offset, length, common))
    }

    fn add_events(
        &mut self,
        at: Vec<f64>,
        offset: f64,
        length: f64,
        common: Common,
    ) -> &mut Events {
        let (color, width, dash) = Default::default();
        self.add(Events {
            at,
            offset,
            length,
            upright: false,
            color,
            width,
            dash,
            follows: false,
            common,
        })
    }
}

impl Artist for Events {
    fn common(&self) -> &Common {
        &self.common
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.common
    }

    fn has_own_color(&self) -> bool {
        self.color.is_some() || self.follows
    }

    fn extent(&self, axis: usize, _: Scope, extent: &mut Extent) {
        if axis == usize::from(self.upright) {
            self.at.iter().for_each(|&v| extent.add(v));
            extent.margin(0.02);
        } else if axis < 2 {
            extent.add_whole(self.offset);
            // Half a row of room around the first and the last.
            extent.reach(self.offset - self.length);
            extent.reach(self.offset + self.length);
        } else {
            extent.add(0.0);
        }
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        if self.dash == Dash::None {
            return;
        }
        let half = self.length / 2.0;
        let turn = |at: f64, across: f64| {
            if self.upright {
                [across, at]
            } else {
                [at, across]
            }
        };
        let (mut path, mut ends) = (Path::new(), Vec::new());
        for &at in &self.at {
            let pair = [turn(at, self.offset - half), turn(at, self.offset + half)];
            let place = |[x, y]: [f64; 2]| chart.place([x, y, 0.0], 0.0).map(|p| p.0);
            if let [Some(a), Some(b)] = pair.map(place) {
                path.extend(Path::segment(a, b));
                ends.extend(pair);
            }
        }
        let shape = Shape {
            clip: chart.clip(ends.into_iter()),
            ..Shape::stroked(path, self.stroke(chart))
        };
        marks.push(self.common.zorder, shape);
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let mut path = Path::new();
        for part in [0.2, 0.5, 0.8] {
            let x = area.x + part * area.w;
            path.extend(Path::segment(
                Point::new(x, area.y),
                Point::new(x, area.bottom()),
            ));
        }
        out.push(Shape::stroked(path, self.stroke(chart)));
    }
}
