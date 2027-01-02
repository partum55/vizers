//! Lays out formulas as TeX does, by the lengths that the font of the signs gives. Variables are in the italic of the words around
//! it and numbers in their upright letters, so that a formula and its words are of one kind.

use super::glyphs::{self, Constant, Glyph, Kind, constant};
use super::parse::{Accent, Class, Letters, Node};
use super::{Cut, Family, LINE, Weight, has, shape};
use crate::geom::{Path, Rect};

/// A part of a formula that has its look and its place.
#[derive(Clone, Debug, Default)]
pub struct Part {
    pub path: Path,
    pub width: f64,
    /// How far it goes over the baseline, and under it.
    pub rise: f64,
    pub fall: f64,
    /// How far its top leans over its width: what comes above it moves to the right by this.
    slant: f64,
    /// How far the middle of its top is to the right of the middle of its width.
    lean: f64,
    /// Whether it is one letter, and indices go by the lines of the text and not by its size.
    letter: bool,
}

/// The size that things are set in.
#[derive(Clone, Copy)]
struct Setting {
    size: f64,
    /// 0 is a formula on a line of its own, 1 one in a line of text, 2 an index, 3 an index of an index.
    level: u8,
    bold: bool,
    family: Family,
    signs: Kind,
}

/// What a formula comes to in letters of this size.
pub fn set(nodes: &[Node], size: f64, cut: Cut) -> Part {
    let (family, signs) = cut.formulas.of(cut.family);
    let setting = Setting {
        size,
        level: 1,
        bold: cut.weight.is_bold(),
        family,
        signs,
    };
    let mut part = setting.row(nodes);
    // What follows is not over the last letter.
    part.width += part.slant;
    part
}

/// The sizes of indices, which are larger than those that the font asks for: slides are read from afar.
const SMALLER: [f64; 4] = [1.0, 1.0, 0.72, 0.58];

/// How much the italic of Inter leans, per height.
const LEAN: f64 = 0.165;

/// Between a base and its indices, per size.
const INDEX_GAP: f64 = 0.03;

enum Item {
    Atom(Class, Part),
    Gap(f64),
}

impl Part {
    fn of_glyph(glyph: Glyph) -> Self {
        let b = glyph.bounds();
        Self {
            path: glyph.path,
            width: glyph.width,
            rise: -b.y,
            fall: b.bottom(),
            slant: glyph.slant,
            ..Self::default()
        }
    }

    fn moved(mut self, dx: f64, down: f64) -> Self {
        self.path = self.path.translated(dx, down);
        self.rise -= down;
        self.fall += down;
        self
    }

    /// Puts another part over this one, with its left end at `x`. The width stays.
    fn put(&mut self, part: Part, x: f64, down: f64) {
        let part = part.moved(x, down);
        if !part.path.is_empty() {
            self.rise = self.rise.max(part.rise);
            self.fall = self.fall.max(part.fall);
            self.path.extend(part.path);
        }
    }

    /// Room with nothing in it, over which other parts go.
    fn blank(width: f64) -> Self {
        Self {
            width,
            rise: f64::NEG_INFINITY,
            fall: f64::NEG_INFINITY,
            ..Self::default()
        }
    }

    fn done(mut self) -> Self {
        if self.rise < -self.fall || !self.rise.is_finite() {
            (self.rise, self.fall) = (0.0, 0.0);
        }
        self
    }

    fn line(x: f64, top: f64, width: f64, thick: f64) -> Self {
        Self {
            path: Path::rect(Rect::new(x, top, width, thick)),
            rise: -top,
            fall: top + thick,
            ..Self::default()
        }
    }
}

/// The room between two parts: 1 is thin, 2 medium and 3 thick. What is negative is left out in indices.
fn room(left: Class, right: Class) -> i8 {
    use Class::*;
    let row = match left {
        Ord => [0, 1, -2, -3, 0, 0, 0, -1],
        Sum | Integral => [1, 1, 0, -3, 0, 0, 0, -1],
        Bin => [-2, -2, 0, 0, -2, 0, 0, -2],
        Rel => [-3, -3, 0, 0, -3, 0, 0, -3],
        Open => [0; 8],
        Close => [0, 1, -2, -3, 0, 0, 0, -1],
        Punct => [-1, -1, 0, -1, -1, -1, -1, -1],
        Inner => [-1, 1, -2, -3, -1, 0, -1, -1],
    };
    row[match right {
        Ord => 0,
        Sum | Integral => 1,
        Bin => 2,
        Rel => 3,
        Open => 4,
        Close => 5,
        Punct => 6,
        Inner => 7,
    }]
}

