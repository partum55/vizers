//! What a figure comes to before it is a file: shapes on a page, back to front. The layout knows nothing of files and the
//! backends nothing of charts.

use std::sync::Arc;

use crate::backend::Image;
use crate::color::Color;
use crate::geom::{Path, Point, Rect};
use crate::text::Letters;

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
    pub clip: Option<Rect>,
    /// Pixels in place of the path.
    pub picture: Option<Picture>,
    /// The words that the path is the outline of.
    pub text: Option<String>,
    /// The same words as letters, for files that keep text as text; empty where there are only outlines. They stand where the
    /// path does, so what moves one has to move the other: see [`Shape::moved`].
    pub letters: Vec<Letters>,
}

/// Pixels that fill a rectangle of the page, such as those of a heat map.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    /// Shared, since a scene may be copied.
    pub image: Arc<Image>,
    pub area: Rect,
    /// Blends neighbouring pixels where it is enlarged, in place of sharp squares.
    pub smooth: bool,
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

    /// The shape made larger about the origin of the page, then turned about it against the clock, then moved by `to`.
    pub fn moved(mut self, scale: f64, degrees: f64, to: Point) -> Self {
        let (sin, cos) = degrees.to_radians().sin_cos();
        self.path = self.path.map(|p| {
            let (x, y) = (p.x * scale, p.y * scale);
            Point::new(to.x + x * cos + y * sin, to.y - x * sin + y * cos)
        });
        for letters in &mut self.letters {
            *letters = letters.moved(scale, degrees, to);
        }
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
