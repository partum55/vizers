//! Markers that have no letter of their own: any outline, words, regular corners, and the known ones turned or cut in halves.

use std::sync::Arc;

use crate::color::Color;
use crate::error::{Error, Result};
use crate::geom::{Path, Point, Rect};
use crate::scene::{Ends, Stroke};
use crate::style::Marker;
use crate::text::{self, Cut};
use crate::transform::Affine;

/// What is drawn for a marker of your own. `Marker::from(sign)` makes it one.
#[derive(Clone, Debug, PartialEq)]
pub struct Sign {
    /// As it is for a marker of one point, with `y` down.
    path: Path,
    /// The half that has the other colour.
    other: Option<Path>,
    /// Whether it is only strokes, with no inside.
    lines: bool,
    /// Whether it is letters, which have no edge unless they are given one.
    words: bool,
    ends: Ends,
}

/// A half of a marker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Half {
    Left,
    Right,
    Top,
    Bottom,
}

/// What stands at the corners of a marker that is made of a number of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corners {
    Polygon,
    Star,
    /// Lines from the middle.
    Asterisk,
}

impl Sign {
    /// An outline with `y` up, whose middle is at zero. It is made as large as the marker.
    pub fn new(path: &Path) -> Result<Self> {
        let far = path.bounds().filter(|_| path.is_finite()).map(|r| {
            let ends = [r.x, r.y, r.right(), r.bottom()];
            ends.iter().fold(0.0, |far: f64, v| far.max(v.abs()))
        });
        let Some(far) = far.filter(|far| *far > 0.0) else {
            return Err(Error::value("a marker needs an outline"));
        };
        let size = 0.5 / far;
        Ok(Self::plain(
            path.map(|p| Point::new(p.x * size, -p.y * size)),
        ))
    }

    fn plain(path: Path) -> Self {
        Self {
            path,
            other: None,
            lines: false,
            words: false,
            ends: Ends::default(),
        }
    }

    /// Words, such as the formula `$\clubsuit$`, which are as large as the marker where they are largest.
    pub fn words(words: &str, cut: Cut) -> Result<Self> {
        let path = text::line(words, 100.0, cut).path;
        let Some(r) = path.bounds().filter(|r| r.w.max(r.h) > 0.0) else {
            return Err(Error::value(format!(
                "there is nothing to see in {words:?}"
            )));
        };
        let (size, x, y) = (1.0 / r.w.max(r.h), r.x + r.w / 2.0, r.y + r.h / 2.0);
        Ok(Self {
            words: true,
            ..Self::plain(path.map(|p| Point::new((p.x - x) * size, (p.y - y) * size)))
        })
    }

    /// So many corners, the first at the top, turned by an angle in degrees against the clock.
    pub fn regular(corners: usize, kind: Corners, degrees: f64) -> Result<Self> {
        if corners == 0 {
            return Err(Error::value("a marker of corners needs one at least"));
        }
        let at = |i: f64, r: f64| {
            let (sin, cos) = (i / corners as f64 * std::f64::consts::TAU).sin_cos();
            Point::new(r * sin, -r * cos)
        };
        let all = (0..corners).map(|i| i as f64);
        let path = match kind {
            Corners::Polygon => Path::polygon(&all.map(|i| at(i, 0.5)).collect::<Vec<_>>()),
            Corners::Star => {
                let both = all.flat_map(|i| [at(i, 0.5), at(i + 0.5, 0.25)]);
                Path::polygon(&both.collect::<Vec<_>>())
            }
            Corners::Asterisk => {
                let mut lines = Path::new();
                all.for_each(|i| lines.extend(Path::segment(Point::default(), at(i, 0.5))));
                lines
            }
        };
        Ok(Self {
            lines: kind == Corners::Asterisk,
            ..Self::plain(path.moved(1.0, degrees, Point::default()))
        })
    }

    /// Its outline as large as 1 and with `y` up, and that of its other half if it has one.
    pub fn outlines(&self) -> (Path, Option<Path>) {
        let up = |path: &Path| path.map(|p| Point::new(p.x, -p.y));
        (up(&self.path), self.other.as_ref().map(up))
    }

    /// Whether it has an inside.
    pub fn is_filled(&self) -> bool {
        !self.lines
    }

    pub(crate) fn path(&self, size: f64) -> Path {
        self.path.moved(size, 0.0, Point::default())
    }

    pub(crate) fn other(&self, size: f64) -> Option<Path> {
        Some(self.other.as_ref()?.moved(size, 0.0, Point::default()))
    }

    pub(crate) fn is_lines(&self) -> bool {
        self.lines
    }

    pub(crate) fn is_words(&self) -> bool {
        self.words
    }
}

impl From<Sign> for Marker {
    fn from(sign: Sign) -> Self {
        Self::Own(Arc::new(sign))
    }
}

