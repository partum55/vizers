use std::sync::Arc;

use super::blend::Blend;
use super::scale::{Shaded, Shades};
use super::{Artist, Colors, Common, Scope, common_setters};
use crate::axes::Axes;
use crate::backend::Image;
use crate::color::Color;
use crate::error::{Error, Result};
use crate::geom::{Path, Point, Rect};
use crate::layout::{Chart, Extent, Marks, Place};
use crate::matrix::Matrix;
use crate::norm::Norm;
use crate::scale::Scale;
use crate::scene::{Picture, Shape, Stroke};
use crate::style::{Look, Style};
use crate::text::{CAP, LINE};
use crate::ticks;
use crate::transform::Affine;

/// A matrix as coloured cells, or a picture of given colours.
#[derive(Clone, Debug)]
pub struct Heat {
    z: Matrix,
    /// Colours in place of those of the numbers, one for each cell.
    colors: Option<Vec<Color>>,
    cells: Cells,
    pub blend: Blend,
    /// How many cells away a cell counts for [`Blend::Sinc`], [`Blend::Lanczos`] and [`Blend::Blackman`].
    pub reach: f64,
    /// Whether colours are blended, and not the numbers that they come from.
    pub blend_colors: bool,
    /// How solid each cell is, in place of one for all.
    alphas: Vec<f64>,
    /// The colour of lines between the cells, and their width in points.
    pub edge: Option<(Color, f64)>,
    /// Whether the numbers are written into the cells, if they fit; `None` leaves it to the style.
    pub values: Option<bool>,
    shades: Shades,
    pub common: Common,
}

/// Where the cells are.
#[derive(Clone, Debug, PartialEq)]
enum Cells {
    /// All of one size: where the first column begins and the last one ends, and the same for rows.
    Even([f64; 2], [f64; 2]),
    /// Edges of columns and rows, one more than there are of them.
    Ruled(Vec<f64>, Vec<f64>),
    /// The corners, in one more row and column than there are cells.
    Bent(Vec<f64>, Vec<f64>),
}

common_setters!(Heat);

/// Cells at least this wide and high are parted by a sliver of the slide, as bars of a histogram are.
const PARTED: f64 = 18.0;
/// As many pixels in a point as a cell that is made of many gets, and as a cell that is one of many keeps.
const FINE: f64 = 4.0;
/// More ruled cells than this become a picture.
const MANY: usize = 10_000;

impl Heat {
    pub fn matrix(&self) -> &Matrix {
        &self.z
    }

    /// Where the cells of an image begin and end along `x` and along `y`, if they all have one size. The first of `y` is that of
    /// the first row.
    pub fn extent(&self) -> Option<[[f64; 2]; 2]> {
        match self.cells {
            Cells::Even(x, y) => Some([x, y]),
            _ => None,
        }
    }

    /// Puts an image to another place: see [`extent`](Self::extent).
    pub fn set_extent(&mut self, [x, y]: [[f64; 2]; 2]) -> Result<()> {
        if !matches!(self.cells, Cells::Even(..)) {
            return Err(Error::value("these cells have edges of their own"));
        }
        if x.iter().chain(&y).any(|v| !v.is_finite()) || x[0] == x[1] || y[0] == y[1] {
            return Err(Error::value(
                "an extent is two different numbers along each axis",
            ));
        }
        self.cells = Cells::Even(x, y);
        Ok(())
    }

    /// Other numbers in the same cells. Limits that were not given follow them.
    pub fn set_data(&mut self, z: impl Into<Matrix>) -> Result<()> {
        let z = z.into();
        if self.colors.is_some() || (z.rows, z.cols) != (self.z.rows, self.z.cols) {
            return Err(Error::value(format!(
                "this has {} rows and {} columns of numbers, and not {} and {}",
                self.z.rows, self.z.cols, z.rows, z.cols
            )));
        }
        self.shades.fit(self.shades.norm().clone(), &z.values)?;
        self.z = z;
        Ok(())
    }

    /// How solid each cell is, or nothing for one that is the same for all.
    pub fn set_alphas(&mut self, alphas: Vec<f64>) -> Result<&mut Self> {
        if !alphas.is_empty() && alphas.len() != self.z.values.len() {
            return Err(Error::value(format!(
                "{} cells need as many alphas, not {}",
                self.z.values.len(),
                alphas.len()
            )));
        }
        self.alphas = alphas;
        Ok(self)
    }

