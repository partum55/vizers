//! Ways from numbers to the page, other than that of the data: parts of the chart, inches, a turn about a point, and all of
//! these one after another. matplotlib calls them transforms.
//!
//! A [`Transform`] is only a description. Where a chart is and how far its data goes is known when the figure is laid out, and
//! then a [`Stage`] makes a [`Path to the page`](Route) of it.

use std::fmt;
use std::sync::{Arc, RwLock};

use crate::geom::{Path, Point, Rect, Step};
use crate::layout::Limits;
use crate::space::{Space, View};

/// Turns, sizes and moves in the plane: `x` becomes `a x + c y + e` and `y` becomes `b x + d y + f`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine(pub [f64; 6]);

impl Default for Affine {
    fn default() -> Self {
        Self::SAME
    }
}

impl Affine {
    /// Changes nothing.
    pub const SAME: Self = Self([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    pub fn apply(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let [a, b, c, d, e, f] = self.0;
        [a * x + c * y + e, b * x + d * y + f]
    }

    /// This one first, and then another.
    pub fn then(self, next: Self) -> Self {
        let [a, b, c, d, e, f] = self.0;
        let ([p, q], [r, s]) = (next.way([a, b]), next.way([c, d]));
        let [t, u] = next.apply([e, f]);
        Self([p, q, r, s, t, u])
    }

    /// What it does to a direction.
    fn way(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let [a, b, c, d, ..] = self.0;
        [a * x + c * y, b * x + d * y]
    }

    /// The way back, if there is one.
    pub fn inverse(&self) -> Option<Self> {
        let [a, b, c, d, e, f] = self.0;
        let size = a * d - b * c;
        if size == 0.0 || !size.is_finite() {
            return None;
        }
        let back = Self([d / size, -b / size, -c / size, a / size, 0.0, 0.0]);
        let [x, y] = back.apply([e, f]);
        let [a, b, c, d, ..] = back.0;
        Some(Self([a, b, c, d, -x, -y]))
    }

    /// Then larger, so many times across and up.
    pub fn scale(self, x: f64, y: f64) -> Self {
        self.then(Self([x, 0.0, 0.0, y, 0.0, 0.0]))
    }

    pub fn translate(self, x: f64, y: f64) -> Self {
        self.then(Self([1.0, 0.0, 0.0, 1.0, x, y]))
    }

    /// Then turned about the origin, in radians against the clock.
    pub fn rotate(self, angle: f64) -> Self {
        let (sin, cos) = angle.sin_cos();
        self.then(Self([cos, sin, -sin, cos, 0.0, 0.0]))
    }

    pub fn rotate_about(self, [x, y]: [f64; 2], angle: f64) -> Self {
        self.translate(-x, -y).rotate(angle).translate(x, y)
    }

    /// Then slanted by two angles in radians: along `x` the higher it is, and along `y` the further right.
    pub fn skew(self, x: f64, y: f64) -> Self {
        self.then(Self([1.0, y.tan(), x.tan(), 1.0, 0.0, 0.0]))
    }

    /// From one box to another, each by two opposite corners.
    fn between(from: [[f64; 2]; 2], to: [[f64; 2]; 2]) -> Self {
        let along = |i: usize| {
            let size = (to[1][i] - to[0][i]) / (from[1][i] - from[0][i]);
            (size, to[0][i] - from[0][i] * size)
        };
        let ((a, e), (d, f)) = (along(0), along(1));
        Self([a, 0.0, 0.0, d, e, f])
    }
}

/// Something that several transforms look at. Who has a [`shared`](Self::shared) one sees what is set; a clone is a copy of
/// what it is now.
pub struct Live<T>(Arc<RwLock<T>>);

impl<T: Copy> Live<T> {
    pub fn new(value: T) -> Self {
        Self(Arc::new(RwLock::new(value)))
    }

    pub fn get(&self) -> T {
        *self.0.read().unwrap_or_else(|e| e.into_inner())
    }

    pub fn set(&self, value: T) {
        *self.0.write().unwrap_or_else(|e| e.into_inner()) = value;
    }

    /// The same one again, and not a copy.
    pub fn shared(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T: Copy> Clone for Live<T> {
    fn clone(&self) -> Self {
        Self::new(self.get())
    }
}

impl<T: Copy + fmt::Debug> fmt::Debug for Live<T> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.get().fmt(f)
    }
}

impl<T: Copy + PartialEq> PartialEq for Live<T> {
    fn eq(&self, other: &Self) -> bool {
        self.get() == other.get()
    }
}

/// A function of many points at once.
type Bend = Arc<dyn Fn(&[[f64; 2]]) -> Vec<[f64; 2]> + Send + Sync>;

/// Functions of your own in place of a transform: there, and back if there is a way back.
#[derive(Clone)]
pub struct Warp2 {
    forward: Bend,
    back: Option<Bend>,
}

impl Warp2 {
    pub fn new(forward: impl Fn(&[[f64; 2]]) -> Vec<[f64; 2]> + Send + Sync + 'static) -> Self {
        Self {
            forward: Arc::new(forward),
            back: None,
        }
    }

    pub fn back(
        mut self,
        back: impl Fn(&[[f64; 2]]) -> Vec<[f64; 2]> + Send + Sync + 'static,
    ) -> Self {
        self.back = Some(Arc::new(back));
        self
    }
}

impl fmt::Debug for Warp2 {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        // Which functions these are can only be told by where they are.
        write!(f, "Warp2({:p})", self.forward)
    }
}

impl PartialEq for Warp2 {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.forward, &other.forward)
    }
}

