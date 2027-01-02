//! Where a point of the data is on the page. Artists ask this and nothing else, in two dimensions and in three.

use crate::geom::{Path, Point, Rect, Step};

/// How an axes is looked at.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum View {
    /// `x` to the right and `y` up; `z` is not seen.
    #[default]
    Flat,
    /// From a camera that turns about the middle of the data.
    Orbit(Camera),
    /// `x` around a middle, in radians, and `y` away from it.
    Polar(Polar),
}

/// How a polar chart lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Polar {
    /// Where the angle zero is, in radians against the clock from three o'clock.
    pub zero: f64,
    /// Whether angles go with the clock.
    pub clockwise: bool,
    /// The angle in degrees along which the numbers of `y` are written; `None` is where they fit.
    pub numbers_at: Option<f64>,
    /// The value of `y` in the middle; `None` is the least that is shown. With less there is a hole in the middle.
    pub origin: Option<f64>,
}

impl Default for Polar {
    fn default() -> Self {
        Self {
            zero: 0.0,
            clockwise: false,
            numbers_at: None,
            origin: None,
        }
    }
}

impl Polar {
    /// Zero on top and angles with the clock, as on a compass.
    pub fn compass(&mut self) -> &mut Self {
        (self.zero, self.clockwise) = (std::f64::consts::FRAC_PI_2, true);
        self
    }
}

/// The part of a circle that a polar chart fills, on the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Disc {
    pub center: Point,
    pub radius: f64,
    /// The radius of the hole, as a part of `radius`.
    pub hole: f64,
    /// Where `x` begins, in radians against the clock from three o'clock, and how far it goes: less than zero with the clock.
    pub start: f64,
    pub sweep: f64,
}

impl Disc {
    /// At a part of the sweep, and of the way from the hole to the edge.
    pub fn at(&self, turn: f64, out: f64) -> Point {
        let r = self.radius * (self.hole + out * (1.0 - self.hole));
        let (sin, cos) = self.angle(turn).sin_cos();
        Point::new(self.center.x + r * cos, self.center.y - r * sin)
    }

    pub fn angle(&self, turn: f64) -> f64 {
        self.start + turn * self.sweep
    }

    /// Whether it goes all the way round.
    pub fn is_whole(&self) -> bool {
        self.sweep.abs() > std::f64::consts::TAU - 1e-6
    }

    /// The box around it if the radius is 1 and the middle is at zero: left, top, right and bottom, `y` down.
    fn bounds(&self) -> [f64; 4] {
        let unit = Self {
            center: Point::new(0.0, 0.0),
            radius: 1.0,
            ..*self
        };
        let mut b = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        let mut add = |p: Point| {
            b = [b[0].min(p.x), b[1].min(p.y), b[2].max(p.x), b[3].max(p.y)];
        };
        for turn in [0.0, 1.0] {
            add(unit.at(turn, 0.0));
            add(unit.at(turn, 1.0));
        }
        let (from, to) = (self.angle(0.0), self.angle(1.0));
        let quarter = std::f64::consts::FRAC_PI_2;
        let first = (from.min(to) / quarter).ceil() as i64;
        let last = (from.max(to) / quarter).floor() as i64;
        for k in first..=last.min(first + 4) {
            let (sin, cos) = (k as f64 * quarter).sin_cos();
            add(Point::new(cos, -sin));
        }
        b
    }

    /// How high it is for its width.
    pub fn aspect(&self) -> f64 {
        let [l, t, r, b] = self.bounds();
        (b - t) / (r - l)
    }

    /// As large as fits into a rectangle.
    fn fill(&mut self, rect: Rect) {
        let [l, t, r, b] = self.bounds();
        self.radius = (rect.w / (r - l)).min(rect.h / (b - t));
        self.center = Point::new(
            rect.x + rect.w / 2.0 - (l + r) / 2.0 * self.radius,
            rect.y + rect.h / 2.0 - (t + b) / 2.0 * self.radius,
        );
    }

    /// A line around it.
    pub fn outline(&self) -> Path {
        let mut path = self.arc(0.0, 1.0, 1.0);
        if self.is_whole() {
            path.0.push(Step::Close);
            if self.hole > 0.0 {
                // The other way round, so that it is cut out.
                path.extend(self.arc(1.0, 0.0, 0.0));
                path.0.push(Step::Close);
            }
            return path;
        }
        path.join(self.arc(1.0, 0.0, 0.0));
        path.0.push(Step::Close);
        path
    }

