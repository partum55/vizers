//! Where a point of the data is on the page. Artists ask this and nothing else, in two dimensions and in three.

use crate::geom::{Point, Rect};

/// How an axes is looked at.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum View {
    /// `x` to the right and `y` up; `z` is not seen.
    #[default]
    Flat,
    /// From a camera that turns about the middle of the data.
    Orbit(Camera),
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
            View::Flat => Placed {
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

    pub fn is_flat(&self) -> bool {
        self.view == View::Flat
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
