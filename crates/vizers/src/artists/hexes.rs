use super::scale::{Shaded, Shades};
use super::{Artist, Colors, Common, Scope, common_setters, same_length};
use crate::axes::Axes;
use crate::color::Color;
use crate::data::Data;
use crate::error::Result;
use crate::geom::{Path, Point, Rect};
use crate::layout::{Chart, Extent, Marks};
use crate::norm::Norm;
use crate::scale::Scale;
use crate::scene::{Shape, Stroke};
use crate::stat::{HexBins, hex_bins, quantile};
use crate::style::{Look, Style};

/// Points sorted into hexagons, coloured by how many there are in each, or by a number that they give.
#[derive(Clone, Debug)]
pub struct Hexes {
    /// On the scales: where an axis is logarithmic, its powers are even steps.
    bins: HexBins,
    /// Those that the axes had when the points were counted.
    scales: [Scale; 2],
    /// The number of each hexagon. One that is NaN is not drawn.
    values: Vec<f64>,
    /// The places that were counted, by axis, on the scales as the ends are.
    data: [Vec<f64>; 2],
    /// The ends of the grid along each axis, and how many steps of each axis the strips at the edges have.
    ends: [(f64, f64); 2],
    count: [usize; 2],
    /// The colour of a line around each, and its width in points.
    pub edge: Option<(Color, f64)>,
    /// Strips at the lower and the left edge of the chart, with what the points at each step come to, whatever the other axis
    /// says of them.
    strips: [Vec<f64>; 2],
    shades: Shades,
    pub common: Common,
}

/// How the numbers of all points in a hexagon become one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reduce {
    #[default]
    Mean,
    Sum,
    Least,
    Greatest,
    Median,
}

impl Reduce {
    /// Of at least one number.
    fn of(self, v: &mut [f64]) -> f64 {
        match self {
            Self::Sum => v.iter().sum(),
            Self::Mean => v.iter().sum::<f64>() / v.len() as f64,
            Self::Least => v.iter().copied().fold(f64::INFINITY, f64::min),
            Self::Greatest => v.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            Self::Median => {
                v.sort_by(f64::total_cmp);
                quantile(v, 0.5)
            }
        }
    }
}

common_setters!(Hexes);

/// Hexagons at least this wide are parted by a sliver of the slide.
const PARTED: f64 = 7.0;
/// The corners, where the middles are 1 apart across and up.
const CORNERS: [[f64; 2]; 6] = [
    [0.5, -1.0 / 6.0],
    [0.5, 1.0 / 6.0],
    [0.0, 1.0 / 3.0],
    [-0.5, 1.0 / 6.0],
    [-0.5, -1.0 / 6.0],
    [0.0, -1.0 / 3.0],
];

impl Hexes {
    /// Which points each hexagon has, by their number.
    pub fn points(&self) -> &[Vec<usize>] {
        &self.bins.points
    }

    /// The middle of each hexagon.
    pub fn middles(&self) -> impl Iterator<Item = [f64; 2]> {
        self.bins.middles.iter().map(|m| self.back(*m))
    }

    /// From places on the scales to those of the data.
    fn back(&self, at: [f64; 2]) -> [f64; 2] {
        [0, 1].map(|axis| self.scales[axis].back(at[axis]))
    }

    pub fn values(&self) -> &[f64] {
        &self.values
    }

    /// Colours the hexagons by numbers of their own, one for each.
    pub fn set_values(&mut self, values: Vec<f64>) -> Result<&mut Self> {
        same_length(
            ("the chart", self.bins.middles.len()),
            ("the numbers", values.len()),
        )?;
        self.shades.fit(self.shades.norm().clone(), &values)?;
        self.values = values;
        Ok(self)
    }

    /// Colours the hexagons by what the numbers of their points come to. `numbers` has one for each point.
    pub fn reduce(&mut self, numbers: &[f64], how: Reduce) -> Result<&mut Self> {
        let all: usize = self.bins.points.iter().flatten().max().map_or(0, |i| i + 1);
        if numbers.len() < all {
            return Err(crate::Error::value(format!(
                "{} numbers for at least {all} points",
                numbers.len()
            )));
        }
        let value = |points: &Vec<usize>| {
            let mut own: Vec<f64> = points.iter().map(|&i| numbers[i]).collect();
            how.of(&mut own)
        };
        self.set_values(self.bins.points.iter().map(value).collect())
    }

