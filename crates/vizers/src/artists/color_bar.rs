//! The bar that says which colour is which number: beside a chart, beside several, or in a chart of its own.

use std::borrow::Cow;
use std::sync::Arc;

use super::scale::{Filling, Shades};
use crate::axes::Align;
use crate::axis::AxisSide;
use crate::backend::Image;
use crate::color::Color;
use crate::error::{Error, Result};
use crate::figure::Figure;
use crate::font::Font;
use crate::geom::{Path, Point, Rect};
use crate::layout::{Chart, SIDE_GAP};
use crate::norm::Spread;
use crate::scale::Scale;
use crate::scene::{Picture, Shape, Stroke};
use crate::style::Style;
use crate::text::{self, CAP, LINE, Weight};
use crate::ticks::find;

/// A side of a chart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Edge {
    Left,
    Above,
    #[default]
    Right,
    Below,
}

impl Edge {
    /// Left, above, right and below are 0 to 3, as in everything that has four sides.
    pub(crate) fn index(self) -> usize {
        self as usize
    }

    /// Whether what is there stands upright.
    pub(crate) fn is_upright(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }
}

/// A bar of all colours with numbers.
#[derive(Clone, Debug, PartialEq)]
pub struct ColorBar {
    /// What the numbers are.
    pub label: String,
    /// Where the numbers stand; `None` is at round ones.
    pub ticks: Option<Vec<f64>>,
    /// Words in place of the numbers, one for each of `ticks`.
    pub names: Option<Vec<String>>,
    /// How long it is, as a part of the side that it stands at.
    pub length: f64,
    /// Whether it ends in points, below and above, for values beyond the ends.
    pub pointed: Option<(bool, bool)>,
    /// The side of the chart, which is also where the numbers are. Above and below, the bar lies.
    pub side: Edge,
    /// Whether there are lines between the steps of colours.
    pub lines: bool,
    /// Whether steps are as long as the numbers that they stand for, and not all alike.
    pub proportional: bool,
    /// Where a bar that is shorter than its side stands along it: 0 is at its low end, which is at the left or below.
    pub anchor: f64,
    /// Whether there are marks at the numbers, and small ones between them.
    pub small_marks: bool,
    /// The look of the numbers.
    pub font: Font,
    /// Whether numbers are written.
    pub numbers: bool,
    /// Where each number stands by its place: 0 is before it, towards the low end, 0.5 in its middle and 1 after it. Those
    /// that are not here are in the middle.
    pub lean: Vec<f64>,
    /// The look of `label`.
    pub label_font: Font,
    /// Where `label` stands along the bar: left is its low end.
    pub label_align: Align,
    /// Whether the label of an upright bar reads downwards.
    pub label_down: bool,
    /// How much further away the label is than it is by itself, in points.
    pub label_gap: f64,
    /// Contour lines that are drawn on the bar too, each by the number of its chart and its own number there.
    pub contours: Vec<(usize, usize)>,
}

impl Default for ColorBar {
    fn default() -> Self {
        Self {
            label: String::new(),
            ticks: None,
            names: None,
            length: 1.0,
            pointed: None,
            side: Edge::Right,
            lines: false,
            proportional: false,
            anchor: 0.5,
            small_marks: false,
            font: Font::default(),
            numbers: true,
            lean: Vec::new(),
            label_font: Font::default(),
            label_align: Align::Center,
            label_down: false,
            label_gap: 0.0,
            contours: Vec::new(),
        }
    }
}

impl ColorBar {
    const WIDTH: f64 = 12.0;
    /// Between the bar and its numbers.
    const GAP: f64 = 6.0;
    const POINT: f64 = 11.0;

    fn line(&self, words: &str, style: &Style) -> text::Line {
        self.font
            .line(words, style.text_size, Weight::Regular, style)
    }

