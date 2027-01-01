//! Numbers as colours, and the bar beside a chart that says which is which. What draws numbers as colours has a [`Shades`].

use std::sync::Arc;

use super::{Artist, Common, Scope};
use crate::backend::Image;
use crate::color::Color;
use crate::colormap::Colormap;
use crate::error::Result;
use crate::geom::{Path, Point, Rect};
use crate::layout::{Chart, Extent, Marks};
use crate::norm::{FittedNorm, Norm, Spread};
use crate::scene::{Picture, Shape, Stroke};
use crate::style::Style;
use crate::text::{self, CAP, LINE, Weight};
use crate::ticks;

/// How the numbers of an artist become colours.
#[derive(Clone, Debug, PartialEq)]
pub struct Shades {
    /// `None` is the map of the style.
    pub map: Option<Colormap>,
    /// The bar beside the chart, if there is one.
    pub bar: Option<ColorBar>,
    norm: Norm,
    fitted: FittedNorm,
    /// Whether these are lines and arrows, and not areas.
    thin: bool,
}

/// An artist that draws numbers as colours.
pub trait Shaded {
    fn shades(&self) -> &Shades;

    fn shades_mut(&mut self) -> &mut Shades;

    /// Another norm. What it leaves open is taken from the data.
    fn set_norm(&mut self, norm: Norm) -> Result<()>;

    /// Adds the bar that says which colour is which number.
    fn colorbar(&mut self) -> &mut ColorBar {
        self.shades_mut().bar.get_or_insert_default()
    }
}

/// A bar of all colours beside the chart, with numbers.
#[derive(Clone, Debug, PartialEq)]
pub struct ColorBar {
    /// What the numbers are.
    pub label: String,
    /// Where the numbers stand; `None` is at round ones.
    pub ticks: Option<Vec<f64>>,
    /// Words in place of the numbers, one for each of `ticks`.
    pub names: Option<Vec<String>>,
    /// How long it is, as a part of the height of the chart, or of its width if the bar lies.
    pub length: f64,
    /// Whether it ends in points, below and above, for values beyond the ends.
    pub pointed: Option<(bool, bool)>,
    /// The side of the chart that it is at. Above and below it lies.
    pub side: Edge,
    /// The charts that it is for, by their numbers in the figure. Empty is its own alone.
    pub over: Vec<usize>,
    /// The chart whose place it takes, by its number in the figure. Its numbers are then on `side` of it.
    pub within: Option<usize>,
}

/// A side of a chart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Edge {
    Left,
    #[default]
    Right,
    Top,
    Bottom,
}

impl Edge {
    fn lies(self) -> bool {
        matches!(self, Self::Top | Self::Bottom)
    }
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
            over: Vec::new(),
            within: None,
        }
    }
}

/// What is on a colour bar.
pub(super) enum Filling {
    /// All colours, one into the next.
    Smooth,
    /// The colour of each step between two of these edges, and those beyond the first and the last.
    Steps {
        edges: Vec<f64>,
        colors: Vec<Color>,
        beyond: [Option<Color>; 2],
    },
    /// A line for each value.
    Lines(Vec<(f64, Stroke)>),
}

impl ColorBar {
    const WIDTH: f64 = 12.0;
    /// Between the bar and its numbers.
    const GAP: f64 = 6.0;
    const POINT: f64 = 11.0;

    /// Whether it is anywhere but at the right of its own chart.
    pub(crate) fn is_apart(&self) -> bool {
        self.side != Edge::Right || !self.over.is_empty() || self.within.is_some()
    }
}

impl Shades {
    /// Colours for `data`, from its least number to its greatest.
    pub(super) fn new(data: &[f64]) -> Result<Self> {
        let norm = Norm::default();
        let fitted = norm.fit(data.iter().copied())?;
        Ok(Self {
            map: None,
            bar: None,
            norm,
            fitted,
            thin: false,
        })
    }

    /// Takes another norm, and takes what it leaves open from `data`.
    pub(super) fn fit(&mut self, norm: Norm, data: &[f64]) -> Result<()> {
        self.fitted = norm.fit(data.iter().copied())?;
        self.norm = norm;
        Ok(())
    }

