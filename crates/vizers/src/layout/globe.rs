//! The grid, the edge and the numbers of a chart whose numbers go through a function of the plane, such as a map of the earth.

use super::draw::{Chart, halo, write};
use super::limits::Limits;
use super::measure::{Plot, TICK_GAP, Tick};
use super::rails::{Ground, through};
use crate::geom::{Path, Point, Rect};
use crate::plane::{Plane, Projection};
use crate::scene::{Clip, Shape, Stroke};
use crate::text::{LINE, Line};

/// How many parts a line of the grid has.
const PARTS: usize = 120;

/// The limits for the marks of a chart: how far the axes go in all of its rectangle, where that is more than along its sides.
pub fn reach(projection: &Projection, limits: &Limits) -> Limits {
    if projection.outline.is_some() {
        return limits.clone();
    }
    let [x0, x1, y0, y1] = projection.bounds;
    let back = Plane::new(&projection.through, limits).inverted();
    let corners = [[x0, y0], [x1, y0], [x0, y1], [x1, y1]].map(|p| back.at(p));
    let ends = [0, 1].map(|i| {
        let all = corners.iter().map(|c| c[i]).filter(|v| v.is_finite());
        let (lo, hi) = all.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
            (lo.min(v), hi.max(v))
        });
        let (from, to) = limits.ends[i];
        // What only rounding has moved stays where it was, for the marks at the very ends.
        let near = |v: f64, old: f64| {
            if (v - old).abs() < 1e-9 * (to - from).abs() {
                old
            } else {
                v
            }
        };
        match (lo < hi, from <= to) {
            (true, true) => (near(lo, from), near(hi, to)),
            (true, false) => (near(hi, from), near(lo, to)),
            _ => (from, to),
        }
    });
    limits.reaching(ends)
}

/// Words of an axis, each with its middle.
struct Put<'a> {
    line: &'a Line,
    middle: Point,
    axis: usize,
    /// Whether it lies on the chart.
    inside: bool,
}

impl Put<'_> {
    fn bounds(&self) -> Rect {
        let (w, h) = (self.line.width, self.line.high());
        Rect::new(self.middle.x - w / 2.0, self.middle.y - h / 2.0, w, h)
    }
}

/// Where a point of the picture is on the page.
fn page(projection: &Projection, plane: &Plane, r: Rect, p: [f64; 2]) -> Point {
    let [x, y] = projection.unit(plane.at(p));
    Point::new(r.x + x * r.w, r.bottom() - y * r.h)
}

/// The line of the grid at a mark.
fn line(
    projection: &Projection,
    plane: &Plane,
    r: Rect,
    axis: usize,
    v: f64,
    ends: (f64, f64),
) -> Vec<Point> {
    let at = |w: f64| if axis == 0 { [v, w] } else { [w, v] };
    let all = plane.line(at(ends.0), at(ends.1), PARTS);
    let page = |p: [f64; 2]| {
        let [x, y] = projection.unit(p);
        Point::new(r.x + x * r.w, r.bottom() - y * r.h)
    };
    all.into_iter().map(page).collect()
}

fn words<'a>(
    plot: &Plot,
    projection: &Projection,
    r: Rect,
    ticks: &'a [Vec<Tick>; 3],
) -> Vec<Put<'a>> {
    let mut out: Vec<Put> = Vec::new();
    let reached = reach(projection, plot.limits);
    let plane = Plane::new(&projection.through, plot.limits);
    for axis in 0..2 {
        let gap = plot.ax.axis(axis).gap.unwrap_or(TICK_GAP);
        for tick in ticks[axis].iter().filter(|t| !t.is_bare()) {
            let (w, h) = (tick.line.width, tick.line.high());
            let put = |middle: Point, inside: bool| Put {
                line: &tick.line,
                middle,
                axis,
                inside,
            };
            if projection.outline.is_none() {
                // Where its line leaves the chart, at the left or below.
                let side = [2, 0][axis];
                let ends = reached.ends[1 - axis];
                let line = line(projection, &plane, r, axis, tick.value, ends);
                let ground = Ground::new(*plot, r);
                let Some((at, _)) = ground.crossings(&line, side).first().copied() else {
                    continue;
                };
                out.push(put(
                    if axis == 0 {
                        at.moved(0.0, gap + h / 2.0)
                    } else {
                        at.moved(-gap - w / 2.0, 0.0)
                    },
                    false,
                ));
                continue;
            }
            let word = match projection.numbers_at[axis] {
                Some(at) => {
                    let p = if axis == 0 {
                        [tick.value, at]
                    } else {
                        [at, tick.value]
                    };
                    let p = page(projection, &plane, r, p);
                    // Above the equator, and beside the meridian in the middle.
                    put(
                        if axis == 0 {
                            p.moved(0.0, -h / 2.0 - 3.0)
                        } else {
                            p.moved(w / 2.0 + 3.0, -h / 2.0 - 3.0)
                        },
                        true,
                    )
                }
                None => {
                    let from = plot.limits.ends[1 - axis].0;
                    let p = if axis == 0 {
                        [tick.value, from]
                    } else {
                        [from, tick.value]
                    };
                    let (p, middle) = (page(projection, &plane, r, p), r.y + r.h / 2.0);
                    if axis == 0 {
                        put(p.moved(0.0, gap + h / 2.0), false)
                    } else {
                        // At the slope of the edge the near corner of the word is what has the distance.
                        let up = ((middle - p.y) / (r.h / 2.0)).clamp(-1.0, 1.0);
                        put(p.moved(-gap - w / 2.0, -up * h / 2.0), false)
                    }
                }
            };
            if out.iter().all(|o| !o.bounds().overlaps(&word.bounds())) {
                out.push(word);
            }
        }
    }
    out
}

