//! Arrows from one point of the page to another: how they bend, and what is at their ends.

use crate::artists::Region;
use crate::color::{Color, Paint};
use crate::effects::Effect;
use crate::error::{Error, Result};
use crate::geom::{Path, Point};
use crate::layout::Chart;
use crate::scene::{Shape, Stroke};
use crate::style::{Dash, Style};

/// The look and the way of an arrow.
#[derive(Clone, Debug, PartialEq)]
pub struct Arrow {
    pub body: Body,
    pub way: Way,
    /// Points that it ends before what it joins: at its start, and at what it points to.
    pub gaps: [f64; 2],
    /// More of it that is left out at both ends, as a part of its length.
    pub shrink: f64,
    pub color: Option<Paint>,
    /// What is inside of full heads, if that is not the colour of the line.
    pub fill: Option<Paint>,
    /// The line around one that is an area.
    pub edge: Option<Paint>,
    /// Of the line, in points.
    pub width: Option<f64>,
    pub dash: Dash,
    pub alpha: f64,
    /// What the lengths of the heads are parts of, in points; `None` is the size of the text.
    pub size: Option<f64>,
    /// What is drawn of it besides or in place of it.
    pub effects: Vec<Effect>,
    /// Where in the box of the words it starts from, in parts of it from the left lower corner. What is seen of it begins at the
    /// edge.
    pub start: [f64; 2],
    /// Areas that it does not go into: where it starts, in place of the box of the words, and where it ends.
    pub keeps_off: [Option<Region>; 2],
}

/// What an arrow is drawn as.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Body {
    /// A line with these at its start and its end.
    Line(Tip, Tip),
    Dart(Dart),
}

/// An arrow that is an area, in points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dart {
    /// How wide it is at its start, half way, and where its head begins.
    pub tail: [f64; 3],
    /// How wide the head is, and how long.
    pub head: [f64; 2],
    /// How deep its start is cut in, as a swallow's tail.
    pub notch: f64,
    /// How far the corners of the head lie back behind where it meets the shaft.
    pub barb: f64,
}

/// The end of a line. Lengths are parts of [`Arrow::size`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tip {
    None,
    /// Two strokes: how long the head is and half of its width.
    Open(f64, f64),
    /// A full triangle.
    Full(f64, f64),
    /// A line across: half of its width, and how far it is turned against the clock, in degrees.
    Bar(f64, f64),
    /// A bracket: half of its width, how far its ends go out along the line, and how far it is turned.
    Bracket(f64, f64, f64),
}

/// How an arrow gets from one point to another.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Way {
    #[default]
    Straight,
    /// A bow: how far its middle is pulled to the side, as a part of its length. What is over 0 bends to the right of whoever goes along
    /// it.
    Bow(f64),
    /// Two lines that leave the ends at these angles, in degrees, and a round corner of this radius between them.
    Corner { start: f64, end: f64, radius: f64 },
    /// A curve that leaves the ends at these angles.
    Bend { start: f64, end: f64 },
    /// A line that leaves the ends at these angles for so many points, if it has such an arm there, with round corners of this radius.
    Arms {
        start: Option<(f64, f64)>,
        end: Option<(f64, f64)>,
        radius: f64,
    },
    /// Out to the side, along, and back. It goes out by this part of its length, and by the longer one of two lengths in points. The
    /// way along is as the line between the ends, or at an angle.
    Bridge {
        part: f64,
        arms: [f64; 2],
        angle: Option<f64>,
    },
}

const OPEN: Tip = Tip::Open(0.42, 0.24);
const FULL: Tip = Tip::Full(0.5, 0.2);

impl Default for Arrow {
    fn default() -> Self {
        Self {
            body: Body::Line(Tip::None, OPEN),
            way: Way::Straight,
            gaps: [2.0, 4.0],
            shrink: 0.0,
            color: None,
            edge: None,
            width: None,
            dash: Dash::Solid,
            alpha: 1.0,
            size: None,
            effects: Vec::new(),
            fill: None,
            start: [0.5; 2],
            keeps_off: [None, None],
        }
    }
}