    /// A part of a circle from one part of the sweep to another.
    pub fn arc(&self, from: f64, to: f64, out: f64) -> Path {
        let r = self.radius * (self.hole + out * (1.0 - self.hole));
        let (a, b) = (self.angle(from), self.angle(to));
        let n = ((b - a).abs() / std::f64::consts::FRAC_PI_4)
            .ceil()
            .max(1.0) as usize;
        let step = (b - a) / n as f64;
        // How long the arms of a cubic are that is this part of a circle.
        let arm = 4.0 / 3.0 * (step / 4.0).tan() * r;
        let at = |angle: f64, along: f64| {
            let (sin, cos) = angle.sin_cos();
            Point::new(
                self.center.x + r * cos - along * sin,
                self.center.y - r * sin - along * cos,
            )
        };
        let mut path = Path(vec![Step::Move(at(a, 0.0))]);
        for i in 0..n {
            let (s, e) = (a + i as f64 * step, a + (i + 1) as f64 * step);
            path.0
                .push(Step::Cubic(at(s, arm), at(e, -arm), at(e, 0.0)));
        }
        path
    }
}

/// Where the camera of a 3D chart stands, with the angles of matplotlib's `view_init`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// Degrees about the `z` axis.
    pub azimuth: f64,
    /// Degrees above the floor.
    pub elevation: f64,
    /// How far the camera is, in sizes of the data: near ones see more perspective. Infinity for none.
    pub distance: f64,
    /// How long the sides of the box are beside each other, along `x`, `y` and `z`.
    pub sides: [f64; 3],
    /// Degrees that the camera is tilted to its side: the picture turns against the clock.
    pub roll: f64,
    /// How large the box is beside the room that there is for it.
    pub zoom: f64,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            azimuth: -60.0,
            elevation: 30.0,
            distance: 5.0,
            sides: [1.0, 1.0, 0.75],
            roll: 0.0,
            zoom: 1.0,
        }
    }
}

/// A place on the page, and how near it is: what has the greater depth is behind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub point: Point,
    pub depth: f64,
}

/// The view of an axes, with its place on the page.
#[derive(Clone, Copy, Debug)]
pub struct Space {
    pub view: View,
    pub rect: Rect,
    /// Points on the page for one unit of the box, and how far the middle of the box is above that of the rectangle.
    scale: f64,
    rise: f64,
    /// Where a polar chart is.
    pub disc: Option<Disc>,
}

/// The sides of the box, made so long that the longest is 1, and the distance that the camera really has.
fn measures(camera: &Camera) -> ([f64; 3], f64) {
    let longest = camera.sides.iter().copied().fold(0.0, f64::max);
    let sides = camera
        .sides
        .map(|s| if longest > 0.0 { s / longest } else { 1.0 });
    let radius = sides.iter().map(|s| s * s).sum::<f64>().sqrt() / 2.0;
    (sides, camera.distance.max(2.0 * radius))
}

impl Camera {
    /// A point of the box, from 0 to 1 along each axis, as it is seen: to the right, up, and its depth.
    ///
    /// The depth of a perspective is the one that keeps planes flat: over a face it changes evenly along the page, as `x` and
    /// `y` do. The plain distance to the camera does not.
    fn see(&self, unit: [f64; 3]) -> [f64; 3] {
        let (sides, distance) = measures(self);
        let [x, y, z] = [0, 1, 2].map(|i| (unit[i] - 0.5) * sides[i]);
        let (sa, ca) = self.azimuth.to_radians().sin_cos();
        let (se, ce) = self.elevation.to_radians().sin_cos();
        let right = ca * y - sa * x;
        let out = ca * x + sa * y; // towards the camera, along the floor
        let up = ce * z - se * out;
        let near = ce * out + se * z;
        let closer = if distance.is_finite() {
            distance / (distance - near)
        } else {
            1.0
        };
        let (sr, cr) = self.roll.to_radians().sin_cos();
        let (right, up) = (cr * right - sr * up, sr * right + cr * up);
        [right * closer, up * closer, -near * closer]
    }
}

