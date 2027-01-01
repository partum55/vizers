use super::scale::{ColorBar, Filling, Shaded, Shades, turned};
use super::{Artist, Common, Scope, common_setters, on, pick};
use crate::axes::Axes;
use crate::color::{Color, Paint};
use crate::contour::{Curve, Grid, log_levels, round_levels};
use crate::error::{Error, Result};
use crate::geom::{Path, Point, Rect};
use crate::hatch::Hatch;
use crate::layout::{Chart, Extent, Marks};
use crate::matrix::Matrix;
use crate::norm::{Norm, Spread};
use crate::scene::{Clip, Shape, Stroke};
use crate::style::{Dash, Style};
use crate::text::CAP;
use crate::ticks;

/// Lines along which numbers on a grid are equal, or the bands between them.
#[derive(Clone, Debug)]
pub struct Contours {
    x: Vec<f64>,
    y: Vec<f64>,
    z: Matrix,
    filled: bool,
    wanted: Levels,
    levels: Vec<f64>,
    beyond: (bool, bool),
    /// In place of the colours of the numbers, in turn.
    pub colors: Vec<Paint>,
    /// One for all lines, or one for each; empty for the width of the style.
    pub widths: Vec<f64>,
    /// `None` is solid, and dashed below zero where all lines have one colour.
    pub dash: Option<Dash>,
    /// Of the lines below zero where all have one colour and no dashes of their own.
    pub negative_dash: Dash,
    /// Of each line, in turn, in place of `dash`.
    pub dashes: Vec<Dash>,
    /// Patterns for the bands, in turn.
    pub hatches: Vec<Option<Hatch>>,
    /// Numbers on the lines, if there are any.
    pub labels: Option<LineLabels>,
    shades: Shades,
    pub common: Common,
}

/// The values that contours are drawn for.
#[derive(Clone, Debug, PartialEq)]
pub enum Levels {
    /// About this many, at round numbers.
    About(usize),
    At(Vec<f64>),
}

/// Numbers written on contour lines, each in a gap of its line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LineLabels {
    /// In points; `None` is a little smaller than other words.
    pub size: Option<f64>,
    /// Only on these levels; empty for all.
    pub levels: Vec<f64>,
    /// Words in place of the numbers, one for each of the levels that have labels.
    pub words: Vec<String>,
}

common_setters!(Contours);

impl Contours {
    /// Other levels.
    pub fn set_levels(&mut self, levels: Levels) -> Result<&mut Self> {
        self.wanted = levels;
        self.settle(self.shades.norm().clone())?;
        Ok(self)
    }

    /// Whether what is below the first level and above the last one is filled too.
    pub fn set_beyond(&mut self, below: bool, above: bool) -> Result<&mut Self> {
        self.beyond = (below, above);
        self.settle(self.shades.norm().clone())?;
        Ok(self)
    }

    /// The levels that are drawn.
    pub fn levels(&self) -> &[f64] {
        &self.levels
    }

    pub fn is_filled(&self) -> bool {
        self.filled
    }

