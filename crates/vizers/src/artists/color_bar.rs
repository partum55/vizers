//! The bar that says which colour is which number: beside a chart, beside several, or in a chart of its own.

use std::borrow::Cow;
use std::sync::Arc;

use super::scale::{Filling, Shades};
use crate::backend::Image;
use crate::color::Color;
use crate::error::{Error, Result};
use crate::figure::Figure;
use crate::geom::{Path, Point, Rect};
use crate::layout::{Chart, SIDE_GAP};
use crate::scene::{Picture, Shape, Stroke};
use crate::style::Style;
use crate::text::{self, CAP, LINE, Weight};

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
        }
    }
}

impl ColorBar {
    const WIDTH: f64 = 12.0;
    /// Between the bar and its numbers.
    const GAP: f64 = 6.0;
    const POINT: f64 = 11.0;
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
            .map(|t| text::line(&t.1, size, style.cut(Weight::Regular)).width)
            .fold(0.0, f64::max);
        let label = if bar.label.is_empty() {
            0.0
        } else {
            (LINE + 0.2) * size
        };
        let numbers = if widest == 0.0 {
            0.0
        } else if bar.side.is_upright() {
            ColorBar::GAP + widest
        } else {
            ColorBar::GAP + CAP * size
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
        self.shades.ticks(bar, &self.filling, count)
    }

    /// Draws a bar into the room beside a chart.
    pub(crate) fn beside(&self, bar: &ColorBar, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let part = bar.length.clamp(0.0, 1.0);
        let wide = ColorBar::WIDTH;
        let body = if bar.side.is_upright() {
            let long = area.h * part;
            let x = match bar.side {
                Edge::Left => area.right() - wide,
                _ => area.x,
            };
            Rect::new(x, area.y + (area.h - long) / 2.0, wide, long)
        } else {
            let long = area.w * part;
            let y = match bar.side {
                Edge::Above => area.bottom() - wide,
                _ => area.y,
            };
            Rect::new(area.x + (area.w - long) / 2.0, y, long, wide)
        };
        self.fill(bar, chart, body, out);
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
        let mut marks = self.ticks(bar, (inner / each).max(1.0));
        // Numbers that would touch are left out, unless they were asked for.
        if bar.ticks.is_none() {
            let needs = |words: &str| {
                if upright {
                    LINE * size
                } else {
                    text::line(words, size, style.cut(Weight::Regular)).width + 0.5 * size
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
        let half = CAP * size / 2.0;
        let mut far: f64 = 0.0;
        for (t, words) in marks {
            let along = place(t);
            let (spot, align) = match bar.side {
                Edge::Right => (at(along - half, wide + ColorBar::GAP), 0.0),
                Edge::Left => (at(along - half, -ColorBar::GAP), 1.0),
                Edge::Above => (at(along, -ColorBar::GAP), 0.5),
                Edge::Below => (at(along, wide + ColorBar::GAP + 2.0 * half), 0.5),
            };
            if let Some(label) = chart.label(&words, spot, align, false) {
                let width = label.path.bounds().map_or(0.0, |b| b.w);
                far = far.max(if upright { width } else { 2.0 * half });
                out.push(label);
            }
        }
        let origin = Point::new(0.0, 0.0);
        if let Some(label) = chart.label(&bar.label, origin, 0.5, false) {
            let numbers = if far > 0.0 { ColorBar::GAP + far } else { 0.0 };
            let (spot, degrees) = match bar.side {
                Edge::Right => (at(long / 2.0, wide + numbers + (LINE - 0.1) * size), 90.0),
                Edge::Left => (at(long / 2.0, -numbers - 0.5 * size), 90.0),
                Edge::Above => (at(long / 2.0, -numbers - 0.5 * size), 0.0),
                Edge::Below => (at(long / 2.0, wide + numbers + (LINE - 0.1) * size), 0.0),
            };
            out.push(label.moved(1.0, degrees, spot));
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
