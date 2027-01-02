//! Boxes around something: with round corners, as a circle, as a sign that points somewhere, or with teeth.

use std::fmt;
use std::sync::Arc;

use crate::arrow::options;
use crate::error::{Error, Result};
use crate::geom::{Path, Point, Rect, Step};

/// A box around something. Its lengths are parts of a size that comes with what is in it, such as that of letters.
#[derive(Clone, Debug, PartialEq)]
pub struct Surround {
    pub shape: SurroundShape,
    /// Between what is in it and its line.
    pub pad: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SurroundShape {
    /// Straight sides, and corners with this radius.
    Box(f64),
    /// Sides that bend out by this much.
    Bent(f64),
    Circle,
    Ellipse,
    /// A sign that points to the left, to the right, or to both sides.
    Sign {
        left: bool,
        right: bool,
        /// How wide its head is, as a part of the box.
        head: f64,
        /// At the tip, in degrees. What is over 180 or under 0 points backwards.
        angle: f64,
    },
    /// Sides with teeth this long, sharp or round.
    Teeth {
        size: f64,
        round: bool,
    },
    Own(Outline),
}

/// A shape of your own: the line around a rectangle, for a size. The upper side of the rectangle has the greater `y`.
#[derive(Clone)]
pub struct Outline(Arc<Draw>);

type Draw = dyn Fn(Rect, f64) -> Path + Send + Sync;

impl Outline {
    pub fn new(draw: impl Fn(Rect, f64) -> Path + Send + Sync + 'static) -> Self {
        Self(Arc::new(draw))
    }
}

impl fmt::Debug for Outline {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Outline")
    }
}

impl PartialEq for Outline {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Default for Surround {
    fn default() -> Self {
        Self {
            shape: SurroundShape::Box(0.3),
            pad: 0.4,
        }
    }
}

/// What a curve with two arms of this part of a corner needs to be nearly a part of a circle.
const ARM: f64 = 0.552_284_75;

impl Surround {
    /// One of matplotlib's styles of boxes, such as `round,pad=0.3`, `square`, `circle`, `rarrow` or `sawtooth,tooth_size=0.2`.
    pub fn parse(text: &str) -> Result<Self> {
        let name = text.split(',').next().unwrap_or_default().trim();
        let keys: &[&str] = match name {
            "round" | "round4" => &["pad", "rounding_size"],
            "sawtooth" | "roundtooth" => &["pad", "tooth_size"],
            "larrow" | "rarrow" | "darrow" => &["pad", "head_width", "head_angle"],
            _ => &["pad"],
        };
        let (_, found) = options(text, keys)?;
        let pad = found[0].unwrap_or(0.3);
        let second = found.get(1).copied().flatten();
        let shape = match name {
            "square" => SurroundShape::Box(0.0),
            "round" => SurroundShape::Box(second.filter(|v| *v != 0.0).unwrap_or(pad)),
            "round4" => SurroundShape::Bent(second.filter(|v| *v != 0.0).unwrap_or(pad / 2.0)),
            "circle" => SurroundShape::Circle,
            "ellipse" => SurroundShape::Ellipse,
            "larrow" | "rarrow" | "darrow" => {
                let (head, angle) = (second.unwrap_or(1.5), found[2].unwrap_or(90.0));
                if head < 0.0 || angle % 360.0 == 0.0 {
                    return Err(Error::value("a sign has a head with a width and an angle"));
                }
                SurroundShape::Sign {
                    left: name != "rarrow",
                    right: name != "larrow",
                    head,
                    angle,
                }
            }
            "sawtooth" | "roundtooth" => {
                let size = second.unwrap_or(pad / 2.0);
                if size <= 0.0 {
                    return Err(Error::value("teeth are longer than nothing"));
                }
                SurroundShape::Teeth {
                    size,
                    round: name == "roundtooth",
                }
            }
            _ => {
                return Err(Error::value(format!(
                    "{name:?} is not a box of vizers: take 'round', 'round4', 'square', 'circle', 'ellipse', 'larrow', 'rarrow', \
                     'darrow', 'sawtooth' or 'roundtooth'"
                )));
            }
        };
        Ok(Self { shape, pad })
    }

