//! Lines and bands that go from side to side of a chart and say something of the data: a limit, a mean, a time of the day.

use super::{Artist, Common, Scope, common_setters};
use crate::axes::Axes;
use crate::color::{Color, Paint};
use crate::error::{Error, Result};
use crate::geom::{Path, Point, Rect};
use crate::hatch::Hatch;
use crate::layout::{Chart, Extent, Marks};
use crate::scale::Scale;
use crate::scene::{Clip, Shape, Stroke};
use crate::style::{Dash, Style};
use crate::tween::mix;

/// A line, or a band between two values, across the whole chart.
#[derive(Clone, Debug, PartialEq)]
pub struct Guide {
    /// Whether it goes up, at a value of `x`.
    pub upright: bool,
    pub from: f64,
    /// The other side of a band.
    pub to: Option<f64>,
    /// Where it begins and ends, in parts of the chart.
    pub part: [f64; 2],
    /// Of the line, or of the area of a band.
    pub color: Option<Paint>,
    /// Of the line, or of the one around a band, in points.
    pub width: Option<f64>,
    pub dash: Option<Dash>,
    /// Around a band.
    pub edge: Option<Color>,
    pub hatch: Option<Hatch>,
    pub common: Common,
}

common_setters!(Guide);

/// A line without ends.
#[derive(Clone, Debug, PartialEq)]
pub struct Endless {
    pub through: [f64; 2],
    pub way: Toward,
    pub color: Option<Paint>,
    pub width: Option<f64>,
    pub dash: Option<Dash>,
    pub common: Common,
}

common_setters!(Endless);

/// Where a line without ends goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Toward {
    /// Through a second point.
    Point([f64; 2]),
    /// So much up for each step across.
    Slope(f64),
}

/// How wide a guide is, of the lines of the style: it says something of the data and is not the data.
const THIN: f64 = 0.55;

fn stroke(
    chart: &Chart,
    color: Option<Paint>,
    width: Option<f64>,
    dash: Option<&Dash>,
    common: &Common,
) -> Option<Stroke> {
    let width = width.unwrap_or(THIN * chart.style.line_width);
    let color = match color {
        Some(_) => chart.color(color, common),
        None => chart.style.muted.fade(common.alpha),
    };
    let dash = dash.cloned().unwrap_or_default();
    (dash != Dash::None && width > 0.0).then(|| Stroke {
        dash: dash.lengths(width),
        ..Stroke::solid(color, width)
    })
}

fn sample_line(stroke: Option<Stroke>, area: Rect, out: &mut Vec<Shape>) {
    let y = area.y + area.h / 2.0;
    let path = Path::segment(Point::new(area.x, y), Point::new(area.right(), y));
    out.extend(stroke.map(|s| Shape::stroked(path, s)));
}

/// How opaque a band is that nobody gave a colour.
const BAND: f64 = 0.16;

impl Guide {
    fn new(upright: bool, from: f64, to: Option<f64>) -> Self {
        let (color, width, dash, edge, hatch) = Default::default();
        Self {
            upright,
            from,
            to,
            part: [0.0, 1.0],
            color,
            width,
            dash,
            edge,
            hatch,
            // Under the lines of the data, and a band under everything.
            common: Common::plain(if to.is_some() { 0.5 } else { 1.9 }),
        }
    }

    pub fn color(&mut self, color: impl Into<Paint>) -> &mut Self {
        self.color = Some(color.into());
        self
    }

    /// Of the line, in points.
    pub fn width(&mut self, width: f64) -> &mut Self {
        self.width = Some(width);
        self
    }

    pub fn dash(&mut self, dash: Dash) -> &mut Self {
        self.dash = Some(dash);
        self
    }

    /// From where to where it goes, in parts of the chart.
    pub fn part(&mut self, from: f64, to: f64) -> &mut Self {
        self.part = [from, to];
        self
    }

    pub fn hatch(&mut self, hatch: Hatch) -> &mut Self {
        self.hatch = Some(hatch);
        self
    }

    fn fill(&self, chart: &Chart) -> Color {
        match self.color {
            Some(_) => chart.area_color(self.color, &self.common),
            None => chart.style.muted.fade(BAND * self.common.alpha),
        }
    }

    fn around(&self) -> Option<Stroke> {
        let width = self.width.unwrap_or(1.0);
        let dash = self.dash.clone().unwrap_or_default();
        let edge = self.edge.filter(|_| width > 0.0)?;
        Some(Stroke {
            dash: dash.lengths(width),
            ..Stroke::solid(edge.fade(self.common.alpha), width)
        })
    }
}

impl Endless {
    pub fn color(&mut self, color: impl Into<Paint>) -> &mut Self {
        self.color = Some(color.into());
        self
    }

    pub fn width(&mut self, width: f64) -> &mut Self {
        self.width = Some(width);
        self
    }

    pub fn dash(&mut self, dash: Dash) -> &mut Self {
        self.dash = Some(dash);
        self
    }
}