    /// The bar itself in the room beside a chart.
    pub(crate) fn body(&self, area: Rect) -> Rect {
        let (part, wide) = (self.length.clamp(0.0, 1.0), Self::WIDTH);
        if self.side.is_upright() {
            let long = area.h * part;
            let x = match self.side {
                Edge::Left => area.right() - wide,
                _ => area.x,
            };
            let above = (area.h - long) * (1.0 - self.anchor);
            Rect::new(x, area.y + above, wide, long)
        } else {
            let long = area.w * part;
            let y = match self.side {
                Edge::Above => area.bottom() - wide,
                _ => area.y,
            };
            Rect::new(area.x + (area.w - long) * self.anchor, y, long, wide)
        }
    }
}

/// What the colours of an artist are in a style: all that a colour bar shows. An artist gives it from its [`Shades`].
#[derive(Clone, Debug)]
pub struct Colors<'a> {
    pub(super) shades: Cow<'a, Shades>,
    pub(super) filling: Filling,
    /// How much is seen of them, from 0 to 1.
    pub(super) alpha: f64,
}

impl Colors<'_> {
    /// The bar beside the chart of the artist, if it has one.
    pub(crate) fn own(&self) -> Option<&ColorBar> {
        self.shades.bar.as_ref()
    }

    /// How much room the numbers and the name of a bar need beside it, and how wide the widest number is.
    fn words(&self, bar: &ColorBar, style: &Style) -> (f64, f64) {
        let size = style.text_size;
        // How many numbers there will be depends on the length, which is not known yet.
        let widest = (2..12)
            .flat_map(|count| self.ticks(bar, count as f64))
            .map(|t| bar.line(&t.1, style).width)
            .fold(0.0, f64::max);
        let label = if bar.label.is_empty() {
            0.0
        } else {
            (LINE + 0.2) * bar.label_font.points(size, style) + bar.label_gap
        };
        let numbers = if widest == 0.0 {
            0.0
        } else if bar.side.is_upright() {
            ColorBar::GAP + widest
        } else {
            ColorBar::GAP + CAP * bar.font.points(size, style)
        };
        (numbers + label, widest)
    }

    /// The room that a bar needs beside a chart.
    pub(crate) fn room(&self, bar: &ColorBar, style: &Style) -> f64 {
        ColorBar::WIDTH + self.words(bar, style).0
    }

    /// The room that only its words need, around a chart which the bar fills: left, above, right and below.
    pub(crate) fn around(&self, bar: &ColorBar, style: &Style) -> [f64; 4] {
        let (room, widest) = self.words(bar, style);
        let mut around = [0.0; 4];
        around[bar.side.index()] = room;
        // The first and the last number are half beside the bar.
        let half = if bar.side.is_upright() {
            [1, 3].map(|i| (i, CAP * style.text_size / 2.0))
        } else {
            [0, 2].map(|i| (i, widest / 2.0))
        };
        half.into_iter().for_each(|(i, room)| around[i] = room);
        around
    }

    fn ticks(&self, bar: &ColorBar, count: f64) -> Vec<(f64, String)> {
        let mut ticks = self.shades.ticks(bar, &self.filling, count);
        if !bar.numbers {
            ticks.iter_mut().for_each(|t| t.1.clear());
        }
        ticks
    }

    /// Places between these ones, as an axis has small marks between its numbers.
    fn between(&self, bar: &ColorBar, places: &[f64]) -> Vec<f64> {
        let fitted = self.shades.fitted();
        if !matches!(self.filling, Filling::Smooth) {
            return Vec::new();
        }
        let scale = match fitted.spread() {
            Spread::Log => Scale::log(10.0),
            _ => Scale::Linear,
        };
        let large: Vec<f64> = places.iter().map(|t| fitted.invert(*t)).collect();
        let small = find::between(&large, fitted.min(), fitted.max(), &scale, 0);
        let small = small.into_iter().map(|v| self.position(bar, v));
        small.filter(|t| (0.0..=1.0).contains(t)).collect()
    }

    /// Draws a bar into the room beside a chart.
    pub(crate) fn beside(&self, bar: &ColorBar, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        self.fill(bar, chart, bar.body(area), out);
    }

    /// Draws a bar that fills `all`, with its words beside it.
    pub(crate) fn fill(&self, bar: &ColorBar, chart: &Chart, all: Rect, out: &mut Vec<Shape>) {
        let (style, size) = (chart.style, chart.style.text_size);
        let map = self.shades.map(style);
        let upright = bar.side.is_upright();
        let (long, wide) = if upright {
            (all.h, all.w)
        } else {
            (all.w, all.h)
        };
        // A place so many points along the bar, from its low end, and across it.
        let at = |along: f64, across: f64| {
            if upright {
                Point::new(all.x + across, all.bottom() - along)
            } else {
                Point::new(all.x + along, all.y + across)
            }
        };
        let filling = &self.filling;
        let beyond = match filling {
            Filling::Steps { beyond, .. } => *beyond,
            _ => [None; 2],
        };
        let wanted = bar
            .pointed
            .unwrap_or((beyond[0].is_some(), beyond[1].is_some()));
        let point = |wanted: bool| {
            if wanted {
                ColorBar::POINT.min(long / 4.0)
            } else {
                0.0
            }
        };
        let (below, above) = (point(wanted.0), point(wanted.1));
        let inner = long - below - above;
        let place = |t: f64| below + t * inner;
        let strip = |from: f64, to: f64| {
            let (a, b) = (at(place(from), 0.0), at(place(to), wide));
            Rect::new(
                a.x.min(b.x),
                a.y.min(b.y),
                (a.x - b.x).abs(),
                (a.y - b.y).abs(),
            )
        };

        match filling {
            Filling::Smooth => {
                const ROWS: usize = 256;
                let t = |i: usize| (i as f64 + 0.5) / ROWS as f64;
                let colors: Vec<Color> = (0..ROWS).map(|i| map.at(t(i)).fade(self.alpha)).collect();
                out.push(row(&colors, strip(0.0, 1.0), upright));
            }
            Filling::Steps { edges, colors, .. } if bar.proportional => {
                let places = edges.iter().map(|e| self.position(bar, *e));
                let places: Vec<f64> = places.collect();
                for (ends, color) in places.windows(2).zip(colors) {
                    out.push(row(&[*color], strip(ends[0], ends[1]), upright));
                }
            }
            Filling::Steps { colors, .. } => out.push(row(colors, strip(0.0, 1.0), upright)),
            Filling::Lines(lines) => {
                for (v, stroke) in lines {
                    let t = self.position(bar, *v);
                    if (0.0..=1.0).contains(&t) {
                        let stroke = Stroke {
                            width: stroke.width.max(2.0),
                            dash: Vec::new(),
                            ..stroke.clone()
                        };
                        let path = Path::segment(at(place(t), 0.0), at(place(t), wide));
                        out.push(Shape::stroked(path, stroke));
                    }
                }
            }
        }
        if let (Filling::Steps { edges, .. }, true) = (filling, bar.lines) {
            let mut path = Path::new();
            for t in edges.iter().map(|e| self.position(bar, *e)) {
                path.extend(Path::segment(at(place(t), 0.0), at(place(t), wide)));
            }
            out.push(Shape::stroked(path, Stroke::solid(style.ink, 0.8)));
        }
        for &(chart_of, i) in &bar.contours {
            let of = chart.figure.axes.get(chart_of);
            let colors = of.and_then(|ax| ax.colors_of(i, style));
            let Some(Filling::Lines(lines)) = colors.map(|c| c.filling) else {
                continue;
            };
            for (v, stroke) in lines {
                let t = self.position(bar, v);
                if (0.0..=1.0).contains(&t) {
                    let path = Path::segment(at(place(t), 0.0), at(place(t), wide));
                    out.push(Shape::stroked(path, stroke));
                }
            }
        }
        let ends = [
            (below, below, 0.0, beyond[0], -1.0),
            (above, long - above, long, beyond[1], 2.0),
        ];
        for (high, edge, tip, color, t) in ends {
            if high > 0.0 {
                let points = [at(edge, 0.0), at(edge, wide), at(tip, wide / 2.0)];
                let color = color.unwrap_or_else(|| map.at(t).fade(self.alpha));
                out.push(Shape::filled(Path::polygon(&points), color));
            }
        }

        // Lying, numbers stand beside each other and need more room.
        let (_, widest) = self.words(bar, style);
        let each = if upright {
            46.0 / 13.0 * size
        } else {
            (46.0 / 13.0 * size).max(widest + 1.6 * size)
        };
        let mut count = (inner / each).max(1.0);
        let mut marks = self.ticks(bar, count);
        // One number alone does not say which colour is which: then the numbers stand closer.
        while marks.len() < 2 && bar.ticks.is_none() && bar.numbers && count < 4.0 {
            count += 1.0;
            marks = self.ticks(bar, count);
        }
        // Numbers that would touch are left out, unless they were asked for.
        if bar.ticks.is_none() {
            let needs = |words: &str| {
                if upright {
                    LINE * size
                } else {
                    bar.line(words, style).width + 0.5 * size
                }
            };
            let mut last = f64::NEG_INFINITY;
            marks.retain(|(t, words)| {
                let free = (t - last) * inner >= needs(words);
                if free {
                    last = *t;
                }
                free
            });
        }
        if bar.small_marks {
            let (near, out_by) = match bar.side {
                Edge::Right | Edge::Below => (wide, 1.0),
                Edge::Left | Edge::Above => (0.0, -1.0),
            };
            let places: Vec<f64> = marks.iter().map(|m| m.0).collect();
            let mut path = Path::new();
            let small = self.between(bar, &places);
            for (places, long) in [(places, 4.0), (small, 2.5)] {
                for t in places.into_iter().map(place) {
                    path.extend(Path::segment(at(t, near), at(t, near + out_by * long)));
                }
            }
            out.push(Shape::stroked(path, Stroke::solid(style.muted, 0.8)));
        }
        let half = CAP * bar.font.points(size, style) / 2.0;
        let ink = bar.font.paint(style.muted, style);
        let mut far: f64 = 0.0;
        for (i, (t, words)) in marks.into_iter().enumerate() {
            if words.is_empty() {
                continue;
            }
            let along = place(t);
            let lean = bar.lean.get(i).copied().unwrap_or(0.5);
            // How much of a number is before its place, from the low end.
            let (down, align) = (2.0 * half * (1.0 - lean), 1.0 - lean);
            let (spot, align) = match bar.side {
                Edge::Right => (at(along - down, wide + ColorBar::GAP), 0.0),
                Edge::Left => (at(along - down, -ColorBar::GAP), 1.0),
                Edge::Above => (at(along, -ColorBar::GAP), align),
                Edge::Below => (at(along, wide + ColorBar::GAP + 2.0 * half), align),
            };
            let line = bar.line(&words, style);
            let spot = Point::new(spot.x - align * line.width, spot.y);
            if let Some(label) = line.shape(ink) {
                far = far.max(if upright { line.width } else { 2.0 * half });
                out.push(label.moved(1.0, 0.0, spot));
            }
        }
        let line = (bar.label_font).line(&bar.label, size, Weight::Regular, style);
        if let Some(label) = line.shape(bar.label_font.paint(style.muted, style)) {
            let size = line.size();
            let numbers = if far > 0.0 { ColorBar::GAP + far } else { 0.0 } + bar.label_gap;
            let part = match bar.label_align {
                Align::Left => 0.0,
                Align::Center => 0.5,
                Align::Right => 1.0,
            };
            // Beyond the words of the bar, as far as the feet of the letters are from it.
            let (out_by, in_by) = ((LINE - 0.1) * size, 0.5 * size);
            let down = bar.label_down && upright;
            let across = match (bar.side, down) {
                (Edge::Right, false) | (Edge::Below, _) => wide + numbers + out_by,
                (Edge::Right, true) => wide + numbers + in_by,
                (Edge::Left, true) => -numbers - out_by,
                _ => -numbers - in_by,
            };
            let begin = part * (long - line.width);
            let (along, degrees) = match (upright, down) {
                (false, _) => (begin, 0.0),
                (true, false) => (begin, 90.0),
                (true, true) => (begin + line.width, -90.0),
            };
            out.push(label.moved(1.0, degrees, at(along, across)));
        }
    }

    fn position(&self, bar: &ColorBar, v: f64) -> f64 {
        self.shades.position(v, &self.filling, bar.proportional)
    }
}