/// What the numbers of a place are counted in, and what happens to them on their way to the page. It ends in pixels from the
/// left lower corner of the page, as matplotlib has it, with [`Figure::dpi`](crate::Figure::dpi) of them in an inch.
#[derive(Clone, Debug, PartialEq)]
pub enum Transform {
    Affine(Live<Affine>),
    /// The data of a chart by its number, or of the one that the artist is in.
    Data(Option<usize>),
    /// The first half of that: from the data to numbers that are spread evenly, such as powers of ten.
    Scale(Option<usize>),
    /// And the second: from these to parts of the chart.
    Limits(Option<usize>),
    /// Parts of a chart: 0 is its left or lower edge and 1 the other.
    Axes(Option<usize>),
    /// Parts of the figure, or of one of its panels.
    Figure(Option<usize>),
    /// Inches from the corner of the page.
    Inches,
    /// Parts of the box around an artist, by the numbers of its chart and its own.
    Artist(Option<usize>, usize),
    /// Another one for `x` than for `y`.
    Blend(Box<Transform>, Box<Transform>),
    /// One after the other.
    Then(Box<Transform>, Box<Transform>),
    Inverse(Box<Transform>),
    /// Moves everything by what this point comes to: by 0.1 of [`Inches`](Self::Inches), for one.
    Shift(Live<[f64; 2]>, Box<Transform>),
    /// Parts of a box: 0 and 1 are its edges.
    Within(BoxOf),
    Custom(Warp2),
}

/// A box by two opposite corners, whose places go through a transform.
#[derive(Clone, Debug, PartialEq)]
pub struct BoxOf {
    pub corners: Live<[[f64; 2]; 2]>,
    pub through: Box<Transform>,
}

impl BoxOf {
    pub fn new(corners: [[f64; 2]; 2], through: Transform) -> Self {
        Self {
            corners: Live::new(corners),
            through: Box::new(through),
        }
    }

    fn shared(&self) -> Self {
        Self {
            corners: self.corners.shared(),
            through: Box::new(self.through.shared()),
        }
    }
}

impl From<Affine> for Transform {
    fn from(affine: Affine) -> Self {
        Self::Affine(Live::new(affine))
    }
}

impl Transform {
    /// Pixels of the page as they are.
    pub fn pixels() -> Self {
        Affine::SAME.into()
    }

    /// The data of the chart that the artist is in.
    pub fn data() -> Self {
        Self::Data(None)
    }

    /// Parts of the chart that the artist is in.
    pub fn axes() -> Self {
        Self::Axes(None)
    }

