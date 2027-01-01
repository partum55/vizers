//! Numbers as words, by the formats that Python has: `%.1f` and `{:.1f}`.

use crate::error::{Error, Result};
use crate::ticks;

/// How values are written. It is read from text such as `"%.1f %%"`, `"{:,.0f} грн"` or `"{share:.0%} of {all}"`.
#[derive(Clone, Debug, PartialEq)]
pub struct Written(Vec<Part>);

#[derive(Clone, Debug, PartialEq)]
enum Part {
    Words(String),
    /// The value with this name, or the only one.
    Value(String, Spec),
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Spec {
    plus: bool,
    /// Between thousands.
    thousands: Option<char>,
    precision: Option<usize>,
    kind: char,
    zeros: bool,
    width: usize,
}

impl Spec {
    /// `+,.1f` and the like.
    fn parse(text: &str) -> Option<Self> {
        let mut spec = Self::default();
        let mut rest = text;
        let mut take = |signs: &str| -> Option<char> {
            let c = rest.chars().next().filter(|c| signs.contains(*c))?;
            rest = &rest[c.len_utf8()..];
            Some(c)
        };
        while let Some(c) = take("+ -#>") {
            spec.plus |= c == '+';
        }
        spec.zeros = take("0").is_some();
        while let Some(c) = take("0123456789") {
            spec.width = (10 * spec.width + c.to_digit(10)? as usize).min(99);
        }
        spec.thousands = take(",_");
        if take(".").is_some() {
            let mut digits = 0;
            while let Some(c) = take("0123456789") {
                digits = (10 * digits + c.to_digit(10)? as usize).min(99);
            }
            spec.precision = Some(digits);
        }
        spec.kind = take("dfFgGeEi%s").unwrap_or('\0');
        rest.is_empty().then_some(spec)
    }

    fn write(&self, v: f64) -> String {
        if self.kind == '~' && v.is_finite() {
            return ticks::value(v, v / 1000.0);
        }
        let (v, percent) = if self.kind == '%' {
            (100.0 * v, "%")
        } else {
            (v, "")
        };
        let size = v.abs();
        let digits = self.precision.unwrap_or(6);
        let mut text = match self.kind {
            _ if !v.is_finite() => return format!("{v}"),
            'd' | 'i' => format!("{:.0}", size.trunc()),
            'f' | 'F' | '%' => format!("{size:.digits$}"),
            'e' | 'E' => exponent(size, digits),
            // As Python writes a number without a format.
            '\0' | 's' if self.precision.is_none() => format!("{size}"),
            _ => general(size, digits.max(1)),
        };
        if matches!(self.kind, 'E' | 'G') {
            text = text.to_uppercase();
        }
        if let Some(sign) = self.thousands {
            let whole = text.find(['.', 'e']).unwrap_or(text.len());
            let mut i = whole;
            while i > 3 {
                i -= 3;
                text.insert(i, sign);
            }
        }
        let negative = v < 0.0 && text.bytes().any(|b| (b'1'..=b'9').contains(&b));
        // A true minus, as on the axes.
        let sign = if negative {
            "−"
        } else if self.plus {
            "+"
        } else {
            ""
        };
        let long = sign.chars().count() + text.len() + percent.len();
        let missing = self.width.saturating_sub(long);
        if self.zeros {
            format!("{sign}{}{text}{percent}", "0".repeat(missing))
        } else {
            format!("{}{sign}{text}{percent}", " ".repeat(missing))
        }
    }
}

fn exponent(v: f64, digits: usize) -> String {
    let text = format!("{v:.digits$e}");
    let (number, power) = text.split_once('e').unwrap_or((&text, "0"));
    let (sign, power) = match power.strip_prefix('-') {
        Some(power) => ('-', power),
        None => ('+', power),
    };
    format!("{number}e{sign}{power:0>2}")
}

/// So many digits in all, without zeros at the end.
fn general(v: f64, digits: usize) -> String {
    if v == 0.0 {
        return "0".into();
    }
    // The power that it has once it is rounded.
    let rounded = format!("{v:.0$e}", digits - 1);
    let power: i32 = rounded
        .split_once('e')
        .and_then(|p| p.1.parse().ok())
        .unwrap_or(0);
    let short = |text: &str| -> String {
        if text.contains('.') {
            text.trim_end_matches('0').trim_end_matches('.').into()
        } else {
            text.into()
        }
    };
    if power < -4 || power >= digits as i32 {
        let text = exponent(v, digits - 1);
        let (number, power) = text.split_once('e').unwrap_or((&text, "+00"));
        return format!("{}e{power}", short(number));
    }
    let decimals = (digits as i32 - 1 - power).max(0) as usize;
    short(&format!("{v:.decimals$}"))
}

impl Written {
    /// As the axes write numbers: six digits, no zeros at the end, and thin spaces between thousands.
    pub fn plain() -> Self {
        let spec = Spec {
            kind: '~',
            ..Spec::default()
        };
        Self(vec![Part::Value(String::new(), spec)])
    }

