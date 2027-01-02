//! Formulas as a tree: what stands between dollar signs, in the part of LaTeX that matplotlib's mathtext takes.

use super::symbols::SYMBOLS;
use crate::error::{Error, Result};

/// What a symbol is to its neighbours: this decides the room between them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Ord,
    /// A large operator with its limits over and under it.
    Sum,
    /// One with the limits beside it.
    Integral,
    Bin,
    Rel,
    Open,
    Close,
    Punct,
    Inner,
}

/// The letters that a part of a formula is in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Letters {
    /// Italic for variables, upright for the rest.
    #[default]
    Math,
    Roman,
    Italic,
    Bold,
    BoldItalic,
    Typewriter,
    Sans,
    Script,
    Blackboard,
    Fraktur,
}

/// What stands over or under something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accent {
    /// A combining mark, which grows with what it stands on if `wide`.
    Mark { mark: char, wide: bool },
    /// A line as long as what it stands on.
    Line,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Symbol(char, Class, Letters),
    /// A name such as `sin`. `limits` says that what is below it stands under it, as with `lim`.
    Name {
        name: String,
        limits: bool,
    },
    /// Ordinary words, with their spaces.
    Words(String),
    /// Part of a formula in braces.
    Group(Vec<Node>),
    /// In ems.
    Space(f64),
    Scripts {
        base: Box<Node>,
        below: Option<Box<Node>>,
        above: Option<Box<Node>>,
    },
    Fraction {
        over: Vec<Node>,
        under: Vec<Node>,
        fences: (Option<char>, Option<char>),
        /// The thickness of the line, where it is not that of the font.
        line: Option<f64>,
        /// How large it is: 0 is as in a line of its own, 1 as in a line of text, 2 and 3 as in an index.
        level: Option<u8>,
    },
    Root {
        degree: Vec<Node>,
        of: Vec<Node>,
    },
    Accented {
        accent: Accent,
        of: Box<Node>,
        under: bool,
    },
    /// Fences as high as what is between them: `\left(`, parts parted by `\middle|`, and `\right)`.
    Fenced {
        fences: Vec<Option<char>>,
        parts: Vec<Vec<Node>>,
    },
    /// A fence of a height in ems, such as `\big(`.
    Fence(Option<char>, f64, Class),
    /// Something small over or under something else.
    Stacked {
        on: Vec<Node>,
        over: Vec<Node>,
        under: Vec<Node>,
    },
    /// Short lines over each other.
    Rows(Vec<Vec<Node>>),
    /// Takes room and is not drawn.
    Hidden(Vec<Node>),
    /// Is drawn and takes no room; `left` says that it ends here, and does not begin.
    Lapped(Vec<Node>, bool),
    /// In bold letters and signs.
    Bold(Vec<Node>),
}

/// Text in pieces: words, and formulas between dollar signs.
#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    Words(String),
    Formula(Vec<Node>),
}

/// Whether there is a formula in it, as matplotlib sees it: an even number of dollar signs, without those after a backslash.
pub fn has_formula(text: &str) -> bool {
    let signs = dollars(text).count();
    signs > 0 && signs.is_multiple_of(2)
}

/// Where the dollar signs are that begin or end a formula.
fn dollars(text: &str) -> impl Iterator<Item = usize> + '_ {
    let bytes = text.as_bytes();
    (0..bytes.len()).filter(move |&i| bytes[i] == b'$' && (i == 0 || bytes[i - 1] != b'\\'))
}

/// Cuts text at the dollar signs. Without a formula, all of it is words.
pub fn pieces(text: &str) -> Result<Vec<Piece>> {
    let words = |t: &str| Piece::Words(t.replace("\\$", "$"));
    if !has_formula(text) {
        return Ok(vec![words(text)]);
    }
    let mut out = Vec::new();
    let mut from = 0;
    for (i, at) in dollars(text).chain([text.len()]).enumerate() {
        let part = &text[from..at];
        if i % 2 == 1 {
            out.push(Piece::Formula(formula(part)?));
        } else if !part.is_empty() {
            out.push(words(part));
        }
        from = (at + 1).min(text.len());
    }
    Ok(out)
}

/// Reads what is between two dollar signs.
pub fn formula(text: &str) -> Result<Vec<Node>> {
    let mut parser = Parser {
        text,
        at: 0,
        letters: Letters::Math,
        depth: 0,
    };
    let nodes = parser.list(End::Text)?;
    Ok(nodes)
}