    /// Points of 1/72 inch from the left lower corner of the page.
    pub fn points() -> Self {
        Self::from(Affine::SAME.scale(1.0 / 72.0, 1.0 / 72.0)).then(Self::Inches)
    }

    /// `x` by one and `y` by another: `Transform::blend(Transform::data(), Transform::axes())`.
    pub fn blend(x: Self, y: Self) -> Self {
        Self::Blend(Box::new(x), Box::new(y))
    }

    /// This one first, and then another.
    pub fn then(self, next: Self) -> Self {
        Self::Then(Box::new(self), Box::new(next))
    }

    pub fn inverse(self) -> Self {
        match self {
            Self::Inverse(of) => *of,
            all => Self::Inverse(Box::new(all)),
        }
    }

    /// The same place, so many points further right and up.
    pub fn moved(self, x: f64, y: f64) -> Self {
        let inches = [x / 72.0, y / 72.0];
        self.then(Self::Shift(Live::new(inches), Box::new(Self::Inches)))
    }

    /// The same one again, which follows what is set on this one. A clone does not.
    pub fn shared(&self) -> Self {
        let again = |t: &Self| Box::new(t.shared());
        match self {
            Self::Affine(live) => Self::Affine(live.shared()),
            Self::Blend(x, y) => Self::Blend(again(x), again(y)),
            Self::Then(a, b) => Self::Then(again(a), again(b)),
            Self::Inverse(of) => Self::Inverse(again(of)),
            Self::Shift(by, of) => Self::Shift(by.shared(), again(of)),
            Self::Within(frame) => Self::Within(frame.shared()),
            plain => plain.clone(),
        }
    }

    /// Whether the chart with this number takes along what goes through it, wherever that chart is.
    pub(crate) fn is_at_chart(&self, own: usize) -> bool {
        self.goes_with(own) == Some(true)
    }

    /// Whether it goes with a chart, or stays where it is on the page. `None` if it is only a step between the two.
    fn goes_with(&self, own: usize) -> Option<bool> {
        match self {
            Self::Data(of) | Self::Axes(of) => Some(of.is_none_or(|of| of == own)),
            Self::Then(a, b) => match (a.goes_with(own), b.goes_with(own)) {
                (Some(false), _) | (_, Some(false)) => Some(false),
                (a, b) => a.or(b),
            },
            Self::Blend(x, y) => {
                Some(x.goes_with(own) == Some(true) && y.goes_with(own) == Some(true))
            }
            Self::Within(frame) => frame.through.goes_with(own),
            Self::Affine(_) | Self::Custom(_) => None,
            Self::Scale(_) | Self::Limits(_) => None,
            // How far does not depend on where.
            Self::Shift(_, of) if matches!(**of, Self::Inches | Self::Affine(_)) => None,
            _ => Some(false),
        }
    }

    /// The steps one after another.
    fn steps<'a>(&'a self, out: &mut Vec<&'a Self>) {
        match self {
            Self::Then(a, b) => {
                a.steps(out);
                b.steps(out);
            }
            one => out.push(one),
        }
    }

    /// What happens along an axis before the numbers are those of the data of the chart with this number. `None` if they
    /// never are: then the limits of the chart have nothing to do with them.
    pub(crate) fn before_data(&self, own: usize, axis: usize) -> Option<Route<'static>> {
        let mut steps = Vec::new();
        self.steps(&mut steps);
        let mut before = Route::default();
        for step in steps {
            match step {
                Self::Data(of) | Self::Scale(of) if of.is_none_or(|of| of == own) => {
                    return Some(before);
                }
                Self::Blend(x, y) => {
                    return [x, y][axis]
                        .before_data(own, axis)
                        .map(|last| before.then(last));
                }
                Self::Affine(live) => before = before.then(Route::from(live.get())),
                Self::Custom(warp) => before = before.then(Route::custom(warp)),
                _ => return None,
            }
        }
        None
    }
}

/// A transform whose numbers are known: what it does to points.
#[derive(Clone, Debug, Default)]
pub struct Route<'a>(Vec<Leg<'a>>);