    /// Reads `%` formats, and those with braces if there are any. The names in braces have to be among `names`; empty ones
    /// mean the first.
    pub fn parse(text: &str, names: &[&str]) -> Result<Self> {
        let wrong = |what: &str| Error::value(format!("{what} in the format {text:?}"));
        let mut parts = Vec::new();
        let mut words = String::new();
        let braces = text.contains('{');
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '{' | '}' if braces && chars.peek() == Some(&c) => {
                    chars.next();
                    words.push(c);
                }
                '{' if braces => {
                    let inside: String = chars.by_ref().take_while(|c| *c != '}').collect();
                    let (name, spec) = inside.split_once(':').unwrap_or((&inside, ""));
                    let name = match name.trim() {
                        "" | "0" | "x" if !names.contains(&name.trim()) => {
                            names.first().copied().unwrap_or_default()
                        }
                        name if names.contains(&name) => name,
                        name => return Err(wrong(&format!("there is no {name:?}"))),
                    };
                    let spec = Spec::parse(spec).ok_or_else(|| wrong(&format!("{spec:?}")))?;
                    parts.push(Part::Words(std::mem::take(&mut words)));
                    parts.push(Part::Value(name.into(), spec));
                }
                '%' if !braces && chars.peek() == Some(&'%') => {
                    chars.next();
                    words.push('%');
                }
                '%' if !braces => {
                    let mut spec = String::new();
                    while let Some(c) = chars.next_if(|c| !c.is_alphabetic()) {
                        spec.push(c);
                    }
                    spec.extend(chars.next());
                    let spec = Spec::parse(&spec)
                        .filter(|s| !matches!(s.kind, '\0' | '%'))
                        .ok_or_else(|| wrong(&format!("%{spec}")))?;
                    let first = names.first().copied().unwrap_or_default();
                    parts.push(Part::Words(std::mem::take(&mut words)));
                    parts.push(Part::Value(first.into(), spec));
                }
                c => words.push(c),
            }
        }
        parts.push(Part::Words(words));
        Ok(Self(parts))
    }

    /// The words for one value.
    pub fn write(&self, value: f64) -> String {
        self.write_all(&|_| value)
    }

    /// The words for values by their names.
    pub fn write_all(&self, value: &dyn Fn(&str) -> f64) -> String {
        let one = |part: &Part| match part {
            Part::Words(words) => words.clone(),
            Part::Value(name, spec) => spec.write(value(name)),
        };
        self.0.iter().map(one).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(format: &str, v: f64) -> String {
        Written::parse(format, &["x"]).unwrap().write(v)
    }

    #[test]
    fn plain_numbers_are_those_of_the_axes() {
        for (v, text) in [
            (0.1 + 0.2, "0.3"),
            (1234567.0, "1\u{202f}234\u{202f}567"),
            (-2.5, "−2.5"),
            (0.0, "0"),
        ] {
            assert_eq!(Written::plain().write(v), text);
        }
    }

    #[test]
    fn numbers_are_written_as_python_writes_them() {
        for (format, v, text) in [
            ("%g", 12.0, "12"),
            ("%g", 0.1 + 0.2, "0.3"),
            ("%g", 1234567.0, "1.23457e+06"),
            ("%g", 0.00001, "1e-05"),
            ("%g", 999999.5, "1e+06"),
            ("%.1f", 2.25, "2.2"),
            ("%.0f%%", 45.4, "45%"),
            ("%d шт", 7.9, "7 шт"),
            ("%+.2e", 1234.5, "+1.23e+03"),
            ("{:.1f}", -3.14, "−3.1"),
            ("{:,.0f} грн", 1234567.8, "1,234,568 грн"),
            ("{:.1%}", 0.1234, "12.3%"),
            ("{x}", 5.5, "5.5"),
            ("{{{:g}}}", 3.0, "{3}"),
            ("%05.1f", 2.5, "002.5"),
            ("%.1f", -0.01, "0.0"),
            ("без чисел", 1.0, "без чисел"),
        ] {
            assert_eq!(write(format, v), text, "{format}");
        }
        assert_eq!(write("%g", f64::NAN), "NaN");
    }

    #[test]
    fn values_have_names() {
        let format = Written::parse("{absval:d} ({frac:.0%})", &["absval", "frac"]).unwrap();
        let value = |name: &str| if name == "frac" { 0.25 } else { 12.0 };
        assert_eq!(format.write_all(&value), "12 (25%)");
        assert!(Written::parse("{other}", &["absval"]).is_err());
        for wrong in ["%q", "%", "{:z}", "{:.1q}"] {
            assert!(Written::parse(wrong, &["x"]).is_err(), "{wrong}");
        }
    }
}
