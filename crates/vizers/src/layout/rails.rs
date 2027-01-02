//! Lines with marks, numbers and a name along them, wherever they run, and grids of curves.

use super::draw::{Chart, halo, write_turned};
use super::measure::{Plot, TICK_GAP, Tick};
use crate::axis::TickWay;
use crate::color::Paint;
use crate::font::Font;
use crate::geom::{Path, Point, Rect, Step};
use crate::plane::Plane;
use crate::rail::{Course, Curves, Extremes, Lead, Rail, RailMarks, RailTip, RailWords};
use crate::scene::{Clip, Shape, Stroke};
use crate::text::{Line, Weight};

/// How many parts a curve has.
const PARTS: usize = 120;
/// Between the numbers of a rail and its name.
const NAME_GAP: f64 = 6.0;

/// Degrees against the clock as a way on the page.
fn way(degrees: f64) -> Point {
    let (sin, cos) = degrees.to_radians().sin_cos();
    Point::new(cos, -sin)
}

fn angle(from: Point, to: Point) -> f64 {
    (from.y - to.y).atan2(to.x - from.x).to_degrees()
}

/// A mark with its number.
struct Stand {
    at: Point,
    /// The way that the mark goes, and the way of the rail there, in degrees.
    normal: f64,
    along: f64,
    words: Option<Line>,
    small: bool,
}

/// Words at their place on the page.
pub struct Word {
    pub line: Line,
    middle: Point,
    turn: f64,
}

impl Word {
    /// How far it goes from its middle, across and down.
    fn half(&self) -> (f64, f64) {
        let (sin, cos) = self.turn.to_radians().sin_cos();
        let (w, h) = (self.line.width, self.line.high());
        (
            (w * cos.abs() + h * sin.abs()) / 2.0,
            (w * sin.abs() + h * cos.abs()) / 2.0,
        )
    }

    fn bounds(&self) -> Rect {
        let (w, h) = self.half();
        Rect::new(self.middle.x - w, self.middle.y - h, 2.0 * w, 2.0 * h)
    }

    /// Whether two words touch: they do unless a line can go between them that is straight for one of them.
    fn touches(&self, other: &Self) -> bool {
        let apart = |a: &Self, b: &Self| {
            [a.turn, a.turn + 90.0].into_iter().any(|turn| {
                let to = way(turn);
                let reach = |word: &Self| {
                    let (sin, cos) = (word.turn - turn).to_radians().sin_cos();
                    (word.line.width * cos.abs() + word.line.high() * sin.abs()) / 2.0
                };
                let far = (a.middle.x - b.middle.x) * to.x + (a.middle.y - b.middle.y) * to.y;
                far.abs() > reach(a) + reach(b) + 2.0
            })
        };
        !(apart(self, other) || apart(other, self))
    }
}

/// How far the numbers of a rail go from its line, how long its marks are, and how far these go to the side of the words.
#[derive(Clone, Copy)]
struct Room {
    reach: f64,
    marks: [f64; 2],
    out: f64,
}

/// A rail that has its place.
pub struct Track<'a> {
    pub rail: &'a Rail,
    /// What can be seen of its line, in one part or in several.
    runs: Vec<Vec<Point>>,
    /// Large marks and small ones, each from its foot to its end.
    marks: [Vec<(Point, Point)>; 2],
    numbers: Vec<Word>,
    name: Option<Word>,
    /// How far its numbers and its marks are from the line, for its name.
    room: Room,
    /// How far its tip goes beyond the line.
    tip: f64,
    /// Whether it lies on the data, and not at a side of the chart.
    inside: bool,
}

/// A chart with its place.
pub(super) struct Ground<'a> {
    pub plot: Plot<'a>,
    pub rect: Rect,
    /// What a grid of curves goes through to the data.
    plane: Option<Plane<'a>>,
}

impl<'a> Ground<'a> {
    pub fn new(plot: Plot<'a>, rect: Rect) -> Self {
        let curves = plot.ax.curves.as_deref();
        Self {
            plane: curves.map(|curves| curves.plane(plot.limits)),
            plot,
            rect,
        }
    }

    /// Where a point of the data is on the page.
    fn page(&self, [x, y]: [f64; 2]) -> Point {
        let (r, limits) = (self.rect, self.plot.limits);
        Point::new(
            r.x + limits.unit(0, x) * r.w,
            r.bottom() - limits.unit(1, y) * r.h,
        )
    }

    fn holds(&self, p: Point) -> bool {
        let r = self.rect;
        let more = 1e-6 * (r.w + r.h);
        (r.x - more..=r.right() + more).contains(&p.x)
            && (r.y - more..=r.bottom() + more).contains(&p.y)
    }

