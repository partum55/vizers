//! Words at a place of a chart or of the figure, alone or with an arrow to what they are about.

use std::cell::RefCell;

use super::{Artist, Common, Scope, common_setters, ink_on};
use crate::arrow::{Arrow, Hull, rounded};
use crate::axes::Axes;
use crate::color::{Color, Paint};
use crate::effects::{self, Effect};
use crate::error::{Error, Result};
use crate::figure::Figure;
use crate::font::Font;
use crate::geom::{Path, Point, Rect};
use crate::layout::{Chart, Extent, Limits, Marks, wrap};
use crate::scene::{Clip, Shape, Stroke};
use crate::style::{Dash, Style};
use crate::text::{self, Weight};
use crate::transform::{Stage, Transform};

/// Words, and what belongs to them.
#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    pub words: String,
    /// Where they are. `None` puts them beside what they are about, where there is room.
    pub at: Option<Spot>,
    /// What they are about, if that is a place of its own.
    pub about: Option<Spot>,
    /// From the words to what they are about.
    pub arrow: Option<Arrow>,
    pub font: Font,
    /// Which part of them is at their place. `None` is their left end.
    pub across: Option<Across>,
    /// `None` is the line that they stand on.
    pub up: Option<Up>,
    /// Where short lines stand under long ones: the part of the free room that is at their left. `None` goes by `across`.
    pub lines: Option<f64>,
    /// Degrees against the clock.
    pub turn: f64,
    /// Whether they are turned about their place. If not, the box around the turned words is put there.
    pub turn_at_place: bool,
    /// Whether they go to a new line where the page ends. They need no room around the chart then.
    pub wrap: bool,
    /// Whether the angle is one of the data, and not one of the page: so words go along a line, however steep that is drawn.
    pub turn_in_data: bool,
    /// Whether words about a point beyond the chart are left out. `None` leaves them out if that is one of the data.
    pub only_inside: Option<bool>,
    pub panel: Option<Panel>,
    pub common: Common,
}

/// How long a line from this place can be before it leaves the page, the way that words with this turn go.
fn free(at: Point, across: Across, turn: f64, page: Rect) -> f64 {
    let (sin, cos) = turn.to_radians().sin_cos();
    // `way` is 1 for where they go on, and -1 for where they come from.
    let far = |way: f64| {
        let (x, y) = (way * cos, -way * sin);
        let side = |v: f64, step: f64, lo: f64, hi: f64| match step {
            s if s > 1e-9 => (hi - v) / s,
            s if s < -1e-9 => (lo - v) / s,
            _ => f64::INFINITY,
        };
        let beside = side(at.x, x, page.x, page.right());
        let along = side(at.y, y, page.y, page.bottom());
        beside.min(along).max(0.0)
    };
    match across {
        Across::Left => far(1.0),
        Across::Center => 2.0 * far(1.0).min(far(-1.0)),
        Across::Right => far(-1.0),
    }
}

/// Which part of words is at their place, across.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Across {
    Left,
    Center,
    Right,
}

/// Which part of words is at their place, up and down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Up {
    Top,
    Center,
    /// The line that the first line of them stands on.
    Baseline,
    Bottom,
}

/// A place, and what its numbers mean.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub at: [f64; 3],
    pub of: [Ground; 2],
}

/// What a number of a place is counted in.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Ground {
    #[default]
    Data,
    /// Parts of the chart: 0 is its left or lower edge and 1 the other.
    Axes,
    /// Points from the left or lower edge of the chart, or from the other if the number is under 0.
    AxesPoints,
    /// The same in pixels.
    AxesPixels,
    /// Parts of the figure.
    Figure,
    FigurePoints,
    FigurePixels,
    /// Points from what the words are about.
    Offset,
    OffsetPixels,
    /// Sizes of the letters from what the words are about.
    OffsetLetters,
    /// Whatever this makes of both numbers of the place.
    Through(Transform),
}

impl Ground {
    /// A name of matplotlib's, such as `axes fraction`, for both numbers of a place.
    pub fn parse(name: &str) -> Result<Self> {
        Ok(match name {
            "data" => Self::Data,
            "axes fraction" => Self::Axes,
            "axes points" => Self::AxesPoints,
            "figure fraction" | "subfigure fraction" => Self::Figure,
            "figure points" | "subfigure points" => Self::FigurePoints,
            "offset points" => Self::Offset,
            "axes pixels" => Self::AxesPixels,
            "figure pixels" | "subfigure pixels" => Self::FigurePixels,
            "offset pixels" => Self::OffsetPixels,
            "offset fontsize" => Self::OffsetLetters,
            _ => {
                return Err(Error::value(format!(
                    "{name:?} says nothing of a place here: take 'data', 'axes fraction', 'axes points', 'figure fraction', \
                     'figure points', 'offset points', 'offset fontsize', or pixels in place of points"
                )));
            }
        })
    }
}

