use super::{Artist, Common, Scope, common_setters, same_length};
use crate::axes::Axes;
use crate::color::Paint;
use crate::data::{Data, alike};
use crate::error::Result;
use crate::geom::{Path, Point, Rect, thin};
use crate::layout::{Chart, Extent, MarkerLook, Marks, Place};
use crate::scene::{Cap, Ends, Join, Shape, Stroke};
use crate::sign::Half;
use crate::stat::Steps;
use crate::style::{Dash, LineFormat, Marker, Style};
use crate::tween;

/// Which of many points have something, such as a marker.
#[derive(Clone, Debug, PartialEq)]
pub enum Every {
    /// Every so many points, from one on.
    Nth { first: usize, step: usize },
    /// The same up to a point, which has none. Numbers below zero count from the end, as in a slice of Python.
    Slice {
        from: Option<isize>,
        to: Option<isize>,
        step: isize,
    },
    /// The points with these numbers, which count from the end if they are below zero.
    At(Vec<isize>),
    /// One after each part of the line that is so long: `step`, after `first`, in parts of the diagonal of the chart. They
    /// are as far from each other on a page wherever the points are.
    Along { first: f64, step: f64 },
}

impl Default for Every {
    fn default() -> Self {
        Self::Nth { first: 0, step: 1 }
    }
}

impl Every {
    /// The numbers of those among `n` points. `place` is where a point is, on a page where the chart has this diagonal.
    fn among(&self, n: usize, place: impl Fn(usize) -> Option<Point>, diagonal: f64) -> Vec<usize> {
        let count = n as isize;
        let from_end = |i: isize| if i < 0 { i + count } else { i };
        match self {
            Self::Nth { first, step } => (*first..n).step_by((*step).max(1)).collect(),
            Self::Slice { from, to, step } => {
                let up = *step > 0;
                let (low, high) = if up { (0, count) } else { (-1, count - 1) };
                let end =
                    |v: Option<isize>, usual| v.map_or(usual, |v| from_end(v).clamp(low, high));
                let (begin, end) = match up {
                    true => (end(*from, 0), end(*to, count)),
                    false => (end(*from, count - 1), end(*to, -1)),
                };
                let long = if up { end - begin } else { begin - end };
                let stride = step.unsigned_abs().max(1);
                let many = long.max(0).unsigned_abs().div_ceil(stride);
                let at = |k: usize| begin + k as isize * step;
                (0..many).map(|k| at(k).unsigned_abs()).collect()
            }
            Self::At(places) => {
                let inside = places.iter().map(|&i| from_end(i));
                let inside = inside.filter(|i| (0..count).contains(i));
                inside.map(isize::unsigned_abs).collect()
            }
            Self::Along { first, step } => {
                let (first, step) = (first * diagonal, step * diagonal);
                let mut far = 0.0;
                let mut before: Option<Point> = None;
                let mut along: Vec<(usize, f64)> = Vec::new();
                for (i, p) in (0..n).filter_map(|i| Some((i, place(i)?))) {
                    far += before.map_or(0.0, |b| (p.x - b.x).hypot(p.y - b.y));
                    before = Some(p);
                    along.push((i, far));
                }
                if step <= 0.0 || along.is_empty() {
                    return Vec::new();
                }
                let mut out: Vec<usize> = Vec::new();
                let mut k = 0;
                for mark in 0..=100_000 {
                    let want = first + f64::from(mark) * step;
                    if want >= far.max(f64::MIN_POSITIVE) {
                        break;
                    }
                    // The point that is the nearest to there.
                    let off = |k: usize| (along[k].1 - want).abs();
                    while k + 1 < along.len() && off(k + 1) < off(k) {
                        k += 1;
                    }
                    if out.last() != Some(&along[k].0) {
                        out.push(along[k].0);
                    }
                }
                out
            }
        }
    }
}

impl From<usize> for Every {
    fn from(step: usize) -> Self {
        Self::Nth { first: 0, step }
    }
}

