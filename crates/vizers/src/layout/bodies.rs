//! What is drawn in space: faces, lines and markers, cut at the limits, lit, and put in an order in which each can be painted
//! over the last.

use std::collections::HashMap;

use super::draw::{Chart, MarkerLook, Marks};
use crate::color::Color;
use crate::geom::{Path, Point};
use crate::order::{Item, P3, Shape as Body, order_with};
use crate::scene::{Shape, Stroke};
use crate::space::View;

/// Painted around faces in their own colour, in points: without it the page shines through between neighbours.
const SEAM: f64 = 0.5;

/// Everything in space that waits for its order.
#[derive(Debug, Default)]
pub(super) struct Bodies {
    items: Vec<Item>,
    /// By the keys of the items: the look, and for faces the whole outline.
    looks: Vec<Shape>,
    /// The line around faces that have one, and where it goes. It is not in the look, since a part of a face has it only on
    /// its outer sides.
    edges: HashMap<usize, (Stroke, Vec<Point>)>,
    /// How many items each look was given to.
    parts: Vec<usize>,
    group: u32,
}

impl Bodies {
    fn look(&mut self, shape: Shape) -> usize {
        self.looks.push(shape);
        self.parts.push(0);
        self.looks.len() - 1
    }

    fn item(&mut self, body: Body, key: usize) {
        self.parts[key] += 1;
        self.items.push(Item::new(body, key, self.group));
    }

    /// What follows is drawn over what came before where neither is in front.
    pub(super) fn next_layer(&mut self) {
        self.group += 1;
    }

    /// A mark of an artist that knows only flat charts, as deep as its key says.
    pub(super) fn flat(&mut self, key: f64, shape: Shape) {
        let bounds = match &shape.picture {
            Some(picture) => picture.area,
            None => shape.path.bounds().unwrap_or_default(),
        };
        let at = shape.at.first().copied().unwrap_or_default();
        let middle = P3::new(
            at.x + bounds.x + bounds.w / 2.0,
            at.y + bounds.y + bounds.h / 2.0,
            key,
        );
        let look = self.look(shape);
        self.item(Body::Dot(middle, bounds.w.hypot(bounds.h) / 2.0), look);
    }

    /// All of it as shapes, from the farthest to the nearest.
    pub(super) fn into_shapes(self, out: &mut Vec<Shape>) {
        // What is seen through shows where its parts meet, unless they are drawn as one.
        let whole = (self.looks.iter().zip(&self.parts).enumerate())
            .filter(|(_, (look, n))| **n > 2 && look.fill.is_some_and(|f| f.a < 255))
            .map(|(key, _)| key);
        let whole: Vec<usize> = whole.collect();
        let ordered = order_with(self.items, &whole);
        // Parts too small to be seen are not there any more, and of some there are pieces.
        let mut parts = vec![Some(0); self.looks.len()];
        for item in &ordered {
            let n = &mut parts[item.key];
            *n = n.filter(|_| !item.cut).map(|n| n + 1);
        }
        let mut i = 0;
        while let Some(item) = ordered.get(i) {
            let look = &self.looks[item.key];
            let mut next = i + 1;
            match &item.shape {
                Body::Dot(..) => out.push(look.clone()),
                Body::Face(_) => {
                    // The two halves of a face that came through whole and together are one again.
                    let whole = ordered[i..].iter().take_while(|p| p.key == item.key);
                    let whole = whole.count();
                    let edge = self.edges.get(&item.key);
                    if Some(whole) == parts[item.key] && !look.path.is_empty() {
                        next = i + whole;
                        out.push(Shape {
                            stroke: edge.map(|e| e.0.clone()).or(look.stroke.clone()),
                            ..look.clone()
                        });
                    } else if let Body::Face(corners) = &item.shape {
                        let corners: Vec<Point> = corners.iter().map(on_page).collect();
                        out.push(Shape {
                            path: Path::polygon(&corners),
                            ..look.clone()
                        });
                        if let Some((stroke, outline)) = edge {
                            let mut path = Path::new();
                            for (a, b) in sides(&corners) {
                                if sides(outline).any(|o| on_side(a, o) && on_side(b, o)) {
                                    path.extend(Path::segment(a, b));
                                }
                            }
                            if !path.is_empty() {
                                out.push(Shape::stroked(path, stroke.clone()));
                            }
                        }
                    }
                }
                Body::Line(ends, _) => {
                    // Pieces that go on from each other are one line, with one cap at each end.
                    let mut points = vec![on_page(&ends[0]), on_page(&ends[1])];
                    while let Some(Item {
                        shape: Body::Line([a, b], _),
                        key,
                        ..
                    }) = ordered.get(next)
                        && *key == item.key
                        && near(on_page(a), points[points.len() - 1])
                    {
                        points.push(on_page(b));
                        next += 1;
                    }
                    let mut path = Path::new();
                    path.line_through(&points);
                    out.push(Shape {
                        path,
                        ..look.clone()
                    });
                }
            }
            i = next;
        }
    }
}

