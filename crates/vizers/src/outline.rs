//! What can be asked of a [`Path`]: what is inside, what it crosses, and the parts that are left of it in a box.

use crate::error::{Error, Result};
use crate::geom::{Path, Point, Rect, Step};

/// matplotlib's numbers for the steps of a path.
mod code {
    pub const STOP: u8 = 0;
    pub const MOVE: u8 = 1;
    pub const LINE: u8 = 2;
    pub const QUAD: u8 = 3;
    pub const CUBIC: u8 = 4;
    pub const CLOSE: u8 = 79;
}

/// Parts of a curve that are as good as straight.
const FLAT: usize = 24;

impl Path {
    /// From points and matplotlib's codes: 1 begins a line, 2 goes on straight, 3 and 4 bend it with one or two points more, and
    /// 79 closes it. Without codes it is one line.
    pub fn from_codes(points: &[[f64; 2]], codes: Option<&[u8]>) -> Result<Self> {
        let Some(codes) = codes else {
            let mut path = Self::new();
            let mut begun = false;
            for &p in points {
                // What is not a number is a gap.
                let there = p.iter().all(|v| v.is_finite());
                if there {
                    path.0.push(if begun {
                        Step::Line(p.into())
                    } else {
                        Step::Move(p.into())
                    });
                }
                begun = there;
            }
            return Ok(path);
        };
        if codes.len() != points.len() {
            return Err(Error::value(format!(
                "{} points need as many codes, not {}",
                points.len(),
                codes.len()
            )));
        }
        let mut path = Self::new();
        let mut i = 0;
        while i < codes.len() {
            let (kind, n) = (codes[i], if codes[i] == code::QUAD { 2 } else { 3 });
            if !matches!(kind, code::MOVE | code::CLOSE | code::STOP) && path.is_empty() {
                return Err(Error::value("a path begins with MOVETO"));
            }
            let at = |k: usize| Point::from(points[i + k]);
            match kind {
                code::STOP => break,
                code::MOVE => path.0.push(Step::Move(at(0))),
                code::LINE => path.0.push(Step::Line(at(0))),
                code::CLOSE => path.0.push(Step::Close),
                code::QUAD | code::CUBIC => {
                    if codes.len() < i + n || codes[i..i + n].iter().any(|c| *c != kind) {
                        return Err(Error::value(format!(
                            "a curve of code {kind} has {n} points"
                        )));
                    }
                    path.0.push(if kind == code::QUAD {
                        Step::Quad(at(0), at(1))
                    } else {
                        Step::Cubic(at(0), at(1), at(2))
                    });
                    i += n;
                    continue;
                }
                _ => return Err(Error::value(format!("{kind} is not a code of a path"))),
            }
            i += 1;
        }
        Ok(path)
    }

    /// Its points and the codes of matplotlib for them. What closes a line has the point where that began.
    pub fn to_codes(&self) -> (Vec<[f64; 2]>, Vec<u8>) {
        let (mut points, mut codes) = (Vec::new(), Vec::new());
        let mut start = Point::default();
        let mut add = |p: Point, code: u8| {
            points.push([p.x, p.y]);
            codes.push(code);
        };
        for step in &self.0 {
            match *step {
                Step::Move(p) => {
                    start = p;
                    add(p, code::MOVE);
                }
                Step::Line(p) => add(p, code::LINE),
                Step::Quad(a, b) => [a, b].into_iter().for_each(|p| add(p, code::QUAD)),
                Step::Cubic(a, b, c) => [a, b, c].into_iter().for_each(|p| add(p, code::CUBIC)),
                Step::Close => add(start, code::CLOSE),
            }
        }
        (points, codes)
    }

    /// The box around it, as far as its curves really go.
    pub fn reach(&self) -> Option<Rect> {
        self.flat(FLAT).bounds()
    }

    /// The lines that it is made of, with curves as short straight ones, and whether each is closed.
    pub fn lines(&self) -> Vec<(Vec<Point>, bool)> {
        let mut out: Vec<(Vec<Point>, bool)> = Vec::new();
        for step in self.flat(FLAT).0 {
            match step {
                Step::Move(p) => out.push((vec![p], false)),
                Step::Line(p) => match out.last_mut() {
                    Some((line, false)) => line.push(p),
                    // Goes on from where the last one was closed.
                    Some((line, true)) => {
                        let start = line[0];
                        out.push((vec![start, p], false));
                    }
                    None => out.push((vec![p], false)),
                },
                _ => {
                    if let Some(last) = out.last_mut() {
                        last.1 = true;
                    }
                }
            }
        }
        out
    }