/// Points joined in their order. What is not finite is a gap.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    /// Heights over the floor of a 3D chart; zero where absent.
    pub z: Option<Vec<f64>>,
    pub color: Option<Paint>,
    pub width: Option<f64>,
    pub dash: Option<Dash>,
    pub marker: Option<Marker>,
    pub marker_size: Option<f64>,
    /// Between the dashes, where nothing is otherwise.
    pub gap_color: Option<Paint>,
    /// Its ends and corners while it is solid, which are round by themselves, and while it is broken.
    pub ends: Ends,
    pub broken_ends: Ends,
    /// The colour inside the markers: that of the line where absent, and nothing if it is see-through.
    pub marker_face: Option<Paint>,
    /// The colour around the markers: that of the slide where absent, which parts them from each other.
    pub marker_edge: Option<Paint>,
    pub marker_edge_width: Option<f64>,
    /// The half of the markers that is in this colour. The other one is empty, or in [`marker_other`](Self::marker_other).
    pub marker_half: Option<Half>,
    pub marker_other: Option<Paint>,
    /// Which points have markers.
    pub every: Every,
    /// Joins the points by steps in place of straight lines.
    pub steps: Option<Steps>,
    pub common: Common,
}

common_setters!(Line);

impl Line {
    /// Takes the look of another line, its name and what its numbers mean, and keeps its own points and its place in the order.
    pub fn look_like(&mut self, other: &Self) {
        let other = other.clone();
        let mut common = std::mem::replace(&mut self.common, Common::plain(0.0));
        common.like(&other.common);
        *self = Self {
            x: std::mem::take(&mut self.x),
            y: std::mem::take(&mut self.y),
            z: self.z.take(),
            common,
            ..other
        };
    }
}

impl Line {
    pub fn color(&mut self, color: impl Into<Paint>) -> &mut Self {
        self.color = Some(color.into());
        self
    }

    /// Colour, dashes and marker in matplotlib's short form: `"r--o"`. What it does not say stays.
    pub fn format(&mut self, text: &str) -> Result<&mut Self> {
        let format = LineFormat::parse(text)?;
        self.color = format.color.or(self.color);
        self.dash = format.dash.or(self.dash.take());
        self.marker = format.marker.or(self.marker.take());
        Ok(self)
    }

    /// In points.
    pub fn width(&mut self, width: f64) -> &mut Self {
        self.width = Some(width);
        self
    }

    pub fn dash(&mut self, dash: Dash) -> &mut Self {
        self.dash = Some(dash);
        self
    }

    pub fn marker(&mut self, marker: Marker) -> &mut Self {
        self.marker = Some(marker);
        self
    }

    /// How it ends.
    pub fn cap(&mut self, cap: Cap) -> &mut Self {
        (self.ends.cap, self.broken_ends.cap) = (Some(cap), Some(cap));
        self
    }

    /// How it goes round corners.
    pub fn join(&mut self, join: Join) -> &mut Self {
        (self.ends.join, self.broken_ends.join) = (Some(join), Some(join));
        self
    }

    /// Markers of which this half is in the colour of the line, and the other one in another colour.
    pub fn marker_half(&mut self, half: Half, other: impl Into<Paint>) -> &mut Self {
        (self.marker_half, self.marker_other) = (Some(half), Some(other.into()));
        self
    }

    /// Where the line jumps from one value to the next, in place of going there straight.
    pub fn steps(&mut self, at: Steps) -> &mut Self {
        self.steps = Some(at);
        self
    }

    /// The diameter of the markers, in points.
    pub fn marker_size(&mut self, size: f64) -> &mut Self {
        self.marker_size = Some(size);
        self
    }

    /// The colour inside the markers. With a see-through one they are outlines in the colour of the line.
    pub fn marker_face(&mut self, color: impl Into<Paint>) -> &mut Self {
        self.marker_face = Some(color.into());
        self
    }

    /// A line around the markers, this wide in points.
    pub fn marker_edge(&mut self, color: impl Into<Paint>, width: f64) -> &mut Self {
        (self.marker_edge, self.marker_edge_width) = (Some(color.into()), Some(width));
        self
    }