#[derive(Clone, Debug)]
enum Leg<'a> {
    Affine(Affine),
    /// From the data of a chart to parts of it, or back.
    Data(Seat<'a>, bool),
    /// From the data to numbers that are spread evenly, or back.
    Scale(Seat<'a>, bool),
    Blend(Box<Route<'a>>, Box<Route<'a>>),
    Custom(Warp2, bool),
    /// There is no way.
    Nowhere,
}

/// A chart that has its place.
#[derive(Clone, Copy, Debug)]
pub struct Seat<'a> {
    pub limits: &'a Limits,
    pub space: Space,
}

impl Seat<'_> {
    /// Parts of the chart where its data is flat, and the place on the page where it is not.
    fn is_even(&self) -> bool {
        self.space.is_flat() && !self.space.is_round()
    }
}

impl From<Affine> for Route<'_> {
    fn from(affine: Affine) -> Self {
        Self(vec![Leg::Affine(affine)])
    }
}

impl<'a> Route<'a> {
    fn custom(warp: &Warp2) -> Self {
        Self(vec![Leg::Custom(warp.clone(), false)])
    }

    /// This one first, and then another.
    pub fn then(mut self, next: Self) -> Self {
        for leg in next.0 {
            match (self.0.last_mut(), leg) {
                (Some(Leg::Affine(last)), Leg::Affine(next)) => *last = last.then(next),
                (_, leg) => self.0.push(leg),
            }
        }
        self
    }

    /// What it does, if that is the same everywhere.
    pub fn affine(&self) -> Option<Affine> {
        match self.0.as_slice() {
            [] => Some(Affine::SAME),
            [Leg::Affine(affine)] => Some(*affine),
            _ => None,
        }
    }

    pub(crate) fn back(self) -> Self {
        let one = |leg| match leg {
            Leg::Affine(affine) => affine.inverse().map_or(Leg::Nowhere, Leg::Affine),
            Leg::Data(seat, back) => Leg::Data(seat, !back),
            Leg::Scale(seat, back) => Leg::Scale(seat, !back),
            Leg::Blend(x, y) => Leg::Blend(Box::new(x.back()), Box::new(y.back())),
            Leg::Custom(warp, back) if back || warp.back.is_some() => Leg::Custom(warp, !back),
            Leg::Custom(..) | Leg::Nowhere => Leg::Nowhere,
        };
        Self(self.0.into_iter().rev().map(one).collect())
    }

    /// Where points come to. What has no place is not a number.
    pub fn apply_all(&self, points: &mut Vec<[f64; 2]>) {
        for leg in &self.0 {
            match leg {
                Leg::Affine(affine) => points.iter_mut().for_each(|p| *p = affine.apply(*p)),
                Leg::Data(seat, back) => points.iter_mut().for_each(|p| *p = data(seat, *back, *p)),
                Leg::Scale(seat, back) => points.iter_mut().for_each(|p| {
                    *p = [0, 1].map(|i| {
                        let scale = seat.limits.scale(i);
                        if *back {
                            scale.back(p[i])
                        } else {
                            scale.forward(p[i])
                        }
                    });
                }),
                Leg::Blend(x, y) => {
                    let mut up = points.clone();
                    x.apply_all(points);
                    y.apply_all(&mut up);
                    points.iter_mut().zip(up).for_each(|(p, q)| p[1] = q[1]);
                }
                Leg::Custom(warp, back) => {
                    let bend = match (back, &warp.back) {
                        (true, Some(back)) => back,
                        _ => &warp.forward,
                    };
                    let mut found = bend(points);
                    found.resize(points.len(), [f64::NAN; 2]);
                    *points = found;
                }
                Leg::Nowhere => points.fill([f64::NAN; 2]),
            }
        }
    }

    pub fn apply(&self, point: [f64; 2]) -> [f64; 2] {
        if let Some(affine) = self.affine() {
            return affine.apply(point);
        }
        let mut one = vec![point];
        self.apply_all(&mut one);
        one[0]
    }