    /// A line of the grid, along which coordinate `fixed` has this value.
    fn curve(&self, plane: &Plane, fixed: usize, value: f64, ends: (f64, f64)) -> Vec<Point> {
        let at = |v: f64| if fixed == 0 { [value, v] } else { [v, value] };
        let all = plane.line(at(ends.0), at(ends.1), PARTS);
        all.into_iter().map(|p| self.page(p)).collect()
    }

    fn ends(&self, curves: &Curves, plane: &Plane) -> [(f64, f64); 2] {
        let [x, y, _] = self.plot.limits.ends;
        curves.ends(plane, x, y)
    }

    /// The parts of a line that are in the chart, cut at its sides.
    fn seen(&self, line: &[Point]) -> Vec<Vec<Point>> {
        let mut runs: Vec<Vec<Point>> = Vec::new();
        let mut open = false;
        for pair in line.windows(2) {
            let Some((a, b)) = cut(pair[0], pair[1], self.rect) else {
                open = false;
                continue;
            };
            match runs.last_mut().filter(|_| open) {
                Some(run) => run.push(b),
                None => runs.push(vec![a, b]),
            }
            open = b == pair[1];
        }
        // The end of a line that goes around is its start.
        let near = |a: &Point, b: &Point| (a.x - b.x).hypot(a.y - b.y) < 1e-3;
        let closed = matches!((runs.first(), runs.last()), (Some(first), Some(last))
            if runs.len() > 1 && near(&first[0], &last[last.len() - 1]));
        if closed && let Some(mut last) = runs.pop() {
            last.extend(runs[0].drain(1..));
            runs[0] = last;
        }
        runs
    }

    /// Where a line goes through a side of the chart or ends at it, and its way there in degrees.
    pub fn crossings(&self, line: &[Point], side: usize) -> Vec<(Point, f64)> {
        let r = self.rect;
        let (upright, edge) = match side {
            0 => (true, r.x),
            1 => (true, r.right()),
            2 => (false, r.bottom()),
            _ => (false, r.y),
        };
        let inwards = if matches!(side, 0 | 3) { 1.0 } else { -1.0 };
        let depth = |p: Point| inwards * (if upright { p.x } else { p.y } - edge);
        let inside = |depth: f64| depth > 1e-6;
        let cross = |pair: &[Point]| {
            let (a, b) = (pair[0], pair[1]);
            let (from, to) = (depth(a), depth(b));
            if !(from.is_finite() && to.is_finite()) || inside(from) == inside(to) {
                return None;
            }
            let t = from / (from - to);
            let at = Point::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y));
            self.holds(at).then(|| (at, angle(a, b)))
        };
        line.windows(2).filter_map(cross).collect()
    }
}

/// The part of a segment that is in a rectangle.
fn cut(a: Point, b: Point, r: Rect) -> Option<(Point, Point)> {
    if ![a.x, a.y, b.x, b.y].iter().all(|v| v.is_finite()) {
        return None;
    }
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let (mut from, mut to) = (0.0_f64, 1.0_f64);
    for (d, near, far) in [
        (dx, r.x - a.x, r.right() - a.x),
        (dy, r.y - a.y, r.bottom() - a.y),
    ] {
        if d == 0.0 {
            if near > 1e-9 || far < -1e-9 {
                return None;
            }
            continue;
        }
        let (enter, leave) = (near / d, far / d);
        from = from.max(enter.min(leave));
        to = to.min(enter.max(leave));
    }
    let at = |t: f64| match t {
        0.0 => a,
        1.0 => b,
        t => Point::new(a.x + t * dx, a.y + t * dy),
    };
    (from <= to).then(|| (at(from), at(to)))
}

/// How much of the length of a mark is outside of the line.
fn outside(way: TickWay) -> f64 {
    match way {
        TickWay::Out | TickWay::Both => 1.0,
        TickWay::In => 0.0,
    }
}

/// How long marks are.
fn length(rail: &Rail, marks: &RailMarks, usual: f64) -> f64 {
    if marks.shown == Some(false) || rail.hidden {
        return 0.0;
    }
    let asked = marks.shown == Some(true);
    let usual = if asked { usual.max(4.0) } else { usual };
    marks.length.unwrap_or(usual)
}

