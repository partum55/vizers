//! How a chart looks, apart from what it shows: plain data that is read while drawing.

use std::sync::Arc;

use crate::axes::Align;
use crate::color::{Color, Paint};
use crate::error::{Error, Result};
use crate::font::Font;
use crate::geom::{Path, Point};
use crate::sign::Sign;
use crate::sketch::Sketch;
use crate::text::{Cut, Family, Weight};
use crate::value::Value;

/// The look of all charts in a figure.
///
/// A style of your own starts from a built-in one: `Style { bar_width: 0.8, ..Style::simple() }`. It can also be a file with a
/// line for each thing that it changes, which Python reads too: see [`Style::named`] and [`Settings`](crate::Settings).
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    pub name: String,
    /// The colour of the slide that the style is for. Charts are transparent unless asked; this is what parts marks from each
    /// other, and the background where there has to be one.
    pub paper: Color,
    /// Titles, legends and values.
    pub ink: Color,
    /// Axes and their labels.
    pub muted: Color,
    /// Lines behind the marks, or none.
    pub grid: Option<Color>,
    /// Whether the line under the chart is drawn.
    pub axis_line: bool,
    /// Writes values at bars and at the ends of lines where they fit, in place of an axis.
    pub values: bool,
    /// The looks of the first series, the second, ...; then from the start again.
    pub cycle: Vec<Look>,
    /// Sizes in points.
    pub text_size: f64,
    pub title_size: f64,
    pub line_width: f64,
    pub marker_size: f64,
    /// The width of the edge in the colour of the paper around points.
    pub halo: f64,
    /// Of the distance between two bars.
    pub bar_width: f64,
    /// The name of the [`Colormap`](crate::Colormap) for numbers, and of the one for numbers about a middle.
    pub colormap: String,
    pub diverging: String,
    /// Of contour lines below zero, where all lines have one colour.
    pub negative_dash: Dash,
    /// Lines as if drawn by hand.
    pub sketch: Option<Sketch>,
    /// The letters, where they differ from what the sizes above give.
    pub fonts: Fonts,
    /// Where the titles of charts are, unless they say it themselves.
    pub title_align: Align,
    /// Points under the title of a chart.
    pub title_gap: Option<f64>,
    /// How high titles are, as a part of their chart; `None` puts them above all that is written there.
    pub title_y: Option<f64>,
    pub frame: Border,
    /// Behind the data of each chart.
    pub face: Option<Color>,
    pub grid_width: f64,
    pub grid_dash: Dash,
    /// Whether lines go up from `x`, and across from `y`. `None` is where they help to read the chart.
    pub grid_axes: Option<[bool; 2]>,
    /// How all lines are broken, in place of what their looks say.
    pub line_dash: Option<Dash>,
    /// On the points of all lines.
    pub line_marker: Option<Marker>,
    /// Whether the markers of the looks are on lines too.
    pub marked: bool,
    pub legend: LegendLook,
}

/// The letters of a style. What is `None` in them is as the style has it, and a chart's own font goes before them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fonts {
    /// What all words have that do not say it themselves. Its weight is for those that are not bold anyway.
    pub all: Font,
    /// What [`Family::SANS`], [`Family::SERIF`] and [`Family::MONO`] are in this style, if it says so.
    pub general: [Option<Family>; 3],
    pub title: Font,
    /// Names of axes.
    pub label: Font,
    /// Numbers and names along `x` and along `y`.
    pub ticks: [Font; 2],
    pub legend: Font,
    pub legend_title: Font,
    /// Of a whole figure: its title, and its names of axes.
    pub figure_title: Font,
    pub figure_label: Font,
}

/// The lines around a chart.
#[derive(Clone, Debug, PartialEq)]
pub struct Border {
    /// Left, right, at the top and at the bottom. The line under a chart that stands on zero is [`Style::axis_line`].
    pub sides: [bool; 4],
    /// Of all these lines; `None` is the colour of the axes.
    pub color: Option<Color>,
    pub width: f64,
}

impl Default for Border {
    fn default() -> Self {
        Self {
            sides: [false; 4],
            color: None,
            width: 1.0,
        }
    }
}

