//! Words as outlines: Inter, built in, shaped with its kerning. Every backend draws the same curves, so a chart looks the
//! same on a computer that has no such font. What stands between dollar signs is a formula, see [`formula`].

mod formula;
mod glyphs;
mod parse;
mod symbols;

use std::sync::OnceLock;

use harfrust::{Buffer, Feature, Font as Shaping, ShapeOptions, ShaperFont, Tag};
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, GlyphId, MetadataProvider};

use crate::error::Result;
use crate::geom::{Path, Point, Step};
use parse::Piece;

/// The height of a capital letter or a digit, per size.
pub const CAP: f64 = 0.727;
/// From one line to the next, per size.
pub const LINE: f64 = 1.25;
/// How far letters such as p go under the line, per size. Lines have room for that.
const DESCENT: f64 = 0.22;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Weight {
    #[default]
    Regular,
    SemiBold,
}

/// One of the four fonts of ordinary letters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cut {
    pub weight: Weight,
    pub italic: bool,
}

impl From<Weight> for Cut {
    fn from(weight: Weight) -> Self {
        Self {
            weight,
            italic: false,
        }
    }
}

struct Face {
    shaping: Shaping,
    outlines: FontRef<'static>,
}

fn face(cut: Cut) -> &'static Face {
    static FACES: [OnceLock<Face>; 4] = [const { OnceLock::new() }; 4];
    FACES[cut.weight as usize + 2 * usize::from(cut.italic)].get_or_init(|| {
        let data: &'static [u8] = match (cut.weight, cut.italic) {
            (Weight::Regular, false) => include_bytes!("../../fonts/Inter-Regular.otf"),
            (Weight::SemiBold, false) => include_bytes!("../../fonts/Inter-SemiBold.otf"),
            (Weight::Regular, true) => include_bytes!("../../fonts/Inter-Italic.otf"),
            (Weight::SemiBold, true) => include_bytes!("../../fonts/Inter-SemiBoldItalic.otf"),
        };
        Face {
            shaping: Shaping::new(data, 0).expect("the built-in font"),
            outlines: FontRef::new(data).expect("the built-in font"),
        }
    })
}

fn has(cut: Cut, c: char) -> bool {
    let glyph = face(cut).outlines.charmap().map(c);
    glyph.is_some_and(|g| g != GlyphId::NOTDEF)
}

/// Text as its outline from the origin, on the baseline of its first line, to the right.
#[derive(Clone, Debug)]
pub struct Line {
    pub text: String,
    pub path: Path,
    pub width: f64,
    /// How far it goes over the baseline: a capital letter, or what is higher.
    pub rise: f64,
    /// How far it goes under what one line of words takes.
    pub fall: f64,
    size: f64,
}

impl Line {
    fn new(text: &str, path: Path, width: f64, size: f64) -> Self {
        Self {
            text: text.into(),
            path,
            width,
            rise: CAP * size,
            fall: 0.0,
            size,
        }
    }

    /// Makes it smaller, with the left end of its baseline where it is.
    pub fn shrink(&mut self, scale: f64) {
        self.path = self.path.map(|p| Point::new(p.x * scale, p.y * scale));
        for length in [
            &mut self.width,
            &mut self.size,
            &mut self.rise,
            &mut self.fall,
        ] {
            *length *= scale;
        }
    }

    pub fn size(&self) -> f64 {
        self.size
    }

    /// How much more room it needs over the baseline than words do.
    pub fn over(&self) -> f64 {
        self.rise - CAP * self.size
    }

    pub fn high(&self) -> f64 {
        self.rise + self.fall
    }

    /// How far under a point the baseline is if the middle of the text is there.
    pub fn middle(&self) -> f64 {
        (self.rise - self.fall) / 2.0
    }
}

/// Lays out text: words, formulas between dollar signs, and a new line where it says so. A letter that the font lacks becomes
/// an empty box, and a formula with a mistake stays as it was written: [`check`] tells.
pub fn line(text: &str, size: f64, cut: impl Into<Cut>) -> Line {
    block(text, size, cut, 0.5)
}

/// The same, with lines that have the fraction `align` of the room that they leave free at the left.
pub fn block(text: &str, size: f64, cut: impl Into<Cut>, align: f64) -> Line {
    let cut = cut.into();
    let mut rows = text.split('\n').map(|row| one_line(row, size, cut));
    let mut all = rows.next().unwrap_or_else(|| one_line("", size, cut));
    let mut rows: Vec<Line> = rows.collect();
    if rows.is_empty() {
        return all;
    }
    let width = rows.iter().map(|r| r.width).fold(all.width, f64::max);
    let first = align * (width - all.width);
    all.path = all.path.translated(first, 0.0);
    let (mut down, mut fall) = (0.0, all.fall);
    for row in &mut rows {
        down += fall + LINE * size + row.over();
        fall = row.fall;
        all.path
            .extend(row.path.translated(align * (width - row.width), down));
    }
    Line {
        text: text.into(),
        width,
        fall: down + fall,
        ..all
    }
}