    /// The norm as it was asked for.
    pub fn norm(&self) -> &Norm {
        &self.norm
    }

    /// The norm with the limits that it has for this data.
    pub fn fitted(&self) -> &FittedNorm {
        &self.fitted
    }

    /// The limits that come from data, if one does.
    pub(super) fn ends(&self) -> Option<(f64, f64)> {
        let open = self.norm.min.is_none() || self.norm.max.is_none();
        let bands = matches!(self.norm.spread, Spread::Bands(_));
        (open && !bands).then(|| (self.fitted.min(), self.fitted.max()))
    }

    /// Takes what the norm leaves open from these limits.
    pub(super) fn end_at(&mut self, (min, max): (f64, f64)) {
        if let Ok(fitted) = self.norm.fit([min, max]) {
            self.fitted = fitted;
        }
    }

    /// The same for thin marks on the slide: a style's own map keeps away from the colours that can't be seen there.
    pub(super) fn for_marks(data: &[f64]) -> Result<Self> {
        Ok(Self {
            thin: true,
            ..Self::new(data)?
        })
    }

    /// The map in this style. Norms about a middle have one of two hues.
    pub(super) fn map(&self, style: &Style) -> Colormap {
        if let Some(map) = &self.map {
            return map.clone();
        }
        let two_hues = matches!(
            self.norm.spread,
            Spread::TwoSlope { .. } | Spread::Centered { .. }
        );
        let name = if two_hues {
            &style.diverging
        } else {
            &style.colormap
        };
        // A style may name a map that there is not.
        let plain = || Colormap::blended(name, &[style.paper, style.ink]);
        let Ok(mut map) = Colormap::named(name).or_else(|_| plain()) else {
            unreachable!("two colours make a map")
        };
        if self.thin && two_hues {
            map.stops
                .iter_mut()
                .for_each(|c| *c = c.apart_from(style.paper, style.muted));
        } else if self.thin {
            let n = map.stops.len();
            map.stops.drain(..n * 3 / 10);
        }
        map
    }

    /// All colours, in steps if the norm has steps.
    pub(super) fn filling(&self, style: &Style, alpha: f64) -> Filling {
        let Spread::Bands(edges) = self.fitted.spread() else {
            return Filling::Smooth;
        };
        let map = self.map(style);
        let middle = |e: &[f64]| (e[0] + e[1]) / 2.0;
        let color = |e| map.at(self.fitted.apply(middle(e))).fade(alpha);
        Filling::Steps {
            edges: edges.clone(),
            colors: edges.windows(2).map(color).collect(),
            beyond: [None; 2],
        }
    }

    /// How much room the bar needs.
    pub(super) fn side(&self, filling: &Filling, style: &Style) -> f64 {
        let Some(bar) = &self.bar else { return 0.0 };
        let size = style.text_size;
        // In the place of a chart only what is written needs room.
        let wide = match bar.within {
            Some(_) => 0.0,
            None => ColorBar::WIDTH,
        };
        // How many numbers there will be depends on the height, which is not known yet.
        let widest = (2..12)
            .flat_map(|count| self.ticks(bar, filling, count as f64))
            .map(|t| text::line(&t.1, size, Weight::Regular).width)
            .fold(0.0, f64::max);
        let label = if bar.label.is_empty() {
            0.0
        } else {
            (LINE + 0.2) * size
        };
        if bar.side.lies() {
            return wide + ColorBar::GAP + CAP * size + 0.25 * size + label;
        }
        wide + ColorBar::GAP + widest + label
    }

    /// Where a value is along the bar, from 0 to 1. Steps are all as long.
    fn position(&self, v: f64, filling: &Filling) -> f64 {
        let Filling::Steps { edges, .. } = filling else {
            return self.fitted.position(v);
        };
        let Some(last) = edges.len().checked_sub(1).filter(|n| *n > 0) else {
            return 0.5;
        };
        if v < edges[0] || v > edges[last] {
            return f64::NAN;
        }
        let i = edges.partition_point(|e| *e <= v).clamp(1, last) - 1;
        (i as f64 + (v - edges[i]) / (edges[i + 1] - edges[i])) / last as f64
    }

