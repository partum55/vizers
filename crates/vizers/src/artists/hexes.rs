use super::scale::{Shaded, Shades};
use super::{Artist, Common, Scope, common_setters, same_length};
use crate::axes::Axes;
use crate::color::Color;
use crate::data::Data;
use crate::error::Result;
use crate::geom::{Path, Point, Rect};
use crate::layout::{Chart, Extent, Marks};
use crate::norm::Norm;
use crate::scene::{Shape, Stroke};
use crate::stat::{HexBins, hex_bins, quantile};
use crate::style::Style;

/// Points sorted into hexagons, coloured by how many there are in each, or by a number that they give.
#[derive(Clone, Debug)]
pub struct Hexes {
    bins: HexBins,
    /// The number of each hexagon. One that is NaN is not drawn.
    values: Vec<f64>,
    /// The colour of a line around each, and its width in points.
    pub edge: Option<(Color, f64)>,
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
    /// Where the hexagons are and which points each has.
    pub fn bins(&self) -> &HexBins {
        &self.bins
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

    fn shown(&self) -> impl Iterator<Item = (&[f64; 2], f64)> {
        let all = self.bins.middles.iter().zip(self.values.iter().copied());
        all.filter(|(_, v)| !v.is_nan())
    }
}

impl Axes {
    /// Counts points in hexagons, `count` of them across and up. Those without a point are not drawn. `extent` is the left,
    /// right, bottom and top end; `None` is where the data ends.
    pub fn hexbin(
        &mut self,
        x: impl Into<Data>,
        y: impl Into<Data>,
        count: [usize; 2],
        extent: Option<[f64; 4]>,
    ) -> Result<&mut Hexes> {
        let (x, y) = self.numbers(x.into(), y.into())?;
        let bins = hex_bins(&x, &y, count, extent)?;
        let values: Vec<f64> = bins.points.iter().map(|p| p.len() as f64).collect();
        let shades = Shades::new(&values)?;
        let common = self.common_without_series(0.5);
        Ok(self.add(Hexes {
            bins,
            values,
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

    fn set_norm(&mut self, norm: Norm) -> Result<()> {
        self.shades.fit(norm, &self.values)
    }
}

impl Artist for Hexes {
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
            extent.add(middle[axis] - half);
            extent.add(middle[axis] + half);
        }
        extent.margin(0.01);
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let (map, fitted) = (self.shades.map(chart.style), self.shades.fitted());
        let [dx, dy] = self.bins.step;
        for (&[x, y], value) in self.shown() {
            let corner =
                |c: &[f64; 2]| chart.place([x + c[0] * dx, y + c[1] * dy, 0.0], self.common.zorder);
            let Some(places) = CORNERS.iter().map(corner).collect::<Option<Vec<_>>>() else {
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
            let corners = CORNERS.iter().map(|c| [x + c[0] * dx, y + c[1] * dy]);
            let stroke = self.edge.map(|(color, width)| Stroke {
                round: true,
                ..Stroke::solid(color.fade(self.common.alpha), width)
            });
            let color = map.at(fitted.apply(value)).fade(self.common.alpha);
            let shape = Shape {
                clip: chart.clip(corners),
                stroke,
                ..Shape::filled(Path::polygon(&points), color)
            };
            marks.push(places[0].1, shape);
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let color = self.shades.map(chart.style).at(0.5).fade(self.common.alpha);
        let (x, y) = (area.x + area.w / 2.0, area.y + area.h / 2.0);
        let corner = |c: &[f64; 2]| Point::new(x + c[0] * area.h, y + c[1] * 1.73 * area.h);
        let corners: Vec<Point> = CORNERS.iter().map(corner).collect();
        out.push(Shape::filled(Path::polygon(&corners), color));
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
