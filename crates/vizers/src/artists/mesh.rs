use std::sync::Arc;

use super::scale::{Filling, Shaded, Shades};
use super::{Artist, Common, Line, Scope, common_setters, same_length};
use crate::axes::Axes;
use crate::backend::Image;
use crate::color::Color;
use crate::error::{Error, Result};
use crate::geom::{Path, Point, Rect};
use crate::layout::{Chart, Extent, Marks};
use crate::matrix::Matrix;
use crate::norm::Norm;
use crate::scene::{Picture, Shape, Stroke};
use crate::style::Style;
use crate::triangles::Triangles;

/// Triangles coloured by numbers: one for each triangle, or one for each point with everything between blended.
#[derive(Clone, Debug)]
pub struct Mesh {
    triangles: Triangles,
    /// As many as triangles, or as points if they are blended.
    values: Vec<f64>,
    blended: bool,
    /// The colour of a line around each triangle, and its width in points.
    pub edge: Option<(Color, f64)>,
    shades: Shades,
    pub common: Common,
}

common_setters!(Mesh);

/// Pixels in a point.
const FINE: f64 = 4.0;
/// The most pixels one way.
const MOST: f64 = 4096.0;

impl Mesh {
    pub fn triangles(&self) -> &Triangles {
        &self.triangles
    }

    /// Other numbers, as many as there are.
    pub fn set_values(&mut self, values: Vec<f64>) -> Result<()> {
        same_length(
            ("the mesh", self.values.len()),
            ("the numbers", values.len()),
        )?;
        self.shades.fit(self.shades.norm().clone(), &values)?;
        self.values = values;
        Ok(())
    }

    fn filling(&self, style: &Style) -> Filling {
        self.shades.filling(style, self.common.alpha)
    }

    fn page(&self, chart: &Chart, corners: [usize; 3]) -> Option<[Point; 3]> {
        let place = |i: usize| {
            let [x, y] = self.triangles.place(i);
            chart.place([x, y, 0.0], 0.0).map(|p| p.0)
        };
        let [a, b, c] = corners.map(place);
        Some([a?, b?, c?])
    }

    /// All triangles as one picture, in which numbers are blended and then coloured.
    fn draw_blended(&self, chart: &Chart, marks: &mut Marks) {
        let corners: Vec<([Point; 3], [f64; 3])> = self
            .triangles
            .shown()
            .filter_map(|(_, c)| Some((self.page(chart, c)?, c.map(|i| self.values[i]))))
            .collect();
        let all = || corners.iter().flat_map(|c| c.0);
        let ends = |of: fn(Point) -> f64, lo: f64, hi: f64| {
            let low = all().map(of).fold(f64::INFINITY, f64::min).max(lo);
            let high = all().map(of).fold(f64::NEG_INFINITY, f64::max).min(hi);
            (low, high)
        };
        let (x0, x1) = ends(|p| p.x, chart.rect.x, chart.rect.right());
        let (y0, y1) = ends(|p| p.y, chart.rect.y, chart.rect.bottom());
        if !(x0 < x1 && y0 < y1) {
            return;
        }
        let (w, h) = (x1 - x0, y1 - y0);
        let count = |long: f64| (long * FINE).ceil().clamp(1.0, MOST) as usize;
        let (wide, high) = (count(w), count(h));
        let (map, fitted) = (self.shades.map(chart.style), self.shades.fitted());
        let mut pixels = vec![[0_u8; 4]; wide * high];
        // Places in pixels, whose middles are at whole numbers.
        let pixel = |p: Point| {
            [
                (p.x - x0) / w * wide as f64 - 0.5,
                (p.y - y0) / h * high as f64 - 0.5,
            ]
        };
        for (points, values) in &corners {
            let [a, b, c] = points.map(pixel);
            let whole = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
            if whole == 0.0 || values.iter().any(|v| v.is_nan()) {
                continue;
            }
            let range = |i: usize, n: usize| {
                let low = a[i].min(b[i]).min(c[i]).ceil().max(0.0) as usize;
                let high = a[i].max(b[i]).max(c[i]).floor().min(n as f64 - 1.0);
                low..(high + 1.0).max(0.0) as usize
            };
            for y in range(1, high) {
                for x in range(0, wide) {
                    let (px, py) = (x as f64, y as f64);
                    let part = |p: [f64; 2], q: [f64; 2]| {
                        ((q[0] - p[0]) * (py - p[1]) - (px - p[0]) * (q[1] - p[1])) / whole
                    };
                    let (s, t) = (part(c, a), part(a, b));
                    let r = 1.0 - s - t;
                    // A little over the sides, so that no pixel between two triangles is missed.
                    if r.min(s).min(t) < -1e-6 {
                        continue;
                    }
                    let v = r * values[0] + s * values[1] + t * values[2];
                    let color = map.at(fitted.apply(v)).fade(self.common.alpha);
                    pixels[y * wide + x] = [color.r, color.g, color.b, color.a];
                }
            }
        }
        let image = Image {
            width: wide as u32,
            height: high as u32,
            pixels: pixels.concat(),
        };
        let picture = Picture {
            image: Arc::new(image),
            area: Rect::new(x0, y0, w, h),
            smooth: false,
        };
        marks.push(self.common.zorder, Shape::from(picture));
    }