/// Colours beside each other, from the left or from below. As one picture they have no gaps between them.
fn row(colors: &[Color], area: Rect, upright: bool) -> Shape {
    let bytes = |c: &Color| [c.r, c.g, c.b, c.a];
    let (n, pixels): (u32, Vec<u8>) = (
        colors.len() as u32,
        if upright {
            colors.iter().rev().flat_map(bytes).collect()
        } else {
            colors.iter().flat_map(bytes).collect()
        },
    );
    Shape::from(Picture {
        image: Arc::new(Image {
            width: if upright { 1 } else { n },
            height: if upright { n } else { 1 },
            pixels,
        }),
        area,
        smooth: false,
        turned: None,
    })
}

/// Where the colours of a [`SharedBar`] come from.
#[derive(Clone, Debug, PartialEq)]
pub enum BarOf {
    /// An artist: the number of its chart, and its own number there.
    Artist(usize, usize),
    /// A map and a norm that nothing in the figure has to have.
    Shades(Box<Shades>),
}

/// Where a [`SharedBar`] is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BarPlace {
    /// At one side of all these charts together.
    Beside(Vec<usize>),
    /// It fills this chart.
    Inside(usize),
}

impl BarPlace {
    pub(crate) fn is_inside(&self, chart: usize) -> bool {
        *self == Self::Inside(chart)
    }
}