    /// Positions and words of about `count` numbers.
    fn ticks(&self, bar: &ColorBar, filling: &Filling, count: f64) -> Vec<(f64, String)> {
        let (min, max) = (self.fitted.min(), self.fitted.max());
        let thin = |all: &[f64]| {
            let needed = (all.len() as f64 / (1.3 * count + 1.0)).ceil().max(1.0) as usize;
            // Every third of 0, 1.5, 3, ... is 4.5, and every fourth is 6: a little fewer, but round.
            let round = |every: &usize| {
                let v = all.get(*every).map_or(1.0, |v| (v - all[0]).abs());
                let first = v / 10f64.powf((v.log10() + 1e-9).floor());
                let nice = [1.0, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 8.0];
                nice.iter().any(|n| (n - first).abs() < 1e-6)
            };
            let every = (needed..=2 * needed).find(round).unwrap_or(needed);
            // Zero is one of them, if it is there.
            let first = all.iter().position(|v| *v == 0.0).unwrap_or(0) % every;
            all.iter().copied().skip(first).step_by(every).collect()
        };
        let tens = |from: f64, to: f64| -> Vec<f64> {
            let ends = (
                (from.log10() - 1e-9).ceil() as i32,
                (to.log10() + 1e-9).floor() as i32,
            );
            (ends.0..=ends.1).map(|k| 10f64.powi(k)).collect()
        };
        let mut each_alone = false;
        let at: Vec<f64> = match (&bar.ticks, filling, self.fitted.spread()) {
            (Some(at), ..) => at.clone(),
            (None, Filling::Steps { edges, .. }, _) => thin(edges),
            (None, Filling::Lines(lines), _) => {
                thin(&lines.iter().map(|l| l.0).collect::<Vec<_>>())
            }
            (None, _, Spread::Bands(edges)) => thin(edges),
            (None, _, Spread::Log) => {
                each_alone = true;
                let whole = tens(min, max);
                if whole.len() > 2 {
                    thin(&whole)
                } else {
                    // Less than three powers of ten: some numbers between them too.
                    let low = 10f64.powf(min.log10().floor());
                    let steps =
                        (0..4).flat_map(|k| [1.0, 2.0, 5.0].map(|m| m * low * 10f64.powi(k)));
                    steps.filter(|v| (min..=max).contains(v)).collect()
                }
            }
            (None, _, Spread::SymLog { threshold, .. } | Spread::Asinh(threshold)) => {
                each_alone = true;
                let side = |end: f64| {
                    if end > *threshold {
                        thin(&tens(*threshold, end))
                    } else {
                        Vec::new()
                    }
                };
                let mut at: Vec<f64> = side(-min).iter().rev().map(|v| -v).collect();
                at.push(0.0);
                at.extend(side(max));
                at
            }
            (None, _, Spread::TwoSlope { center }) => {
                let half = (count / 2.0).max(1.0);
                let mut at = ticks::round_ticks(min, *center, half, false);
                at.retain(|v| self.fitted.position(*v) < 0.45);
                at.push(*center);
                let above = ticks::round_ticks(*center, max, half, false);
                at.extend(
                    above
                        .into_iter()
                        .filter(|v| self.fitted.position(*v) > 0.55),
                );
                at
            }
            // One number alone says nothing.
            _ => (0..4)
                .map(|more| ticks::round_ticks(min, max, count + f64::from(more), false))
                .find(|at| at.iter().filter(|v| (min..=max).contains(v)).count() > 1)
                .unwrap_or_else(|| ticks::round_ticks(min, max, count, false)),
        };
        let words = match &bar.names {
            Some(names) => names.clone(),
            None if each_alone => at.iter().map(|v| ticks::value(*v, v.abs())).collect(),
            None => ticks::labels(&at),
        };
        at.iter()
            .map(|v| self.position(*v, filling))
            .zip(words)
            .filter(|t| (-1e-9..=1.0 + 1e-9).contains(&t.0))
            .collect()
    }