impl Space {
    pub fn new(view: View, rect: Rect) -> Self {
        let (mut scale, mut rise) = (1.0, 0.0);
        if let View::Orbit(camera) = view {
            // As large as fits from every side at this height, so the size stays while the chart turns.
            let (mut wide, mut low, mut high) = (0.0_f64, f64::INFINITY, f64::NEG_INFINITY);
            for turn in 0..48 {
                let camera = Camera {
                    azimuth: f64::from(turn) * 7.5,
                    ..camera
                };
                for corner in 0..8 {
                    let [x, y, _] = camera.see([0, 1, 2].map(|i| f64::from(corner >> i & 1)));
                    wide = wide.max(x.abs());
                    low = low.min(y);
                    high = high.max(y);
                }
            }
            // The widest turn can be between two of those.
            wide *= 1.003;
            scale = (rect.w / 2.0 / wide).min(rect.h / (high - low)) * camera.zoom;
            rise = -(high + low) / 2.0 * scale;
        }
        Self {
            view,
            rect,
            scale,
            rise,
            disc: None,
        }
    }

    /// The same for a chart whose angles go from `ends.0` to `ends.1`, and with a hole that is this part of it.
    pub fn round(polar: Polar, rect: Rect, ends: (f64, f64), hole: f64) -> Self {
        let way = if polar.clockwise { -1.0 } else { 1.0 };
        let mut disc = Disc {
            center: Point::default(),
            radius: 1.0,
            hole,
            start: polar.zero + way * ends.0,
            sweep: way * (ends.1 - ends.0),
        };
        disc.fill(rect);
        Self {
            disc: Some(disc),
            ..Self::new(View::Polar(polar), rect)
        }
    }

    /// The same chart seen from another side.
    pub(crate) fn turned(self, azimuth: f64) -> Self {
        let View::Orbit(camera) = self.view else {
            return self;
        };
        Self {
            view: View::Orbit(Camera { azimuth, ..camera }),
            ..self
        }
    }

    /// The place of a point whose coordinates run from 0 to 1 along each axis.
    pub fn place(&self, unit: [f64; 3]) -> Placed {
        let r = self.rect;
        match self.view {
            View::Polar(_) if self.disc.is_some() => Placed {
                // Nothing is nearer than the middle.
                point: self.disc.map_or(Point::default(), |d| {
                    let middle = if d.hole < 1.0 {
                        -d.hole / (1.0 - d.hole)
                    } else {
                        0.0
                    };
                    d.at(unit[0], unit[1].max(middle))
                }),
                depth: 0.0,
            },
            View::Flat | View::Polar(_) => Placed {
                point: Point::new(r.x + unit[0] * r.w, r.bottom() - unit[1] * r.h),
                depth: 0.0,
            },
            View::Orbit(camera) => {
                let [right, up, depth] = camera.see(unit);
                Placed {
                    point: Point::new(
                        r.x + r.w / 2.0 + right * self.scale,
                        r.y + r.h / 2.0 - up * self.scale - self.rise,
                    ),
                    depth: depth * self.scale,
                }
            }
        }
    }

    /// Which part of a flat or a round chart a point of the page is. In space there is no one answer.
    pub fn unit_at(&self, p: Point) -> Option<[f64; 2]> {
        let r = self.rect;
        if let Some(d) = self.disc {
            let (dx, dy) = (p.x - d.center.x, d.center.y - p.y);
            // The first turn that the chart has.
            let turn = (dy.atan2(dx) - d.start) * d.sweep.signum();
            let turn = turn.rem_euclid(std::f64::consts::TAU) / d.sweep.abs();
            let out = (dx.hypot(dy) / d.radius - d.hole) / (1.0 - d.hole);
            return Some([turn, out]);
        }
        self.is_flat()
            .then(|| [(p.x - r.x) / r.w, (r.bottom() - p.y) / r.h])
    }

    /// Whether it lies on the page, and not in space.
    pub fn is_flat(&self) -> bool {
        !matches!(self.view, View::Orbit(_))
    }

    /// Whether `x` goes around a middle.
    pub fn is_round(&self) -> bool {
        self.disc.is_some()
    }

