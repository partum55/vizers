use super::{Artist, Common, Scope, common_setters};
use crate::axes::Axes;
use crate::color::{Color, Paint};
use crate::geom::{Path, Point, Rect, Step};
use crate::hatch::Hatch;
use crate::layout::{Chart, Extent, Marks};
use crate::scene::{Shape, Stroke};
use crate::style::Dash;

/// A shape of one's own, in the numbers of the axes: a rectangle, a circle, or any outline. It is put into a chart by
/// [`Axes::add_patch`].
#[derive(Clone, Debug, PartialEq)]
pub struct Patch {
    pub outline: Path,
    /// What is inside. A see-through colour leaves the outline alone.
    pub color: Option<Paint>,
    /// The colour of the line around it, which is there if this or its width was given.
    pub edge: Option<Paint>,
    pub edge_width: Option<f64>,
    pub dash: Dash,
    /// Whether it has an inside.
    pub filled: bool,
    pub hatch: Option<Hatch>,
    pub common: Common,
}

common_setters!(Patch);

/// The sizes of [`Patch::dart`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DartSizes {
    /// How wide the shaft is.
    pub shaft: f64,
    /// How wide the head is.
    pub head: f64,
    /// How long the head is.
    pub long: f64,
    /// How far the head is swept back, as a part of its length.
    pub swept: f64,
    /// Its left half alone, or its right one.
    pub half: Option<bool>,
    /// Whether the head is a part of the length, and does not go on beyond it.
    pub head_inside: bool,
    /// Whether the head begins at the end of the length, with half of it beyond.
    pub head_at_start: bool,
}

/// Parts of a curve that say how far it goes.
const FLAT: usize = 16;

impl Patch {
    pub fn new(outline: Path) -> Self {
        Self {
            outline,
            color: None,
            edge: None,
            edge_width: None,
            dash: Dash::Solid,
            filled: true,
            hatch: None,
            common: Common::plain(1.0),
        }
    }

    /// Takes the look of another shape, its name and what its numbers mean, and keeps its own outline and its place in the
    /// order.
    pub fn look_like(&mut self, other: &Self) {
        let mut common = self.common.clone();
        common.like(&other.common);
        *self = Self {
            outline: std::mem::take(&mut self.outline),
            common,
            ..other.clone()
        };
    }

    /// From its left lower corner.
    pub fn rectangle(corner: [f64; 2], width: f64, height: f64) -> Self {
        let [x, y] = corner;
        Self::polygon([
            [x, y],
            [x + width, y],
            [x + width, y + height],
            [x, y + height],
        ])
    }

    /// Round where a unit is as long along both axes: see [`Axes::set_aspect`].
    pub fn circle(center: [f64; 2], radius: f64) -> Self {
        Self::ellipse(center, 2.0 * radius, 2.0 * radius)
    }

    pub fn ellipse(center: [f64; 2], width: f64, height: f64) -> Self {
        Self::new(Path::circle(0.5).map(|p| Point::new(p.x * width, p.y * height)))
            .moved(center[0], center[1])
    }

    pub fn polygon(points: impl IntoIterator<Item = [f64; 2]>) -> Self {
        let points: Vec<Point> = points.into_iter().map(|[x, y]| Point::new(x, y)).collect();
        Self::new(Path::polygon(&points))
    }

    /// So many equal sides, with a corner at the top, this far from the middle.
    pub fn regular(center: [f64; 2], corners: usize, radius: f64) -> Self {
        let turn = std::f64::consts::TAU / corners.max(1) as f64;
        Self::polygon((0..corners).map(|i| {
            let (sin, cos) = (i as f64 * turn).sin_cos();
            [center[0] - radius * sin, center[1] + radius * cos]
        }))
    }

    /// A star with so many points, the first at the top. Between them it goes back to `inner` of its radius.
    pub fn star(center: [f64; 2], points: usize, radius: f64, inner: f64) -> Self {
        let turn = std::f64::consts::PI / points.max(1) as f64;
        Self::polygon((0..2 * points).map(|i| {
            let (sin, cos) = (i as f64 * turn).sin_cos();
            let r = radius * if i % 2 == 0 { 1.0 } else { inner };
            [center[0] - r * sin, center[1] + r * cos]
        }))
    }