fn on_page(p: &P3) -> Point {
    Point::new(p.x, p.y)
}

fn sides(corners: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    (0..corners.len()).map(|i| (corners[i], corners[(i + 1) % corners.len()]))
}

/// Whether a point is on the line between two others, to less than can be seen.
fn on_side(p: Point, (a, b): (Point, Point)) -> bool {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let long = dx.hypot(dy);
    if long < 1e-9 {
        return near(p, a);
    }
    let along = ((p.x - a.x) * dx + (p.y - a.y) * dy) / long;
    let off = ((p.x - a.x) * dy - (p.y - a.y) * dx) / long;
    off.abs() < 1e-3 && (-1e-3..=long + 1e-3).contains(&along)
}

fn near(a: Point, b: Point) -> bool {
    (a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6
}

/// A point of the box, from 0 to 1 along each axis.
type Unit = [f64; 3];

const ROOM: f64 = 1e-9;

fn inside(p: Unit) -> bool {
    p.iter().all(|u| (-ROOM..=1.0 + ROOM).contains(u))
}

fn mix(a: Unit, b: Unit, t: f64) -> Unit {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

/// Cuts a flat polygon at the six sides of the box.
fn cut_face(mut corners: Vec<Unit>) -> Vec<Unit> {
    for axis in 0..3 {
        for side in [
            |u: f64| u + ROOM,       // above 0
            |u: f64| 1.0 + ROOM - u, // below 1
        ] {
            let mut kept = Vec::with_capacity(corners.len() + 1);
            for (i, &b) in corners.iter().enumerate() {
                let a = corners[(i + corners.len() - 1) % corners.len()];
                let (da, db) = (side(a[axis]), side(b[axis]));
                if (da < 0.0) != (db < 0.0) {
                    kept.push(mix(a, b, da / (da - db)));
                }
                if db >= 0.0 {
                    kept.push(b);
                }
            }
            corners = kept;
        }
    }
    corners
}

/// The part of a segment inside the box.
fn cut_line(a: Unit, b: Unit) -> Option<[Unit; 2]> {
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for axis in 0..3 {
        for (da, db) in [
            (a[axis] + ROOM, b[axis] + ROOM),
            (1.0 + ROOM - a[axis], 1.0 + ROOM - b[axis]),
        ] {
            if da < 0.0 && db < 0.0 {
                return None;
            }
            if da < 0.0 {
                t0 = t0.max(da / (da - db));
            } else if db < 0.0 {
                t1 = t1.min(da / (da - db));
            }
        }
    }
    (t0 < t1).then(|| [mix(a, b, t0), mix(a, b, t1)])
}

/// The look of a face.
#[derive(Clone, Debug)]
pub struct FaceLook {
    pub fill: Color,
    /// A line around it.
    pub edge: Option<Stroke>,
    pub light: Light,
}

/// Where the light on faces comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Light {
    /// There is none, and colours are as they were given.
    Off,
    /// From above and over the left shoulder of whoever looks, so that a chart that turns is lit from the same side all the
    /// way.
    #[default]
    Viewer,
    /// From one side of the data: degrees around the `z` axis and above the floor, as those of a camera.
    From { azimuth: f64, elevation: f64 },
}

impl From<bool> for Light {
    fn from(on: bool) -> Self {
        if on { Self::Viewer } else { Self::Off }
    }
}

/// Twice the area of a polygon, in the direction that it faces.
fn facing(corners: &[Unit]) -> Unit {
    let mut sum = [0.0; 3];
    for (i, a) in corners.iter().enumerate() {
        let b = corners[(i + 1) % corners.len()];
        for (k, sum) in sum.iter_mut().enumerate() {
            let (p, q) = ((k + 1) % 3, (k + 2) % 3);
            *sum += (a[p] - b[p]) * (a[q] + b[q]);
        }
    }
    sum
}

/// Triangles that make up a polygon, by the numbers of its corners. One that bends inwards is cut ear by ear.
fn triangles(corners: &[Unit]) -> Vec<[usize; 3]> {
    let n = corners.len();
    let fan = || (1..n - 1).map(|i| [0, i, i + 1]).collect();
    // A face with four corners need not be flat, and then it has no inwards.
    if n < 4 {
        return fan();
    }
    let normal = facing(corners);
    let axis = (0..3)
        .max_by(|&a, &b| normal[a].abs().total_cmp(&normal[b].abs()))
        .unwrap_or(2);
    let turned = normal[axis].signum();
    let flat = |i: usize| [corners[i][(axis + 1) % 3], corners[i][(axis + 2) % 3]];
    let turn = |a: usize, b: usize, c: usize| {
        let (a, b, c) = (flat(a), flat(b), flat(c));
        turned * ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]))
    };
    let room = 1e-12 * normal[axis].abs();
    if (0..n).all(|i| turn(i, (i + 1) % n, (i + 2) % n) >= -room) {
        return fan();
    }
    let (mut left, mut out): (Vec<usize>, _) = ((0..n).collect(), Vec::new());
    while left.len() > 3 {
        let m = left.len();
        let ear = (0..m).find(|&i| {
            let (a, b, c) = (left[(i + m - 1) % m], left[i], left[(i + 1) % m]);
            turn(a, b, c) > room
                && left.iter().filter(|p| ![a, b, c].contains(p)).all(|&p| {
                    turn(a, b, p) < -room || turn(b, c, p) < -room || turn(c, a, p) < -room
                })
        });
        // Without an ear it crosses itself or has corners on one line, which have no area.
        let i = ear.unwrap_or_else(|| {
            (0..m)
                .min_by(|&i, &k| {
                    let size =
                        |i: usize| turn(left[(i + m - 1) % m], left[i], left[(i + 1) % m]).abs();
                    size(i).total_cmp(&size(k))
                })
                .unwrap_or(0)
        });
        let corner = [left[(i + m - 1) % m], left[i], left[(i + 1) % m]];
        if turn(corner[0], corner[1], corner[2]).abs() > room {
            out.push(corner);
        }
        left.remove(i);
    }
    out.push([left[0], left[1], left[2]]);
    out
}