impl Arrow {
    /// One with matplotlib's names for its body and its way, such as `-|>` and `arc3,rad=0.2`.
    pub fn parse(body: &str, way: &str, size: f64) -> Result<Self> {
        Ok(Self {
            body: Body::parse(body, size)?,
            way: Way::parse(way)?,
            size: Some(size),
            ..Self::default()
        })
    }
}

/// The numbers after the name in `"name,key=number,key=number"`.
pub(crate) fn options<'a>(text: &'a str, known: &[&str]) -> Result<(&'a str, Vec<Option<f64>>)> {
    let mut parts = text.split(',').map(str::trim);
    let name = parts.next().unwrap_or_default();
    let mut found = vec![None; known.len()];
    for part in parts {
        let (key, value) = part.split_once('=').unwrap_or((part, ""));
        let i = known.iter().position(|k| *k == key.trim());
        let value = value.trim().parse::<f64>().ok().filter(|v| v.is_finite());
        match (i, value) {
            (Some(i), Some(value)) => found[i] = Some(value),
            _ => return Err(Error::value(format!("{part:?} has no meaning in {text:?}"))),
        }
    }
    Ok((name, found))
}

impl Body {
    /// One of matplotlib's styles of arrows, such as `->`, `-|>`, `<->`, `|-|`, `-[`, `simple` or `wedge`, with numbers after
    /// it if they are not the usual: `->,head_length=.6`. `size` is what those of an area are parts of.
    pub fn parse(text: &str, size: f64) -> Result<Self> {
        const KEYS: &[&str] = &[
            "head_length",
            "head_width",
            "tail_width",
            "widthA",
            "widthB",
            "lengthA",
            "lengthB",
            "shrink_factor",
            "angleA",
            "angleB",
        ];
        let (name, v) = options(text, KEYS)?;
        let [long, wide, tail, ..] = v[..] else {
            return Err(Error::value("an arrow style"));
        };
        let area = |tail: [f64; 3], head: [f64; 2], notch: f64, barb: f64| {
            Ok(Self::Dart(Dart {
                tail: tail.map(|t| t * size),
                head: head.map(|h| h * size),
                notch: notch * size,
                barb: barb * size,
            }))
        };
        match name {
            "simple" => {
                let head = [wide.unwrap_or(0.5), long.unwrap_or(0.5)];
                return area([tail.unwrap_or(0.2); 3], head, 0.0, 0.0);
            }
            "fancy" => {
                let (tail, long) = (tail.unwrap_or(0.4), long.unwrap_or(0.4));
                let head = [wide.unwrap_or(0.4), long];
                return area([tail, 0.6 * tail, 0.3 * tail], head, 0.3 * tail, 0.2 * long);
            }
            "wedge" => {
                let tail = tail.unwrap_or(0.3);
                let half = v[7].unwrap_or(0.5) * tail;
                return area([tail, half, 0.0], [0.0; 2], 0.0, 0.0);
            }
            _ => {}
        }
        let Some(dash) = name.find('-') else {
            return Err(unknown(name));
        };
        // `-|>` has its bar on the right of the line, and `|-|` has one on each side.
        let (left, right) = (&name[..dash], &name[dash + 1..]);
        let open = |tip: Tip| match tip {
            Tip::Open(l, w) => Tip::Open(long.unwrap_or(l), wide.unwrap_or(w)),
            Tip::Full(l, w) => Tip::Full(long.unwrap_or(l), wide.unwrap_or(w)),
            tip => tip,
        };
        let tip = |text: &str, half: Option<f64>, arm: Option<f64>, turn: Option<f64>| {
            let turn = turn.unwrap_or(0.0);
            Ok(match text {
                "" => Tip::None,
                "<" | ">" => open(OPEN),
                "<|" | "|>" => open(FULL),
                "|" => Tip::Bar(half.unwrap_or(0.5), turn),
                "[" | "]" => Tip::Bracket(half.unwrap_or(1.0), arm.unwrap_or(0.2), turn),
                _ => return Err(unknown(name)),
            })
        };
        // The bracket of `]-` opens away from the line, as that of `-[` does.
        Ok(Self::Line(
            tip(left, v[3], v[5], v[8])?,
            tip(right, v[4], v[6], v[9])?,
        ))
    }
}

