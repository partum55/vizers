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