impl From<[f64; 2]> for Spot {
    fn from([x, y]: [f64; 2]) -> Self {
        Self {
            at: [x, y, 0.0],
            of: [Ground::Data, Ground::Data],
        }
    }
}

impl Spot {
    pub fn of(at: [f64; 2], ground: Ground) -> Self {
        Self {
            of: [ground.clone(), ground],
            ..at.into()
        }
    }

    /// Whether both numbers are of the data.
    fn is_of_data(&self) -> bool {
        self.of == [Ground::Data, Ground::Data]
    }

    /// The same place some of the way to another, if their numbers mean the same.
    fn toward(&self, to: &Self, t: f64) -> Option<Self> {
        let mix = |i: usize| self.at[i] + (to.at[i] - self.at[i]) * t;
        (self.of == to.of).then(|| Self {
            at: [mix(0), mix(1), mix(2)],
            of: self.of.clone(),
        })
    }
}

/// What is drawn around words, and behind them.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub shape: PanelShape,
    /// Between the words and the frame, in sizes of the text.
    pub pad: f64,
    /// Of the corners, in the same.
    pub radius: f64,
    /// `None` is the colour of the slide.
    pub fill: Option<Paint>,
    pub edge: Option<Paint>,
    /// Of the line, in points.
    pub width: f64,
    pub dash: Dash,
    pub alpha: f64,
    /// What is drawn of it besides or in place of it.
    pub effects: Vec<Effect>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PanelShape {
    #[default]
    Box,
    Circle,
    Ellipse,
    /// A sign that points to the left, to the right, or to both sides.
    Sign(bool, bool),
}

impl Default for Panel {
    fn default() -> Self {
        Self {
            shape: PanelShape::Box,
            pad: 0.4,
            radius: 0.3,
            fill: None,
            edge: None,
            width: 1.0,
            dash: Dash::Solid,
            alpha: 1.0,
            effects: Vec::new(),
        }
    }
}

impl Panel {
    /// One of matplotlib's styles of boxes, such as `round,pad=0.3`, `square`, `circle` or `rarrow`.
    pub fn parse(text: &str) -> Result<Self> {
        let mut parts = text.split(',').map(str::trim);
        let name = parts.next().unwrap_or_default();
        let (shape, radius) = match name {
            "square" => (PanelShape::Box, 0.0),
            "round" | "round4" => (PanelShape::Box, 0.3),
            "circle" => (PanelShape::Circle, 0.0),
            "ellipse" => (PanelShape::Ellipse, 0.0),
            "larrow" => (PanelShape::Sign(true, false), 0.0),
            "rarrow" => (PanelShape::Sign(false, true), 0.0),
            "darrow" => (PanelShape::Sign(true, true), 0.0),
            _ => {
                return Err(Error::value(format!(
                    "{name:?} is not a box of vizers: take 'round', 'square', 'circle', 'ellipse', 'larrow', 'rarrow' or \
                     'darrow'"
                )));
            }
        };
        let mut panel = Self {
            shape,
            radius,
            ..Self::default()
        };
        for part in parts {
            let value = part.split_once('=');
            let value = value.and_then(|(k, v)| Some((k.trim(), v.trim().parse::<f64>().ok()?)));
            match value {
                Some(("pad", v)) if v.is_finite() => panel.pad = v,
                Some(("rounding_size", v)) if v.is_finite() => panel.radius = v,
                _ => return Err(Error::value(format!("{part:?} has no meaning in {text:?}"))),
            }
        }
        Ok(panel)
    }
}

common_setters!(Text);

impl Text {
    /// Words at the left end of their line.
    pub fn new(words: impl Into<String>, at: impl Into<Spot>) -> Self {
        Self {
            words: words.into(),
            at: Some(at.into()),
            about: None,
            arrow: None,
            font: Font::default(),
            across: None,
            up: None,
            lines: None,
            turn: 0.0,
            turn_at_place: false,
            wrap: false,
            turn_in_data: false,
            only_inside: None,
            panel: None,
            common: Common::plain(4.0),
        }
    }

    /// Which part of the words is at their place.
    pub fn align(&mut self, across: Across, up: Up) -> &mut Self {
        (self.across, self.up) = (Some(across), Some(up));
        self
    }

    pub fn font(&mut self, font: Font) -> &mut Self {
        self.font = font;
        self
    }

    /// Degrees against the clock.
    pub fn turn(&mut self, degrees: f64) -> &mut Self {
        self.turn = degrees;
        self
    }

    /// Puts something behind the words.
    pub fn panel(&mut self, panel: Panel) -> &mut Self {
        self.panel = Some(panel);
        self
    }

    /// Where the words are, where that is not beside what they are about.
    pub fn at(&mut self, at: impl Into<Spot>) -> &mut Self {
        self.at = Some(at.into());
        self
    }