impl Chart<'_> {
    /// Where a point of the data is in the box of the chart, from 0 to 1 along each axis. `None` for what is not finite.
    pub fn unit(&self, v: [f64; 3]) -> Option<[f64; 3]> {
        let unit = [0, 1, 2].map(|i| self.limits.unit(i, v[i]));
        unit.iter().all(|u| u.is_finite()).then_some(unit)
    }

    /// Whether a point is inside the limits: all three in space, `x` and `y` in a flat chart.
    pub fn holds(&self, v: [f64; 3]) -> bool {
        if self.is_moved() || self.space.is_flat() {
            return v.iter().all(|v| !v.is_nan()) && self.shown(v[0], v[1]);
        }
        let axes = if self.space.is_flat() { 2 } else { 3 };
        (0..axes).all(|i| self.limits.holds(i, v[i]))
    }

    fn eye(&self, unit: Unit) -> P3 {
        let placed = self.space.place(unit);
        P3::new(placed.point.x, placed.point.y, -placed.depth)
    }

    /// How much light falls on a face through these points, from 0 to 1. `side` is 1 if they go against the clock as they are
    /// seen, -1 if with it, and 0 if that can't be said.
    fn light(&self, corners: &[Unit], side: f64, from: Light) -> f64 {
        let View::Orbit(camera) = self.space.view else {
            return 1.0;
        };
        let lamp = match from {
            Light::Off => return 1.0,
            Light::Viewer => (camera.azimuth - 40.0, 55.0),
            Light::From { azimuth, elevation } => (azimuth, elevation),
        };
        let dot = |a: Unit, b: Unit| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let sized = corners
            .iter()
            .map(|p| [0, 1, 2].map(|i| p[i] * camera.sides[i]));
        let normal = facing(&sized.collect::<Vec<_>>());
        let long = dot(normal, normal).sqrt();
        if long == 0.0 {
            return 1.0;
        }
        let toward = |azimuth: f64, elevation: f64| {
            let ((sa, ca), (se, ce)) = (
                azimuth.to_radians().sin_cos(),
                elevation.to_radians().sin_cos(),
            );
            [ce * ca, ce * sa, se]
        };
        // The side that is seen is the one that is lit.
        0.5 + 0.5 * side * dot(normal, toward(lamp.0, lamp.1)) / long
    }
}