    /// A line through it. Where it bends, straight parts become many.
    pub fn path(&self, path: &Path) -> Path {
        let whole;
        let path = if self.affine().is_some() {
            path
        } else {
            whole = path.finer(BENT);
            &whole
        };
        let mut points = path.points();
        self.apply_all(&mut points);
        path.with_points(&points)
    }
}

/// Into so many parts a straight line is cut where it may come out bent.
const BENT: usize = 24;

/// From the data of a chart to the parts of its box and back; of a round chart, to the page and back.
fn data(seat: &Seat, back: bool, p: [f64; 2]) -> [f64; 2] {
    let limits = seat.limits;
    if seat.is_even() {
        return [0, 1].map(|i| {
            if back {
                limits.value(i, p[i])
            } else {
                limits.unit(i, p[i])
            }
        });
    }
    if back {
        return match seat.space.unit_at(Point::new(p[0], p[1])) {
            Some(unit) => [0, 1].map(|i| limits.value(i, unit[i])),
            None => [f64::NAN; 2],
        };
    }
    let unit = [0, 1].map(|i| limits.unit(i, p[i]));
    if !unit.iter().all(|v| v.is_finite()) {
        return [f64::NAN; 2];
    }
    let at = seat.space.place([unit[0], unit[1], 0.0]).point;
    [at.x, at.y]
}

/// Where everything of a figure is, once it is laid out.
pub struct Stage<'a> {
    pub page: Rect,
    /// Pixels in an inch.
    pub dpi: f64,
    pub charts: Vec<Seat<'a>>,
    /// What the data of those goes through that are not charts of straight lines.
    pub bends: Vec<Option<Transform>>,
    /// Of the panels, by their numbers.
    pub panels: Vec<Rect>,
    /// The number of the chart, if there is only one of several here: others are not known yet.
    pub(crate) only: Option<usize>,
}

/// Finds the box around an artist on the page, by the numbers of its chart and its own.
pub(crate) type Boxes<'b> = &'b dyn Fn(usize, usize) -> Option<Rect>;

impl<'a> Stage<'a> {
    /// One chart while the others have no place yet, for what goes with it.
    pub(crate) fn of_one(limits: &'a Limits, rect: Rect) -> Self {
        Self {
            page: rect,
            dpi: 100.0,
            charts: vec![Seat {
                limits,
                space: Space::new(View::Flat, rect),
            }],
            bends: Vec::new(),
            panels: Vec::new(),
            only: Some(limits.chart),
        }
    }

    /// From points of the page, with `y` down, to pixels from its left lower corner.
    fn to_pixels(&self) -> Affine {
        let size = self.dpi / 72.0;
        Affine([size, 0.0, 0.0, -size, 0.0, self.page.bottom() * size])
    }

    fn bend(&self, i: usize) -> Option<&Transform> {
        self.bends.get(i)?.as_ref()
    }

