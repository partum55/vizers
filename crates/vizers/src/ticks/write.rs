//! What is written at marks.

use std::fmt;
use std::sync::Arc;

use super::dates::{self, Unit};
use super::{fixed, labels_within, short, superscript};
use crate::calendar::Calendar;
use crate::scale::{Scale, log};

/// How numbers along an axis are written.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Writing {
    /// As the axis needs: with as many decimals as all of its numbers need, as powers where they are very large or small, as dates
    /// on an axis of dates, and in degrees around a polar chart.
    #[default]
    Auto,
    /// Never with powers of ten.
    Plain,
    /// With a power of ten where the largest number is under 10 to the first of these, or from 10 to the second on.
    Scientific(i32, i32),
    /// As powers of this base: 10³.
    Powers(f64),
    /// As a share of `whole` in percent. Without `decimals`, as many as all of the numbers need.
    Percent {
        whole: f64,
        decimals: Option<usize>,
        sign: String,
    },
    /// With the prefixes of units: 3 kHz, 20 µs.
    Engineering {
        unit: String,
        decimals: Option<usize>,
        /// Between the number and the unit.
        gap: String,
    },
    /// Dates as `strftime` writes them: `"%d.%m"`.
    Date(String),
    /// Nothing.
    None,
    /// A function of your own, from the number and how many marks are before it.
    Custom(Writer),
}

/// A function that writes a number.
#[derive(Clone)]
pub struct Writer(Arc<dyn Fn(f64, usize) -> String + Send + Sync>);

impl Writer {
    pub fn new(write: impl Fn(f64, usize) -> String + Send + Sync + 'static) -> Self {
        Self(Arc::new(write))
    }
}

impl fmt::Debug for Writer {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Writer({:p})", self.0)
    }
}

impl PartialEq for Writer {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// What the words depend on beside the numbers.
#[derive(Clone, Copy, Debug)]
pub struct Context<'a> {
    pub scale: &'a Scale,
    pub dates: Option<&'a Calendar>,
    /// Whether the numbers are angles in radians.
    pub angles: bool,
}

impl Writing {
    /// Percent of `whole`.
    pub fn percent(whole: f64) -> Self {
        Self::Percent {
            whole,
            decimals: None,
            sign: "%".into(),
        }
    }

    /// Numbers with the prefixes of this unit, such as `"Hz"`.
    pub fn engineering(unit: impl Into<String>) -> Self {
        Self::Engineering {
            unit: unit.into(),
            decimals: None,
            gap: " ".into(),
        }
    }

    /// A function of your own.
    pub fn custom(write: impl Fn(f64) -> String + Send + Sync + 'static) -> Self {
        Self::Custom(Writer::new(move |v, _| write(v)))
    }

    /// What it writes at these numbers on an axis with this scale, and with these dates if it is one of dates.
    pub fn words(&self, at: &[f64], scale: &Scale, dates: Option<&Calendar>) -> Vec<String> {
        let angles = false;
        self.write(
            at,
            Context {
                scale,
                dates,
                angles,
            },
        )
    }