/// A colour with this much light on it. Dark colours have no room for a shadow, so there it is the light that shows.
fn lit(c: Color, light: f64) -> Color {
    let bright = (0.3 * f64::from(c.r) + 0.59 * f64::from(c.g) + 0.11 * f64::from(c.b)) / 255.0;
    let room = (bright / 0.35).min(1.0);
    let shadow = 1.0 - 0.45 * room * (1.0 - light);
    let shine = 0.45 * (1.0 - room) * light;
    let part = |v: u8| {
        let v = f64::from(v) * shadow;
        (v + (255.0 - v) * shine).round() as u8
    };
    Color {
        r: part(c.r),
        g: part(c.g),
        b: part(c.b),
        a: c.a,
    }
}

impl Marks {
    /// What follows is drawn over what came before wherever neither is in front of the other.
    pub fn next_layer(&mut self) {
        self.bodies.next_layer();
    }

    /// A face in space, by its corners in the data, which it may have inwards too. Four need not lie in one plane: the face is
    /// made of triangles.
    /// It is cut at the limits of the axes, and along the lines where it meets other faces.
    pub fn face(&mut self, chart: &Chart, corners: &[[f64; 3]], look: &FaceLook) {
        let Some(units) = corners
            .iter()
            .map(|&v| chart.unit(v))
            .collect::<Option<Vec<Unit>>>()
        else {
            return;
        };
        // One with many corners is flat, and so still one face after the cut. Its edge goes where it went before.
        let units = if units.len() > 4 && look.edge.is_none() && !units.iter().all(|&u| inside(u)) {
            cut_face(units)
        } else {
            units
        };
        if units.len() < 3 {
            return;
        }
        let eyes: Vec<P3> = units.iter().map(|&u| chart.eye(u)).collect();
        // Halves with no size, as at the poles of a ball, have no side.
        let (mut with, mut against) = (0.0, 0.0);
        let parts = triangles(&units);
        for &[a, b, c] in &parts {
            let (a, b, c) = (eyes[a], eyes[b], eyes[c]);
            let turn = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
            // On the page `y` goes down, so what goes against the clock has a negative area.
            with += turn.max(0.0);
            against -= turn.min(0.0);
        }
        let seen = |side: f64| side > 1e-6 && side > 1e-4 * (with + against);
        let (with, against) = (seen(with), seen(against));
        let fill = if look.light != Light::Off {
            // A face that is seen from both sides at once, at a fold, gets what is between them.
            let side = f64::from(i8::from(against) - i8::from(with));
            lit(look.fill, chart.light(&units, side, look.light))
        } else {
            look.fill
        };
        let seam = (fill.a == 255).then(|| Stroke {
            round: true,
            ..Stroke::solid(fill, SEAM)
        });
        let mut shape = Shape {
            stroke: seam,
            ..Shape::filled(Path::new(), fill)
        };
        let outline: Vec<Point> = eyes.iter().map(on_page).collect();
        let edge = look.edge.clone().map(|stroke| (stroke, outline));
        if !units.iter().all(|&u| inside(u)) {
            let key = self.bodies.look(shape);
            self.bodies.edges.extend(edge.map(|e| (key, e)));
            for &[a, b, c] in &parts {
                let part = cut_face(vec![units[a], units[b], units[c]]);
                if part.len() > 2 {
                    let part = part.into_iter().map(|u| chart.eye(u)).collect();
                    self.bodies.item(Body::Face(part), key);
                }
            }
            return;
        }
        // On the side where a face turns away one half is seen from the front and one from behind: no single outline.
        if with != against {
            shape.path = Path::polygon(&eyes.iter().map(on_page).collect::<Vec<_>>());
        }
        let key = self.bodies.look(shape);
        self.bodies.edges.extend(edge.map(|e| (key, e)));
        for [a, b, c] in parts {
            self.bodies
                .item(Body::Face(vec![eyes[a], eyes[b], eyes[c]]), key);
        }
    }