    /// Finds the levels, and the colours for them.
    fn settle(&mut self, norm: Norm) -> Result<()> {
        let levels = match &self.wanted {
            Levels::At(levels) => levels.clone(),
            Levels::About(count) => {
                let log = norm.spread == Spread::Log;
                let seen = self
                    .z
                    .values
                    .iter()
                    .filter(|v| v.is_finite() && (!log || **v > 0.0));
                let (min, max) = seen.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
                    (a.min(*v), b.max(*v))
                });
                let all = if log {
                    log_levels(min, max, *count)
                } else {
                    round_levels(min, max, *count)
                };
                // Bands for what is beyond begin where the data still is.
                let skip = [
                    self.beyond.0 && all.len() > 3,
                    self.beyond.1 && all.len() > 4,
                ]
                .map(usize::from);
                all[skip[0]..all.len() - skip[1]].to_vec()
            }
        };
        if !levels.iter().all(|v| v.is_finite()) || levels.windows(2).any(|l| l[0] >= l[1]) {
            return Err(Error::value("levels are numbers that go up"));
        }
        if self.filled && levels.len() < 2 && matches!(self.wanted, Levels::At(_)) {
            return Err(Error::value("bands need at least two levels"));
        }
        self.shades.fit(norm, &levels)?;
        self.levels = levels;
        Ok(())
    }

    fn grid(&self) -> Option<Grid<'_>> {
        Grid::new(&self.x, &self.y, &self.z).ok()
    }

    fn shade(&self, v: f64, chart: &Chart) -> Color {
        let fitted = self.shades.fitted();
        // One level alone is in the middle of the map.
        let t = if fitted.min() == fitted.max() {
            0.5
        } else {
            fitted.apply(v)
        };
        self.shades.map(chart.style).at(t).fade(self.common.alpha)
    }

    fn line_look(&self, i: usize, chart: &Chart) -> Stroke {
        let level = self.levels[i];
        let (width, color) = (
            pick(&self.widths, i).unwrap_or(chart.style.line_width * 0.7),
            match self.colors.get(i % self.colors.len().max(1)) {
                Some(paint) => chart.color(Some(*paint), &self.common),
                None => self.shade(level, chart),
            },
        );
        let own = (!self.dashes.is_empty()).then(|| &self.dashes[i % self.dashes.len()]);
        let dash = match own.or(self.dash.as_ref()) {
            Some(dash) => dash.clone(),
            None if self.colors.len() == 1 && level < 0.0 => self.negative_dash.clone(),
            None => Dash::Solid,
        };
        Stroke {
            dash: dash.lengths(width),
            round: dash == Dash::Solid,
            ..Stroke::solid(color, width)
        }
    }

    /// The bands from the lowest to the highest: where each begins and ends, and its colour.
    fn bands(&self, chart: &Chart) -> Vec<(f64, f64, Color)> {
        let Some((first, last)) = self.levels.first().zip(self.levels.last()) else {
            return Vec::new();
        };
        let mut edges = self.levels.clone();
        if self.beyond.0 {
            edges.insert(0, f64::NEG_INFINITY);
        }
        if self.beyond.1 {
            edges.push(f64::INFINITY);
        }
        let log = self.shades.fitted().spread() == &Spread::Log;
        let bands = edges.windows(2).enumerate().map(|(i, e)| {
            let middle = if e[0] < *first {
                f64::NEG_INFINITY
            } else if e[1] > *last {
                f64::INFINITY
            } else if log {
                (e[0] * e[1]).sqrt()
            } else {
                (e[0] + e[1]) / 2.0
            };
            let color = match self.colors.get(i % self.colors.len().max(1)) {
                Some(paint) => chart.area_color(Some(*paint), &self.common),
                None => self.band_shade(middle, chart),
            };
            (e[0], e[1], color)
        });
        bands.collect()
    }

    /// The colour of a band: beyond the limits it is that for values there, even on a scale that knows only numbers over zero.
    fn band_shade(&self, middle: f64, chart: &Chart) -> Color {
        if middle.is_finite() {
            return self.shade(middle, chart);
        }
        let t = if middle < 0.0 { -1.0 } else { 2.0 };
        self.shades.map(chart.style).at(t).fade(self.common.alpha)
    }

    fn page(&self, curve: &Curve, chart: &Chart) -> Vec<Point> {
        let place = |p: &[f64; 2]| chart.place([p[0], p[1], 0.0], 0.0).map(|p| p.0);
        if !chart.space.is_round() {
            return curve.points.iter().filter_map(place).collect();
        }
        // Around a circle a side of the grid is bent: a point every 2 degrees.
        let mut points = Vec::new();
        for (i, a) in curve.points.iter().enumerate() {
            points.push(*a);
            let last = i + 1 == curve.points.len();
            let b = match last {
                false => curve.points[i + 1],
                true if curve.closed => curve.points[0],
                true => continue,
            };
            let parts = ((b[0] - a[0]).abs().to_degrees() / 2.0).ceil().min(360.0);
            points.extend((1..parts as usize).map(|k| {
                let t = k as f64 / parts;
                [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]
            }));
        }
        points.iter().filter_map(place).collect()
    }

    fn draw_bands(&self, grid: &Grid, chart: &Chart, key: f64, marks: &mut Marks) {
        let bands = self.bands(chart);
        let Some(&(_, top, _)) = bands.last() else {
            return;
        };
        // Each band goes on under those above it, so that no gap shows between two. Seen through, they can't.
        let covering = bands.iter().all(|b| b.2.a == 255);
        let lowest = self
            .z
            .values
            .iter()
            .copied()
            .filter(|v| v.is_finite())
            .fold(f64::INFINITY, f64::min);
        for (i, &(mut low, high, color)) in bands.iter().enumerate() {
            if i == 0 && low == lowest {
                // A band does not hold its lower level, and the lowest values should not be a hole.
                low = f64::NEG_INFINITY;
            }
            let mut path = Path::new();
            for curve in grid.band(low, if covering { top } else { high }) {
                path.extend(Path::polygon(&self.page(&curve, chart)));
            }
            let shape = Shape {
                clip: self.clip(chart),
                ..Shape::filled(path, color)
            };
            marks.push(key, shape);
            let hatch = (!self.hatches.is_empty())
                .then(|| self.hatches[i % self.hatches.len()].as_ref())
                .flatten();
            if let Some(hatch) = hatch {
                let mut band = Path::new();
                for curve in grid.band(low, high) {
                    band.extend(Path::polygon(&self.page(&curve, chart)));
                }
                let clip = self.clip(chart);
                let ink = if color.a > 0 {
                    color
                } else {
                    chart.style.paper
                };
                let ink = on(chart, ink).fade(0.75 * self.common.alpha);
                hatch
                    .shapes(&band, ink, clip)
                    .into_iter()
                    .for_each(|s| marks.push(key, s));
            }
        }
    }

    fn draw_lines(&self, grid: &Grid, chart: &Chart, key: f64, marks: &mut Marks) {
        let size = self
            .labels
            .as_ref()
            .and_then(|l| l.size)
            .unwrap_or(0.85 * chart.style.text_size);
        let labels = self.label_words();
        let (mut taken, mut words) = (Vec::new(), Vec::new());
        let curves: Vec<Vec<(bool, Vec<Point>)>> = self
            .levels
            .iter()
            .map(|level| {
                let curves = grid.lines(*level);
                curves
                    .iter()
                    .map(|c| (c.closed, self.page(c, chart)))
                    .collect()
            })
            .collect();
        for (i, level) in curves.iter().enumerate() {
            let look = self.line_look(i, chart);
            let mut path = Path::new();
            for (closed, points) in level {
                let label = labels[i].as_ref().and_then(|text| {
                    let origin = Point::new(0.0, 0.0);
                    let scale = size / chart.style.text_size;
                    let middle = Point::new(0.0, CAP * size / 2.0);
                    let label = chart.label(text, origin, 0.5, false)?;
                    let mut label = label.moved(scale, 0.0, middle);
                    label.fill = Some(
                        Color {
                            a: 255,
                            ..look.color
                        }
                        .fade(self.common.alpha),
                    );
                    Some(label)
                });
                if let Some(label) = label {
                    let wide = label.path.bounds().map_or(0.0, |b| b.w) + 0.9 * size;
                    let others = curves.iter().enumerate().filter(|(k, _)| *k != i);
                    let others = others.flat_map(|(_, level)| level.iter().flat_map(|c| &c.1));
                    let near: Vec<Point> = others.copied().collect();
                    if let Some(gap) = find_gap(points, *closed, wide, chart.rect, &taken, &near) {
                        taken.push(Rect::new(
                            gap.middle.x - wide / 2.0,
                            gap.middle.y - wide / 2.0,
                            wide,
                            wide,
                        ));
                        words.push(turned(label, gap.middle, gap.degrees));
                        for part in gap.rest {
                            path.line_through(&part);
                        }
                        continue;
                    }
                }
                if *closed {
                    path.extend(Path::polygon(points));
                } else {
                    path.line_through(points);
                }
            }
            let shape = Shape {
                clip: self.clip(chart),
                ..Shape::stroked(path, look)
            };
            marks.push(key, shape);
        }
        words.into_iter().for_each(|w| marks.push(key, w));
    }

    /// The words on each level, or none.
    fn label_words(&self) -> Vec<Option<String>> {
        let Some(labels) = &self.labels else {
            return vec![None; self.levels.len()];
        };
        let near = |a: f64, b: f64| (a - b).abs() <= 1e-9 * a.abs().max(b.abs());
        let has = |v: &f64| labels.levels.is_empty() || labels.levels.iter().any(|l| near(*l, *v));
        let shown: Vec<f64> = self.levels.iter().copied().filter(has).collect();
        let mut words = if labels.words.is_empty() {
            // As short as they can be: each stands alone.
            let span = self
                .levels
                .last()
                .zip(self.levels.first())
                .map_or(1.0, |l| l.0 - l.1);
            shown
                .iter()
                .map(|v| ticks::value(*v, if span > 0.0 { span } else { v.abs() }))
                .collect()
        } else {
            labels.words.clone()
        }
        .into_iter();
        self.levels
            .iter()
            .map(|v| if has(v) { words.next() } else { None })
            .collect()
    }

    fn clip(&self, chart: &Chart) -> Option<Clip> {
        let (cols, n) = (self.z.cols, self.z.values.len());
        let all = if self.x.len() == n {
            (0..n).map(|i| [self.x[i], self.y[i]]).collect::<Vec<_>>()
        } else {
            (0..n)
                .map(|i| [self.x[i % cols], self.y[i / cols]])
                .collect()
        };
        chart.clip(all.into_iter())
    }

    fn filling(&self, chart: &Chart) -> Filling {
        if !self.filled {
            let lines = self.levels.iter().enumerate();
            return Filling::Lines(lines.map(|(i, v)| (*v, self.line_look(i, chart))).collect());
        }
        let bands = self.bands(chart);
        let inside = bands.iter().filter(|b| b.0.is_finite() && b.1.is_finite());
        let beyond = |is: fn(&(f64, f64, Color)) -> bool| bands.iter().find(|b| is(b)).map(|b| b.2);
        Filling::Steps {
            edges: self.levels.clone(),
            colors: inside.map(|b| b.2).collect(),
            beyond: [beyond(|b| b.0.is_infinite()), beyond(|b| b.1.is_infinite())],
        }
    }
}