impl Plot<'_> {
    /// All rails of a chart that has its data here.
    pub fn rails(&self, rect: Rect) -> Vec<Track<'_>> {
        let ground = Ground::new(*self, rect);
        if self.ax.hide_axes {
            return Vec::new();
        }
        let rails = self.ax.rails.iter().flatten().filter(|r| !r.hidden);
        let mut all: Vec<Track> = rails.filter_map(|rail| ground.lay(rail)).collect();
        // A number of a line across the chart leaves the place to those at the sides.
        let (inner, sides): (Vec<&mut Track>, Vec<&mut Track>) =
            all.iter_mut().partition(|t| t.inside);
        for track in inner {
            let free = |word: &Word| {
                let mut taken = sides.iter().flat_map(|side| &side.numbers);
                !taken.any(|other| other.touches(word))
            };
            track.numbers.retain(free);
        }
        // And its name goes along it to where no other words are.
        for i in 0..all.len() {
            let track = &all[i];
            let free = |name: &Word| {
                let others = all.iter().enumerate().filter(|(k, _)| *k != i);
                let mut taken = others.flat_map(|(_, t)| t.numbers.iter().chain(&t.name));
                !taken.any(|other| other.touches(name))
            };
            if !track.inside || track.name.as_ref().is_none_or(free) {
                continue;
            }
            let places = [0.35, 0.65, 0.2, 0.8].into_iter();
            let names =
                places.filter_map(|at| ground.name(track.rail, &track.runs, track.room, at));
            if let Some(name) = names.into_iter().find(free) {
                all[i].name = Some(name);
            }
        }
        all
    }
}

impl<'a> Ground<'a> {
    fn font(&self, rail: &Rail) -> (Font, f64) {
        let style = self.plot.style;
        let own = &self.plot.ax.axis(rail.axis).tick_font;
        let usual = own.over(&style.fonts.ticks[rail.axis.min(1)]);
        let font = rail.numbers.font.over(&usual);
        let size = font.points(style.text_size, style);
        (font, size)
    }

    /// The marks of a straight rail along `x` (0) or `y` (1), at this place of the other axis.
    fn straight(&self, rail: &Rail, axis: usize, across: f64) -> Vec<Stand> {
        let r = self.rect;
        let length = if axis == 0 { r.w } else { r.h };
        // Words that lie along the line stand beside each other.
        let in_row = matches!(rail.numbers.lead, Lead::Below | Lead::Above) == (axis == 0)
            || matches!(rail.numbers.lead, Lead::Below | Lead::Above);
        let (large, small) = self.plot.ruler(axis, length, in_row).marks();
        let (font, size) = self.font(rail);
        let stand = |tick: Tick, small: bool| {
            let at = if axis == 0 {
                Point::new(r.x + tick.unit * r.w, across)
            } else {
                Point::new(across, r.bottom() - tick.unit * r.h)
            };
            let words = std::iter::once(&tick.line).chain(&tick.under);
            let words: Vec<&str> = words.map(|l| l.text.as_str()).collect();
            let words = words.join("\n");
            let style = self.plot.style;
            Stand {
                at,
                normal: [90.0, 0.0][axis],
                along: [0.0, 90.0][axis],
                words: (!words.is_empty()).then(|| font.line(&words, size, Weight::Regular, style)),
                small,
            }
        };
        let large = large.into_iter().map(|t| stand(t, false));
        large
            .chain(small.into_iter().map(|t| stand(t, true)))
            .collect()
    }

