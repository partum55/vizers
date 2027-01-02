//! What can be asked of the look of words. What is not asked comes from the style.

use crate::color::{Color, Paint};
use crate::effects::Effect;
use crate::error::{Error, Result};
use crate::style::Style;
use crate::text::{self, Cut, Family, Formulas, Weight};

/// The look of words that differs from that of the style.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Font {
    pub size: Option<FontSize>,
    pub weight: Option<Weight>,
    pub italic: Option<bool>,
    /// Small letters as capitals of a lower height.
    pub small_caps: Option<bool>,
    /// The font itself: one that is built in, of the computer, or from a file.
    pub family: Option<Family>,
    /// The letters and signs of formulas.
    pub formulas: Option<Formulas>,
    pub color: Option<Paint>,
    /// How opaque it is, from 0 to 1.
    pub alpha: Option<f64>,
    /// What is drawn of the letters besides or in place of them.
    pub effects: Vec<Effect>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FontSize {
    Points(f64),
    /// Of the size that words of the chart have.
    Times(f64),
}

impl FontSize {
    /// One of the names that matplotlib has, such as `small` or `x-large`.
    pub fn parse(name: &str) -> Result<Self> {
        Ok(Self::Times(match name {
            "xx-small" => 0.579,
            "x-small" => 0.694,
            "small" | "smaller" => 0.833,
            "medium" => 1.0,
            "large" | "larger" => 1.2,
            "x-large" => 1.44,
            "xx-large" => 1.728,
            _ => {
                return Err(Error::value(format!(
                    "{name:?} is not a size: take a number of points, or a name from 'xx-small' to 'xx-large'"
                )));
            }
        }))
    }
}

impl Weight {
    /// `normal`, `bold` and the other names that matplotlib has.
    pub fn parse(name: &str) -> Result<Self> {
        let known = WEIGHTS.iter().find(|(known, _)| *known == name);
        let wrong = || Error::value(format!("{name:?} is not a weight of letters"));
        known.map(|(_, weight)| Self(*weight)).ok_or_else(wrong)
    }

    /// The weight of a number from 0 to 1000, where 400 is usual and 700 is bold.
    pub fn of_number(weight: f64) -> Self {
        Self(weight.round().clamp(1.0, 1000.0) as u16)
    }

    /// Its name, if it is one of those that matplotlib has.
    pub fn name(self) -> Option<&'static str> {
        let known = WEIGHTS.iter().find(|(_, weight)| *weight == self.0);
        known.map(|(name, _)| *name)
    }
}

/// The weights that have names. Of several for one, the first is how it is called.
pub const WEIGHTS: [(&str, u16); 17] = [
    ("ultralight", 100),
    ("light", 200),
    ("normal", 400),
    ("regular", 400),
    ("book", 400),
    ("medium", 500),
    ("roman", 500),
    ("semibold", 600),
    ("demibold", 600),
    ("demi", 600),
    ("bold", 700),
    ("heavy", 800),
    ("extra bold", 800),
    ("black", 900),
    ("extralight", 200),
    ("thin", 100),
    ("extrabold", 800),
];

impl Font {
    pub fn size(mut self, points: f64) -> Self {
        self.size = Some(FontSize::Points(points));
        self
    }

    pub fn bold(mut self) -> Self {
        self.weight = Some(Weight::Bold);
        self
    }

    pub fn italic(mut self) -> Self {
        self.italic = Some(true);
        self
    }

    pub fn family(mut self, family: Family) -> Self {
        self.family = Some(family);
        self
    }

    pub fn color(mut self, color: impl Into<Paint>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// This font, with what it leaves open as another one has it.
    pub(crate) fn over(&self, other: &Self) -> Self {
        Self {
            size: self.size.or(other.size),
            weight: self.weight.or(other.weight),
            italic: self.italic.or(other.italic),
            small_caps: self.small_caps.or(other.small_caps),
            family: self.family.or(other.family),
            formulas: self.formulas.or(other.formulas),
            color: self.color.or(other.color),
            alpha: self.alpha.or(other.alpha),
            effects: if self.effects.is_empty() {
                other.effects.clone()
            } else {
                self.effects.clone()
            },
        }
    }

    /// The size in points, where words are this large by themselves.
    pub(crate) fn points(&self, usual: f64, style: &Style) -> f64 {
        match self.size {
            Some(FontSize::Points(points)) => points,
            Some(FontSize::Times(times)) => times * style.text_size,
            None => usual,
        }
    }

    /// Its letters, where words are this heavy by themselves.
    pub(crate) fn cut(&self, usual: Weight, style: &Style) -> Cut {
        let of_style = style.cut(usual);
        Cut {
            family: self.family.map_or(of_style.family, |f| style.family(f)),
            weight: self.weight.unwrap_or(of_style.weight),
            italic: self.italic.unwrap_or(of_style.italic),
            small_caps: self.small_caps.unwrap_or(of_style.small_caps),
            formulas: self.formulas.unwrap_or(of_style.formulas),
        }
    }

    pub(crate) fn line(
        &self,
        words: &str,
        usual: f64,
        weight: Weight,
        style: &Style,
    ) -> text::Line {
        text::line(words, self.points(usual, style), self.cut(weight, style))
    }

    pub(crate) fn paint(&self, usual: Color, style: &Style) -> Color {
        let color = match self.color {
            Some(Paint::Fixed(color)) => color,
            Some(Paint::Cycle(i)) => style.look(i).color,
            None => usual,
        };
        color.fade(self.alpha.unwrap_or(1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_weights_have_names() {
        let style = Style::simple();
        let points = |size| {
            let size = Some(size);
            Font {
                size,
                ..Font::default()
            }
            .points(17.0, &style)
        };
        assert_eq!(points(FontSize::Points(9.0)), 9.0);
        assert_eq!(points(FontSize::parse("medium").unwrap()), style.text_size);
        assert!(points(FontSize::parse("small").unwrap()) < style.text_size);
        assert_eq!(Font::default().points(17.0, &style), 17.0);
        assert!(FontSize::parse("huge").is_err());
        assert_eq!(Weight::parse("bold").unwrap(), Weight::Bold);
        assert_eq!(Weight::of_number(400.0), Weight::Regular);
        assert!(Weight::parse("fat").is_err());
    }
}
