//! Patterns of lines and dots on areas. They are found by geometry, so every backend draws them as it draws any line.

use crate::color::Color;
use crate::error::{Error, Result};
use crate::geom::{Path, Point, Rect, Step};
use crate::scene::{Clip, Shape, Stroke};
use crate::style::Marker;

/// A pattern by matplotlib's signs: `/`, `\`, `|`, `-`, `+`, `x`, `o`, `O`, `.` and `*`. A sign that is there twice is twice as
/// dense, and different ones lie over each other.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hatch {
    signs: String,
    /// That of the edge of the area without one of its own.
    pub color: Option<Color>,
}

/// From one line to the next, in points, for a sign that is there once.
const APART: f64 = 8.5;
const WIDTH: f64 = 1.1;

impl Hatch {
    pub fn parse(signs: &str) -> Result<Self> {
        match signs.chars().find(|c| !"/\\|-+xoO.*".contains(*c)) {
            Some(c) => Err(Error::value(format!(
                "{c:?} is not a hatch: take signs of / \\ | - + x o O . *"
            ))),
            None => Ok(Self {
                signs: signs.into(),
                color: None,
            }),
        }
    }

    /// The same signs in a colour of their own.
    pub fn colored(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn signs(&self) -> &str {
        &self.signs
    }

    fn apart(&self, signs: &str) -> Option<f64> {
        let n = self.signs.chars().filter(|c| signs.contains(*c)).count();
        (n > 0).then(|| APART / (n as f64).powf(0.75))
    }

    /// The pattern on an area. Lines end at its edge, and dots that would be cut are left out.
    pub(crate) fn shapes(&self, area: &Path, color: Color, clip: Option<Clip>) -> Vec<Shape> {
        let color = self.color.unwrap_or(color);
        let outline = Outline::of(area);
        let mut lines = Path::new();
        let half = std::f64::consts::FRAC_1_SQRT_2;
        for (signs, way) in [
            ("/x", Point::new(half, -half)),
            ("\\x", Point::new(half, half)),
            ("|+", Point::new(0.0, 1.0)),
            ("-+", Point::new(1.0, 0.0)),
        ] {
            if let Some(apart) = self.apart(signs) {
                outline.lines(way, apart, &mut lines);
            }
        }
        let (mut rings, mut dots) = (Path::new(), Path::new());
        for (sign, size, apart) in [
            ("o", 3.6, 0.95),
            ("O", 6.4, 1.3),
            (".", 2.0, 0.75),
            ("*", 5.0, 1.15),
        ] {
            let Some(distance) = self.apart(sign) else {
                continue;
            };
            let mark = match sign {
                "*" => Marker::Star.path(size),
                _ => Path::circle(size / 2.0),
            };
            let out = if matches!(sign, "." | "*") {
                &mut dots
            } else {
                &mut rings
            };
            for p in outline.places(distance * apart, size / 2.0 + 0.8) {
                out.extend(mark.translated(p.x, p.y));
            }
        }
        lines.extend(rings);
        let lines = Shape {
            clip: clip.clone(),
            ..Shape::stroked(lines, Stroke::solid(color, WIDTH))
        };
        let dots = Shape {
            clip,
            ..Shape::filled(dots, color)
        };
        [lines, dots]
            .into_iter()
            .filter(|s| !s.path.is_empty())
            .collect()
    }
}

/// More lines than this on one area are no pattern any more.
const MOST: f64 = 2000.0;

/// The sides of an area, with curves as short lines.
struct Outline {
    sides: Vec<(Point, Point)>,
    bounds: Rect,
}

impl Outline {
    fn of(path: &Path) -> Self {
        const PARTS: u32 = 12;
        let mut sides = Vec::new();
        let (mut start, mut at) = (Point::default(), Point::default());
        for step in &path.0 {
            let a = at;
            let part = |i: u32| {
                let t = f64::from(i) / f64::from(PARTS);
                (1.0 - t, t)
            };
            let points: Vec<Point> = match *step {
                Step::Move(p) => {
                    // An area is closed, whether it says so or not.
                    sides.push((at, start));
                    (start, at) = (p, p);
                    continue;
                }
                Step::Line(p) => vec![p],
                Step::Quad(c, p) => {
                    let at = |(u, t): (f64, f64)| {
                        let mix = |a, c, p| u * u * a + 2.0 * u * t * c + t * t * p;
                        Point::new(mix(a.x, c.x, p.x), mix(a.y, c.y, p.y))
                    };
                    (1..=PARTS).map(part).map(at).collect()
                }
                Step::Cubic(c, d, p) => {
                    let at = |(u, t): (f64, f64)| {
                        let mix = |a, c, d, p| {
                            u * u * u * a
                                + 3.0 * u * u * t * c
                                + 3.0 * u * t * t * d
                                + t * t * t * p
                        };
                        Point::new(mix(a.x, c.x, d.x, p.x), mix(a.y, c.y, d.y, p.y))
                    };
                    (1..=PARTS).map(part).map(at).collect()
                }
                Step::Close => vec![start],
            };
            for p in points {
                sides.push((at, p));
                at = p;
            }
        }
        sides.push((at, start));
        sides.retain(|(a, b)| a != b);
        Self {
            sides,
            bounds: path.bounds().unwrap_or_default(),
        }
    }

