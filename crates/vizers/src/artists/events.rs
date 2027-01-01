use super::{Artist, Common, Scope, common_setters};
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
        let (color, width, dash) = Default::default();
        Ok(self.add(Events {
            at,
            offset,
            length,
            upright: false,
            color,
            width,
            dash,
            common,
        }))
    }
}

impl Artist for Events {
    fn common(&self) -> &Common {
        &self.common
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.common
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