    /// A part of an ellipse from one angle to another in degrees, against the clock from the right. The angles are those that are
    /// seen from its middle. It has no inside.
    pub fn arc(center: [f64; 2], width: f64, height: f64, from: f64, to: f64) -> Self {
        // The angles of the circle that the ellipse is made of.
        let on_circle = |angle: f64| {
            if width == height {
                return angle;
            }
            let (sin, cos) = angle.to_radians().sin_cos();
            (sin / height * width)
                .atan2(cos)
                .to_degrees()
                .rem_euclid(360.0)
        };
        let first = on_circle(from);
        let long = (on_circle(to) - first).rem_euclid(360.0);
        let long = if from != to && !(1e-9..=360.0 - 1e-9).contains(&long) {
            360.0
        } else {
            long
        };
        let mut outline = Path::new();
        bow(&mut outline, 0.5, first, first + long);
        let outline = outline.map(|p| Point::new(p.x * width, p.y * height));
        Self {
            filled: false,
            ..Self::new(outline)
        }
        .moved(center[0], center[1])
    }

    /// A part of a disc between two angles in degrees. `width` is how far it goes in from the edge: with `radius` up to the
    /// middle.
    pub fn wedge(center: [f64; 2], radius: f64, from: f64, to: f64, width: f64) -> Self {
        let mut outline = Path::new();
        bow(&mut outline, radius, from, to);
        let hole = radius - width;
        if hole > 0.0 {
            bow(&mut outline, hole, to, from);
        } else {
            outline.0.push(Step::Line(Point::new(0.0, 0.0)));
        }
        outline.0.push(Step::Close);
        Self::new(outline).moved(center[0], center[1])
    }

    /// A ring: an ellipse with these radii and a hole, `width` thick.
    pub fn ring(center: [f64; 2], radii: [f64; 2], width: f64) -> Self {
        let mut outline = Path::new();
        for (part, back) in [(0.0, 1.0), (width, -1.0)] {
            let [a, b] = radii.map(|r| r - part);
            // The hole goes the other way round.
            outline.extend(Path::circle(1.0).map(|p| Point::new(p.x * a, back * p.y * b)));
        }
        Self::new(outline).moved(center[0], center[1])
    }

    /// An arrow from a point, so far across and up, with sizes in the numbers of the axes.
    pub fn dart(from: [f64; 2], by: [f64; 2], sizes: DartSizes) -> Self {
        let far = by[0].hypot(by[1]);
        let long = far + if sizes.head_inside { 0.0 } else { sizes.long };
        let ahead = [(!sizes.head_inside, 1.0), (sizes.head_at_start, 0.5)];
        let tip: f64 = ahead
            .iter()
            .map(|(is, part)| if *is { part * sizes.long } else { 0.0 })
            .sum();
        let side = |up: f64| {
            [
                [tip - sizes.long, up * sizes.head / 2.0],
                [
                    tip - sizes.long * (1.0 - sizes.swept),
                    up * sizes.shaft / 2.0,
                ],
                [tip - long, up * sizes.shaft / 2.0],
            ]
        };
        let mut points = vec![[tip, 0.0]];
        match sizes.half {
            Some(left) => {
                points.extend(side(if left { -1.0 } else { 1.0 }));
                points.push([tip - long, 0.0]);
            }
            None => {
                points.extend(side(-1.0));
                points.extend(side(1.0).into_iter().rev());
            }
        }
        let (cos, sin) = if far > 0.0 {
            (by[0] / far, by[1] / far)
        } else {
            (0.0, 1.0)
        };
        let end = [from[0] + by[0], from[1] + by[1]];
        Self::polygon(
            points
                .into_iter()
                .map(|[x, y]| [end[0] + x * cos - y * sin, end[1] + x * sin + y * cos]),
        )
    }

    fn moved(mut self, x: f64, y: f64) -> Self {
        self.outline = self.outline.translated(x, y);
        self
    }

