use super::arrows::crossings;
use super::scale::{Shaded, Shades};
use super::{Artist, Colors, Common, Pivot, Scope, common_setters, same_length};
use crate::axes::Axes;
use crate::color::Paint;
use crate::data::Data;
use crate::error::{Error, Result};
use crate::geom::{Path, Point, Rect};
use crate::layout::{Chart, Extent, Marks};
use crate::matrix::Matrix;
use crate::norm::Norm;
use crate::scene::{Shape, Stroke};
use crate::style::{Look, Style};

/// Wind as meteorologists draw it: a shaft that points to where the wind comes from, with a half barb for 5, a barb for 10 and
/// a flag for 50.
#[derive(Clone, Debug)]
pub struct Barbs {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub u: Vec<f64>,
    pub v: Vec<f64>,
    /// Of the shaft, in points; `None` is a little less than from one to the next, and not over 26.
    pub length: Option<f64>,
    /// The part that is at the place: the tip without barbs, or the middle.
    pub pivot: Pivot,
    /// What a half barb, a barb and a flag stand for.
    pub steps: [f64; 3],
    /// Whether the speed goes to the nearest half barb, and not to the one below.
    pub rounding: bool,
    /// Whether the barbs are on the other side, as south of the equator: one for all or one for each.
    pub flip: Vec<bool>,
    /// Between two barbs, how high they are, how wide a flag is, and the radius of the ring for calm air, as parts of the
    /// length.
    pub parts: [f64; 4],
    pub fill_calm: bool,
    pub color: Option<Paint>,
    /// In place of it, in turn for the barbs.
    pub colors: Vec<Paint>,
    /// Of the flags; `None` is that of the lines.
    pub flag_color: Option<Paint>,
    pub width: Option<f64>,
    numbers: Option<Vec<f64>>,
    shades: Shades,
    pub common: Common,
}

common_setters!(Barbs);

impl Barbs {
    pub fn color(&mut self, color: impl Into<Paint>) -> &mut Self {
        self.color = Some(color.into());
        self
    }

    /// Colours each barb by a number of its own.
    pub fn set_numbers(&mut self, numbers: Vec<f64>) -> Result<&mut Self> {
        same_length(("x", self.x.len()), ("C", numbers.len()))?;
        self.shades.fit(self.shades.norm().clone(), &numbers)?;
        self.numbers = Some(numbers);
        Ok(self)
    }

    /// Other winds at the same places.
    pub fn set_wind(&mut self, u: Vec<f64>, v: Vec<f64>) -> Result<()> {
        same_length(("x", self.x.len()), ("U", u.len()))?;
        same_length(("x", self.x.len()), ("V", v.len()))?;
        (self.u, self.v) = (u, v);
        Ok(())
    }

    /// How many flags and barbs, and whether a half barb, a speed has.
    pub fn marks_for(&self, speed: f64) -> (usize, usize, bool) {
        let [half, full, flag] = self.steps;
        let speed = if self.rounding {
            half * (speed / half).round_ties_even()
        } else {
            speed
        };
        let (flags, rest) = ((speed / flag).floor(), speed.rem_euclid(flag));
        let (barbs, rest) = ((rest / full).floor(), rest.rem_euclid(full));
        (flags as usize, barbs as usize, rest >= half)
    }

    /// The lines and the flags of one, with its shaft from the origin up, and then turned.
    fn shape(&self, i: usize, long: f64) -> Option<(Path, Path, bool)> {
        let (u, v) = (self.u[i], self.v[i]);
        let speed = u.hypot(v);
        if !speed.is_finite() {
            return None;
        }
        let [gap, high, wide, ring] = self.parts.map(|p| p * long);
        let (flags, barbs, half) = self.marks_for(speed);
        if flags == 0 && barbs == 0 && !half {
            return Some((Path::circle(ring), Path::new(), true));
        }
        let flip = super::pick(&self.flip, i).unwrap_or(false);
        let high = if flip { -high } else { high };
        let start = match self.pivot {
            Pivot::Tip => 0.0,
            Pivot::Middle => -long / 2.0,
            Pivot::Tail => -long,
        };
        // Up the shaft is against the wind. The barbs are on the left of who looks along it, unless flipped.
        let (sin, cos) = (-u / speed, -v / speed);
        let at = |across: f64, along: f64| {
            let along = along + start;
            let (x, y) = (across * cos + along * sin, -across * sin + along * cos);
            Point::new(x, -y)
        };
        let mut lines = Path::segment(at(0.0, 0.0), at(0.0, long));
        let mut full = Path::new();
        let mut place = long;
        for _ in 0..flags {
            if place != long {
                place += gap / 2.0;
            }
            full.extend(Path::polygon(&[
                at(0.0, place),
                at(high, place - wide / 2.0),
                at(0.0, place - wide),
            ]));
            place -= wide + gap;
        }
        for _ in 0..barbs {
            lines.extend(Path::segment(at(0.0, place), at(high, place + wide / 2.0)));
            place -= gap;
        }
        if half {
            if place == long {
                // Alone it is not at the end, so that it does not look like a whole one.
                place -= 1.5 * gap;
            }
            lines.extend(Path::segment(
                at(0.0, place),
                at(high / 2.0, place + wide / 4.0),
            ));
        }
        Some((lines, full, false))
    }
}