/// Where a list of nodes ends.
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    Text,
    Brace,
    Bracket,
    /// `\right` or `\middle`, which stays to be read.
    Fence,
    /// `\\` or a brace, which stays to be read.
    Row,
}

/// Deeper formulas than this are mistakes, or meant to fill the memory.
const DEEPEST: usize = 60;

struct Parser<'a> {
    text: &'a str,
    at: usize,
    letters: Letters,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn rest(&self) -> &'a str {
        &self.text[self.at..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.at += c.len_utf8();
        Some(c)
    }

    fn skip_spaces(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.next();
        }
    }

    fn wrong(&self, what: &str) -> Error {
        Error::value(format!("{what} in the formula ${}$", self.text))
    }

    /// The name after a backslash: letters, or one sign.
    fn command(&mut self) -> Result<&'a str> {
        let rest = self.rest();
        let letters = rest.len()
            - rest
                .trim_start_matches(|c: char| c.is_ascii_alphabetic())
                .len();
        let long = match rest.chars().next() {
            Some(c) if letters == 0 => c.len_utf8(),
            Some(_) => letters,
            None => return Err(self.wrong("nothing after a backslash")),
        };
        self.at += long;
        Ok(&rest[..long])
    }

    /// The command that comes next, which stays to be read.
    fn ahead(&self) -> Option<&'a str> {
        let mut ahead = Parser { ..*self };
        (ahead.next() == Some('\\')).then(|| ahead.command().ok())?
    }

    fn list(&mut self, end: End) -> Result<Vec<Node>> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return Err(self.wrong("too many braces in each other"));
        }
        let letters = self.letters;
        let mut out = Vec::new();
        loop {
            self.skip_spaces();
            let Some(c) = self.peek() else {
                // matplotlib closes a brace that the end of the formula leaves open.
                if !matches!(end, End::Text | End::Brace) {
                    return Err(self.wrong(match end {
                        End::Fence => "a \\left without its \\right",
                        _ => "something that is not closed",
                    }));
                }
                break;
            };
            match (c, end) {
                ('}', End::Brace) | (']', End::Bracket) => {
                    self.next();
                    break;
                }
                ('}', End::Row) => break,
                ('}', _) => return Err(self.wrong("a } without its {")),
                ('\\', End::Fence) if matches!(self.ahead(), Some("right" | "middle")) => break,
                ('\\', End::Row) if self.ahead() == Some("\\") => break,
                _ => {}
            }
            if let Some(node) = self.scripted()? {
                out.push(node);
            }
        }
        self.letters = letters;
        self.depth -= 1;
        Ok(out)
    }

    /// Something with what stands below and above it.
    fn scripted(&mut self) -> Result<Option<Node>> {
        let base = match self.peek() {
            Some('_' | '^' | '\'') => Node::Group(Vec::new()),
            _ => match self.node()? {
                Some(node) => node,
                None => return Ok(None),
            },
        };
        let (mut below, mut above) = (None, None);
        let mut primes = Vec::new();
        loop {
            self.skip_spaces();
            match self.peek() {
                Some('\'') => {
                    self.next();
                    primes.push(Node::Symbol('\u{2032}', Class::Ord, Letters::Roman));
                }
                Some(sign @ ('_' | '^')) => {
                    self.next();
                    let place = if sign == '_' { &mut below } else { &mut above };
                    if place.is_some() {
                        return Err(self.wrong(if sign == '_' {
                            "two indices below"
                        } else {
                            "two powers"
                        }));
                    }
                    *place = Some(Box::new(self.argument()?));
                }
                _ => break,
            }
        }
        if !primes.is_empty() {
            primes.extend(above.take().map(|a| *a));
            above = Some(Box::new(Node::Group(primes)));
        }
        Ok(Some(if below.is_none() && above.is_none() {
            base
        } else {
            Node::Scripts {
                base: Box::new(base),
                below,
                above,
            }
        }))
    }

    /// What a command or an index takes: a group, or the next thing.
    fn argument(&mut self) -> Result<Node> {
        self.skip_spaces();
        match self.peek() {
            None | Some('}' | '_' | '^') => Err(self.wrong("something is missing")),
            _ => match self.node()? {
                Some(node) => Ok(node),
                None => self.argument(),
            },
        }
    }

    /// A group in braces, or the next thing as one.
    fn group(&mut self) -> Result<Vec<Node>> {
        Ok(match self.argument()? {
            Node::Group(nodes) => nodes,
            node => vec![node],
        })
    }

    /// The characters between two braces, as they stand.
    fn raw(&mut self) -> Result<&'a str> {
        self.skip_spaces();
        if self.next() != Some('{') {
            return Err(self.wrong("a { is missing"));
        }
        let from = self.at;
        let mut open = 1;
        while let Some(c) = self.next() {
            match c {
                '\\' => {
                    self.next();
                }
                '{' => open += 1,
                '}' => open -= 1,
                _ => {}
            }
            if open == 0 {
                return Ok(&self.text[from..self.at - 1]);
            }
        }
        Err(self.wrong("something that is not closed"))
    }

    /// A fence; `.` is none.
    fn fence(&mut self) -> Result<Option<char>> {
        self.skip_spaces();
        let found = match self.next() {
            Some('\\') => {
                let name = self.command()?;
                match name {
                    "{" | "lbrace" | "leftbrace" => Some('{'),
                    "}" | "rbrace" | "rightbrace" => Some('}'),
                    "|" | "Vert" | "lVert" | "rVert" | "Vertbar" => Some('‖'),
                    "vert" | "lvert" | "rvert" => Some('|'),
                    "lbrack" => Some('['),
                    "rbrack" => Some(']'),
                    "leftparen" => Some('('),
                    "rightparen" => Some(')'),
                    "backslash" => Some('\\'),
                    "lgroup" => Some('⟮'),
                    "rgroup" => Some('⟯'),
                    _ => symbol(name).map(|s| s.0).filter(|&c| {
                        matches!(c, '⌈' | '⌉' | '⌊' | '⌋' | '⟨' | '⟩' | '⟦' | '⟧')
                            || ('\u{2190}'..='\u{21ff}').contains(&c)
                    }),
                }
            }
            Some('.') => return Ok(None),
            Some('<') => Some('⟨'),
            Some('>') => Some('⟩'),
            Some(c @ ('(' | ')' | '[' | ']' | '|' | '/' | '⟨' | '⟩' | '‖')) => Some(c),
            _ => None,
        };
        found
            .map(Some)
            .ok_or_else(|| self.wrong("a \\left, \\right or the like without a bracket"))
    }

    /// A fence in braces, which may be empty.
    fn fence_in_braces(&mut self) -> Result<Option<char>> {
        let inside = self.raw()?.trim();
        if inside.is_empty() {
            return Ok(None);
        }
        Parser {
            text: inside,
            at: 0,
            ..*self
        }
        .fence()
    }

    /// One thing without its indices; `None` for what only changes the letters.
    fn node(&mut self) -> Result<Option<Node>> {
        let letters = self.letters;
        let sign = |c, class| Some(Node::Symbol(c, class, letters));
        Ok(match self.next() {
            None => None,
            Some('{') => Some(Node::Group(self.list(End::Brace)?)),
            Some('\\') => return self.after_backslash(),
            Some('~') => Some(Node::Space(1.0 / 3.0)),
            Some('-') => sign('−', Class::Bin),
            Some('*') => sign('∗', Class::Bin),
            Some('+') => sign('+', Class::Bin),
            Some('/') => sign('/', Class::Ord),
            Some(c @ ('=' | '<' | '>' | ':')) => sign(c, Class::Rel),
            Some(c @ ('(' | '[')) => sign(c, Class::Open),
            Some(c @ (')' | ']')) => sign(c, Class::Close),
            Some(c @ ('!' | '?')) => sign(c, Class::Close),
            Some(c @ (',' | ';')) => sign(c, Class::Punct),
            Some(c @ ('#' | '%')) => {
                return Err(self.wrong(&format!("write \\{c} for a {c}")));
            }
            Some(c) => sign(c, class_of(c)),
        })
    }

    /// Nodes in other letters.
    fn in_letters(&mut self, letters: Letters) -> Result<Node> {
        let before = std::mem::replace(&mut self.letters, letters);
        let nodes = self.group();
        self.letters = before;
        Ok(Node::Group(nodes?))
    }

    fn after_backslash(&mut self) -> Result<Option<Node>> {
        let name = self.command()?;
        if let Some(width) = space(name) {
            return Ok(Some(Node::Space(width)));
        }
        if let Some(letters) = letters(name) {
            self.letters = letters;
            return Ok(None);
        }
        if let Some(letters) = name.strip_prefix("math").and_then(letters) {
            return self.in_letters(letters).map(Some);
        }
        if let Some((mark, wide, under)) = accent(name) {
            let of = Box::new(self.argument()?);
            let accent = Accent::Mark { mark, wide };
            return Ok(Some(Node::Accented { accent, of, under }));
        }
        if FUNCTIONS.contains(&name) || LIMITS.contains(&name) {
            let name = match name {
                "liminf" => "lim\u{2009}inf",
                "limsup" => "lim\u{2009}sup",
                name => name,
            };
            return Ok(Some(Node::Name {
                name: name.into(),
                limits: LIMITS.iter().any(|l| name.starts_with(l)),
            }));
        }
        if let Some((high, class)) = big(name) {
            return Ok(Some(Node::Fence(self.fence()?, high, class)));
        }
        let fraction = |over, under, level| Node::Fraction {
            over,
            under,
            fences: (None, None),
            line: None,
            level,
        };
        Ok(Some(match name {
            "frac" => fraction(self.group()?, self.group()?, None),
            "dfrac" => fraction(self.group()?, self.group()?, Some(0)),
            "tfrac" => fraction(self.group()?, self.group()?, Some(1)),
            "binom" => Node::Fraction {
                over: self.group()?,
                under: self.group()?,
                fences: (Some('('), Some(')')),
                line: Some(0.0),
                level: None,
            },
            "genfrac" => {
                let fences = (self.fence_in_braces()?, self.fence_in_braces()?);
                let line = self.raw()?.trim().trim_end_matches("pt").trim();
                let line = line.parse().ok().filter(|l: &f64| (0.0..=10.0).contains(l));
                let line = line.ok_or_else(|| self.wrong("\\genfrac without a thickness"))?;
                let level =
                    match self.raw()?.trim() {
                        "" => None,
                        level => Some(level.parse().ok().filter(|l| *l <= 3).ok_or_else(|| {
                            self.wrong("\\genfrac with a style that is not 0 to 3")
                        })?),
                    };
                Node::Fraction {
                    over: self.group()?,
                    under: self.group()?,
                    fences,
                    line: Some(line),
                    level,
                }
            }
            "sqrt" => {
                self.skip_spaces();
                let degree = if self.peek() == Some('[') {
                    self.next();
                    self.list(End::Bracket)?
                } else {
                    Vec::new()
                };
                Node::Root {
                    degree,
                    of: self.group()?,
                }
            }
            "overline" | "underline" => Node::Accented {
                accent: Accent::Line,
                under: name == "underline",
                of: Box::new(self.argument()?),
            },
            "overset" | "underset" | "stackrel" => {
                let (small, on) = (self.group()?, self.group()?);
                let (over, under) = if name == "underset" {
                    (Vec::new(), small)
                } else {
                    (small, Vec::new())
                };
                Node::Stacked { on, over, under }
            }
            "substack" => {
                self.skip_spaces();
                if self.next() != Some('{') {
                    return Err(self.wrong("a { is missing"));
                }
                let mut rows = vec![self.list(End::Row)?];
                while self.next() == Some('\\') {
                    self.command()?;
                    rows.push(self.list(End::Row)?);
                }
                Node::Rows(rows)
            }
            "left" => {
                let mut fences = vec![self.fence()?];
                let mut parts = Vec::new();
                loop {
                    parts.push(self.list(End::Fence)?);
                    self.next();
                    let last = self.command()? == "right";
                    fences.push(self.fence()?);
                    if last {
                        break Node::Fenced { fences, parts };
                    }
                }
            }
            "right" => return Err(self.wrong("a \\right without its \\left")),
            "middle" => return Err(self.wrong("a \\middle without its \\left")),
            "text" | "textrm" | "mbox" => {
                let words = self.raw()?;
                Node::Words(unescaped(words))
            }
            "operatorname" => {
                let name = unescaped(&self.raw()?.replace("\\,", "\u{2009}"));
                Node::Name {
                    name,
                    limits: false,
                }
            }
            "boldsymbol" | "bm" => Node::Bold(self.group()?),
            "phantom" => Node::Hidden(self.group()?),
            "llap" => Node::Lapped(self.group()?, true),
            "rlap" => Node::Lapped(self.group()?, false),
            "hspace" => {
                let width = self.raw()?.trim();
                let width: Option<f64> = width.trim_end_matches("em").trim().parse().ok();
                let width = width.filter(|w| w.is_finite() && w.abs() <= 100.0);
                Node::Space(width.ok_or_else(|| self.wrong("\\hspace without a number"))?)
            }
            "%" | "$" | "#" | "&" | "_" => Node::Symbol(
                name.chars().next().unwrap_or(' '),
                Class::Ord,
                Letters::Roman,
            ),
            "{" => Node::Symbol('{', Class::Open, Letters::Roman),
            "}" => Node::Symbol('}', Class::Close, Letters::Roman),
            "|" => Node::Symbol('‖', Class::Ord, Letters::Roman),
            "\\" => return Err(self.wrong("a new line \\\\, which only \\substack has,")),
            _ => match symbol(name) {
                Some((c, class)) => Node::Symbol(c, class, self.letters),
                None => return Err(self.wrong(&format!("unknown \\{name}"))),
            },
        }))
    }
}