    /// The same turned about a point, in degrees against the clock.
    pub fn turned(mut self, degrees: f64, [x, y]: [f64; 2]) -> Self {
        let (sin, cos) = degrees.to_radians().sin_cos();
        self.outline = self.outline.map(|p| {
            let (dx, dy) = (p.x - x, p.y - y);
            Point::new(x + dx * cos - dy * sin, y + dx * sin + dy * cos)
        });
        self
    }

    pub fn color(&mut self, color: impl Into<Paint>) -> &mut Self {
        self.color = Some(color.into());
        self
    }

    /// A line around it, this wide in points.
    pub fn edge(&mut self, color: impl Into<Paint>, width: f64) -> &mut Self {
        (self.edge, self.edge_width) = (Some(color.into()), Some(width));
        self
    }

    /// How the line around it is broken.
    pub fn dash(&mut self, dash: Dash) -> &mut Self {
        self.dash = dash;
        self
    }

    pub fn hatch(&mut self, hatch: Hatch) -> &mut Self {
        self.hatch = Some(hatch);
        self
    }

    /// Whether it has an inside.
    pub fn filled(&mut self, filled: bool) -> &mut Self {
        self.filled = filled;
        self
    }

    /// The colour of its inside, and the line around it.
    fn colors(&self, chart: &Chart) -> (Color, Option<Stroke>) {
        // Without an inside there is always a line, or nothing would be seen.
        let clear = matches!(self.color, Some(Paint::Fixed(c)) if c.a == 0);
        let lined = self.edge.is_some() || self.edge_width.is_some() || !self.filled || clear;
        let width = self.edge_width.unwrap_or(1.0);
        let color = match self.edge.or(self.color.filter(|_| !clear)) {
            None if !self.filled || clear => chart.style.ink.fade(self.common.alpha),
            edge => chart.color(edge, &self.common),
        };
        let stroke = Stroke {
            dash: self.dash.lengths(width),
            ..Stroke::solid(color, width)
        };
        let drawn = lined && width > 0.0 && stroke.color.a > 0 && self.dash != Dash::None;
        let fill = chart.area_color(self.color, &self.common);
        let fill = fill.fade(if self.filled { 1.0 } else { 0.0 });
        (fill, drawn.then_some(stroke))
    }
}

/// A part of a circle about the origin, joined to what is there by a line.
fn bow(path: &mut Path, radius: f64, from: f64, to: f64) {
    let (from, to) = (from.to_radians(), to.to_radians());
    let parts = ((to - from).abs() / std::f64::consts::FRAC_PI_2 - 1e-9)
        .ceil()
        .max(1.0);
    let step = (to - from) / parts;
    // The arm of a cubic that is as good as a circle.
    let arm = radius * 4.0 / 3.0 * (step / 4.0).tan();
    let on = |angle: f64, arm: f64| {
        let (sin, cos) = angle.sin_cos();
        Point::new(radius * cos - arm * sin, radius * sin + arm * cos)
    };
    path.0.push(if path.is_empty() {
        Step::Move(on(from, 0.0))
    } else {
        Step::Line(on(from, 0.0))
    });
    for i in 0..parts as usize {
        let (a, b) = (from + i as f64 * step, from + (i + 1) as f64 * step);
        path.0
            .push(Step::Cubic(on(a, arm), on(b, -arm), on(b, 0.0)));
    }
}

impl Axes {
    /// Puts a shape over the numbers of the axes:
    /// `ax.add_patch(Patch::rectangle([1.0, 2.0], 3.0, 1.0)).color(Color::parse("tab:orange")?)`.
    pub fn add_patch(&mut self, patch: Patch) -> &mut Patch {
        self.add(patch)
    }
}

impl Artist for Patch {
    fn common(&self) -> &Common {
        &self.common
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.common
    }

    fn corners(&self) -> Option<Vec<[f64; 2]>> {
        Some(self.outline.flat(FLAT).points())
    }