/// The letter of an alphabet that Unicode has for formulas. Some of them it had before, in other places.
fn of_alphabet(c: char, letters: Letters) -> Option<char> {
    let old = match (letters, c) {
        (Letters::Script, 'B') => 'ℬ',
        (Letters::Script, 'E') => 'ℰ',
        (Letters::Script, 'F') => 'ℱ',
        (Letters::Script, 'H') => 'ℋ',
        (Letters::Script, 'I') => 'ℐ',
        (Letters::Script, 'L') => 'ℒ',
        (Letters::Script, 'M') => 'ℳ',
        (Letters::Script, 'R') => 'ℛ',
        (Letters::Script, 'e') => 'ℯ',
        (Letters::Script, 'g') => 'ℊ',
        (Letters::Script, 'o') => 'ℴ',
        (Letters::Blackboard, 'C') => 'ℂ',
        (Letters::Blackboard, 'H') => 'ℍ',
        (Letters::Blackboard, 'N') => 'ℕ',
        (Letters::Blackboard, 'P') => 'ℙ',
        (Letters::Blackboard, 'Q') => 'ℚ',
        (Letters::Blackboard, 'R') => 'ℝ',
        (Letters::Blackboard, 'Z') => 'ℤ',
        (Letters::Fraktur, 'C') => 'ℭ',
        (Letters::Fraktur, 'H') => 'ℌ',
        (Letters::Fraktur, 'I') => 'ℑ',
        (Letters::Fraktur, 'R') => 'ℜ',
        (Letters::Fraktur, 'Z') => 'ℨ',
        _ => '\0',
    };
    if old != '\0' {
        return Some(old);
    }
    let (capitals, digits) = match letters {
        Letters::Script => (0x1d49c, None),
        Letters::Blackboard => (0x1d538, Some(0x1d7d8)),
        Letters::Fraktur => (0x1d504, None),
        _ => return None,
    };
    let code = match c {
        'A'..='Z' => capitals + (c as u32 - 'A' as u32),
        'a'..='z' => capitals + 26 + (c as u32 - 'a' as u32),
        '0'..='9' => digits? + (c as u32 - '0' as u32),
        _ => return None,
    };
    char::from_u32(code)
}

impl Setting {
    fn em(&self) -> f64 {
        self.size * SMALLER[usize::from(self.level.min(3))]
    }

    fn by(&self, which: Constant) -> f64 {
        constant(self.signs, which) * self.em()
    }

    /// One size down, for what is above and below.
    fn index(&self) -> Self {
        Self {
            level: (self.level.max(1) + 1).min(3),
            ..*self
        }
    }

    /// The thickness of lines, such as that of a fraction.
    fn rule(&self) -> f64 {
        let thick = constant(self.signs, Constant::FractionRuleThickness);
        self.em() * (thick + if self.bold { 0.045 } else { 0.0 })
    }

    fn weight(&self, bold: bool) -> Weight {
        if self.bold || bold {
            Weight::Bold
        } else {
            Weight::Regular
        }
    }

    /// The font of ordinary letters for a sign, or `None` if it is not one of those.
    fn cut(&self, c: char, letters: Letters) -> Option<Cut> {
        let is_word = c.is_alphabetic() || c.is_numeric();
        let weight = self.weight(matches!(letters, Letters::Bold | Letters::BoldItalic));
        let plain = match letters {
            Letters::Typewriter => Family::MONO,
            Letters::Sans => Family::SANS,
            _ => self.family,
        }
        .cut(weight);
        let plain_sign = ".,;!?'\"%$#&@_".contains(c);
        if !is_word && !plain_sign || !has(plain, c) {
            return None;
        }
        let capital_greek = ('\u{391}'..='\u{3a9}').contains(&c);
        let italic = match letters {
            Letters::Math => c.is_alphabetic() && !capital_greek,
            Letters::Italic | Letters::BoldItalic => is_word,
            _ => false,
        };
        let cut = Cut { italic, ..plain };
        Some(if has(cut, c) { cut } else { plain })
    }