    fn draw_edges(&self, chart: &Chart, marks: &mut Marks) {
        let Some((color, width)) = self.edge else {
            return;
        };
        let mut path = Path::new();
        for (_, corners) in self.triangles.shown() {
            if let Some(points) = self.page(chart, corners) {
                path.extend(Path::polygon(&points));
            }
        }
        let stroke = Stroke {
            round: true,
            ..Stroke::solid(color.fade(self.common.alpha), width)
        };
        let places = (0..self.triangles.points()).map(|i| self.triangles.place(i));
        let shape = Shape {
            clip: chart.clip(places),
            ..Shape::stroked(path, stroke)
        };
        marks.push(self.common.zorder, shape);
    }
}

impl Axes {
    /// Triangles in the colours of numbers: one for each triangle, or one for each point, of which a triangle has the mean.
    pub fn tripcolor(&mut self, triangles: Triangles, values: Vec<f64>) -> Result<&mut Mesh> {
        let values = if values.len() == triangles.points() {
            let mean = |c: &[usize; 3]| c.iter().map(|i| values[*i]).sum::<f64>() / 3.0;
            triangles.corners().iter().map(mean).collect()
        } else {
            values
        };
        self.tripcolor_faces(triangles, values)
    }

    /// Triangles in the colours of numbers, one for each triangle.
    pub fn tripcolor_faces(&mut self, triangles: Triangles, values: Vec<f64>) -> Result<&mut Mesh> {
        if values.len() != triangles.corners().len() {
            return Err(Error::value(format!(
                "{} numbers for {} points and {} triangles",
                values.len(),
                triangles.points(),
                triangles.corners().len()
            )));
        }
        self.add_mesh(triangles, values, false)
    }

    /// The sides of triangles as thin lines.
    pub fn triplot(&mut self, triangles: &Triangles) -> Result<&mut Line> {
        let (mut x, mut y) = (Vec::new(), Vec::new());
        for ends in triangles.edges() {
            for [px, py] in ends.map(|i| triangles.place(i)) {
                x.push(px);
                y.push(py);
            }
            // A gap to the next side.
            x.push(f64::NAN);
            y.push(f64::NAN);
        }
        let line = self.plot(x, y)?;
        line.width = Some(1.0);
        line.common.zorder = 1.0;
        Ok(line)
    }

    /// Triangles between whose points the numbers go evenly.
    pub fn tripcolor_smooth(
        &mut self,
        triangles: Triangles,
        values: Vec<f64>,
    ) -> Result<&mut Mesh> {
        same_length(
            ("the points", triangles.points()),
            ("the numbers", values.len()),
        )?;
        self.add_mesh(triangles, values, true)
    }

