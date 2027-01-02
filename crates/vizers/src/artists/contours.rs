use super::scale::{Filling, Shaded, Shades, turned};
use super::{Artist, Colors, Common, Scope, common_setters, on, same_length};
use crate::axes::Axes;
use crate::calendar::Calendar;
use crate::color::{Color, Paint};
use crate::contour::{Curve, Field, Grid, log_levels, round_levels};
use crate::data::Data;
use crate::effects::Effect;
use crate::error::{Error, Result};
use crate::geom::{Path, Point, Rect};
use crate::hatch::Hatch;
use crate::layout::{Chart, Extent, FaceLook, Light, Marks};
use crate::matrix::Matrix;
use crate::norm::{Norm, Spread};
use crate::scale::{log, power};
use crate::scene::{Clip, Shape, Stroke};
use crate::style::{Dash, Look, Style};
use crate::text::CAP;
use crate::ticks;
use crate::ticks::find::Ticks;
use crate::triangles::{Sloped, Triangles};

/// Lines along which numbers on a grid are equal, or the bands between them.
#[derive(Clone, Debug)]
pub struct Contours {
    x: Vec<f64>,
    y: Vec<f64>,
    z: Matrix,
    /// Between the points, if they are not a grid.
    triangles: Option<Triangles>,
    filled: bool,
    wanted: Levels,
    levels: Vec<f64>,
    beyond: (bool, bool),
    /// In place of the colours of the numbers, in turn.
    pub colors: Vec<Paint>,
    /// Of each line, in turn; empty for the width of the style.
    pub widths: Vec<f64>,
    /// `None` is solid, and dashed below zero where all lines have one colour.
    pub dash: Option<Dash>,
    /// Of the lines below zero where all have one colour and no dashes of their own; `None` is that of the style.
    pub negative_dash: Option<Dash>,
    /// Of each line, in turn, in place of `dash`.
    pub dashes: Vec<Dash>,
    /// Whether a cell of the grid with one value missing is cut off at the corner, and not left out.
    pub corners: bool,
    /// Patterns for the bands, in turn.
    pub hatches: Vec<Option<Hatch>>,
    /// Numbers on the lines, if there are any.
    pub labels: Option<LineLabels>,
    /// How they are in space.
    pub stand: Option<Stand>,
    shades: Shades,
    pub common: Common,
}

/// The values that contours are drawn for.
#[derive(Clone, Debug, PartialEq)]
pub enum Levels {
    /// About this many, at round numbers.
    About(usize),
    At(Vec<f64>),
    /// Where an axis with these ticks would have marks.
    Marks(Ticks),
}

/// Where contours are in space: across an axis, at their own levels along it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stand {
    /// 0 for `x`, 1 for `y`, 2 for `z`. The places of the contours are along the other two: `y` and `z`, `z` and `x`, or `x`
    /// and `y`.
    pub axis: usize,
    /// All of them here along the axis, like a shadow on a wall, in place of their levels.
    pub offset: Option<f64>,
    /// Whether lines are ribbons that go half way to the next level.
    pub ribbons: bool,
}

impl Stand {
    fn at(&self, p: [f64; 2], level: f64) -> [f64; 3] {
        match self.axis {
            0 => [level, p[0], p[1]],
            1 => [p[1], level, p[0]],
            _ => [p[0], p[1], level],
        }
    }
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
    /// What is drawn of them besides or in place of them.
    pub effects: Vec<Effect>,
    /// Only at the points of the lines that are nearest to these places; empty to find places by themselves.
    pub near: Vec<[f64; 2]>,
    /// In turn for the levels that have labels, in place of the colours of their lines.
    pub colors: Vec<Paint>,
}

common_setters!(Contours);

