use std::fmt;

use crate::color_names::{NAMES, XKCD};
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
    /// Every name that [`parse`](Self::parse) knows, with its colour.
    pub fn names() -> impl Iterator<Item = (&'static str, u32)> {
        NAMES.into_iter().chain(XKCD)
    }

    /// From `0xRRGGBB`.
    pub const fn hex(rgb: u32) -> Self {
        Self {
            r: (rgb >> 16) as u8,
            g: (rgb >> 8) as u8,
            b: rgb as u8,
            a: 255,
        }
    }

    /// `"#2a78d6"`, `"#2a78d680"`, `"#28d"`, `"steelblue"`, `"tab:blue"`, `"xkcd:sky blue"`, `"r"`, a grey like `"0.4"`, or `"none"`, as in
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
        if name.starts_with("xkcd:")
            && let Ok(i) =
                XKCD.binary_search_by_key(&name.replace("grey", "gray").as_str(), |n| n.0)
        {
            return Ok(Self::hex(XKCD[i].1));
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

    /// From red, green, blue and alpha between 0 and 1. What is outside goes to the nearer end.
    pub fn from_parts(parts: [f64; 4]) -> Self {
        let [r, g, b, a] = parts.map(|p| (p.clamp(0.0, 1.0) * 255.0).round() as u8);
        Self { r, g, b, a }
    }

    /// Red, green, blue and alpha from 0 to 1.
    pub fn parts(self) -> [f64; 4] {
        [self.r, self.g, self.b, self.a].map(|p| f64::from(p) / 255.0)
    }

    /// Hue, saturation and value of red, green and blue, all from 0 to 1.
    pub fn rgb_to_hsv([r, g, b]: [f64; 3]) -> [f64; 3] {
        let (most, least) = (r.max(g).max(b), r.min(g).min(b));
        let range = most - least;
        if range <= 0.0 {
            return [0.0, 0.0, most];
        }
        let sixths = if r == most {
            (g - b) / range
        } else if g == most {
            2.0 + (b - r) / range
        } else {
            4.0 + (r - g) / range
        };
        [(sixths / 6.0).rem_euclid(1.0), range / most, most]
    }

    /// What [`rgb_to_hsv`](Self::rgb_to_hsv) undoes.
    pub fn hsv_to_rgb([h, s, v]: [f64; 3]) -> [f64; 3] {
        let sixths = h.rem_euclid(1.0) * 6.0;
        let part = sixths.fract();
        let (low, down, up) = (
            v * (1.0 - s),
            v * (1.0 - s * part),
            v * (1.0 - s * (1.0 - part)),
        );
        match sixths as u8 {
            0 => [v, up, low],
            1 => [down, v, low],
            2 => [low, v, up],
            3 => [low, down, v],
            4 => [up, low, v],
            _ => [v, low, down],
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

/// `#2a78d6`, and `#2a78d680` if it is not opaque.
impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.r, self.g, self.b)?;
        if self.a < 255 {
            write!(f, "{:02x}", self.a)?;
        }
        Ok(())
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

/// As [`Paint::parse`] reads it.
impl fmt::Display for Paint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cycle(i) => write!(f, "C{i}"),
            Self::Fixed(color) => color.fmt(f),
        }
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
    fn colours_are_written_as_they_are_read() {
        for text in ["#2a78d6", "#2a78d680", "C12"] {
            assert_eq!(Paint::parse(text).unwrap().to_string(), text);
        }
        let steel = Color::hex(0x4682b4);
        assert_eq!(Color::from_parts(steel.parts()), steel);
    }

    #[test]
    fn hues_go_round() {
        // As `colorsys` and matplotlib have them.
        assert_eq!(Color::rgb_to_hsv([1.0, 0.0, 0.0]), [0.0, 1.0, 1.0]);
        assert_eq!(Color::rgb_to_hsv([0.0, 0.0, 0.5]), [2.0 / 3.0, 1.0, 0.5]);
        assert_eq!(Color::rgb_to_hsv([0.3; 3]), [0.0, 0.0, 0.3]);
        for rgb in [
            [0.1, 0.5, 0.9],
            [0.9, 0.2, 0.3],
            [0.4, 0.7, 0.1],
            [0.0; 3],
            [0.6, 0.1, 0.8],
        ] {
            let back = Color::hsv_to_rgb(Color::rgb_to_hsv(rgb));
            assert!(
                back.iter().zip(rgb).all(|(a, b)| (a - b).abs() < 1e-12),
                "{rgb:?}"
            );
        }
    }

    #[test]
    fn names_are_sorted() {
        assert!(NAMES.is_sorted_by_key(|n| n.0) && XKCD.is_sorted_by_key(|n| n.0));
        let blue = Color::hex(0x75bbfd);
        assert_eq!(Color::parse("xkcd:Sky Blue").unwrap(), blue);
        assert!(Color::parse("sky blue").is_err());
    }
}