    /// An arrow from the words to what they are about.
    pub fn arrow(&mut self, arrow: Arrow) -> &mut Self {
        self.arrow = Some(arrow);
        self
    }
}

/// Where the places of a chart or a figure are on the page.
struct Grounds<'a> {
    /// A point of the data, for words that say nothing else of their numbers.
    data: &'a dyn Fn([f64; 3]) -> Option<Point>,
    /// A point through a transform.
    through: &'a dyn Fn(&Transform, [f64; 2]) -> [f64; 2],
    chart: Rect,
    page: Rect,
    dpi: f64,
}

impl Grounds<'_> {
    fn find(&self, text: &Text, style: &Style, spot: &Spot, about: Option<Point>) -> Option<Point> {
        let size = text.font.points(style.text_size, style);
        self.of(spot, about, text.common.transform.as_ref(), size)
    }

    /// Where a place is, for something whose numbers go through `way` and whose letters have this size.
    fn of(
        &self,
        spot: &Spot,
        about: Option<Point>,
        way: Option<&Transform>,
        size: f64,
    ) -> Option<Point> {
        // Where the numbers mean different things, the other one of the data does not matter.
        let data = if spot.of.contains(&Ground::Data) {
            match way {
                Some(way) => (self.through)(way, [spot.at[0], spot.at[1]]).into(),
                None => (self.data)(spot.at)?,
            }
        } else {
            Point::default()
        };
        let pixel = 72.0 / self.dpi;
        let one = |i: usize| -> Option<f64> {
            let v = spot.at[i];
            let along = |r: Rect, part: f64| {
                if i == 0 {
                    r.x + part * r.w
                } else {
                    r.bottom() - part * r.h
                }
            };
            let up = |v: f64| if i == 0 { v } else { -v };
            let points =
                |r: Rect, unit: f64| along(r, if v < 0.0 { 1.0 } else { 0.0 }) + up(v * unit);
            let off = |unit: f64| about.map(|from| [from.x, from.y][i] + up(v * unit));
            let at = match &spot.of[i] {
                Ground::Data => [data.x, data.y][i],
                Ground::Axes => along(self.chart, v),
                Ground::AxesPoints => points(self.chart, 1.0),
                Ground::AxesPixels => points(self.chart, pixel),
                Ground::Figure => along(self.page, v),
                Ground::FigurePoints => points(self.page, 1.0),
                Ground::FigurePixels => points(self.page, pixel),
                Ground::Offset => off(1.0)?,
                Ground::OffsetPixels => off(pixel)?,
                Ground::OffsetLetters => off(size)?,
                Ground::Through(way) => (self.through)(way, [spot.at[0], spot.at[1]])[i],
            };
            at.is_finite().then_some(at)
        };
        Some(Point::new(one(0)?, one(1)?))
    }

    /// Degrees against the clock on the page for the words.
    fn turn(&self, text: &Text) -> f64 {
        let spot = text
            .at
            .as_ref()
            .filter(|s| text.turn_in_data && s.is_of_data());
        let Some(Spot { at: [x, y, z], .. }) = spot else {
            return text.turn;
        };
        let place = |x: f64, y: f64| match &text.common.transform {
            Some(way) => Some((self.through)(way, [x, y]).into()),
            None => (self.data)([x, y, *z]),
        };
        let (sin, cos) = text.turn.to_radians().sin_cos();
        let step = 1e-5 * x.abs().max(y.abs()).max(1.0);
        match (place(*x, *y), place(x + step * cos, y + step * sin)) {
            (Some(a), Some(b)) => (a.y - b.y).atan2(b.x - a.x).to_degrees(),
            _ => text.turn,
        }
    }
}

/// Words that have their place.
pub(crate) struct Set {
    line: text::Line,
    /// The left end of the first line.
    at: Point,
    /// What they are about, on the page.
    about: Option<Point>,
    /// The corners of the box around them, with its panel.
    pub hull: Hull,
    /// The same without the panel.
    own: Hull,
    /// Degrees against the clock.
    turn: f64,
}

/// The box around four corners.
fn around(hull: &Hull) -> Rect {
    let of = |f: fn(f64, f64) -> f64, g: fn(&Point) -> f64| {
        hull.iter().map(g).reduce(f).unwrap_or_default()
    };
    Rect::from_corners(
        Point::new(of(f64::min, |p| p.x), of(f64::min, |p| p.y)),
        Point::new(of(f64::max, |p| p.x), of(f64::max, |p| p.y)),
    )
}

impl Set {
    fn bounds(&self) -> Rect {
        around(&self.hull)
    }

    /// How wide its words are, and how far they go over the line that they stand on and under it. Words without long letters
    /// take as much room as others, so that they line up.
    pub(super) fn reach(&self, text: &Text, style: &Style) -> [f64; 3] {
        let r = around(&self.own);
        if self.turn != 0.0 {
            return [r.w, -r.y, r.bottom()];
        }
        let size = text.font.points(style.text_size, style);
        let cut = text.font.cut(Weight::Regular, style);
        let usual = text::line("lp", size, cut);
        let (rise, fall) = (self.line.rise, self.line.fall);
        [self.line.width, rise.max(usual.rise), fall.max(usual.fall)]
    }