    /// The words at these marks. A line break in one starts another line.
    pub(crate) fn write(&self, at: &[f64], context: Context) -> Vec<String> {
        let each = |f: &dyn Fn(f64) -> String| at.iter().map(|v| f(*v)).collect();
        match self {
            Self::Auto if context.dates.is_some() => {
                let calendar = context.dates.cloned().unwrap_or_default();
                let unit = dates::unit_of(at, &calendar);
                let words = dates::labels(at, unit, &calendar);
                let line = |(word, under): (String, Option<String>)| match under {
                    Some(under) => format!("{word}\n{under}"),
                    None => word,
                };
                words.into_iter().map(line).collect()
            }
            Self::Auto if context.angles => {
                let degrees: Vec<f64> = at.iter().map(|v| tidy(v.to_degrees())).collect();
                let words = labels_within(&degrees, -4, 9);
                words.into_iter().map(|w| w + "°").collect()
            }
            Self::Auto => match context.scale {
                Scale::Linear | Scale::Custom(_) => labels_within(at, -4, 9),
                Scale::Log { base, .. } => powers(at, *base, true),
                Scale::SymLog { base, .. } => powers(at, *base, true),
                Scale::Asinh { .. } => powers(at, 10.0, true),
                Scale::Logit { .. } => each(&short),
            },
            Self::Plain => match context.scale {
                Scale::Linear | Scale::Custom(_) => labels_within(at, i32::MIN, i32::MAX),
                _ => each(&short),
            },
            Self::Scientific(below, above) => labels_within(at, *below, *above),
            Self::Powers(base) => powers(at, *base, false),
            Self::Percent {
                whole,
                decimals,
                sign,
            } => {
                let parts: Vec<f64> = at.iter().map(|v| 100.0 * v / whole).collect();
                let words = match decimals {
                    Some(n) => parts.iter().map(|v| fixed(*v, *n)).collect(),
                    None => labels_within(&parts, i32::MIN, i32::MAX),
                };
                words.into_iter().map(|w| w + sign).collect()
            }
            Self::Engineering {
                unit,
                decimals,
                gap,
            } => each(&|v| engineering(v, unit, *decimals, gap)),
            Self::Date(pattern) => {
                let calendar = context.dates.cloned().unwrap_or_default();
                each(&|v| calendar.words.write(pattern, calendar.zone.local(v)))
            }
            Self::None => vec![String::new(); at.len()],
            Self::Custom(writer) => {
                let numbered = at.iter().enumerate();
                numbered.map(|(i, v)| (writer.0)(*v, i)).collect()
            }
        }
    }

    /// The words for marks that were found by a rhythm, in one line each.
    pub(crate) fn dates_in_line(at: &[f64], calendar: &Calendar) -> Vec<String> {
        let unit: Unit = dates::unit_of(at, calendar);
        let words = dates::labels(at, unit, calendar).into_iter();
        let join = |w| dates::joined(w, unit, calendar.words.day_first);
        words.map(join).collect()
    }
}

/// Without the error that comes with turning an angle.
fn tidy(v: f64) -> f64 {
    let whole = (v * 1e6).round() / 1e6;
    if (whole - v).abs() < 1e-9 * v.abs().max(1.0) {
        whole
    } else {
        v
    }
}

/// Powers of a base. With `plain`, numbers that are easy to read as they are stay so, if all of them are.
fn powers(at: &[f64], base: f64, plain: bool) -> Vec<String> {
    let easy = |v: &f64| *v == 0.0 || (1e-4..1e6).contains(&v.abs());
    let whole_base = base.fract() == 0.0;
    if plain && whole_base && at.iter().all(easy) {
        return at.iter().map(|v| short(*v)).collect();
    }
    let name = if (base - std::f64::consts::E).abs() < 1e-9 {
        "e".into()
    } else {
        short(base)
    };
    let one = |v: &f64| {
        if *v == 0.0 {
            return "0".into();
        }
        let sign = if *v < 0.0 { "−" } else { "" };
        let n = log(v.abs(), base);
        if (n - n.round()).abs() < 1e-9 {
            return format!("{sign}{name}{}", superscript(n.round() as i32));
        }
        let n = (n + 1e-9).floor();
        let times = v.abs() / crate::scale::power(base, n);
        let times = (times * 1e6).round() / 1e6;
        format!("{sign}{}×{name}{}", short(times), superscript(n as i32))
    };
    at.iter().map(one).collect()
}

/// As `%g` does: six digits that count, and no zeros at the end.
fn general(v: f64) -> String {
    let digits = (5.0 - v.abs().max(1e-300).log10().floor()).clamp(0.0, 17.0) as usize;
    let text = fixed(v, digits);
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').into()
    } else {
        text
    }
}

