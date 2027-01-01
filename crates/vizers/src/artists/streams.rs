use super::scale::{Shaded, Shades};
use super::{Artist, Colors, Common, Scope, common_setters};
use crate::axes::Axes;
use crate::color::{Color, Paint};
use crate::error::{Error, Result};
use crate::geom::{Path, Point, Rect};
use crate::layout::{Chart, Extent, Marks};
use crate::matrix::Matrix;
use crate::norm::Norm;
use crate::scene::{Shape, Stroke};
use crate::stat::{Lattice, Streaming, stream_lines};
use crate::style::{Dash, Look, Style};

/// Lines that follow a field of arrows, such as the flow around something.
#[derive(Clone, Debug)]
pub struct Streams {
    grid: Lattice,
    /// The points of each line, in steps of the grid.
    lines: Vec<Vec<[f64; 2]>>,
    pub color: Option<Paint>,
    pub width: Option<f64>,
    pub dash: Dash,
    /// Widths in points on the grid, where they change along a line.
    widths: Option<Matrix>,
    /// How many heads each line has, and how large they are beside the usual ones.
    pub heads: usize,
    pub head_size: f64,
    /// Whether the heads are two lines, and not full.
    pub open_heads: bool,
    /// Numbers on the grid that decide the colours.
    numbers: Option<Matrix>,
    shades: Shades,
    pub common: Common,
}

common_setters!(Streams);

impl Streams {
    pub fn color(&mut self, color: impl Into<Paint>) -> &mut Self {
        self.color = Some(color.into());
        self
    }

    /// The points of each line, in units of the data.
    pub fn lines(&self) -> Vec<Vec<[f64; 2]>> {
        let data = |line: &Vec<[f64; 2]>| line.iter().map(|p| self.grid.data(*p)).collect();
        self.lines.iter().map(data).collect()
    }

    fn on_grid(&self, what: &str, values: &Matrix) -> Result<()> {
        if (values.cols, values.rows) == (self.grid.size[0], self.grid.size[1]) {
            return Ok(());
        }
        Err(Error::value(format!(
            "the {what} are on the same grid as the arrows"
        )))
    }

    /// Colours the lines by numbers on the grid of the arrows.
    pub fn set_numbers(&mut self, numbers: Matrix) -> Result<&mut Self> {
        self.on_grid("numbers", &numbers)?;
        self.shades
            .fit(self.shades.norm().clone(), &numbers.values)?;
        self.numbers = Some(numbers);
        Ok(self)
    }

    /// Widths in points on the grid of the arrows.
    pub fn set_widths(&mut self, widths: Matrix) -> Result<&mut Self> {
        self.on_grid("widths", &widths)?;
        self.widths = Some(widths);
        Ok(self)
    }
}

/// The head of an arrow that goes to `way`, with its middle at `at`.
fn head(at: Point, way: Point, size: f64, open: bool) -> Option<Path> {
    let long = way.x.hypot(way.y);
    if long.is_nan() || long < 1e-9 {
        return None;
    }
    let (ux, uy) = (way.x / long, way.y / long);
    let corner = |along: f64, across: f64| {
        Point::new(
            at.x + size * (along * ux - across * uy),
            at.y + size * (along * uy + across * ux),
        )
    };
    if open {
        let mut path = Path::new();
        path.line_through(&[corner(-0.45, 0.42), corner(0.55, 0.0), corner(-0.45, -0.42)]);
        return Some(path);
    }
    Some(Path::polygon(&[
        corner(0.55, 0.0),
        corner(-0.45, 0.42),
        corner(-0.27, 0.0),
        corner(-0.45, -0.42),
    ]))
}

impl Axes {
    /// Lines along the arrows with the parts `u` and `v`, which have a row for each of `y` and a column for each of `x`.
    pub fn streamplot(
        &mut self,
        x: &[f64],
        y: &[f64],
        u: impl Into<Matrix>,
        v: impl Into<Matrix>,
        how: &Streaming,
    ) -> Result<&mut Streams> {
        let grid = Lattice::new(x, y)?;
        let lines = stream_lines(grid, &u.into(), &v.into(), how)?;
        let common = self.common(2.0);
        let (color, width, dash, widths, numbers) = Default::default();
        Ok(self.add(Streams {
            grid,
            lines,
            color,
            width,
            dash,
            widths,
            heads: 1,
            head_size: 1.0,
            open_heads: false,
            numbers,
            shades: Shades::plain(),
            common,
        }))
    }
}

impl Shaded for Streams {
    fn shades(&self) -> &Shades {
        &self.shades
    }

