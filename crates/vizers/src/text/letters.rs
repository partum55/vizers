//! Words as letters and not as outlines, for files that keep text as text.

use std::ops::Range;

use super::Face;
use crate::geom::{Path, Point};

/// A letter of a font, or several that are drawn as one.
#[derive(Clone, Debug, PartialEq)]
pub struct Glyph {
    /// Its number in the font.
    pub id: u16,
    /// From the start of the line, along it and down from it.
    pub at: Point,
    /// What it stands for, as bytes of the words.
    pub of: Range<usize>,
}

/// Letters of one font in one line: what can be selected and searched in a PDF.
#[derive(Clone, Debug, PartialEq)]
pub struct Letters {
    pub words: String,
    pub face: &'static Face,
    pub size: f64,
    /// Where the line starts on the page, on its baseline.
    pub at: Point,
    /// Degrees that it is turned by, against the clock.
    pub turn: f64,
    pub glyphs: Vec<Glyph>,
    /// Whether they are not seen, and only say what the outlines at their place mean, such as those of a formula.
    pub hidden: bool,
}

impl Letters {
    /// The same letters made larger about the origin of the page, then turned about it, then moved by `to`.
    pub fn moved(&self, scale: f64, degrees: f64, to: Point) -> Self {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let (x, y) = (self.at.x * scale, self.at.y * scale);
        let grown = |g: &Glyph| Glyph {
            at: Point::new(g.at.x * scale, g.at.y * scale),
            ..g.clone()
        };
        Self {
            size: self.size * scale,
            at: Point::new(to.x + x * cos + y * sin, to.y - x * sin + y * cos),
            turn: self.turn + degrees,
            glyphs: self.glyphs.iter().map(grown).collect(),
            ..self.clone()
        }
    }

    /// Unseen ones that stand where something of this width is, that they say the meaning of.
    pub(super) fn hide(mut self, own: f64, width: f64) -> Self {
        let stretch = if own > 0.0 { width / own } else { 1.0 };
        self.glyphs.iter_mut().for_each(|g| g.at.x *= stretch);
        self.hidden = true;
        self
    }
}

/// Words as letters, and what of them has only outlines.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spelled {
    pub letters: Vec<Letters>,
    /// The outlines that are not those of seen letters.
    pub rest: Path,
}

impl Spelled {
    pub fn is_empty(&self) -> bool {
        self.letters.is_empty() && self.rest.is_empty()
    }

    pub fn moved(&self, scale: f64, degrees: f64, to: Point) -> Self {
        let letters = self.letters.iter();
        Self {
            letters: letters.map(|l| l.moved(scale, degrees, to)).collect(),
            rest: self.rest.moved(scale, degrees, to),
        }
    }

    pub(super) fn extend(&mut self, other: Self) {
        self.letters.extend(other.letters);
        self.rest.extend(other.rest);
    }
}