    /// Its sides; with `closed` those too that an area has where its line is open.
    fn sides(&self, closed: bool) -> Vec<(Point, Point)> {
        let mut out = Vec::new();
        for (line, shut) in self.lines() {
            out.extend(line.windows(2).map(|p| (p[0], p[1])));
            if (shut || closed) && line.len() > 1 {
                out.push((line[line.len() - 1], line[0]));
            }
        }
        out
    }

    /// Whether a point is in its inside. What is inside twice is outside, as the hole of a ring is.
    pub fn holds(&self, p: Point) -> bool {
        holds(&self.sides(true), p)
    }

    /// Which points are in its inside. With `room` the line around it is so wide, half on each side, and counts as well.
    pub fn holds_all(&self, points: &[Point], room: f64) -> Vec<bool> {
        let sides = self.sides(true);
        let near = |p: Point| room > 0.0 && sides.iter().any(|s| distance(p, *s) <= room / 2.0);
        points
            .iter()
            .map(|p| holds(&sides, *p) || near(*p))
            .collect()
    }

    /// Whether it crosses another one. With `filled` it is enough that one is inside of the other.
    pub fn crosses(&self, other: &Self, filled: bool) -> bool {
        let (a, b) = (self.sides(false), other.sides(false));
        let cross = a.iter().any(|s| b.iter().any(|t| cross(*s, *t)));
        let within = |path: &Self, points: &Self| {
            let first = points.points().first().copied();
            first.is_some_and(|p| path.holds(p.into()))
        };
        cross || filled && (within(self, other) || within(other, self))
    }

    /// A part of the circle of radius 1 between two angles in degrees, against the clock from the right, as so many curves: 0 takes as many as it needs to be round. A `slice` has the middle of the circle as a corner.
    pub fn arc(from: f64, to: f64, pieces: usize, slice: bool) -> Self {
        let quarters = ((to - from).abs() / 90.0 - 1e-9).ceil().max(0.0);
        let n = if pieces == 0 {
            quarters.exp2()
        } else {
            pieces as f64
        };
        let step = (to - from).to_radians() / n;
        let arm = 4.0 / 3.0 * (step / 4.0).tan();
        let on = |i: f64| {
            let (sin, cos) = (from.to_radians() + step * i).sin_cos();
            Point::new(cos, sin)
        };
        let middle = Point::new(0.0, 0.0);
        let mut out = match slice {
            true => Self(vec![Step::Move(middle), Step::Line(on(0.0))]),
            false => Self(vec![Step::Move(on(0.0))]),
        };
        for i in 0..n as usize {
            let (p, q) = (on(i as f64), on(i as f64 + 1.0));
            out.0.push(Step::Cubic(
                Point::new(p.x - arm * p.y, p.y + arm * p.x),
                Point::new(q.x + arm * q.y, q.y - arm * q.x),
                q,
            ));
        }
        if slice {
            out.0.extend([Step::Line(middle), Step::Close]);
        }
        out
    }

    /// What of its inside is in a box, as straight lines.
    pub fn within(&self, r: Rect) -> Self {
        let sides = [
            (0, r.x, 1.0),
            (0, r.right(), -1.0),
            (1, r.y, 1.0),
            (1, r.bottom(), -1.0),
        ];
        let mut out = Self::new();
        for (mut line, _) in self.lines() {
            for (axis, edge, sign) in sides {
                let over = |p: &Point| ([p.x, p.y][axis] - edge) * sign;
                let mut cut = Vec::with_capacity(line.len() + 4);
                for (i, b) in line.iter().enumerate() {
                    let a = &line[(i + line.len() - 1) % line.len()];
                    let (da, db) = (over(a), over(b));
                    if (da < 0.0) != (db < 0.0) {
                        let t = da / (da - db);
                        cut.push(Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t));
                    }
                    if db >= 0.0 {
                        cut.push(*b);
                    }
                }
                line = cut;
                if line.is_empty() {
                    break;
                }
            }
            out.extend(Self::polygon(&line));
        }
        out
    }
}