    /// The corners of a cell: left bottom, right bottom, right top, left top if both axes go up.
    fn corners(&self, row: usize, col: usize) -> [[f64; 2]; 4] {
        let around = [
            [row, col],
            [row, col + 1],
            [row + 1, col + 1],
            [row + 1, col],
        ];
        around.map(|[r, c]| match &self.cells {
            Cells::Even(x, y) => [
                x[0] + (x[1] - x[0]) * c as f64 / self.z.cols as f64,
                y[0] + (y[1] - y[0]) * r as f64 / self.z.rows as f64,
            ],
            Cells::Ruled(x, y) => [x[c], y[r]],
            Cells::Bent(x, y) => {
                let i = r * (self.z.cols + 1) + c;
                [x[i], y[i]]
            }
        })
    }

    fn cell_colors(&self, style: &Style) -> Vec<Color> {
        let alpha = |i: usize| self.alphas.get(i).copied().unwrap_or(self.common.alpha);
        if let Some(colors) = &self.colors {
            let colors = colors.iter().enumerate();
            return colors.map(|(i, c)| c.fade(alpha(i))).collect();
        }
        let map = self.shades.map(style);
        let fitted = self.shades.fitted();
        let values = self.z.values.iter().enumerate();
        values
            .map(|(i, v)| map.at(fitted.apply(*v)).fade(alpha(i)))
            .collect()
    }

    /// The cells as pixels, `wide` by `high` at most if they are blended or smaller than that.
    fn image(&self, style: &Style, wide: usize, high: usize) -> (usize, usize, Vec<Color>) {
        let (rows, cols) = (self.z.rows, self.z.cols);
        let blended = self.blend != Blend::None;
        let pick = |n: usize, most: usize| if blended || n > most { most } else { n };
        let (w, h) = (pick(cols, wide.max(1)), pick(rows, high.max(1)));
        if (w, h) == (cols, rows) {
            return (w, h, self.cell_colors(style));
        }
        let (across, down) = (
            weights(cols, w, self.blend, self.reach),
            weights(rows, h, self.blend, self.reach),
        );
        // Numbers are blended and then coloured. A gap stays a gap, and does not spread.
        let mix = |channel: &dyn Fn(usize) -> f64, x: usize, y: usize| {
            let (mut sum, mut all) = (0.0, 0.0);
            for (r, a) in &down[y] {
                for (c, b) in &across[x] {
                    let v = channel(r * cols + c);
                    if v.is_finite() {
                        sum += a * b * v;
                        all += a * b;
                    }
                }
            }
            if all > 0.5 { sum / all } else { f64::NAN }
        };
        let places = (0..h).flat_map(|y| (0..w).map(move |x| (x, y)));
        // Cells that are not all as solid are blended as colours, and so are those that have no numbers.
        let own = (self.colors.is_some() || self.blend_colors || !self.alphas.is_empty())
            .then(|| self.cell_colors(style));
        let pixels = if let Some(colors) = &own {
            let byte = |v: f64| v.round().clamp(0.0, 255.0) as u8;
            let color = |(x, y)| Color {
                r: byte(mix(&|i| f64::from(colors[i].r), x, y)),
                g: byte(mix(&|i| f64::from(colors[i].g), x, y)),
                b: byte(mix(&|i| f64::from(colors[i].b), x, y)),
                a: byte(mix(&|i| f64::from(colors[i].a), x, y)),
            };
            places.map(color).collect()
        } else {
            let (map, norm) = (self.shades.map(style), self.shades.fitted());
            let color = |(x, y)| map.at(norm.apply(mix(&|i| self.z.values[i], x, y)));
            places.map(|p| color(p).fade(self.common.alpha)).collect()
        };
        (w, h, pixels)
    }