    /// Markers only at every so many points, or at some: `line.every(10)`, `line.every(Every::At(vec![0, 7]))`.
    pub fn every(&mut self, every: impl Into<Every>) -> &mut Self {
        self.every = every.into();
        self
    }

    /// The width in a style.
    pub fn width_in(&self, style: &Style) -> f64 {
        self.width.unwrap_or(style.line_width)
    }

    /// The diameter of the markers in a style.
    pub fn marker_size_in(&self, style: &Style) -> f64 {
        self.marker_size.unwrap_or(style.marker_size)
    }

    /// Other points in space in place of these.
    pub fn set_data3(&mut self, x: Vec<f64>, y: Vec<f64>, z: Vec<f64>) -> Result<()> {
        same_length(("x", x.len()), ("y", y.len()))?;
        same_length(("x", x.len()), ("z", z.len()))?;
        (self.x, self.y, self.z) = (x, y, Some(z));
        Ok(())
    }

    /// Other points in place of these.
    pub fn set_data(&mut self, x: Vec<f64>, y: Vec<f64>) -> Result<()> {
        same_length(("x", x.len()), ("y", y.len()))?;
        if let Some(z) = &self.z {
            same_length(("x", x.len()), ("z", z.len()))?;
        }
        (self.x, self.y) = (x, y);
        Ok(())
    }
}

impl Axes {
    /// A line through the points.
    pub fn plot(&mut self, x: impl Into<Data>, y: impl Into<Data>) -> Result<&mut Line> {
        let (x, y) = self.numbers(x.into(), y.into())?;
        Ok(self.add_line(x, y, None))
    }

    /// A line in space, where one number does for all points. The axes become a 3D chart if they were flat.
    pub fn plot3(
        &mut self,
        x: impl Into<Data>,
        y: impl Into<Data>,
        z: impl Into<Data>,
    ) -> Result<&mut Line> {
        let [x, y, z] = alike([x.into(), y.into(), z.into()]);
        let (x, y) = self.numbers(x, y)?;
        let z = self.heights(z, x.len())?;
        Ok(self.add_line(x, y, Some(z)))
    }

    fn add_line(&mut self, x: Vec<f64>, y: Vec<f64>, z: Option<Vec<f64>>) -> &mut Line {
        let common = self.common(2.0);
        let (color, width, dash, marker, marker_size, steps) = Default::default();
        let (marker_face, marker_edge, marker_edge_width, every) = Default::default();
        let (ends, broken_ends, marker_half, marker_other) = Default::default();
        self.add(Line {
            x,
            y,
            z,
            color,
            width,
            dash,
            marker,
            marker_size,
            marker_face,
            marker_edge,
            marker_edge_width,
            every,
            gap_color: None,
            ends,
            broken_ends,
            marker_half,
            marker_other,
            steps,
            common,
        })
    }
}

impl Line {
    fn stroke(&self, chart: &Chart) -> Option<Stroke> {
        let width = self.width_in(chart.style);
        let dash = self
            .dash
            .clone()
            .or_else(|| chart.style.line_dash.clone())
            .unwrap_or_else(|| chart.look(&self.common).dash);
        (dash != Dash::None && width > 0.0).then(|| Stroke {
            color: chart.color(self.color, &self.common),
            width,
            round: dash == Dash::Solid,
            ends: if dash == Dash::Solid {
                self.ends
            } else {
                self.broken_ends
            },
            dash: dash.lengths(width),
        })
    }

    /// What fills the gaps between its dashes: a whole line under it.
    fn under(&self, stroke: &Stroke, chart: &Chart) -> Option<Stroke> {
        let color = self.gap_color.filter(|_| !stroke.dash.is_empty())?;
        let color = chart.color(Some(color), &self.common);
        Some(Stroke::solid(color, stroke.width))
    }