    /// Lines in one direction, as far as they are inside. They stand where they would on the whole page, so that the pattern
    /// goes on from one area to the next, and stands still while an area grows.
    fn lines(&self, way: Point, apart: f64, out: &mut Path) {
        let across = |p: Point| p.x * -way.y + p.y * way.x;
        let along = |p: Point| p.x * way.x + p.y * way.y;
        let ends = self.sides.iter().map(|s| across(s.0));
        let (lo, hi) = ends.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
            (lo.min(v), hi.max(v))
        });
        if hi <= lo || !(hi - lo).is_finite() || (hi - lo) / apart > MOST {
            return;
        }
        let mut hits = Vec::new();
        for k in (lo / apart).ceil() as i64..=(hi / apart).floor() as i64 {
            let level = k as f64 * apart;
            hits.clear();
            for &(a, b) in &self.sides {
                let (da, db) = (across(a) - level, across(b) - level);
                if (da < 0.0) != (db < 0.0) {
                    let t = da / (da - db);
                    hits.push(along(a) + t * (along(b) - along(a)));
                }
            }
            hits.sort_by(f64::total_cmp);
            for pair in hits.as_chunks::<2>().0 {
                if pair[1] - pair[0] > 0.1 {
                    let at =
                        |d: f64| Point::new(d * way.x - level * way.y, d * way.y + level * way.x);
                    out.line_through(&[at(pair[0]), at(pair[1])]);
                }
            }
        }
    }

    /// Places inside, in rows that are shifted by half, and at least `room` from the edge.
    fn places(&self, apart: f64, room: f64) -> Vec<Point> {
        let r = self.bounds;
        let row = apart * 0.5 * 3f64.sqrt();
        if r.w / apart * (r.h / row) > 4.0 * MOST {
            return Vec::new();
        }
        let mut out = Vec::new();
        for k in (r.y / row).floor() as i64..=(r.bottom() / row).ceil() as i64 {
            let shift = if k % 2 == 0 { 0.0 } else { 0.5 };
            for i in (r.x / apart).floor() as i64 - 1..=(r.right() / apart).ceil() as i64 {
                let p = Point::new((i as f64 + shift) * apart, k as f64 * row);
                if self.holds(p) && self.sides.iter().all(|s| distance(p, *s) >= room) {
                    out.push(p);
                }
            }
        }
        out
    }

    fn holds(&self, p: Point) -> bool {
        let mut inside = false;
        for &(a, b) in &self.sides {
            if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
                inside = !inside;
            }
        }
        inside
    }
}

fn distance(p: Point, (a, b): (Point, Point)) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let long = dx * dx + dy * dy;
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / long).clamp(0.0, 1.0);
    (p.x - a.x - t * dx).hypot(p.y - a.y - t * dy)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(path: &Path) -> Vec<(Point, Point)> {
        path.0
            .as_chunks::<2>()
            .0
            .iter()
            .map(|s| match s {
                [Step::Move(a), Step::Line(b)] => (*a, *b),
                _ => panic!("{s:?}"),
            })
            .collect()
    }

    #[test]
    fn lines_end_at_the_edge_and_leave_out_holes() {
        let mut ring = Path::rect(Rect::new(0.0, 0.0, 60.0, 60.0));
        ring.extend(Path::rect(Rect::new(20.0, 20.0, 20.0, 20.0)));
        let hatch = Hatch::parse("-").unwrap();
        let shapes = hatch.shapes(&ring, Color::hex(0), None);
        let all = lines(&shapes[0].path);
        for (a, b) in &all {
            assert!((a.y - b.y).abs() < 1e-9);
            let through = a.y > 20.0 && a.y < 40.0;
            let long = (b.x - a.x).abs();
            assert!(
                (long - if through { 20.0 } else { 60.0 }).abs() < 1e-9,
                "{a:?} {b:?}"
            );
        }
        assert!(all.len() >= 6);
        // Twice the sign is denser.
        let more = Hatch::parse("--")
            .unwrap()
            .shapes(&ring, Color::hex(0), None);
        assert!(lines(&more[0].path).len() > all.len());
    }

    #[test]
    fn dots_are_whole() {
        let circle = Path::circle(30.0).translated(50.0, 50.0);
        for sign in ["o", ".", "*", "O"] {
            let shapes = Hatch::parse(sign)
                .unwrap()
                .shapes(&circle, Color::hex(0), None);
            let b = shapes[0].path.bounds().unwrap();
            assert!(
                b.x > 20.0 && b.right() < 80.0 && b.y > 20.0 && b.bottom() < 80.0,
                "{sign}"
            );
        }
    }

    #[test]
    fn signs_are_checked_and_tiny_areas_are_fine() {
        assert!(Hatch::parse("~").is_err());
        let none = Hatch::parse("x*").unwrap();
        assert!(none.shapes(&Path::new(), Color::hex(0), None).is_empty());
        let huge = Path::rect(Rect::new(0.0, 0.0, 1e9, 1e9));
        assert!(none.shapes(&huge, Color::hex(0), None).is_empty());
        assert!(
            Hatch::parse("")
                .unwrap()
                .shapes(&huge, Color::hex(0), None)
                .is_empty()
        );
    }
}