    /// The letters of words in a formula.
    fn upright(&self) -> Cut {
        self.family.cut(self.weight(false))
    }

    fn glyph(&self, c: char) -> Glyph {
        glyphs::sign(self.signs, c, self.em(), self.bold)
    }

    /// A part with its middle on the line that fractions have theirs on.
    fn centered(&self, part: Part) -> Part {
        let down = (part.rise - part.fall) / 2.0 - self.by(Constant::AxisHeight);
        part.moved(0.0, down)
    }

    /// Letters that follow each other in one font.
    fn letters(&self, text: &str, cut: Cut) -> Part {
        let (path, width) = shape(text, self.em(), cut);
        let b = path.bounds().unwrap_or_default();
        let (rise, fall) = (-b.y, b.bottom());
        Part {
            slant: if cut.italic {
                (b.right() - width).max(0.0) + 0.02 * self.em()
            } else {
                0.0
            },
            // The middle of a leaning letter is that of its outline, and its top is further by half of its height.
            lean: if cut.italic {
                b.x + b.w / 2.0 - width / 2.0 + LEAN * (rise - fall) / 2.0
            } else {
                0.0
            },
            path,
            width,
            rise,
            fall,
            letter: true,
        }
    }

    fn symbol(&self, c: char, class: Class, letters: Letters) -> Part {
        if let Some(special) = of_alphabet(c, letters).filter(|&c| glyphs::has(self.signs, c)) {
            return Part {
                letter: true,
                ..Part::of_glyph(self.glyph(special))
            };
        }
        if let Some(cut) = self.cut(c, letters) {
            return self.letters(c.encode_utf8(&mut [0; 4]), cut);
        }
        let (em, bold) = (self.em(), self.bold || letters == Letters::Bold);
        match class {
            Class::Sum if self.level < 2 => self.centered(Part::of_glyph(glyphs::grown(
                self.signs,
                c,
                1.3 * em,
                em,
                bold,
                false,
            ))),
            Class::Integral => {
                let larger = [2.2, 1.4, 1.2, 1.2][usize::from(self.level.min(3))] * em;
                self.centered(Part::of_glyph(glyphs::sign(self.signs, c, larger, bold)))
            }
            Class::Sum => self.centered(Part::of_glyph(glyphs::sign(self.signs, c, em, bold))),
            _ if !glyphs::has(self.signs, c) => {
                self.letters(c.encode_utf8(&mut [0; 4]), self.upright())
            }
            _ => Part {
                letter: c != '√',
                ..Part::of_glyph(glyphs::sign(self.signs, c, em, bold))
            },
        }
    }

    /// Nodes beside each other.
    fn row(&self, nodes: &[Node]) -> Part {
        let mut items = Vec::new();
        let mut i = 0;
        while i < nodes.len() {
            // Letters of one font go together, so that they are kerned and digits look like a number.
            if let Node::Symbol(c, Class::Ord, letters) = nodes[i]
                && of_alphabet(c, letters).is_none()
                && let Some(cut) = self.cut(c, letters)
            {
                let mut word = String::from(c);
                while let Some(&Node::Symbol(next, Class::Ord, l)) = nodes.get(i + 1)
                    && of_alphabet(next, l).is_none()
                    && self.cut(next, l) == Some(cut)
                {
                    word.push(next);
                    i += 1;
                }
                items.push(Item::Atom(Class::Ord, self.letters(&word, cut)));
            } else {
                items.push(match &nodes[i] {
                    Node::Space(ems) => Item::Gap(ems * self.em()),
                    node => Item::Atom(class(node), self.node(node)),
                });
            }
            i += 1;
        }
        self.join(items)
    }