impl Axes {
    /// The wind at each crossing of a grid, with an `x` for each column and a `y` for each row.
    pub fn barbs_grid(&mut self, x: &[f64], y: &[f64], u: Matrix, v: Matrix) -> Result<&mut Barbs> {
        let (xs, ys) = crossings(x, y, &u)?;
        self.barbs(xs, ys, u.values, v.values)
    }

    /// The wind at each place, `u` to the east and `v` to the north.
    pub fn barbs(
        &mut self,
        x: impl Into<Data>,
        y: impl Into<Data>,
        u: Vec<f64>,
        v: Vec<f64>,
    ) -> Result<&mut Barbs> {
        let (x, y) = self.numbers(x.into(), y.into())?;
        same_length(("x", x.len()), ("U", u.len()))?;
        same_length(("x", x.len()), ("V", v.len()))?;
        let common = self.common(2.5);
        let (length, color, flag_color, width, numbers) = Default::default();
        Ok(self.add(Barbs {
            x,
            y,
            u,
            v,
            length,
            pivot: Pivot::Tip,
            steps: [5.0, 10.0, 50.0],
            rounding: true,
            flip: Vec::new(),
            parts: [0.125, 0.4, 0.25, 0.12],
            fill_calm: false,
            color,
            colors: Vec::new(),
            flag_color,
            width,
            numbers,
            shades: Shades::for_marks(&[])?,
            common,
        }))
    }
}

impl Shaded for Barbs {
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
                "these barbs have no numbers to colour them by",
            ));
        };
        self.shades.fit(norm, numbers)
    }
}

impl Artist for Barbs {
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
        self.color.is_some() || !self.colors.is_empty() || self.numbers.is_some()
    }

    fn extent(&self, axis: usize, _: Scope, extent: &mut Extent) {
        let at = match axis {
            0 => &self.x,
            1 => &self.y,
            _ => return extent.add(0.0),
        };
        at.iter().for_each(|v| extent.add(*v));
        extent.room_for_names();
        extent.margin(0.09);
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let apart = (chart.rect.w * chart.rect.h / self.x.len().max(1) as f64).sqrt();
        let long = self.length.unwrap_or((0.8 * apart).clamp(8.0, 26.0));
        let width = self.width.unwrap_or(0.5 * chart.style.line_width);
        let map = self.shades.map(chart.style);
        for i in (0..self.x.len()).filter(|&i| chart.shown(self.x[i], self.y[i])) {
            let place = chart.place([self.x[i], self.y[i], 0.0], self.common.zorder);
            let Some(((at, key), (lines, flags, calm))) = place.zip(self.shape(i, long)) else {
                continue;
            };
            let color = match &self.numbers {
                Some(numbers) => map
                    .at(self.shades.fitted().apply(numbers[i]))
                    .fade(self.common.alpha),
                None => {
                    let own = self.colors.get(i % self.colors.len().max(1)).copied();
                    chart.color(own.or(self.color), &self.common)
                }
            };
            let flag = match (&self.numbers, self.flag_color) {
                (None, Some(paint)) => chart.color(Some(paint), &self.common),
                _ => color,
            };
            let stroke = Stroke {
                round: true,
                ..Stroke::solid(color, width)
            };
            let fill = (calm && self.fill_calm).then_some(flag);
            marks.push(
                key,
                Shape {
                    fill,
                    at: vec![at],
                    ..Shape::stroked(lines, stroke.clone())
                },
            );
            marks.push(
                key,
                Shape {
                    at: vec![at],
                    stroke: Some(stroke),
                    ..Shape::filled(flags, flag)
                },
            );
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let color = match &self.numbers {
            Some(_) => self.shades.map(chart.style).at(0.5).fade(self.common.alpha),
            None => chart.color(self.colors.first().copied().or(self.color), &self.common),
        };
        // A shaft across, with two barbs.
        let p = Point::new;
        let y = area.bottom();
        let mut path = Path::segment(p(area.x, y), p(area.right(), y));
        for part in [1.0, 0.75] {
            let x = area.x + part * area.w;
            path.extend(Path::segment(
                p(x, y),
                p(x + 0.25 * area.h, y - 0.8 * area.h),
            ));
        }
        let stroke = Stroke {
            round: true,
            ..Stroke::solid(color, 0.5 * chart.style.line_width)
        };
        out.push(Shape::stroked(path, stroke));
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
}
