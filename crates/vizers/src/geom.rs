//! Points, rectangles and paths on the page: points of 1/72 inch, `y` down.

/// A place on the page.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// So far to the right, and so far down.
    pub fn moved(self, x: f64, y: f64) -> Self {
        Self::new(self.x + x, self.y + y)
    }
}

/// A rectangle by its left top corner.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    /// The rectangle with these corners, in any order.
    pub fn from_corners(a: Point, b: Point) -> Self {
        Self::new(
            a.x.min(b.x),
            a.y.min(b.y),
            (a.x - b.x).abs(),
            (a.y - b.y).abs(),
        )
    }

    /// Whether it has a part in common with another.
    pub fn overlaps(&self, other: &Self) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }

    /// The least one that both are in.
    pub fn union(&self, other: &Self) -> Self {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        let (right, bottom) = (self.right(), self.bottom());
        Self::new(
            x,
            y,
            right.max(other.right()) - x,
            bottom.max(other.bottom()) - y,
        )
    }

    pub fn right(&self) -> f64 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }
}

/// One step of a [`Path`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Move(Point),
    Line(Point),
    Quad(Point, Point),
    Cubic(Point, Point, Point),
    Close,
}

impl Step {
    /// A curve from `start` as one of the third degree, the only kind that PDF and PostScript have.
    pub(crate) fn as_cubic(self, start: Point) -> Option<(Point, Point, Point)> {
        let third = |end: Point, middle: Point| {
            Point::new(
                end.x + (middle.x - end.x) * 2.0 / 3.0,
                end.y + (middle.y - end.y) * 2.0 / 3.0,
            )
        };
        match self {
            Self::Quad(a, b) => Some((third(start, a), third(b, a), b)),
            Self::Cubic(a, b, c) => Some((a, b, c)),
            _ => None,
        }
    }
}

/// Lines and curves, the only thing that is ever drawn: text comes here as outlines.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path(pub Vec<Step>);

impl Path {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn segment(a: Point, b: Point) -> Self {
        Self(vec![Step::Move(a), Step::Line(b)])
    }

    pub fn rect(r: Rect) -> Self {
        Self::polygon(&[
            Point::new(r.x, r.y),
            Point::new(r.right(), r.y),
            Point::new(r.right(), r.bottom()),
            Point::new(r.x, r.bottom()),
        ])
    }

    pub fn polygon(points: &[Point]) -> Self {
        let mut path = Self::new();
        path.line_through(points);
        if !path.is_empty() {
            path.0.push(Step::Close);
        }
        path
    }

    /// A circle about the origin.
    pub fn circle(radius: f64) -> Self {
        // The arm of a cubic that is within 0.03% of a quarter of a circle.
        let (r, k) = (radius, radius * 0.552_284_75);
        let p = Point::new;
        Self(vec![
            Step::Move(p(r, 0.0)),
            Step::Cubic(p(r, k), p(k, r), p(0.0, r)),
            Step::Cubic(p(-k, r), p(-r, k), p(-r, 0.0)),
            Step::Cubic(p(-r, -k), p(-k, -r), p(0.0, -r)),
            Step::Cubic(p(k, -r), p(r, -k), p(r, 0.0)),
            Step::Close,
        ])
    }

    /// Adds a line through `points`, as a part of its own.
    pub fn line_through(&mut self, points: &[Point]) {
        for (i, &p) in points.iter().enumerate() {
            self.0
                .push(if i == 0 { Step::Move(p) } else { Step::Line(p) });
        }
    }

    /// Goes on with another line, from where this one ends.
    pub fn join(&mut self, other: Path) {
        for (i, step) in other.0.into_iter().enumerate() {
            self.0.push(match step {
                Step::Move(p) if i == 0 && !self.0.is_empty() => Step::Line(p),
                step => step,
            });
        }
    }

    pub fn extend(&mut self, other: Path) {
        self.0.extend(other.0);
    }

