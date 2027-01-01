//! The circles, the spokes and the words of a polar chart.

use super::draw::{Chart, write_turned};
use super::limits::Limits;
use super::measure::{Plot, Tick};
use crate::color::Color;
use crate::geom::{Path, Point, Rect};
use crate::scene::{Shape, Stroke};
use crate::space::{Disc, Polar, Space};
use crate::style::Dash;
use crate::text::{CAP, LINE, Line};

/// Between the circle and the angles around it.
const GAP: f64 = 7.0;

/// Where a polar chart is in a rectangle.
pub fn space(polar: Polar, limits: &Limits, rect: Rect) -> Space {
    // The hole is what the middle is less than the least value, as a part of all there is from the middle out.
    let hole = polar.origin.map_or(0.0, |origin| {
        let at = limits.unit(1, origin);
        if at.is_finite() && at < 0.0 {
            -at / (1.0 - at)
        } else {
            0.0
        }
    });
    Space::round(polar, rect, limits.ends[0], hole)
}

fn disc(polar: Polar, limits: &Limits, rect: Rect) -> Option<Disc> {
    space(polar, limits, rect).disc
}

/// How high it is for its width.
pub fn aspect(polar: Polar, limits: &Limits) -> f64 {
    disc(polar, limits, Rect::new(0.0, 0.0, 1.0, 1.0)).map_or(1.0, |d| d.aspect())
}

/// How much room there is for the angles around it, and for the numbers from the middle out.
pub fn lengths(polar: Polar, limits: &Limits, (w, h): (f64, f64)) -> [f64; 3] {
    let disc = disc(polar, limits, Rect::new(0.0, 0.0, w, h));
    disc.map_or([0.0; 3], |d| {
        [d.sweep.abs() * d.radius, d.radius * (1.0 - d.hole), 0.0]
    })
}

/// A word with its middle.
struct Word<'a> {
    line: &'a Line,
    middle: Point,
}

impl Word<'_> {
    fn bounds(&self, size: f64) -> Rect {
        let (w, h) = (self.line.width, CAP * size);
        Rect::new(self.middle.x - w / 2.0, self.middle.y - h / 2.0, w, h)
    }
}

/// The angles around the circle.
fn angles<'a>(disc: &Disc, ticks: &'a [Tick], size: f64, gap: f64) -> Vec<Word<'a>> {
    let word = |t: &'a Tick| {
        let (sin, cos) = disc.angle(t.unit).sin_cos();
        let edge = disc.at(t.unit, 1.0);
        // The near side of the word is at the gap.
        let out = |half: f64, part: f64| (gap + half) * part;
        Word {
            line: &t.line,
            middle: Point::new(
                edge.x + out(t.line.width / 2.0, cos),
                edge.y - out(CAP * size / 2.0, sin),
            ),
        }
    };
    ticks.iter().filter(|t| !t.is_bare()).map(word).collect()
}

/// The numbers from the middle out: along a line between two spokes, or beside the first side of a part of a circle.
fn numbers<'a>(
    disc: &Disc,
    polar: Polar,
    limits: &Limits,
    ticks: &'a [Tick],
    size: f64,
) -> Vec<Word<'a>> {
    let degrees = polar.numbers_at.unwrap_or(22.5);
    let inside = disc.is_whole() || polar.numbers_at.is_some();
    let turn = if inside {
        limits.unit(0, degrees.to_radians())
    } else {
        0.0
    };
    let angle = disc.angle(turn);
    // Across the line, away from the chart.
    let way = if disc.sweep > 0.0 { -1.0 } else { 1.0 };
    let (nx, ny) = (-angle.sin() * way, -angle.cos() * way);
    let word = |t: &'a Tick| {
        let p = disc.at(turn, t.unit);
        let (dx, dy) = if inside {
            (0.0, 0.0)
        } else {
            let half = (t.line.width / 2.0, CAP * size / 2.0);
            (nx * (GAP + half.0), ny * (GAP + half.1))
        };
        Word {
            line: &t.line,
            middle: Point::new(p.x + dx, p.y + dy),
        }
    };
    let seen = |t: &&Tick| !t.is_bare() && (t.unit > 1e-9 || !inside);
    ticks.iter().filter(seen).map(word).collect()
}