fn unescaped(words: &str) -> String {
    let mut out = String::new();
    let mut escaped = false;
    for c in words.chars() {
        if c == '\\' && !escaped {
            escaped = true;
            continue;
        }
        escaped = false;
        out.push(c);
    }
    out
}

fn symbol(name: &str) -> Option<(char, Class)> {
    let i = SYMBOLS.binary_search_by(|s| s.0.cmp(name)).ok()?;
    Some((SYMBOLS[i].1, SYMBOLS[i].2))
}

/// What a sign is that is written as itself, and not by its name.
fn class_of(c: char) -> Class {
    if c.is_ascii() {
        return Class::Ord;
    }
    SYMBOLS
        .iter()
        .find(|s| s.1 == c)
        .map_or(Class::Ord, |s| s.2)
}

const FUNCTIONS: &[&str] = &[
    "arccos", "arcsin", "arctan", "arg", "cos", "cosh", "cot", "coth", "csc", "deg", "dim", "exp",
    "hom", "ker", "lg", "ln", "log", "sec", "sin", "sinh", "tan", "tanh",
];
/// Those with what is below them under them.
const LIMITS: &[&str] = &[
    "lim", "liminf", "limsup", "max", "min", "sup", "inf", "det", "gcd", "Pr",
];

/// In ems.
fn space(name: &str) -> Option<f64> {
    Some(match name {
        "," | "thinspace" | "/" => 1.0 / 6.0,
        ">" | ":" => 2.0 / 9.0,
        ";" | "thickspace" => 5.0 / 18.0,
        " " => 1.0 / 3.0,
        "enspace" => 0.5,
        "quad" => 1.0,
        "qquad" => 2.0,
        "!" => -1.0 / 6.0,
        _ => return None,
    })
}

