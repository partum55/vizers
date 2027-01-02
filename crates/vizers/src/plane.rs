//! Charts whose grid is not one of straight lines: what their numbers go through on the way to the page.

use std::f64::consts::{FRAC_PI_2, PI, SQRT_2};

use crate::geom::Rect;
use crate::layout::Limits;
use crate::transform::{Affine, Route, Stage, Transform, Warp2};

/// A [`Transform`] as a function from the plane to the plane, and the one that undoes it. What has no place is not a number.
#[derive(Clone, Debug)]
pub(crate) struct Plane<'a> {
    there: Route<'a>,
    back: Route<'a>,
}

impl<'a> Plane<'a> {
    fn of(transform: &Transform, stage: &Stage<'a>, own: Option<usize>) -> Self {
        let there = stage.route(transform, own, &|_, _| None);
        Self {
            back: there.clone().back(),
            there,
        }
    }

    /// For a chart with these limits.
    pub fn new(transform: &Transform, limits: &'a Limits) -> Self {
        let stage = Stage::of_one(limits, Rect::new(0.0, 0.0, 1.0, 1.0));
        Self::of(transform, &stage, Some(limits.chart))
    }

    /// For one that does not ask where a chart is.
    pub fn free(transform: &Transform) -> Plane<'static> {
        let stage = Stage {
            page: Rect::new(0.0, 0.0, 1.0, 1.0),
            dpi: 72.0,
            charts: Vec::new(),
            bends: Vec::new(),
            panels: Vec::new(),
            only: None,
        };
        Plane::of(transform, &stage, None)
    }

    /// The other way round.
    pub fn inverted(&self) -> Self {
        Self {
            there: self.back.clone(),
            back: self.there.clone(),
        }
    }

    /// Where a point goes.
    pub fn at(&self, point: [f64; 2]) -> [f64; 2] {
        self.there.apply(point)
    }

    /// Where many go.
    pub fn all(&self, points: &mut Vec<[f64; 2]>) {
        self.there.apply_all(points);
    }

    /// The line from one point to another as it is seen there, by `steps` parts.
    pub fn line(&self, from: [f64; 2], to: [f64; 2], steps: usize) -> Vec<[f64; 2]> {
        let steps = steps.max(1);
        let at = |i: usize| {
            let t = i as f64 / steps as f64;
            [0, 1].map(|k| from[k] + t * (to[k] - from[k]))
        };
        let mut all: Vec<[f64; 2]> = (0..=steps).map(at).collect();
        self.all(&mut all);
        all
    }
}

/// A chart of the whole earth, with longitudes from -π to π as `x` and latitudes from -π/2 to π/2 as `y`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Globe {
    /// Distances along the equator and along the meridian in the middle are true.
    Aitoff,
    /// Areas are true, with curved parallels.
    Hammer,
    /// Areas are true, seen from above this longitude and latitude, in radians.
    Lambert(f64, f64),
    /// Areas are true, with straight parallels.
    Mollweide,
}

/// Functions of one point as a transform.
fn bend(
    there: impl Fn([f64; 2]) -> [f64; 2] + Send + Sync + 'static,
    back: impl Fn([f64; 2]) -> [f64; 2] + Send + Sync + 'static,
) -> Transform {
    let there = move |all: &[[f64; 2]]| all.iter().map(|p| there(*p)).collect();
    let back = move |all: &[[f64; 2]]| all.iter().map(|p| back(*p)).collect();
    Transform::Custom(Warp2::new(there).back(back))
}

impl Transform {
    /// An angle in radians and a distance from the middle become `x` and `y`.
    pub fn polar() -> Self {
        bend(
            |[angle, r]| [r * angle.cos(), r * angle.sin()],
            |[x, y]| [y.atan2(x).rem_euclid(2.0 * PI), x.hypot(y)],
        )
    }
}

impl Globe {
    /// From longitudes and latitudes to the map, whose sides are [`half`](Self::half) from its middle.
    pub fn transform(self) -> Transform {
        match self {
            Self::Aitoff => bend(aitoff, unmap(aitoff, [FRAC_PI_2, FRAC_PI_2])),
            Self::Hammer => bend(
                |[lon, lat]| {
                    let alpha = (1.0 + lat.cos() * (lon / 2.0).cos()).sqrt();
                    let x = 2.0 * SQRT_2 * lat.cos() * (lon / 2.0).sin() / alpha;
                    [x, SQRT_2 * lat.sin() / alpha]
                },
                |[x, y]| {
                    let z = (1.0 - (x / 4.0).powi(2) - (y / 2.0).powi(2)).sqrt();
                    let lon = 2.0 * (z * x).atan2(2.0 * (2.0 * z * z - 1.0));
                    [lon, (y * z).asin()]
                },
            ),
            Self::Lambert(lon0, lat0) => bend(
                move |[lon, lat]| {
                    let (sin, cos) = lat.sin_cos();
                    let (sin0, cos0) = lat0.sin_cos();
                    let (sl, cl) = (lon - lon0).sin_cos();
                    let inner = 1.0 + sin0 * sin + cos0 * cos * cl;
                    // The point at the back is the whole edge.
                    let k = (2.0 / inner.max(1e-15)).sqrt();
                    [k * cos * sl, k * (cos0 * sin - sin0 * cos * cl)]
                },
                move |[x, y]| {
                    let p = x.hypot(y).max(1e-9);
                    let c = 2.0 * (0.5 * p).asin();
                    let ((sc, cc), (sin0, cos0)) = (c.sin_cos(), lat0.sin_cos());
                    let lat = (cc * sin0 + y * sc * cos0 / p).asin();
                    let lon = lon0 + (x * sc).atan2(p * cos0 * cc - y * sin0 * sc);
                    [lon, lat]
                },
            ),
            Self::Mollweide => bend(
                |[lon, lat]| {
                    let aux = mollweide_angle(lat);
                    [2.0 * SQRT_2 / PI * lon * aux.cos(), SQRT_2 * aux.sin()]
                },
                |[x, y]| {
                    let theta = (y / SQRT_2).asin();
                    let lon = PI / (2.0 * SQRT_2) * x / theta.cos();
                    [lon, ((2.0 * theta + (2.0 * theta).sin()) / PI).asin()]
                },
            ),
        }
    }

