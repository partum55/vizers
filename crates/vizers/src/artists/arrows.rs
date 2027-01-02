use super::scale::{Shaded, Shades};
use super::{Artist, Colors, Common, Scope, common_setters, same_length};
use crate::axes::Axes;
use crate::color::Paint;
use crate::data::Data;
use crate::error::{Error, Result};
use crate::font::Font;
use crate::geom::{Path, Point, Rect};
use crate::layout::{Chart, Extent, Limits, Marks};
use crate::matrix::Matrix;
use crate::norm::Norm;
use crate::scene::Shape;
use crate::style::{Look, Style};
use crate::text::{self, Weight};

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
    /// Of the shaft, in these units; `None` leaves it to the style.
    pub width: Option<(f64, ArrowUnit)>,
    pub head: ArrowHead,
    /// Where each points, in degrees against the clock, in place of what `u` and `v` say. One is for all.
    pub turns: Vec<f64>,
    /// A number for each arrow that decides its colour.
    numbers: Option<Vec<f64>>,
    shades: Shades,
    /// Arrows beside the chart that say how long one of a known size is.
    pub keys: Vec<ArrowKey>,
    pub common: Common,
}

/// What a width is counted in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ArrowUnit {
    /// The width of the chart.
    #[default]
    Width,
    Height,
    Inch,
    /// One of the `x` axis.
    X,
    Y,
    /// Of both, along the diagonal.
    Both,
}

impl ArrowUnit {
    /// One of it in points, on a chart of `w` by `h`.
    fn points(self, limits: &Limits, (w, h): (f64, f64)) -> f64 {
        let long = |axis: usize| (limits.ends[axis].1 - limits.ends[axis].0).abs();
        match self {
            Self::Width => w,
            Self::Height => h,
            Self::Inch => 72.0,
            Self::X => w / long(0),
            Self::Y => h / long(1),
            Self::Both => w.hypot(h) / long(0).hypot(long(1)),
        }
    }
}

/// The size of a head, in widths of the shaft.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArrowHead {
    pub width: f64,
    pub length: f64,
    /// How long it is where it meets the shaft: less than `length` makes barbs.
    pub neck: f64,
    /// An arrow whose shaft would be shorter than this is smaller as a whole.
    pub least_shaft: f64,
    /// An arrow shorter than this is a dot.
    pub least: f64,
}

impl Default for ArrowHead {
    fn default() -> Self {
        Self {
            width: 3.4,
            length: 4.0,
            neck: 4.0,
            least_shaft: 1.0,
            least: 1.0,
        }
    }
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
    /// ... as one unit of the `x` axis, and of the `y` axis.
    PerX(f64),
    PerY(f64),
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

/// An arrow of a known size with words beside it.
#[derive(Clone, Debug, PartialEq)]
pub struct ArrowKey {
    pub size: f64,
    pub words: String,
    /// Where its middle is, and what that is counted in. By itself it is in parts of the chart, from its left bottom corner.
    pub at: [f64; 2],
    pub of: KeyGround,
    /// Where it points, in degrees against the clock.
    pub angle: f64,
    /// Where the words are.
    pub side: KeySide,
    /// Between the words and the arrow, in points.
    pub gap: Option<f64>,
    pub color: Option<Paint>,
    pub font: Font,
}

/// What the place of a key is counted in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeyGround {
    #[default]
    Chart,
    Data,
    /// Parts of the whole figure.
    Figure,
}

/// On which side of its arrow the words of a key are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeySide {
    Above,
    Below,
    Left,
    #[default]
    Right,
}