/// Whether the line goes around it, counted as where it is filled: a part that goes the other way round cuts a hole.
fn holds(sides: &[(Point, Point)], p: Point) -> bool {
    let around = |(a, b): &(Point, Point)| {
        let passes =
            (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
        i32::from(passes) * if b.y > a.y { 1 } else { -1 }
    };
    sides.iter().map(around).sum::<i32>() != 0
}

fn distance(p: Point, (a, b): (Point, Point)) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let long = dx * dx + dy * dy;
    let t = if long > 0.0 {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / long).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p.x - a.x - t * dx).hypot(p.y - a.y - t * dy)
}

/// Whether two straight lines have a point in common.
fn cross((a, b): (Point, Point), (c, d): (Point, Point)) -> bool {
    let side = |p: Point, q: Point, r: Point| (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
    let (s, t) = (side(a, b, c), side(a, b, d));
    let (u, v) = (side(c, d, a), side(c, d, b));
    if s == 0.0 && t == 0.0 {
        // On one line: their boxes have to meet.
        let meet = |a: f64, b: f64, c: f64, d: f64| a.min(b) <= c.max(d) && c.min(d) <= a.max(b);
        return meet(a.x, b.x, c.x, d.x) && meet(a.y, b.y, c.y, d.y);
    }
    s * t <= 0.0 && u * v <= 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(from: f64, to: f64) -> Path {
        Path::rect(Rect::new(from, from, to - from, to - from))
    }

    #[test]
    fn codes_go_there_and_back() {
        let points = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 0.0]];
        let path = Path::from_codes(&points, Some(&[1, 3, 3, 79])).unwrap();
        assert_eq!(path.0.len(), 3);
        assert_eq!(path.to_codes(), (points.to_vec(), vec![1, 3, 3, 79]));
        assert!(Path::from_codes(&points, Some(&[1, 4, 4, 79])).is_err());
        assert!(Path::from_codes(&points, Some(&[2, 2, 2, 2])).is_err());
        let gap = Path::from_codes(&[[0.0, 0.0], [f64::NAN, 0.0], [1.0, 1.0]], None).unwrap();
        assert_eq!(gap.to_codes().1, [1, 1]);
    }

    #[test]
    fn a_ring_has_a_hole() {
        let mut ring = square(0.0, 10.0);
        let inner = [[3.0, 3.0], [3.0, 7.0], [7.0, 7.0], [7.0, 3.0]].map(Point::from);
        ring.extend(Path::polygon(&inner));
        let at = [
            Point::new(5.0, 5.0),
            Point::new(1.0, 1.0),
            Point::new(11.0, 5.0),
        ];
        assert_eq!(ring.holds_all(&at, 0.0), [false, true, false]);
        assert_eq!(ring.holds_all(&at, 2.0), [false, true, true]);
        // The same way round it is filled twice.
        let mut full = square(0.0, 10.0);
        full.extend(square(3.0, 7.0));
        assert!(full.holds(at[0]));
    }

    #[test]
    fn lines_cross_or_are_inside() {
        let (large, small) = (square(0.0, 10.0), square(4.0, 5.0));
        assert!(!large.crosses(&small, false) && large.crosses(&small, true));
        let line = Path::segment(Point::new(-1.0, 5.0), Point::new(11.0, 5.0));
        assert!(line.crosses(&large, false));
        let beside = Path::segment(Point::new(11.0, 0.0), Point::new(12.0, 5.0));
        assert!(!beside.crosses(&large, true));
    }

    #[test]
    fn a_box_cuts_an_area() {
        let cut = Path::circle(5.0).within(Rect::new(0.0, 0.0, 10.0, 10.0));
        let b = cut.bounds().unwrap();
        assert!(
            (b.w - 5.0).abs() < 1e-2 && (b.h - 5.0).abs() < 1e-2,
            "{b:?}"
        );
        assert!(
            square(0.0, 1.0)
                .within(Rect::new(5.0, 5.0, 1.0, 1.0))
                .is_empty()
        );
    }
}