    /// The box around the words alone.
    pub fn inner(&self) -> Rect {
        around(&self.own)
    }
}

/// How far the letters go under their line, per size: the box around words holds them.
const UNDER: f64 = 0.2;

/// Between words and the point that they are put beside, in sizes of the text.
const BESIDE: f64 = 0.55;

impl Text {
    fn pad(&self, size: f64) -> f64 {
        self.panel.as_ref().map_or(0.0, |f| f.pad * size)
    }

    /// Lays out the words with this part of them at `at`.
    fn set_at(
        &self,
        style: &Style,
        at: Point,
        about: Option<Point>,
        across: Across,
        up: Up,
        turn: f64,
    ) -> Set {
        let part = match across {
            Across::Left => 0.0,
            Across::Center => 0.5,
            Across::Right => 1.0,
        };
        let size = self.font.points(style.text_size, style);
        let cut = self.font.cut(Weight::Regular, style);
        let line = text::block(&self.words, size, cut, self.lines.unwrap_or(part));
        let (rise, fall) = (line.rise, line.fall + UNDER * size);
        let (sin, cos) = turn.to_radians().sin_cos();
        let turned = |x: f64, y: f64| Point::new(x * cos + y * sin, -x * sin + y * cos);
        // Corners about the left end of the line.
        let pad = self.pad(size);
        let corners = |pad: f64| {
            let (l, t, r, b) = (-pad, -rise - pad, line.width + pad, fall + pad);
            [turned(l, t), turned(r, t), turned(r, b), turned(l, b)]
        };
        let origin = if turn == 0.0 || self.turn_at_place {
            let x = part * line.width;
            let y = match up {
                Up::Top => -rise,
                Up::Center => (line.fall - rise) / 2.0,
                Up::Baseline => 0.0,
                Up::Bottom => fall,
            };
            let p = turned(x, y);
            Point::new(at.x - p.x, at.y - p.y)
        } else {
            let all = corners(0.0);
            let (xs, ys) = (all.map(|p| p.x), all.map(|p| p.y));
            let least = |v: [f64; 4]| v.into_iter().fold(f64::INFINITY, f64::min);
            let most = |v: [f64; 4]| v.into_iter().fold(f64::NEG_INFINITY, f64::max);
            let y = match up {
                Up::Top => least(ys),
                Up::Center => (least(ys) + most(ys)) / 2.0,
                Up::Baseline | Up::Bottom => most(ys),
            };
            Point::new(at.x - (least(xs) + part * (most(xs) - least(xs))), at.y - y)
        };
        let here = |pad: f64| corners(pad).map(|p| Point::new(p.x + origin.x, p.y + origin.y));
        Set {
            hull: here(pad),
            own: here(0.0),
            line,
            at: origin,
            about,
            turn,
        }
    }

    /// The words with the left end of their line at the origin of the page.
    pub(super) fn set_alone(&self, style: &Style) -> Set {
        let across = self.across.unwrap_or(Across::Left);
        let mut set = self.set_at(
            style,
            Point::default(),
            None,
            across,
            Up::Baseline,
            self.turn,
        );
        let back = -around(&set.own).x;
        set.at = set.at.moved(back, 0.0);
        set.own = set.own.map(|p| p.moved(back, 0.0));
        set.hull = set.hull.map(|p| p.moved(back, 0.0));
        set
    }

    /// Lays out words that have a place. `None` for those that have none, or one that can't be seen.
    fn set(&self, style: &Style, grounds: &Grounds) -> Option<Set> {
        let about = match &self.about {
            Some(spot) => Some(grounds.find(self, style, spot, None)?),
            None => None,
        };
        let at = grounds.find(self, style, self.at.as_ref()?, about)?;
        let across = self.across.unwrap_or(Across::Left);
        let up = self.up.unwrap_or(Up::Baseline);
        let turn = grounds.turn(self);
        if !self.wrap {
            return Some(self.set_at(style, at, about, across, up, turn));
        }
        let size = self.font.points(style.text_size, style);
        let free = free(at, across, turn, grounds.page) - 2.0 * self.pad(size);
        let lines = wrap(
            &self.words,
            size,
            self.font.cut(Weight::Regular, style),
            free,
        );
        let lines: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
        let broken = Self {
            words: lines.join("\n"),
            ..self.clone()
        };
        Some(broken.set_at(style, at, about, across, up, turn))
    }