fn engineering(v: f64, unit: &str, decimals: Option<usize>, gap: &str) -> String {
    const PREFIXES: [&str; 21] = [
        "q", "r", "y", "z", "a", "f", "p", "n", "µ", "m", "", "k", "M", "G", "T", "P", "E", "Z",
        "Y", "R", "Q",
    ];
    let write = |v: f64| decimals.map_or_else(|| general(v), |d| fixed(v, d));
    let round = |v: f64| match decimals {
        Some(d) => (v * 10f64.powi(d as i32)).round() / 10f64.powi(d as i32),
        None => v,
    };
    let mut n = if v == 0.0 {
        0
    } else {
        (v.abs().log10() / 3.0 + 1e-12).floor().clamp(-10.0, 10.0) as i32
    };
    let mut part = v / 10f64.powi(3 * n);
    if round(part).abs() >= 1000.0 && n < 10 {
        (part, n) = (part / 1000.0, n + 1);
    }
    let prefix = PREFIXES[(n + 10) as usize];
    if unit.is_empty() && prefix.is_empty() {
        write(part)
    } else {
        format!("{}{gap}{prefix}{unit}", write(part))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(writing: Writing, at: &[f64], scale: Scale) -> Vec<String> {
        let context = Context {
            scale: &scale,
            dates: None,
            angles: false,
        };
        writing.write(at, context)
    }

    #[test]
    fn powers_are_short_where_they_can_be() {
        let log = || Scale::log(10.0);
        assert_eq!(
            write(Writing::Auto, &[0.01, 1.0, 100.0, 1e4], log()),
            ["0.01", "1", "100", "10\u{202f}000"]
        );
        assert_eq!(
            write(Writing::Auto, &[1.0, 1e4, 1e8], log()),
            ["10⁰", "10⁴", "10⁸"]
        );
        assert_eq!(
            write(Writing::Powers(10.0), &[-10.0, 0.0, 200.0], log()),
            ["−10¹", "0", "2×10²"]
        );
        assert_eq!(
            write(
                Writing::Auto,
                &[1.0, std::f64::consts::E],
                Scale::log(std::f64::consts::E)
            ),
            ["e⁰", "e¹"]
        );
    }

    #[test]
    fn percent_and_units() {
        let linear = || Scale::Linear;
        assert_eq!(
            write(Writing::percent(1.0), &[0.0, 0.5, 1.0], linear()),
            ["0%", "50%", "100%"]
        );
        assert_eq!(
            write(Writing::percent(1.0), &[0.0, 0.05], linear()),
            ["0%", "5%"]
        );
        assert_eq!(
            write(Writing::percent(1.0), &[0.0, 0.025], linear()),
            ["0.0%", "2.5%"]
        );
        let hertz = || Writing::engineering("Hz");
        assert_eq!(
            write(hertz(), &[0.0, 1500.0, 2e6, -3e-5], linear()),
            ["0 Hz", "1.5 kHz", "2 MHz", "−30 µHz"]
        );
        assert_eq!(engineering(999.96, "", Some(1), " "), "1.0 k");
        assert_eq!(engineering(1e3, "", None, " "), "1 k");
    }

    #[test]
    fn angles_are_in_degrees() {
        let context = Context {
            scale: &Scale::Linear,
            dates: None,
            angles: true,
        };
        let at = [0.0, 1.0, 3.0].map(|q| q * std::f64::consts::FRAC_PI_4);
        assert_eq!(Writing::Auto.write(&at, context), ["0°", "45°", "135°"]);
    }

    #[test]
    fn functions_write_what_they_like() {
        let squares = Writing::Custom(Writer::new(|v, i| format!("{i}: {v}²")));
        assert_eq!(
            write(squares, &[3.0, 4.0], Scale::Linear),
            ["0: 3²", "1: 4²"]
        );
        assert_eq!(write(Writing::None, &[3.0], Scale::Linear), [""]);
        assert_eq!(
            write(Writing::Plain, &[1e12], Scale::Linear)[0]
                .chars()
                .filter(|c| *c == '0')
                .count(),
            12
        );
        assert_eq!(
            write(Writing::Scientific(0, 0), &[0.0, 2000.0], Scale::Linear),
            ["0", "2×10³"]
        );
    }
}