fn letters(name: &str) -> Option<Letters> {
    Some(match name {
        "normal" => Letters::Math,
        "rm" | "default" | "regular" => Letters::Roman,
        "sf" => Letters::Sans,
        "it" => Letters::Italic,
        "bf" => Letters::Bold,
        "bfit" => Letters::BoldItalic,
        "tt" => Letters::Typewriter,
        "cal" | "scr" => Letters::Script,
        "bb" => Letters::Blackboard,
        "frak" => Letters::Fraktur,
        _ => return None,
    })
}

/// The mark, whether it grows, and whether it stands under.
fn accent(name: &str) -> Option<(char, bool, bool)> {
    Some(match name {
        "hat" | "^" => ('\u{302}', false, false),
        "breve" => ('\u{306}', false, false),
        "check" => ('\u{30c}', false, false),
        "bar" => ('\u{304}', false, false),
        "grave" | "`" => ('\u{300}', false, false),
        "acute" | "'" => ('\u{301}', false, false),
        "tilde" | "~" => ('\u{303}', false, false),
        "dot" | "." => ('\u{307}', false, false),
        "ddot" | "\"" => ('\u{308}', false, false),
        "dddot" => ('\u{20db}', false, false),
        "ddddot" => ('\u{20dc}', false, false),
        "mathring" | "ocirc" => ('\u{30a}', false, false),
        "vec" => ('\u{20d7}', false, false),
        "widehat" => ('\u{302}', true, false),
        "widetilde" => ('\u{303}', true, false),
        "overrightarrow" => ('\u{20d7}', true, false),
        "overleftarrow" => ('\u{20d6}', true, false),
        "overleftrightarrow" => ('\u{20e1}', true, false),
        "overbrace" => ('\u{23de}', true, false),
        "underbrace" => ('\u{23df}', true, true),
        _ => return None,
    })
}