    fn seat(&self, i: usize) -> Option<Seat<'a>> {
        match self.only {
            Some(only) => self.charts.first().filter(|_| only == i).copied(),
            None => self.charts.get(i).copied(),
        }
    }

    /// What a transform does, for an artist in the chart `own`.
    pub(crate) fn route(
        &self,
        transform: &Transform,
        own: Option<usize>,
        boxes: Boxes,
    ) -> Route<'a> {
        let go = |t: &Transform| self.route(t, own, boxes);
        let seat = |of: &Option<usize>| of.or(own).and_then(|i| self.seat(i));
        let nowhere = || Route(vec![Leg::Nowhere]);
        let within = |r: Rect| {
            let corners = [[r.x, r.bottom()], [r.right(), r.y]];
            let affine = Affine::between([[0.0; 2], [1.0; 2]], corners);
            Route::from(affine.then(self.to_pixels()))
        };
        match transform {
            Transform::Affine(live) => live.get().into(),
            Transform::Data(of) => match seat(of) {
                _ if of.or(own).is_some_and(|i| self.bend(i).is_some()) => {
                    let chart = of.or(own);
                    let bend = chart.and_then(|i| self.bend(i));
                    bend.map_or_else(nowhere, |bend| self.route(bend, chart, boxes))
                }
                Some(seat) => self.data(seat),
                None => nowhere(),
            },
            Transform::Scale(of) => match seat(of) {
                Some(seat) if seat.limits.is_linear() => Route::default(),
                Some(seat) => Route(vec![Leg::Scale(seat, false)]),
                None => nowhere(),
            },
            Transform::Limits(of) => seat(of).map_or_else(nowhere, |s| {
                let ends = [0, 1].map(|i| s.limits.places(i));
                let corners = [[ends[0].0, ends[1].0], [ends[0].1, ends[1].1]];
                Affine::between(corners, [[0.0; 2], [1.0; 2]]).into()
            }),
            Transform::Axes(of) => seat(of).map_or_else(nowhere, |s| within(s.space.rect)),
            Transform::Figure(None) => within(self.page),
            Transform::Figure(Some(i)) => self
                .panels
                .get(*i)
                .map_or_else(nowhere, |rect| within(*rect)),
            Transform::Inches => Affine::SAME.scale(self.dpi, self.dpi).into(),
            Transform::Artist(of, i) => {
                let found = of.or(own).and_then(|of| boxes(of, *i));
                found.map_or_else(nowhere, within)
            }
            Transform::Blend(x, y) => {
                let (x, y) = (go(x), go(y));
                match (x.affine(), y.affine()) {
                    (Some(Affine([a, _, c, _, e, _])), Some(Affine([_, b, _, d, _, f]))) => {
                        Affine([a, b, c, d, e, f]).into()
                    }
                    _ => Route(vec![Leg::Blend(Box::new(x), Box::new(y))]),
                }
            }
            Transform::Then(a, b) => go(a).then(go(b)),
            Transform::Inverse(of) => go(of).back(),
            Transform::Shift(by, of) => {
                let [x, y] = go(of).apply(by.get());
                Affine::SAME.translate(x, y).into()
            }
            Transform::Within(frame) => {
                let through = go(&frame.through);
                let corners = frame.corners.get().map(|p| through.apply(p));
                Affine::between([[0.0; 2], [1.0; 2]], corners).into()
            }
            Transform::Custom(warp) => Route::custom(warp),
        }
    }

    /// From the data of a chart to pixels.
    fn data(&self, seat: Seat<'a>) -> Route<'a> {
        let (limits, r) = (seat.limits, seat.space.rect);
        if !seat.is_even() {
            return Route(vec![Leg::Data(seat, false)]).then(self.to_pixels().into());
        }
        let corners = [[r.x, r.bottom()], [r.right(), r.y]];
        if limits.is_linear() {
            let ends = [0, 1].map(|i| limits.places(i));
            let from = [[ends[0].0, ends[1].0], [ends[0].1, ends[1].1]];
            return Route::from(Affine::between(from, corners).then(self.to_pixels()));
        }
        let parts = Affine::between([[0.0; 2], [1.0; 2]], corners).then(self.to_pixels());
        Route(vec![Leg::Data(seat, false)]).then(parts.into())
    }

    /// The same, but to points of the page with `y` down, as shapes are drawn.
    pub(crate) fn route_to_page(
        &self,
        transform: &Transform,
        own: Option<usize>,
        boxes: Boxes,
    ) -> Route<'a> {
        let back = self.to_pixels().inverse().unwrap_or_default();
        self.route(transform, own, boxes).then(back.into())
    }
}

impl Path {
    /// All its points in their order, with those that only bend it.
    pub fn points(&self) -> Vec<[f64; 2]> {
        let mut out = Vec::with_capacity(self.0.len());
        let mut add = |p: Point| out.push([p.x, p.y]);
        for step in &self.0 {
            match *step {
                Step::Move(a) | Step::Line(a) => add(a),
                Step::Quad(a, b) => [a, b].into_iter().for_each(&mut add),
                Step::Cubic(a, b, c) => [a, b, c].into_iter().for_each(&mut add),
                Step::Close => {}
            }
        }
        out
    }

