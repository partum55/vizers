//! Words as outlines: Inter, built in, or another font that was asked for, shaped with its kerning. Every backend draws the same
//! curves, so a chart looks the same on a computer that has no such font. What stands between dollar signs is a formula, see
//! [`formula`].

mod fonts;
mod formula;
mod glyphs;
mod letters;
mod parse;
mod symbols;
mod system;

use harfrust::{Buffer, Feature, ShapeOptions, ShaperFont, Tag};
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, GlyphId, MetadataProvider};

use crate::color::Color;
use crate::error::Result;
use crate::geom::{Path, Point, Rect, Step};
use crate::scene::Shape;
use glyphs::Kind;
use parse::Piece;

pub use fonts::{Face, Family, Measures};
pub use letters::{Glyph, Letters, Spelled};
pub use system::About as FontAbout;

/// The height of a capital letter or a digit of Inter, per size. Others are almost as high.
pub const CAP: f64 = 0.727;
/// From one line to the next, per size.
pub const LINE: f64 = 1.25;
/// How far letters such as p go under the line, per size. Lines have room for that.
const DESCENT: f64 = 0.22;

/// How heavy letters are, from 1 to 1000. A font gives the nearest that it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Weight(pub u16);

#[allow(non_upper_case_globals)] // they are the names of weights, as `Color` has names of colours in other languages
impl Weight {
    pub const Light: Self = Self(300);
    pub const Regular: Self = Self(400);
    pub const Medium: Self = Self(500);
    pub const SemiBold: Self = Self(600);
    pub const Bold: Self = Self(700);
    pub const Black: Self = Self(900);

    pub fn is_bold(self) -> bool {
        self.0 > 550
    }
}

impl Default for Weight {
    fn default() -> Self {
        Self::Regular
    }
}

/// The letters and the signs that formulas are set in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Formulas {
    /// Those of the words around it. Beside letters that are all as wide they are of Inter.
    #[default]
    Words,
    /// Inter with the signs of Noto Sans Math.
    Sans,
    /// STIX Two, as in a scientific paper.
    Serif,
    /// The letters of another font, with the signs that go with them.
    Of(Family),
}

impl Formulas {
    fn of(self, words: Family) -> (Family, Kind) {
        let family = match self {
            Self::Words if words.face(Weight::Regular, false).fixed => Family::SANS,
            Self::Words => words,
            Self::Sans => Family::SANS,
            Self::Serif => Family::SERIF,
            Self::Of(family) => family,
        };
        let serifs = family.face(Weight::Regular, false).about.serifs;
        (family, if serifs { Kind::Serif } else { Kind::Sans })
    }
}

/// The font of ordinary letters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cut {
    pub family: Family,
    pub weight: Weight,
    pub italic: bool,
    /// Small letters as capitals of a lower height.
    pub small_caps: bool,
    pub formulas: Formulas,
}

impl Cut {
    pub(crate) fn face(self) -> &'static Face {
        self.family.face(self.weight, self.italic)
    }
}

impl Family {
    pub(crate) fn cut(self, weight: Weight) -> Cut {
        Cut {
            family: self,
            weight,
            ..Cut::default()
        }
    }
}

impl From<Weight> for Cut {
    fn from(weight: Weight) -> Self {
        Family::SANS.cut(weight)
    }
}

fn has(cut: Cut, c: char) -> bool {
    cut.face().has(c)
}

/// Text as its outline from the origin, on the baseline of its first line, to the right.
#[derive(Clone, Debug)]
pub struct Line {
    pub text: String,
    pub path: Path,
    pub spelled: Spelled,
    pub width: f64,
    /// How far it goes over the baseline: a capital letter, or what is higher.
    pub rise: f64,
    /// How far it goes under what one line of words takes.
    pub fall: f64,
    size: f64,
    /// How high a capital letter is.
    cap: f64,
}

impl Line {
    fn new(text: &str, (path, width, spelled): Shaped, size: f64, cut: Cut) -> Self {
        let cap = cut.face().cap * size;
        Self {
            text: text.into(),
            path,
            spelled,
            width,
            rise: cap,
            fall: 0.0,
            size,
            cap,
        }
    }

    /// Makes it smaller, with the left end of its baseline where it is.
    pub fn shrink(&mut self, scale: f64) {
        self.path = self.path.map(|p| Point::new(p.x * scale, p.y * scale));
        self.spelled = self.spelled.moved(scale, 0.0, Point::default());
        for length in [
            &mut self.width,
            &mut self.size,
            &mut self.rise,
            &mut self.fall,
            &mut self.cap,
        ] {
            *length *= scale;
        }
    }