fn unknown(name: &str) -> Error {
    Error::value(format!(
        "{name:?} is not an arrow of vizers: take one such as '->', '-|>', '<->', '-', '|-|', '-[', 'simple', 'fancy' or \
         'wedge'"
    ))
}

impl Way {
    /// One of matplotlib's styles of connections: `arc3,rad=0.2`, `angle,angleA=0,angleB=90,rad=5`, `angle3`, `arc,armA=20` or `bar`.
    pub fn parse(text: &str) -> Result<Self> {
        let (name, v) = options(
            text,
            &[
                "rad", "angleA", "angleB", "fraction", "armA", "armB", "angle",
            ],
        )?;
        let angles = (v[1].unwrap_or(90.0), v[2].unwrap_or(0.0));
        Ok(match name {
            "arc3" => match v[0].unwrap_or(0.0) {
                0.0 => Self::Straight,
                bow => Self::Bow(bow),
            },
            "angle3" => Self::Bend {
                start: angles.0,
                end: angles.1,
            },
            "angle" => Self::Corner {
                start: angles.0,
                end: angles.1,
                radius: v[0].unwrap_or(0.0),
            },
            "arc" => {
                let arm = |angle: Option<f64>, long: Option<f64>| {
                    long.filter(|l| *l != 0.0)
                        .map(|l| (angle.unwrap_or(0.0), l))
                };
                Self::Arms {
                    start: arm(v[1], v[4]),
                    end: arm(v[2], v[5]),
                    radius: v[0].unwrap_or(0.0),
                }
            }
            "bar" => Self::Bridge {
                part: v[3].unwrap_or(0.3),
                arms: [v[4].unwrap_or(0.0), v[5].unwrap_or(0.0)],
                angle: v[6],
            },
            _ => {
                return Err(Error::value(format!(
                    "{name:?} is not a connection of vizers: take 'arc3', 'angle', 'angle3', 'arc' or 'bar'"
                )));
            }
        })
    }

    /// The way as points that are near each other.
    fn points(self, a: Point, b: Point) -> Vec<Point> {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let middle = Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        match self {
            Self::Straight => vec![a, b],
            Self::Bow(bow) => curve(a, Point::new(middle.x - bow * dy, middle.y + bow * dx), b),
            Self::Bend { start, end } => match crossing(a, start, b, end) {
                Some(corner) => curve(a, corner, b),
                None => vec![a, b],
            },
            Self::Corner { start, end, radius } => match crossing(a, start, b, end) {
                Some(corner) => round(&[a, corner, b], radius),
                None => vec![a, b],
            },
            Self::Arms { start, end, radius } => {
                let out = |p: Point, arm: Option<(f64, f64)>| {
                    arm.map(|(angle, long)| {
                        let (sin, cos) = angle.to_radians().sin_cos();
                        Point::new(p.x + long * cos, p.y - long * sin)
                    })
                };
                let line: Vec<Point> = [Some(a), out(a, start), out(b, end), Some(b)]
                    .into_iter()
                    .flatten()
                    .collect();
                round(&line, radius)
            }
            Self::Bridge { part, arms, angle } => {
                let long = dx.hypot(dy);
                if long == 0.0 {
                    return vec![a, b];
                }
                // Along the way, and how far the other end lies beside it.
                let (mut way, mut along, mut beside) = ((dx / long, dy / long), long, 0.0);
                if let Some(angle) = angle {
                    let (sin, cos) = angle.to_radians().sin_cos();
                    way = (cos, -sin);
                    along = dx * way.0 + dy * way.1;
                    beside = dx * way.1 - dy * way.0;
                }
                let end = Point::new(a.x + along * way.0, a.y + along * way.1);
                let out = part * long + arms[0].max(arms[1] - beside);
                let out = if along < 0.0 { -out } else { out };
                let side = |p: Point| Point::new(p.x - out * way.1, p.y + out * way.0);
                vec![a, side(a), side(end), b]
            }
        }
    }
}