    /// How far its right end and its top are from the middle.
    pub fn half(self) -> [f64; 2] {
        match self {
            Self::Aitoff => [FRAC_PI_2, FRAC_PI_2],
            Self::Hammer | Self::Mollweide => [2.0 * SQRT_2, SQRT_2],
            Self::Lambert(..) => [2.0, 2.0],
        }
    }

    /// How high a map is for its width.
    pub fn aspect(self) -> f64 {
        match self {
            Self::Lambert(..) => 1.0,
            _ => 0.5,
        }
    }
}

fn aitoff([lon, lat]: [f64; 2]) -> [f64; 2] {
    let alpha = (lat.cos() * (lon / 2.0).cos()).acos();
    let sinc = if alpha == 0.0 {
        1.0
    } else {
        alpha.sin() / alpha
    };
    [lat.cos() * (lon / 2.0).sin() / sinc, lat.sin() / sinc]
}

/// The way back of a map of the earth that has no formula for it, by steps of Newton from the place on a plain map.
fn unmap(
    there: fn([f64; 2]) -> [f64; 2],
    half: [f64; 2],
) -> impl Fn([f64; 2]) -> [f64; 2] + Send + Sync {
    move |[x, y]| {
        if (x / half[0]).hypot(y / half[1]) > 1.0 + 1e-9 {
            return [f64::NAN; 2];
        }
        let mut at = [x / half[0] * PI, y / half[1] * FRAC_PI_2];
        for _ in 0..50 {
            let [u, v] = there(at);
            let (du, dv) = (x - u, y - v);
            if du.hypot(dv) < 1e-12 {
                break;
            }
            let e = 1e-6;
            let (a, b) = (there([at[0] + e, at[1]]), there([at[0], at[1] + e]));
            let (ax, ay) = ((a[0] - u) / e, (a[1] - v) / e);
            let (bx, by) = ((b[0] - u) / e, (b[1] - v) / e);
            let area = ax * by - ay * bx;
            if area.abs() < 1e-12 {
                break;
            }
            at[0] = (at[0] + (by * du - bx * dv) / area).clamp(-PI, PI);
            at[1] = (at[1] + (ax * dv - ay * du) / area).clamp(-FRAC_PI_2, FRAC_PI_2);
        }
        at
    }
}

/// The angle that the map of Mollweide has for a latitude: that with `2 t + sin 2 t = π sin(latitude)`.
fn mollweide_angle(lat: f64) -> f64 {
    let near = FRAC_PI_2 - lat.abs();
    if near < 1e-3 {
        // Near a pole the steps below are slow.
        let t = 0.5 * (3.0 * PI * near * near).cbrt();
        return (FRAC_PI_2 - t).copysign(lat);
    }
    let goal = PI * lat.sin();
    let mut aux = 2.0 * lat;
    for _ in 0..100 {
        let step = (goal - aux - aux.sin()) / (1.0 + aux.cos());
        aux += step;
        if step.abs() < 1e-12 {
            break;
        }
    }
    aux / 2.0
}

/// Where the lines of a grid that come together begin and end.
#[derive(Clone, Debug, PartialEq)]
pub enum GridEnds {
    /// At these values of the other axis.
    At(f64, f64),
    /// Where 0 and 1 of this transform come to along the other axis. It can be changed later.
    Of(Transform),
}

impl GridEnds {
    pub(crate) fn find(&self) -> (f64, f64) {
        match self {
            Self::At(from, to) => (*from, *to),
            Self::Of(transform) => {
                let plane = Plane::free(transform);
                (plane.at([0.0, 0.0])[1], plane.at([0.0, 1.0])[1])
            }
        }
    }
}