    /// Draws all cells as one picture, if they are in rows and columns on the page.
    fn draw_picture(
        &self,
        chart: &Chart,
        area: Rect,
        flip: [bool; 2],
        key: f64,
        marks: &mut Marks,
    ) {
        let fine = |length: f64| (length * FINE).ceil().clamp(1.0, 8192.0) as usize;
        if let Some([x, y]) = self.ruled(chart) {
            // Each pixel that can be seen takes the cell that its middle is in.
            let seen = [(0, &x), (1, &y)].map(|(axis, edges)| {
                let [a, b] = [edges[0], edges[edges.len() - 1]].map(|v| chart.limits.unit(axis, v));
                (a.min(b).clamp(0.0, 1.0), a.max(b).clamp(0.0, 1.0))
            });
            let r = chart.rect;
            let area = Rect::new(
                r.x + seen[0].0 * r.w,
                r.bottom() - seen[1].1 * r.h,
                (seen[0].1 - seen[0].0) * r.w,
                (seen[1].1 - seen[1].0) * r.h,
            );
            if area.w <= 0.0 || area.h <= 0.0 {
                return;
            }
            let (wide, high) = (fine(area.w), fine(area.h));
            let value = |axis: usize, i: usize, n: usize| {
                let (from, to) = seen[axis];
                let part = (i as f64 + 0.5) / n as f64;
                chart.limits.value(axis, from + part * (to - from))
            };
            let across: Vec<usize> = (0..wide).map(|i| owner(&x, value(0, i, wide))).collect();
            let down: Vec<usize> = (0..high)
                .rev()
                .map(|i| owner(&y, value(1, i, high)))
                .collect();
            let colors = self.cell_colors(chart.style);
            let cells = down.iter().flat_map(|r| across.iter().map(move |c| (r, c)));
            let pixels = cells.map(|(r, c)| colors[r * self.z.cols + c]).collect();
            marks.push(key, picture(wide, pixels, area).into());
            return;
        }
        let (w, h, mut colors) = self.image(chart.style, fine(area.w), fine(area.h));
        if flip[0] {
            colors.chunks_mut(w).for_each(<[Color]>::reverse);
        }
        if flip[1] {
            colors = colors.chunks(w).rev().flatten().copied().collect();
        }
        debug_assert_eq!(colors.len(), w * h);
        let ends = [
            self.corners(0, 0)[0],
            self.corners(self.z.rows - 1, self.z.cols - 1)[2],
        ];
        marks.push(
            key,
            Shape {
                clip: chart.clip(ends.into_iter()),
                ..Shape::from(picture(w, colors, area))
            },
        );
    }

    /// Draws all cells as one picture that is turned.
    fn draw_turned(
        &self,
        chart: &Chart,
        turned: Affine,
        [x, y]: [&[f64; 2]; 2],
        marks: &mut Marks,
    ) {
        let [a, b, c, d, ..] = turned.0;
        let (wide, high) = (
            (x[1] - x[0]).abs() * a.hypot(b),
            (y[1] - y[0]).abs() * c.hypot(d),
        );
        let fine = |length: f64| (length * FINE).ceil().clamp(1.0, 8192.0) as usize;
        let (w, _, colors) = self.image(chart.style, fine(wide), fine(high));
        // The first row of the picture is at the first end of `y`.
        let straight = Affine([x[1] - x[0], 0.0, 0.0, y[1] - y[0], x[0], y[0]]);
        let ends = [[x[0], y[0]], [x[1], y[0]], [x[1], y[1]], [x[0], y[1]]];
        let picture = Picture {
            turned: Some(straight.then(turned)),
            ..picture(w, colors, Rect::new(0.0, 0.0, 1.0, 1.0))
        };
        marks.push(
            self.common.zorder,
            Shape {
                clip: chart.clip(ends.into_iter()),
                ..Shape::from(picture)
            },
        );
    }

    /// The edges of columns and rows, unless the cells have one size on the page.
    fn ruled(&self, chart: &Chart) -> Option<[Vec<f64>; 2]> {
        let linear = |axis| chart.is_moved() || *chart.limits.scale(axis) == Scale::Linear;
        let edges = |ends: &[f64; 2], n: usize| {
            let at = |i: usize| ends[0] + (ends[1] - ends[0]) * i as f64 / n as f64;
            (0..=n).map(at).collect()
        };
        match &self.cells {
            Cells::Ruled(x, y) => Some([x.clone(), y.clone()]),
            Cells::Even(x, y) if !(linear(0) && linear(1)) => {
                Some([edges(x, self.z.cols), edges(y, self.z.rows)])
            }
            _ => None,
        }
    }