    /// Puts parts beside each other, with the room that belongs between them.
    fn join(&self, mut items: Vec<Item>) -> Part {
        // A sign such as a minus that has nothing to its left or right belongs to the number.
        let mut last: Option<usize> = None;
        for i in 0..items.len() {
            let Item::Atom(class, _) = items[i] else {
                continue;
            };
            let before = last.map(|l| match items[l] {
                Item::Atom(c, _) => c,
                Item::Gap(_) => Class::Ord,
            });
            use Class::*;
            if class == Bin
                && matches!(
                    before,
                    None | Some(Sum | Integral | Bin | Rel | Open | Punct)
                )
            {
                if let Item::Atom(class, _) = &mut items[i] {
                    *class = Ord;
                }
            } else if matches!(class, Rel | Close | Punct)
                && before == Some(Bin)
                && let Some(Item::Atom(class, _)) = last.and_then(|l| items.get_mut(l))
            {
                *class = Ord;
            }
            last = Some(i);
        }
        let mut all = Part::blank(0.0);
        let mut before: Option<Class> = None;
        let count = items.len();
        for (i, item) in items.into_iter().enumerate() {
            match item {
                Item::Gap(width) => all.width += width,
                Item::Atom(class, part) => {
                    let gap = before.map_or(0, |b| room(b, class));
                    if gap > 0 || self.level < 2 {
                        all.width += [0.0, 3.0, 4.0, 5.0][usize::from(gap.unsigned_abs())] / 18.0
                            * self.em();
                    }
                    if gap == 0 {
                        // Not over the top of a letter that leans.
                        all.width += all.slant;
                    }
                    (all.slant, all.letter) = (part.slant, part.letter && count == 1);
                    all.lean = if count == 1 { part.lean } else { 0.0 };
                    let (x, width) = (all.width, part.width);
                    all.put(part, x, 0.0);
                    all.width += width;
                    before = Some(class);
                }
            }
            if i + 1 == count {
                break;
            }
        }
        all.done()
    }

    fn node(&self, node: &Node) -> Part {
        match node {
            Node::Symbol(c, class, letters) => self.symbol(*c, *class, *letters),
            Node::Name { name, .. } => self.letters(name, self.upright()),
            Node::Words(words) => self.letters(words, self.upright()),
            Node::Group(nodes) => self.row(nodes),
            Node::Space(ems) => Part {
                width: ems * self.em(),
                ..Part::default()
            },
            Node::Scripts { base, below, above } => {
                let index = |n: &Option<Box<Node>>| n.as_ref().map(|n| self.index().node(n));
                let (below, above) = (index(below), index(above));
                if self.takes_limits(base) {
                    self.limits(self.node(base), above, below)
                } else {
                    self.indices(base, below, above)
                }
            }
            Node::Fraction {
                over,
                under,
                fences,
                line,
                level,
            } => {
                let outer = Self {
                    level: level.unwrap_or(self.level),
                    ..*self
                };
                let inner = if outer.level == 0 {
                    Self { level: 1, ..outer }
                } else {
                    outer.index()
                };
                let line = line.map(|l| l * self.size / 10.0);
                let fraction = outer.fraction(inner.row(over), inner.row(under), line);
                if matches!(fences, (None, None)) {
                    return fraction;
                }
                outer.fenced(&[fences.0, fences.1], vec![fraction])
            }
            Node::Root { degree, of } => {
                let degree = (!degree.is_empty()).then(|| Self { level: 3, ..*self }.row(degree));
                self.root(self.row(of), degree)
            }
            Node::Accented { accent, of, under } => self.accented(*accent, self.node(of), *under),
            Node::Fenced { fences, parts } => {
                self.fenced(fences, parts.iter().map(|p| self.row(p)).collect())
            }
            Node::Fence(fence, high, _) => {
                let fence = fence.map(|c| self.fence(c, high * self.em()));
                fence.unwrap_or_default()
            }
            Node::Stacked { on, over, under } => {
                let small = |nodes: &[Node]| (!nodes.is_empty()).then(|| self.index().row(nodes));
                self.limits(self.row(on), small(over), small(under))
            }
            Node::Rows(rows) => {
                let parts: Vec<Part> = rows.iter().map(|r| self.row(r)).collect();
                let width = parts.iter().map(|p| p.width).fold(0.0, f64::max);
                let mut all = Part::blank(width);
                let mut down = 0.0;
                let mut last: Option<f64> = None;
                for part in parts {
                    if let Some(fall) = last {
                        let gap = 0.15 * self.em();
                        down += (fall + part.rise + gap).max((LINE - 0.15) * self.em());
                    }
                    last = Some(part.fall);
                    let x = (width - part.width) / 2.0;
                    all.put(part, x, down);
                }
                self.centered(all.done())
            }
            Node::Hidden(nodes) => Part {
                path: Path::new(),
                ..self.row(nodes)
            },
            Node::Lapped(nodes, left) => {
                let part = self.row(nodes);
                let width = part.width;
                Part {
                    width: 0.0,
                    slant: 0.0,
                    ..part.moved(if *left { -width } else { 0.0 }, 0.0)
                }
            }
            Node::Bold(nodes) => Self {
                bold: true,
                ..*self
            }
            .row(nodes),
        }
    }