    /// The points that have a marker and can be seen.
    fn marked<'a>(
        &'a self,
        places: &[Option<Point>],
        chart: &'a Chart,
    ) -> impl Iterator<Item = usize> + 'a {
        let diagonal = chart.rect.w.hypot(chart.rect.h);
        let marked = self.every.among(places.len(), |i| places[i], diagonal);
        let at = |i: usize| [self.x[i], self.y[i], self.z.as_ref().map_or(0.0, |z| z[i])];
        marked.into_iter().filter(move |&i| chart.holds(at(i)))
    }

    fn marker_look(&self, chart: &Chart, most: f64) -> Option<MarkerLook> {
        let size = self.marker_size_in(chart.style).min(most);
        let color = chart.color(self.color, &self.common);
        let of_look = || chart.look(&self.common).marker;
        let usual = || chart.style.line_marker.clone();
        let mut marker = (self.marker.clone())
            .or_else(usual)
            .or_else(|| chart.style.marked.then(of_look))?;
        if let Some(half) = self.marker_half {
            marker = marker.halved(half);
        }
        let mut look = chart.marker(&marker, size, color);
        if let (Some((_, fill)), Some(paint)) = (&mut look.other, self.marker_other) {
            *fill = Some(chart.color(Some(paint), &self.common)).filter(|c| c.a > 0);
        }
        let edge = self
            .marker_edge
            .map(|edge| chart.color(Some(edge), &self.common));
        let width = self.marker_edge_width;
        if look.fill.is_none() {
            // Only strokes.
            look.stroke = Some(marker.stroke(edge.unwrap_or(color), width.unwrap_or(1.6)));
            return Some(look);
        }
        if let Some(face) = self.marker_face {
            look.fill = Some(chart.color(Some(face), &self.common)).filter(|c| c.a > 0);
        }
        // An inside of another colour than the line needs an edge in that of the line, or nobody sees whose it is.
        let other = self.marker_face.is_some() && look.fill != Some(color);
        if edge.is_some() || width.is_some() || other || look.other.is_some() {
            look.stroke = Some(marker.stroke(edge.unwrap_or(color), width.unwrap_or(1.2)))
                .filter(|s| s.color.a > 0);
        }
        Some(look)
    }
}

impl Artist for Line {
    fn common(&self) -> &Common {
        &self.common
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.common
    }

    fn has_own_color(&self) -> bool {
        self.color.is_some()
    }

    fn corners(&self) -> Option<Vec<[f64; 2]>> {
        Some(self.x.iter().zip(&self.y).map(|(x, y)| [*x, *y]).collect())
    }