/// A line with its corners made round.
fn round(line: &[Point], radius: f64) -> Vec<Point> {
    let mut points = vec![line[0]];
    for corner in line.windows(3) {
        let [before, corner, after] = [corner[0], corner[1], corner[2]];
        let toward = |p: Point| {
            let long = far(p, corner);
            let part = if long > 0.0 {
                (radius / long).min(1.0)
            } else {
                0.0
            };
            Point::new(
                corner.x + (p.x - corner.x) * part,
                corner.y + (p.y - corner.y) * part,
            )
        };
        if radius > 0.0 {
            points.extend(curve(toward(before), corner, toward(after)));
        } else {
            points.push(corner);
        }
    }
    points.extend(line.last());
    points
}

fn curve(a: Point, c: Point, b: Point) -> Vec<Point> {
    const STEPS: u32 = 48;
    let at = |i: u32| {
        let t = f64::from(i) / f64::from(STEPS);
        let (u, v, w) = ((1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t), t * t);
        Point::new(u * a.x + v * c.x + w * b.x, u * a.y + v * c.y + w * b.y)
    };
    (0..=STEPS).map(at).collect()
}

/// Where a line from `a` at one angle meets one from `b` at another. The angles go against the clock.
fn crossing(a: Point, at_a: f64, b: Point, at_b: f64) -> Option<Point> {
    let way = |degrees: f64| {
        let (sin, cos) = degrees.to_radians().sin_cos();
        (cos, -sin)
    };
    let ((ux, uy), (vx, vy)) = (way(at_a), way(at_b));
    let cross = ux * vy - uy * vx;
    if cross.abs() < 1e-9 {
        return None;
    }
    let t = ((b.x - a.x) * vy - (b.y - a.y) * vx) / cross;
    Some(Point::new(a.x + t * ux, a.y + t * uy))
}

fn length(points: &[Point]) -> f64 {
    points.windows(2).map(|p| far(p[0], p[1])).sum()
}

fn far(a: Point, b: Point) -> f64 {
    (b.x - a.x).hypot(b.y - a.y)
}

/// What is left of a line without so much of its start.
fn without_start(points: &[Point], mut by: f64) -> Vec<Point> {
    for (i, pair) in points.windows(2).enumerate() {
        let long = far(pair[0], pair[1]);
        if by < long {
            let t = by / long;
            let (a, b) = (pair[0], pair[1]);
            let mut left = vec![Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)];
            left.extend(&points[i + 1..]);
            return left;
        }
        by -= long;
    }
    Vec::new()
}

fn without_end(points: &[Point], by: f64) -> Vec<Point> {
    let mut back: Vec<Point> = points.iter().rev().copied().collect();
    back = without_start(&back, by);
    back.reverse();
    back
}

/// What is left of a line that starts inside an area, from where it last leaves it.
fn outside(points: &[Point], area: &Path) -> Vec<Point> {
    let inside = area.holds_all(points, 0.0);
    let Some(last) = inside.iter().rposition(|held| *held) else {
        return points.to_vec();
    };
    if last + 1 == points.len() {
        return Vec::new();
    }
    // The edge is between two points: it is found by halving.
    let (mut inside, mut out) = (points[last], points[last + 1]);
    for _ in 0..24 {
        let middle = Point::new((inside.x + out.x) / 2.0, (inside.y + out.y) / 2.0);
        if area.holds(middle) {
            inside = middle;
        } else {
            out = middle;
        }
    }
    let mut left = vec![out];
    left.extend(&points[last + 1..]);
    left
}

impl Arrow {
    /// The shapes of an arrow from `a` to `b`. It starts outside of the area `from`, if there is one and it has no other. `usual` is
    /// its colour unless it was asked for.
    pub(crate) fn shapes(
        &self,
        a: Point,
        b: Point,
        from: Option<&Path>,
        usual: Color,
        chart: &Chart,
    ) -> Vec<Shape> {
        let mut points = self.way.points(a, b);
        let [first, last] = &self.keeps_off;
        let first = first.as_ref().map(|region| chart.outline_of(region));
        if let Some(area) = first.as_ref().or(from) {
            points = outside(&points, area);
        }
        if let Some(region) = last {
            points.reverse();
            points = outside(&points, &chart.outline_of(region));
            points.reverse();
        }
        self.along(points, usual, chart.style)
    }