    /// Places about a point, the best first.
    fn around(&self, about: Point, style: &Style) -> Vec<Set> {
        let size = self.font.points(style.text_size, style);
        let near = BESIDE * size + self.pad(size);
        // With an arrow they stand farther off, so that it can be seen.
        let rings: &[f64] = if self.arrow.is_some() {
            &[2.6, 3.6]
        } else {
            &[1.0, 1.8]
        };
        let sides = [
            (1.0, -1.0, Across::Left, Up::Bottom),
            (1.0, 0.0, Across::Left, Up::Center),
            (0.0, -1.0, Across::Center, Up::Bottom),
            (1.0, 1.0, Across::Left, Up::Top),
            (-1.0, -1.0, Across::Right, Up::Bottom),
            (-1.0, 0.0, Across::Right, Up::Center),
            (0.0, 1.0, Across::Center, Up::Top),
            (-1.0, 1.0, Across::Right, Up::Top),
        ];
        let mut out = Vec::new();
        for ring in rings {
            for (x, y, across, up) in sides {
                // Diagonal places are as near as the straight ones.
                let far = ring * near * if x != 0.0 && y != 0.0 { 0.62 } else { 1.0 };
                // The bottom of words has room under it already.
                let y = if y < 0.0 {
                    y * (far - 0.12 * size).max(0.0)
                } else {
                    y * far
                };
                let at = Point::new(about.x + x * far, about.y + y);
                out.push(self.set_at(style, at, Some(about), across, up, self.turn));
            }
        }
        out
    }

    /// How wide and high it is, with its panel.
    pub(crate) fn size(&self, style: &Style) -> (f64, f64) {
        let set = self.set_at(
            style,
            Point::default(),
            None,
            Across::Left,
            Up::Baseline,
            0.0,
        );
        let b = set.bounds();
        (b.w, b.h)
    }

    /// It at its place in a chart, so many points under it.
    pub(crate) fn standing(&self, style: &Style, chart: Rect, down: f64) -> Vec<Shape> {
        let grounds = Grounds {
            data: &|_| None,
            through: &|_, p| p,
            chart: Rect::new(chart.x, chart.y + down, chart.w, chart.h),
            page: chart,
            dpi: 72.0,
        };
        let set = self.set(style, &grounds);
        set.map_or(Vec::new(), |set| self.shapes(&set, style))
    }

    pub(crate) fn shapes(&self, set: &Set, style: &Style) -> Vec<Shape> {
        let alpha = self.common.alpha;
        let size = self.font.points(style.text_size, style);
        let mut out = Vec::new();
        if let (Some(arrow), Some(about)) = (&self.arrow, set.about) {
            let [a, _, c, _] = set.hull;
            // Without words it goes from the place itself.
            let middle = if self.words.is_empty() {
                set.at
            } else {
                Point::new((a.x + c.x) / 2.0, (a.y + c.y) / 2.0)
            };
            let arrow = Arrow {
                alpha: arrow.alpha * alpha,
                size: arrow.size.or(Some(size)),
                ..arrow.clone()
            };
            let from = (!self.words.is_empty()).then_some(&set.hull);
            let drawn = out.len();
            out.extend(arrow.shapes(middle, about, from, style.muted, style));
            effects::over(&mut out, drawn, &arrow.effects);
        }
        let mut ink = style.ink;
        if let Some(panel) = &self.panel {
            let panel = panel.shape(&set.line, set.at, set.turn, size, alpha, style);
            ink = ink_on(panel.fill.unwrap_or(style.paper), style);
            let drawn = out.len();
            let effects = self.panel.as_ref().map_or(&[][..], |p| &p.effects);
            out.push(panel);
            effects::over(&mut out, drawn, effects);
        }
        let color = self.font.paint(ink, style).fade(alpha);
        let drawn = out.len();
        out.extend(
            set.line
                .shape(color)
                .map(|s| s.moved(1.0, set.turn, set.at)),
        );
        effects::over(&mut out, drawn, &self.font.effects);
        out
    }
}

impl Panel {
    /// Around a line that begins at `at` and is turned about it.
    pub(crate) fn shape(
        &self,
        line: &text::Line,
        at: Point,
        turn: f64,
        size: f64,
        alpha: f64,
        style: &Style,
    ) -> Shape {
        let pad = self.pad * size;
        let r = Rect::new(
            -pad,
            -line.rise - pad,
            line.width + 2.0 * pad,
            line.rise + line.fall + UNDER * size + 2.0 * pad,
        );
        // Letters are in the middle of it: what hangs under the line is not much to the eye.
        let r = Rect::new(r.x, r.y - 0.06 * size, r.w, r.h);
        self.outline(r, pad, size, alpha, style)
            .moved(1.0, turn, at)
    }

    /// Around something that takes this room.
    pub(super) fn around(&self, r: Rect, size: f64, alpha: f64, style: &Style) -> Shape {
        let pad = self.pad * size;
        let r = Rect::new(r.x - pad, r.y - pad, r.w + 2.0 * pad, r.h + 2.0 * pad);
        self.outline(r, pad, size, alpha, style)
    }