    /// Draws each cell as a shape of its own.
    fn draw_cells(&self, chart: &Chart, parted: bool, marks: &mut Marks) {
        let (rows, cols) = (self.z.rows, self.z.cols);
        let colors = self.cell_colors(chart.style);
        let round = chart.space.is_round();
        let flat = chart.space.is_flat() && !round;
        for row in 0..rows {
            for col in 0..cols {
                let color = colors[row * cols + col];
                let corners = self.corners(row, col);
                let places: Vec<Place> = corners
                    .iter()
                    .filter_map(|c| chart.place([c[0], c[1], 0.0], self.common.zorder))
                    .collect();
                let &[a, b, c, d] = places.as_slice() else {
                    continue;
                };
                if color.a == 0 && self.edge.is_none() {
                    continue;
                }
                let key = places.iter().map(|p| p.1).sum::<f64>() / 4.0;
                let mut quad = [a.0, b.0, c.0, d.0];
                if parted {
                    quad = pull(quad, -0.5, [true; 4]);
                } else if flat && color.a == 255 && self.edge.is_none() {
                    // A point further, under the cells that come later, so that no gap shows between two of them.
                    quad = pull(quad, 1.0, [false, col + 1 < cols, row + 1 < rows, false]);
                }
                let edge = self
                    .edge
                    .map(|(color, width)| Stroke::solid(color.fade(self.common.alpha), width));
                let path = match chart.outline(&corners) {
                    Some(path) if round => path,
                    _ => Path::polygon(&quad),
                };
                // Sides that are parts of circles can't be moved, so a thin line closes the gaps.
                let closed = (round && color.a == 255).then(|| Stroke::solid(color, 0.5));
                let shape = Shape {
                    clip: chart.clip(corners.into_iter()),
                    stroke: edge.or(closed),
                    ..Shape::filled(path, color)
                };
                marks.push(key, shape);
            }
        }
    }

    /// The numbers in the cells, with fewer digits if that is what fits, or none at all.
    fn draw_values(&self, chart: &Chart, size: [f64; 2], key: f64, marks: &mut Marks) {
        let (cols, text) = (self.z.cols, chart.style.text_size);
        let origin = Point::new(0.0, 0.0);
        let fits = |label: &Shape| {
            let wide = label.path.bounds().map_or(0.0, |b| b.w);
            wide + 0.35 * text <= size[0]
        };
        if LINE * text > size[1] {
            return;
        }
        let written = [1.0, 10.0].into_iter().find_map(|rough| {
            let words = self.words(rough);
            let labels = words.iter().map(|w| chart.label(w, origin, 0.5, false));
            let labels: Vec<Option<Shape>> = labels.collect();
            labels.iter().flatten().all(fits).then_some(labels)
        });
        let colors = self.cell_colors(chart.style);
        for (i, label) in written.into_iter().flatten().enumerate() {
            let corners = self.corners(i / cols, i % cols);
            let [x, y] = [0, 1].map(|d| corners.iter().map(|c| c[d]).sum::<f64>() / 4.0);
            let place = chart.place([x, y, 0.0], 0.0).filter(|_| chart.shown(x, y));
            let Some((label, (at, _))) = label.zip(place) else {
                continue;
            };
            let under = colors[i].over(chart.style.paper);
            let color = Color::hex(if under.is_light() { 0x191919 } else { 0xffffff });
            let middle = Point::new(at.x, at.y + CAP * text / 2.0);
            let shape = Shape {
                fill: Some(color),
                ..label.moved(1.0, 0.0, middle)
            };
            marks.push(key, shape);
        }
    }

    /// The numbers as words with the same number of decimals, empty for gaps.
    fn words(&self, rough: f64) -> Vec<String> {
        let fitted = self.shades.fitted();
        let span = (fitted.max() - fitted.min()) * rough;
        let word = |v: &f64| {
            if v.is_finite() {
                ticks::value(*v, span)
            } else {
                String::new()
            }
        };
        let mut words: Vec<String> = self.z.values.iter().map(word).collect();
        let decimals = |w: &str| w.split_once('.').map_or(0, |w| w.1.len());
        let plain = |w: &&mut String| !w.is_empty() && !w.contains('×');
        let most = words
            .iter_mut()
            .filter(plain)
            .map(|w| decimals(w))
            .max()
            .unwrap_or(0);
        for word in words.iter_mut().filter(plain) {
            let missing = most - decimals(word);
            if missing == most && most > 0 {
                word.push('.');
            }
            word.push_str(&"0".repeat(missing));
        }
        words
    }
}