    /// The line around a rectangle, for letters of a size or what is like it. `down` says that `y` counts downwards.
    pub fn outline(&self, inner: Rect, size: f64, down: bool) -> Path {
        let pad = self.pad * size;
        let r = Rect::new(
            inner.x - pad,
            inner.y - pad,
            inner.w + 2.0 * pad,
            inner.h + 2.0 * pad,
        );
        let middle = Point::new(r.x + r.w / 2.0, r.y + r.h / 2.0);
        match &self.shape {
            SurroundShape::Box(radius) => rounded(r, radius * size),
            SurroundShape::Bent(by) => bent(r, by * size),
            SurroundShape::Circle => {
                Path::circle(r.w.max(r.h) / 2.0).translated(middle.x, middle.y)
            }
            SurroundShape::Ellipse => {
                let part = std::f64::consts::FRAC_1_SQRT_2;
                Path::circle(1.0)
                    .map(|p| Point::new(middle.x + p.x * r.w * part, middle.y + p.y * r.h * part))
            }
            SurroundShape::Sign {
                left,
                right,
                head,
                angle,
            } => sign(r, [*left, *right], *head, *angle),
            SurroundShape::Teeth { size: long, round } => teeth(r, long * size, *round),
            SurroundShape::Own(Outline(draw)) if down => {
                let up = Rect::new(inner.x, -inner.bottom(), inner.w, inner.h);
                draw(up, size).map(|p| Point::new(p.x, -p.y))
            }
            SurroundShape::Own(Outline(draw)) => draw(inner, size),
        }
    }
}

/// A box with round corners.
pub(crate) fn rounded(r: Rect, radius: f64) -> Path {
    let radius = radius.min(r.w / 2.0).min(r.h / 2.0);
    if radius <= 0.0 {
        return Path::rect(r);
    }
    let k = radius * (1.0 - ARM);
    let p = Point::new;
    let (x0, y0, x1, y1) = (r.x, r.y, r.right(), r.bottom());
    Path(vec![
        Step::Move(p(x0 + radius, y0)),
        Step::Line(p(x1 - radius, y0)),
        Step::Cubic(p(x1 - k, y0), p(x1, y0 + k), p(x1, y0 + radius)),
        Step::Line(p(x1, y1 - radius)),
        Step::Cubic(p(x1, y1 - k), p(x1 - k, y1), p(x1 - radius, y1)),
        Step::Line(p(x0 + radius, y1)),
        Step::Cubic(p(x0 + k, y1), p(x0, y1 - k), p(x0, y1 - radius)),
        Step::Line(p(x0, y0 + radius)),
        Step::Cubic(p(x0, y0 + k), p(x0 + k, y0), p(x0 + radius, y0)),
        Step::Close,
    ])
}

/// A box with sides that bend out. They stay within it.
fn bent(r: Rect, by: f64) -> Path {
    let p = Point::new;
    let (x0, y0, x1, y1) = (r.x + by, r.y + by, r.right() - by, r.bottom() - by);
    Path(vec![
        Step::Move(p(x0, y0)),
        Step::Cubic(p(x0 + by, y0 - by), p(x1 - by, y0 - by), p(x1, y0)),
        Step::Cubic(p(x1 + by, y0 + by), p(x1 + by, y1 - by), p(x1, y1)),
        Step::Cubic(p(x1 - by, y1 + by), p(x0 + by, y1 + by), p(x0, y1)),
        Step::Cubic(p(x0 - by, y1 - by), p(x0 - by, y0 + by), p(x0, y0)),
        Step::Close,
    ])
}

fn sign(r: Rect, [left, right]: [bool; 2], head: f64, angle: f64) -> Path {
    let wide = head * r.h;
    let slope = 1.0 / (angle.to_radians() / 2.0).tan();
    // The upper half of one end: how far out, and how far from the middle.
    let end = |there: bool| -> Vec<(f64, f64)> {
        if !there {
            vec![(0.0, r.h / 2.0)]
        } else if slope > 0.0 {
            let tip = slope * r.h.min(wide) / 2.0;
            let neck = tip - slope * wide / 2.0;
            vec![(neck, r.h / 2.0), (neck, wide / 2.0), (tip, 0.0)]
        } else {
            // A head that points back.
            let most = if left && right { r.w / 2.0 } else { r.w };
            let back = (-slope * (wide - r.h).max(0.0) / 2.0).min(most);
            let edge = wide.max(r.h) / 2.0 + back / slope;
            vec![(-back, edge), (0.0, wide / 2.0)]
        }
    };
    let middle = r.y + r.h / 2.0;
    let both = |half: Vec<(f64, f64)>| {
        let other = half
            .iter()
            .rev()
            .filter(|p| p.1 != 0.0)
            .map(|p| (p.0, -p.1));
        let other: Vec<_> = other.collect();
        half.into_iter().chain(other).collect::<Vec<_>>()
    };
    let mut points: Vec<Point> = both(end(right))
        .into_iter()
        .map(|(x, y)| Point::new(r.right() + x, middle + y))
        .collect();
    let ahead = both(end(left)).into_iter().rev();
    points.extend(ahead.map(|(x, y)| Point::new(r.x - x, middle + y)));
    Path::polygon(&points)
}

fn teeth(r: Rect, long: f64, round: bool) -> Path {
    let half = long / 2.0;
    let (w, h) = (r.w - long, r.h - long);
    let count = |side: f64| ((side - long) / (2.0 * long)).round_ties_even().max(1.0) as usize * 2;
    let (nx, ny) = (count(w), count(h));
    let (x0, y0, x1, y1) = (r.x + half, r.y + half, r.x + half + w, r.y + half + h);
    // Along one side: even steps, and out and in from its line.
    let side = |n: usize, from: f64, to: f64, line: f64, out: f64| {
        let first = (from, line);
        let (a, b) = if from < to {
            (from + half, to - half)
        } else {
            (from - half, to + half)
        };
        let rest = (0..=2 * n).map(move |i| {
            let off = [out, 0.0, -out, 0.0][i % 4];
            (a + (b - a) * i as f64 / (2 * n) as f64, line + off)
        });
        std::iter::once(first).chain(rest)
    };
    let flip = |(a, b): (f64, f64)| Point::new(b, a);
    let keep = |(a, b): (f64, f64)| Point::new(a, b);
    let mut points: Vec<Point> = side(nx, x0, x1, y0, -half).map(keep).collect();
    points.extend(side(ny, y0, y1, x1, half).map(flip));
    points.extend(side(nx, x1, x0, y1, half).map(keep));
    points.extend(side(ny, y1, y0, x0, -half).map(flip));
    if !round {
        return Path::polygon(&points);
    }
    // Every second point pulls the line, as the one between two others.
    let mut path = Path(vec![Step::Move(points[0])]);
    let mut at = points[0];
    points.push(points[0]);
    for pair in points[1..].chunks(2) {
        let (pull, to) = (pair[0], pair.get(1).copied().unwrap_or(points[0]));
        let near = |p: Point| {
            Point::new(
                p.x + (pull.x - p.x) * 2.0 / 3.0,
                p.y + (pull.y - p.y) * 2.0 / 3.0,
            )
        };
        path.0.push(Step::Cubic(near(at), near(to), to));
        at = to;
    }
    path.0.push(Step::Close);
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(style: &str) -> [f64; 4] {
        let path =
            Surround::parse(style)
                .unwrap()
                .outline(Rect::new(0.0, 0.0, 10.0, 4.0), 1.0, false);
        let b = path.reach().unwrap();
        [b.x, b.y, b.right(), b.bottom()].map(|v| (v * 1e6).round() / 1e6)
    }

    #[test]
    fn boxes_are_as_large_as_those_of_matplotlib() {
        for style in [
            "square,pad=1",
            "round,pad=1",
            "round,pad=1,rounding_size=0.5",
        ] {
            assert_eq!(bounds(style), [-1.0, -1.0, 11.0, 5.0], "{style}");
        }
        assert_eq!(bounds("rarrow,pad=1,head_width=2"), [-1.0, -4.0, 14.0, 8.0]);
        assert_eq!(bounds("darrow,pad=1,head_width=1"), [-4.0, -1.0, 14.0, 5.0]);
        let [x0, y0, x1, y1] = bounds("sawtooth,pad=1,tooth_size=0.5");
        assert_eq!([x0, y0, x1, y1], [-1.0, -1.0, 11.0, 5.0]);
        let [x0, _, x1, _] = bounds("larrow,pad=0.5");
        assert!(x0 < -2.0 && x1 == 10.5);
    }

    #[test]
    fn what_makes_no_sense_is_refused() {
        for wrong in [
            "",
            "oval",
            "square,rounding_size=1",
            "rarrow,head_angle=0",
            "round,pad",
        ] {
            assert!(Surround::parse(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_box_of_your_own_has_its_top_up() {
        let own = Surround {
            shape: SurroundShape::Own(Outline::new(|r, size| {
                let tip = Point::new(r.x, r.bottom() + size);
                Path::polygon(&[Point::new(r.x, r.y), Point::new(r.right(), r.y), tip])
            })),
            pad: 0.0,
        };
        let inner = Rect::new(0.0, 10.0, 5.0, 2.0);
        assert_eq!(
            own.outline(inner, 1.0, false).bounds().unwrap().bottom(),
            13.0
        );
        assert_eq!(own.outline(inner, 1.0, true).bounds().unwrap().y, 9.0);
    }
}