    /// Whether the indices of this stand over and under it.
    fn takes_limits(&self, base: &Node) -> bool {
        match base {
            Node::Symbol(_, Class::Sum, _) => true,
            Node::Name { limits, .. } => *limits,
            Node::Accented {
                accent: Accent::Mark { mark, .. },
                ..
            } => matches!(mark, '\u{23de}' | '\u{23df}'),
            _ => false,
        }
    }

    /// Something with small things over and under its middle.
    fn limits(&self, base: Part, above: Option<Part>, below: Option<Part>) -> Part {
        let widest = [&above, &below].into_iter().flatten().map(|p| p.width);
        let width = widest.fold(base.width, f64::max);
        let (rise, fall, slant) = (base.rise, base.fall, base.slant);
        let mut all = Part::blank(width);
        let x = (width - base.width) / 2.0;
        all.put(base, x, 0.0);
        let gap = 0.13 * self.em();
        if let Some(part) = above {
            let (x, up) = (
                (width - part.width + slant) / 2.0,
                rise + gap + part.fall.max(0.0),
            );
            all.put(part, x, -up);
        }
        if let Some(part) = below {
            let (x, down) = (
                (width - part.width - slant) / 2.0,
                fall.max(0.0) + gap + part.rise,
            );
            all.put(part, x, down);
        }
        all.done()
    }

    fn indices(&self, base: &Node, below: Option<Part>, above: Option<Part>) -> Part {
        let integral = matches!(base, Node::Symbol(_, Class::Integral, _));
        let base = self.node(base);
        let by = |which| self.by(which);
        // A letter has its indices at heights that are the same for all letters, and what is large at its ends.
        let (mut up, mut down) = if base.letter {
            (0.0, 0.0)
        } else if integral {
            (base.rise - 0.42 * self.em(), base.fall - 0.05 * self.em())
        } else {
            (
                base.rise - by(Constant::SuperscriptBaselineDropMax),
                base.fall + by(Constant::SubscriptBaselineDropMin),
            )
        };
        if let Some(part) = &above {
            up = up
                .max(by(Constant::SuperscriptShiftUp))
                .max(part.fall + by(Constant::SuperscriptBottomMin));
        }
        if let Some(part) = &below {
            down = down
                .max(by(Constant::SubscriptShiftDown))
                .max(part.rise - by(Constant::SubscriptTopMax));
        }
        if let (Some(a), Some(b)) = (&above, &below) {
            let gap = (up - a.fall) - (b.rise - down);
            let short = by(Constant::SubSuperscriptGapMin) - gap;
            if short > 0.0 {
                // First the upper one goes up, as far as it may, and then the lower one down.
                let most = by(Constant::SuperscriptBottomMaxWithSubscript) - (up - a.fall);
                let more = short.min(most.max(0.0));
                up += more;
                down += short - more;
            }
        }
        let gap = INDEX_GAP * self.em();
        let (width, slant) = (base.width, base.slant);
        let mut all = base;
        let mut right = width;
        if let Some(part) = above {
            // The width of an integral goes to its top.
            let x = width + if integral { 0.0 } else { slant + gap };
            right = right.max(x + part.width + part.slant);
            all.put(part, x, -up);
        }
        if let Some(part) = below {
            let x = width
                + if integral {
                    -0.5 * slant - 0.12 * self.em()
                } else {
                    gap
                };
            right = right.max(x + part.width + part.slant);
            all.put(part, x, down);
        }
        Part {
            width: right + by(Constant::SpaceAfterScript),
            slant: 0.0,
            lean: 0.0,
            letter: false,
            ..all
        }
    }