/// Moves the sides of a four-sided shape out by `by` points, or in if that is negative. The sides are those after the first
/// corner, the second, ...
fn pull(quad: [Point; 4], by: f64, sides: [bool; 4]) -> [Point; 4] {
    let middle = Point::new(
        quad.iter().map(|p| p.x).sum::<f64>() / 4.0,
        quad.iter().map(|p| p.y).sum::<f64>() / 4.0,
    );
    let mut out = quad;
    for side in (0..4).filter(|s| sides[*s]) {
        let (a, b) = (quad[side], quad[(side + 1) % 4]);
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let length = dx.hypot(dy);
        if length < 1e-9 {
            continue;
        }
        // Away from the middle.
        let sign = if (middle.x - a.x) * dy - (middle.y - a.y) * dx > 0.0 {
            -1.0
        } else {
            1.0
        };
        let (nx, ny) = (sign * dy / length * by, -sign * dx / length * by);
        for k in [side, (side + 1) % 4] {
            out[k] = Point::new(out[k].x + nx, out[k].y + ny);
        }
    }
    out
}

/// Which of `from` cells each of `to` pixels is made of, and how much of each.
fn weights(from: usize, to: usize, blend: Blend, wide: f64) -> Vec<Vec<(usize, f64)>> {
    let scale = from as f64 / to as f64;
    let last = from as i64 - 1;
    let one = |i: usize| {
        if scale > 1.0 {
            // Smaller: the mean of all that it covers.
            let (start, end) = (i as f64 * scale, (i + 1) as f64 * scale);
            let cells = start as usize..(end.ceil() as usize).min(from);
            return cells
                .map(|c| (c, (end.min(c as f64 + 1.0) - start.max(c as f64)) / scale))
                .filter(|w| w.1 > 1e-9)
                .collect();
        }
        let at = (i as f64 + 0.5) * scale - 0.5;
        if blend == Blend::None {
            return vec![(((at + 0.5).floor() as i64).clamp(0, last) as usize, 1.0)];
        }
        let reach = blend.reach(wide);
        let near = (at - reach).ceil() as i64..=(at + reach).floor() as i64;
        let near: Vec<(i64, f64)> = near
            .map(|c| (c, blend.weight(at - c as f64, wide)))
            .collect();
        let all: f64 = near.iter().map(|w| w.1).sum();
        near.into_iter()
            .map(|(c, w)| (c.clamp(0, last) as usize, w / all))
            .collect()
    };
    (0..to).map(one).collect()
}

/// Which cell between these edges a value is in.
fn owner(edges: &[f64], v: f64) -> usize {
    let up = edges[edges.len() - 1] > edges[0];
    let before = edges.partition_point(|e| if up { *e <= v } else { *e >= v });
    before.clamp(1, edges.len() - 1) - 1
}

fn picture(width: usize, colors: Vec<Color>, area: Rect) -> Picture {
    Picture {
        image: Arc::new(Image {
            width: width as u32,
            height: (colors.len() / width) as u32,
            pixels: colors.iter().flat_map(|c| [c.r, c.g, c.b, c.a]).collect(),
        }),
        area,
        smooth: false,
        turned: None,
    }
}

/// Edges halfway between middles, and as far beyond the first and the last.
fn edges_around(middles: &[f64]) -> Vec<f64> {
    let n = middles.len();
    if n < 2 {
        return middles.iter().flat_map(|m| [m - 0.5, m + 0.5]).collect();
    }
    let inner = middles.windows(2).map(|m| (m[0] + m[1]) / 2.0);
    let first = middles[0] - (middles[1] - middles[0]) / 2.0;
    let last = middles[n - 1] + (middles[n - 1] - middles[n - 2]) / 2.0;
    std::iter::once(first).chain(inner).chain([last]).collect()
}