    fn lay(&self, rail: &'a Rail) -> Option<Track<'a>> {
        let (r, style) = (self.rect, self.plot.style);
        let curves = self.plot.ax.curves.as_deref().zip(self.plane.as_ref());
        let (font, size) = self.font(rail);
        let line_of = |words: &str| {
            let words = words.trim();
            (!words.is_empty()).then(|| font.line(words, size, Weight::Regular, style))
        };
        let side_line = |side: usize| {
            let [left, right, below, above] = [r.x, r.right(), r.bottom(), r.y];
            match side {
                0 => [Point::new(left, below), Point::new(left, above)],
                1 => [Point::new(right, below), Point::new(right, above)],
                2 => [Point::new(left, below), Point::new(right, below)],
                _ => [Point::new(left, above), Point::new(right, above)],
            }
        };
        let (line, mut stands, usual): (Vec<Point>, Vec<Stand>, f64) = match rail.course {
            Course::Side { side, marks } => {
                let line = side_line(side);
                let axis = usize::from(side < 2);
                let stands = match curves {
                    None => {
                        let at = if axis == 0 { line[0].y } else { line[0].x };
                        self.straight(rail, axis, at)
                    }
                    Some((curves, plane)) => {
                        let (written, ends) = (marks.unwrap_or(axis), self.ends(curves, plane));
                        let mut stands = Vec::new();
                        for fixed in [written, 1 - written] {
                            let (lo, hi) = ends[fixed];
                            for level in curves.steps[fixed].levels(lo, hi) {
                                let curve = self.curve(plane, fixed, level.value, ends[1 - fixed]);
                                for (at, normal) in self.crossings(&curve, side) {
                                    stands.push(Stand {
                                        at,
                                        normal,
                                        along: [0.0, 90.0][axis],
                                        words: line_of(&level.words).filter(|_| fixed == written),
                                        small: false,
                                    });
                                }
                            }
                        }
                        stands
                    }
                };
                let small = stands.iter().any(|s| s.small);
                let usual = if curves.is_some() {
                    4.0
                } else {
                    self.plot.mark_lengths(axis, small)[0]
                };
                (line.to_vec(), stands, usual)
            }
            Course::Through { axis, value } => {
                let unit = self.plot.limits.unit(1 - axis, value);
                if !(-1e-9..=1.0 + 1e-9).contains(&unit) {
                    return None;
                }
                let line = if axis == 0 {
                    let y = r.bottom() - unit * r.h;
                    [Point::new(r.x, y), Point::new(r.right(), y)]
                } else {
                    let x = r.x + unit * r.w;
                    [Point::new(x, r.bottom()), Point::new(x, r.y)]
                };
                let at = if axis == 0 { line[0].y } else { line[0].x };
                (line.to_vec(), self.straight(rail, axis, at), 4.0)
            }
            Course::Curve { fixed, value, ends } => {
                let (curves, plane) = curves?;
                let (along, seen) = (1 - fixed, self.ends(curves, plane));
                // What begins again can be counted from any of its turns, so there the ends that were asked for hold.
                let around = matches!(curves.extremes, Extremes::Seen { cycles, .. } if cycles[along].is_some());
                let (lo, hi) = if around && ends.0.is_finite() && ends.1.is_finite() {
                    ends
                } else {
                    (
                        seen[along].0.min(seen[along].1).max(ends.0),
                        seen[along].0.max(seen[along].1).min(ends.1),
                    )
                };
                if lo.partial_cmp(&hi) != Some(std::cmp::Ordering::Less) {
                    return None;
                }
                let line = self.curve(plane, fixed, value, (lo, hi));
                let at = |v: f64, by: [f64; 2]| {
                    let mut p = [0.0; 2];
                    (p[fixed], p[along]) = (value + by[0], v + by[1]);
                    self.page(plane.at(p))
                };
                // A little way towards the end that is further.
                let little = |v: f64, lo: f64, hi: f64| {
                    let step = (hi - lo).abs() * 1e-5;
                    if hi - v >= v - lo { step } else { -step }
                };
                let room = seen[fixed];
                let (a, b) = (room.0.min(room.1), room.0.max(room.1));
                let mut stands = Vec::new();
                for level in curves.steps[along].levels(lo, hi) {
                    let v = level.value;
                    let more = (hi - lo) * 1e-9;
                    if !(lo - more..=hi + more).contains(&v) {
                        continue;
                    }
                    let here = at(v, [0.0, 0.0]);
                    if !self.holds(here) {
                        continue;
                    }
                    let (out, on) = (little(value, a, b), little(v, lo, hi));
                    let way = |to: Point, by: f64| {
                        if by > 0.0 {
                            angle(here, to)
                        } else {
                            angle(to, here)
                        }
                    };
                    stands.push(Stand {
                        at: here,
                        normal: way(at(v, [out, 0.0]), out),
                        along: way(at(v, [0.0, on]), on),
                        words: line_of(&level.words),
                        small: false,
                    });
                }
                (line, stands, 4.0)
            }
        };
        let (dx, dy) = (rail.offset.0, -rail.offset.1);
        let mut runs = if matches!(rail.course, Course::Curve { .. }) {
            self.seen(&line)
        } else {
            vec![line]
        };
        runs.iter_mut().flatten().for_each(|p| *p = p.moved(dx, dy));
        stands.iter_mut().for_each(|s| s.at = s.at.moved(dx, dy));

        let lengths = [
            length(rail, &rail.marks, usual),
            length(rail, &rail.small_marks, 0.6 * usual),
        ];
        let out = lengths[0] * outside(rail.marks.way);
        let gap = |words: &RailWords| words.gap.map_or(TICK_GAP.max(out + 3.5), |gap| out + gap);
        let mut marks = [Vec::new(), Vec::new()];
        for stand in &stands {
            let to_words = label_way(&rail.numbers, stand.along);
            // Away from the words, along the line of the grid.
            let turn = (to_words - stand.normal).rem_euclid(360.0);
            let back = if (90.0..=270.0).contains(&turn) {
                stand.normal
            } else {
                stand.normal + 180.0
            };
            let look = if stand.small {
                &rail.small_marks
            } else {
                &rail.marks
            };
            let long = lengths[usize::from(stand.small)];
            if long <= 0.0 {
                continue;
            }
            let (from, to) = match look.way {
                TickWay::Out => (-long, 0.0),
                TickWay::In => (0.0, long),
                TickWay::Both => (-long, long),
            };
            let (way, p) = (way(back), stand.at);
            marks[usize::from(stand.small)].push((
                p.moved(way.x * from, way.y * from),
                p.moved(way.x * to, way.y * to),
            ));
        }

        // The numbers, and how far they go from the line.
        let mut reach = out;
        let mut numbers: Vec<Word> = Vec::new();
        if !rail.numbers.hidden {
            let lines = || stands.iter().filter_map(|s| s.words.as_ref());
            let wide = lines().map(|l| l.width).fold(0.0, f64::max);
            let rise = lines().map(|l| l.rise).fold(0.0, f64::max);
            let fall = lines().map(|l| l.fall).fold(0.0, f64::max);
            if wide > 0.0 {
                let gap = gap(&rail.numbers);
                let (near, all) = rail.numbers.room(wide, rise, fall);
                reach = gap + all;
                let loose = self.plot.ax.curves.is_some();
                for stand in stands {
                    let Some(line) = stand.words else { continue };
                    let word = rail
                        .numbers
                        .word(line, stand.at, stand.along, gap + near, NUMBERS);
                    // Where curves come together there is no room for all.
                    if !(loose && numbers.iter().any(|other| other.touches(&word))) {
                        numbers.push(word);
                    }
                }
            }
        }
        let room = Room {
            reach,
            marks: lengths,
            out,
        };
        let name = self.name(rail, &runs, room, 0.5);
        let tip = match rail.line.tip {
            Some(RailTip::Open(times) | RailTip::Full(times, _)) => 0.9 * times * size,
            None => 0.0,
        };
        Some(Track {
            rail,
            runs,
            marks,
            numbers,
            name,
            room,
            tip,
            inside: match rail.course {
                Course::Side { .. } => false,
                Course::Through { .. } => true,
                Course::Curve { fixed, value, .. } => !self.plot.ax.curves.iter().any(|c| {
                    matches!(c.extremes, Extremes::Fixed(ends)
                        if value == ends[fixed].0 || value == ends[fixed].1)
                }),
            },
        })
    }

    /// The name of a rail beside this part of what can be seen of its line, from 0 to 1.
    fn name(&self, rail: &Rail, runs: &[Vec<Point>], room: Room, part: f64) -> Option<Word> {
        let Room { reach, marks, out } = room;
        let style = self.plot.style;
        let own = self.plot.ax.axis(rail.axis);
        let words = rail.label.as_ref().unwrap_or(&own.label);
        if rail.name.hidden || words.is_empty() {
            return None;
        }
        let font = rail
            .name
            .font
            .over(&own.label_font)
            .over(&style.fonts.label);
        let line = font.line(words, style.text_size, Weight::Regular, style);
        let long = |run: &Vec<Point>| -> f64 {
            let parts = run.windows(2);
            parts
                .map(|p| (p[1].x - p[0].x).hypot(p[1].y - p[0].y))
                .sum()
        };
        let run = runs.iter().max_by(|a, b| long(a).total_cmp(&long(b)))?;
        let mut left = long(run) * part;
        let mut at = (*run.first()?, 0.0);
        for pair in run.windows(2) {
            let part = (pair[1].x - pair[0].x).hypot(pair[1].y - pair[0].y);
            at = (pair[0], angle(pair[0], pair[1]));
            if part >= left {
                let t = if part > 0.0 { left / part } else { 0.0 };
                at.0 = Point::new(
                    pair[0].x + t * (pair[1].x - pair[0].x),
                    pair[0].y + t * (pair[1].y - pair[0].y),
                );
                break;
            }
            left -= part;
        }
        let beyond = if rail.name.at_left == rail.numbers.at_left {
            reach
        } else {
            // The marks go to the other side as far as they are not outside.
            let inner = |look: &RailMarks, long: f64| match look.way {
                TickWay::Out => 0.0,
                _ => long,
            };
            inner(&rail.marks, marks[0]).max(inner(&rail.small_marks, marks[1]))
        };
        let nothing = beyond <= out;
        let gap = rail
            .name
            .gap
            .unwrap_or(if nothing { TICK_GAP } else { NAME_GAP });
        Some(rail.name.word(line, at.0, at.1, beyond + gap, NAMES))
    }
}

/// The way from a line to its words, in degrees.
fn label_way(words: &RailWords, along: f64) -> f64 {
    along - 90.0 + if words.at_left { 180.0 } else { 0.0 }
}

/// How words are turned beside a line that goes to the left, right, below and above, and where their anchor is: from the left, and
/// from the foot. `None` is the baseline.
type Turns = [(f64, f64, Option<f64>); 4];
const NUMBERS: Turns = [
    (90.0, 1.0, Some(0.5)),
    (-90.0, 0.0, Some(0.5)),
    (0.0, 0.5, None),
    (180.0, 0.5, None),
];
const NAMES: Turns = [
    (180.0, 0.5, Some(0.0)),
    (0.0, 0.5, Some(1.0)),
    (0.0, 0.5, Some(1.0)),
    (180.0, 0.5, Some(0.0)),
];

fn index(lead: Lead) -> usize {
    match lead {
        Lead::Left => 0,
        Lead::Right => 1,
        Lead::Below => 2,
        Lead::Above => 3,
    }
}

impl RailWords {
    /// How far the anchors of numbers are from where the room for them begins, and how deep that room is.
    fn room(&self, wide: f64, rise: f64, fall: f64) -> (f64, f64) {
        let (_, across, up) = NUMBERS[index(self.lead)];
        let across = self.anchor[0].unwrap_or(across);
        let up = self.anchor[1].or(up);
        let high = rise + fall;
        match self.lead {
            Lead::Left => ((1.0 - across) * wide, wide),
            Lead::Right => (across * wide, wide),
            Lead::Below => (up.map_or(rise, |up| (1.0 - up) * high), high),
            Lead::Above => (up.map_or(fall, |up| up * high), high),
        }
    }