    /// `line` is the thickness of the line, if it is not the usual.
    fn fraction(&self, over: Part, under: Part, line: Option<f64>) -> Part {
        let thick = line.unwrap_or_else(|| self.rule());
        let axis = self.by(Constant::AxisHeight);
        let display = self.level == 0;
        let pick = |a, b| self.by(if display { a } else { b });
        let gap = if thick > 0.0 {
            pick(
                Constant::FractionNumDisplayStyleGapMin,
                Constant::FractionNumeratorGapMin,
            ) + 0.03 * self.em()
        } else {
            0.5 * pick(Constant::StackDisplayStyleGapMin, Constant::StackGapMin)
        };
        let up = (axis + thick / 2.0 + gap + over.fall).max(pick(
            Constant::FractionNumeratorDisplayStyleShiftUp,
            Constant::FractionNumeratorShiftUp,
        ));
        let down = (under.rise + gap + thick / 2.0 - axis).max(pick(
            Constant::FractionDenominatorDisplayStyleShiftDown,
            Constant::FractionDenominatorShiftDown,
        ));
        let (beside, longer) = (0.08 * self.em(), 0.06 * self.em());
        let wide = |p: &Part| p.width + p.slant;
        let long = wide(&over).max(wide(&under)) + 2.0 * longer;
        let mut all = Part::blank(long + 2.0 * beside);
        let middle = all.width / 2.0;
        let (x, y) = (middle - wide(&over) / 2.0, middle - wide(&under) / 2.0);
        all.put(over, x, -up);
        all.put(under, y, down);
        if thick > 0.0 {
            all.put(
                Part::line(0.0, 0.0, long, thick),
                beside,
                -axis - thick / 2.0,
            );
        }
        all.done()
    }

    fn root(&self, of: Part, degree: Option<Part>) -> Part {
        let thick = self.rule();
        let gap = self.by(Constant::RadicalVerticalGap);
        let em = self.em();
        // At least as high as a small letter, so that the signs of a formula are alike.
        let (rise, fall) = (of.rise.max(0.56 * em), of.fall.max(0.0));
        let sign = glyphs::grown(
            self.signs,
            '√',
            rise + fall + gap + thick,
            em,
            self.bold,
            false,
        );
        let b = sign.bounds();
        // What the sign is higher than it has to be goes over and under.
        let spare = (b.h - (rise + fall + gap + thick)).max(0.0);
        let top = -(rise + gap + thick + spare / 2.0);
        let mut all = Part::blank(0.0);
        let mut x = 0.0;
        if let Some(degree) = degree {
            let up = -(top + b.h) + 0.56 * b.h + degree.fall.max(0.0);
            let over = 0.47 * em;
            x = (degree.width - over).max(0.0);
            let at = (over - degree.width).max(0.0) + 0.04 * em;
            all.put(degree, at, -up);
        }
        let sign_down = top - b.y;
        let corner = x + b.right();
        all.put(Part::of_glyph(sign), x, sign_down);
        let (width, slant) = (of.width, of.slant);
        let inside = corner + 0.04 * em;
        all.put(of, inside, 0.0);
        let end = inside + width + slant + 0.05 * em;
        // The line begins inside of the sign, so that there is no seam.
        let start = corner - thick;
        all.put(Part::line(start, top, end - start, thick), 0.0, 0.0);
        all.width = end + 0.05 * em;
        all.done()
    }