/// A line of angles and distances with so many points that it is round on a page: one every 2 degrees.
pub(super) fn bent(line: &[[f64; 2]], closed: bool) -> Vec<[f64; 2]> {
    let mut points = Vec::new();
    for (i, a) in line.iter().enumerate() {
        points.push(*a);
        let b = match line.get(i + 1) {
            Some(b) => *b,
            None if closed => line[0],
            None => continue,
        };
        let parts = ((b[0] - a[0]).abs().to_degrees() / 2.0).ceil().min(360.0);
        points.extend((1..parts as usize).map(|k| {
            let t = k as f64 / parts;
            [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]
        }));
    }
    points
}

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
            found => {
                let log = norm.spread == Spread::Log;
                let seen = self
                    .z
                    .values
                    .iter()
                    .filter(|v| v.is_finite() && (!log || **v > 0.0));
                let (min, max) = seen.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
                    (a.min(*v), b.max(*v))
                });
                let all = match found {
                    Levels::Marks(ticks) => marks_around(ticks, min, max),
                    Levels::About(count) if log => log_levels(min, max, *count),
                    Levels::About(count) => round_levels(min, max, *count),
                    Levels::At(levels) => levels.clone(),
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

    fn field(&self) -> Option<Box<dyn Field + '_>> {
        if let Some(triangles) = &self.triangles {
            return Some(Box::new(Sloped::new(triangles, &self.z.values)));
        }
        let mut grid = Grid::new(&self.x, &self.y, &self.z).ok()?;
        grid.corners = self.corners;
        Some(Box::new(grid))
    }

    fn shade(&self, v: f64, style: &Style) -> Color {
        let fitted = self.shades.fitted();
        // One level alone is in the middle of the map.
        let t = if fitted.min() == fitted.max() {
            0.5
        } else {
            fitted.apply(v)
        };
        self.shades.map(style).at(t).fade(self.common.alpha)
    }

    /// How wide the lines are, one for each level.
    pub fn widths_in(&self, style: &Style) -> Vec<f64> {
        (0..self.levels.len())
            .map(|i| self.width_of(i, style))
            .collect()
    }

    fn width_of(&self, i: usize, style: &Style) -> f64 {
        // They go round, as colours and dashes do.
        let own = self.widths.get(i % self.widths.len().max(1));
        own.copied().unwrap_or(style.line_width * 0.7)
    }

    fn dash_of(&self, i: usize, style: &Style) -> Dash {
        let own = (!self.dashes.is_empty()).then(|| &self.dashes[i % self.dashes.len()]);
        match own.or(self.dash.as_ref()) {
            Some(dash) => dash.clone(),
            None if self.colors.len() == 1 && self.levels[i] < 0.0 => {
                let own = self.negative_dash.as_ref();
                own.unwrap_or(&style.negative_dash).clone()
            }
            None => Dash::Solid,
        }
    }

    /// What each line looks like: its level, its colour, its width and its dashes.
    pub fn lines_in(&self, style: &Style) -> Vec<(f64, Color, f64, Dash)> {
        let all = self.levels.iter().enumerate();
        let look = |i| (self.line_look(i, style), self.dash_of(i, style));
        all.map(|(i, level)| {
            let (stroke, dash) = look(i);
            (*level, stroke.color, stroke.width, dash)
        })
        .collect()
    }

    fn line_look(&self, i: usize, style: &Style) -> Stroke {
        let level = self.levels[i];
        let (width, color) = (
            self.width_of(i, style),
            match self.colors.get(i % self.colors.len().max(1)) {
                Some(paint) => style.color(*paint).fade(self.common.alpha),
                None => self.shade(level, style),
            },
        );
        let dash = self.dash_of(i, style);
        Stroke {
            dash: dash.lengths(width),
            round: dash == Dash::Solid,
            ..Stroke::solid(color, width)
        }
    }

    /// The bands from the lowest to the highest: where each begins and ends, and its colour.
    pub fn bands(&self, style: &Style) -> Vec<(f64, f64, Color)> {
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
                Some(paint) => style.area_color(*paint).fade(self.common.alpha),
                None => self.band_shade(middle, style),
            };
            (e[0], e[1], color)
        });
        bands.collect()
    }

    /// The colour of a band: beyond the limits it is that for values there, even on a scale that knows only numbers over zero.
    fn band_shade(&self, middle: f64, style: &Style) -> Color {
        if middle.is_finite() {
            return self.shade(middle, style);
        }
        let t = if middle < 0.0 { -1.0 } else { 2.0 };
        self.shades.map(style).at(t).fade(self.common.alpha)
    }

    fn page(&self, curve: &Curve, chart: &Chart) -> Vec<Point> {
        let place = |p: &[f64; 2]| chart.place([p[0], p[1], 0.0], 0.0).map(|p| p.0);
        if !chart.is_bent() {
            return curve.points.iter().filter_map(place).collect();
        }
        bent(&curve.points, curve.closed)
            .iter()
            .filter_map(place)
            .collect()
    }

    fn draw_bands(&self, field: &dyn Field, chart: &Chart, key: f64, marks: &mut Marks) {
        let bands = self.bands(chart.style);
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
            for curve in field.band(low, if covering { top } else { high }) {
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
                for curve in field.band(low, high) {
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

    /// The bands or lines of a chart in space.
    fn draw_in_space(&self, stand: Stand, field: &dyn Field, chart: &Chart, marks: &mut Marks) {
        let ends = (self.levels.first(), self.levels.last());
        let (Some(&least), Some(&most)) = ends else {
            return;
        };
        let face = |fill: Color, light: Light| FaceLook {
            fill,
            edge: None,
            light,
        };
        if self.filled {
            let lowest = self.z.values.iter().copied().filter(|v| v.is_finite());
            let lowest = lowest.fold(f64::INFINITY, f64::min);
            for (mut low, high, color) in self.bands(chart.style) {
                let own = (low.max(least) + high.min(most)) / 2.0;
                let level = stand.offset.unwrap_or(own);
                if low == lowest {
                    low = f64::NEG_INFINITY;
                }
                let look = face(color, Light::Off);
                for tile in field.tiles(low, high) {
                    let corners: Vec<_> = tile.iter().map(|&p| stand.at(p, level)).collect();
                    marks.face(chart, &corners, &look);
                }
            }
            return;
        }
        let half = match self.levels.as_slice() {
            [a, b, ..] => (b - a) / 4.0,
            _ => 0.0,
        };
        let size = self.label_size(chart.style);
        let labels = self.label_words();
        let mut taken = Vec::new();
        for (i, &value) in self.levels.iter().enumerate() {
            let look = self.line_look(i, chart.style);
            let ink = self.words_color(i, look.color, &labels, chart.style);
            let level = stand.offset.unwrap_or(value);
            for mut curve in field.lines(value) {
                if curve.closed {
                    curve.points.extend(curve.points.first().copied());
                }
                let at = |p: &[f64; 2], by: f64| stand.at(*p, level + by);
                if stand.ribbons {
                    let look = face(look.color, Light::Viewer);
                    for p in curve.points.windows(2) {
                        let corners = [
                            at(&p[0], -half),
                            at(&p[1], -half),
                            at(&p[1], half),
                            at(&p[0], half),
                        ];
                        marks.face(chart, &corners, &look);
                    }
                    continue;
                }
                let line: Vec<[f64; 3]> = curve.points.iter().map(|p| at(p, 0.0)).collect();
                let label = labels[i]
                    .as_ref()
                    .and_then(|text| self.words_on(text, size, ink, chart));
                let page: Vec<_> = line.iter().filter_map(|&v| chart.place(v, 0.0)).collect();
                if let (Some(label), true) = (label, page.len() == line.len()) {
                    let points: Vec<Point> = page.iter().map(|p| p.0).collect();
                    let wide = label.path.bounds().map_or(0.0, |b| b.w) + 0.9 * size;
                    if let Some(gap) = find_gap(&points, false, wide, chart.rect, &taken, &[]) {
                        taken.push(around(gap.middle, wide));
                        let after = (points.iter().zip(&points[1..]))
                            .scan(0.0, |s, (a, b)| {
                                *s += (b.x - a.x).hypot(b.y - a.y);
                                Some(*s)
                            })
                            .position(|s| s > gap.at)
                            .unwrap_or(0);
                        for part in cut_gap(&line, &points, gap.at, wide) {
                            marks.line(chart, &part, &look);
                        }
                        // A hair nearer than the line, which it is a part of.
                        marks.push(page[after].1 + 1e-3, turned(label, gap.middle, gap.degrees));
                        continue;
                    }
                }
                marks.line(chart, &line, &look);
            }
        }
    }

    fn label_size(&self, style: &Style) -> f64 {
        let own = self.labels.as_ref().and_then(|l| l.size);
        own.unwrap_or(0.85 * style.text_size)
    }

    /// The words for a line, around the origin.
    fn words_on(&self, text: &str, size: f64, color: Color, chart: &Chart) -> Option<Shape> {
        let scale = size / chart.style.text_size;
        let middle = Point::new(0.0, CAP * size / 2.0);
        let label = chart.label(text, Point::new(0.0, 0.0), 0.5, false)?;
        let mut label = label.moved(scale, 0.0, middle);
        label.fill = Some(Color { a: 255, ..color }.fade(self.common.alpha));
        Some(label)
    }

    /// The colour of the words on level `i`.
    fn words_color(
        &self,
        i: usize,
        line: Color,
        labeled: &[Option<String>],
        style: &Style,
    ) -> Color {
        let colors = self.labels.as_ref().map_or(&[][..], |l| &l.colors);
        // They go round over the levels that have words.
        let turn = labeled[..i].iter().flatten().count();
        match colors.get(turn % colors.len().max(1)) {
            Some(paint) => style.color(*paint),
            None => line,
        }
    }

    fn draw_lines(&self, field: &dyn Field, chart: &Chart, key: f64, marks: &mut Marks) {
        let size = self.label_size(chart.style);
        let labels = self.label_words();
        let (mut taken, mut words) = (Vec::new(), Vec::new());
        let mut curves: Vec<Vec<(bool, Vec<Point>)>> = self
            .levels
            .iter()
            .map(|level| {
                let curves = field.lines(*level);
                curves
                    .iter()
                    .map(|c| (c.closed, self.page(c, chart)))
                    .collect()
            })
            .collect();
        let looks: Vec<Stroke> = (0..curves.len())
            .map(|i| self.line_look(i, chart.style))
            .collect();
        let inks = looks.iter().enumerate();
        let inks: Vec<Color> = inks
            .map(|(i, look)| self.words_color(i, look.color, &labels, chart.style))
            .collect();
        let written = |i: usize| {
            let text = labels[i].as_ref()?;
            let label = self.words_on(text, size, inks[i], chart)?;
            let wide = label.path.bounds().map_or(0.0, |b| b.w) + 0.9 * size;
            Some((label, wide))
        };
        let wanted = self.labels.as_ref().map_or(&[][..], |l| &l.near);
        for &[x, y] in wanted {
            let Some((to, _)) = chart.place([x, y, 0.0], 0.0) else {
                continue;
            };
            let all = curves
                .iter()
                .enumerate()
                .filter(|(i, _)| labels[*i].is_some());
            let all =
                all.flat_map(|(i, level)| level.iter().enumerate().map(move |(k, c)| (i, k, c)));
            let near = all.filter_map(|(i, k, c)| nearest(&c.1, c.0, to).map(|n| (n, i, k)));
            let Some(((_, at), i, k)) = near.min_by(|a, b| a.0.0.total_cmp(&b.0.0)) else {
                break;
            };
            if let Some((label, wide)) = written(i) {
                let (closed, points) = curves[i].remove(k);
                let gap = Along::new(&points, closed).gap(at, wide);
                words.push(turned(label, gap.middle, gap.degrees));
                curves[i].extend(gap.rest.into_iter().map(|part| (false, part)));
            }
        }
        for (i, level) in curves.iter().enumerate() {
            let look = looks[i].clone();
            let mut path = Path::new();
            for (closed, points) in level {
                if let (Some((label, wide)), true) = (written(i), wanted.is_empty()) {
                    let others = curves.iter().enumerate().filter(|(k, _)| *k != i);
                    let others = others.flat_map(|(_, level)| level.iter().flat_map(|c| &c.1));
                    let near: Vec<Point> = others.copied().collect();
                    if let Some(gap) = find_gap(points, *closed, wide, chart.rect, &taken, &near) {
                        taken.push(around(gap.middle, wide));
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

    fn filling(&self, style: &Style) -> Filling {
        if !self.filled {
            let lines = self.levels.iter().enumerate();
            return Filling::Lines(lines.map(|(i, v)| (*v, self.line_look(i, style))).collect());
        }
        let bands = self.bands(style);
        let inside = bands.iter().filter(|b| b.0.is_finite() && b.1.is_finite());
        let beyond = |is: fn(&(f64, f64, Color)) -> bool| bands.iter().find(|b| is(b)).map(|b| b.2);
        Filling::Steps {
            edges: self.levels.clone(),
            colors: inside.map(|b| b.2).collect(),
            beyond: [beyond(|b| b.0.is_infinite()), beyond(|b| b.1.is_infinite())],
        }
    }
}

/// The marks of an axis from `min` to `max`, and the one before and the one after, so that bands hold all that there is.
fn marks_around(ticks: &Ticks, min: f64, max: f64) -> Vec<f64> {
    let mut marks = ticks.find(min, max, &Calendar::default());
    if matches!(ticks, Ticks::At(_) | Ticks::Named(..) | Ticks::Custom(_)) {
        return marks;
    }
    if let (Ticks::Powers { base, .. }, [] | [_]) = (ticks, marks.as_slice()) {
        // Less than one step: the two powers about it.
        let low = log(min, *base).floor();
        marks = vec![power(*base, low), power(*base, low + 1.0)];
    }
    if let [first, second, ..] = marks[..] {
        let next = |a: f64, b: f64| match ticks {
            Ticks::Powers { .. } => b * b / a,
            _ => 2.0 * b - a,
        };
        if min < first {
            marks.insert(0, next(second, first));
        }
        let last = marks.len() - 1;
        if max > marks[last] {
            marks.push(next(marks[last - 1], marks[last]));
        }
    }
    marks
}

/// A place on a line where words can stand.
struct Gap {
    middle: Point,
    /// How far along the line it is.
    at: f64,
    degrees: f64,
    /// What is left of the line.
    rest: Vec<Vec<Point>>,
}

fn around(middle: Point, wide: f64) -> Rect {
    Rect::new(middle.x - wide / 2.0, middle.y - wide / 2.0, wide, wide)
}

/// Takes a piece as wide as this out of a line in space, `at` so far along it on the page, where its points are `page`.
fn cut_gap(line: &[[f64; 3]], page: &[Point], at: f64, wide: f64) -> [Vec<[f64; 3]>; 2] {
    let (from, to) = (at - wide / 2.0, at + wide / 2.0);
    let (mut before, mut after) = (Vec::new(), Vec::new());
    let mut along = 0.0;
    for i in 0..line.len() {
        if i > 0 {
            let (p, q) = (page[i - 1], page[i]);
            let long = (q.x - p.x).hypot(q.y - p.y);
            let mix = |s: f64| {
                let t = ((s - along) / long.max(1e-12)).clamp(0.0, 1.0);
                [0, 1, 2].map(|k| line[i - 1][k] + t * (line[i][k] - line[i - 1][k]))
            };
            if along < from && along + long >= from {
                before.push(mix(from));
            }
            if along <= to && along + long > to {
                after.push(mix(to));
            }
            along += long;
        }
        if along < from {
            before.push(line[i]);
        } else if along > to {
            after.push(line[i]);
        }
    }
    [before, after]
}

/// A line on the page, by how far along it things are.
struct Along {
    points: Vec<Point>,
    /// How far along each point is.
    far: Vec<f64>,
    closed: bool,
}

impl Along {
    fn new(points: &[Point], closed: bool) -> Self {
        let mut points = points.to_vec();
        if closed {
            points.extend(points.first().copied());
        }
        let mut far = vec![0.0];
        for p in points.windows(2) {
            far.push(far[far.len() - 1] + (p[1].x - p[0].x).hypot(p[1].y - p[0].y));
        }
        Self {
            points,
            far,
            closed,
        }
    }

    fn length(&self) -> f64 {
        self.far[self.far.len() - 1]
    }

    fn at(&self, s: f64) -> Point {
        if self.points.len() < 2 {
            return self.points.first().copied().unwrap_or_default();
        }
        let i = self.far.partition_point(|a| *a < s);
        let i = i.clamp(1, self.points.len() - 1);
        let (a, b) = (self.points[i - 1], self.points[i]);
        let t = (s - self.far[i - 1]) / (self.far[i] - self.far[i - 1]).max(1e-12);
        Point::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y))
    }

    /// Where the ends of a gap about `s` are.
    fn ends(&self, s: f64, wide: f64) -> (Point, Point) {
        let (from, to) = (s - wide / 2.0, s + wide / 2.0);
        let length = self.length();
        if self.closed {
            return (
                self.at(from.rem_euclid(length)),
                self.at(to.rem_euclid(length)),
            );
        }
        (self.at(from.max(0.0)), self.at(to.min(length)))
    }

    /// The gap about `s`, and the line without it.
    fn gap(&self, s: f64, wide: f64) -> Gap {
        let length = self.length();
        let (a, b) = self.ends(s, wide);
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let (dx, dy) = if dx < 0.0 { (-dx, -dy) } else { (dx, dy) };
        let part = |lo: f64, hi: f64| {
            let inner = (self.points.iter().zip(&self.far))
                .filter(|(_, a)| (lo..=hi).contains(*a))
                .map(|p| *p.0);
            let mut part = vec![self.at(lo)];
            part.extend(inner);
            part.push(self.at(hi));
            part.dedup();
            part
        };
        let (from, to) = (s - wide / 2.0, s + wide / 2.0);
        let rest = if wide >= length {
            Vec::new()
        } else if !self.closed {
            let parts = [(0.0, from), (to, length)].into_iter();
            parts
                .filter(|p| p.0 < p.1)
                .map(|p| part(p.0, p.1))
                .collect()
        } else if from < 0.0 {
            vec![part(to, from + length)]
        } else if to > length {
            vec![part(to - length, from)]
        } else {
            let (mut before, mut after) = (part(0.0, from), part(to, length));
            after.append(&mut before);
            vec![after]
        };
        Gap {
            middle: Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0),
            at: s,
            degrees: (-dy).atan2(dx).to_degrees(),
            rest,
        }
    }
}

/// How far a line is from a point, and how far along it that is.
fn nearest(points: &[Point], closed: bool, to: Point) -> Option<(f64, f64)> {
    let line = Along::new(points, closed);
    let pairs = line.points.windows(2).zip(&line.far);
    let all = pairs.map(|(p, from)| {
        let (dx, dy) = (p[1].x - p[0].x, p[1].y - p[0].y);
        let long = dx.hypot(dy).max(1e-12);
        let along = ((to.x - p[0].x) * dx + (to.y - p[0].y) * dy) / long;
        let along = along.clamp(0.0, long);
        let (x, y) = (p[0].x + dx * along / long, p[0].y + dy * along / long);
        ((to.x - x).hypot(to.y - y), from + along)
    });
    all.min_by(|a, b| a.0.total_cmp(&b.0))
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
    let line = Along::new(points, closed);
    let length = line.length();
    if length < 4.0 * wide {
        return None;
    }
    const TRIES: usize = 48;
    let mut best: Option<(f64, f64)> = None;
    for k in 0..TRIES {
        let s = wide + (length - 2.0 * wide) * (k as f64 + 0.5) / TRIES as f64;
        let (a, b) = line.ends(s, wide);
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
        let crossed = others
            .iter()
            .any(|p| (p.x - middle.x).hypot(p.y - middle.y) < r);
        let cost = f64::from(u8::from(crossed)) + 8.0 * bent + 0.3 * steep + 0.1 * off;
        if best.is_none_or(|b| cost < b.0) {
            best = Some((cost, s));
        }
    }
    Some(line.gap(best?.1, wide))
}

/// Where the columns and the rows of a matrix without places are. With `like_image` they are the middles of the cells of an
/// `imshow`: by itself from 0, and with the first row on top or not. Otherwise they are the corners of the grid.
pub fn grid_places(
    (rows, cols): (usize, usize),
    extent: Option<[f64; 4]>,
    like_image: Option<bool>,
) -> (Vec<f64>, Vec<f64>) {
    let (wide, high) = (cols as f64, rows as f64);
    let steps = |n: usize| (0..n).map(|i| i as f64);
    let Some(down) = like_image else {
        let [l, r, b, t] = extent.unwrap_or([0.0, wide - 1.0, 0.0, high - 1.0]);
        let along = |lo: f64, hi: f64, n: usize| {
            let step = (hi - lo) / (n.max(2) - 1) as f64;
            steps(n).map(move |i| lo + i * step).collect()
        };
        return (along(l, r, cols), along(b, t, rows));
    };
    let [l, r, b, t] = extent.unwrap_or([0.0, wide, 0.0, high]);
    let along = |lo: f64, hi: f64, n: usize| -> Vec<f64> {
        steps(n)
            .map(|i| lo + (i + 0.5) * (hi - lo) / n as f64)
            .collect()
    };
    let mut y = along(b, t, rows);
    if down {
        y.reverse();
    }
    (along(l, r, cols), y)
}

impl Axes {
    /// Lines along which `z` has the same value. `x` and `y` have one value for each column and row, or as many as `z`.
    pub fn contour(&mut self, x: &[f64], y: &[f64], z: impl Into<Matrix>) -> Result<&mut Contours> {
        // Lines across the chart would be taken for contours.
        for axis in [&mut self.x, &mut self.y] {
            axis.grid = axis.grid.or(Some(false));
        }
        self.add_contours(x, y, z.into(), None, false)
    }

    /// Contours of the same field as others, and at the same levels: lines, or with `filled` the bands between them.
    pub fn contour_of(&mut self, others: &Contours, filled: bool) -> Result<&mut Contours> {
        let triangles = others.triangles.clone();
        let (x, y) = (others.x.clone(), others.y.clone());
        let corners = others.corners;
        let made = self.add_contours(&x, &y, others.z.clone(), triangles, filled)?;
        made.corners = corners;
        made.set_levels(Levels::At(others.levels.clone()))
    }

    /// The bands between contour lines, in colours.
    pub fn contourf(
        &mut self,
        x: &[f64],
        y: &[f64],
        z: impl Into<Matrix>,
    ) -> Result<&mut Contours> {
        self.add_contours(x, y, z.into(), None, true)
    }

    /// Lines along which values at the points of triangles are equal.
    pub fn tricontour(&mut self, triangles: Triangles, z: Vec<f64>) -> Result<&mut Contours> {
        self.add_sloped(triangles, z, false)
    }

    /// The bands between them.
    pub fn tricontourf(&mut self, triangles: Triangles, z: Vec<f64>) -> Result<&mut Contours> {
        self.add_sloped(triangles, z, true)
    }

    /// Contours in space, as lines or as the bands between them. The axes become a 3D chart if they were flat.
    pub fn contour3(
        &mut self,
        x: &[f64],
        y: &[f64],
        z: impl Into<Matrix>,
        filled: bool,
        stand: Stand,
    ) -> Result<&mut Contours> {
        self.heights(Data::Numbers(Vec::new()), 0)?;
        let made = self.add_contours(x, y, z.into(), None, filled)?;
        made.stand = Some(stand);
        Ok(made)
    }

    /// The same for values at the points of triangles.
    pub fn tricontour3(
        &mut self,
        triangles: Triangles,
        z: Vec<f64>,
        filled: bool,
        stand: Stand,
    ) -> Result<&mut Contours> {
        self.heights(Data::Numbers(Vec::new()), 0)?;
        let made = self.add_sloped(triangles, z, filled)?;
        made.stand = Some(stand);
        Ok(made)
    }

    fn add_sloped(
        &mut self,
        triangles: Triangles,
        z: Vec<f64>,
        filled: bool,
    ) -> Result<&mut Contours> {
        same_length(("the points", triangles.points()), ("z", z.len()))?;
        let (x, y) = (triangles.x.clone(), triangles.y.clone());
        let z = Matrix::new(1, z.len(), z)?;
        self.add_contours(&x, &y, z, Some(triangles), filled)
    }

    fn add_contours(
        &mut self,
        x: &[f64],
        y: &[f64],
        z: Matrix,
        triangles: Option<Triangles>,
        filled: bool,
    ) -> Result<&mut Contours> {
        if triangles.is_none() {
            Grid::new(x, y, &z)?;
        }
        let mut contours = Contours {
            x: x.to_vec(),
            y: y.to_vec(),
            shades: if filled {
                Shades::new(&z.values)?
            } else {
                Shades::for_marks(&z.values)?
            },
            z,
            triangles,
            filled,
            wanted: Levels::About(7),
            levels: Vec::new(),
            beyond: (false, false),
            colors: Vec::new(),
            widths: Vec::new(),
            dash: None,
            negative_dash: None,
            dashes: Vec::new(),
            corners: true,
            hatches: Vec::new(),
            labels: None,
            stand: None,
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

    fn numbers(&self) -> Option<&[f64]> {
        Some(&self.levels)
    }

    fn set_norm(&mut self, norm: Norm) -> Result<()> {
        self.settle(norm)
    }
}

impl Artist for Contours {
    fn common(&self) -> &Common {
        &self.common
    }

    /// The numbers on the lines have their own.
    fn effects_on(&self, shape: &Shape) -> &[Effect] {
        match &self.labels {
            Some(labels) if shape.text.is_some() => &labels.effects,
            _ => &self.common.effects,
        }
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
        if let Some(stand) = self.stand {
            // Which of the numbers are along this axis.
            let along = [[2, 0, 1], [1, 2, 0], [0, 1, 2]][stand.axis.min(2)][axis];
            let values = [&self.x, &self.y, &self.z.values][along];
            values.iter().for_each(|&v| extent.add(v));
            if let (2, Some(offset)) = (along, stand.offset) {
                extent.reach(offset);
            }
            if axis == 2 {
                extent.margin(0.05);
                extent.to_zero();
            }
            return;
        }
        match axis {
            0 => self.x.iter().for_each(|v| extent.add(*v)),
            1 => self.y.iter().for_each(|v| extent.add(*v)),
            _ => extent.add(0.0),
        }
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let Some(field) = self.field() else { return };
        if let (Some(stand), false) = (self.stand, chart.space.is_flat()) {
            return self.draw_in_space(stand, &*field, chart, marks);
        }
        let first = [self.x[0], self.y[0], 0.0];
        let zorder = self.common.zorder;
        let key = chart.place(first, zorder).map_or(zorder, |p| p.1);
        if self.filled {
            self.draw_bands(&*field, chart, key, marks);
        } else {
            self.draw_lines(&*field, chart, key, marks);
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let middle = self.levels.len() / 2;
        if self.filled {
            let color = self
                .bands(chart.style)
                .get(middle)
                .map_or(chart.style.muted, |b| b.2);
            let square = Rect::new(area.x + (area.w - area.h) / 2.0, area.y, area.h, area.h);
            out.push(Shape::filled(Path::rect(square), color));
        } else if middle < self.levels.len() {
            let y = area.y + area.h / 2.0;
            let path = Path::segment(Point::new(area.x, y), Point::new(area.right(), y));
            out.push(Shape::stroked(path, self.line_look(middle, chart.style)));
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

    fn colors(&self, style: &Style, _: &Look) -> Option<Colors<'_>> {
        Some(Colors {
            filling: self.filling(style),
            ..self.shades.colors(style, self.common.alpha)
        })
    }
}