    /// An arrow in space. Its head faces whoever looks, is flat, and takes this share of its length. One that goes beyond the
    /// limits is cut there and has none.
    pub fn arrow(
        &mut self,
        chart: &Chart,
        from: [f64; 3],
        to: [f64; 3],
        head: f64,
        stroke: &Stroke,
    ) {
        let (Some(a), Some(b)) = (chart.unit(from), chart.unit(to)) else {
            return;
        };
        let head = head.clamp(0.0, 1.0);
        if head == 0.0 || !(inside(a) && inside(b)) {
            return self.line(chart, &[from, to], stroke);
        }
        let (a, b) = (chart.eye(a), chart.eye(b));
        let at = |t: f64| {
            P3::new(
                a.x + (b.x - a.x) * t,
                a.y + (b.y - a.y) * t,
                a.z + (b.z - a.z) * t,
            )
        };
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let long = dx.hypot(dy);
        if long < 1e-6 {
            return;
        }
        let half = (0.35 * head * long).max(stroke.width) / long;
        let foot = at(1.0 - head);
        let wing =
            |side: f64| P3::new(foot.x - side * dy * half, foot.y + side * dx * half, foot.z);
        let key = self.bodies.look(Shape::stroked(
            Path::new(),
            Stroke {
                round: true,
                ..stroke.clone()
            },
        ));
        // Into the head, so that no gap shows.
        let shaft = Body::Line([a, at(1.0 - 0.7 * head)], stroke.width / 2.0);
        self.bodies.item(shaft, key);
        let shape = Path::polygon(&[on_page(&b), on_page(&wing(1.0)), on_page(&wing(-1.0))]);
        let key = self.bodies.look(Shape::filled(shape, stroke.color));
        self.bodies
            .item(Body::Face(vec![b, wing(1.0), wing(-1.0)]), key);
    }