    /// Every point through `f`.
    pub fn map(&self, f: impl Fn(Point) -> Point) -> Self {
        Self(
            self.0
                .iter()
                .map(|step| match *step {
                    Step::Move(a) => Step::Move(f(a)),
                    Step::Line(a) => Step::Line(f(a)),
                    Step::Quad(a, b) => Step::Quad(f(a), f(b)),
                    Step::Cubic(a, b, c) => Step::Cubic(f(a), f(b), f(c)),
                    Step::Close => Step::Close,
                })
                .collect(),
        )
    }

    pub fn translated(&self, dx: f64, dy: f64) -> Self {
        self.map(|p| Point::new(p.x + dx, p.y + dy))
    }

    /// Made larger about the origin, then turned about it against the clock, then moved by `to`.
    pub fn moved(&self, scale: f64, degrees: f64, to: Point) -> Self {
        let (sin, cos) = degrees.to_radians().sin_cos();
        self.map(|p| {
            let (x, y) = (p.x * scale, p.y * scale);
            Point::new(to.x + x * cos + y * sin, to.y - x * sin + y * cos)
        })
    }

    /// The box around all points, control points included.
    pub fn bounds(&self) -> Option<Rect> {
        let mut corners: Option<(Point, Point)> = None;
        let mut add = |p: Point| {
            let (lo, hi) = corners.get_or_insert((p, p));
            *lo = Point::new(lo.x.min(p.x), lo.y.min(p.y));
            *hi = Point::new(hi.x.max(p.x), hi.y.max(p.y));
        };
        for step in &self.0 {
            match *step {
                Step::Move(a) | Step::Line(a) => add(a),
                Step::Quad(a, b) => [a, b].into_iter().for_each(&mut add),
                Step::Cubic(a, b, c) => [a, b, c].into_iter().for_each(&mut add),
                Step::Close => {}
            }
        }
        corners.map(|(lo, hi)| Rect::from_corners(lo, hi))
    }
}

/// A line that goes one way along `x`, without the points that can't be told apart: of those within one `step`, the first, the
/// last, the highest and the lowest stay. Other lines stay as they are.
pub fn thin(points: &[Point], step: f64) -> Vec<Point> {
    let wide = points
        .first()
        .zip(points.last())
        .map_or(0.0, |(a, b)| (b.x - a.x).abs());
    let one_way =
        || points.is_sorted_by(|a, b| a.x <= b.x) || points.is_sorted_by(|a, b| a.x >= b.x);
    if (points.len() as f64) < 8.0 * wide / step + 64.0 || !one_way() {
        return points.to_vec();
    }
    let mut out = Vec::new();
    for column in points.chunk_by(|a, b| (a.x / step).floor() == (b.x / step).floor()) {
        let by = |f: fn(&f64, &f64) -> bool| {
            (1..column.len()).fold(0, |m, i| if f(&column[i].y, &column[m].y) { i } else { m })
        };
        let mut keep = [0, by(f64::lt), by(f64::gt), column.len() - 1];
        keep.sort_unstable();
        out.extend(
            keep.iter()
                .enumerate()
                .filter(|&(k, i)| k == 0 || keep[k - 1] != *i)
                .map(|(_, &i)| column[i]),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thinned_line_keeps_its_peaks() {
        let noisy = |i: usize| ((i * 7919) % 1000) as f64;
        let mut points: Vec<Point> = (0..50_000)
            .map(|i| Point::new(i as f64 / 500.0, noisy(i)))
            .collect();
        points[12_345].y = 5000.0;
        let thinned = thin(&points, 0.2);
        assert!(thinned.len() <= 4 * 501, "{}", thinned.len());
        assert!(thinned.contains(&points[12_345]));
        assert_eq!((thinned[0], thinned.last()), (points[0], points.last()));
        assert!(thinned.is_sorted_by(|a, b| a.x <= b.x));
        // Few points, and lines that turn back, are left alone.
        assert_eq!(thin(&points[..50], 0.2).len(), 50);
        points[30_000].x = 0.0;
        assert_eq!(thin(&points, 0.2).len(), 50_000);
    }
}