    /// Leaves out hexagons with fewer points.
    pub fn at_least(&mut self, points: usize) -> Result<&mut Self> {
        let few = |(v, p): (&f64, &Vec<usize>)| if p.len() < points { f64::NAN } else { *v };
        self.set_values(self.values.iter().zip(&self.bins.points).map(few).collect())
    }

    /// Draws strips at the lower and the left edge: how many points there are at each step along one axis, or what their
    /// `numbers` come to.
    pub fn strips(&mut self, numbers: Option<&[f64]>, how: Reduce) -> Result<&mut Self> {
        if let Some(numbers) = numbers {
            same_length(("x", self.data[0].len()), ("the numbers", numbers.len()))?;
        }
        self.strips = [0, 1].map(|axis| {
            let (lo, hi) = self.ends[axis];
            let mut steps: Vec<Vec<f64>> = vec![Vec::new(); self.count[axis]];
            for (i, v) in self.data[axis].iter().enumerate() {
                if (lo..=hi).contains(v) {
                    let step = ((v - lo) / (hi - lo) * steps.len() as f64) as usize;
                    let last = steps.len() - 1;
                    steps[step.min(last)].push(numbers.map_or(1.0, |n| n[i]));
                }
            }
            let value = |step: &mut Vec<f64>| match (step.len(), numbers) {
                (0, _) => f64::NAN,
                (_, None) => step.len() as f64,
                _ => how.of(step),
            };
            steps.iter_mut().map(value).collect()
        });
        Ok(self)
    }

    fn draw_strips(&self, chart: &Chart, marks: &mut Marks) {
        let (r, map) = (chart.rect, self.shades.map(chart.style));
        for (axis, values) in self.strips.iter().enumerate() {
            // A scale of its own: there are far more points in a strip than in a hexagon.
            let all = values.iter().copied().filter(|v| v.is_finite());
            let Ok(fitted) = self.shades.norm().clone().fit(all) else {
                continue;
            };
            let (lo, hi) = self.ends[axis];
            let at = |i: usize| {
                let v = lo + (hi - lo) * i as f64 / values.len() as f64;
                let v = self.scales[axis].back(v);
                chart.limits.unit(axis, v).clamp(0.0, 1.0)
            };
            for (i, &v) in values.iter().enumerate().filter(|v| v.1.is_finite()) {
                let (a, b) = (at(i).min(at(i + 1)), at(i).max(at(i + 1)));
                let strip = if axis == 0 {
                    Rect::new(
                        r.x + a * r.w,
                        r.bottom() - 0.05 * r.h,
                        (b - a) * r.w,
                        0.05 * r.h,
                    )
                } else {
                    Rect::new(r.x, r.bottom() - b * r.h, 0.05 * r.w, (b - a) * r.h)
                };
                let color = map.at(fitted.apply(v)).fade(self.common.alpha);
                let key = self.common.zorder + 0.1;
                marks.push(key, Shape::filled(Path::rect(strip), color));
            }
        }
    }

    fn shown(&self) -> impl Iterator<Item = (&[f64; 2], f64)> {
        let all = self.bins.middles.iter().zip(self.values.iter().copied());
        all.filter(|(_, v)| !v.is_nan())
    }
}

impl Axes {
    /// Counts points in hexagons, `count` of them across and up. Those without a point are not drawn. `extent` is the left,
    /// right, bottom and top end; `None` is where the data ends. They are even on the scales that the axes have now: set a
    /// logarithmic one before.
    pub fn hexbin(
        &mut self,
        x: impl Into<Data>,
        y: impl Into<Data>,
        count: [usize; 2],
        extent: Option<[f64; 4]>,
    ) -> Result<&mut Hexes> {
        let (x, y) = self.numbers(x.into(), y.into())?;
        let scales = [self.x.scale.clone(), self.y.scale.clone()];
        let on = |axis: usize, v: &[f64]| v.iter().map(|v| scales[axis].forward(*v)).collect();
        let (x, y): (Vec<f64>, Vec<f64>) = (on(0, &x), on(1, &y));
        let extent = extent.map(|e| [0, 1, 2, 3].map(|i| scales[i / 2].forward(e[i])));
        let bins = hex_bins(&x, &y, count, extent)?;
        let values: Vec<f64> = bins.points.iter().map(|p| p.len() as f64).collect();
        let shades = Shades::new(&values)?;
        let ends = [0, 1].map(|axis| {
            let v = [&x, &y][axis].iter().copied().filter(|v| v.is_finite());
            let (lo, hi) = v.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
                (a.min(v), b.max(v))
            });
            extent.map_or((lo, hi), |e| (e[2 * axis], e[2 * axis + 1]))
        });
        let common = self.common_without_series(0.5);
        Ok(self.add(Hexes {
            bins,
            scales,
            values,
            data: [x, y],
            ends,
            count: [count[0], 2 * count[1]],
            strips: [Vec::new(), Vec::new()],
            edge: None,
            shades,
            common,
        }))
    }
}