/// What is behind a legend, as in [`Legend`](crate::Legend).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LegendLook {
    pub fill: Option<Color>,
    pub edge: Option<Color>,
    pub opacity: Option<f64>,
    /// Whether it has nothing behind it, also over the data.
    pub bare: bool,
}

/// What tells one series from another.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub color: Color,
    /// The colour of areas, such as bars.
    pub area: Color,
    pub dash: Dash,
    pub marker: Marker,
    /// Whether markers are outlines.
    pub hollow: bool,
}

impl Look {
    /// Only a colour.
    pub fn plain(color: Color) -> Self {
        Self {
            color,
            area: color,
            dash: Dash::Solid,
            marker: Marker::Circle,
            hollow: false,
        }
    }
}

/// One step of a cycle of a chart's own: what it does not say is that of the style's first series.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Turn {
    pub color: Option<Color>,
    pub dash: Option<Dash>,
    pub marker: Option<Marker>,
}

impl From<Color> for Turn {
    fn from(color: Color) -> Self {
        Self {
            color: Some(color),
            ..Self::default()
        }
    }
}

/// How a line is broken.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Dash {
    #[default]
    Solid,
    Dashed,
    Dotted,
    DashDot,
    /// Lengths of dashes and gaps in turn, per width of the line.
    Custom(Vec<f64>),
    /// No line.
    None,
}

impl Dash {
    /// Dashes and gaps in turn, per width of the line, that begin so far into their pattern.
    pub fn custom(lengths: &[f64], offset: f64) -> Result<Self> {
        let whole: f64 = lengths.iter().sum();
        if lengths.iter().any(|l| *l < 0.0) || whole == 0.0 || !(whole + offset).is_finite() {
            return Err(Error::value(
                "dashes and gaps are numbers from 0 on, and not all of them 0",
            ));
        }
        // An odd number of them goes through the pattern twice, with dashes where the gaps were.
        let mut lengths = lengths.to_vec();
        if lengths.len() % 2 == 1 {
            lengths.extend_from_within(..);
        }
        let whole: f64 = lengths.iter().sum();
        let mut offset = offset.rem_euclid(whole);
        if offset == 0.0 {
            return Ok(Self::Custom(lengths));
        }
        let first = lengths.iter().position(|l| {
            let here = offset < *l;
            offset -= if here { 0.0 } else { *l };
            here
        });
        let first = first.unwrap_or(0);
        // What is left of the piece it begins in, the others, and at the end what was left out.
        let mut out = if first % 2 == 1 {
            vec![0.0]
        } else {
            Vec::new()
        };
        out.push(lengths[first] - offset);
        out.extend(&lengths[first + 1..]);
        out.extend(&lengths[..first]);
        out.push(offset);
        if out.len() % 2 == 1 {
            out.push(0.0);
        }
        Ok(Self::Custom(out))
    }

    /// `"-"`, `"--"`, `":"`, `"-."`, `"none"`, or their names, as in matplotlib.
    pub fn parse(text: &str) -> Result<Self> {
        Ok(match text {
            "-" | "solid" => Self::Solid,
            "--" | "dashed" => Self::Dashed,
            ":" | "dotted" => Self::Dotted,
            "-." | "dashdot" => Self::DashDot,
            "" | " " | "none" | "None" => Self::None,
            _ => {
                return Err(Error::value(format!(
                    "{text:?} is not a line style: take '-', '--', ':', '-.' or 'none'"
                )));
            }
        })
    }

    /// As [`Value::dash`](crate::Value::dash) reads it.
    pub(crate) fn value(&self) -> Value {
        match self {
            Self::Solid => "-".into(),
            Self::Dashed => "--".into(),
            Self::Dotted => ":".into(),
            Self::DashDot => "-.".into(),
            Self::Custom(lengths) => lengths.clone().into(),
            Self::None => "None".into(),
        }
    }

