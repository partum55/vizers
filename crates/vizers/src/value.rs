//! What a setting is set to, as a program or a file says it.

use crate::color::{Color, Paint};
use crate::error::{Error, Result};
use crate::font::FontSize;
use crate::style::{Dash, Marker};
use crate::text::Weight;

/// What a setting is set to. Words are read where something else is needed: `"1.5"` is a number, `"True"` is a yes and
/// `"r, g, b"` is a list. So a file can set all that a program can.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    None,
    Bool(bool),
    Number(f64),
    Text(String),
    List(Vec<Value>),
    /// Lists by name, all of one length: what tells the first series from the second and so on. See [`Value::cycle`].
    Cycle(Vec<(String, Vec<Value>)>),
}

impl From<bool> for Value {
    fn from(v: bool) -> Self {
        Self::Bool(v)
    }
}

impl From<f64> for Value {
    fn from(v: f64) -> Self {
        Self::Number(v)
    }
}

impl From<i32> for Value {
    fn from(v: i32) -> Self {
        Self::Number(f64::from(v))
    }
}

impl From<&str> for Value {
    fn from(v: &str) -> Self {
        Self::Text(v.into())
    }
}

impl From<String> for Value {
    fn from(v: String) -> Self {
        Self::Text(v)
    }
}

impl From<(f64, f64)> for Value {
    fn from((a, b): (f64, f64)) -> Self {
        Self::List(vec![a.into(), b.into()])
    }
}

impl<T: Into<Value>> From<Vec<T>> for Value {
    fn from(v: Vec<T>) -> Self {
        Self::List(v.into_iter().map(Into::into).collect())
    }
}

impl<T: Into<Value>, const N: usize> From<[T; N]> for Value {
    fn from(v: [T; N]) -> Self {
        Self::List(v.into_iter().map(Into::into).collect())
    }
}

impl From<Color> for Value {
    fn from(c: Color) -> Self {
        Self::Text(match c.a {
            0 => "none".into(),
            255 => format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b),
            a => format!("#{:02x}{:02x}{:02x}{a:02x}", c.r, c.g, c.b),
        })
    }
}

/// The words without the marks around them.
fn bare(text: &str) -> &str {
    let text = text.trim();
    for quote in ['"', '\''] {
        if let Some(inner) = text.strip_prefix(quote).and_then(|t| t.strip_suffix(quote)) {
            return inner;
        }
    }
    text
}