/// The same for middles of `rows` rows: corners of all cells.
fn corners_around(middles: &[f64], rows: usize) -> Vec<f64> {
    let cols = middles.len() / rows;
    let wide: Vec<f64> = middles.chunks(cols).flat_map(edges_around).collect();
    let columns: Vec<Vec<f64>> = (0..=cols)
        .map(|c| {
            edges_around(
                &wide
                    .iter()
                    .skip(c)
                    .step_by(cols + 1)
                    .copied()
                    .collect::<Vec<_>>(),
            )
        })
        .collect();
    (0..=rows)
        .flat_map(|r| columns.iter().map(move |c| c[r]))
        .collect()
}

fn goes_one_way(v: &[f64]) -> bool {
    let all = |f: fn(f64, f64) -> bool| v.windows(2).all(|w| f(w[0], w[1]));
    v.iter().all(|v| v.is_finite()) && (all(|a, b| a < b) || all(|a, b| a > b))
}

fn is_even(v: &[f64]) -> bool {
    let n = v.len() - 1;
    let step = (v[n] - v[0]) / n as f64;
    (0..n).all(|i| (v[i] - (v[0] + i as f64 * step)).abs() <= step.abs() * 1e-6)
}

impl Axes {
    /// A matrix as a picture, with square cells and the first row on top. The middles of the cells are at 0, 1, 2, ...
    pub fn imshow(&mut self, z: impl Into<Matrix>) -> Result<&mut Heat> {
        self.imshow_in(z, None, None, true)
    }

    /// [`imshow`](Self::imshow) of colours: one for each cell, row by row.
    pub fn imshow_colors(&mut self, cols: usize, colors: Vec<Color>) -> Result<&mut Heat> {
        let rows = colors.len().checked_div(cols).unwrap_or(0);
        let z = Matrix::new(rows, cols, vec![0.0; colors.len()])?;
        self.imshow_in(z, Some(colors), None, true)
    }

    /// The general form. `colors` are drawn in place of the numbers, `extent` is the left, right, bottom and top end, and
    /// `down` puts the first row on top.
    pub fn imshow_in(
        &mut self,
        z: impl Into<Matrix>,
        colors: Option<Vec<Color>>,
        extent: Option<[f64; 4]>,
        down: bool,
    ) -> Result<&mut Heat> {
        let z = z.into();
        let (right, far) = (z.cols as f64 - 0.5, z.rows as f64 - 0.5);
        let vertical = if down { [far, -0.5] } else { [-0.5, far] };
        let [l, r, b, t] = extent.unwrap_or([-0.5, right, vertical[0], vertical[1]]);
        if !([l, r, b, t].iter().all(|v| v.is_finite()) && l != r && b != t) {
            return Err(Error::value(
                "an extent is four numbers: left and right, and bottom and top, that differ",
            ));
        }
        let cells = Cells::Even([l, r], if down { [t, b] } else { [b, t] });
        // Other data does not add room around a picture.
        for (axis, ends) in [(&mut self.x, [l, r]), (&mut self.y, [b, t])] {
            if axis.limits == (None, None) {
                axis.limits = (Some(ends[0]), Some(ends[1]));
            }
        }
        self.aspect = self.aspect.or(Some(1.0));
        self.add_heat(z, colors, cells)
    }

    /// A matrix as coloured cells. `x` and `y` are the edges of columns and rows, or the middles if there are as many as
    /// columns and rows. For a bent grid they have a value for each corner, or for each middle.
    pub fn pcolormesh(&mut self, x: &[f64], y: &[f64], z: impl Into<Matrix>) -> Result<&mut Heat> {
        let z = z.into();
        let (rows, cols) = (z.rows, z.cols);
        let corners = (rows + 1) * (cols + 1);
        let given = (x.len(), y.len());
        let (x, y) = if given == (cols + 1, rows + 1) || given == (corners, corners) {
            (x.to_vec(), y.to_vec())
        } else if given == (cols, rows) {
            (edges_around(x), edges_around(y))
        } else if given == (rows * cols, rows * cols) {
            (corners_around(x, rows), corners_around(y, rows))
        } else {
            return Err(Error::value(format!(
                "x and y have {} and {} values for {rows} rows and {cols} columns: give the edges, one more than there are of \
                 each, or the middles",
                x.len(),
                y.len()
            )));
        };
        // A grid that is written in full and not bent has the same columns in each row, and the same rows in each column.
        let bent = x.len() == corners;
        let straight = bent
            && x.chunks(cols + 1).all(|row| row == &x[..=cols])
            && y.chunks(cols + 1)
                .all(|row| row.iter().all(|v| *v == row[0]));
        let (x, y) = if straight {
            let first = y.iter().copied().step_by(cols + 1).collect();
            (x[..=cols].to_vec(), first)
        } else {
            (x, y)
        };
        let cells = if bent && !straight {
            Cells::Bent(x, y)
        } else if !(goes_one_way(&x) && goes_one_way(&y)) {
            return Err(Error::value("x and y go only up, or only down"));
        } else if is_even(&x) && is_even(&y) {
            Cells::Even([x[0], x[cols]], [y[0], y[rows]])
        } else {
            Cells::Ruled(x, y)
        };
        self.add_heat(z, None, cells)
    }