impl Axes {
    /// A line across the whole chart at a value of `y`.
    pub fn axhline(&mut self, y: f64) -> &mut Guide {
        self.add(Guide::new(false, y, None))
    }

    /// A line up the whole chart at a value of `x`.
    pub fn axvline(&mut self, x: f64) -> &mut Guide {
        self.add(Guide::new(true, x, None))
    }

    /// A band across the whole chart between two values of `y`.
    pub fn axhspan(&mut self, low: f64, high: f64) -> &mut Guide {
        self.add(Guide::new(false, low, Some(high)))
    }

    /// A band up the whole chart between two values of `x`.
    pub fn axvspan(&mut self, left: f64, right: f64) -> &mut Guide {
        self.add(Guide::new(true, left, Some(right)))
    }

    /// A line without ends through a point of the data.
    pub fn axline(&mut self, through: [f64; 2], way: Toward) -> Result<&mut Endless> {
        if way == Toward::Point(through) {
            return Err(Error::value(
                "a line goes through two points that are not the same",
            ));
        }
        let (color, width, dash) = Default::default();
        Ok(self.add(Endless {
            through,
            way,
            color,
            width,
            dash,
            common: Common::plain(1.9),
        }))
    }
}

impl Artist for Guide {
    fn is_free(&self) -> bool {
        false
    }

    fn common(&self) -> &Common {
        &self.common
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.common
    }

    fn extent(&self, axis: usize, _: Scope, extent: &mut Extent) {
        if axis == usize::from(!self.upright) {
            extent.reach(self.from);
            self.to.into_iter().for_each(|v| extent.reach(v));
        } else if axis == 2 {
            extent.reach(0.0);
        }
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let axis = usize::from(!self.upright);
        let (r, key) = (chart.rect, self.common.zorder);
        // In the middle of the other axis, whatever that is.
        let along = |v: f64| {
            let unit = chart.limits.unit(axis, v);
            if self.upright {
                r.x + unit * r.w
            } else {
                r.bottom() - unit * r.h
            }
        };
        let corner = |at: f64, part: f64| {
            if self.upright {
                Point::new(at, r.bottom() - part * r.h)
            } else {
                Point::new(r.x + part * r.w, at)
            }
        };
        let Some(to) = self.to else {
            if chart.limits.holds(axis, self.from) {
                if let Some(disc) = &chart.space.disc {
                    let (unit, [from, to]) = (chart.limits.unit(axis, self.from), self.part);
                    let path = if self.upright {
                        Path::segment(disc.at(unit, from), disc.at(unit, to))
                    } else {
                        disc.arc(from, to, unit)
                    };
                    let line = stroke(
                        chart,
                        self.color,
                        self.width,
                        self.dash.as_ref(),
                        &self.common,
                    );
                    line.into_iter()
                        .for_each(|s| marks.push(key, Shape::stroked(path.clone(), s)));
                    return;
                }
                let path = if chart.is_bent() {
                    chart.line_across(axis, self.from, self.part)
                } else {
                    let at = along(self.from);
                    Path::segment(corner(at, self.part[0]), corner(at, self.part[1]))
                };
                let stroke = stroke(
                    chart,
                    self.color,
                    self.width,
                    self.dash.as_ref(),
                    &self.common,
                );
                // A slanted line can leave the chart at another side.
                let clip = chart.is_bent().then(|| chart.whole_clip());
                if let Some(stroke) = stroke {
                    let line = Shape::stroked(path, stroke);
                    marks.push(key, Shape { clip, ..line });
                }
            }
            return;
        };
        if chart.is_bent() {
            // A part of a circle, or a ring.
            let parts = self.part.map(|p| chart.limits.value(1 - axis, p));
            let corner = |v: f64, part: f64| if self.upright { [v, part] } else { [part, v] };
            let corners = [
                corner(self.from, parts[0]),
                corner(self.from, parts[1]),
                corner(to, parts[1]),
                corner(to, parts[0]),
            ];
            if let Some(path) = chart.outline(&corners) {
                let clip = chart.clip(corners.into_iter());
                let (fill, hatch) = (self.fill(chart), self.hatch.as_ref());
                marks.area(key, &path, fill, self.around(), hatch, clip, chart);
            }
            return;
        }
        let (a, b) = (along(self.from), along(to));
        if !a.is_finite() || !b.is_finite() {
            return;
        }
        // As far as it can be seen: one that is open to infinity would be too large to draw.
        let (lo, hi) = if self.upright {
            (r.x, r.right())
        } else {
            (r.y, r.bottom())
        };
        let (a, b) = (a.clamp(lo - 10.0, hi + 10.0), b.clamp(lo - 10.0, hi + 10.0));
        let area = Rect::from_corners(corner(a, self.part[0]), corner(b, self.part[1]));
        let inside = |v: f64| chart.limits.holds(axis, v);
        let clip = (!(inside(self.from) && inside(to))).then_some(Clip::Rect(r));
        let (path, fill) = (Path::rect(area), self.fill(chart));
        marks.area(
            key,
            &path,
            fill,
            self.around(),
            self.hatch.as_ref(),
            clip,
            chart,
        );
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        if self.to.is_some() {
            let fill = self.fill(chart);
            return chart.sample_area(area, fill, self.around(), self.hatch.as_ref(), out);
        }
        let stroke = stroke(
            chart,
            self.color,
            self.width,
            self.dash.as_ref(),
            &self.common,
        );
        sample_line(stroke, area, out);
    }