    /// Words so far from a place on a line that goes this way.
    fn word(&self, line: Line, at: Point, along: f64, far: f64, turns: Turns) -> Word {
        let (turn, across, up) = turns[index(self.lead)];
        let to = label_way(self, along);
        let turn = to + 90.0 + turn + self.turn;
        let across = self.anchor[0].unwrap_or(across);
        // From the anchor to the middle, along the words and up from them.
        let right = (0.5 - across) * line.width;
        let foot = (line.rise - line.fall) / 2.0;
        let above = match self.anchor[1].or(up) {
            Some(up) => (0.5 - up) * line.high(),
            None => foot,
        };
        let (out, on, over) = (way(to), way(turn), way(turn + 90.0));
        let middle = Point::new(
            at.x + far * out.x + right * on.x + above * over.x,
            at.y + far * out.y + right * on.y + above * over.y,
        );
        // Nothing is written upside down.
        let level = (turn + 180.0).rem_euclid(360.0) - 180.0;
        let turn = if level > 90.0 + 1e-6 {
            level - 180.0
        } else if level < -90.0 - 1e-6 {
            level + 180.0
        } else {
            level
        };
        Word { line, middle, turn }
    }
}

impl Track<'_> {
    /// How far it goes beyond a chart: left, right, below and above.
    pub fn beyond(&self, r: Rect) -> [f64; 4] {
        let mut beyond = [0.0_f64; 4];
        let mut add = |b: Rect, most: f64| {
            let by = [
                r.x - b.x,
                b.right() - r.right(),
                b.bottom() - r.bottom(),
                r.y - b.y,
            ];
            let by = by.map(|by| by.min(most));
            beyond.iter_mut().zip(by).for_each(|(a, b)| *a = a.max(b));
        };
        for word in self.numbers.iter().chain(&self.name) {
            // The words of a line across the chart may go over its edge, and it does not become small for them.
            let most = if self.inside {
                0.5 * word.line.high()
            } else {
                f64::INFINITY
            };
            add(word.bounds(), most);
        }
        let ends = self.marks.iter().flatten().flat_map(|m| [m.0, m.1]);
        ends.chain(self.runs.iter().flatten().copied())
            .for_each(|p| add(Rect::new(p.x, p.y, 0.0, 0.0), f64::INFINITY));
        if let Some((_, end)) = self.end() {
            add(Rect::new(end.x, end.y, 0.0, 0.0), f64::INFINITY);
        }
        beyond
    }