    /// Draws the bar into the room that [`side`](Self::side) asked for.
    pub(super) fn draw_side(
        &self,
        filling: &Filling,
        alpha: f64,
        chart: &Chart,
        area: Rect,
        out: &mut Vec<Shape>,
    ) {
        let Some(bar) = &self.bar else { return };
        let (style, size) = (chart.style, chart.style.text_size);
        let map = self.map(style);
        let lies = bar.side.lies();
        let (whole, thick) = if lies {
            (area.w, area.h)
        } else {
            (area.h, area.w)
        };
        let long = whole * bar.length.clamp(0.0, 1.0);
        let free = (whole - long) / 2.0;
        let wide = if bar.within.is_some() {
            thick
        } else {
            ColorBar::WIDTH
        };
        let all = match bar.side {
            Edge::Right => Rect::new(area.x, area.y + free, wide, long),
            Edge::Left => Rect::new(area.right() - wide, area.y + free, wide, long),
            Edge::Bottom => Rect::new(area.x + free, area.y, long, wide),
            Edge::Top => Rect::new(area.x + free, area.bottom() - wide, long, wide),
        };
        // A place so far from the low end, at this part of the width.
        let place = |along: f64, across: f64| {
            if lies {
                Point::new(all.x + along, all.y + across * all.h)
            } else {
                Point::new(all.x + across * all.w, all.bottom() - along)
            }
        };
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
        let along = |t: f64| below + t * inner;
        let (a, b) = (place(below, 0.0), place(below + inner, 1.0));
        let body = Rect::new(
            a.x.min(b.x),
            a.y.min(b.y),
            (b.x - a.x).abs(),
            (b.y - a.y).abs(),
        );

        match filling {
            Filling::Smooth => {
                const ROWS: usize = 256;
                let t = |i: usize| (i as f64 + 0.5) / ROWS as f64;
                let colors = (0..ROWS)
                    .map(|i| map.at(t(i)).fade(alpha))
                    .collect::<Vec<_>>();
                out.push(strip(&colors, body, lies));
            }
            Filling::Steps { colors, .. } => out.push(strip(colors, body, lies)),
            Filling::Lines(lines) => {
                for (v, stroke) in lines {
                    let t = self.position(*v, filling);
                    if (0.0..=1.0).contains(&t) {
                        let (a, b) = (place(along(t), 0.0), place(along(t), 1.0));
                        let stroke = Stroke {
                            width: stroke.width.max(2.0),
                            dash: Vec::new(),
                            ..stroke.clone()
                        };
                        out.push(Shape::stroked(Path::segment(a, b), stroke));
                    }
                }
            }
        }
        let ends = [
            (below, below, 0.0, beyond[0], -1.0),
            (above, long - above, long, beyond[1], 2.0),
        ];
        for (high, edge, tip, color, t) in ends {
            if high > 0.0 {
                let points = [place(edge, 0.0), place(edge, 1.0), place(tip, 0.5)];
                let color = color.unwrap_or_else(|| map.at(t).fade(alpha));
                out.push(Shape::filled(Path::polygon(&points), color));
            }
        }

        let usual = if lies { 56.0 } else { 46.0 };
        let count = (inner / usual * 13.0 / size).max(1.0);
        let mut marks = self.ticks(bar, filling, count);
        // Numbers that would touch are left out, unless they were asked for.
        if bar.ticks.is_none() {
            let (mut last, mut before) = (f64::NEG_INFINITY, 0.0);
            marks.retain(|(t, words)| {
                let wide = text::line(words, size, Weight::Regular).width;
                let needed = if lies {
                    (wide + before) / 2.0 + 0.6 * size
                } else {
                    LINE * size
                };
                let free = (t - last) * inner >= needed;
                if free {
                    (last, before) = (*t, wide);
                }
                free
            });
        }
        // How far from the bar what is written ends.
        let mut end = 0.0_f64;
        for (t, words) in marks {
            let middle = CAP * size / 2.0;
            let gap = ColorBar::GAP;
            let (at, align) = match bar.side {
                Edge::Right => (place(along(t), 1.0).moved(gap, middle), 0.0),
                Edge::Left => (place(along(t), 0.0).moved(-gap, middle), 1.0),
                Edge::Bottom => (place(along(t), 1.0).moved(0.0, gap + CAP * size), 0.5),
                Edge::Top => (place(along(t), 0.0).moved(0.0, -gap), 0.5),
            };
            if let Some(label) = chart.label(&words, at, align, false) {
                if let Some(b) = label.path.bounds() {
                    end = end.max(match bar.side {
                        Edge::Right => b.right() - all.right(),
                        Edge::Left => all.x - b.x,
                        _ => gap + CAP * size,
                    });
                }
                out.push(label);
            }
        }
        let origin = Point::new(0.0, 0.0);
        if let Some(label) = chart.label(&bar.label, origin, 0.5, false) {
            let middle = place(long / 2.0, 0.5);
            let (at, degrees) = match bar.side {
                Edge::Right => (
                    Point::new(all.right() + end + (LINE - 0.1) * size, middle.y),
                    90.0,
                ),
                Edge::Left => (Point::new(all.x - end - 0.45 * size, middle.y), 90.0),
                Edge::Bottom => (Point::new(middle.x, all.bottom() + end + LINE * size), 0.0),
                Edge::Top => (Point::new(middle.x, all.y - end - 0.5 * size), 0.0),
            };
            out.push(turned(label, at, degrees));
        }
    }
}