    fn add_heat(
        &mut self,
        z: Matrix,
        colors: Option<Vec<Color>>,
        cells: Cells,
    ) -> Result<&mut Heat> {
        if z.values.is_empty() {
            return Err(Error::value("the matrix is empty"));
        }
        let shades = Shades::new(&z.values)?;
        let common = self.common_without_series(0.5);
        let (blend, edge, values) = Default::default();
        Ok(self.add(Heat {
            z,
            colors,
            cells,
            blend,
            reach: 4.0,
            blend_colors: false,
            alphas: Vec::new(),
            edge,
            values,
            shades,
            common,
        }))
    }

    /// What an artist starts with that has no place in the style's cycle.
    pub(super) fn common_without_series(&mut self, zorder: f64) -> Common {
        let common = self.common(zorder);
        self.next_series -= 1;
        common
    }
}

impl Shaded for Heat {
    fn shades(&self) -> &Shades {
        &self.shades
    }

    fn shades_mut(&mut self) -> &mut Shades {
        &mut self.shades
    }

    fn numbers(&self) -> Option<&[f64]> {
        self.colors.is_none().then_some(&self.z.values)
    }

    fn set_norm(&mut self, norm: Norm) -> Result<()> {
        self.shades.fit(norm, &self.z.values)
    }
}

impl Artist for Heat {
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