    /// Where its tip begins and ends.
    fn end(&self) -> Option<(Point, Point)> {
        let run = self.runs.last()?;
        let [.., a, b] = run.as_slice() else {
            return None;
        };
        let to = way(angle(*a, *b));
        (self.tip > 0.0).then(|| (*b, b.moved(to.x * self.tip, to.y * self.tip)))
    }
}

/// A line through points.
pub(super) fn through<'a>(lines: impl IntoIterator<Item = &'a Vec<Point>>) -> Path {
    let mut path = Path::new();
    for line in lines {
        for run in line.split(|p| !(p.x.is_finite() && p.y.is_finite())) {
            path.line_through(run);
        }
    }
    path
}

impl Chart<'_> {
    /// The rails, each with the key that it is drawn by.
    pub(super) fn rails(&self, covered: bool) -> Vec<(f64, Shape)> {
        let (style, border) = (self.style, &self.style.frame);
        let mut out = Vec::new();
        for track in self.plot().rails(self.rect) {
            let rail = track.rail;
            let key = rail.zorder;
            let muted = self.axis_color(rail.axis);
            let usual = match rail.course {
                Course::Side { side, .. } => {
                    let [left, right, above, below] = border.sides;
                    let side_of_style = border.width > 0.0 && [left, right, below, above][side];
                    let moved = rail.offset != (0.0, 0.0) || self.ax.over.is_some();
                    let floor = style.axis_line && side == 2 && !covered;
                    side_of_style || floor || moved || self.ax.curves.is_some()
                }
                _ => true,
            };
            let edge = self.ax.frame[match rail.course {
                Course::Side { side, .. } => side,
                _ => 2 * (1 - rail.axis),
            }];
            let color = rail
                .line
                .color
                .or(edge.color)
                .map(|c| style.color(c))
                .or(border.color)
                .unwrap_or(muted);
            let wide = if border.width > 0.0 {
                border.width
            } else {
                1.0
            };
            let wide = rail.line.width.or(edge.width).unwrap_or(wide);
            if rail.line.shown.unwrap_or(usual) && wide > 0.0 {
                let mut path = through(&track.runs);
                let line = Stroke::solid(color, wide);
                if let Some((from, end)) = track.end() {
                    let to = way(angle(from, end));
                    let (long, half) = (0.55 * track.tip, 0.25 * track.tip);
                    let barb = |s: f64| {
                        end.moved(
                            -to.x * long - s * to.y * half,
                            -to.y * long + s * to.x * half,
                        )
                    };
                    match rail.line.tip {
                        Some(RailTip::Full(_, face)) => {
                            path.0
                                .push(Step::Line(end.moved(-to.x * long, -to.y * long)));
                            let head = Path::polygon(&[barb(1.0), end, barb(-1.0)]);
                            out.push((
                                key,
                                Shape::filled(head, face.map_or(color, |c| style.color(c))),
                            ));
                        }
                        _ => {
                            path.0.push(Step::Line(end));
                            path.line_through(&[barb(1.0), end, barb(-1.0)]);
                        }
                    }
                }
                out.push((key, Shape::stroked(path, line)));
            }
            for (marks, look, width) in [
                (&track.marks[0], &rail.marks, 1.0),
                (&track.marks[1], &rail.small_marks, 0.8),
            ] {
                let mut path = Path::new();
                marks
                    .iter()
                    .for_each(|(a, b)| path.extend(Path::segment(*a, *b)));
                let own = self.ax.axis(rail.axis).marks.color;
                let color = look.color.or(own).map_or(muted, |c| match c {
                    Paint::Fixed(color) => color,
                    Paint::Cycle(i) => style.look(i).color,
                });
                let width = look.width.unwrap_or(width);
                if !path.is_empty() && width > 0.0 {
                    out.push((key, Shape::stroked(path, Stroke::solid(color, width))));
                }
            }
            let of_axis = self.ax.axis(rail.axis);
            let numbers = rail.numbers.font.over(&of_axis.tick_font);
            let numbers = numbers.over(&style.fonts.ticks[rail.axis.min(1)]);
            let names = rail.name.font.over(&of_axis.label_font);
            let names = names.over(&style.fonts.label);
            let words = track.numbers.iter().map(|w| (w, &numbers));
            for (word, font) in words.chain(track.name.iter().map(|w| (w, &names))) {
                let (turn, down) = (word.turn, word.line.middle());
                let over = way(turn + 90.0);
                let at = word.middle.moved(-over.x * down, -over.y * down);
                let mut shapes = Vec::new();
                let color = font.paint(muted, style);
                write_turned(&mut shapes, &word.line, at, 0.5, color, turn);
                for shape in shapes {
                    if track.inside {
                        out.push((key, halo(&shape, style)));
                    }
                    out.push((key, shape));
                }
            }
        }
        out
    }

    /// The lines of a grid of curves.
    pub(super) fn curves(&self, curves: &Curves, out: &mut Vec<Shape>) {
        let ground = Ground::new(self.plot(), self.rect);
        let Some(plane) = &ground.plane else { return };
        let ends = ground.ends(curves, plane);
        for fixed in 0..2 {
            let axis = self.ax.axis(fixed);
            let forced = axis.grid == Some(true);
            let faint = forced.then(|| self.style.muted.fade(0.2));
            let Some(color) = self.style.grid.or(faint) else {
                continue;
            };
            if !axis.grid.unwrap_or(true) {
                continue;
            }
            let (a, b) = ends[fixed];
            let (lo, hi) = (a.min(b), a.max(b));
            let more = 1e-9 * (hi - lo);
            let levels = curves.steps[fixed].levels(lo, hi).into_iter();
            let levels = levels.filter(|l| (lo - more..=hi + more).contains(&l.value));
            let lines: Vec<Vec<Point>> = levels
                .flat_map(|l| ground.seen(&ground.curve(plane, fixed, l.value, ends[1 - fixed])))
                .collect();
            let path = through(&lines);
            if let (false, Some(line)) = (
                path.is_empty(),
                axis.grid_look[0].stroke(self.style, color, 1.0),
            ) {
                let clip = self.edge.clone().map(Clip::Path);
                out.push(Shape {
                    clip,
                    ..Shape::stroked(path, line)
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Figure, Style};

    #[test]
    fn a_line_is_cut_at_the_sides() {
        let r = Rect::new(0.0, 0.0, 10.0, 10.0);
        let p = Point::new;
        assert_eq!(
            cut(p(-5.0, 5.0), p(5.0, 5.0), r),
            Some((p(0.0, 5.0), p(5.0, 5.0)))
        );
        assert_eq!(cut(p(-5.0, 5.0), p(-1.0, 5.0), r), None);
        assert_eq!(cut(p(f64::NAN, 5.0), p(5.0, 5.0), r), None);
    }

    /// What a rail along this course says, and how far its words are from the middle of the chart.
    fn words(rail: Rail, curved: bool) -> Vec<(String, Point, f64)> {
        let mut f = Figure::subplots(1, 1);
        let ax = f.ax(0);
        ax.x.limits = (Some(0.0), Some(10.0));
        ax.y.limits = (Some(0.0), Some(10.0));
        if curved {
            let skew = crate::Affine([1.0, -1.0, 0.0, 1.0, 0.0, 0.0]);
            ax.set_curves(crate::Curves::new(skew.into()));
        }
        ax.rails = Some(vec![rail]);
        let style = Style::simple();
        let limits = f.limits(&style);
        let plot = Plot {
            ax: &f.axes[0],
            limits: &limits[0],
            style: &style,
        };
        let tracks = plot.rails(Rect::new(0.0, 0.0, 300.0, 300.0));
        let all = tracks.iter().flat_map(|t| t.numbers.iter().chain(&t.name));
        all.map(|w| (w.line.text.clone(), w.middle, w.turn))
            .collect()
    }

    #[test]
    fn numbers_stand_beside_their_line() {
        let side = |i: usize| words(Rail::sides()[i].clone(), false);
        assert!(side(2).iter().all(|w| w.1.y > 300.0 && w.2.abs() < 1e-9));
        assert!(side(0).iter().all(|w| w.1.x < 0.0 && w.2.abs() < 1e-9));
        assert!(side(1).is_empty(), "the right one has none by itself");
        // To the other side of it, and never upside down.
        let mut up = Rail::sides()[2].clone();
        up.numbers.at_left = true;
        assert!(
            words(up, false)
                .iter()
                .all(|w| w.1.y < 300.0 && w.2.abs() < 1e-9)
        );
        let mut middle = Rail::new(
            Course::Through {
                axis: 0,
                value: 5.0,
            },
            Lead::Below,
        );
        middle.label = Some("five".into());
        let all = words(middle.clone(), false);
        assert!(
            all.iter().all(|w| w.1.y > 150.0 && w.1.y < 190.0),
            "{all:?}"
        );
        assert_eq!(all.last().unwrap().0, "five");
        middle.course = Course::Through {
            axis: 0,
            value: 50.0,
        };
        assert!(words(middle, false).is_empty());
    }

    #[test]
    fn a_curve_has_its_own_numbers() {
        let curve = Rail::new(
            Course::Curve {
                fixed: 0,
                value: 3.0,
                ends: (f64::NEG_INFINITY, f64::INFINITY),
            },
            Lead::Below,
        );
        // There `y` of the chart is that of the grid less three.
        let all = words(curve, true);
        let four = all.iter().find(|w| w.0 == "4").unwrap();
        assert!(
            (four.1.y - 270.0).abs() < 1.0 && four.1.x > 90.0,
            "{four:?}"
        );
        assert!((four.2.abs() - 90.0).abs() < 1e-3);
        // And a side crosses the lines of both.
        let left = words(Rail::sides()[0].clone(), true);
        assert!(
            left.iter()
                .any(|w| w.0 == "4" && (w.1.y - 180.0).abs() < 8.0),
            "{left:?}"
        );
    }
}