/// The parts of a list, where commas in brackets and between quotation marks part nothing.
fn split(text: &str) -> Vec<&str> {
    let (mut out, mut from, mut depth, mut quote) = (Vec::new(), 0, 0, None);
    for (i, c) in text.char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '(' | '[') => depth += 1,
            (None, ')' | ']') => depth -= 1,
            (None, ',') if depth == 0 => {
                out.push(&text[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(&text[from..]);
    out.retain(|part| !part.trim().is_empty());
    out
}

impl Value {
    /// What a file says, where nothing is known of what it is for.
    pub(crate) fn parse(text: &str) -> Self {
        let text = text.trim();
        // Six digits are a colour.
        let digits = matches!(text.len(), 6 | 8) && text.bytes().all(|b| b.is_ascii_hexdigit());
        match text {
            _ if digits => text.into(),
            "True" | "true" => true.into(),
            "False" | "false" => false.into(),
            "None" | "none" => Self::None,
            _ if text.contains("cycler") => {
                let cycle = Self::from(text).cycle();
                cycle.map_or(text.into(), Self::Cycle)
            }
            _ if text.parse::<f64>().is_ok_and(f64::is_finite) => {
                text.parse::<f64>().unwrap_or_default().into()
            }
            _ if text.contains(',') => {
                let all = Self::from(text).list();
                let word = |v: &Self| Self::parse(v.text().unwrap_or_default());
                Self::List(all.iter().map(word).collect())
            }
            _ => text.into(),
        }
    }

    /// For a message.
    fn shown(&self) -> String {
        match self {
            Self::None => "None".into(),
            Self::Bool(b) => if *b { "True" } else { "False" }.into(),
            Self::Number(n) => n.to_string(),
            Self::Text(t) => format!("{t:?}"),
            Self::List(all) => {
                let all: Vec<String> = all.iter().map(Self::shown).collect();
                format!("[{}]", all.join(", "))
            }
            Self::Cycle(_) => "a cycle".into(),
        }
    }

    fn not(&self, what: &str) -> Error {
        Error::value(format!("{} is not {what}", self.shown()))
    }

    pub fn is_none(&self) -> bool {
        match self {
            Self::None => true,
            Self::Text(t) => bare(t).eq_ignore_ascii_case("none"),
            _ => false,
        }
    }

    pub fn bool(&self) -> Result<bool> {
        match self {
            Self::Bool(b) => return Ok(*b),
            Self::Number(0.0) => return Ok(false),
            Self::Number(1.0) => return Ok(true),
            Self::Text(t) => match bare(t).to_ascii_lowercase().as_str() {
                "true" | "t" | "yes" | "y" | "on" | "1" => return Ok(true),
                "false" | "f" | "no" | "n" | "off" | "0" => return Ok(false),
                _ => {}
            },
            _ => {}
        }
        Err(self.not("True or False"))
    }

    pub fn number(&self) -> Result<f64> {
        let number = match self {
            Self::Number(n) => Some(*n),
            Self::Text(t) => bare(t).parse().ok(),
            _ => None,
        };
        number
            .filter(|n| n.is_finite())
            .ok_or_else(|| self.not("a number"))
    }

    /// A number that is not negative.
    pub fn size(&self) -> Result<f64> {
        let size = self.number()?;
        if size < 0.0 {
            return Err(self.not("a size: it is negative"));
        }
        Ok(size)
    }

    pub fn text(&self) -> Result<&str> {
        match self {
            Self::Text(t) => Ok(bare(t)),
            _ => Err(self.not("a word")),
        }
    }

    /// Its parts. One thing is a list of one.
    pub fn list(&self) -> Vec<Value> {
        match self {
            Self::List(all) => all.clone(),
            Self::Text(t) => {
                let t = bare(t);
                let inner = [('[', ']'), ('(', ')')]
                    .iter()
                    .find_map(|(a, b)| t.strip_prefix(*a)?.strip_suffix(*b))
                    .unwrap_or(t);
                split(inner).iter().map(|p| bare(p).into()).collect()
            }
            one => vec![one.clone()],
        }
    }

    pub fn pair(&self) -> Result<(f64, f64)> {
        match self.list().as_slice() {
            [a, b] => Ok((a.number()?, b.number()?)),
            _ => Err(self.not("two numbers")),
        }
    }

    /// What [`Paint::parse`] takes, six digits without `#`, or three or four numbers from 0 to 1.
    pub fn paint(&self) -> Result<Paint> {
        let wrong = || self.not("a colour");
        let parts = match self {
            Self::Number(grey) => return Paint::parse(&grey.to_string()).map_err(|_| wrong()),
            Self::Text(t) => {
                let t = bare(t);
                let digits = matches!(t.len(), 6 | 8) && t.bytes().all(|b| b.is_ascii_hexdigit());
                // Files write `#` before what they say beside the setting, so colours do without.
                if digits {
                    return Paint::parse(&format!("#{t}"));
                }
                if !t.starts_with(['(', '[']) {
                    return Paint::parse(t);
                }
                self.list()
            }
            Self::List(all) => all.clone(),
            _ => return Err(wrong()),
        };
        let parts: Vec<f64> = parts
            .iter()
            .map(Self::number)
            .collect::<Result<_>>()
            .map_err(|_| wrong())?;
        if !matches!(parts.len(), 3 | 4) || !parts.iter().all(|p| (0.0..=1.0).contains(p)) {
            return Err(Error::value(
                "a colour is a name, or three or four numbers from 0 to 1",
            ));
        }
        let byte = |i: usize| parts.get(i).map_or(255, |p| (p * 255.0).round() as u8);
        Ok(Paint::Fixed(Color {
            r: byte(0),
            g: byte(1),
            b: byte(2),
            a: byte(3),
        }))
    }

    /// A colour that is not a place in the cycle.
    pub fn color(&self) -> Result<Color> {
        match self.paint()? {
            Paint::Fixed(color) => Ok(color),
            Paint::Cycle(_) => Err(self.not("a colour of its own, but one of the cycle")),
        }
    }

    pub fn font_size(&self) -> Result<FontSize> {
        match self.number() {
            Ok(_) => self.size().map(FontSize::Points),
            Err(_) => FontSize::parse(self.text()?),
        }
    }

    /// One name or several, such as those of fonts.
    pub fn texts(&self) -> Result<Vec<String>> {
        let all = self.list();
        all.iter().map(|v| v.text().map(String::from)).collect()
    }

    pub fn weight(&self) -> Result<Weight> {
        match self.number() {
            Ok(weight) => Ok(Weight::of_number(weight)),
            Err(_) => Weight::parse(self.text()?),
        }
    }

    /// A name of a line, or the lengths of its dashes and gaps.
    pub fn dash(&self) -> Result<Dash> {
        match self {
            Self::None => Ok(Dash::None),
            Self::Text(t) if !bare(t).starts_with(['(', '[']) => Dash::parse(bare(t)),
            _ => {
                let all = self.list();
                // matplotlib's `(offset, (dash, gap, ...))`.
                let lengths = match all.as_slice() {
                    [_, lengths @ (Self::List(_) | Self::Text(_))] if lengths.number().is_err() => {
                        lengths.list()
                    }
                    _ => all,
                };
                let lengths: Vec<f64> = lengths.iter().map(Self::size).collect::<Result<_>>()?;
                Ok(if lengths.is_empty() {
                    Dash::Solid
                } else {
                    Dash::Custom(lengths)
                })
            }
        }
    }

    /// A marker, or `None` for none.
    pub fn marker(&self) -> Result<Option<Marker>> {
        if self.is_none() || matches!(self, Self::Text(t) if bare(t).trim().is_empty()) {
            return Ok(None);
        }
        Marker::parse(self.text()?).map(Some)
    }

    /// What tells the series apart, by name: `cycler('color', ['r', 'g']) + cycler('linestyle', ['-', '--'])` as in
    /// matplotlib's files, or only a list of colours.
    pub fn cycle(&self) -> Result<Vec<(String, Vec<Value>)>> {
        let cycle = match self {
            Self::Cycle(all) => all.clone(),
            Self::Text(t) if t.contains("cycler") => {
                let mut all = Vec::new();
                for part in t.split("cycler").skip(1) {
                    let inner = part
                        .trim()
                        .trim_end_matches(['+', ' '])
                        .strip_prefix('(')
                        .and_then(|p| p.strip_suffix(')'))
                        .ok_or_else(|| self.not("a cycle that vizers can read"))?;
                    let parts = split(inner);
                    match parts.as_slice() {
                        // cycler('color', [...]), or a word with a letter for each
                        [name, values] if !name.contains('=') => {
                            all.push((bare(name).to_string(), letters(values)));
                        }
                        // cycler(color=[...], linestyle=[...])
                        _ => {
                            for part in parts {
                                let (name, values) = part
                                    .split_once('=')
                                    .ok_or_else(|| self.not("a cycle that vizers can read"))?;
                                all.push((name.trim().to_string(), letters(values)));
                            }
                        }
                    }
                }
                all
            }
            colors => vec![("color".into(), colors.list())],
        };
        let long = cycle.first().map_or(0, |c| c.1.len());
        if long == 0 || cycle.iter().any(|c| c.1.len() != long) {
            return Err(Error::value(
                "a cycle is one or more lists of the same length",
            ));
        }
        Ok(cycle)
    }
}

/// A list, or the letters of a word: `'rgb'`.
fn letters(text: &str) -> Vec<Value> {
    let word = bare(text);
    if word.starts_with(['[', '(']) {
        return Value::from(word).list();
    }
    word.chars().map(|c| c.to_string().into()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_read_as_what_is_needed() {
        assert!(Value::from("True").bool().unwrap());
        assert!(!Value::from(0.0).bool().unwrap());
        assert!(Value::from("perhaps").bool().is_err());
        assert_eq!(Value::from(" 1.5").number().unwrap(), 1.5);
        assert!(Value::from(-1.0).size().is_err());
        assert_eq!(Value::from("3.5, 2.6").pair().unwrap(), (3.5, 2.6));
        assert_eq!(Value::from("[3, 2]").pair().unwrap(), (3.0, 2.0));
        let blue = Color::hex(0x2a78d6);
        assert_eq!(Value::from("2a78d6").color().unwrap(), blue);
        assert_eq!(Value::from("'#2a78d6'").color().unwrap(), blue);
        assert_eq!(
            Value::from("(1, 0, 0)").color().unwrap(),
            Color::hex(0xff0000)
        );
        assert_eq!(Value::from(0.5).color().unwrap(), Color::hex(0x808080));
        assert!(Value::from("C1").color().is_err());
        assert_eq!(Value::from(blue), "#2a78d6".into());
        assert_eq!(
            Value::from("(0, (3, 1))").dash().unwrap(),
            Dash::Custom(vec![3.0, 1.0])
        );
        assert_eq!(Value::from("None").marker().unwrap(), None);
    }

    #[test]
    fn cycles_are_read_as_matplotlib_writes_them() {
        let one = Value::from("cycler('color', ['1f77b4', 'ff7f0e'])")
            .cycle()
            .unwrap();
        assert_eq!(
            one,
            [(
                "color".to_string(),
                Value::from(["1f77b4", "ff7f0e"]).list()
            )]
        );
        let two = Value::from("cycler('color', 'rg') + cycler('linestyle', ['-', '--'])");
        let two = two.cycle().unwrap();
        assert_eq!(two[0].1, ["r".into(), "g".into()]);
        assert_eq!(two[1].0, "linestyle");
        let named = Value::from("cycler(color=['r', 'g'], marker=['o', 's'])")
            .cycle()
            .unwrap();
        assert_eq!(named.len(), 2);
        assert!(
            Value::from("cycler('color', ['r']) + cycler('marker', ['o', 's'])")
                .cycle()
                .is_err()
        );
        assert!(Value::from("").cycle().is_err());
    }
}