/// A place on a line where words can stand.
struct Gap {
    middle: Point,
    degrees: f64,
    /// What is left of the line.
    rest: Vec<Vec<Point>>,
}

/// Finds where a line is straightest over this width, inside `area`, away from what is `taken` and best from the `others`.
fn find_gap(
    points: &[Point],
    closed: bool,
    wide: f64,
    area: Rect,
    taken: &[Rect],
    others: &[Point],
) -> Option<Gap> {
    let mut points = points.to_vec();
    if closed {
        points.extend(points.first().copied());
    }
    let mut along = vec![0.0];
    for p in points.windows(2) {
        along.push(along[along.len() - 1] + (p[1].x - p[0].x).hypot(p[1].y - p[0].y));
    }
    let length = *along.last()?;
    if length < 4.0 * wide {
        return None;
    }
    let at = |s: f64| {
        let i = along.partition_point(|a| *a < s).clamp(1, points.len() - 1);
        let (a, b) = (points[i - 1], points[i]);
        let t = (s - along[i - 1]) / (along[i] - along[i - 1]).max(1e-12);
        Point::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y))
    };
    const TRIES: usize = 48;
    let mut best: Option<(f64, f64, Point, f64)> = None;
    for k in 0..TRIES {
        let s = wide + (length - 2.0 * wide) * (k as f64 + 0.5) / TRIES as f64;
        let (a, b) = (at(s - wide / 2.0), at(s + wide / 2.0));
        let middle = Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        let r = wide / 2.0;
        let inside = middle.x - r > area.x
            && middle.x + r < area.right()
            && middle.y - r > area.y
            && middle.y + r < area.bottom();
        let free = taken.iter().all(|t| {
            (t.x + t.w / 2.0 - middle.x).abs() > (t.w + wide) / 2.0
                || (t.y + t.h / 2.0 - middle.y).abs() > (t.h + wide) / 2.0
        });
        if !(inside && free) {
            continue;
        }
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        // Straight is good, and so is level, and the middle of the line.
        let bent = 1.0 - dx.hypot(dy) / wide;
        if bent > 0.12 {
            continue;
        }
        let steep = dy.abs() / dx.hypot(dy).max(1e-9);
        let off = (s / length - 0.5).abs();
        let r = wide / 2.0;
        let crossed = others
            .iter()
            .any(|p| (p.x - middle.x).hypot(p.y - middle.y) < r);
        let cost = f64::from(u8::from(crossed)) + 8.0 * bent + 0.3 * steep + 0.1 * off;
        if best.is_none_or(|b| cost < b.0) {
            let (dx, dy) = if dx < 0.0 { (-dx, -dy) } else { (dx, dy) };
            best = Some((cost, s, middle, (-dy).atan2(dx).to_degrees()));
        }
    }
    let (_, s, middle, degrees) = best?;
    let (from, to) = (s - wide / 2.0, s + wide / 2.0);
    let part = |lo: f64, hi: f64| {
        let inner = points
            .iter()
            .zip(&along)
            .filter(|(_, a)| (lo..=hi).contains(*a))
            .map(|p| *p.0);
        let mut part = vec![at(lo)];
        part.extend(inner);
        part.push(at(hi));
        part.dedup();
        part
    };
    let (mut before, mut after) = (part(0.0, from), part(to, length));
    let rest = if closed {
        after.append(&mut before);
        vec![after]
    } else {
        vec![before, after]
    };
    Some(Gap {
        middle,
        degrees,
        rest,
    })
}