impl ArrowKey {
    /// A key above the right end of the chart.
    pub fn new(size: f64, words: impl Into<String>) -> Self {
        Self {
            size,
            words: words.into(),
            at: [0.9, 1.05],
            of: KeyGround::default(),
            angle: 0.0,
            side: KeySide::default(),
            gap: None,
            color: None,
            font: Font::default(),
        }
    }
}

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

    /// Says beside the chart how long an arrow of this size is.
    pub fn key(&mut self, key: ArrowKey) -> &mut Self {
        self.keys.push(key);
        self
    }

    fn longest(&self) -> f64 {
        let sizes = self.u.iter().zip(&self.v).map(|(u, v)| u.hypot(*v));
        sizes.filter(|s| s.is_finite()).fold(0.0, f64::max)
    }

    /// How long an arrow of this size is on a chart of `w` by `h` points.
    fn long(&self, size: f64, limits: &Limits, (w, h): (f64, f64)) -> f64 {
        match self.length {
            Length::Auto => {
                let apart = (w * h / self.x.len().max(1) as f64).sqrt();
                0.9 * apart * size / self.longest().max(f64::MIN_POSITIVE)
            }
            Length::PerUnit(scale) => {
                size / scale * w / (limits.ends[0].1 - limits.ends[0].0).abs()
            }
            Length::PerWidth(scale) => w * size / scale,
            Length::PerHeight(scale) => h * size / scale,
            Length::PerInch(scale) => 72.0 * size / scale,
            Length::PerX(scale) => ArrowUnit::X.points(limits, (w, h)) * size / scale,
            Length::PerY(scale) => ArrowUnit::Y.points(limits, (w, h)) * size / scale,
        }
    }

    /// The arrow of a key, its words, and where those start, from the left top corner of a chart of this size.
    fn lay_out_key(
        &self,
        key: &ArrowKey,
        limits: &Limits,
        style: &Style,
        (w, h): (f64, f64),
        page: Rect,
    ) -> (Point, Point, text::Line, Point) {
        let at = match key.of {
            KeyGround::Data => Point::new(
                limits.unit(0, key.at[0]) * w,
                h - limits.unit(1, key.at[1]) * h,
            ),
            KeyGround::Chart => Point::new(key.at[0] * w, h - key.at[1] * h),
            KeyGround::Figure => Point::new(
                page.x + key.at[0] * page.w,
                page.bottom() - key.at[1] * page.h,
            ),
        };
        let long = self.long(key.size, limits, (w, h));
        let (sin, cos) = key.angle.to_radians().sin_cos();
        let by = Point::new(long * cos, -long * sin);
        let tail = Point::new(at.x - by.x / 2.0, at.y - by.y / 2.0);
        let size = key.font.points(style.text_size, style);
        let line = key.font.line(&key.words, size, Weight::Regular, style);
        let gap = key.gap.unwrap_or(0.45 * size);
        let (half_w, half_h) = (by.x.abs() / 2.0, by.y.abs() / 2.0);
        let middle = at.y + line.middle();
        let words = match key.side {
            KeySide::Above => Point::new(at.x - line.width / 2.0, at.y - half_h - gap - line.fall),
            KeySide::Below => Point::new(at.x - line.width / 2.0, at.y + half_h + gap + line.rise),
            KeySide::Left => Point::new(at.x - half_w - gap - line.width, middle),
            KeySide::Right => Point::new(at.x + half_w + gap, middle),
        };
        (tail, by, line, words)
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
            Length::PerX(scale) => {
                ArrowUnit::X.points(chart.limits, (rect.w, rect.h)) * size / scale
            }
            Length::PerY(scale) => {
                ArrowUnit::Y.points(chart.limits, (rect.w, rect.h)) * size / scale
            }
        };
        let turn = self.turns.get(i).or(self.turns.first()).copied();
        let way = if let Some(turn) = turn {
            let (sin, cos) = turn.to_radians().sin_cos();
            Point::new(cos, -sin)
        } else if self.along_axes {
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
fn arrow(tail: Point, by: Point, width: f64, head: &ArrowHead) -> Path {
    let length = by.x.hypot(by.y);
    if length < head.least * width {
        return Path::circle(width * 0.6).translated(tail.x, tail.y);
    }
    // Short arrows are small as a whole.
    let w = width.min(length / (head.length + head.least_shaft));
    let side = head.width / 2.0 * w;
    let (ux, uy) = (by.x / length, by.y / length);
    let at = |along: f64, across: f64| {
        Point::new(
            tail.x + along * ux - across * uy,
            tail.y + along * uy + across * ux,
        )
    };
    let (back, neck) = (length - head.length * w, length - head.neck * w);
    Path::polygon(&[
        at(0.0, w / 2.0),
        at(neck, w / 2.0),
        at(back, side),
        at(length, 0.0),
        at(back, -side),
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
            head: ArrowHead::default(),
            turns: Vec::new(),
            numbers,
            shades: Shades::for_marks(&[])?,
            keys: Vec::new(),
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

    fn numbers(&self) -> Option<&[f64]> {
        self.numbers.as_deref()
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
    fn is_free(&self) -> bool {
        false
    }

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
            .map_or(chart.style.line_width * 0.7, |(w, unit)| {
                w * unit.points(chart.limits, (chart.rect.w, chart.rect.h))
            });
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
            marks.push(
                key,
                Shape::filled(arrow(tail, by, width, &self.head), color),
            );
        }
        for key in self.keys.iter().filter(|_| chart.space.is_flat()) {
            let r = chart.rect;
            let page = Rect::new(-r.x, -r.y, chart.page.w, chart.page.h);
            let (tail, by, line, at) =
                self.lay_out_key(key, chart.limits, chart.style, (r.w, r.h), page);
            let color = match (key.color, &self.numbers) {
                (None, Some(_)) => chart.style.ink.fade(self.common.alpha),
                (paint, _) => chart.color(paint.or(self.color), &self.common),
            };
            let tail = Point::new(r.x + tail.x, r.y + tail.y);
            let order = self.common.zorder + 0.5;
            marks.push(
                order,
                Shape::filled(arrow(tail, by, width, &self.head), color),
            );
            let ink = key.font.paint(chart.style.muted, chart.style);
            if let Some(words) = line.shape(ink) {
                marks.push(
                    order,
                    words.moved(1.0, 0.0, Point::new(r.x + at.x, r.y + at.y)),
                );
            }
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
            arrow(tail, by, chart.style.line_width * 0.7, &self.head),
            color,
        ));
    }

    fn sample_width(&self, text_size: f64) -> f64 {
        1.5 * text_size
    }

    fn wants_full_grid(&self) -> bool {
        true
    }

    fn colors(&self, style: &Style, _: &Look) -> Option<Colors<'_>> {
        self.numbers.as_ref()?;
        Some(self.shades.colors(style, self.common.alpha))
    }

    fn room(&self, limits: &Limits, style: &Style, (w, h): (f64, f64)) -> [f64; 4] {
        let mut room = [0.0_f64; 4];
        for key in self.keys.iter().filter(|k| k.of != KeyGround::Figure) {
            let page = Rect::default();
            let (tail, by, line, at) = self.lay_out_key(key, limits, style, (w, h), page);
            let head = 1.7 * style.line_width;
            let xs = [tail.x, tail.x + by.x, at.x, at.x + line.width];
            let ys = [
                tail.y,
                tail.y + by.y,
                at.y - line.rise + head,
                at.y + line.fall - head,
            ];
            for (x, y) in xs.into_iter().zip(ys) {
                let reach = [-x, head - y, x - w, y + head - h];
                (0..4).for_each(|i| room[i] = room[i].max(reach[i]));
            }
        }
        room
    }
}