/// `\big`, `\Bigl` and the like: how high the fence is, in ems, and what it is.
fn big(name: &str) -> Option<(f64, Class)> {
    let (size, class) = match name.as_bytes().last()? {
        b'l' => (&name[..name.len() - 1], Class::Open),
        b'r' => (&name[..name.len() - 1], Class::Close),
        b'm' => (&name[..name.len() - 1], Class::Rel),
        _ => (name, Class::Ord),
    };
    let high = match size {
        "big" => 1.2,
        "Big" => 1.8,
        "bigg" => 2.4,
        "Bigg" => 3.0,
        _ => return None,
    };
    Some((high, class))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fails(text: &str) -> String {
        formula(text).unwrap_err().to_string()
    }

    #[test]
    fn names_are_sorted_and_found() {
        assert!(SYMBOLS.is_sorted_by(|a, b| a.0 < b.0));
        assert_eq!(symbol("alpha"), Some(('α', Class::Ord)));
        assert_eq!(symbol("leq"), Some(('≤', Class::Rel)));
        assert_eq!(symbol("sum").unwrap().1, Class::Sum);
        assert_eq!(symbol("int").unwrap().1, Class::Integral);
        assert!(symbol("alpah").is_none());
    }

    #[test]
    fn a_formula_needs_two_dollar_signs() {
        let words = |t: &str| vec![Piece::Words(t.into())];
        assert_eq!(pieces("costs $5").unwrap(), words("costs $5"));
        assert_eq!(pieces(r"from \$5 to \$7").unwrap(), words("from $5 to $7"));
        let mixed = pieces(r"за \$5, $x$ м").unwrap();
        assert_eq!(mixed.len(), 3);
        assert_eq!(mixed[0], Piece::Words("за $5, ".into()));
        assert!(matches!(&mixed[1], Piece::Formula(f) if f.len() == 1));
        assert_eq!(pieces("").unwrap(), words(""));
    }

    #[test]
    fn indices_go_with_what_is_before_them() {
        let f = formula("x_i^2 y'").unwrap();
        let [
            Node::Scripts {
                below: Some(_),
                above: Some(_),
                ..
            },
            Node::Scripts {
                below: None,
                above: Some(primes),
                ..
            },
        ] = f.as_slice()
        else {
            panic!("{f:?}");
        };
        assert!(matches!(&**primes, Node::Group(g) if g.len() == 1));
        assert!(matches!(
            &formula("{}^{14}C").unwrap()[0],
            Node::Scripts { .. }
        ));
        assert!(matches!(
            &formula("^{14}C").unwrap()[0],
            Node::Scripts { .. }
        ));
    }

    #[test]
    fn letters_change_to_the_end_of_their_group() {
        let f = formula(r"{\rm a b} c \mathbf{d} e").unwrap();
        let Node::Group(inside) = &f[0] else { panic!() };
        assert!(matches!(inside[1], Node::Symbol('b', _, Letters::Roman)));
        assert!(matches!(f[1], Node::Symbol('c', _, Letters::Math)));
        assert!(matches!(f[3], Node::Symbol('e', _, Letters::Math)));
    }

    #[test]
    fn mistakes_are_named() {
        assert!(fails(r"\alpah").contains(r"unknown \alpah"));
        assert!(fails(r"\frac{1}").contains("missing"));
        assert!(fails("x^2^3").contains("two powers"));
        assert!(fails("a}").contains("without its {"));
        assert!(fails(r"\left( x").contains("\\right"));
        assert!(fails(r"\right)").contains("\\left"));
        assert!(fails(r"\left x \right)").contains("bracket"));
        assert!(fails("50%").contains(r"\%"));
        assert!(fails(&"{".repeat(500)).contains("braces"));
        assert!(fails("x\\").contains("backslash"));
        // As in matplotlib.
        assert!(formula("{a").is_ok());
    }

    #[test]
    fn what_matplotlib_takes_is_taken() {
        for text in [
            r"\genfrac{(}{)}{0}{}{n}{k} \genfrac{}{}{1}{0}{a}{b}",
            r"\left[\frac{x}{y}\middle| z\right\rangle \Bigl( x \Bigr)",
            r"\sum_{\substack{0<i<m\\0<j<n}} P(i, j)",
            r"\operatorname{cos\,hyp}(x) \text{якщо } x",
            r"\overset{a}{b} \underset{a}{b} \phantom{x} \llap{/}x \hspace{0.5}",
            r"\hat{x}\widehat{abc}\vec v\dot{x}\ddot x\overline{AB}",
            r"\sqrt[3]{x} \sqrt 2 \binom{n}{k} \boldsymbol{\alpha x}",
            r"\mathcal{L}\mathbb{R}\mathfrak{g}\mathtt{x}\cal{R}",
            r"50\%\ \$5 \{x\} \| y \|",
        ] {
            formula(text).unwrap();
        }
    }
}