    /// The short name that [`parse`](Self::parse) reads. Lengths of one's own are `"--"`, as in matplotlib.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Solid => "-",
            Self::Dashed | Self::Custom(_) => "--",
            Self::Dotted => ":",
            Self::DashDot => "-.",
            Self::None => "None",
        }
    }

    /// In points for a line of this width; empty for a solid one.
    pub fn lengths(&self, width: f64) -> Vec<f64> {
        let per_width: &[f64] = match self {
            Self::Solid | Self::None => &[],
            Self::Dashed => &[4.0, 2.2],
            Self::Dotted => &[1.0, 1.8],
            Self::DashDot => &[5.0, 2.0, 1.0, 2.0],
            Self::Custom(lengths) => lengths,
        };
        per_width.iter().map(|d| d * width).collect()
    }
}

/// matplotlib's short way to say what a line looks like: `"r--o"` is red, dashed and has circles.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LineFormat {
    pub color: Option<Paint>,
    pub dash: Option<Dash>,
    pub marker: Option<Marker>,
}

impl LineFormat {
    /// The parts of a format as they are written: the colour, the line and the marker. Markers without a line are only markers.
    /// A whole colour is a format too, such as `"steelblue"`.
    pub fn split(text: &str) -> Result<[Option<&str>; 3]> {
        if Paint::parse(text).is_ok() {
            return Ok([Some(text), None, None]);
        }
        let [mut color, mut dash, mut marker] = [None; 3];
        let mut rest = text;
        while let Some(first) = rest.chars().next() {
            let digits = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
            let line = ["--", "-.", "-", ":"]
                .into_iter()
                .find(|d| rest.starts_with(d));
            let (part, len) = match (line, first) {
                (Some(line), _) if dash.is_none() => (&mut dash, line.len()),
                (_, 'C') if color.is_none() && digits(&rest[1..]) > 0 => {
                    (&mut color, 1 + digits(&rest[1..]))
                }
                (_, 'b' | 'g' | 'r' | 'c' | 'm' | 'y' | 'k' | 'w') if color.is_none() => {
                    (&mut color, 1)
                }
                (_, _) if marker.is_none() && "o.,sDd^v<>pPhH8+xX*|_1234".contains(first) => {
                    (&mut marker, 1)
                }
                _ => {
                    return Err(Error::value(format!(
                        "{text:?} is not a format such as 'r--o'"
                    )));
                }
            };
            *part = Some(&rest[..len]);
            rest = &rest[len..];
        }
        if marker.is_some() {
            dash = dash.or(Some("none"));
        }
        Ok([color, dash, marker])
    }

