//! Words as outlines: Inter, built in, shaped with its kerning. Every backend draws the same curves, so a chart looks the
//! same on a computer that has no such font.

use std::ops::Range;
use std::sync::OnceLock;

use harfrust::{Buffer, Feature, Font, ShapeOptions, ShaperFont, Tag};
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, MetadataProvider};

use crate::geom::{Path, Point, Step};

/// The height of a capital letter or a digit, per size.
pub const CAP: f64 = 0.727;
/// From one line to the next, per size.
pub const LINE: f64 = 1.25;

/// The weights of the built-in font.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Weight {
    #[default]
    Regular,
    SemiBold,
}

impl Weight {
    /// The file of the font.
    pub(crate) fn font(self) -> &'static [u8] {
        match self {
            Self::Regular => include_bytes!("../fonts/Inter-Regular.otf"),
            Self::SemiBold => include_bytes!("../fonts/Inter-SemiBold.otf"),
        }
    }
}

/// A letter of the built-in font, or several that are drawn as one.
#[derive(Clone, Debug, PartialEq)]
pub struct Glyph {
    /// Its number in the font.
    pub id: u16,
    /// From the start of the line, along it and down from it.
    pub at: Point,
    /// What it stands for, as bytes of the words.
    pub of: Range<usize>,
}

/// Words as letters and not as outlines, for files that keep them as text: what can be selected and searched in a PDF.
#[derive(Clone, Debug, PartialEq)]
pub struct Letters {
    pub words: String,
    pub weight: Weight,
    pub size: f64,
    /// Where the line starts on the page, on its baseline.
    pub at: Point,
    /// Degrees that it is turned by, against the clock.
    pub turn: f64,
    pub glyphs: Vec<Glyph>,
}

impl Letters {
    /// The same words made larger about the origin of the page, then turned about it, then moved by `to`.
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
}

struct Face {
    shaping: Font,
    outlines: FontRef<'static>,
}

fn face(weight: Weight) -> &'static Face {
    static FACES: [OnceLock<Face>; 2] = [OnceLock::new(), OnceLock::new()];
    FACES[weight as usize].get_or_init(|| {
        let data = weight.font();
        Face {
            shaping: Font::new(data, 0).expect("the built-in font"),
            outlines: FontRef::new(data).expect("the built-in font"),
        }
    })
}

/// A line of text: its outline from the origin, on the baseline, to the right.
#[derive(Clone, Debug)]
pub struct Line {
    pub text: String,
    pub path: Path,
    pub width: f64,
    pub glyphs: Vec<Glyph>,
    weight: Weight,
    size: f64,
}

impl Line {
    /// It as letters, from the origin.
    pub fn letters(&self) -> Letters {
        Letters {
            words: self.text.clone(),
            weight: self.weight,
            size: self.size,
            at: Point::default(),
            turn: 0.0,
            glyphs: self.glyphs.clone(),
        }
    }

    /// Makes it smaller. `keep` is what stays where it was: 0 is the baseline, 1 the top of capital letters.
    pub fn shrink(&mut self, scale: f64, keep: f64) {
        let top = self.size * CAP * keep;
        self.path = self
            .path
            .map(|p| Point::new(p.x * scale, p.y * scale - top * (1.0 - scale)));
        for g in &mut self.glyphs {
            g.at = Point::new(g.at.x * scale, g.at.y * scale - top * (1.0 - scale));
        }
        self.width *= scale;
        self.size *= scale;
    }
}