/// A chart whose `x` and `y` go through a function of the plane, and not each along its side of a rectangle.
#[derive(Clone, Debug, PartialEq)]
pub struct Projection {
    /// From the numbers of the axes to the picture.
    pub through: Transform,
    /// The part of the picture that the chart shows: where `x` begins and ends, and then `y`.
    pub bounds: [f64; 4],
    /// The line around it, in the picture. Without one it is the whole rectangle.
    pub outline: Option<Vec<[f64; 2]>>,
    /// How far the lines of the grid of `x` go: near the poles there are too many.
    pub grid_ends: Option<GridEnds>,
    /// The value of the other axis where the numbers of each are written, in the chart. `None` is beside it. Only a chart with a line
    /// around it has them inside.
    pub numbers_at: [Option<f64>; 2],
    /// Whether its numbers are angles in radians, which are written in degrees.
    pub angles: bool,
}

impl Projection {
    /// A map of the whole earth.
    pub fn globe(globe: Globe) -> Self {
        let [x, y] = globe.half();
        let round = (0..=180).map(|i| {
            let (sin, cos) = f64::from(i * 2).to_radians().sin_cos();
            [x * cos, y * sin]
        });
        let cap = 75_f64.to_radians();
        Self {
            through: globe.transform(),
            bounds: [-x, x, -y, y],
            outline: Some(round.collect()),
            grid_ends: Some(GridEnds::At(-cap, cap)),
            numbers_at: match globe {
                Globe::Lambert(lon, lat) => [Some(lat), Some(lon)],
                _ => [Some(0.0), None],
            },
            angles: true,
        }
    }

    /// From the numbers of the axes to the page.
    pub(crate) fn to_page(&self) -> Transform {
        let [x0, x1, y0, y1] = self.bounds;
        let parts = Affine::SAME.translate(-x0, -y0);
        let parts = parts.scale(1.0 / (x1 - x0), 1.0 / (y1 - y0));
        (self.through.shared().then(parts.into())).then(Transform::axes())
    }

    /// How high the picture is, in widths of it.
    pub(crate) fn shape(&self) -> f64 {
        let [x0, x1, y0, y1] = self.bounds;
        ((y1 - y0) / (x1 - x0)).abs()
    }

    /// Where a point of the picture is in the chart, from 0 to 1 from the left and from below.
    pub fn unit(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let [x0, x1, y0, y1] = self.bounds;
        [(x - x0) / (x1 - x0), (y - y0) / (y1 - y0)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: [f64; 2], b: [f64; 2], most: f64) -> bool {
        (a[0] - b[0]).hypot(a[1] - b[1]) < most
    }

    fn at(globe: Globe, p: [f64; 2]) -> [f64; 2] {
        Plane::free(&globe.transform()).at(p)
    }

    #[test]
    fn maps_know_the_way_back() {
        let globes = [
            Globe::Aitoff,
            Globe::Hammer,
            Globe::Lambert(0.0, 0.0),
            Globe::Lambert(0.5, 0.3),
            Globe::Mollweide,
        ];
        for globe in globes {
            let (plane, half) = (Plane::free(&globe.transform()), globe.half());
            for lon in [-2.5, -1.0, 0.0, 0.4, 2.0, 3.0] {
                for lat in [-1.3, -0.5, 0.0, 0.7, 1.2] {
                    let p = plane.at([lon, lat]);
                    let inside = (p[0] / half[0]).hypot(p[1] / half[1]);
                    assert!(inside < 1.0 + 1e-9, "{globe:?} {lon} {lat} {p:?}");
                    let back = plane.inverted().at(p);
                    assert!(
                        near(back, [lon, lat], 1e-4),
                        "{globe:?} {lon} {lat} {back:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn known_places_of_the_maps() {
        // As matplotlib has them.
        assert!(near(
            at(Globe::Hammer, [PI, 0.0]),
            [2.0 * SQRT_2, 0.0],
            1e-9
        ));
        assert!(near(
            at(Globe::Aitoff, [1.0, 0.5]),
            [0.456_259_62, 0.519_905_07],
            1e-8
        ));
        assert!(near(
            at(Globe::Hammer, [1.0, 0.5]),
            [0.894_435_37, 0.509_601_84],
            1e-8
        ));
        assert!(near(
            at(Globe::Mollweide, [1.0, 0.5]),
            [0.830_401_35, 0.546_409_28],
            1e-3
        ));
        assert!(near(
            at(Globe::Lambert(0.5, 0.3), [1.0, 0.5]),
            [0.434_252_05, 0.237_819_88],
            1e-8
        ));
        assert!(near(
            at(Globe::Mollweide, [PI, 0.0]),
            [2.0 * SQRT_2, 0.0],
            1e-9
        ));
        assert!(near(
            at(Globe::Mollweide, [0.0, FRAC_PI_2]),
            [0.0, SQRT_2],
            1e-9
        ));
    }

    #[test]
    fn one_after_another() {
        let degrees = Transform::from(Affine::SAME.scale(PI / 180.0, 1.0));
        let both = Plane::free(&degrees.then(Transform::polar()));
        assert!(near(both.at([90.0, 2.0]), [0.0, 2.0], 1e-9));
        assert!(near(both.inverted().at([0.0, 2.0]), [90.0, 2.0], 1e-9));
        assert_eq!(both.line([0.0, 1.0], [90.0, 1.0], 2).len(), 3);
    }
}