    fn sample_width(&self, text_size: f64) -> f64 {
        if self.to.is_some() {
            0.75 * text_size
        } else {
            1.5 * text_size
        }
    }

    fn is_note(&self) -> bool {
        true
    }

    fn between(&self, to: &(dyn Artist + 'static), t: f64, _: &Style) -> Option<Box<dyn Artist>> {
        let to: &Self = to.get()?;
        if to.upright != self.upright || to.to.is_some() != self.to.is_some() {
            return None;
        }
        let mut now = if t < 0.5 { self.clone() } else { to.clone() };
        now.from = mix(self.from, to.from, t);
        now.to = self.to.zip(to.to).map(|(a, b)| mix(a, b, t));
        now.common.alpha = mix(self.common.alpha, to.common.alpha, t);
        Some(Box::new(now))
    }
}

impl Artist for Endless {
    fn common(&self) -> &Common {
        &self.common
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.common
    }

    fn extent(&self, axis: usize, _: Scope, extent: &mut Extent) {
        // The points that it goes through are seen.
        let points = match self.way {
            Toward::Point(p) => vec![self.through, p],
            Toward::Slope(_) => vec![self.through],
        };
        for p in points {
            extent.reach(p.get(axis).copied().unwrap_or(0.0));
        }
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let [x, y] = self.through;
        let place = |x, y| chart.place([x, y, 0.0], 0.0).map(|p| p.0);
        let (span, r) = (chart.limits.ends[0].1 - chart.limits.ends[0].0, chart.rect);
        let linear = (0..2).all(|i| *chart.limits.scale(i) == Scale::Linear);
        let linear = linear || chart.is_moved();
        // In numbers of its own one is as good a step as any.
        let span = if chart.is_moved() { 1.0 } else { span };
        if let (Toward::Slope(slope), false) = (self.way, linear && !chart.is_bent()) {
            // Straight among the numbers, and so bent on the page.
            let on = |i: u32| {
                let v = chart.limits.value(0, f64::from(i) / 256.0);
                place(v, y + slope * (v - x))
            };
            let mut path = Path::new();
            let all: Vec<Option<Point>> = (0..=256).map(on).collect();
            for run in all.split(Option::is_none) {
                path.line_through(&run.iter().flatten().copied().collect::<Vec<_>>());
            }
            let line = stroke(
                chart,
                self.color,
                self.width,
                self.dash.as_ref(),
                &self.common,
            );
            if let Some(line) = line {
                let clip = Some(chart.whole_clip());
                marks.push(
                    self.common.zorder,
                    Shape {
                        clip,
                        ..Shape::stroked(path.clone(), line)
                    },
                );
            }
            return;
        }
        let second = match self.way {
            Toward::Point([x, y]) => place(x, y),
            // About as far as the chart is wide, so that it is exact.
            Toward::Slope(slope) => place(x + span, y + slope * span),
        };
        let (Some(a), Some(b)) = (place(x, y), second) else {
            return;
        };
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        // From where it enters the chart to where it leaves it.
        let (mut from, mut to) = (f64::NEG_INFINITY, f64::INFINITY);
        for (at, by, lo, hi) in [(a.x, dx, r.x, r.right()), (a.y, dy, r.y, r.bottom())] {
            if by.abs() < 1e-9 {
                if at < lo - 1e-6 || at > hi + 1e-6 {
                    return;
                }
                continue;
            }
            let (s, t) = ((lo - at) / by, (hi - at) / by);
            (from, to) = (from.max(s.min(t)), to.min(s.max(t)));
        }
        if from >= to || !(to - from).is_finite() {
            return;
        }
        let at = |t: f64| Point::new(a.x + t * dx, a.y + t * dy);
        let stroke = stroke(
            chart,
            self.color,
            self.width,
            self.dash.as_ref(),
            &self.common,
        );
        if let Some(stroke) = stroke {
            let path = Path::segment(at(from), at(to));
            marks.push(self.common.zorder, Shape::stroked(path, stroke));
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let stroke = stroke(
            chart,
            self.color,
            self.width,
            self.dash.as_ref(),
            &self.common,
        );
        sample_line(stroke, area, out);
    }

    fn sample_width(&self, text_size: f64) -> f64 {
        1.5 * text_size
    }

    fn is_note(&self) -> bool {
        true
    }
}