    /// Of this size, of which `pad` at each side is more than what is in it needs.
    fn outline(&self, r: Rect, pad: f64, size: f64, alpha: f64, style: &Style) -> Shape {
        let middle = Point::new(r.x + r.w / 2.0, r.y + r.h / 2.0);
        let path = match self.shape {
            PanelShape::Box => rounded(r, self.radius * size),
            PanelShape::Circle => {
                let inner = (r.w - 2.0 * pad).hypot(r.h - 2.0 * pad);
                Path::circle(inner / 2.0 + pad).translated(middle.x, middle.y)
            }
            PanelShape::Ellipse => {
                let (w, h) = (r.w / 2.0 * 1.3, r.h / 2.0 * 1.3);
                Path::circle(1.0).map(|p| Point::new(middle.x + p.x * w, middle.y + p.y * h))
            }
            PanelShape::Sign(left, right) => {
                let point = r.h * 0.55;
                let mut corners = vec![Point::new(r.x, r.y), Point::new(r.right(), r.y)];
                if right {
                    corners.push(Point::new(r.right() + point, middle.y));
                }
                corners.extend([
                    Point::new(r.right(), r.bottom()),
                    Point::new(r.x, r.bottom()),
                ]);
                if left {
                    corners.push(Point::new(r.x - point, middle.y));
                }
                Path::polygon(&corners)
            }
        };
        let color = |paint: Option<Paint>, usual: Color| match paint {
            Some(Paint::Fixed(color)) => color,
            Some(Paint::Cycle(i)) => style.look(i).color,
            None => usual,
        };
        let opaque = self.alpha * alpha;
        Shape {
            stroke: self.edge.filter(|_| self.width > 0.0).map(|edge| Stroke {
                round: true,
                dash: self.dash.lengths(self.width),
                ..Stroke::solid(color(Some(edge), style.muted).fade(opaque), self.width)
            }),
            ..Shape::filled(path, color(self.fill, style.paper).fade(opaque))
        }
    }
}

impl Axes {
    /// Words with their left end at a point of the data.
    pub fn text(&mut self, x: f64, y: f64, words: impl Into<String>) -> &mut Text {
        self.add(Text::new(words, [x, y]))
    }

    /// Words about a point of the data. They stand beside it, where there is room, unless [`Text::at`] puts them somewhere;
    /// with [`Text::arrow`] an arrow goes from them to the point.
    pub fn annotate(&mut self, words: impl Into<String>, about: impl Into<Spot>) -> &mut Text {
        let about = about.into();
        self.add(Text {
            at: None,
            about: Some(about.clone()),
            ..Text::new(words, about)
        })
    }
}

impl Figure {
    /// Words at a place of the figure, in parts of it: across from the left and up from the bottom.
    pub fn text(&mut self, x: f64, y: f64, words: impl Into<String>) -> &mut Text {
        let place = Spot::of([x, y], Ground::Figure);
        self.texts.push(Text::new(words, place));
        self.texts.last_mut().expect("it was just added")
    }
}

/// Where a place is on the page, for something in a chart. `about` is what it may be told from, and `size` that of letters.
pub(super) fn find(chart: &Chart, spot: &Spot, about: Option<Point>, size: f64) -> Option<Point> {
    let boxes = |of: usize, i: usize| chart.box_of(of, i);
    let data = |v: [f64; 3]| chart.place(v, 0.0).map(|p| p.0);
    let grounds = Grounds {
        data: &data,
        through: &|way, p| chart.route(way, &boxes).apply(p),
        chart: chart.rect,
        page: chart.page,
        dpi: chart.dpi(),
    };
    grounds.of(spot, about, None, size)
}

/// Words that something else than the chart itself draws, at the place that they have by themselves.
pub(crate) fn set_in(text: &Text, chart: &Chart) -> Option<Set> {
    let boxes = |of: usize, i: usize| chart.box_of(of, i);
    let data = |v: [f64; 3]| chart.place(v, 0.0).map(|p| p.0);
    let grounds = Grounds {
        data: &data,
        through: &|way, p| chart.route(way, &boxes).apply(p),
        chart: chart.rect,
        page: chart.page,
        dpi: chart.dpi(),
    };
    text.set(chart.style, &grounds)
}

/// Words that are on the figure and in no chart, at their place. `page` is the figure as a chart.
pub(crate) fn set_on_figure(text: &Text, page: &Chart) -> Option<Set> {
    let boxes = |of: usize, i: usize| page.box_of(of, i);
    let grounds = Grounds {
        data: &|_| None,
        through: &|way, p| page.route(way, &boxes).apply(p),
        chart: page.rect,
        page: page.page,
        dpi: page.dpi(),
    };
    text.set(page.style, &grounds)
}

/// What is written on a figure and not in one of its charts.
pub(crate) fn on_figure(texts: &[Text], page: &Chart, out: &mut Vec<Shape>) {
    for text in texts.iter().filter(|t| t.common.visible) {
        if let Some(set) = set_on_figure(text, page) {
            out.extend(text.shapes(&set, page.style));
        }
    }
}