/// A scale of colours that nothing in the chart has: what its bar says is about something else, such as the colours that were
/// given to lines one by one.
#[derive(Clone, Debug, PartialEq)]
pub struct ColorScale {
    shades: Shades,
    common: Common,
}

impl ColorScale {
    /// With the first colour at `min`, and the last at `max`.
    pub fn new(min: f64, max: f64) -> Result<Self> {
        Ok(Self {
            shades: Shades::new(&[min, max])?,
            common: Common::plain(0.0),
        })
    }
}

impl Shaded for ColorScale {
    fn shades(&self) -> &Shades {
        &self.shades
    }

    fn shades_mut(&mut self) -> &mut Shades {
        &mut self.shades
    }

    fn set_norm(&mut self, norm: Norm) -> Result<()> {
        let ends = [self.shades.fitted.min(), self.shades.fitted.max()];
        self.shades.fit(norm, &ends)
    }
}

impl Artist for ColorScale {
    fn common(&self) -> &Common {
        &self.common
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.common
    }

    fn extent(&self, _axis: usize, _scope: Scope, _extent: &mut Extent) {}

    fn draw(&self, _chart: &Chart, _marks: &mut Marks) {}

    fn sample(&self, _chart: &Chart, _area: Rect, _out: &mut Vec<Shape>) {}

    fn is_note(&self) -> bool {
        true
    }

    fn has_own_color(&self) -> bool {
        true
    }

    fn bar(&self) -> Option<&ColorBar> {
        self.shades.bar.as_ref()
    }

    fn side(&self, style: &Style) -> f64 {
        self.shades.side(&self.shades.filling(style, 1.0), style)
    }

    fn draw_side(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let (alpha, style) = (self.common.alpha, chart.style);
        let filling = self.shades.filling(style, alpha);
        self.shades.draw_side(&filling, alpha, chart, area, out);
    }
}

/// Colours beside each other, from the left, or on top of each other, from the bottom. As one picture they have no gaps
/// between them.
fn strip(colors: &[Color], area: Rect, lies: bool) -> Shape {
    let n = colors.len() as u32;
    let bytes = |c: &Color| [c.r, c.g, c.b, c.a];
    let image = Arc::new(Image {
        width: if lies { n } else { 1 },
        height: if lies { 1 } else { n },
        pixels: if lies {
            colors.iter().flat_map(bytes).collect()
        } else {
            colors.iter().rev().flat_map(bytes).collect()
        },
    });
    Shape::from(Picture {
        image,
        area,
        smooth: false,
    })
}

/// Words that were written about the origin, turned against the clock and put at `at`.
pub(super) fn turned(words: Shape, at: Point, degrees: f64) -> Shape {
    words.moved(1.0, degrees, at)
}