    /// A short line across the end of another one that comes from `from`, this long on the page.
    pub fn cap(&mut self, chart: &Chart, from: [f64; 3], at: [f64; 3], long: f64, stroke: &Stroke) {
        let (Some(a), Some(b)) = (chart.unit(from), chart.unit(at)) else {
            return;
        };
        if !inside(b) {
            return;
        }
        let (a, b) = (chart.eye(a), chart.eye(b));
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let size = dx.hypot(dy);
        if size < 1e-6 {
            return;
        }
        let half = long / 2.0 / size;
        let end = |side: f64| P3::new(b.x - side * dy * half, b.y + side * dx * half, b.z);
        let key = self
            .bodies
            .look(Shape::stroked(Path::new(), stroke.clone()));
        let line = Body::Line([end(1.0), end(-1.0)], stroke.width / 2.0);
        self.bodies.item(line, key);
    }

    /// A line in space through points of the data, cut at the limits and hidden by what is in front. What is not finite is a
    /// gap.
    pub fn line(&mut self, chart: &Chart, points: &[[f64; 3]], stroke: &Stroke) {
        let key = self.bodies.look(Shape::stroked(
            Path::new(),
            Stroke {
                dash: Vec::new(),
                ..stroke.clone()
            },
        ));
        let half = stroke.width / 2.0;
        let units: Vec<Option<Unit>> = points.iter().map(|&v| chart.unit(v)).collect();
        let units = thinned(chart, units);
        // How far along the dashes the line is, on the page.
        let mut along = 0.0;
        for pair in units.windows(2) {
            let &[Some(a), Some(b)] = pair else {
                along = 0.0;
                continue;
            };
            let Some([a, b]) = cut_line(a, b) else {
                continue;
            };
            let (a, b) = (chart.eye(a), chart.eye(b));
            if stroke.dash.is_empty() {
                self.bodies.item(Body::Line([a, b], half), key);
                continue;
            }
            let long = (b.x - a.x).hypot(b.y - a.y);
            for (from, to) in dashes(&stroke.dash, along, long) {
                let at = |d: f64| {
                    let t = if long > 0.0 { d / long } else { 0.0 };
                    P3::new(
                        a.x + (b.x - a.x) * t,
                        a.y + (b.y - a.y) * t,
                        a.z + (b.z - a.z) * t,
                    )
                };
                self.bodies.item(Body::Line([at(from), at(to)], half), key);
            }
            along += long;
        }
    }

    /// A marker at a place that [`Chart::place`] gave.
    pub fn marker(&mut self, place: super::Place, look: &MarkerLook) {
        let (point, depth) = place;
        let size = look.path.bounds().unwrap_or_default();
        for shape in look.at(vec![point]) {
            let key = self.bodies.look(shape);
            self.bodies.item(
                Body::Dot(P3::new(point.x, point.y, depth), size.w.max(size.h) / 2.0),
                key,
            );
        }
    }
}

/// A line without the points that are too near to the last one to be seen apart. What overlaps is compared pair by pair, and
/// of thousands of points in one place each would be compared with all others.
fn thinned(chart: &Chart, units: Vec<Option<Unit>>) -> Vec<Option<Unit>> {
    const NEAR: f64 = 0.3;
    if units.len() < 1000 {
        return units;
    }
    let mut out: Vec<Option<Unit>> = Vec::new();
    let mut last: Option<P3> = None;
    for (i, &unit) in units.iter().enumerate() {
        let Some(u) = unit else {
            out.push(None);
            last = None;
            continue;
        };
        let p = chart.eye(u);
        // The last point before a gap and at the end stays.
        let ends = units.get(i + 1).is_none_or(Option::is_none);
        let near = last.is_some_and(|q| {
            (p.x - q.x).abs() < NEAR && (p.y - q.y).abs() < NEAR && (p.z - q.z).abs() < NEAR
        });
        if ends || !near {
            out.push(unit);
            last = Some(p);
        }
    }
    out
}