impl Axes {
    /// Lines along which `z` has the same value. `x` and `y` have one value for each column and row, or as many as `z`.
    pub fn contour(&mut self, x: &[f64], y: &[f64], z: impl Into<Matrix>) -> Result<&mut Contours> {
        // Lines across the chart would be taken for contours.
        for axis in [&mut self.x, &mut self.y] {
            axis.grid = axis.grid.or(Some(false));
        }
        self.add_contours(x, y, z.into(), false)
    }

    /// The bands between contour lines, in colours.
    pub fn contourf(
        &mut self,
        x: &[f64],
        y: &[f64],
        z: impl Into<Matrix>,
    ) -> Result<&mut Contours> {
        self.add_contours(x, y, z.into(), true)
    }

    fn add_contours(
        &mut self,
        x: &[f64],
        y: &[f64],
        z: Matrix,
        filled: bool,
    ) -> Result<&mut Contours> {
        Grid::new(x, y, &z)?;
        let mut contours = Contours {
            x: x.to_vec(),
            y: y.to_vec(),
            shades: if filled {
                Shades::new(&z.values)?
            } else {
                Shades::for_marks(&z.values)?
            },
            z,
            filled,
            wanted: Levels::About(7),
            levels: Vec::new(),
            beyond: (false, false),
            colors: Vec::new(),
            widths: Vec::new(),
            dash: None,
            negative_dash: Dash::Dashed,
            dashes: Vec::new(),
            hatches: Vec::new(),
            labels: None,
            common: self.common_without_series(if filled { 0.6 } else { 2.0 }),
        };
        contours.settle(Norm::default())?;
        Ok(self.add(contours))
    }
}