fn one_line(text: &str, size: f64, cut: Cut) -> Line {
    let pieces = parse::pieces(text).unwrap_or_else(|_| vec![Piece::Words(text.into())]);
    if let [Piece::Words(words)] = pieces.as_slice() {
        let (path, width) = shape(words, size, cut);
        return Line::new(text, path, width, size);
    }
    let mut all = Line::new(text, Path::new(), 0.0, size);
    for piece in &pieces {
        let (path, width) = match piece {
            Piece::Words(words) => shape(words, size, cut),
            Piece::Formula(nodes) => {
                let set = formula::set(nodes, size, cut.weight == Weight::SemiBold);
                all.rise = all.rise.max(set.rise);
                all.fall = all.fall.max(set.fall - DESCENT * size);
                (set.path, set.width)
            }
        };
        all.path.extend(path.translated(all.width, 0.0));
        all.width += width;
    }
    all
}

/// Says what is wrong with the formulas in a text, if something is.
pub fn check(text: &str) -> Result<()> {
    text.split('\n')
        .try_for_each(|row| parse::pieces(row).map(|_| ()))
}

/// Parts at which a line may break: at spaces that are not inside a formula. Joined with spaces they are the text again.
pub fn parts(text: &str) -> Vec<String> {
    let formulas = parse::has_formula(text);
    let mut out = vec![String::new()];
    let (mut inside, mut escaped) = (false, false);
    for c in text.chars() {
        let sign = c == '$' && !escaped;
        if sign && !formulas {
            // Alone it means itself, but on one line with another it would not.
            out.last_mut().expect("never empty").push('\\');
        }
        inside ^= sign && formulas;
        escaped = c == '\\';
        if c == ' ' && !inside {
            out.push(String::new());
        } else {
            out.last_mut().expect("never empty").push(c);
        }
    }
    out
}

/// Words in one font, as an outline and its width. What Inter lacks comes from the font of formulas, if that has it.
fn shape(text: &str, size: f64, cut: Cut) -> (Path, f64) {
    let foreign = |c: char| !has(cut, c) && glyphs::has(c);
    if !text.contains(foreign) {
        return shape_run(text, size, cut);
    }
    let (mut path, mut x) = (Path::new(), 0.0);
    let chars: Vec<char> = text.chars().collect();
    for run in chars.chunk_by(|a, b| foreign(*a) == foreign(*b)) {
        if foreign(run[0]) {
            for &c in run {
                let glyph = glyphs::sign(c, size, cut.weight == Weight::SemiBold);
                path.extend(glyph.path.translated(x, 0.0));
                x += glyph.width;
            }
        } else {
            let words: String = run.iter().collect();
            let (more, width) = shape_run(&words, size, cut);
            path.extend(more.translated(x, 0.0));
            x += width;
        }
    }
    (path, x)
}

fn shape_run(text: &str, size: f64, cut: Cut) -> (Path, f64) {
    let face = face(cut);
    let shaper = ShaperFont::new(&face.shaping);
    let mut buffer = Buffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    // Digits of one width in numbers, so that the labels of an axis are in columns. Words keep their own.
    let number = !text.chars().any(char::is_alphabetic);
    let features = [Feature::new(Tag::new(b"tnum"), u32::from(number), ..)];
    let options = ShapeOptions::new().features(&features);
    if harfrust::shape(&shaper, &mut buffer, options).is_err() {
        return (Path::new(), 0.0);
    }
    let scale = size / f64::from(face.shaping.units_per_em());
    let (mut path, mut x) = (Path::new(), 0.0);
    for (info, pos) in buffer.glyph_infos().iter().zip(buffer.glyph_positions()) {
        let at = Point::new(
            x + f64::from(pos.x_offset) * scale,
            -f64::from(pos.y_offset) * scale,
        );
        draw(&face.outlines, info.glyph_id.into(), size, at, &mut path);
        x += f64::from(pos.x_advance) * scale;
    }
    (path, x)
}

/// Adds the outline of a glyph. One that can't be read is left out.
fn draw(font: &FontRef, glyph: GlyphId, size: f64, at: Point, path: &mut Path) {
    if let Some(glyph) = font.outline_glyphs().get(glyph) {
        let mut pen = Pen {
            path,
            x: at.x,
            y: at.y,
        };
        let settings = DrawSettings::unhinted(Size::new(size as f32), LocationRef::default());
        let _ = glyph.draw(settings, &mut pen);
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
                face(w.into())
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