    /// For each axis, the end (0 or 1) of the wall across it that is behind the data.
    pub fn back_walls(&self) -> [f64; 3] {
        [0, 1, 2].map(|i| {
            let mut ends = [[0.5; 3]; 2];
            ends[1][i] = 1.0;
            ends[0][i] = 0.0;
            if self.place(ends[1]).depth > self.place(ends[0]).depth {
                1.0
            } else {
                0.0
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECT: Rect = Rect::new(10.0, 20.0, 200.0, 100.0);

    fn orbit(azimuth: f64, elevation: f64, distance: f64) -> Space {
        Space::new(
            View::Orbit(Camera {
                azimuth,
                elevation,
                distance,
                ..Camera::default()
            }),
            RECT,
        )
    }

    #[test]
    fn a_flat_view_fills_its_rectangle() {
        let flat = Space::new(View::Flat, RECT);
        assert_eq!(flat.place([0.0, 0.0, 0.7]).point, Point::new(10.0, 120.0));
        assert_eq!(flat.place([1.0, 1.0, 0.0]).point, Point::new(210.0, 20.0));
    }

    #[test]
    fn the_camera_sees_what_is_in_front() {
        // From the end of the x axis, level with the floor: y goes right, z up, and a large x is near.
        let s = orbit(0.0, 0.0, f64::INFINITY);
        let middle = s.place([0.5; 3]);
        assert!((middle.point.x - 110.0).abs() < 1e-9 && (middle.point.y - 70.0).abs() < 1e-9);
        assert!(s.place([0.5, 0.9, 0.5]).point.x > middle.point.x);
        assert!(s.place([0.5, 0.5, 0.9]).point.y < middle.point.y);
        assert!(s.place([0.9, 0.5, 0.5]).depth < middle.depth);
        // From above, z is what comes near.
        assert!(orbit(0.0, 90.0, 5.0).place([0.5, 0.5, 1.0]).depth < middle.depth);
    }

    #[test]
    fn a_tilted_camera_turns_the_picture() {
        let at = |roll: f64| {
            let camera = Camera {
                roll,
                ..Camera::default()
            };
            let p = Space::new(View::Orbit(camera), RECT)
                .place([0.9, 0.2, 0.7])
                .point;
            (p.x - 110.0, p.y - 70.0)
        };
        // A quarter of a turn: what was at the right is above.
        let camera = Space::new(View::Orbit(Camera::default()), RECT);
        let (level, up) = (at(0.0), at(90.0));
        assert!(level.0.signum() == -up.1.signum(), "{level:?} {up:?}");
        assert!(camera.scale > 0.0 && at(360.0).0 - level.0 < 1e-9);
    }

    #[test]
    fn perspective_makes_near_things_large() {
        let wide = |x: f64| {
            let s = orbit(0.0, 0.0, 3.0);
            s.place([x, 1.0, 0.5]).point.x - s.place([x, 0.0, 0.5]).point.x
        };
        assert!(wide(1.0) > 1.2 * wide(0.0));
    }

    #[test]
    fn the_box_stays_inside_from_everywhere() {
        for azimuth in (0..360).step_by(15) {
            for elevation in [-90, -30, 0, 45, 90] {
                let s = orbit(azimuth.into(), elevation.into(), f64::INFINITY);
                for corner in 0..8 {
                    let p = s.place([0, 1, 2].map(|i| f64::from(corner >> i & 1))).point;
                    assert!(
                        (9.9..=210.1).contains(&p.x) && (19.9..=120.1).contains(&p.y),
                        "{p:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_place_leads_back_to_its_part_of_the_chart() {
        let round = Space::round(Polar::default(), RECT, (0.0, std::f64::consts::TAU), 0.2);
        for space in [Space::new(View::Flat, RECT), round] {
            let back = space.unit_at(space.place([0.3, 0.8, 0.0]).point).unwrap();
            assert!((back[0] - 0.3).abs() < 1e-9 && (back[1] - 0.8).abs() < 1e-9);
        }
        assert_eq!(orbit(0.0, 0.0, 5.0).unit_at(Point::default()), None);
    }

    #[test]
    fn depth_keeps_planes_flat() {
        // The middle of two corners on the page is not their middle in space, but it has the middle of their depths.
        let s = orbit(-50.0, 25.0, 2.0);
        let at = |t: f64| s.place([t, 1.0 - t, t]);
        let (a, b) = (at(0.0), at(1.0));
        for t in [0.2, 0.5, 0.9] {
            let p = at(t);
            let part = (p.point.x - a.point.x) / (b.point.x - a.point.x);
            assert!((a.depth + (b.depth - a.depth) * part - p.depth).abs() < 1e-9);
        }
    }
}