impl Marker {
    /// What is drawn for it.
    pub fn sign(&self) -> Sign {
        match self {
            Self::Own(sign) => Sign::clone(sign),
            known => Sign {
                lines: known.is_lines(),
                ..Sign::plain(known.path(1.0))
            },
        }
    }

    /// Turned, sized or moved, where 1 is the size of the marker and `y` goes up.
    pub fn through(&self, by: Affine) -> Self {
        let mut sign = self.sign();
        let way = Affine::default().scale(1.0, -1.0).then(by).scale(1.0, -1.0);
        let go = |path: &Path| path.map(|p| way.apply([p.x, p.y]).into());
        sign.path = go(&sign.path);
        sign.other = sign.other.as_ref().map(go);
        sign.into()
    }

    /// Only this half in its own colour, and the other one in another.
    pub fn halved(&self, half: Half) -> Self {
        let mut sign = self.sign();
        if sign.lines {
            return self.clone();
        }
        const FAR: f64 = 1e3;
        let [left, top] = [-FAR, -FAR];
        let of = |half: Half| match half {
            Half::Left => Rect::new(left, top, FAR, 2.0 * FAR),
            Half::Right => Rect::new(0.0, top, FAR, 2.0 * FAR),
            Half::Top => Rect::new(left, top, 2.0 * FAR, FAR),
            Half::Bottom => Rect::new(left, 0.0, 2.0 * FAR, FAR),
        };
        let beyond = match half {
            Half::Left => Half::Right,
            Half::Right => Half::Left,
            Half::Top => Half::Bottom,
            Half::Bottom => Half::Top,
        };
        // What is round stays so to the eye.
        let whole = sign.path.flat(24);
        sign.other = Some(whole.within(of(beyond)));
        sign.path = whole.within(of(half));
        sign.into()
    }

    /// With such ends and corners of its lines.
    pub fn ending(&self, ends: Ends) -> Self {
        let mut sign = self.sign();
        sign.ends = ends.or(sign.ends);
        sign.into()
    }

    /// A line for it with the ends and corners that it asks for.
    pub(crate) fn stroke(&self, color: Color, width: f64) -> Stroke {
        let ends = match self {
            Self::Own(sign) => sign.ends,
            _ => Ends::default(),
        };
        Stroke {
            ends,
            ..Stroke::solid(color, width)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(marker: &Marker) -> [f64; 4] {
        let r = marker.path(10.0).bounds().unwrap();
        [r.x, r.y, r.right(), r.bottom()]
    }

    fn near(a: [f64; 4], b: [f64; 4]) {
        assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.02), "{a:?}");
    }

    #[test]
    fn any_outline_is_as_large_as_the_marker() {
        let path = Path::rect(Rect::new(-4.0, -2.0, 8.0, 3.0));
        let marker = Marker::from(Sign::new(&path).unwrap());
        near(bounds(&marker), [-5.0, -1.25, 5.0, 2.5]);
        assert!(Sign::new(&Path::new()).is_err());
    }

    #[test]
    fn corners_begin_at_the_top() {
        for kind in [Corners::Polygon, Corners::Star, Corners::Asterisk] {
            let marker = Marker::from(Sign::regular(5, kind, 0.0).unwrap());
            assert!((bounds(&marker)[1] + 5.0).abs() < 1e-9);
            assert_eq!(marker.is_lines(), kind == Corners::Asterisk);
        }
        let turned = Marker::from(Sign::regular(4, Corners::Polygon, 45.0).unwrap());
        let half = 5.0 * std::f64::consts::FRAC_1_SQRT_2;
        near(bounds(&turned), [-half, -half, half, half]);
        assert!(Sign::regular(0, Corners::Star, 0.0).is_err());
    }

    #[test]
    fn halves_make_the_whole() {
        let whole = bounds(&Marker::Circle);
        let left = Marker::Circle.halved(Half::Left);
        near(bounds(&left), [whole[0], whole[1], 0.0, whole[3]]);
        let other = left.sign().other(10.0).unwrap().bounds().unwrap();
        assert!(other.x.abs() < 1e-9 && (other.right() - whole[2]).abs() < 0.02);
        assert_eq!(Marker::Plus.halved(Half::Top), Marker::Plus);
    }

    #[test]
    fn a_marker_is_turned_against_the_clock() {
        let turn = Affine::default().rotate(std::f64::consts::FRAC_PI_2);
        let [x, y, right, bottom] = bounds(&Marker::TriangleRight.through(turn));
        let up = bounds(&Marker::TriangleUp);
        near([x, y, right, bottom], up);
    }

    #[test]
    fn words_are_markers() {
        let marker = Marker::from(Sign::words("$\\clubsuit$", Cut::default()).unwrap());
        let [x, y, right, bottom] = bounds(&marker);
        assert!(((right - x).max(bottom - y) - 10.0).abs() < 1e-6);
        assert!(Sign::words(" ", Cut::default()).is_err());
    }
}