/// How much of a box is in another.
fn shared(a: &Rect, b: &Rect) -> f64 {
    let w = a.right().min(b.right()) - a.x.max(b.x);
    let h = a.bottom().min(b.bottom()) - a.y.max(b.y);
    w.max(0.0) * h.max(0.0)
}

/// How far a point is from a box.
fn off(b: &Rect, p: Point) -> f64 {
    let x = (b.x - p.x).max(p.x - b.right()).max(0.0);
    let y = (b.y - p.y).max(p.y - b.bottom()).max(0.0);
    x.hypot(y)
}

/// How much words beside a point look like the name of another one: nothing where that is clearly farther, and 1 where they
/// touch it.
fn mistaken(b: &Rect, own: Point, points: &[Point], clear: f64) -> f64 {
    let others = points
        .iter()
        .filter(|p| (p.x - own.x).hypot(p.y - own.y) > 1.0);
    let nearest = others.map(|p| off(b, *p)).fold(f64::INFINITY, f64::min);
    (1.0 - nearest / (off(b, own) + clear)).max(0.0)
}

/// Gives all words of a chart their places: first to those that have one, and then to the others where nothing is in the
/// way. By the numbers of the artists.
pub(crate) fn places(chart: &Chart, artists: &[Box<dyn Artist>]) -> Vec<Option<Set>> {
    // Some stand beside others that came before them.
    let out: RefCell<Vec<Option<Set>>> = RefCell::default();
    let boxes = |of: usize, i: usize| match artists.get(i).and_then(|a| a.get::<Text>()) {
        Some(_) if Some(of) == chart.number => {
            out.borrow().get(i).and_then(|s| s.as_ref().map(Set::inner))
        }
        _ => chart.box_of(of, i),
    };
    let data = |v: [f64; 3]| chart.place(v, 0.0).map(|p| p.0);
    let grounds = Grounds {
        data: &data,
        through: &|way, p| chart.route(way, &boxes).apply(p),
        chart: chart.rect,
        page: chart.page,
        dpi: chart.dpi(),
    };
    let style = chart.style;
    let text = |i: usize| artists[i].get::<Text>().filter(|t| t.common.is_seen());
    // What is about a point of the data goes with it beyond the limits.
    let seen = |t: &Text| {
        let Some(about) = &t.about else { return true };
        let of_data = about.is_of_data() && t.common.transform.is_none();
        match t.only_inside.unwrap_or(of_data) {
            false => true,
            true if of_data => chart.holds(about.at),
            true => {
                let at = grounds.find(t, style, about, None);
                at.is_some_and(|p| chart.is_inside(p))
            }
        }
    };
    for i in 0..artists.len() {
        let set = text(i)
            .filter(|t| seen(t))
            .and_then(|t| t.set(style, &grounds));
        out.borrow_mut().push(set);
    }
    let free: Vec<usize> = (0..artists.len())
        .filter(|&i| text(i).is_some_and(|t| t.at.is_none() && seen(t)))
        .collect();
    if free.is_empty() {
        return out.into_inner();
    }
    let (mut in_the_way, mut points) = (Vec::new(), Vec::new());
    for artist in artists.iter().filter(|a| a.common().is_seen()) {
        artist.obstacles(chart, &mut in_the_way);
        artist.points(chart, &mut points);
    }
    // What has words of its own is a point too, marker or not.
    let about = |t: &Text| grounds.find(t, style, t.about.as_ref()?, None);
    points.extend(free.iter().filter_map(|&i| about(text(i)?)));
    // Twice, so that the first ones know of the last.
    for _ in 0..2 {
        for &i in &free {
            let Some(t) = text(i) else { continue };
            let Some(about) = about(t) else { continue };
            let others: Vec<Rect> = (out.borrow().iter().enumerate())
                .filter(|(k, _)| *k != i)
                .filter_map(|(_, set)| set.as_ref().map(Set::bounds))
                .collect();
            // An arrow shows what the words are about, wherever they stand.
            let clear = 0.6 * t.font.points(chart.style.text_size, chart.style);
            let taken = |b: &Rect| match t.arrow {
                Some(_) => 0.0,
                None => mistaken(b, about, &points, clear),
            };
            let cost = |rank: usize, set: &Set| {
                let b = set.bounds();
                let area = (b.w * b.h).max(1e-9);
                let beyond = 1.0 - shared(&b, &chart.rect) / area;
                let words: f64 = others.iter().map(|o| shared(&b, o)).sum();
                let marks: f64 = in_the_way.iter().map(|o| shared(&b, o)).sum();
                0.02 * rank as f64
                    + 3.0 * beyond
                    + 12.0 * words / area
                    + 4.0 * marks / area
                    + 2.0 * taken(&b)
            };
            let sets = t.around(about, chart.style).into_iter().enumerate();
            let best = sets.map(|(rank, set)| (cost(rank, &set), set));
            out.borrow_mut()[i] = best.min_by(|a, b| a.0.total_cmp(&b.0)).map(|b| b.1);
        }
    }
    out.into_inner()
}

