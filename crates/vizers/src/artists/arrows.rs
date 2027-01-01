use super::scale::{Shaded, Shades};
use super::{Artist, Common, Scope, common_setters, same_length};
use crate::axes::Axes;
use crate::color::Paint;
use crate::data::Data;
use crate::error::{Error, Result};
use crate::geom::{Path, Point, Rect};
use crate::layout::{Chart, Extent, Marks};
use crate::matrix::Matrix;
use crate::norm::Norm;
use crate::scene::Shape;
use crate::style::Style;

/// An arrow at each place, such as the wind on a map.
#[derive(Clone, Debug)]
pub struct Arrows {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub u: Vec<f64>,
    pub v: Vec<f64>,
    pub length: Length,
    /// Whether the arrows point where the axes do: to `(x + u, y + v)` and not `u` across and `v` up on the page.
    pub along_axes: bool,
    pub pivot: Pivot,
    pub color: Option<Paint>,
    /// Of the shaft, as a part of the width of the chart; `None` leaves it to the style.
    pub width: Option<f64>,
    /// A number for each arrow that decides its colour.
    numbers: Option<Vec<f64>>,
    shades: Shades,
    pub common: Common,
}

/// How long an arrow is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Length {
    /// The longest is a little shorter than from one arrow to the next.
    #[default]
    Auto,
    /// An arrow of this much is as long as one unit of the axes.
    PerUnit(f64),
    /// ... as the chart is wide.
    PerWidth(f64),
    /// ... as the chart is high.
    PerHeight(f64),
    PerInch(f64),
}

/// Which part of an arrow is at its place.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pivot {
    #[default]
    Tail,
    Middle,
    Tip,
}

common_setters!(Arrows);

impl Arrows {
    pub fn color(&mut self, color: impl Into<Paint>) -> &mut Self {
        self.color = Some(color.into());
        self
    }

    /// Colours each arrow by a number of its own.
    pub fn set_numbers(&mut self, numbers: Vec<f64>) -> Result<&mut Self> {
        same_length(("x", self.x.len()), ("C", numbers.len()))?;
        self.shades.fit(self.shades.norm().clone(), &numbers)?;
        self.numbers = Some(numbers);
        Ok(self)
    }

    /// Other arrows at the same places.
    pub fn set_arrows(&mut self, u: Vec<f64>, v: Vec<f64>) -> Result<()> {
        same_length(("x", self.x.len()), ("U", u.len()))?;
        same_length(("x", self.x.len()), ("V", v.len()))?;
        (self.u, self.v) = (u, v);
        Ok(())
    }

    /// From tail to tip on the page, where one unit of `u` is `unit` points if it is not along the axes.
    fn reach(&self, i: usize, chart: &Chart, longest: f64) -> Option<Point> {
        let (u, v) = (self.u[i], self.v[i]);
        let size = u.hypot(v);
        let rect = chart.rect;
        let page = |by: f64| {
            let at = |x, y| chart.place([x, y, 0.0], 0.0).map(|p| p.0);
            let (a, b) = (
                at(self.x[i], self.y[i])?,
                at(self.x[i] + u * by, self.y[i] + v * by)?,
            );
            Some(Point::new(b.x - a.x, b.y - a.y))
        };
        let length = match self.length {
            Length::PerUnit(scale) => {
                let d = page(1.0 / scale)?;
                if self.along_axes {
                    return Some(d);
                }
                d.x.hypot(d.y)
            }
            Length::Auto => {
                let apart = (rect.w * rect.h / self.x.len().max(1) as f64).sqrt();
                0.9 * apart * size / longest
            }
            Length::PerWidth(scale) => rect.w * size / scale,
            Length::PerHeight(scale) => rect.h * size / scale,
            Length::PerInch(scale) => 72.0 * size / scale,
        };
        let way = if self.along_axes {
            page(1.0)?
        } else {
            Point::new(u, -v)
        };
        let whole = way.x.hypot(way.y);
        if size == 0.0 || whole == 0.0 {
            return Some(Point::default());
        }
        Some(Point::new(way.x / whole * length, way.y / whole * length))
    }
}

/// An arrow from `tail`, or a dot if it is too short for one.
fn arrow(tail: Point, by: Point, width: f64) -> Path {
    let length = by.x.hypot(by.y);
    if length < width {
        return Path::circle(width * 0.6).translated(tail.x, tail.y);
    }
    // Short arrows are small as a whole.
    let w = width.min(length / 5.0);
    let (head, side) = (4.0 * w, 1.7 * w);
    let (ux, uy) = (by.x / length, by.y / length);
    let at = |along: f64, across: f64| {
        Point::new(
            tail.x + along * ux - across * uy,
            tail.y + along * uy + across * ux,
        )
    };
    let neck = length - head;
    Path::polygon(&[
        at(0.0, w / 2.0),
        at(neck, w / 2.0),
        at(neck, side),
        at(length, 0.0),
        at(neck, -side),
        at(neck, -w / 2.0),
        at(0.0, -w / 2.0),
    ])
}