    /// The same along a line that is there already.
    pub(crate) fn along(&self, points: Vec<Point>, usual: Color, style: &Style) -> Vec<Shape> {
        let cut = self.shrink * length(&points);
        let points = without_end(&points, self.gaps[1].max(0.0) + cut);
        let points = without_start(&points, self.gaps[0].max(0.0) + cut);
        if length(&points) < 0.5 {
            return Vec::new();
        }
        let color = paint(self.color, usual, style).fade(self.alpha);
        let width = self.width.unwrap_or(0.55 * style.line_width);
        let size = self.size.unwrap_or(style.text_size);
        match self.body {
            Body::Dart(body) => {
                let edge = self.edge.map(|e| Stroke {
                    round: true,
                    ..Stroke::solid(
                        paint(Some(e), usual, style).fade(self.alpha),
                        self.width.unwrap_or(1.0),
                    )
                });
                vec![Shape {
                    stroke: edge,
                    ..Shape::filled(area(&points, body), color)
                }]
            }
            Body::Line(start, end) => {
                // Heads grow with lines that are thicker than they are large.
                let size = size.max(3.0 * width);
                let (mut strokes, mut full) = (Path::new(), Path::new());
                let mut line = points.clone();
                for (tip, at_end) in [(start, false), (end, true)] {
                    let back = |by: f64| {
                        // The way at the end is that of the last part that is as long as the head.
                        let rest = if at_end {
                            without_end(&points, by).last().copied()
                        } else {
                            without_start(&points, by).first().copied()
                        };
                        rest.unwrap_or(points[if at_end { 0 } else { points.len() - 1 }])
                    };
                    let p = points[if at_end { points.len() - 1 } else { 0 }];
                    let unit = |q: Point| {
                        let long = far(q, p).max(1e-9);
                        Point::new((p.x - q.x) / long, (p.y - q.y) / long)
                    };
                    // `along` is back from the tip, and `across` to its side.
                    let about = |u: Point, along: f64, across: f64| {
                        Point::new(
                            p.x - along * u.x - across * u.y,
                            p.y - along * u.y + across * u.x,
                        )
                    };
                    match tip {
                        Tip::None => {}
                        Tip::Open(long, half) => {
                            let (long, half) = (long * size, half * size);
                            let u = unit(back(long));
                            strokes.line_through(&[about(u, long, half), p, about(u, long, -half)]);
                        }
                        Tip::Full(long, half) => {
                            let (long, half) = (long * size, half * size);
                            let u = unit(back(long));
                            full.extend(Path::polygon(&[
                                about(u, long, half),
                                p,
                                about(u, long, -half),
                            ]));
                            // The line ends inside of the head, which would not be sharp otherwise.
                            line = if at_end {
                                without_end(&line, 0.8 * long)
                            } else {
                                without_start(&line, 0.8 * long)
                            };
                        }
                        Tip::Bar(half, turn) => {
                            let u = unit(back(1.0));
                            let half = half * size;
                            let line = [about(u, 0.0, half), about(u, 0.0, -half)];
                            strokes.line_through(&line.map(|q| turned(q, p, turn)));
                        }
                        Tip::Bracket(half, arm, turn) => {
                            let u = unit(back(1.0));
                            let (half, arm) = (half * size, arm * size);
                            let line = [
                                about(u, -arm, half),
                                about(u, 0.0, half),
                                about(u, 0.0, -half),
                                about(u, -arm, -half),
                            ];
                            strokes.line_through(&line.map(|q| turned(q, p, turn)));
                        }
                    }
                }
                let solid = self.dash == Dash::Solid;
                let stroke = Stroke {
                    round: true,
                    ..Stroke::solid(color, width)
                };
                let mut path = Path::new();
                path.line_through(&line);
                let mut out = Vec::new();
                if solid && color.a < 255 {
                    // One shape, so that nothing is darker where the head meets the line.
                    strokes.extend(path);
                    path = std::mem::take(&mut strokes);
                }
                if self.dash != Dash::None && line.len() > 1 {
                    out.push(Shape::stroked(
                        path,
                        Stroke {
                            dash: self.dash.lengths(width),
                            round: solid,
                            ..stroke.clone()
                        },
                    ));
                }
                if !strokes.is_empty() {
                    out.push(Shape::stroked(strokes, stroke.clone()));
                }
                if !full.is_empty() {
                    out.push(match self.fill {
                        Some(fill) => Shape {
                            stroke: Some(Stroke {
                                round: true,
                                ..Stroke::solid(color, width)
                            }),
                            ..Shape::filled(full, paint(Some(fill), usual, style).fade(self.alpha))
                        },
                        None => Shape::filled(full, color),
                    });
                }
                out
            }
        }
    }
}