/// A colour bar that belongs to the figure, and not to the chart whose colours it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct SharedBar {
    pub of: BarOf,
    pub place: BarPlace,
    pub bar: ColorBar,
    pub visible: bool,
}

impl SharedBar {
    /// What it shows, if it is shown.
    pub(crate) fn colors<'a>(&'a self, figure: &'a Figure, style: &Style) -> Option<Colors<'a>> {
        match &self.of {
            _ if !self.visible => None,
            BarOf::Artist(chart, i) => figure.axes.get(*chart)?.colors_of(*i, style),
            BarOf::Shades(shades) => Some(shades.colors(style, 1.0)),
        }
    }

    /// How it is drawn. In a chart of its own, what was asked of the axis of that chart is asked of the bar: on which side the
    /// numbers are, whether there are any, and the name.
    pub(crate) fn dressed(&self, figure: &Figure) -> Cow<'_, ColorBar> {
        let BarPlace::Inside(i) = self.place else {
            return Cow::Borrowed(&self.bar);
        };
        let Some(ax) = figure.axes.get(i) else {
            return Cow::Borrowed(&self.bar);
        };
        let axis = ax.axis(usize::from(self.bar.side.is_upright()));
        let side = match (self.bar.side.is_upright(), axis.side) {
            (true, AxisSide::Near) => Edge::Left,
            (true, AxisSide::Far) => Edge::Right,
            (false, AxisSide::Near) => Edge::Below,
            (false, AxisSide::Far) => Edge::Above,
            _ => self.bar.side,
        };
        let label = if self.bar.label.is_empty() {
            &axis.label
        } else {
            &self.bar.label
        };
        Cow::Owned(ColorBar {
            side,
            label: label.clone(),
            numbers: self.bar.numbers && !axis.hide_labels && axis.side != AxisSide::None,
            ..self.bar.clone()
        })
    }
}