impl Shaded for Hexes {
    fn shades(&self) -> &Shades {
        &self.shades
    }

    fn shades_mut(&mut self) -> &mut Shades {
        &mut self.shades
    }

    fn numbers(&self) -> Option<&[f64]> {
        Some(&self.values)
    }

    fn set_norm(&mut self, norm: Norm) -> Result<()> {
        self.shades.fit(norm, &self.values)
    }
}

impl Artist for Hexes {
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
        self.shades.ends()
    }

    fn end_shades(&mut self, ends: (f64, f64)) {
        self.shades.end_at(ends);
    }

    fn extent(&self, axis: usize, _: Scope, extent: &mut Extent) {
        if axis > 1 {
            return extent.add(0.0);
        }
        // To the corners, so that no hexagon is cut.
        let half = self.bins.step[axis] * [0.5, 1.0 / 3.0][axis];
        for (middle, _) in self.shown() {
            for v in [middle[axis] - half, middle[axis] + half] {
                extent.add(self.scales[axis].back(v));
            }
        }
        extent.margin(0.01);
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let (map, fitted) = (self.shades.map(chart.style), self.shades.fitted());
        let [dx, dy] = self.bins.step;
        for (&[x, y], value) in self.shown() {
            let corners = CORNERS.map(|c| self.back([x + c[0] * dx, y + c[1] * dy]));
            let corner = |c: &[f64; 2]| chart.place([c[0], c[1], 0.0], self.common.zorder);
            let Some(places) = corners.iter().map(corner).collect::<Option<Vec<_>>>() else {
                continue;
            };
            let mut points: Vec<Point> = places.iter().map(|p| p.0).collect();
            let wide = (points[0].x - points[3].x).abs();
            let high = (points[2].y - points[5].y).abs();
            // Smaller, so that the slide shows between two, or larger, so that it does not.
            let by = if self.edge.is_some() {
                0.0
            } else if wide.min(high) >= PARTED {
                -0.45
            } else {
                0.3
            };
            let middle = Point::new(
                points.iter().map(|p| p.x).sum::<f64>() / 6.0,
                points.iter().map(|p| p.y).sum::<f64>() / 6.0,
            );
            let size = 1.0 + 2.0 * by / wide.min(high).max(1e-9);
            for p in &mut points {
                p.x = middle.x + (p.x - middle.x) * size;
                p.y = middle.y + (p.y - middle.y) * size;
            }
            let stroke = self.edge.map(|(color, width)| Stroke {
                round: true,
                ..Stroke::solid(color.fade(self.common.alpha), width)
            });
            let color = map.at(fitted.apply(value)).fade(self.common.alpha);
            let shape = Shape {
                clip: chart.clip(corners.into_iter()),
                stroke,
                ..Shape::filled(Path::polygon(&points), color)
            };
            marks.push(places[0].1, shape);
        }
        if chart.space.is_flat() {
            self.draw_strips(chart, marks);
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let color = self.shades.map(chart.style).at(0.5).fade(self.common.alpha);
        let (x, y) = (area.x + area.w / 2.0, area.y + area.h / 2.0);
        let corner = |c: &[f64; 2]| Point::new(x + c[0] * area.h, y + c[1] * 1.73 * area.h);
        let corners: Vec<Point> = CORNERS.iter().map(corner).collect();
        out.push(Shape::filled(Path::polygon(&corners), color));
    }

    fn colors(&self, style: &Style, _: &Look) -> Option<Colors<'_>> {
        Some(self.shades.colors(style, self.common.alpha))
    }
}