    /// The same steps to as many other points.
    pub(crate) fn with_points(&self, points: &[[f64; 2]]) -> Self {
        let mut points = points.iter().map(|p| Point::new(p[0], p[1]));
        let mut next = || points.next().unwrap_or(Point::new(f64::NAN, f64::NAN));
        let steps = self.0.iter().map(|step| match step {
            Step::Move(_) => Step::Move(next()),
            Step::Line(_) => Step::Line(next()),
            Step::Quad(..) => Step::Quad(next(), next()),
            Step::Cubic(..) => Step::Cubic(next(), next(), next()),
            Step::Close => Step::Close,
        });
        Self(steps.collect())
    }

    /// The same line with every straight part cut into `n`. One that is closed gets its last side as a line.
    pub fn finer(&self, n: usize) -> Self {
        let mut out = Vec::with_capacity(self.0.len() * n);
        let (mut start, mut at) = (Point::default(), Point::default());
        let line = |out: &mut Vec<Step>, a: Point, b: Point| {
            for i in 1..=n {
                let t = i as f64 / n as f64;
                out.push(Step::Line(Point::new(
                    a.x + (b.x - a.x) * t,
                    a.y + (b.y - a.y) * t,
                )));
            }
        };
        for step in &self.0 {
            match *step {
                Step::Move(p) => {
                    (start, at) = (p, p);
                    out.push(*step);
                }
                Step::Line(p) => {
                    line(&mut out, at, p);
                    at = p;
                }
                Step::Quad(_, p) | Step::Cubic(_, _, p) => {
                    out.push(*step);
                    at = p;
                }
                Step::Close => {
                    if at != start {
                        line(&mut out, at, start);
                    }
                    out.push(Step::Close);
                    at = start;
                }
            }
        }
        Self(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: [f64; 2], b: [f64; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9
    }

    #[test]
    fn affine_ones_go_one_after_another_and_back() {
        let t = Affine::SAME
            .scale(2.0, 3.0)
            .rotate(std::f64::consts::FRAC_PI_2)
            .translate(1.0, 0.0);
        assert!(near(t.apply([1.0, 1.0]), [-2.0, 2.0]));
        assert!(near(t.inverse().unwrap().apply([-2.0, 2.0]), [1.0, 1.0]));
        assert_eq!(Affine([1.0, 1.0, 1.0, 1.0, 0.0, 0.0]).inverse(), None);
        let about = Affine::SAME.rotate_about([1.0, 1.0], std::f64::consts::PI);
        assert!(near(about.apply([2.0, 1.0]), [0.0, 1.0]));
    }

    #[test]
    fn a_shared_one_follows_and_a_clone_does_not() {
        let live = Live::new(Affine::SAME);
        let all = Transform::Affine(live.shared()).then(Transform::pixels());
        let (shared, copy) = (all.shared(), all.clone());
        live.set(Affine::SAME.scale(2.0, 2.0));
        assert_eq!(shared, all);
        assert_ne!(copy, all);
    }

    #[test]
    fn limits_follow_what_is_counted_in_the_data() {
        let double = || Transform::from(Affine::SAME.scale(2.0, 1.0));
        let on = |t: Transform, axis: usize| t.before_data(3, axis).map(|r| r.apply([1.0, 1.0]));
        assert_eq!(on(double().then(Transform::data()), 0), Some([2.0, 1.0]));
        assert_eq!(
            on(Transform::Data(Some(3)).moved(4.0, 0.0), 0),
            Some([1.0, 1.0])
        );
        assert_eq!(on(Transform::Data(Some(1)), 0), None);
        let up = Transform::blend(Transform::axes(), Transform::data());
        assert_eq!((on(up.clone(), 0), on(up, 1)), (None, Some([1.0, 1.0])));
    }

    #[test]
    fn finer_lines_keep_their_ends() {
        let path = Path::polygon(&[
            Point::new(0.0, 0.0),
            Point::new(4.0, 0.0),
            Point::new(4.0, 4.0),
        ]);
        let finer = path.finer(4);
        assert_eq!(finer.points().len(), 1 + 3 * 4);
        assert_eq!(finer.0[4], Step::Line(Point::new(4.0, 0.0)));
        assert_eq!(finer.bounds(), path.bounds());
    }
}