impl Shaded for Contours {
    fn shades(&self) -> &Shades {
        &self.shades
    }

    fn shades_mut(&mut self) -> &mut Shades {
        &mut self.shades
    }

    fn set_norm(&mut self, norm: Norm) -> Result<()> {
        self.settle(norm)
    }
}

impl Artist for Contours {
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
        match axis {
            0 => self.x.iter().for_each(|v| extent.add(*v)),
            1 => self.y.iter().for_each(|v| extent.add(*v)),
            _ => extent.add(0.0),
        }
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let Some(grid) = self.grid() else { return };
        let first = [self.x[0], self.y[0], 0.0];
        let zorder = self.common.zorder;
        let key = chart.place(first, zorder).map_or(zorder, |p| p.1);
        if self.filled {
            self.draw_bands(&grid, chart, key, marks);
        } else {
            self.draw_lines(&grid, chart, key, marks);
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let middle = self.levels.len() / 2;
        if self.filled {
            let color = self
                .bands(chart)
                .get(middle)
                .map_or(chart.style.muted, |b| b.2);
            let square = Rect::new(area.x + (area.w - area.h) / 2.0, area.y, area.h, area.h);
            out.push(Shape::filled(Path::rect(square), color));
        } else if middle < self.levels.len() {
            let y = area.y + area.h / 2.0;
            let path = Path::segment(Point::new(area.x, y), Point::new(area.right(), y));
            out.push(Shape::stroked(path, self.line_look(middle, chart)));
        }
    }

    fn sample_width(&self, text_size: f64) -> f64 {
        if self.filled {
            0.75 * text_size
        } else {
            1.5 * text_size
        }
    }

    fn covers(&self) -> bool {
        self.filled
    }

    fn bar(&self) -> Option<&ColorBar> {
        self.shades.bar.as_ref()
    }

    fn side(&self, style: &Style) -> f64 {
        // How wide the bar is depends on its numbers and not on its colours.
        let filling = if self.filled {
            Filling::Steps {
                edges: self.levels.clone(),
                colors: Vec::new(),
                beyond: [None; 2],
            }
        } else {
            let plain = Stroke::solid(style.ink, 1.0);
            Filling::Lines(self.levels.iter().map(|v| (*v, plain.clone())).collect())
        };
        self.shades.side(&filling, style)
    }

    fn draw_side(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        self.shades
            .draw_side(&self.filling(chart), self.common.alpha, chart, area, out);
    }
}
