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
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            azimuth: -60.0,
            elevation: 30.0,
            distance: 5.0,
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
}

/// The sides of the box of a 3D chart.
const BOX: [f64; 3] = [1.0, 1.0, 0.75];

impl Space {
    /// The place of a point whose coordinates run from 0 to 1 along each axis.
    pub fn place(&self, unit: [f64; 3]) -> Placed {
        let r = self.rect;
        match self.view {
            View::Flat => Placed {
                point: Point::new(r.x + unit[0] * r.w, r.bottom() - unit[1] * r.h),
                depth: 0.0,
            },
            View::Orbit(camera) => {
                let [x, y, z] = [0, 1, 2].map(|i| (unit[i] - 0.5) * BOX[i]);
                let (sa, ca) = camera.azimuth.to_radians().sin_cos();
                let (se, ce) = camera.elevation.to_radians().sin_cos();
                let right = ca * y - sa * x;
                let out = ca * x + sa * y; // towards the camera, along the floor
                let up = ce * z - se * out;
                let near = ce * out + se * z;
                // The ball around the box fills the rectangle, so the size stays while the camera turns.
                let radius = BOX.iter().map(|s| s * s).sum::<f64>().sqrt() / 2.0;
                let distance = camera.distance.max(2.0 * radius);
                let scale = r.w.min(r.h) / 2.0 / radius;
                let zoom = if distance.is_finite() {
                    scale * distance / (distance - near)
                } else {
                    scale
                };
                let middle = Point::new(r.x + r.w / 2.0, r.y + r.h / 2.0);
                Placed {
                    point: Point::new(middle.x + right * zoom, middle.y - up * zoom),
                    depth: -near,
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
        Space {
            view: View::Orbit(Camera {
                azimuth,
                elevation,
                distance,
            }),
            rect: RECT,
        }
    }

    #[test]
    fn a_flat_view_fills_its_rectangle() {
        let flat = Space {
            view: View::Flat,
            rect: RECT,
        };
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
                        (59.9..=160.1).contains(&p.x) && (19.9..=120.1).contains(&p.y),
                        "{p:?}"
                    );
                }
            }
        }
    }
}