impl Figure {
    /// A colour bar of artist `i` in chart `chart`, at the right of several charts together.
    pub fn colorbar(&mut self, chart: usize, i: usize, beside: &[usize]) -> Result<&mut ColorBar> {
        self.add_bar(BarOf::Artist(chart, i), BarPlace::Beside(beside.to_vec()))
    }

    /// The same where it fills a chart of its own, which has no axes then.
    pub fn colorbar_in(&mut self, chart: usize, i: usize, inside: usize) -> Result<&mut ColorBar> {
        self.add_bar(BarOf::Artist(chart, i), BarPlace::Inside(inside))
    }

    /// The general form.
    pub fn add_bar(&mut self, of: BarOf, place: BarPlace) -> Result<&mut ColorBar> {
        let charts = match &place {
            BarPlace::Beside(all) => all.as_slice(),
            BarPlace::Inside(i) => std::slice::from_ref(i),
        };
        if charts.is_empty() || charts.iter().any(|i| *i >= self.axes.len()) {
            return Err(Error::value(
                "a colour bar needs charts that the figure has",
            ));
        }
        if let BarOf::Artist(chart, i) = &of {
            let shown = (self.axes.get(*chart)).and_then(|ax| ax.colors_of(*i, &self.style));
            if shown.is_none() {
                return Err(Error::value(
                    "a colour bar is for what draws numbers as colours",
                ));
            }
        }
        if let BarPlace::Inside(i) = place {
            self.axes[i].hide_axes = true;
            self.face_bar(i, Edge::default());
        }
        let at = self.bars.len();
        self.bars.push(SharedBar {
            of,
            place,
            bar: ColorBar::default(),
            visible: true,
        });
        Ok(&mut self.bars[at].bar)
    }

