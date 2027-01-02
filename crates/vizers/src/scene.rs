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
    fn shifted(&self, x: f64, y: f64) -> Self {
        match self {
            Self::Rect(r) => Self::Rect(r.moved(x, y)),
            Self::Path(path) => Self::Path(Arc::new(path.translated(x, y))),
            Self::Both(a, b) => Self::Both(Box::new(a.shifted(x, y)), Box::new(b.shifted(x, y))),
        }
    }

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
    /// What was asked for in place of that.
    pub ends: Ends,
}

/// How far corners reach unless they were asked for.
pub(crate) const SHARP: f64 = 4.0;

/// How lines end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cap {
    /// Where the line does.
    Butt,
    Round,
    /// Half its width further.
    Projecting,
}

/// How lines go round corners.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Join {
    Miter,
    Round,
    Bevel,
}

/// The ends and the corners of a line, as far as they were asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ends {
    pub cap: Option<Cap>,
    pub join: Option<Join>,
}

impl Ends {
    /// These, and the others where they say nothing.
    pub fn or(self, usual: Self) -> Self {
        Self {
            cap: self.cap.or(usual.cap),
            join: self.join.or(usual.join),
        }
    }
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

    /// The shape somewhere else, with what it is cut to.
    pub(crate) fn shifted(self, x: f64, y: f64) -> Self {
        let clip = self.clip.as_ref().map(|clip| clip.shifted(x, y));
        let picture = self.picture.clone().map(|mut picture| {
            match &mut picture.turned {
                Some(turned) => *turned = turned.translate(x, y),
                None => picture.area = picture.area.moved(x, y),
            }
            picture
        });
        Self {
            clip,
            picture,
            ..self.moved(1.0, 0.0, Point::new(x, y))
        }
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
            ends: Ends::default(),
        }
    }

    pub fn cap(&self) -> Cap {
        let usual = if self.round { Cap::Round } else { Cap::Butt };
        self.ends.cap.unwrap_or(usual)
    }

    /// How far a corner may reach, in widths of the line, before it is cut off. One that was asked for may be rather sharp.
    pub fn sharpest(&self) -> f64 {
        if self.ends.join == Some(Join::Miter) {
            12.0
        } else {
            SHARP
        }
    }

    pub fn join(&self) -> Join {
        // The corners of a broken line would stand out.
        let usual = if self.round || !self.dash.is_empty() {
            Join::Round
        } else {
            Join::Miter
        };
        self.ends.join.unwrap_or(usual)
    }
}