    fn extent(&self, axis: usize, scope: Scope, extent: &mut Extent) {
        match [Some(&self.x), Some(&self.y), self.z.as_ref()][axis] {
            Some(values) => values.iter().for_each(|&v| extent.add(v)),
            None => extent.add(0.0),
        }
        // A line goes from side to side, and its heights are best read from zero if that is near.
        let along = axis == 0 && scope.flat;
        extent.margin(if along { 0.02 } else { 0.05 });
        if !along {
            extent.to_zero();
        }
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let z = |i: usize| self.z.as_ref().map_or(0.0, |z| z[i]);
        let places: Vec<Option<Place>> = (0..self.x.len())
            .map(|i| chart.place([self.x[i], self.y[i], z(i)], self.common.zorder))
            .collect();
        if let Some(stroke) = self.stroke(chart) {
            if chart.space.is_flat() {
                // The corners of the steps, if it goes by steps.
                let corners = self.steps.map(|at| {
                    let (x, y) = at.corners(&self.x, &self.y);
                    let place = |(x, y)| chart.place([x, y, 0.0], self.common.zorder);
                    x.into_iter().zip(y).map(place).collect::<Vec<_>>()
                });
                let places = corners.as_ref().unwrap_or(&places);
                let mut path = Path::new();
                // On a map a line between two places is as bent as the map.
                let bent = (corners.is_none() && chart.bends_lines())
                    .then(|| chart.along(&self.x, &self.y));
                let places = bent.as_ref().unwrap_or(places);
                for run in places.split(Option::is_none).filter(|run| run.len() > 1) {
                    let points: Vec<Point> = run.iter().flatten().map(|p| p.0).collect();
                    // Half a pixel of a PNG of 200 pixels per inch.
                    path.line_through(&thin(&points, 0.18));
                }
                let points = self.x.iter().zip(&self.y).map(|(&x, &y)| [x, y]);
                let clip = chart.clip(points);
                if let Some(under) = self.under(&stroke, chart) {
                    let under = Shape {
                        clip: clip.clone(),
                        ..Shape::stroked(path.clone(), under)
                    };
                    marks.push(self.common.zorder, under);
                }
                let line = Shape {
                    clip,
                    ..Shape::stroked(path, stroke)
                };
                marks.push(self.common.zorder, line);
            } else {
                let points: Vec<[f64; 3]> = (0..self.x.len())
                    .map(|i| [self.x[i], self.y[i], z(i)])
                    .collect();
                if let Some(under) = self.under(&stroke, chart) {
                    marks.line(chart, &points, &under);
                }
                marks.line(chart, &points, &stroke);
            }
        }
        if let Some(look) = self.marker_look(chart, f64::INFINITY) {
            let points: Vec<Option<Point>> =
                places.iter().map(|p| p.as_ref().map(|p| p.0)).collect();
            let shown = self.marked(&points, chart);
            chart.markers(&look, shown.filter_map(|i| places[i]).collect(), marks);
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let y = area.y + area.h / 2.0;
        if let Some(stroke) = self.stroke(chart) {
            let inset = if stroke.cap() != Cap::Butt {
                stroke.width / 2.0
            } else {
                0.0
            };
            let path = Path::segment(
                Point::new(area.x + inset, y),
                Point::new(area.right() - inset, y),
            );
            if let Some(under) = self.under(&stroke, chart) {
                out.push(Shape::stroked(path.clone(), under));
            }
            out.push(Shape::stroked(path, stroke));
        }
        if let Some(look) = self.marker_look(chart, chart.style.text_size) {
            out.extend(look.at(vec![Point::new(area.x + area.w / 2.0, y)]));
        }
    }

    fn between(
        &self,
        to: &(dyn Artist + 'static),
        t: f64,
        style: &Style,
    ) -> Option<Box<dyn Artist>> {
        Some(Box::new(tween::lines(self, to.get()?, t, style)))
    }

    fn obstacles(&self, chart: &Chart, out: &mut Vec<Rect>) {
        const STEP: f64 = 5.0;
        let Some(stroke) = self.stroke(chart) else {
            return;
        };
        let place = |i: usize| {
            let at = [self.x[i], self.y[i], self.z.as_ref().map_or(0.0, |z| z[i])];
            chart.place(at, 0.0).map(|p| p.0)
        };
        let points: Vec<Point> = (0..self.x.len()).filter_map(place).collect();
        let wide = stroke.width.max(STEP);
        for pair in thin(&points, STEP).windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let steps = ((b.x - a.x).hypot(b.y - a.y) / STEP)
                .ceil()
                .clamp(1.0, 500.0);
            for k in 0..steps as u32 {
                let t = (f64::from(k) + 0.5) / steps;
                let p = Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
                out.push(Rect::new(p.x - wide / 2.0, p.y - wide / 2.0, wide, wide));
            }
        }
    }

    fn points(&self, chart: &Chart, out: &mut Vec<Point>) {
        if self.marker.is_none() {
            return;
        }
        let at = |i: usize| [self.x[i], self.y[i], self.z.as_ref().map_or(0.0, |z| z[i])];
        let places = (0..self.x.len()).map(|i| chart.place(at(i), 0.0).map(|p| p.0));
        let places: Vec<Option<Point>> = places.collect();
        let shown = self.marked(&places, chart).take(5000);
        out.extend(shown.filter_map(|i| places[i]));
    }

    fn sample_width(&self, text_size: f64) -> f64 {
        1.5 * text_size
    }
}