    fn shades_mut(&mut self) -> &mut Shades {
        &mut self.shades
    }

    fn numbers(&self) -> Option<&[f64]> {
        self.numbers.as_ref().map(|m| m.values.as_slice())
    }

    fn set_norm(&mut self, norm: Norm) -> Result<()> {
        let Some(numbers) = &self.numbers else {
            return Err(Error::value(
                "these lines have no numbers to colour them by",
            ));
        };
        self.shades.fit(norm, &numbers.values)
    }
}

impl Artist for Streams {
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
        if axis > 1 {
            return extent.add(0.0);
        }
        self.grid.ends(axis).into_iter().for_each(|v| extent.add(v));
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let key = self.common.zorder;
        let map = self.shades.map(chart.style);
        let fixed = chart.color(self.color, &self.common);
        let usual = self.width.unwrap_or(0.6 * chart.style.line_width);
        let look = |p: [f64; 2]| -> (Color, f64) {
            let color = self.numbers.as_ref().map_or(fixed, |n| {
                let v = self.grid.sample(&n.values, p);
                map.at(self.shades.fitted().apply(v))
                    .fade(self.common.alpha)
            });
            let width = self.widths.as_ref().map_or(usual, |w| {
                let w = self.grid.sample(&w.values, p);
                // In steps that can't be seen, so that pieces of a line can be one.
                if w.is_finite() {
                    (w.max(0.0) * 8.0).round() / 8.0
                } else {
                    0.0
                }
            });
            (color, width)
        };
        for line in &self.lines {
            let data: Vec<[f64; 2]> = line.iter().map(|p| self.grid.data(*p)).collect();
            let place = |p: &[f64; 2]| chart.place([p[0], p[1], 0.0], key).map(|p| p.0);
            let Some(points) = data.iter().map(place).collect::<Option<Vec<Point>>>() else {
                continue;
            };
            let clip = chart.clip(data.iter().copied());
            let looks: Vec<(Color, f64)> = line.iter().map(|p| look(*p)).collect();
            // Pieces of one look are one line.
            let mut from = 0;
            while from + 1 < points.len() {
                let mut to = from + 1;
                while to + 1 < points.len() && looks[to] == looks[from] {
                    to += 1;
                }
                let (color, width) = looks[from];
                if width > 0.0 && self.dash != Dash::None {
                    let mut path = Path::new();
                    path.line_through(&points[from..=to]);
                    let stroke = Stroke {
                        dash: self.dash.lengths(width),
                        // Round ends of pieces that are seen through would be dots.
                        round: self.dash == Dash::Solid && color.a == 255,
                        ..Stroke::solid(color, width)
                    };
                    marks.push(
                        key,
                        Shape {
                            clip: clip.clone(),
                            ..Shape::stroked(path, stroke)
                        },
                    );
                }
                from = to;
            }
            // The heads are evenly along the line, as it is long in the data.
            let mut along = vec![0.0];
            for p in data.windows(2) {
                along.push(along[along.len() - 1] + (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]));
            }
            let whole = along[along.len() - 1];
            for k in 1..=self.heads {
                let at = whole * k as f64 / (self.heads + 1) as f64;
                let i = along
                    .partition_point(|a| *a < at)
                    .clamp(1, points.len() - 1);
                let (a, b) = (points[i - 1], points[i]);
                let middle = Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
                let (color, width) = looks[i - 1];
                let size = (4.5 + 2.2 * width) * self.head_size;
                if let Some(path) = head(
                    middle,
                    Point::new(b.x - a.x, b.y - a.y),
                    size,
                    self.open_heads,
                ) {
                    let shape = if self.open_heads {
                        Shape::stroked(path, Stroke::solid(color, width))
                    } else {
                        Shape::filled(path, color)
                    };
                    let clip = clip.clone();
                    marks.push(key, Shape { clip, ..shape });
                }
            }
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let color = match &self.numbers {
            Some(_) => self.shades.map(chart.style).at(0.5).fade(self.common.alpha),
            None => chart.color(self.color, &self.common),
        };
        let y = area.y + area.h / 2.0;
        let width = self.width.unwrap_or(0.6 * chart.style.line_width);
        let line = Path::segment(Point::new(area.x, y), Point::new(area.right(), y));
        out.push(Shape::stroked(line, Stroke::solid(color, width)));
        let middle = Point::new(area.x + area.w / 2.0, y);
        if let Some(path) = head(middle, Point::new(1.0, 0.0), 4.5 + 2.2 * width, false) {
            out.push(Shape::filled(path, color));
        }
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