/// How far the words go beyond the chart: left, above, right and below.
pub fn margin(
    plot: &Plot,
    (w, h): (f64, f64),
    ticks: &[Vec<Tick>; 3],
    labels: &[Option<Line>; 3],
) -> [f64; 4] {
    let crate::space::View::Polar(polar) = plot.ax.view else {
        return [0.0; 4];
    };
    let Some(disc) = disc(polar, plot.limits, Rect::new(0.0, 0.0, w, h)) else {
        return [0.0; 4];
    };
    let mut margin = [0.0_f64; 4];
    let sizes = [plot.text_size(0), plot.text_size(1)];
    let gap = plot.ax.x.gap.unwrap_or(GAP);
    let angles = angles(&disc, &ticks[0], sizes[0], gap);
    let numbers = numbers(&disc, polar, plot.limits, &ticks[1], sizes[1]);
    let words = angles.iter().map(|w| w.bounds(sizes[0]));
    for b in words.chain(numbers.iter().map(|w| w.bounds(sizes[1]))) {
        let over = [-b.x, -b.y, b.right() - w, b.bottom() - h];
        margin.iter_mut().zip(over).for_each(|(m, o)| *m = m.max(o));
    }
    let name = (LINE + 0.3) * plot.style.text_size;
    if labels[0].is_some() {
        margin[3] += name;
    }
    if labels[1].is_some() {
        margin[0] += name;
    }
    margin
}

impl Chart<'_> {
    /// The circles and the spokes.
    pub(super) fn rings(&self, disc: &Disc, covered: bool, out: &mut Vec<Shape>) {
        let axes = [&self.ax.x, &self.ax.y];
        for (i, axis) in axes.into_iter().enumerate() {
            let forced = axis.grid == Some(true);
            let faint = forced.then(|| self.style.muted.fade(0.2));
            let Some(color) = self.style.grid.or(faint) else {
                continue;
            };
            let mut path = Path::new();
            let line = |path: &mut Path, unit: f64| {
                path.extend(if i == 0 {
                    Path::segment(disc.at(unit, 0.0), disc.at(unit, 1.0))
                } else {
                    disc.arc(0.0, 1.0, unit)
                });
            };
            if axis.grid.unwrap_or(!covered) {
                let inside = self.m.ticks[i].iter().filter(|t| i == 0 || t.unit > 1e-9);
                inside.for_each(|t| line(&mut path, t.unit));
            }
            if axis.minor_grid {
                self.m.minor[i].iter().for_each(|t| line(&mut path, t.unit));
            }
            if !path.is_empty() {
                let (width, dash) = (self.style.grid_width, &self.style.grid_dash);
                if width > 0.0 && *dash != Dash::None {
                    let line = Stroke {
                        dash: dash.lengths(width),
                        ..Stroke::solid(color, width)
                    };
                    out.push(Shape::stroked(path, line));
                }
            }
        }
    }

    /// The line around it.
    pub(super) fn rim(&self, disc: &Disc, covered: bool) -> Option<Shape> {
        let edge = &self.ax.frame[3];
        let shown = edge.shown.unwrap_or(self.style.axis_line && !covered);
        let color = edge
            .color
            .or(self.style.frame.color)
            .unwrap_or(self.style.muted);
        let stroke = Stroke::solid(color, edge.width.unwrap_or(self.style.frame.width));
        shown.then(|| Shape::stroked(disc.outline(), stroke))
    }

    pub(super) fn words_around(&self, disc: &Disc, polar: Polar, out: &mut Vec<Shape>) {
        let (m, r) = (self.m, self.rect);
        let sizes = [self.plot().text_size(0), self.plot().text_size(1)];
        let put = |out: &mut Vec<Shape>, word: &Word, size: f64, color: Color| {
            let base = Point::new(word.middle.x, word.middle.y + CAP * size / 2.0);
            write_turned(out, word.line, base, 0.5, color, 0.0);
        };
        let gap = self.ax.x.gap.unwrap_or(GAP);
        for word in angles(disc, &m.ticks[0], sizes[0], gap) {
            put(out, &word, sizes[0], self.number_color(0));
        }
        let inside = disc.is_whole() || polar.numbers_at.is_some();
        for word in numbers(disc, polar, self.limits, &m.ticks[1], sizes[1]) {
            let before = out.len();
            put(out, &word, sizes[1], self.number_color(1));
            if let (true, Some(shape)) = (inside, out.get(before).cloned()) {
                // They stand on the data, so they bring a little of the slide with them.
                let halo = Stroke {
                    round: true,
                    ..Stroke::solid(self.style.paper.fade(0.85), 3.0)
                };
                let behind = Shape {
                    fill: None,
                    stroke: Some(halo),
                    text: None,
                    ..shape
                };
                out.insert(before, behind);
            }
        }
        let size = self.style.text_size;
        if let Some(name) = &m.label[0] {
            let y = r.bottom() + m.margin[3] - 0.25 * size;
            let at = Point::new(r.x + r.w / 2.0, y);
            write_turned(out, name, at, 0.5, self.name_color(0), 0.0);
        }
        if let Some(name) = &m.label[1] {
            let at = Point::new(r.x - m.margin[0] + CAP * size, r.y + r.h / 2.0);
            write_turned(out, name, at, 0.5, self.name_color(1), 90.0);
        }
    }
}