/// Lays out one line. A letter that the font lacks becomes an empty box.
pub fn line(text: &str, size: f64, weight: Weight) -> Line {
    let face = face(weight);
    let shaper = ShaperFont::new(&face.shaping);
    let mut buffer = Buffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    // Digits of one width in numbers, so that the labels of an axis are in columns. Words keep their own.
    let number = !text.chars().any(char::is_alphabetic);
    let features = [Feature::new(Tag::new(b"tnum"), u32::from(number), ..)];
    if harfrust::shape(
        &shaper,
        &mut buffer,
        ShapeOptions::new().features(&features),
    )
    .is_err()
    {
        return Line {
            text: text.into(),
            path: Path::new(),
            width: 0.0,
            glyphs: Vec::new(),
            weight,
            size,
        };
    }
    let scale = size / f64::from(face.shaping.units_per_em());
    let glyphs = face.outlines.outline_glyphs();
    let mut path = Path::new();
    let mut x = 0.0;
    let mut letters: Vec<Glyph> = Vec::new();
    for (info, pos) in buffer.glyph_infos().iter().zip(buffer.glyph_positions()) {
        let start = info.cluster as usize;
        if let Some(before) = letters.last_mut() {
            before.of.end = start.max(before.of.start);
        }
        letters.push(Glyph {
            id: info.glyph_id as u16,
            at: Point::new(
                x + f64::from(pos.x_offset) * scale,
                -f64::from(pos.y_offset) * scale,
            ),
            of: start..text.len(),
        });
        if let Some(glyph) = glyphs.get(info.glyph_id.into()) {
            let mut pen = Pen {
                path: &mut path,
                x: x + f64::from(pos.x_offset) * scale,
                y: -f64::from(pos.y_offset) * scale,
            };
            // A glyph that can't be read is left out.
            let _ = glyph.draw(
                DrawSettings::unhinted(Size::new(size as f32), LocationRef::default()),
                &mut pen,
            );
        }
        x += f64::from(pos.x_advance) * scale;
    }
    Line {
        text: text.into(),
        path,
        width: x,
        glyphs: letters,
        weight,
        size,
    }
}

struct Pen<'a> {
    path: &'a mut Path,
    x: f64,
    y: f64,
}

impl Pen<'_> {
    fn at(&self, x: f32, y: f32) -> Point {
        Point::new(self.x + f64::from(x), self.y - f64::from(y))
    }
}

impl OutlinePen for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.path.0.push(Step::Move(self.at(x, y)));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.path.0.push(Step::Line(self.at(x, y)));
    }

    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.path.0.push(Step::Quad(self.at(cx, cy), self.at(x, y)));
    }

    fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        self.path
            .0
            .push(Step::Cubic(self.at(ax, ay), self.at(bx, by), self.at(x, y)));
    }

    fn close(&mut self) {
        self.path.0.push(Step::Close);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether the font has every letter: glyph 0 is the empty box.
    fn complete(text: &str) -> bool {
        text.chars().all(|c| {
            [Weight::Regular, Weight::SemiBold].into_iter().all(|w| {
                face(w)
                    .outlines
                    .charmap()
                    .map(c)
                    .is_some_and(|g| g.to_u32() != 0)
            })
        })
    }

    #[test]
    fn the_font_has_ukrainian_greek_and_signs() {
        assert!(complete(
            "АаБбВвГгҐґДдЕеЄєЖжЗзИиІіЇїЙйКкЛлМмНнОоПпРрСсТтУуФфХхЦцЧчШшЩщЬьЮюЯя'’ʼ«»—–№₴"
        ));
        assert!(complete(
            "αβγδεζηθλμπρστφχψωΔΣΩ°±×÷≈≤≥≠∞√∑∂→⁰¹²³⁴⁵⁶⁷⁸⁹⁻−\u{202f}"
        ));
        assert!(!complete("漢"));
    }

    #[test]
    fn text_is_as_wide_as_its_letters() {
        let one = line("Дохід", 10.0, Weight::Regular);
        assert!((20.0..40.0).contains(&one.width), "{}", one.width);
        assert!((line("Дохід", 20.0, Weight::Regular).width - 2.0 * one.width).abs() < 1e-9);
        assert!(line("Дохід", 10.0, Weight::SemiBold).width > one.width);
        // Kerned, and digits all of one width.
        let w = |t| line(t, 10.0, Weight::Regular).width;
        assert!(w("AV") < w("A") + w("V"));
        assert_eq!(w("111"), w("888"));
        let cap = -line("H", 1.0, Weight::Regular).path.bounds().unwrap().y;
        assert!((cap - CAP).abs() < 0.01, "{cap}");
    }

    #[test]
    fn empty_text_is_empty() {
        let none = line("", 10.0, Weight::Regular);
        assert!(none.path.is_empty() && none.width == 0.0);
    }
}