    pub fn parse(text: &str) -> Result<Self> {
        let [color, dash, marker] = Self::split(text)?;
        Ok(Self {
            color: color.map(Paint::parse).transpose()?,
            dash: dash.map(Dash::parse).transpose()?,
            marker: marker.map(Marker::parse).transpose()?,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Marker {
    #[default]
    Circle,
    Dot,
    Square,
    Diamond,
    TriangleUp,
    TriangleDown,
    TriangleLeft,
    TriangleRight,
    ThinDiamond,
    Pentagon,
    Hexagon,
    HexagonFlat,
    Octagon,
    Star,
    /// A plus and a cross with an inside.
    WidePlus,
    WideCross,
    Plus,
    Cross,
    Bar,
    Dash,
    /// Three lines from the middle, of which one goes down, up, left or right.
    TriDown,
    TriUp,
    TriLeft,
    TriRight,
    /// One of your own.
    Own(Arc<Sign>),
}

impl Marker {
    pub const ALL: [Self; 24] = [
        Self::Circle,
        Self::Dot,
        Self::Square,
        Self::Diamond,
        Self::ThinDiamond,
        Self::TriangleUp,
        Self::TriangleDown,
        Self::TriangleLeft,
        Self::TriangleRight,
        Self::Pentagon,
        Self::Hexagon,
        Self::HexagonFlat,
        Self::Octagon,
        Self::Star,
        Self::WidePlus,
        Self::WideCross,
        Self::Plus,
        Self::Cross,
        Self::Bar,
        Self::Dash,
        Self::TriDown,
        Self::TriUp,
        Self::TriLeft,
        Self::TriRight,
    ];

    /// One of `o . s D d ^ v < > p h H 8 * P X + x | _ 1 2 3 4`, as in matplotlib.
    pub fn parse(text: &str) -> Result<Self> {
        Ok(match text {
            "o" => Self::Circle,
            "." | "," => Self::Dot,
            "s" => Self::Square,
            "D" => Self::Diamond,
            "d" => Self::ThinDiamond,
            "^" => Self::TriangleUp,
            "v" => Self::TriangleDown,
            "<" => Self::TriangleLeft,
            ">" => Self::TriangleRight,
            "p" => Self::Pentagon,
            "h" => Self::Hexagon,
            "H" => Self::HexagonFlat,
            "8" => Self::Octagon,
            "P" => Self::WidePlus,
            "X" => Self::WideCross,
            "+" => Self::Plus,
            "x" => Self::Cross,
            "|" => Self::Bar,
            "_" => Self::Dash,
            "1" => Self::TriDown,
            "2" => Self::TriUp,
            "3" => Self::TriLeft,
            "4" => Self::TriRight,
            "*" => Self::Star,
            _ => {
                return Err(Error::value(format!(
                    "{text:?} is not a marker of vizers: take one of o . s D d ^ v < > p h H 8 * P X + x | _ 1 2 3 4"
                )));
            }
        })
    }

    /// The letter that [`parse`](Self::parse) reads.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Circle => "o",
            Self::Dot => ".",
            Self::Square => "s",
            Self::Diamond => "D",
            Self::TriangleUp => "^",
            Self::TriangleDown => "v",
            Self::Plus => "+",
            Self::Cross => "x",
            Self::Star => "*",
            Self::TriangleLeft => "<",
            Self::TriangleRight => ">",
            Self::ThinDiamond => "d",
            Self::Pentagon => "p",
            Self::Hexagon => "h",
            Self::HexagonFlat => "H",
            Self::Octagon => "8",
            Self::WidePlus => "P",
            Self::WideCross => "X",
            Self::Bar => "|",
            Self::Dash => "_",
            Self::TriDown => "1",
            Self::TriUp => "2",
            Self::TriLeft => "3",
            Self::TriRight => "4",
            Self::Own(_) => "own",
        }
    }

    /// Whether it is only strokes, with no inside.
    pub(crate) fn is_lines(&self) -> bool {
        if let Self::Own(sign) = self {
            return sign.is_lines();
        }
        matches!(
            self,
            Self::Plus
                | Self::Cross
                | Self::Bar
                | Self::Dash
                | Self::TriDown
                | Self::TriUp
                | Self::TriLeft
                | Self::TriRight
        )
    }

    /// Its outline about the origin, as large to the eye as a circle of this diameter.
    pub(crate) fn path(&self, size: f64) -> Path {
        let r = size / 2.0;
        let p = Point::new;
        // Corners at these parts of a turn, with the clock from the top.
        let around = |r: f64, n: u32, from: f64| -> Vec<Point> {
            let at = |i: u32| {
                let (sin, cos) =
                    ((f64::from(i) + from) / f64::from(n) * std::f64::consts::TAU).sin_cos();
                p(r * sin, -r * cos)
            };
            (0..n).map(at).collect()
        };
        let turned = |marker: Self, turn: fn(Point) -> Point| marker.path(size).map(turn);
        match self {
            Self::Circle => Path::circle(r),
            Self::Dot => Path::circle(r * 0.5),
            Self::Square => {
                let a = r * 0.89;
                Path::polygon(&[p(-a, -a), p(a, -a), p(a, a), p(-a, a)])
            }
            Self::Diamond => {
                let a = r * 1.25;
                Path::polygon(&[p(0.0, -a), p(a, 0.0), p(0.0, a), p(-a, 0.0)])
            }
            Self::TriangleUp => Path::polygon(&[
                p(0.0, -r * 1.1),
                p(r * 1.1, r * 0.85),
                p(-r * 1.1, r * 0.85),
            ]),
            Self::TriangleDown => Path::polygon(&[
                p(0.0, r * 1.1),
                p(r * 1.1, -r * 0.85),
                p(-r * 1.1, -r * 0.85),
            ]),
            Self::TriangleLeft => turned(Self::TriangleUp, |q| Point::new(q.y, -q.x)),
            Self::TriangleRight => turned(Self::TriangleUp, |q| Point::new(-q.y, q.x)),
            Self::ThinDiamond => turned(Self::Diamond, |q| Point::new(0.6 * q.x, q.y)),
            Self::Pentagon => Path::polygon(&around(r * 1.1, 5, 0.0)),
            Self::Hexagon => Path::polygon(&around(r * 1.08, 6, 0.0)),
            Self::HexagonFlat => Path::polygon(&around(r * 1.08, 6, 0.5)),
            Self::Octagon => Path::polygon(&around(r * 1.04, 8, 0.5)),
            Self::WidePlus => {
                let (a, b) = (r * 1.08, r * 0.38);
                let corner = [p(-b, -a), p(b, -a), p(b, -b), p(a, -b), p(a, b), p(b, b)];
                let other = [p(b, a), p(-b, a), p(-b, b), p(-a, b), p(-a, -b), p(-b, -b)];
                Path::polygon(&[corner, other].concat())
            }
            Self::WideCross => turned(Self::WidePlus, |q| {
                let half = std::f64::consts::FRAC_1_SQRT_2;
                Point::new(half * (q.x - q.y), half * (q.x + q.y))
            }),
            Self::Bar => Path::segment(p(0.0, -r), p(0.0, r)),
            Self::Dash => Path::segment(p(-r, 0.0), p(r, 0.0)),
            Self::TriUp => {
                let ends = around(r, 3, 0.0).into_iter();
                ends.fold(Path::new(), |mut path, end| {
                    path.extend(Path::segment(p(0.0, 0.0), end));
                    path
                })
            }
            Self::TriDown => turned(Self::TriUp, |q| Point::new(q.x, -q.y)),
            Self::TriLeft => turned(Self::TriUp, |q| Point::new(q.y, -q.x)),
            Self::TriRight => turned(Self::TriUp, |q| Point::new(-q.y, q.x)),
            Self::Own(sign) => sign.path(size),
            Self::Plus | Self::Cross => {
                let (a, b) = if *self == Self::Plus {
                    (p(r, 0.0), p(0.0, r))
                } else {
                    (p(r, r), p(-r, r))
                };
                let mut path = Path::segment(p(-a.x, -a.y), a);
                path.extend(Path::segment(p(-b.x, -b.y), b));
                path
            }
            Self::Star => {
                let points: Vec<Point> = (0..10)
                    .map(|i| {
                        let (r, turn) = (
                            if i % 2 == 0 { r * 1.3 } else { r * 0.55 },
                            f64::from(i) / 10.0,
                        );
                        let (sin, cos) = (turn * std::f64::consts::TAU).sin_cos();
                        p(r * sin, -r * cos)
                    })
                    .collect();
                Path::polygon(&points)
            }
        }
    }
}

// The first three are the ones the style was chosen with. In this order neighbours stay apart for the colour-blind too.
const LIGHT: [u32; 8] = [
    0x2a78d6, 0xeb6834, 0x1baf7a, 0xf2a600, 0xee7fac, 0x008a17, 0x6a4ce2, 0xec4647,
];
const DARK: [u32; 8] = [
    0x3987e5, 0xd95926, 0x199e70, 0xd28e05, 0xe24d8b, 0x0aac23, 0x9887ef, 0xeb6263,
];

fn colors(colors: [u32; 8]) -> Vec<Look> {
    colors
        .into_iter()
        .map(Color::hex)
        .map(Look::plain)
        .collect()
}

impl Style {
    /// The font that a general one is in this style.
    pub(crate) fn family(&self, family: Family) -> Family {
        let own = family.general().and_then(|i| self.fonts.general[i]);
        own.unwrap_or(family)
    }

    /// The letters of words that are this heavy by themselves.
    pub(crate) fn cut(&self, usual: Weight) -> Cut {
        let all = &self.fonts.all;
        let own = all.weight.filter(|_| !usual.is_bold());
        Cut {
            family: self.family(all.family.unwrap_or_default()),
            weight: own.unwrap_or(usual),
            italic: all.italic.unwrap_or_default(),
            small_caps: all.small_caps.unwrap_or_default(),
            formulas: all.formulas.unwrap_or_default(),
        }
    }

    /// This colour for lines and points.
    pub(crate) fn color(&self, paint: Paint) -> Color {
        match paint {
            Paint::Fixed(color) => color,
            Paint::Cycle(i) => self.look(i).color,
        }
    }

    /// This colour for areas, such as bars.
    pub(crate) fn area_color(&self, paint: Paint) -> Color {
        match paint {
            Paint::Fixed(color) => color,
            Paint::Cycle(i) => self.look(i).area,
        }
    }

    /// The names of the built-in styles.
    pub const NAMES: [&str; 4] = ["simple", "dark", "mono", "minimal"];

    /// A thin grid and one line under the chart. The default.
    pub fn simple() -> Self {
        Self {
            name: "simple".into(),
            paper: Color::hex(0xffffff),
            ink: Color::hex(0x191919),
            muted: Color::hex(0x666666),
            grid: Some(Color::hex(0xe6e6e6)),
            axis_line: true,
            values: false,
            cycle: colors(LIGHT),
            text_size: 13.0,
            title_size: 17.0,
            line_width: 2.4,
            marker_size: 7.2,
            halo: 0.9,
            bar_width: 0.5,
            colormap: "azure".into(),
            diverging: "balance".into(),
            fonts: Fonts::default(),
            title_align: Align::Left,
            title_gap: None,
            title_y: None,
            negative_dash: Dash::Dashed,
            sketch: None,
            frame: Border::default(),
            face: None,
            grid_width: 1.0,
            grid_dash: Dash::Solid,
            grid_axes: None,
            line_dash: None,
            line_marker: None,
            marked: false,
            legend: LegendLook::default(),
        }
    }

    /// `simple` for dark slides.
    pub fn dark() -> Self {
        Self {
            name: "dark".into(),
            paper: Color::hex(0x16181d),
            ink: Color::hex(0xefefef),
            muted: Color::hex(0x9c9c9c),
            grid: Some(Color::hex(0x2c2f36)),
            cycle: colors(DARK),
            colormap: "glow".into(),
            diverging: "balance_dark".into(),
            ..Self::simple()
        }
    }

    /// Black and grey for print: lines differ by their dashes, points by their shapes.
    pub fn mono() -> Self {
        let look = |color, area, dash, marker, hollow| Look {
            color: Color::hex(color),
            area: Color::hex(area),
            dash,
            marker,
            hollow,
        };
        Self {
            name: "mono".into(),
            cycle: vec![
                look(0x191919, 0x191919, Dash::Solid, Marker::Circle, false),
                look(0x777777, 0x8c8c8c, Dash::Solid, Marker::Square, false),
                look(0x191919, 0xcfcfcf, Dash::Dashed, Marker::TriangleUp, true),
                look(0x777777, 0x595959, Dash::Dashed, Marker::Diamond, false),
                look(0x191919, 0xb0b0b0, Dash::Dotted, Marker::Circle, true),
                look(0x777777, 0x404040, Dash::DashDot, Marker::Square, true),
            ],
            colormap: "ink".into(),
            diverging: "ink".into(),
            ..Self::simple()
        }
    }

    /// No grid and next to no axes: the numbers are on the chart.
    pub fn minimal() -> Self {
        Self {
            name: "minimal".into(),
            grid: None,
            axis_line: false,
            values: true,
            ..Self::simple()
        }
    }

    /// The look of series `i` of the cycle.
    pub fn look(&self, i: usize) -> Look {
        self.cycle
            .get(i % self.cycle.len().max(1))
            .cloned()
            .unwrap_or_else(|| Look::plain(self.ink))
    }
}

impl Default for Style {
    fn default() -> Self {
        Self::simple()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styles_are_found_by_name() {
        for name in Style::NAMES {
            let style = Style::named(name).unwrap();
            assert_eq!(style.name, name);
            assert!(crate::Colormap::named(&style.colormap).is_ok());
            assert!(crate::Colormap::named(&style.diverging).is_ok());
        }
        assert_eq!(Style::default().name, "simple");
        assert!(
            Style::named("gothic")
                .unwrap_err()
                .to_string()
                .contains("minimal")
        );
    }

    #[test]
    fn a_style_without_looks_still_draws() {
        assert_eq!(
            Style {
                cycle: vec![],
                ..Style::simple()
            }
            .look(3)
            .color,
            Style::simple().ink
        );
    }
}