    /// Another look for bar `i`, or `None` to hide it.
    pub fn set_bar(&mut self, i: usize, bar: Option<ColorBar>) -> Result<()> {
        let Some(shared) = self.bars.get_mut(i) else {
            return Err(Error::value("there is no such bar"));
        };
        shared.visible = bar.is_some();
        let side = shared.bar.side;
        shared.bar = bar.unwrap_or_default();
        if let (BarPlace::Inside(chart), true) = (&shared.place, side != shared.bar.side) {
            let (chart, side) = (*chart, shared.bar.side);
            self.face_bar(chart, side);
        }
        Ok(())
    }

    /// Puts the numbers of a bar that fills a chart on one side of it.
    fn face_bar(&mut self, chart: usize, side: Edge) {
        let far = matches!(side, Edge::Right | Edge::Above);
        let axis = self.axes[chart].axis_mut(usize::from(side.is_upright()));
        axis.side = if far { AxisSide::Far } else { AxisSide::Near };
    }

    /// The room that earlier bars take at the same side of some of the charts that this one stands beside.
    pub(crate) fn room_before(&self, shared: &SharedBar, style: &Style) -> f64 {
        let BarPlace::Beside(charts) = &shared.place else {
            return 0.0;
        };
        let meets = |other: &&SharedBar| match &other.place {
            BarPlace::Beside(others) => {
                other.bar.side == shared.bar.side && others.iter().any(|i| charts.contains(i))
            }
            BarPlace::Inside(_) => false,
        };
        let before = self.bars.iter().take_while(|b| !std::ptr::eq(*b, shared));
        let rooms = before.filter(meets).filter_map(|b| {
            let colors = b.colors(self, style)?;
            Some(colors.room(&b.bar, style) + SIDE_GAP)
        });
        rooms.sum()
    }
}