    fn extent(&self, axis: usize, scope: Scope, extent: &mut Extent) {
        if axis > 1 {
            return extent.add(0.0);
        }
        match &self.cells {
            Cells::Even(x, y) => {
                let (ends, n) = ([x, y][axis], [self.z.cols, self.z.rows][axis] as f64);
                ends.iter().for_each(|v| extent.reach(*v));
                if !ends.iter().all(|v| scope.scale.holds(*v)) {
                    // From the first edge that has a place on the axis.
                    let edge = |i: usize| ends[0] + (ends[1] - ends[0]) * i as f64 / n;
                    (0..=n as usize).for_each(|i| extent.reach(edge(i)));
                }
                // Cells may be about whole numbers, or between them.
                let step = (ends[1] - ends[0]) / n;
                let middles = (ends[0] + step / 2.0).fract() == 0.0;
                extent.add_whole(if middles { step } else { ends[0] });
                extent.add_whole(step);
            }
            Cells::Ruled(x, y) | Cells::Bent(x, y) => {
                [x, y][axis].iter().for_each(|v| extent.add(*v))
            }
        }
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let (rows, cols) = (self.z.rows, self.z.cols);
        let corner = |p: [f64; 2]| chart.place([p[0], p[1], 0.0], self.common.zorder);
        let ends = (
            corner(self.corners(0, 0)[0]),
            corner(self.corners(rows - 1, cols - 1)[2]),
        );
        let (true, false, (Some((a, key)), Some((b, _)))) = (
            chart.space.is_flat() && !chart.space.is_round(),
            matches!(self.cells, Cells::Bent(..)),
            ends,
        ) else {
            return self.draw_cells(chart, false, marks);
        };
        // Turned or slanted, or along a way that bends.
        let turned = chart.turned().filter(|t| t.0[1] != 0.0 || t.0[2] != 0.0);
        if let (Some(turned), Cells::Even(x, y)) = (turned, &self.cells) {
            return self.draw_turned(chart, turned, [x, y], marks);
        }
        if chart.is_moved() && (chart.turned().is_none() || matches!(self.cells, Cells::Ruled(..)))
        {
            return self.draw_cells(chart, false, marks);
        }
        let area = Rect::from_corners(a, b);
        let size = [area.w / cols as f64, area.h / rows as f64];
        let even = self.ruled(chart).is_none();
        let parted = even
            && self.blend == Blend::None
            && self.colors.is_none()
            && self.edge.is_none()
            && size[0].min(size[1]) >= PARTED;
        if parted || self.edge.is_some() || (!even && rows * cols <= MANY) {
            self.draw_cells(chart, parted, marks);
        } else {
            self.draw_picture(chart, area, [b.x < a.x, b.y < a.y], key, marks);
        }
        if self.colors.is_none() && even && self.values.unwrap_or(chart.style.values) {
            self.draw_values(chart, size, key, marks);
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let color = self.shades.map(chart.style).at(0.5).fade(self.common.alpha);
        let square = Rect::new(area.x + (area.w - area.h) / 2.0, area.y, area.h, area.h);
        out.push(Shape::filled(Path::rect(square), color));
    }

    fn covers(&self) -> bool {
        true
    }

    fn colors(&self, style: &Style, _: &Look) -> Option<Colors<'_>> {
        self.colors
            .is_none()
            .then(|| self.shades.colors(style, self.common.alpha))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixels_take_all_of_what_they_cover() {
        for (from, to) in [(7, 3), (3, 7), (5, 5), (100, 33)] {
            for blend in [Blend::None, Blend::Linear, Blend::Cubic] {
                for cells in weights(from, to, blend, 4.0) {
                    let sum: f64 = cells.iter().map(|c| c.1).sum();
                    assert!((sum - 1.0).abs() < 1e-9, "{from} {to} {blend:?}");
                    assert!(cells.iter().all(|c| c.0 < from));
                }
            }
        }
        assert_eq!(weights(4, 2, Blend::None, 4.0)[1], [(2, 0.5), (3, 0.5)]);
    }

    #[test]
    fn middles_become_edges() {
        assert_eq!(edges_around(&[1.0, 2.0, 4.0]), [0.5, 1.5, 3.0, 5.0]);
        assert_eq!(edges_around(&[3.0]), [2.5, 3.5]);
        // Two rows and two columns, the second row moved to the right.
        let corners = corners_around(&[0.0, 1.0, 1.0, 2.0], 2);
        assert_eq!(corners, [-1.0, 0.0, 1.0, 0.0, 1.0, 2.0, 1.0, 2.0, 3.0]);
        let middles = [0.5, 1.5, 2.5, 3.5];
        assert_eq!(middles.map(|v| owner(&[0.0, 1.0, 4.0], v)), [0, 1, 1, 1]);
        assert_eq!(middles.map(|v| owner(&[4.0, 1.0, 0.0], v)), [1, 0, 0, 0]);
    }

    #[test]
    fn sides_move_out_whichever_way_the_corners_run() {
        let p = Point::new;
        let square = [p(0.0, 0.0), p(4.0, 0.0), p(4.0, 4.0), p(0.0, 4.0)];
        let wide = [p(0.0, 0.0), p(5.0, 0.0), p(5.0, 4.0), p(0.0, 4.0)];
        assert_eq!(pull(square, 1.0, [false, true, false, false]), wide);
        let [a, b, c, d] = square;
        let [e, f, g, h] = wide;
        assert_eq!(
            pull([a, d, c, b], 1.0, [false, false, true, false]),
            [e, h, g, f]
        );
    }

    #[test]
    fn a_straight_grid_written_in_full_is_found() {
        let mut ax = Axes::default();
        let z = Matrix::from_fn(2, 2, |r, c| (r + c) as f64);
        let (x, y) = (
            [0.0, 1.0, 3.0].repeat(3),
            [0.0, 1.0, 2.0].map(|v| [v; 3]).concat(),
        );
        let heat = ax.pcolormesh(&x, &y, z.clone()).unwrap();
        assert_eq!(
            heat.cells,
            Cells::Ruled(vec![0.0, 1.0, 3.0], vec![0.0, 1.0, 2.0])
        );
        for (x, y) in [
            (vec![0.0; 3], vec![0.0, 1.0, 2.0]),
            (vec![0.0; 5], vec![0.0; 3]),
        ] {
            assert!(ax.pcolormesh(&x, &y, z.clone()).is_err());
        }
        assert!(ax.imshow(Matrix::from_fn(0, 3, |_, _| 0.0)).is_err());
    }
}