    /// A grid of places with a number each, and everything between them blended. `x` and `y` have one value for each column
    /// and row, or as many as `z`.
    pub fn pcolormesh_smooth(
        &mut self,
        x: &[f64],
        y: &[f64],
        z: impl Into<Matrix>,
    ) -> Result<&mut Mesh> {
        let z = z.into();
        let (rows, cols, n) = (z.rows, z.cols, z.values.len());
        let full = (x.len(), y.len()) == (n, n);
        if !full && (x.len(), y.len()) != (cols, rows) || rows < 2 || cols < 2 {
            return Err(Error::value(format!(
                "a smooth mesh has a place for each of its {rows} by {cols} numbers, and at least two each way"
            )));
        }
        let (mut px, mut py, mut values) = (Vec::new(), Vec::new(), z.values.clone());
        for i in 0..n {
            px.push(if full { x[i] } else { x[i % cols] });
            py.push(if full { y[i] } else { y[i / cols] });
        }
        // Four triangles around the middle of each cell, so that no corner counts more than another.
        let mut corners = Vec::with_capacity(4 * n);
        for r in 0..rows - 1 {
            for c in 0..cols - 1 {
                let i = r * cols + c;
                let around = [i, i + 1, i + cols + 1, i + cols];
                let middle = px.len();
                let mean = |v: &[f64]| around.iter().map(|k| v[*k]).sum::<f64>() / 4.0;
                let (mx, my, mz) = (mean(&px), mean(&py), mean(&values));
                px.push(mx);
                py.push(my);
                values.push(mz);
                corners.extend((0..4).map(|k| [around[k], around[(k + 1) % 4], middle]));
            }
        }
        let triangles = Triangles::new(px, py, corners)?;
        let shades = Shades::new(&z.values)?;
        let mesh = self.add_mesh(triangles, values, true)?;
        mesh.shades = shades;
        Ok(mesh)
    }

    fn add_mesh(
        &mut self,
        triangles: Triangles,
        values: Vec<f64>,
        blended: bool,
    ) -> Result<&mut Mesh> {
        let shades = Shades::new(&values)?;
        let common = self.common_without_series(0.5);
        Ok(self.add(Mesh {
            triangles,
            values,
            blended,
            edge: None,
            shades,
            common,
        }))
    }
}

impl Shaded for Mesh {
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

impl Artist for Mesh {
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
        (0..self.triangles.points()).for_each(|i| extent.add(self.triangles.place(i)[axis]));
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        if self.blended && chart.space.is_flat() {
            self.draw_blended(chart, marks);
            return self.draw_edges(chart, marks);
        }
        let (map, fitted) = (self.shades.map(chart.style), self.shades.fitted());
        let places = (0..self.triangles.points()).map(|i| self.triangles.place(i));
        let clip = chart.clip(places);
        for (i, corners) in self.triangles.shown() {
            let value = if self.blended {
                corners.iter().map(|c| self.values[*c]).sum::<f64>() / 3.0
            } else {
                self.values[i]
            };
            let color = map.at(fitted.apply(value)).fade(self.common.alpha);
            let Some(points) = self.page(chart, corners).filter(|_| color.a > 0) else {
                continue;
            };
            // In its own colour over the seam to its neighbours, where nothing shines through.
            let seam = (color.a == 255 && self.edge.is_none()).then(|| Stroke {
                round: true,
                ..Stroke::solid(color, 0.4)
            });
            let shape = Shape {
                clip,
                stroke: seam,
                ..Shape::filled(Path::polygon(&points), color)
            };
            marks.push(self.common.zorder, shape);
        }
        self.draw_edges(chart, marks);
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let color = self.shades.map(chart.style).at(0.5).fade(self.common.alpha);
        let square = Rect::new(area.x + (area.w - area.h) / 2.0, area.y, area.h, area.h);
        out.push(Shape::filled(Path::rect(square), color));
    }

    fn covers(&self) -> bool {
        true
    }

    fn side(&self, style: &Style) -> f64 {
        self.shades.side(&self.filling(style), style)
    }

    fn draw_side(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let filling = self.filling(chart.style);
        self.shades
            .draw_side(&filling, self.common.alpha, chart, area, out);
    }
}