impl Artist for Text {
    fn common(&self) -> &Common {
        &self.common
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.common
    }

    fn extent(&self, axis: usize, _: Scope, extent: &mut Extent) {
        // Words do not move the limits, but there has to be a depth in a flat chart.
        if axis == 2 {
            let spot = self.at.as_ref().or(self.about.as_ref());
            extent.add(spot.map_or(0.0, |s| s.at[2]));
        }
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let Some(set) = chart.words_of(self) else {
            return;
        };
        let place = self.about.as_ref().or(self.at.as_ref());
        let place = place.filter(|s| s.is_of_data() && self.common.transform.is_none());
        let key = place.and_then(|s| chart.place(s.at, self.common.zorder));
        // In space words are in front of everything: they would be cut where a surface goes through them.
        let key = match key {
            Some((_, key)) if chart.space.is_flat() => key,
            _ if chart.space.is_flat() => self.common.zorder,
            _ => f64::MAX / 4.0,
        };
        let clip = (self.common.clipping.on == Some(true)).then_some(Clip::Rect(chart.rect));
        for shape in self.shapes(set, chart.style) {
            marks.push(
                key,
                Shape {
                    clip: clip.clone(),
                    ..shape
                },
            );
        }
    }

    fn places_itself(&self) -> bool {
        true
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let color = self.font.paint(chart.style.ink, chart.style);
        let line = self
            .font
            .line("Aa", area.h / text::CAP, Weight::Regular, chart.style);
        out.extend(
            line.shape(color)
                .map(|s| s.moved(1.0, 0.0, Point::new(area.x, area.bottom()))),
        );
    }

    fn is_note(&self) -> bool {
        true
    }

    fn room(&self, limits: &Limits, style: &Style, (w, h): (f64, f64)) -> [f64; 4] {
        let chart = Rect::new(0.0, 0.0, w, h);
        let data = |v: [f64; 3]| {
            let (x, y) = (limits.unit(0, v[0]), limits.unit(1, v[1]));
            (x.is_finite() && y.is_finite()).then(|| Point::new(x * w, (1.0 - y) * h))
        };
        // What does not move with the chart asks for no room beside it.
        let own = limits.chart;
        let on_page = |g: &Ground| match g {
            Ground::Figure | Ground::FigurePoints | Ground::FigurePixels => true,
            Ground::Through(way) => !way.is_at_chart(own),
            _ => false,
        };
        let spots = self.at.iter().chain(&self.about);
        let moved = self.common.transform.as_ref();
        let on_page = spots.flat_map(|s| &s.of).any(on_page);
        if self.wrap || on_page || moved.is_some_and(|t| !t.is_at_chart(own)) {
            return [0.0; 4];
        }
        let stage = Stage::of_one(limits, chart);
        let grounds = Grounds {
            data: &data,
            through: &|way, p| stage.route_to_page(way, Some(own), &|_, _| None).apply(p),
            chart,
            page: chart,
            dpi: stage.dpi,
        };
        let Some(set) = self.set(style, &grounds) else {
            return [0.0; 4];
        };
        if set.about.is_some_and(|p| {
            self.about.as_ref().is_some_and(Spot::is_of_data)
                && moved.is_none()
                && self.only_inside != Some(false)
                && !(p.x >= -1e-6 && p.x <= w + 1e-6 && p.y >= -1e-6 && p.y <= h + 1e-6)
        }) {
            return [0.0; 4];
        }
        let b = set.bounds();
        // Words that are far away were left behind by the limits, and would take all the room.
        let room = [-b.x, -b.y, b.right() - w, b.bottom() - h];
        let most = [w, h, w, h].map(|side| 0.6 * side);
        std::array::from_fn(|i| {
            if room[i] > most[i] {
                0.0
            } else {
                room[i].max(0.0)
            }
        })
    }

    fn between(&self, to: &(dyn Artist + 'static), t: f64, _: &Style) -> Option<Box<dyn Artist>> {
        let to: &Self = to.get()?;
        if to.words != self.words {
            return None;
        }
        let way = |a: &Option<Spot>, b: &Option<Spot>| match (a, b) {
            (Some(a), Some(b)) => a.toward(b, t).map(Some),
            (None, None) => Some(None),
            _ => None,
        };
        let mut now = if t < 0.5 { self.clone() } else { to.clone() };
        now.at = way(&self.at, &to.at)?;
        now.about = way(&self.about, &to.about)?;
        now.turn = self.turn + (to.turn - self.turn) * t;
        now.common.alpha = self.common.alpha + (to.common.alpha - self.common.alpha) * t;
        Some(Box::new(now))
    }
}
