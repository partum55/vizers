use super::{Artist, Common, Line, Scope, one_or_each};
use crate::axes::Axes;
use crate::color::Paint;
use crate::data::Data;
use crate::error::Result;
use crate::geom::{Path, Point, Rect};
use crate::layout::{Chart, Extent, Marks};
use crate::scene::{Shape, Stroke};
use crate::stat::error_ends;
use crate::style::Dash;

/// A line or points with the uncertainty of each.
#[derive(Clone, Debug, PartialEq)]
pub struct ErrorBars {
    /// The line and its markers. Its look is set here: `bars.line.marker(Marker::Circle).dash(Dash::None)`.
    pub line: Line,
    /// Where the bars along `x` and along `y` begin and end.
    ends: [Option<Vec<(f64, f64)>>; 2],
    /// Of the bars; that of the line unless given.
    pub color: Option<Paint>,
    /// Of the bars, in points.
    pub width: Option<f64>,
    /// How far the line at each end of a bar goes to both sides, in points.
    pub cap: f64,
    /// The bars are drawn at the first number and then at every one after as many as the second.
    pub every: (usize, usize),
    /// Whether the bars cover the line.
    pub above: bool,
}

impl ErrorBars {
    pub fn label(&mut self, label: impl Into<String>) -> &mut Self {
        self.line.label(label);
        self
    }

    /// Errors along `y`, down and up: one for all points or one for each. NaN is a point without one.
    pub fn y_errors(&mut self, down: &[f64], up: &[f64]) -> Result<&mut Self> {
        one_or_each("errors", down.len().max(up.len()), self.line.y.len())?;
        self.ends[1] = Some(error_ends(&self.line.y, down, up)?);
        Ok(self)
    }

    /// Errors along `x`, to the left and to the right.
    pub fn x_errors(&mut self, left: &[f64], right: &[f64]) -> Result<&mut Self> {
        one_or_each("errors", left.len().max(right.len()), self.line.x.len())?;
        self.ends[0] = Some(error_ends(&self.line.x, left, right)?);
        Ok(self)
    }

    /// How far the line at each end of a bar goes to both sides, in points.
    pub fn cap(&mut self, cap: f64) -> &mut Self {
        self.cap = cap;
        self
    }

    fn stroke(&self, chart: &Chart) -> Stroke {
        let color = chart.color(self.color.or(self.line.color), &self.line.common);
        Stroke::solid(color, self.width.unwrap_or(0.65 * chart.style.line_width))
    }

    fn draw_bars(&self, chart: &Chart, marks: &mut Marks) {
        let (x, y) = (&self.line.x, &self.line.y);
        let key = self.line.common.zorder;
        let (first, every) = (self.every.0, self.every.1.max(1));
        let mut path = Path::new();
        let mut ends = Vec::new();
        for (axis, bars) in self.ends.iter().enumerate() {
            let Some(bars) = bars else { continue };
            for i in (first..bars.len()).step_by(every) {
                let at = |v: f64| if axis == 0 { [v, y[i]] } else { [x[i], v] };
                let (from, to) = (at(bars[i].0), at(bars[i].1));
                let place = |p: [f64; 2]| chart.place([p[0], p[1], 0.0], key).map(|p| p.0);
                let (Some(a), Some(b)) = (place(from), place(to)) else {
                    continue;
                };
                ends.extend([from, to]);
                path.extend(Path::segment(a, b));
                if self.cap > 0.0 {
                    let long = (b.x - a.x).hypot(b.y - a.y);
                    let (dx, dy) = if chart.space.is_round() && long > 0.0 {
                        let by = self.cap / long;
                        ((a.y - b.y) * by, (b.x - a.x) * by)
                    } else if axis == 0 {
                        (0.0, self.cap)
                    } else {
                        (self.cap, 0.0)
                    };
                    for p in [a, b] {
                        path.extend(Path::segment(
                            Point::new(p.x - dx, p.y - dy),
                            Point::new(p.x + dx, p.y + dy),
                        ));
                    }
                }
            }
        }
        marks.push(
            key,
            Shape {
                clip: chart.clip(ends.into_iter()),
                ..Shape::stroked(path, self.stroke(chart))
            },
        );
    }
}

impl Axes {
    /// A line with error bars, which [`ErrorBars::y_errors`] and [`ErrorBars::x_errors`] give.
    pub fn errorbar(&mut self, x: impl Into<Data>, y: impl Into<Data>) -> Result<&mut ErrorBars> {
        let line = self.plot(x, y)?.clone();
        self.artists.pop();
        Ok(self.add(ErrorBars {
            line,
            ends: [None, None],
            color: None,
            width: None,
            cap: 0.0,
            every: (0, 1),
            above: false,
        }))
    }
}

impl Artist for ErrorBars {
    fn common(&self) -> &Common {
        &self.line.common
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.line.common
    }

    fn has_own_color(&self) -> bool {
        self.line.color.is_some()
    }

    fn extent(&self, axis: usize, scope: Scope, extent: &mut Extent) {
        self.line.extent(axis, scope, extent);
        if let Some(Some(ends)) = self.ends.get(axis) {
            ends.iter().for_each(|e| {
                extent.reach(e.0);
                extent.reach(e.1);
            });
        }
        // Room for the marks at the edge of the chart.
        extent.margin(0.05);
        extent.room_for_names();
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        if self.above {
            self.line.draw(chart, marks);
        }
        self.draw_bars(chart, marks);
        if !self.above {
            self.line.draw(chart, marks);
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let (x, more) = (area.x + area.w / 2.0, 0.15 * area.h);
        let bar = Path::segment(
            Point::new(x, area.y - more),
            Point::new(x, area.bottom() + more),
        );
        out.push(Shape::stroked(bar, self.stroke(chart)));
        self.line.sample(chart, area, out);
    }

    fn sample_width(&self, text_size: f64) -> f64 {
        if self.line.dash == Some(Dash::None) {
            0.75 * text_size
        } else {
            self.line.sample_width(text_size)
        }
    }

    fn wants_full_grid(&self) -> bool {
        self.ends[0].is_some()
    }
}
