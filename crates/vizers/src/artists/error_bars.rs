use super::{Artist, Bars, Common, Line, Scope, one_or_each, pick};
use crate::axes::Axes;
use crate::color::Paint;
use crate::data::Data;
use crate::error::{Error, Result};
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
    /// Whether the bars have the colour of words, as on the bars of a chart.
    pub ink: bool,
    /// Of the bars, in points.
    pub width: Option<f64>,
    /// How far the line at each end of a bar goes to both sides, in points.
    pub cap: f64,
    /// Of those lines, if not that of the bars.
    pub cap_width: Option<f64>,
    pub dash: Dash,
    /// The points that are only a limit: the value is at least that much (lower) or at most (upper), along `x` and along `y`.
    /// Such a bar goes one way and ends in an arrow. Empty for none, one for all or one for each.
    pub lower: [Vec<bool>; 2],
    pub upper: [Vec<bool>; 2],
    /// The bars are drawn at the first number and then at every one after as many as the second.
    pub every: (usize, usize),
    /// Whether the bars cover the line.
    pub above: bool,
    sideways: bool,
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
        let color = match self.color {
            None if self.ink => chart.style.ink.fade(self.line.common.alpha),
            color => chart.color(color.or(self.line.color), &self.line.common),
        };
        let width = self.width.unwrap_or(0.65 * chart.style.line_width);
        Stroke {
            dash: self.dash.lengths(width),
            ..Stroke::solid(color, width)
        }
    }

    fn draw_bars(&self, chart: &Chart, marks: &mut Marks) {
        let (x, y) = (&self.line.x, &self.line.y);
        let key = self.line.common.zorder;
        let (first, every) = (self.every.0, self.every.1.max(1));
        let (mut path, mut caps, mut tips) = (Path::new(), Path::new(), Path::new());
        let mut ends = Vec::new();
        for (axis, bars) in self.ends.iter().enumerate() {
            let Some(bars) = bars else { continue };
            for i in (first..bars.len()).step_by(every) {
                let at = |v: f64| if axis == 0 { [v, y[i]] } else { [x[i], v] };
                let middle = if axis == 0 { x[i] } else { y[i] };
                let has = |limits: &[Vec<bool>; 2]| pick(&limits[axis], i).unwrap_or(false);
                let (lower, upper) = (has(&self.lower), has(&self.upper));
                let low = if lower && !upper { middle } else { bars[i].0 };
                let high = if upper && !lower { middle } else { bars[i].1 };
                let (from, to) = (at(low), at(high));
                let place = |p: [f64; 2]| chart.place([p[0], p[1], 0.0], key).map(|p| p.0);
                let (Some(a), Some(b)) = (place(from), place(to)) else {
                    continue;
                };
                ends.extend([from, to]);
                path.extend(Path::segment(a, b));
                let long = (b.x - a.x).hypot(b.y - a.y);
                let mut tip = |from: Point, to: Point| {
                    // An arrow, no longer than its bar.
                    let size = self.cap.max(3.5).min(long / 1.2);
                    let (ux, uy) = ((to.x - from.x) / long, (to.y - from.y) / long);
                    let at = |back: f64, side: f64| {
                        Point::new(to.x - back * ux - side * uy, to.y - back * uy + side * ux)
                    };
                    let corners = [at(0.0, 0.0), at(1.3 * size, size), at(1.3 * size, -size)];
                    tips.extend(Path::polygon(&corners));
                };
                if (lower || upper) && long > 0.0 {
                    if lower {
                        tip(a, b);
                    }
                    if upper {
                        tip(b, a);
                    }
                    continue;
                }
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
                        caps.extend(Path::segment(
                            Point::new(p.x - dx, p.y - dy),
                            Point::new(p.x + dx, p.y + dy),
                        ));
                    }
                }
            }
        }
        let clip = chart.clip(ends.into_iter());
        let bars = self.stroke(chart);
        let cap = Stroke::solid(bars.color, self.cap_width.unwrap_or(bars.width));
        let fill = bars.color;
        if self.ink {
            // Seen on bars that are as dark as it is.
            let halo = |stroke: &Stroke| {
                Stroke::solid(chart.style.paper, stroke.width + 2.0 * chart.style.halo)
            };
            for (path, stroke) in [(&path, &bars), (&caps, &cap)] {
                let under = Shape::stroked(path.clone(), halo(stroke));
                marks.push(
                    key,
                    Shape {
                        clip: clip.clone(),
                        ..under
                    },
                );
            }
        }
        if self.dash != Dash::None {
            let bars = Shape::stroked(path, bars);
            marks.push(
                key,
                Shape {
                    clip: clip.clone(),
                    ..bars
                },
            );
        }
        for shape in [Shape::stroked(caps, cap), Shape::filled(tips, fill)] {
            marks.push(
                key,
                Shape {
                    clip: clip.clone(),
                    ..shape
                },
            );
        }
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
            ink: false,
            width: None,
            cap: 0.0,
            cap_width: None,
            dash: Dash::Solid,
            lower: Default::default(),
            upper: Default::default(),
            every: (0, 1),
            above: false,
            sideways: false,
        }))
    }
}

impl Axes {
    /// How uncertain the bars with this number among the artists are, down and up from where each ends: one for all or one for
    /// each. What is written at their ends moves beyond that.
    pub fn bar_errors(&mut self, bars: usize, down: &[f64], up: &[f64]) -> Result<&mut ErrorBars> {
        let found = self.artist::<Bars>(bars);
        let found = found.ok_or_else(|| Error::value("these are no bars"))?;
        let n = found.x.len();
        let ends: Vec<f64> = (0..n).map(|i| found.end(i)).collect();
        let at: Vec<f64> = (0..n).map(|i| found.middle(i)).collect();
        one_or_each("errors", down.len().max(up.len()), n)?;
        let beyond = |i: usize| {
            let errors = if found.height[i] < 0.0 { down } else { up };
            pick(errors, i).filter(|e| e.is_finite()).unwrap_or(0.0)
        };
        found.beyond = (0..n).map(beyond).collect();
        let sideways = found.sideways;
        let errors = if sideways {
            self.errorbar(ends, at)?.x_errors(down, up)?
        } else {
            self.errorbar(at, ends)?.y_errors(down, up)?
        };
        errors.ink = true;
        // A colour of its own, so that it takes none from the cycle. It is not seen.
        errors.line.color(Paint::Cycle(0)).dash(Dash::None);
        errors.line.common.zorder = 2.5;
        errors.sideways = sideways;
        Ok(errors)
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
        self.ends[0].is_some() && !self.ink
    }

    fn is_sideways(&self) -> bool {
        self.sideways
    }
}