/// How far the words go beyond the chart: left, above, right and below.
pub fn margin(
    plot: &Plot,
    projection: &Projection,
    (w, h): (f64, f64),
    ticks: &[Vec<Tick>; 3],
    labels: &[Option<Line>; 3],
) -> [f64; 4] {
    let mut margin = [0.0_f64; 4];
    for word in words(plot, projection, Rect::new(0.0, 0.0, w, h), ticks) {
        let b = word.bounds();
        let over = [-b.x, -b.y, b.right() - w, b.bottom() - h];
        margin.iter_mut().zip(over).for_each(|(m, o)| *m = m.max(o));
    }
    let name = (LINE + 0.3) * plot.style.text_size;
    for (label, side) in labels.iter().zip([3, 0]) {
        if label.is_some() {
            margin[side] += name;
        }
    }
    margin
}

impl Chart<'_> {
    /// The lines of the grid.
    pub(super) fn meridians(&self, projection: &Projection, covered: bool, out: &mut Vec<Shape>) {
        let reached = reach(projection, self.limits);
        let plane = Plane::new(&projection.through, self.limits);
        for i in 0..2 {
            let axis = self.ax.axis(i);
            let forced = axis.grid == Some(true) || axis.minor_grid;
            let faint = forced.then(|| self.style.muted.fade(0.2));
            let Some(color) = self.style.grid.or(faint) else {
                continue;
            };
            let ends = match &projection.grid_ends {
                Some(ends) if i == 0 => ends.find(),
                _ => reached.ends[1 - i],
            };
            let [look, small] = &axis.grid_look;
            let rows = [
                (&self.m.ticks[i], axis.grid.unwrap_or(!covered), 1.0, look),
                (&self.m.minor[i], axis.minor_grid, 0.5, small),
            ];
            for (ticks, wanted, thick, look) in rows {
                let ticks = ticks.iter().filter(|_| wanted);
                let lines: Vec<Vec<Point>> = ticks
                    .map(|t| line(projection, &plane, self.rect, i, t.value, ends))
                    .collect();
                let path = through(&lines);
                let stroke = look.stroke(self.style, color, thick);
                let Some(stroke) = stroke.filter(|_| !path.is_empty()) else {
                    continue;
                };
                let clip = projection
                    .outline
                    .is_none()
                    .then_some(Clip::Rect(self.rect));
                out.push(Shape {
                    clip,
                    ..Shape::stroked(path, stroke)
                });
            }
        }
    }

    /// The line around it.
    pub(super) fn around(&self, projection: &Projection, covered: bool) -> Option<Shape> {
        let border = &self.style.frame;
        let edge = &self.ax.frame[3];
        // Without its edge nobody would see that it is a map.
        let usual = self.style.axis_line || projection.outline.is_some();
        let shown = edge.shown.unwrap_or(usual && !covered);
        let color = edge
            .color
            .map(|c| self.style.color(c))
            .or(border.color)
            .unwrap_or(self.style.muted);
        let usual = if border.width > 0.0 {
            border.width
        } else {
            1.0
        };
        let stroke = Stroke::solid(color, edge.width.unwrap_or(usual));
        let path = match &self.edge {
            Some(edge) => (**edge).clone(),
            None => Path::rect(self.rect),
        };
        shown.then(|| Shape::stroked(path, stroke))
    }

    /// The numbers and the names of its axes.
    pub(super) fn degrees(&self, projection: &Projection, out: &mut Vec<Shape>) {
        let (r, m) = (self.rect, self.m);
        for word in words(&self.plot(), projection, r, &m.ticks) {
            let at = word.middle.moved(0.0, word.line.middle());
            let before = out.len();
            write(out, word.line, at, 0.5, self.number_color(word.axis));
            if word.inside && out.len() > before {
                out.insert(before, halo(&out[before], self.style));
            }
        }
        let size = self.style.text_size;
        if let Some(name) = &m.label[0] {
            let y = r.bottom() + m.margin[3] - m.below - 0.25 * size;
            write(
                out,
                name,
                Point::new(r.x + r.w / 2.0, y),
                0.5,
                self.name_color(0),
            );
        }
        if let Some(name) = &m.label[1] {
            let at = Point::new(r.x - m.margin[0] + name.rise, r.y + r.h / 2.0);
            super::draw::write_turned(out, name, at, 0.5, self.name_color(1), 90.0);
        }
    }
}
