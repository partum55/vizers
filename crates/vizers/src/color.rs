use crate::color_names::NAMES;
use crate::error::{Error, Result};

/// A colour: red, green, blue and alpha, `0..=255`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    /// From `0xRRGGBB`.
    pub const fn hex(rgb: u32) -> Self {
        Self {
            r: (rgb >> 16) as u8,
            g: (rgb >> 8) as u8,
            b: rgb as u8,
            a: 255,
        }
    }

    /// `"#2a78d6"`, `"#2a78d680"`, `"#28d"`, `"steelblue"`, `"tab:blue"`, `"r"`, a grey like `"0.4"`, or `"none"`, as in
    /// matplotlib. `"C0"` is not a colour but a place in a style: see [`Paint`].
    pub fn parse(text: &str) -> Result<Self> {
        let name = text.trim().to_ascii_lowercase();
        let wrong = || Error::value(format!("{text:?} is not a colour"));
        if name == "none" {
            return Ok(Self {
                a: 0,
                ..Self::hex(0)
            });
        }
        if let Some(digits) = name.strip_prefix('#') {
            let nibbles: Vec<u8> = digits
                .chars()
                .map(|c| c.to_digit(16).map(|d| d as u8))
                .collect::<Option<_>>()
                .ok_or_else(wrong)?;
            let bytes: Vec<u8> = match nibbles.len() {
                3 | 4 => nibbles.iter().map(|d| d * 17).collect(),
                6 | 8 => nibbles.chunks(2).map(|d| d[0] * 16 + d[1]).collect(),
                _ => return Err(wrong()),
            };
            return Ok(Self {
                r: bytes[0],
                g: bytes[1],
                b: bytes[2],
                a: bytes.get(3).copied().unwrap_or(255),
            });
        }
        if let Ok(i) = NAMES.binary_search_by_key(&name.as_str(), |n| n.0) {
            return Ok(Self::hex(NAMES[i].1));
        }
        match name.parse::<f64>() {
            Ok(grey) if (0.0..=1.0).contains(&grey) => {
                let g = (grey * 255.0).round() as u8;
                Ok(Self {
                    r: g,
                    g,
                    b: g,
                    a: 255,
                })
            }
            _ => Err(wrong()),
        }
    }

    /// This colour, `alpha` times as opaque.
    pub fn fade(self, alpha: f64) -> Self {
        Self {
            a: (f64::from(self.a) * alpha.clamp(0.0, 1.0)).round() as u8,
            ..self
        }
    }
}

/// The colour of a series: one of its own, or a place in the cycle of whatever style the figure is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paint {
    /// `C0`, `C1`, ... of the style.
    Cycle(usize),
    Fixed(Color),
}

impl Paint {
    /// What [`Color::parse`] takes, and `"C0"`, `"C1"`, ...
    pub fn parse(text: &str) -> Result<Self> {
        if let Some(i) = text.trim().strip_prefix('C').and_then(|n| n.parse().ok()) {
            return Ok(Self::Cycle(i));
        }
        Color::parse(text).map(Self::Fixed)
    }
}

impl From<Color> for Paint {
    fn from(color: Color) -> Self {
        Self::Fixed(color)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_read_as_matplotlib_reads_them() {
        assert_eq!(Color::parse("#2a78d6").unwrap(), Color::hex(0x2a78d6));
        assert_eq!(Color::parse("#28D").unwrap(), Color::hex(0x2288dd));
        assert_eq!(Color::parse("#00000080").unwrap().a, 128);
        assert_eq!(Color::parse("SteelBlue").unwrap(), Color::hex(0x4682b4));
        assert_eq!(Color::parse("tab:orange").unwrap(), Color::hex(0xff7f0e));
        assert_eq!(Color::parse("k").unwrap(), Color::hex(0));
        assert_eq!(Color::parse("0.5").unwrap(), Color::hex(0x808080));
        assert_eq!(Color::parse("none").unwrap().a, 0);
        for wrong in ["", "#12", "#gg0000", "bluish", "1.5", "C0"] {
            assert!(Color::parse(wrong).is_err(), "{wrong}");
        }
        assert_eq!(Paint::parse("C12").unwrap(), Paint::Cycle(12));
    }

    #[test]
    fn names_are_sorted() {
        assert!(NAMES.is_sorted_by_key(|n| n.0));
    }
}
