//! What can be asked of the look of words. What is not asked comes from the style.

use crate::color::{Color, Paint};
use crate::error::{Error, Result};
use crate::style::Style;
use crate::text::{self, Cut, Weight};

/// The look of words that differs from that of the style.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Font {
    pub size: Option<FontSize>,
    pub weight: Option<Weight>,
    pub italic: bool,
    pub color: Option<Paint>,
    /// How opaque it is, from 0 to 1.
    pub alpha: Option<f64>,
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
    /// `normal`, `bold` and the other names that matplotlib has. There are two weights, and each name is the nearer one.
    pub fn parse(name: &str) -> Result<Self> {
        Ok(match name {
            "ultralight" | "light" | "normal" | "regular" | "book" | "medium" | "roman" => {
                Self::Regular
            }
            "semibold" | "demibold" | "demi" | "bold" | "heavy" | "extra bold" | "black" => {
                Self::SemiBold
            }
            _ => return Err(Error::value(format!("{name:?} is not a weight of letters"))),
        })
    }

    /// The weight nearest to a number from 0 to 1000, where 400 is usual and 700 is bold.
    pub fn of_number(weight: f64) -> Self {
        if weight < 550.0 {
            Self::Regular
        } else {
            Self::SemiBold
        }
    }
}

impl Font {
    pub fn size(mut self, points: f64) -> Self {
        self.size = Some(FontSize::Points(points));
        self
    }

    pub fn bold(mut self) -> Self {
        self.weight = Some(Weight::SemiBold);
        self
    }

    pub fn italic(mut self) -> Self {
        self.italic = true;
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
            italic: self.italic || other.italic,
            color: self.color.or(other.color),
            alpha: self.alpha.or(other.alpha),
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

    pub(crate) fn cut(&self, usual: Weight) -> Cut {
        Cut {
            weight: self.weight.unwrap_or(usual),
            italic: self.italic,
        }
    }

    pub(crate) fn line(
        &self,
        words: &str,
        usual: f64,
        weight: Weight,
        style: &Style,
    ) -> text::Line {
        text::line(words, self.points(usual, style), self.cut(weight))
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
        assert_eq!(Weight::parse("bold").unwrap(), Weight::SemiBold);
        assert_eq!(Weight::of_number(400.0), Weight::Regular);
        assert!(Weight::parse("fat").is_err());
    }
}
