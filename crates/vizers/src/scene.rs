//! What a figure comes to before it is a file: shapes on a page, back to front. The layout knows nothing of files and the
//! backends nothing of charts.

use std::sync::Arc;

use crate::backend::Image;
use crate::color::Color;
use crate::geom::{Path, Point, Rect};
use crate::text::Spelled;
use crate::transform::Affine;

/// Parts of a curve that are as good as straight.
const FLAT: usize = 24;

/// A page full of shapes, in points.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub width: f64,
    pub height: f64,
    /// `None` leaves the page transparent.
    pub background: Option<Color>,
    /// The colour of the slide that it is for, which is behind what can't be transparent.
    pub paper: Color,
    /// Painted in this order.
    pub shapes: Vec<Shape>,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            width: 0.0,
            height: 0.0,
            background: None,
            paper: Color::hex(0xffffff),
            shapes: Vec::new(),
        }
    }
}

/// One path in one look, at one place or at many.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    pub path: Path,
    /// Where copies of the path go, each moved by its point. Markers are one path at many places.
    pub at: Vec<Point>,
    pub fill: Option<Color>,
    pub stroke: Option<Stroke>,
    pub clip: Option<Clip>,
    /// Pixels in place of the path.
    pub picture: Option<Picture>,
    /// The words that the path is the outline of.
    pub text: Option<String>,
    /// The same words as letters, for files that keep text as text. They stand where the path does, so what moves one has to
    /// move the other: see [`Shape::moved`].
    pub spelled: Spelled,
    /// An address that it leads to, in an SVG or a PDF.
    pub link: Option<Arc<str>>,
    /// The name of what it is a part of. An SVG has shapes that follow each other with the same name in one group.
    pub id: Option<Arc<str>>,
}

/// What a shape is cut to.
#[derive(Clone, Debug, PartialEq)]
pub enum Clip {
    Rect(Rect),
    /// What is inside of a line, such as the circle of a polar chart.
    Path(Arc<Path>),
    /// What is inside of both.
    Both(Box<Clip>, Box<Clip>),
}

impl Clip {
    /// One line after the other: what is seen is inside of all of them.
    pub fn paths(&self) -> Vec<Path> {
        match self {
            Self::Rect(rect) => vec![Path::rect(*rect)],
            Self::Path(path) => vec![(**path).clone()],
            Self::Both(a, b) => [a.paths(), b.paths()].concat(),
        }
    }
}

/// Pixels that fill a rectangle of the page, such as those of a heat map.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    /// Shared, since a scene may be copied.
    pub image: Arc<Image>,
    pub area: Rect,
    /// Blends neighbouring pixels where it is enlarged, in place of sharp squares.
    pub smooth: bool,
    /// What happens to the page under it, for one that is turned or slanted.
    pub turned: Option<Affine>,
}

impl Picture {
    /// From the square from 0 to 1, with `y` down, to the page.
    pub fn place(&self) -> Affine {
        let a = self.area;
        let straight = Affine([a.w, 0.0, 0.0, a.h, a.x, a.y]);
        self.turned.map_or(straight, |turned| straight.then(turned))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub color: Color,
    pub width: f64,
    /// Lengths of dashes and gaps in turn; empty for a solid line.
    pub dash: Vec<f64>,
    /// Round caps and joins, else square corners that end where the line ends.
    pub round: bool,
}

impl Shape {
    pub fn filled(path: Path, color: Color) -> Self {
        Self {
            path,
            at: vec![Point::default()],
            fill: Some(color),
            ..Self::default()
        }
    }

    pub fn stroked(path: Path, stroke: Stroke) -> Self {
        Self {
            path,
            at: vec![Point::default()],
            stroke: Some(stroke),
            ..Self::default()
        }
    }

    /// The box around it, without the width of its line.
    pub fn bounds(&self) -> Option<Rect> {
        if let Some(picture) = &self.picture {
            let unit = Path::rect(Rect::new(0.0, 0.0, 1.0, 1.0));
            let place = picture.place();
            return unit.map(|p| place.apply([p.x, p.y]).into()).bounds();
        }
        let own = self.path.flat(FLAT).bounds()?;
        let all = self.at.iter().map(|at| own.moved(at.x, at.y));
        all.reduce(|a, b| a.union(&b))
    }

    /// The shape made larger about the origin of the page, then turned about it against the clock, then moved by `to`.
    pub fn moved(mut self, scale: f64, degrees: f64, to: Point) -> Self {
        self.path = self.path.moved(scale, degrees, to);
        self.spelled = self.spelled.moved(scale, degrees, to);
        self
    }
}

impl From<Picture> for Shape {
    fn from(picture: Picture) -> Self {
        Self {
            picture: Some(picture),
            ..Self::default()
        }
    }
}

impl Stroke {
    pub fn solid(color: Color, width: f64) -> Self {
        Self {
            color,
            width,
            dash: Vec::new(),
            round: false,
        }
    }
}