    /// It as a shape from the origin; `None` if there is nothing to see.
    pub fn shape(&self, color: Color) -> Option<Shape> {
        (!self.path.is_empty()).then(|| Shape {
            text: Some(self.text.replace("\\$", "$")),
            spelled: self.spelled.clone(),
            ..Shape::filled(self.path.clone(), color)
        })
    }

    pub fn size(&self) -> f64 {
        self.size
    }

    /// How much more room it needs over the baseline than words do.
    pub fn over(&self) -> f64 {
        self.rise - self.cap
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
    all.spelled = all.spelled.moved(1.0, 0.0, Point::new(first, 0.0));
    let (mut down, mut fall) = (0.0, all.fall);
    for row in &mut rows {
        down += fall + LINE * size + row.over();
        fall = row.fall;
        let to = Point::new(align * (width - row.width), down);
        all.path.extend(row.path.translated(to.x, to.y));
        all.spelled.extend(row.spelled.moved(1.0, 0.0, to));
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
        return Line::new(text, spell(words, size, cut), size, cut);
    }
    let mut all = Line::new(text, Shaped::default(), size, cut);
    let mut sources = sources(text).into_iter();
    for piece in &pieces {
        let (path, width, spelled) = match piece {
            Piece::Words(words) => spell(words, size, cut),
            Piece::Formula(nodes) => {
                let set = formula::set(nodes, size, cut);
                all.rise = all.rise.max(set.rise);
                all.fall = all.fall.max(set.fall - DESCENT * size);
                let source = sources.next().unwrap_or_default();
                let spelled = Spelled {
                    letters: unseen(source, set.width, size, cut),
                    rest: set.path.clone(),
                };
                (set.path, set.width, spelled)
            }
        };
        all.path.extend(path.translated(all.width, 0.0));
        let to = Point::new(all.width, 0.0);
        all.spelled.extend(spelled.moved(1.0, 0.0, to));
        all.width += width;
    }
    all
}

/// The formulas in a line as they were written, with their dollar signs.
fn sources(text: &str) -> Vec<&str> {
    let mut signs = Vec::new();
    let mut escaped = false;
    for (i, c) in text.char_indices() {
        if c == '$' && !escaped {
            signs.push(i);
        }
        escaped = c == '\\' && !escaped;
    }
    let pairs = signs.as_chunks::<2>().0.iter();
    pairs.map(|[a, b]| &text[*a..=*b]).collect()
}

/// Letters that are not seen over something that has only outlines, and say what it means.
fn unseen(words: &str, width: f64, size: f64, cut: Cut) -> Vec<Letters> {
    let (_, own, letters) = shape_run(words, size, cut.face());
    letters.into_iter().map(|l| l.hide(own, width)).collect()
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

/// An outline, its width, and the same as letters.
type Shaped = (Path, f64, Spelled);

/// Words as an outline and its width.
fn shape(text: &str, size: f64, cut: Cut) -> (Path, f64) {
    let (path, width, _) = spell(text, size, cut);
    (path, width)
}

/// How high the small capitals are, of the others.
const SMALL: f64 = 0.78;

/// The same as letters too.
fn spell(text: &str, size: f64, cut: Cut) -> Shaped {
    if !cut.small_caps {
        return spell_run(text, size, cut);
    }
    let letters: Vec<char> = text.chars().collect();
    let mut all = Shaped::default();
    for run in letters.chunk_by(|a, b| a.is_lowercase() == b.is_lowercase()) {
        let words: String = run.iter().collect();
        let size = if run[0].is_lowercase() {
            SMALL * size
        } else {
            size
        };
        join(&mut all, spell_run(&words.to_uppercase(), size, cut));
    }
    all
}

fn join(all: &mut Shaped, (path, width, spelled): Shaped) {
    all.0.extend(path.translated(all.1, 0.0));
    all.2
        .extend(spelled.moved(1.0, 0.0, Point::new(all.1, 0.0)));
    all.1 += width;
}

/// What none of the fonts has: a sign of formulas, or nothing at all.
const SIGN: usize = usize::MAX;
const NONE: usize = usize::MAX - 1;

/// What is drawn in place of a letter that no font has: an empty box.
fn unknown(size: f64) -> (Path, f64) {
    let side = |x: f64, y: f64, w: f64, h: f64| {
        Path::rect(Rect::new(x * size, -y * size, w * size, h * size))
    };
    let mut path = side(0.08, 0.72, 0.44, 0.05);
    for more in [
        side(0.08, 0.05, 0.44, 0.05),
        side(0.08, 0.67, 0.05, 0.62),
        side(0.47, 0.67, 0.05, 0.62),
    ] {
        path.extend(more);
    }
    (path, 0.6 * size)
}

/// Words with each letter in the first font that has it. What none has comes from the signs of formulas, if it is there, or from
/// a font of the computer.
fn spell_run(text: &str, size: f64, cut: Cut) -> Shaped {
    let of_run = |(path, width, letters): (Path, f64, Option<Letters>)| {
        let letters = letters.into_iter().collect();
        let rest = Path::new();
        (path, width, Spelled { letters, rest })
    };
    let mut faces = cut.family.faces(cut.weight, cut.italic);
    if text.chars().all(|c| faces[0].has(c)) {
        return of_run(shape_run(text, size, faces[0]));
    }
    // The number of the font.
    let mut font = |c: char| -> usize {
        if let Some(i) = faces.iter().position(|f| f.has(c)) {
            return i;
        }
        // What is not seen anyway, such as what asks for a letter in colour.
        if c.is_whitespace()
            || c.is_control()
            || matches!(c, '\u{200b}'..='\u{200f}' | '\u{fe00}'..='\u{fe0f}')
        {
            return 0;
        }
        if glyphs::has(Kind::Sans, c) {
            return SIGN;
        }
        let Some(face) = Face::lent(c, cut.weight.is_bold()) else {
            return NONE;
        };
        faces.push(face);
        faces.len() - 1
    };
    let mut all = Shaped::default();
    let chars: Vec<(char, usize)> = text.chars().map(|c| (c, font(c))).collect();
    for run in chars.chunk_by(|a, b| a.1 == b.1) {
        if let Some(face) = faces.get(run[0].1) {
            let words: String = run.iter().map(|(c, _)| c).collect();
            join(&mut all, of_run(shape_run(&words, size, face)));
            continue;
        }
        for (c, from) in run {
            let (path, width) = if *from == SIGN {
                let glyph = glyphs::sign(Kind::Sans, *c, size, cut.weight.is_bold());
                (glyph.path, glyph.width)
            } else {
                unknown(size)
            };
            let spelled = Spelled {
                letters: unseen(c.encode_utf8(&mut [0; 4]), width, size, cut),
                rest: path.clone(),
            };
            join(&mut all, (path, width, spelled));
        }
    }
    all
}

fn shape_run(text: &str, size: f64, face: &'static Face) -> (Path, f64, Option<Letters>) {
    let shaper = ShaperFont::new(&face.shaping);
    let mut buffer = Buffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    // Digits of one width in numbers, so that the labels of an axis are in columns. Words keep their own.
    let number = !text.chars().any(char::is_alphabetic);
    let features = [Feature::new(Tag::new(b"tnum"), u32::from(number), ..)];
    let options = ShapeOptions::new().features(&features);
    if harfrust::shape(&shaper, &mut buffer, options).is_err() {
        return (Path::new(), 0.0, None);
    }
    let scale = size / face.per_em;
    let (mut path, mut x) = (Path::new(), 0.0);
    let mut row: Vec<Glyph> = Vec::new();
    for (info, pos) in buffer.glyph_infos().iter().zip(buffer.glyph_positions()) {
        let at = Point::new(
            x + f64::from(pos.x_offset) * scale,
            -f64::from(pos.y_offset) * scale,
        );
        draw(&face.outlines, info.glyph_id.into(), size, at, &mut path);
        x += f64::from(pos.x_advance) * scale;
        let start = info.cluster as usize;
        if let Some(before) = row.last_mut() {
            before.of.end = start.max(before.of.start);
        }
        row.push(Glyph {
            id: info.glyph_id as u16,
            at,
            of: start..text.len(),
        });
    }
    let letters = Letters {
        words: text.into(),
        face,
        size,
        at: Point::default(),
        turn: 0.0,
        glyphs: row,
        hidden: false,
    };
    (path, x, Some(letters))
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
            [Weight::Regular, Weight::SemiBold]
                .into_iter()
                .all(|w| Family::SANS.face(w, false).has(c))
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