/// A point turned about another one, in degrees against the clock.
fn turned(p: Point, about: Point, degrees: f64) -> Point {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (x, y) = (p.x - about.x, p.y - about.y);
    Point::new(about.x + x * cos + y * sin, about.y - x * sin + y * cos)
}

fn paint(paint: Option<Paint>, usual: Color, style: &Style) -> Color {
    match paint {
        Some(Paint::Fixed(color)) => color,
        Some(Paint::Cycle(i)) => style.look(i).color,
        None => usual,
    }
}

/// The outline of an arrow along a line.
fn area(points: &[Point], body: Dart) -> Path {
    let ([first, middle, last], [head_width, head_long]) = (body.tail, body.head);
    // A straight line bends where its width does.
    let many: Vec<Point>;
    let points = if (first + last - 2.0 * middle).abs() > 1e-9 && points.len() < 16 {
        let parts = |p: &[Point]| {
            let (a, b) = (p[0], p[1]);
            (0..16).map(move |i| {
                let t = f64::from(i) / 16.0;
                Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
            })
        };
        many = (points.windows(2).flat_map(parts))
            .chain(points.last().copied())
            .collect();
        &many
    } else {
        points
    };
    let whole = length(points);
    // One that is too short for its head is small as a whole.
    let scale = if head_long > 0.0 {
        (whole / (1.25 * head_long)).min(1.0)
    } else {
        1.0
    };
    let (head_long, head_width) = (head_long * scale, head_width * scale);
    let shaft = if head_long > 0.0 {
        without_end(points, (head_long - body.barb * scale).max(0.0))
    } else {
        points.to_vec()
    };
    let (mut left, mut right) = (Vec::new(), Vec::new());
    let n = shaft.len();
    let (mut along, long) = (0.0, length(&shaft).max(1e-9));
    let normal = |a: Point, b: Point| {
        let d = far(a, b).max(1e-9);
        Point::new(-(b.y - a.y) / d, (b.x - a.x) / d)
    };
    for i in 0..n {
        if i > 0 {
            along += far(shaft[i - 1], shaft[i]);
        }
        let side = normal(shaft[i.saturating_sub(1)], shaft[(i + 1).min(n - 1)]);
        // Through all three widths.
        let t = along / long;
        let wide = first * (1.0 - t) * (1.0 - 2.0 * t)
            + middle * 4.0 * t * (1.0 - t)
            + last * t * (2.0 * t - 1.0);
        let half = 0.5 * scale * wide;
        let p = shaft[i];
        left.push(Point::new(p.x + half * side.x, p.y + half * side.y));
        right.push(Point::new(p.x - half * side.x, p.y - half * side.y));
    }
    let neck = without_end(points, head_long).last().copied();
    if let (Some(neck), Some(&tip), true) = (neck, points.last(), head_long > 0.0) {
        let last = normal(neck, tip);
        let half = head_width / 2.0;
        left.push(Point::new(neck.x + half * last.x, neck.y + half * last.y));
        right.push(Point::new(neck.x - half * last.x, neck.y - half * last.y));
        left.push(tip);
    }
    right.reverse();
    left.extend(right);
    if body.notch > 0.0 {
        left.extend(without_start(points, body.notch * scale).first());
    }
    Path::polygon(&left)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Rect;

    const A: Point = Point::new(0.0, 0.0);
    const B: Point = Point::new(100.0, 0.0);

    fn shapes(arrow: &Arrow) -> Vec<Shape> {
        arrow.along(arrow.way.points(A, B), Color::hex(0), &Style::simple())
    }

    #[test]
    fn matplotlibs_names_are_read() {
        let body = |t: &str| Body::parse(t, 10.0);
        assert_eq!(body("->").unwrap(), Body::Line(Tip::None, OPEN));
        assert_eq!(body("<|-|>").unwrap(), Body::Line(FULL, FULL));
        assert_eq!(body("-").unwrap(), Body::Line(Tip::None, Tip::None));
        assert!(
            matches!(body("-[, widthB=2").unwrap(), Body::Line(_, Tip::Bracket(w, _, _)) if w == 2.0)
        );
        assert!(matches!(
            body("|-|").unwrap(),
            Body::Line(Tip::Bar(..), Tip::Bar(..))
        ));
        assert!(
            matches!(body("-|>,head_length=1").unwrap(), Body::Line(_, Tip::Full(l, _)) if l == 1.0)
        );
        assert!(matches!(body("simple").unwrap(), Body::Dart(_)));
        for wrong in ["", "=>", "->,size=3", "->,head_length=x", "~-"] {
            assert!(body(wrong).is_err(), "{wrong}");
        }
        assert_eq!(Way::parse("arc3").unwrap(), Way::Straight);
        assert_eq!(Way::parse("arc3,rad=-.2").unwrap(), Way::Bow(-0.2));
        assert!(Way::parse("arc,arm=3").is_err());
    }

    #[test]
    fn an_arrow_keeps_its_gaps() {
        let arrow = Arrow {
            gaps: [10.0, 5.0],
            ..Arrow::default()
        };
        let all = shapes(&arrow);
        let b = all[0].path.bounds().unwrap();
        assert!(
            (b.x - 10.0).abs() < 1e-6 && (b.right() - 95.0).abs() < 1e-6,
            "{b:?}"
        );
        // One that is too short for them is not there.
        let short = vec![A, Point::new(12.0, 0.0)];
        let none = arrow.along(short, Color::hex(0), &Style::simple());
        assert!(none.is_empty());
    }

    #[test]
    fn it_starts_where_it_leaves_the_box() {
        let hull = Path::rect(Rect::new(-20.0, -5.0, 40.0, 10.0));
        let start = outside(&Way::Bow(0.3).points(A, B), &hull)[0];
        // At the edge, not in it and not far from it.
        assert!(
            (start.y - 5.0).abs() < 1e-3 || (start.x - 20.0).abs() < 1e-3,
            "{start:?}"
        );
    }

    #[test]
    fn ways_bend_as_in_matplotlib() {
        // With `y` up a positive `rad` bends to the right of the way, which is down here.
        let low = Way::Bow(0.5).points(A, B);
        assert!(low[24].y > 20.0);
        let corner = Way::parse("angle,angleA=0,angleB=90,rad=5").unwrap();
        let points = corner.points(A, Point::new(50.0, 50.0));
        assert!(
            points
                .iter()
                .all(|p| p.y.abs() < 5.1 || (p.x - 50.0).abs() < 5.1)
        );
        let bar = Way::parse("bar,fraction=0.2").unwrap();
        assert_eq!(bar.points(A, B)[1], Point::new(0.0, 20.0));
        // At an angle one of its arms is longer.
        let bar = Way::parse("bar,fraction=0,armA=10,angle=0").unwrap();
        let points = bar.points(A, Point::new(50.0, 30.0));
        assert!((points[2].x - 50.0).abs() < 1e-9 && (points[1].y - points[2].y).abs() < 1e-9);
        let arms = Way::parse("arc,angleA=90,armA=20").unwrap();
        assert!((arms.points(A, B)[1].y + 20.0).abs() < 1e-9);
    }

    #[test]
    fn areas_have_a_head() {
        let arrow = Arrow {
            body: Body::parse("simple", 20.0).unwrap(),
            gaps: [0.0; 2],
            ..Arrow::default()
        };
        let b = shapes(&arrow)[0].path.bounds().unwrap();
        assert!(
            (b.h - 10.0).abs() < 1e-6 && (b.w - 100.0).abs() < 1e-6,
            "{b:?}"
        );
    }
}