    fn extent(&self, axis: usize, _: Scope, extent: &mut Extent) {
        let ends = match self.outline.flat(FLAT).bounds() {
            Some(b) if axis == 0 => [b.x, b.right()],
            Some(b) if axis == 1 => [b.y, b.bottom()],
            Some(_) => [0.0; 2],
            None => return,
        };
        ends.into_iter().for_each(|v| extent.add(v));
        extent.margin(0.05);
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let key = self.common.zorder;
        let lost = Point::new(f64::NAN, f64::NAN);
        let place = |p: Point| chart.place([p.x, p.y, 0.0], key).map_or(lost, |p| p.0);
        let path = self.outline.map(place);
        let whole = path
            .bounds()
            .is_some_and(|b| [b.x, b.y, b.w, b.h].iter().all(|v| v.is_finite()));
        if !whole {
            return;
        }
        let corners = self.outline.bounds().map(|b| {
            [
                [b.x, b.y],
                [b.right(), b.y],
                [b.right(), b.bottom()],
                [b.x, b.bottom()],
            ]
        });
        let (fill, edge) = self.colors(chart);
        let clip = chart.clip(corners.into_iter().flatten());
        marks.area(key, &path, fill, edge, self.hatch.as_ref(), clip, chart);
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let (fill, edge) = self.colors(chart);
        chart.sample_area(area, fill, edge, self.hatch.as_ref(), out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Figure;

    fn near(a: Rect, b: [f64; 4]) -> bool {
        [a.x, a.y, a.w, a.h]
            .iter()
            .zip(b)
            .all(|(a, b)| (a - b).abs() < 1e-9)
    }

    #[test]
    fn shapes_are_where_they_should_be() {
        let bounds = |p: Patch| p.outline.bounds().unwrap();
        assert!(near(
            bounds(Patch::rectangle([1.0, 2.0], 3.0, -1.0)),
            [1.0, 1.0, 3.0, 1.0]
        ));
        assert!(near(
            bounds(Patch::circle([5.0, 5.0], 2.0)),
            [3.0, 3.0, 4.0, 4.0]
        ));
        let turned = Patch::rectangle([0.0, 0.0], 2.0, 1.0).turned(90.0, [0.0, 0.0]);
        assert!(near(bounds(turned), [-1.0, 0.0, 1.0, 2.0]));
        assert!(near(
            bounds(Patch::regular([0.0, 0.0], 4, 1.0)),
            [-1.0, -1.0, 2.0, 2.0]
        ));
    }

    #[test]
    fn a_bow_stays_on_its_circle() {
        let wedge = Patch::wedge([0.0, 0.0], 2.0, 30.0, 300.0, 2.0);
        let mut at = Point::new(0.0, 0.0);
        let mut cubics = 0;
        for step in &wedge.outline.0 {
            if let Step::Cubic(a, b, c) = *step {
                cubics += 1;
                let middle =
                    |p: fn(&Point) -> f64| (p(&at) + 3.0 * p(&a) + 3.0 * p(&b) + p(&c)) / 8.0;
                assert!((middle(|p| p.x).hypot(middle(|p| p.y)) - 2.0).abs() < 1e-3);
            }
            if let Step::Move(p) | Step::Line(p) | Step::Cubic(_, _, p) = *step {
                at = p;
            }
        }
        assert_eq!((cubics, at), (3, Point::new(0.0, 0.0)));
    }

    #[test]
    fn a_shape_takes_no_look_from_the_cycle() {
        let mut f = Figure::subplots(1, 1);
        let ax = f.ax(0);
        ax.add_patch(Patch::circle([0.0, 0.0], 1.0))
            .color(Color::hex(0xff0000))
            .edge(Color::hex(0), 2.0);
        assert_eq!(ax.plot([0, 1], [0, 1]).unwrap().common.series, 0);
        let shape = f
            .scene()
            .shapes
            .into_iter()
            .find(|s| s.fill == Some(Color::hex(0xff0000)));
        assert_eq!(shape.unwrap().stroke.unwrap().width, 2.0);
        // Its limits are those of the shape.
        assert!((f.ends()[0][0].0 + 1.1).abs() < 0.01);
    }
}