    fn accented(&self, accent: Accent, of: Part, under: bool) -> Part {
        let em = self.em();
        let (width, lean) = (of.width, of.lean);
        let (rise, fall) = (of.rise, of.fall);
        let thick = self.rule();
        let gap = 0.12 * em;
        let mut all = of;
        match accent {
            Accent::Line => {
                let y = if under {
                    fall.max(0.0) + gap
                } else {
                    -rise - gap - thick
                };
                all.put(Part::line(0.0, y, width + all.slant, thick), 0.0, 0.0);
            }
            Accent::Mark { mark, wide } => {
                let stretched = matches!(
                    mark,
                    '\u{20d7}' | '\u{20d6}' | '\u{20e1}' | '\u{23de}' | '\u{23df}'
                );
                let glyph = if wide && stretched {
                    glyphs::grown(self.signs, mark, width, em, self.bold, true)
                } else if wide {
                    glyphs::within(self.signs, mark, width, em, self.bold)
                } else {
                    glyphs::sign(self.signs, mark, em, self.bold)
                };
                let b = glyph.bounds();
                let x = width / 2.0 + lean - (b.x + b.w / 2.0);
                let down = if under {
                    fall.max(0.0) + 0.5 * gap - b.y
                } else if stretched && wide {
                    -rise - 0.5 * gap - b.bottom()
                } else {
                    // Drawn to stand over a small letter.
                    -(rise - self.by(Constant::AccentBaseHeight)).max(0.0)
                };
                let (rise, fall) = (all.rise, all.fall);
                all.put(Part::of_glyph(glyph), x, down);
                (all.rise, all.fall) = (all.rise.max(rise), all.fall.max(fall));
            }
        }
        Part {
            letter: false,
            ..all
        }
    }

    fn fence(&self, c: char, high: f64) -> Part {
        self.centered(Part::of_glyph(glyphs::grown(
            self.signs,
            c,
            high,
            self.em(),
            self.bold,
            false,
        )))
    }

    /// Parts with fences before, between and after them.
    fn fenced(&self, fences: &[Option<char>], parts: Vec<Part>) -> Part {
        let axis = self.by(Constant::AxisHeight);
        let half = parts
            .iter()
            .map(|p| (p.rise - axis).max(p.fall + axis))
            .fold(0.0, f64::max);
        // Brackets may be a little shorter than what is between them, as in TeX.
        let high = (2.0 * half * 0.92).max(2.0 * half - 0.4 * self.em());
        let mut items = Vec::new();
        let mut parts = parts.into_iter();
        for (i, fence) in fences.iter().enumerate() {
            let class = if i == 0 {
                Class::Open
            } else if i + 1 == fences.len() {
                Class::Close
            } else {
                Class::Rel
            };
            if let Some(c) = fence {
                items.push(Item::Atom(class, self.fence(*c, high)));
            }
            items.extend(parts.next().map(|p| Item::Atom(Class::Ord, p)));
        }
        self.join(items)
    }
}

fn class(node: &Node) -> Class {
    match node {
        Node::Symbol(_, class, _) | Node::Fence(_, _, class) => *class,
        Node::Name { .. } => Class::Sum,
        Node::Scripts { base, .. } => class(base),
        Node::Fraction { fences, .. } if fences.0.is_none() => Class::Inner,
        Node::Fenced { .. } => Class::Inner,
        Node::Stacked { on, .. } | Node::Bold(on) if on.len() == 1 => class(&on[0]),
        _ => Class::Ord,
    }
}

#[cfg(test)]
mod tests {
    use super::super::parse::formula;
    use super::*;

    fn part(text: &str) -> Part {
        set(&formula(text).unwrap(), 10.0, Cut::default())
    }

    fn width(text: &str) -> f64 {
        part(text).width
    }

    #[test]
    fn signs_have_room_and_a_minus_before_a_number_has_none() {
        assert!(width("a+b") > width("a{+}b") + 4.0);
        assert!(width("a=b") > width("a{=}b") + 5.0);
        assert!((width("-5") - width("{-}5")).abs() < 1e-9);
        assert!((width("x=-5") - width("x={-}5")).abs() < 1e-9);
        assert!((width("(-5)") - width("({-}5)")).abs() < 1e-9);
        // In an index there is none either.
        assert!((width("x_{i+1}") - width("x_{i{+}1}")).abs() < 0.5);
        assert!(width(r"\sin x") > width(r"{\sin}x") + 1.0);
        assert!((width(r"a\quad b") - width("ab") - 10.0).abs() < 0.5);
    }