/// The places of all numbers of a matrix with an `x` for each column and a `y` for each row.
pub(super) fn crossings(x: &[f64], y: &[f64], of: &Matrix) -> Result<(Vec<f64>, Vec<f64>)> {
    same_length(("x", x.len()), ("a row of U", of.cols()))?;
    same_length(("y", y.len()), ("a column of U", of.rows()))?;
    let xs = y.iter().flat_map(|_| x).copied().collect();
    let ys = y.iter().flat_map(|y| x.iter().map(|_| *y)).collect();
    Ok((xs, ys))
}

impl Axes {
    /// An arrow at each crossing of a grid, with an `x` for each column and a `y` for each row.
    pub fn quiver_grid(
        &mut self,
        x: &[f64],
        y: &[f64],
        u: Matrix,
        v: Matrix,
    ) -> Result<&mut Arrows> {
        let (xs, ys) = crossings(x, y, &u)?;
        self.quiver(xs, ys, u.values, v.values)
    }

    /// An arrow at each place, `u` across and `v` up.
    pub fn quiver(
        &mut self,
        x: impl Into<Data>,
        y: impl Into<Data>,
        u: Vec<f64>,
        v: Vec<f64>,
    ) -> Result<&mut Arrows> {
        let (x, y) = self.numbers(x.into(), y.into())?;
        same_length(("x", x.len()), ("U", u.len()))?;
        same_length(("x", x.len()), ("V", v.len()))?;
        let common = self.common(2.5);
        let (length, pivot, color, width, numbers) = Default::default();
        Ok(self.add(Arrows {
            x,
            y,
            u,
            v,
            length,
            along_axes: false,
            pivot,
            color,
            width,
            numbers,
            shades: Shades::for_marks(&[])?,
            common,
        }))
    }
}

impl Shaded for Arrows {
    fn shades(&self) -> &Shades {
        &self.shades
    }

    fn shades_mut(&mut self) -> &mut Shades {
        &mut self.shades
    }

    fn set_norm(&mut self, norm: Norm) -> Result<()> {
        let Some(numbers) = &self.numbers else {
            return Err(Error::value(
                "these arrows have no numbers to colour them by",
            ));
        };
        self.shades.fit(norm, numbers)
    }
}

impl Artist for Arrows {
    fn common(&self) -> &Common {
        &self.common
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.common
    }

    fn shades_end(&self) -> Option<(f64, f64)> {
        self.numbers.as_ref().and(self.shades.ends())
    }

    fn end_shades(&mut self, ends: (f64, f64)) {
        self.shades.end_at(ends);
    }

    fn has_own_color(&self) -> bool {
        self.color.is_some() || self.numbers.is_some()
    }

    fn extent(&self, axis: usize, _: Scope, extent: &mut Extent) {
        let (at, by) = match axis {
            0 => (&self.x, &self.u),
            1 => (&self.y, &self.v),
            _ => return extent.add(0.0),
        };
        at.iter().for_each(|v| extent.add(*v));
        extent.room_for_names();
        match (self.length, self.pivot) {
            // Where the tips are is known.
            (Length::PerUnit(scale), Pivot::Tail) if self.along_axes => {
                at.iter()
                    .zip(by)
                    .for_each(|(a, b)| extent.reach(a + b / scale));
                extent.margin(0.05);
            }
            _ => extent.margin(0.08),
        }
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let sizes = self.u.iter().zip(&self.v).map(|(u, v)| u.hypot(*v));
        let longest = sizes.filter(|s| s.is_finite()).fold(0.0, f64::max);
        let width = self
            .width
            .map_or(chart.style.line_width * 0.7, |w| w * chart.rect.w);
        let map = self.shades.map(chart.style);
        for i in (0..self.x.len()).filter(|&i| chart.shown(self.x[i], self.y[i])) {
            let Some((at, key)) = chart.place([self.x[i], self.y[i], 0.0], self.common.zorder)
            else {
                continue;
            };
            let Some(by) = self
                .reach(i, chart, longest)
                .filter(|p| p.x.is_finite() && p.y.is_finite())
            else {
                continue;
            };
            let back = match self.pivot {
                Pivot::Tail => 0.0,
                Pivot::Middle => 0.5,
                Pivot::Tip => 1.0,
            };
            let tail = Point::new(at.x - back * by.x, at.y - back * by.y);
            let color = match &self.numbers {
                Some(numbers) => map
                    .at(self.shades.fitted().apply(numbers[i]))
                    .fade(self.common.alpha),
                None => chart.color(self.color, &self.common),
            };
            marks.push(key, Shape::filled(arrow(tail, by, width), color));
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let color = match &self.numbers {
            Some(_) => self.shades.map(chart.style).at(0.5).fade(self.common.alpha),
            None => chart.color(self.color, &self.common),
        };
        let tail = Point::new(area.x, area.y + area.h / 2.0);
        let by = Point::new(area.w, 0.0);
        out.push(Shape::filled(
            arrow(tail, by, chart.style.line_width * 0.7),
            color,
        ));
    }

    fn sample_width(&self, text_size: f64) -> f64 {
        1.5 * text_size
    }

    fn wants_full_grid(&self) -> bool {
        true
    }

    fn side(&self, style: &Style) -> f64 {
        self.shades.side(&self.shades.filling(style, 1.0), style)
    }

    fn draw_side(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let filling = self.shades.filling(chart.style, self.common.alpha);
        self.shades
            .draw_side(&filling, self.common.alpha, chart, area, out);
    }
}