/// The dashes of a pattern on a piece of a line of this length, which begins `along` into it.
fn dashes(pattern: &[f64], along: f64, long: f64) -> Vec<(f64, f64)> {
    let whole: f64 = pattern.iter().sum();
    let mut out = Vec::new();
    if whole.is_nan() || whole <= 0.0 || pattern.iter().any(|p| *p < 0.0) {
        return vec![(0.0, long)];
    }
    // An odd pattern swaps dashes and gaps on every round.
    let pattern: Vec<f64> = if pattern.len() % 2 == 1 {
        [pattern, pattern].concat()
    } else {
        pattern.to_vec()
    };
    let whole: f64 = pattern.iter().sum();
    let mut at = -(along % whole);
    while at < long {
        for (i, step) in pattern.iter().enumerate() {
            let (from, to) = (at.max(0.0), (at + step).min(long));
            if i % 2 == 0 && from < to {
                out.push((from, to));
            }
            at += step;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashes_go_on_over_the_corners_of_a_line() {
        assert_eq!(dashes(&[3.0, 2.0], 0.0, 10.0), [(0.0, 3.0), (5.0, 8.0)]);
        assert_eq!(dashes(&[3.0, 2.0], 1.0, 5.0), [(0.0, 2.0), (4.0, 5.0)]);
        assert_eq!(dashes(&[3.0], 0.0, 8.0), [(0.0, 3.0), (6.0, 8.0)]);
        assert_eq!(dashes(&[0.0, 0.0], 0.0, 8.0), [(0.0, 8.0)]);
    }

    #[test]
    fn faces_that_bend_inwards_are_cut_into_triangles() {
        let area = |corners: &[Unit], t: &[usize; 3]| {
            let n = facing(&t.map(|i| corners[i]));
            (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt() / 2.0
        };
        // The letter L, standing on its side, both ways round.
        let mut l = [[0, 0], [3, 0], [3, 1], [1, 1], [1, 2], [0, 2]]
            .map(|[a, b]| [0.5, f64::from(a), f64::from(b)]);
        for _ in 0..2 {
            let parts = triangles(&l);
            assert_eq!(parts.len(), 4);
            let all: f64 = parts.iter().map(|t| area(&l, t)).sum();
            assert!((all - 4.0).abs() < 1e-12, "{parts:?}");
            l.reverse();
        }
        // Under a saw, whose teeth stand on one line.
        let saw: Vec<Unit> = (0..9)
            .map(|i| [f64::from(i), 0.0, f64::from(i % 2)])
            .chain([[8.0, 0.0, 0.0], [0.0, 0.0, 0.0]])
            .collect();
        let all: f64 = triangles(&saw).iter().map(|t| area(&saw, t)).sum();
        assert!((all - 4.0).abs() < 1e-12);
        assert_eq!(triangles(&[[0.0; 3]; 5]).len(), 3);
    }

    #[test]
    fn faces_and_lines_end_at_the_box() {
        let face = cut_face(vec![[0.5, 0.5, 0.5], [1.5, 0.5, 0.5], [0.5, 1.5, 0.5]]);
        assert!(face.len() == 4 || face.len() == 5, "{face:?}");
        assert!(face.iter().all(|&p| inside(mix(p, [0.5; 3], 1e-6))));
        assert!(cut_face(vec![[2.0; 3], [3.0, 2.0, 2.0], [2.0, 3.0, 2.0]]).is_empty());
        let [a, b] = cut_line([-1.0, 0.5, 0.5], [3.0, 0.5, 0.5]).unwrap();
        assert!(a[0].abs() < 1e-6 && (b[0] - 1.0).abs() < 1e-6);
        assert!(cut_line([-1.0, 0.5, 0.5], [-0.5, 0.5, 0.5]).is_none());
    }

    #[test]
    fn light_keeps_a_colour_and_shadow_shows_on_black() {
        let blue = Color::hex(0x2a78d6);
        assert_eq!(lit(blue, 1.0), blue);
        assert!(lit(blue, 0.2).b < blue.b);
        let black = Color::hex(0x191919);
        assert!(lit(black, 1.0).r > lit(black, 0.2).r + 30);
    }
}