    #[test]
    fn numbers_and_names_are_words() {
        assert_eq!(width("2026"), shape("2026", 10.0, Cut::default()).1);
        assert_eq!(width(r"\mathrm{max}"), shape("max", 10.0, Cut::default()).1);
        assert!(width("x") != width(r"\mathrm{x}"));
        assert!(width(r"\mathbf{x}") != width(r"\mathrm{x}"));
    }

    #[test]
    fn indices_stand_over_and_under() {
        let (x, up, down, both) = (part("x"), part("x^2"), part("x_2"), part("x^2_2"));
        assert!(up.rise > x.rise + 1.0 && up.fall <= x.fall + 1e-9);
        assert!(down.fall > x.fall + 1.0 && down.rise <= x.rise + 1e-9);
        assert!(both.width < up.width + down.width - x.width);
        // At one height for all small letters.
        assert!((part("a^2").rise - part("x^2").rise).abs() < 1e-9);
        // Indices of indices get smaller, and not without end.
        let deep = part("x^{x^{x^{x^{x}}}}");
        assert!(deep.rise < 40.0);
    }

    #[test]
    fn fractions_and_roots_are_as_high_as_what_is_in_them() {
        let axis = 10.0 * constant(Kind::Sans, Constant::AxisHeight);
        let f = part(r"\frac{a}{b}");
        assert!(f.rise > 8.0 && f.fall > 2.0, "{f:?}");
        assert!(part(r"\dfrac{a}{b}").rise > f.rise + 1.0);
        let line = part(r"\frac{abcdef}{b}").path.bounds().unwrap();
        assert!(line.w > width("abcdef") * 0.7);
        assert!(part(r"\binom{n}{k}").width > f.width + 3.0);
        let high = part(r"\left(\frac{\frac{a}{b}}{\frac{c}{d}}\right)");
        assert!(high.rise - axis > part("(").rise);
        let small = part(r"\sqrt{x}");
        assert!(part(r"\sqrt{\dfrac{a}{b}}").rise > small.rise + 4.0);
        assert!(part(r"\sqrt[3]{x}").width >= small.width);
    }

    #[test]
    fn limits_stand_over_and_under_a_sum_and_beside_an_integral() {
        let (sum, with) = (part(r"\sum"), part(r"\sum_{i=0}^{n}"));
        assert!(with.rise > sum.rise + 5.0 && with.fall > sum.fall + 5.0);
        assert!(with.width < sum.width + 12.0);
        let (int, with) = (part(r"\int"), part(r"\int_0^1"));
        assert!(with.width > int.width + 0.5);
        assert!(part(r"\lim_{x \to 0}").fall > 5.0);
        assert!(part(r"\underbrace{a+b}_{2}").fall > part(r"\underbrace{a+b}").fall + 4.0);
    }

    #[test]
    fn cyrillic_and_greek_have_letters() {
        for text in [
            "v_{макс}",
            r"\text{якщо } x",
            r"\alpha\Omega\varphi",
            "швидкість",
        ] {
            let p = part(text);
            assert!(!p.path.is_empty() && p.width > 5.0, "{text}");
        }
        assert!(part(r"\mathbb{R}\mathcal{L}\mathfrak{g}\mathtt{x}").width > 20.0);
    }

    #[test]
    fn every_name_has_a_look() {
        for (name, c, _) in super::super::symbols::SYMBOLS {
            let p = part(&format!("\\{name}"));
            assert!(!p.path.is_empty() || p.width > 0.0, "{name} {c}");
            assert!(p.rise.is_finite() && p.fall.is_finite(), "{name}");
        }
    }

    #[test]
    fn nothing_is_nothing() {
        for text in ["", "{}", r"\hspace{0}", r"\phantom{}"] {
            let p = part(text);
            assert!(p.path.is_empty() && p.width.abs() < 1e-9, "{text}: {p:?}");
            assert_eq!((p.rise, p.fall), (0.0, 0.0));
        }
        assert!(part(r"\phantom{x}").width > 3.0);
    }
}
