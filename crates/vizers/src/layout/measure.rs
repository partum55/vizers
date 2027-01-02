//! How much room words need, and where that leaves the charts.

use std::f64::consts::TAU;

use rayon::prelude::*;

use super::divided::{Solver, anchored, make_room, members};
use super::legend::{self, Block};
use super::numbers::Ruler;
pub use super::numbers::{Tick, written};
use super::{around, globe, limits::Limits, polar};
use crate::artists::{Across, Artist, BarPlace, Bars, Edge, Ground, Line, Spot, Text, Up};
use crate::axes::{Align, Axes, Cell, EdgeAt, Site, Title};
use crate::axis::{AxisSide, TickWay};
use crate::color::Color;
use crate::figure::Figure;
use crate::font::Font;
use crate::geom::{Point, Rect};
use crate::legend::Legend;
use crate::scale::Scale;
use crate::space::View;
use crate::style::Style;
use crate::text::{self, CAP, LINE, Weight};
use crate::ticks;
use crate::ticks::find::Ticks;
use crate::ticks::write::Writing;

/// Around the figure, in points.
pub const PAD: f64 = 8.0;
/// Between two charts.
const GAP: f64 = 20.0;
/// Between the chart and the words at its ticks.
pub const TICK_GAP: f64 = 7.0;

/// How small names along an axis may get before they are turned, of the size that they have.
const SMALLEST: f64 = 0.78;

/// Between the chart and what is beside it.
pub const SIDE_GAP: f64 = 12.0;
/// Between what is written beside a chart and a colour bar.
const NEAR: f64 = 8.0;

/// Which values are written on the chart itself.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Direct {
    #[default]
    No,
    /// At both ends of every line.
    Lines,
    /// Over every bar.
    Bars,
}

/// Everything about a chart that depends on its size.
#[derive(Default)]
pub struct Measure {
    pub ticks: [Vec<Tick>; 3],
    /// Small marks.
    pub minor: [Vec<Tick>; 3],
    /// Degrees that the words along `x` are turned by.
    pub rotation: f64,
    /// How much smaller they would have to be to stand side by side, from 0 to 1.
    pub scale: f64,
    pub direct: Direct,
    /// Those that stand above everything, each with the room that it takes.
    pub titles: Vec<(Title, Vec<text::Line>, f64)>,
    /// Those that have a place on the chart.
    pub placed: Vec<Title>,
    /// The room of the highest of the titles.
    pub title_high: f64,
    pub label: [Option<text::Line>; 3],
    /// The legend above the chart.
    pub legend: Option<Block>,
    /// How far the numbers of an axis go out from each side of the chart, with its name: left, right, below and above.
    pub axes: [f64; 4],
    /// From each side of the chart to the far side of the name of its axis.
    pub names: [f64; 4],
    /// How far out the axis at each side is, since another is between it and the chart.
    pub out: [f64; 4],
    /// Room between the chart and the words at the ticks of `x`.
    pub drop: f64,
    /// The colour bars beside the chart: the number of the artist, the side, and the room.
    pub bars: Vec<(usize, Edge, f64)>,
    /// The room around the chart that the first bar of each side leaves free.
    pub within: [f64; 4],
    /// Whether the numbers of an axis have the colour of the one thing that they are for.
    pub tinted: bool,
    /// Whether the numbers stand straight under and beside the chart, and not around a box or a circle.
    flat: bool,
    /// Where the title begins on the page: at one height for all charts of a row, whatever else stands above them.
    pub title_top: f64,
    /// Room that is needed left, above, right and below.
    pub margin: [f64; 4],
    /// The same without what stands beyond the axes: the title, the legend and colour bars.
    inner: [f64; 4],
    /// What of the room below is for artists, such as a table, under all words of the chart.
    pub below: f64,
    /// What of the room on the right is there already, since the chart does not fill its place.
    free: f64,
    /// Room that is needed at each side for charts that stand there and belong to this one.
    pub beside: [f64; 4],
}

/// A chart, and where its axes end.
#[derive(Clone, Copy)]
pub struct Plot<'a> {
    pub ax: &'a Axes,
    pub limits: &'a Limits,
    pub style: &'a Style,
}

impl Plot<'_> {
    pub fn ruler(&self, axis: usize, length: f64, across: bool) -> Ruler<'_> {
        Ruler {
            ax: self.ax,
            limits: self.limits,
            axis,
            length,
            across,
            style: self.style,
        }
    }

    /// The size of the numbers of an axis.
    pub fn text_size(&self, axis: usize) -> f64 {
        let font = self
            .ax
            .axis(axis)
            .tick_font
            .over(&self.style.fonts.ticks[axis.min(1)]);
        font.points(self.style.text_size, self.style)
    }

    /// How far outside of its side of the chart a line around it is, in points: left, right, below and above.
    pub fn edge_at(&self, edge: usize, (w, h): (f64, f64), out: f64) -> f64 {
        let length = if edge < 2 { w } else { h };
        let far = edge % 2 == 1;
        // From the left or from below, as a part of the chart.
        let inside = |part: f64| if far { part - 1.0 } else { -part } * length;
        out + match self.ax.frame[edge].at {
            EdgeAt::Side => 0.0,
            EdgeAt::Out(by) => by,
            EdgeAt::Part(part) => inside(part),
            EdgeAt::Value(v) => {
                let part = self.limits.unit(usize::from(edge >= 2), v);
                inside(if part.is_finite() {
                    part.clamp(0.0, 1.0)
                } else {
                    0.0
                })
            }
        }
    }

    /// How long the marks of an axis are, large and small ones.
    pub fn mark_lengths(&self, axis: usize, small: bool) -> [f64; 2] {
        let axis = self.ax.axis(axis);
        let second = self.ax.over.is_some() && axis.side != AxisSide::None;
        let asked = axis.marks.side.is_some_and(|s| s != AxisSide::None);
        let large = match (small || asked, second) {
            (true, _) => 5.0,
            (_, true) => 4.0,
            _ => 0.0,
        };
        [
            axis.marks.length.unwrap_or(large),
            axis.minor_marks.length.unwrap_or(3.0),
        ]
    }

    /// From the line at the edge to the numbers.
    pub fn gap(&self, axis: usize, small: bool) -> f64 {
        let lengths = self.mark_lengths(axis, small);
        let own = self.ax.axis(axis);
        let out = |way: TickWay, length: f64| match way {
            TickWay::Out | TickWay::Both => length,
            TickWay::In => 0.0,
        };
        let out = out(own.marks.way, lengths[0]);
        own.gap.map_or(TICK_GAP.max(out + 3.5), |gap| out + gap)
    }
}

/// The edge of a chart that the numbers of an axis are at, on its near side (0) or the far one (1).
pub fn edge_of(axis: usize, side: usize) -> usize {
    2 * (1 - axis) + side
}

/// Breaks text into lines no wider than `width`, at spaces and where it says so, but not inside a formula.
pub fn wrap(words: &str, size: f64, cut: impl Into<text::Cut>, width: f64) -> Vec<text::Line> {
    let cut = cut.into();
    let mut lines = Vec::new();
    for part in words.lines() {
        let mut row = text::line("", size, cut);
        for word in text::parts(part) {
            let longer = if row.text.is_empty() {
                word.clone()
            } else {
                format!("{} {word}", row.text)
            };
            let next = text::line(&longer, size, cut);
            if next.width > width && !row.text.is_empty() {
                lines.push(std::mem::replace(&mut row, text::line(&word, size, cut)));
            } else {
                row = next;
            }
        }
        lines.push(row);
    }
    lines
}

/// How high lines are over each other, each with the room that words take.
pub fn stacked(lines: &[text::Line]) -> f64 {
    let high = lines.iter().map(|l| l.over() + LINE * l.size() + l.fall);
    high.sum()
}

/// The first and the last point of a line that can be seen, with what is written there.
pub fn line_ends(line: &Line, limits: &Limits) -> Option<[(f64, f64); 2]> {
    let seen =
        |(&x, &y): (&f64, &f64)| (limits.holds(0, x) && limits.holds(1, y)).then_some((x, y));
    let mut points = line.x.iter().zip(&line.y).filter_map(seen);
    let first = points.next()?;
    Some([first, points.next_back().unwrap_or(first)])
}

pub fn end_label(
    line: &Line,
    y: f64,
    ax: &Axes,
    limits: &Limits,
    style: &Style,
    size: f64,
) -> text::Line {
    let value = written(y, ax, limits, 1);
    let named =
        ax.legend.is_some() && !line.common.label.is_empty() && !line.common.label.starts_with('_');
    let words = if named {
        format!("{} {value}", line.common.label)
    } else {
        value
    };
    text::line(&words, size, style.cut(Weight::SemiBold))
}

pub fn bar_label(
    bars: &Bars,
    i: usize,
    ax: &Axes,
    limits: &Limits,
    style: &Style,
    size: f64,
) -> text::Line {
    let value_axis = usize::from(!bars.sideways);
    text::line(
        &written(bars.height[i], ax, limits, value_axis),
        size,
        style.cut(Weight::SemiBold),
    )
}

/// Whether a line goes only to the right, or only to the left: a net or a spiral has no end that says what it came to.
fn goes_one_way(line: &Line) -> bool {
    let x = || line.x.iter().filter(|v| v.is_finite());
    let all = |f: fn(f64, f64) -> bool| x().zip(x().skip(1)).all(|(a, b)| f(*a, *b));
    all(|a, b| a <= b) || all(|a, b| a >= b)
}

/// Whether the values can stand on the chart in place of an axis.
fn direct(ax: &Axes, limits: &Limits, (w, h): (f64, f64), style: &Style) -> Direct {
    let sideways = ax.is_sideways();
    let values = if sideways { &ax.x } else { &ax.y };
    if !style.values
        || !ax.is_plain()
        || ax.over.is_some()
        || values.ticks != Ticks::Auto
        || !values.names.is_empty()
        || ax.hide_axes
    {
        return Direct::No;
    }
    let shown: Vec<&dyn Artist> = ax
        .artists
        .iter()
        .filter(|a| a.common().is_seen() && !a.is_note())
        .map(|a| &**a)
        .collect();
    if shown.is_empty() {
        return Direct::No;
    }
    let ends = shown.iter().map(|a| {
        a.get()
            .filter(|l| goes_one_way(l))
            .and_then(|l| line_ends(l, limits))
    });
    if let Some(ends) = ends.collect::<Option<Vec<_>>>() {
        // Where all end at one value, as shares do, that value at each of them says nothing.
        let alike = ends.len() > 1 && ends.iter().all(|e| e[1].1 == ends[0][1].1);
        return if shown.len() <= 6 && !alike {
            Direct::Lines
        } else {
            Direct::No
        };
    }
    // Every number needs its own room beside those of the other bars.
    let mut labels = Vec::new();
    for artist in shown {
        let Some(bars) = artist.get::<Bars>() else {
            return Direct::No;
        };
        if !bars.bottom.is_empty() || bars.sideways != sideways || labels.len() + bars.x.len() > 60
        {
            return Direct::No;
        }
        let rects = bars.rects(style, limits.scale(usize::from(sideways)));
        for i in (0..bars.x.len()).filter(|&i| bars.height[i].is_finite()) {
            let [left, right, bottom, top] = rects[i];
            let middle = |axis, a, b| (limits.unit(axis, a) + limits.unit(axis, b)) / 2.0;
            labels.push(if !sideways {
                let label = bar_label(bars, i, ax, limits, style, style.text_size);
                (middle(0, left, right) * w, label.width)
            } else if bars.height[i] < 0.0 {
                // The names stand where its value would.
                return Direct::No;
            } else {
                (middle(1, bottom, top) * h, CAP * style.text_size)
            });
        }
    }
    labels.sort_by(|a, b| a.0.total_cmp(&b.0));
    let apart = labels
        .windows(2)
        .all(|l| l[1].0 - l[0].0 >= (l[0].1 + l[1].1) / 2.0 + 3.0);
    if apart { Direct::Bars } else { Direct::No }
}

/// How high a tick label is when turned, and how far it goes to the left of its tick.
fn turned(line: &text::Line, width: f64, degrees: f64) -> (f64, f64) {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let height = line.width * sin.abs() + line.high() * cos.abs();
    (
        height,
        if degrees == 0.0 || degrees.abs() > 80.0 {
            width * cos.abs() / 2.0
        } else if sin > 0.0 {
            line.width * cos
        } else {
            0.0
        },
    )
}

/// What charts that follow each other have to agree on, where they do not by themselves.
#[derive(Clone, Copy)]
struct Agreed {
    direct: Option<Direct>,
    rotation: Option<f64>,
    scale: f64,
}

/// Between a title, whose size is known, and what is under it.
fn title_gap(title: &Title, style: &Style) -> f64 {
    (title.gap).unwrap_or(0.35 * title.font.points(style.title_size, style))
}

/// A title as words at a place of a chart of this size, no wider than it, and the points that it stands over its place.
pub fn title_words(title: &Title, width: f64, style: &Style) -> (Text, f64) {
    let (size, cut) = (
        title.font.points(style.title_size, style),
        title.font.cut(Weight::SemiBold, style),
    );
    let lines = wrap(&title.words, size, cut, width);
    let lines: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
    let (x, across) = match title.align {
        Align::Left => (0.0, Across::Left),
        Align::Center => (0.5, Across::Center),
        Align::Right => (1.0, Across::Right),
    };
    let at = [title.look.x.unwrap_or(x), title.look.y.unwrap_or(1.0)];
    let mut text = Text::new(lines.join("\n"), Spot::of(at, Ground::Axes));
    text.align(across, title.look.up.unwrap_or(Up::Baseline));
    text.font = title.font.clone();
    text.panel = title.look.panel.clone();
    text.lines = title.look.lines;
    (text, title_gap(title, style))
}

/// How much room a name beside the chart takes across. It is turned to go up unless told otherwise.
fn across(line: &text::Line, turn: Option<f64>) -> f64 {
    let (sin, cos) = turn.unwrap_or(90.0).to_radians().sin_cos();
    line.width * cos.abs() + line.high() * sin.abs()
}

fn measure(
    (figure, number): (&Figure, usize),
    limits: &Limits,
    style: &Style,
    (w, h): (f64, f64),
    free: f64,
    agreed: Agreed,
) -> Measure {
    let ax = &figure.axes[number];
    let base = figure.base(number);
    let others = if base == number {
        figure.over(number)
    } else {
        Vec::new()
    };
    let plot = Plot { ax, limits, style };
    let size = style.text_size;
    let flat = ax.is_plain();
    // Whether its data is where its numbers say it is.
    let straight = ax.projection.is_none() && ax.through.is_none();
    let direct = agreed.direct.unwrap_or_else(|| {
        if !others.is_empty() || base != number {
            Direct::No
        } else {
            direct(ax, limits, (w, h), style)
        }
    });
    let sideways = ax.is_sideways();
    let mut ticks: [Vec<Tick>; 3] = Default::default();
    let mut minor: [Vec<Tick>; 3] = Default::default();
    if !ax.hide_axes {
        // In space, about how long the edges of the box are. Those of the floor go across or down, as the camera turns.
        let lengths = match ax.view {
            View::Flat => [w, h, 0.0],
            View::Orbit(_) => [0.85, 0.85, 0.6].map(|part| w.min(h) * part),
            View::Polar(polar) => polar::lengths(polar, limits, (w, h)),
        };
        let across = match ax.view {
            View::Flat => [true, false, false],
            View::Orbit(_) => [true, true, false],
            View::Polar(_) => [true, false, false],
        };
        let reached = ax.projection.as_ref().map(|p| globe::reach(p, limits));
        let plot = Plot {
            limits: reached.as_ref().unwrap_or(limits),
            ..plot
        };
        for i in 0..3 {
            if lengths[i] > 0.0 && ax.axis(i).side != AxisSide::None && ax.curves.is_none() {
                (ticks[i], minor[i]) = plot.ruler(i, lengths[i], across[i]).marks();
            }
        }
    }
    if ax.projection.as_ref().is_some_and(|p| p.outline.is_some()) {
        // The ends are the line around it.
        let inside = |t: &Tick| t.unit > 1e-9 && t.unit < 1.0 - 1e-9;
        ticks.iter_mut().for_each(|t| t.retain(inside));
    }
    if matches!(ax.view, View::Polar(_)) && limits.ends[0].1 - limits.ends[0].0 > TAU - 1e-9 {
        // The end is where the start is.
        ticks[0].retain(|t| t.unit < 1.0 - 1e-9);
    }
    if direct != Direct::No {
        ticks[usize::from(!sideways)].clear();
        minor[usize::from(!sideways)].clear();
    }
    if direct == Direct::Lines && ax.x.ticks == Ticks::Auto && ax.x.names.is_empty() {
        // Only where the lines begin and end.
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for artist in &ax.artists {
            if let Some(line) = artist.get() {
                line_ends(line, limits)
                    .iter()
                    .flatten()
                    .for_each(|p| (lo, hi) = (lo.min(p.0), hi.max(p.0)));
            }
        }
        let at = match lo < hi {
            true => vec![lo, hi],
            false => lo.is_finite().then_some(lo).into_iter().collect(),
        };
        let word = |v: f64| match (&ax.x.writing, limits.dates(0), limits.scale(0)) {
            (Writing::Auto, None, Scale::Linear) => ticks::value(v, hi - lo),
            _ => written(v, ax, limits, 0),
        };
        minor[0].clear();
        ticks[0] = at
            .iter()
            .map(|&v| Tick {
                value: v,
                unit: limits.unit(0, v),
                line: text::line(&word(v), size, style.cut(Weight::Regular)),
                under: Vec::new(),
            })
            .collect();
    }

    // Names that would touch are written a little smaller, and turned if that is not enough.
    let scale = if flat || matches!(ax.view, View::Orbit(_)) {
        ticks[0].windows(2).fold(agreed.scale, |scale: f64, t| {
            let step = (t[1].unit - t[0].unit).abs() * w;
            scale.min(step / ((t[0].line.width + t[1].line.width) / 2.0 + 0.4 * size))
        })
    } else {
        1.0
    };
    let crowded = scale < SMALLEST;
    if flat && !crowded && scale < 1.0 && ax.x.rotation.is_none() {
        ticks[0].iter_mut().for_each(|t| t.line.shrink(scale));
        ticks[1].iter_mut().for_each(|t| t.line.shrink(scale));
    }
    let rotation =
        ax.x.rotation
            .or(agreed.rotation)
            .unwrap_or(if crowded && flat { 35.0 } else { 0.0 });

    let label = [0, 1, 2].map(|i| {
        let axis = ax.axis(i);
        let shown = axis.label_side != Some(AxisSide::None) && !ax.hide_axes;
        (!axis.label.is_empty() && shown).then(|| {
            let font = axis.label_font.over(&style.fonts.label);
            let (size, cut) = (font.points(size, style), font.cut(Weight::Regular, style));
            text::block(&axis.label, size, cut, axis.label_lines)
        })
    });
    let (placed, above): (Vec<Title>, Vec<Title>) =
        (ax.titles(style).into_iter()).partition(|t| t.look.y.is_some());
    let mut free = free;
    let alone = above.len() == 1;
    let titles: Vec<(Title, Vec<text::Line>, f64)> = above
        .into_iter()
        .map(|t| {
            let size = t.font.points(style.title_size, style);
            let cut = t.font.cut(Weight::SemiBold, style);
            // A title that begins where the chart does may go on over the room that the chart leaves.
            let plain = t.look.panel.is_none() && t.look.x.is_none();
            let goes_on = alone && plain && t.align == Align::Left;
            let whole = wrap(&t.words, size, cut, f64::INFINITY);
            let long = whole.iter().map(|l| l.width).fold(0.0, f64::max);
            let lines = wrap(&t.words, size, cut, if goes_on { w + free } else { w });
            if goes_on && long > w {
                free = (free - (long - w)).max(0.0);
            }
            let high = match &t.look.panel {
                Some(_) => title_words(&t, w, style).0.size(style).1,
                None => stacked(&lines),
            };
            let room = high + title_gap(&t, style);
            (t, lines, room)
        })
        .collect();

    // At the ends of lines stand their names, so that a legend would say them twice.
    let named = direct == Direct::Lines && ax.legend.as_ref().is_some_and(|l| l.handles.is_none());
    let legend = legend::above(figure, number, style, w).filter(|_| !named);

    for (i, marks) in ticks.iter_mut().enumerate() {
        if ax.axis(i).hide_labels {
            marks.iter_mut().for_each(|t| {
                t.line = text::line("", size, style.cut(Weight::Regular));
                t.under.clear();
            });
        }
    }
    // Room that is needed left, above, right and below.
    let mut margin = [0.0_f64; 4];
    let (mut axes, mut names) = ([0.0_f64; 4], [0.0_f64; 4]);
    // How far the numbers go where their line is inside of the chart, which is less than nothing if they are too.
    let mut reach = [None; 4];
    let mut drop = 0.0;
    if flat {
        drop = plot.gap(0, !minor[0].is_empty());
        let down = |b: &Bars| b.height.iter().any(|h| *h < 0.0);
        if direct == Direct::Bars && ax.artists.iter().any(|a| a.get().is_some_and(down)) {
            drop += size;
        }
        for side in 0..2 {
            // The numbers of y.
            let edge = edge_of(1, side);
            let at = plot.edge_at(edge, (w, h), 0.0);
            if ax.y.side.has(side) {
                let small = !minor[1].is_empty();
                let bare = ticks[1].iter().chain(&minor[1]).all(Tick::is_bare);
                let widest = ticks[1].iter().chain(&minor[1]).map(Tick::width);
                let widest = widest.fold(0.0, f64::max);
                let marks = if ticks[1].is_empty() {
                    0.0
                } else {
                    plot.mark_lengths(1, small)[0]
                };
                let numbers = if bare {
                    marks
                } else {
                    widest + plot.gap(1, small)
                };
                axes[edge] = (at + numbers).max(0.0);
                reach[edge] = (at < 0.0).then_some(at + numbers);
            }
            // And of x, with how far they go beside the chart.
            let edge = edge_of(0, side);
            let at = plot.edge_at(edge, (w, h), 0.0);
            if ax.x.side.has(side) {
                let size = plot.text_size(0);
                let mut below: f64 = 0.0;
                let mut deepest = at;
                for t in ticks[0].iter().chain(&minor[0]).filter(|t| !t.is_bare()) {
                    let (high, left) = turned(&t.line, t.width(), rotation);
                    deepest = deepest.max(at + high + t.depth(size) + drop + 0.2 * size);
                    below = below.max(at + high + t.depth(size) + drop);
                    let right = if rotation == 0.0 {
                        t.width() / 2.0
                    } else if (rotation < 0.0) == (side == 0) {
                        t.line.width * rotation.to_radians().cos()
                    } else {
                        0.0
                    };
                    let left = if side == 0 || rotation == 0.0 {
                        left
                    } else {
                        0.0
                    };
                    margin[0] = margin[0].max(left - t.unit * w);
                    margin[2] = margin[2].max(right - (1.0 - t.unit) * w);
                }
                if below <= 0.0 && !ticks[0].is_empty() {
                    below = at + plot.mark_lengths(0, !minor[0].is_empty())[0];
                } else if below > 0.0 {
                    below += 0.2 * size;
                }
                axes[edge] = below.max(0.0);
                reach[edge] = (at < 0.0).then_some(deepest);
            }
        }
        match direct {
            Direct::Lines => {
                margin[1] = CAP * size / 2.0;
                for artist in &ax.artists {
                    let Some(line) = artist.get() else { continue };
                    let Some([first, last]) = line_ends(line, limits) else {
                        continue;
                    };
                    let label = end_label(line, last.1, ax, limits, style, size);
                    margin[2] =
                        margin[2].max(label.width + size - (1.0 - limits.unit(0, last.0)) * w);
                    let start = text::line(
                        &written(first.1, ax, limits, 1),
                        size,
                        style.cut(Weight::Regular),
                    );
                    axes[0] = axes[0].max(start.width + TICK_GAP - limits.unit(0, first.0) * w);
                }
            }
            Direct::Bars if sideways => {
                let bars = ax.artists.iter().filter_map(|a| a.get::<Bars>());
                for bars in bars.filter(|b| b.labels.is_empty()) {
                    for i in (0..bars.x.len()).filter(|&i| bars.height[i].is_finite()) {
                        let beyond = (limits.unit(0, bars.height[i]) - 1.0) * w;
                        let label = bar_label(bars, i, ax, limits, style, size).width + 0.45 * size;
                        margin[2] = margin[2].max(beyond + label);
                    }
                }
            }
            Direct::Bars => margin[1] = size,
            Direct::No => {}
        }
        // Half of the highest number, and of the lowest.
        if ax.y.side != AxisSide::None {
            for t in ticks[1].iter().filter(|t| !t.is_bare()) {
                let half = (t.line.high() + t.depth(plot.text_size(1))) / 2.0;
                margin[1] = margin[1].max(half - (1.0 - t.unit) * h);
                margin[3] = margin[3].max(half - t.unit * h);
            }
        }
        // Marks may stand where no numbers do.
        for i in 0..2 {
            let marks = ax.axis(i).marks.side.unwrap_or(AxisSide::None);
            let out = ax.axis(i).marks.way != TickWay::In && !ticks[i].is_empty();
            for side in (0..2).filter(|s| out && marks.has(*s)) {
                let edge = edge_of(i, side);
                let length = plot.mark_lengths(i, !minor[i].is_empty())[0];
                axes[edge] = axes[edge].max(plot.edge_at(edge, (w, h), 0.0) + length);
            }
        }
        // The names of the axes, beyond their numbers.
        for (i, label) in label.iter().take(2).enumerate() {
            let own = ax.axis(i);
            let side = own.label_side.unwrap_or(own.side);
            let side = usize::from(side.has(1) && !side.has(0));
            let edge = edge_of(i, side);
            if let (Some(line), Some(at)) = (label, own.label_at) {
                let pad = own.label_pad(style);
                let (wide, high) = match i {
                    0 => (line.width, line.high()),
                    _ => (across(line, own.label_turn), line.width),
                };
                // Its near side is there, and its middle along the axis.
                let room = match (i, edge % 2) {
                    (0, 0) => high - at[1] * h,
                    (0, _) => high + (at[1] - 1.0) * h,
                    (_, 0) => wide - at[0] * w,
                    _ => wide + (at[0] - 1.0) * w,
                };
                let side = [0, 2, 3, 1][edge];
                margin[side] = margin[side].max(room + 2.0 * pad + 0.2 * size);
            } else if let Some(line) = label {
                let pad = 2.0 * own.label_pad(style);
                let gap = if axes[edge] == 0.0 && i == 1 {
                    TICK_GAP
                } else {
                    0.0
                };
                let high = if i == 1 {
                    across(line, own.label_turn)
                } else {
                    line.high()
                };
                let more = gap + high + (LINE + 0.2 - CAP) * size + own.label_gap + pad;
                if let Some(reach) = reach[edge] {
                    // The line is inside of the chart, and its name stays with it.
                    names[edge] = reach + more;
                    axes[edge] = axes[edge].max(names[edge]);
                } else {
                    axes[edge] += more;
                    names[edge] = axes[edge];
                }
            }
        }
    } else if ax.view == View::Flat {
        if let Some(projection) = &ax.projection {
            margin = globe::margin(&plot, projection, (w, h), &ticks, &label);
        }
        let all = Rect::new(0.0, 0.0, w, h);
        for track in plot.rails(all) {
            let beyond = track.beyond(all);
            axes.iter_mut().zip(beyond).for_each(|(a, b)| *a = a.max(b));
        }
    } else if let View::Orbit(camera) = ax.view {
        margin = around::margin(camera, (w, h), &ticks, &label, size);
    } else {
        margin = polar::margin(&plot, (w, h), &ticks, &label);
    }
    let shown = ax
        .artists
        .iter()
        .enumerate()
        .filter(|(_, a)| a.common().is_seen());
    for (_, artist) in shown.clone().filter(|_| straight) {
        let room = artist.room(limits, style, (w, h));
        for (margin, room) in margin.iter_mut().zip(room) {
            *margin = margin.max(room);
        }
    }
    let below = shown.clone().map(|(_, a)| a.below(style, w));
    let below = below.fold(0.0, f64::max);
    let mut bars = Vec::new();
    for (i, _) in shown {
        let Some(colors) = ax.colors_of(i, style) else {
            continue;
        };
        let Some(bar) = colors.own() else { continue };
        let around = colors.around(bar, style);
        (0..4)
            .filter(|i| *i != bar.side.index())
            .for_each(|i| margin[i] = margin[i].max(around[i]));
        bars.push((i, bar.side, colors.room(bar, style)));
    }
    // A bar that fills this chart needs room for its words alone.
    for bar in figure.bars.iter().filter(|b| b.place.is_inside(number)) {
        let colors = bar.colors(figure, style);
        let around = colors.map_or([0.0; 4], |c| c.around(&bar.dressed(figure), style));
        (0..4).for_each(|k| margin[k] = margin[k].max(around[k]));
    }
    if let Some((_, block, at)) = legend::inside(figure, number, style, (w, h)) {
        let beyond = [-at.x, -at.y, at.x + block.w - w, at.y + block.h - h];
        (0..4).for_each(|i| margin[i] = margin[i].max(beyond[i]));
    }
    for title in &placed {
        let (text, gap) = title_words(title, w, style);
        let room = text.room(limits, style, (w, h));
        margin[1] = margin[1].max(room[1] + if room[1] > 0.0 { gap } else { 0.0 });
    }
    let title_high = titles.iter().map(|t| t.2).fold(0.0, f64::max);
    let mut measure = Measure {
        title_high,
        ticks,
        minor,
        rotation,
        scale,
        direct,
        titles,
        placed,
        label,
        legend,
        axes,
        names,
        out: [0.0; 4],
        drop,
        bars,
        within: [0.0; 4],
        // A scale of its own, and not the same values in other units.
        tinted: others
            .into_iter()
            .chain([ax])
            .any(|ax| (ax.over.as_ref()).is_some_and(|o| o.warp.is_none() && o.axis < 2)),
        flat,
        title_top: 0.0,
        margin: [0.0; 4],
        inner: margin,
        below,
        free,
        beside: [0.0; 4],
    };
    measure.add_up(style);
    measure
}

impl Measure {
    /// The room that is needed around the place of the chart, some of which may be there already.
    pub fn around(&self) -> [f64; 4] {
        let [left, above, right, below] = self.margin;
        [left, above, right - self.free, below]
    }

    /// The margins, from the room that each thing needs.
    fn add_up(&mut self, style: &Style) {
        let [left, right, below, above] = self.axes;
        let [l, a, r, b] = self.inner;
        self.margin = [l.max(left), a.max(above), r.max(right), b.max(below)];
        for (margin, beside) in self.margin.iter_mut().zip(self.beside) {
            *margin = margin.max(beside);
        }
        let mut begun = [false; 4];
        for &(_, edge, room) in &self.bars {
            let side = edge.index();
            let margin = &mut self.margin[side];
            if begun[side] {
                *margin += SIDE_GAP;
            } else {
                // Half a number that goes beyond the corner is not in the way of a bar at the right.
                let free = *margin == 0.0 || self.flat && edge == Edge::Right && right == 0.0;
                *margin = if free {
                    margin.max(SIDE_GAP)
                } else {
                    *margin + NEAR
                };
                self.within[side] = *margin;
            }
            *margin += room;
            begun[side] = true;
        }
        let size = style.text_size;
        if let Some(block) = &self.legend {
            self.margin[1] += block.h + legend::UNDER * size;
        }
        if above > 0.0 && !(self.legend.is_none() && self.titles.is_empty()) {
            self.margin[1] += 0.3 * size;
        }
        self.margin[1] += self.title_high;
        self.margin[3] += self.below;
    }
}

/// Between two axes at the same side of a chart.
const AXES_APART: f64 = 12.0;

/// Puts the axes of charts that lie over each other beside each other, and what stands beyond them beyond all.
fn stack(figure: &Figure, measures: &mut [Measure], style: &Style) {
    for base in 0..measures.len() {
        let over = |i: &usize| *i != base && figure.base(*i) == base;
        let others: Vec<usize> = (0..measures.len()).filter(over).collect();
        if others.is_empty() {
            continue;
        }
        for edge in 0..4 {
            let mut used = measures[base].axes[edge];
            for &i in &others {
                let own = measures[i].axes[edge];
                let placed = figure.axes[i].frame[edge].at != EdgeAt::Side;
                if own == 0.0 || placed || figure.axes[i].rails.is_some() {
                    used = used.max(own);
                    continue;
                }
                let out = if used > 0.0 { used + AXES_APART } else { 0.0 };
                let m = &mut measures[i];
                m.out[edge] = out;
                m.axes[edge] += out;
                if m.names[edge] > 0.0 {
                    m.names[edge] += out;
                }
                used = m.axes[edge];
            }
            measures[base].axes[edge] = used;
        }
        for &i in &others {
            measures[i].add_up(style);
        }
        measures[base].add_up(style);
    }
}

/// Puts the names of axes as far from their charts as the furthest of those that they were asked to be in line with.
fn align_names(figure: &Figure, measures: &mut [Measure], style: &Style) {
    for (axis, charts) in &figure.aligned {
        for side in 0..2 {
            let edge = edge_of(*axis, side);
            let line = |i: usize| {
                let ax = &figure.axes[i];
                let cell = ax.cell()?;
                let (from, to) = (cell.at[*axis], cell.at[*axis] + cell.span[*axis]);
                // Of x the lower side is at the end of a row, and of y the left one at the begin of a column.
                let place = if axis == &side { to } else { from };
                Some((ax.panel, cell.grid, place))
            };
            let far = |measures: &[Measure], i: usize| {
                let alike = charts.iter().filter(|&&k| k < measures.len());
                let alike = alike.filter(|&&k| line(k) == line(i));
                alike.map(|&k| measures[k].names[edge]).fold(0.0, f64::max)
            };
            let named = charts.iter().filter(|&&i| i < measures.len());
            let named: Vec<(usize, f64)> = named
                .filter(|&&i| measures[i].names[edge] > 0.0 && line(i).is_some())
                .map(|&i| (i, far(measures, i)))
                .collect();
            for (i, far) in named {
                let m = &mut measures[i];
                m.axes[edge] += far - m.names[edge];
                m.names[edge] = far;
                m.add_up(style);
            }
        }
    }
}

/// Something that has a cell: a chart, or a panel.
struct Item {
    cell: Cell,
    /// Room that is needed left, above, right and below.
    margin: [f64; 4],
}

impl Item {
    fn ends(&self, direction: usize) -> [f64; 2] {
        let (from, to) = [self.cell.rows, self.cell.columns][direction];
        [from, to]
    }
}

/// The lines of the grid in one direction, with the room that is needed beside each. Charts that start or end at the same
/// line get the same room, so that they line up.
struct Tracks {
    /// 0 for rows, 1 for columns.
    direction: usize,
    /// Where the lines are, as fractions of the figure.
    lines: Vec<f64>,
    /// Where the charts begin and end at each line.
    places: Vec<(f64, f64)>,
    /// The room before each line.
    before: Vec<f64>,
}

impl Tracks {
    fn find(lines: &[f64], line: f64) -> usize {
        lines
            .iter()
            .position(|l| (l - line).abs() < 1e-9)
            .unwrap_or(0)
    }

    /// From `start` on. `least` is the room that there has to be from there to the first chart, and from the last one to the
    /// end, and `between` the distance of two charts as a part of their size, if it is not the usual one.
    fn new(
        items: &[Item],
        direction: usize,
        (start, length): (f64, f64),
        least: [f64; 2],
        between: Option<f64>,
        apart: Option<f64>,
    ) -> Self {
        let sides = [[1, 3], [0, 2]][direction];
        let mut lines = vec![0.0, 1.0];
        lines.extend(items.iter().flat_map(|item| item.ends(direction)));
        lines.sort_by(f64::total_cmp);
        lines.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        let n = lines.len();
        let mut before = vec![0.0_f64; n];
        let mut after = before.clone();
        before[0] = least[0];
        after[n - 1] = least[1];
        for item in items {
            let [first, last] = item.ends(direction).map(|l| Self::find(&lines, l));
            before[first] = before[first].max(item.margin[sides[0]]);
            after[last] = after[last].max(item.margin[sides[1]]);
        }
        // Where the page is full of words, they come closer to each other.
        let words: f64 = before.iter().chain(&after).sum();
        let most = ((length - words - 0.3 * length) / (n - 2).max(1) as f64).max(0.35 * GAP);
        // What lies between two charts at each line: what is written there, and some distance.
        let gaps: Vec<f64> = (0..n)
            .map(|i| match between {
                _ if i == 0 || i + 1 == n => before[i] + after[i],
                None => before[i] + after[i] + apart.unwrap_or(GAP.min(most)),
                Some(part) => {
                    let parts = (n - 1) as f64;
                    let size = (length - before[0] - after[n - 1]) / (parts + part * (parts - 1.0));
                    let words = before[i] + after[i];
                    let usual = if words > 0.0 { 0.35 * GAP } else { 0.0 };
                    let apart = apart.unwrap_or(usual);
                    (part * size).max(words + apart)
                }
            })
            .collect();
        let free = (length - gaps.iter().sum::<f64>()).max(4.0);
        let mut used = start;
        let mut places = Vec::new();
        for i in 0..n {
            let end = used
                + if i > 0 {
                    (lines[i] - lines[i - 1]) * free
                } else {
                    0.0
                };
            used = end + gaps[i];
            places.push((used, end));
        }
        Self {
            direction,
            lines,
            places,
            before,
        }
    }

    /// Where something begins, and how long it is.
    fn span(&self, item: &Item) -> (f64, f64) {
        let [first, last] = item
            .ends(self.direction)
            .map(|l| self.places[Self::find(&self.lines, l)]);
        (first.0, last.1 - first.0)
    }

    /// The room before the line at which it begins.
    fn room(&self, item: &Item) -> f64 {
        self.before[Self::find(&self.lines, item.ends(self.direction)[0])]
    }
}

/// As large as fits into the room of a chart with the aspect that it has to have.
pub fn shape(room: &Rect, ax: &Axes, limits: &Limits) -> (f64, f64) {
    if let View::Polar(polar) = ax.view {
        let wanted = polar::aspect(polar, limits);
        return (room.w.min(room.h / wanted), room.h.min(room.w * wanted));
    }
    let flat = |a: &f64| *a > 0.0 && ax.view == View::Flat;
    // On other scales than the linear one it is the units along the axis that are equally long.
    let long = |i: usize| {
        let (lo, hi) = limits.ends[i];
        (limits.scale(i).forward(hi) - limits.scale(i).forward(lo)).abs()
    };
    let of_units = |aspect: f64| match &ax.projection {
        Some(projection) => aspect * projection.shape(),
        None => long(1) * aspect / long(0),
    };
    let own = ax.box_aspect.filter(flat);
    let Some(wanted) = own.or_else(|| ax.aspect.filter(flat).map(of_units)) else {
        return (room.w, room.h);
    };
    (room.w.min(room.h / wanted), room.h.min(room.w * wanted))
}

/// A figure and where its axes end.
pub type Page<'a> = (&'a Figure, &'a [Limits]);

/// Measures chart `i` of every page, so that what stands still can: all get the same margins, and write their values in the
/// same way.
fn measure_alike(pages: &[Page], i: usize, style: &Style, rects: &[Vec<Rect>]) -> Vec<Measure> {
    let of_all = |agreed: Agreed| -> Vec<Option<Measure>> {
        let pages = pages.par_iter().zip(rects);
        pages
            .map(|((figure, limits), rects)| {
                figure.axes.get(i)?;
                let base = figure.base(i);
                let (w, h) = shape(&rects[i], &figure.axes[base], &limits[base]);
                let free = rects[i].w - w;
                Some(measure(
                    (figure, i),
                    &limits[i],
                    style,
                    (w, h),
                    free,
                    agreed,
                ))
            })
            .collect()
    };
    let mut all = of_all(Agreed {
        direct: None,
        rotation: None,
        scale: 1.0,
    });

    // A chart with nothing in it yet goes along with the others.
    let speaks = |&(figure, limits): &Page| {
        figure.axes.get(i).is_some_and(|ax| {
            let empty = |a: &(dyn Artist + 'static)| {
                a.get().is_some_and(|l| line_ends(l, &limits[i]).is_none())
                    || a.get::<Bars>().is_some_and(|b| b.x.is_empty())
            };
            ax.artists
                .iter()
                .any(|a| a.common().is_seen() && !empty(&**a))
        })
    };
    let (mut direct, mut rotation, mut scale) = (None, 0.0_f64, 1.0_f64);
    let mut differ = false;
    for (page, m) in pages.iter().zip(&all) {
        let Some(m) = m else { continue };
        if m.rotation.abs() > rotation.abs() {
            rotation = m.rotation;
        }
        scale = scale.min(m.scale);
        if speaks(page) {
            differ |= direct.is_some_and(|d| d != m.direct);
            direct = Some(m.direct);
        }
    }
    let agreed = Agreed {
        direct: if differ { Some(Direct::No) } else { direct },
        rotation: Some(rotation),
        scale,
    };
    let alike =
        |m: &Measure| Some(m.direct) == agreed.direct && m.rotation == rotation && m.scale == scale;
    if agreed.direct.is_some() && !all.iter().flatten().all(alike) {
        all = of_all(agreed);
    }

    let (mut inner, mut axes, mut names) = ([0.0_f64; 4], [0.0_f64; 4], [0.0_f64; 4]);
    let (mut drop, mut margin, mut within) = (0.0_f64, [0.0_f64; 4], [0.0_f64; 4]);
    let free = all.iter().flatten().map(|m| m.free);
    let free = free.fold(f64::INFINITY, f64::min);
    for m in all.iter().flatten() {
        let most = |all: &mut [f64; 4], own: &[f64; 4]| {
            all.iter_mut().zip(own).for_each(|(a, b)| *a = a.max(*b));
        };
        most(&mut inner, &m.inner);
        most(&mut axes, &m.axes);
        for (all, own) in names.iter_mut().zip(m.names) {
            *all = if *all == 0.0 {
                own
            } else if own == 0.0 {
                *all
            } else {
                all.max(own)
            };
        }
        most(&mut margin, &m.margin);
        most(&mut within, &m.within);
        drop = drop.max(m.drop);
    }
    let mut all: Vec<Measure> = all.into_iter().flatten().collect();
    for m in &mut all {
        (m.inner, m.axes, m.names) = (inner, axes, names);
        (m.margin, m.within, m.drop, m.free) = (margin, within, drop, free);
    }
    all
}

/// What is written around the charts of a figure or of a panel.
pub struct Words<'a> {
    pub title: &'a str,
    pub title_font: Font,
    pub title_align: Align,
    pub labels: &'a [String; 2],
    pub label_fonts: [Font; 2],
    pub legend: Option<&'a Legend>,
}

fn legend_of(figure: &Figure, panel: Option<usize>) -> Option<&Legend> {
    match panel {
        None => figure.legend.as_ref(),
        Some(i) => figure.panels.get(i)?.legend.as_ref(),
    }
}

/// The same with the room that it takes.
pub struct Head {
    pub panel: Option<usize>,
    pub title: Vec<text::Line>,
    pub labels: [Option<text::Line>; 2],
    /// With its left top corner.
    pub legend: Option<(Block, Point)>,
    pub face: Option<Color>,
    /// All of it.
    pub outer: Rect,
    /// What is left for the charts.
    pub inner: Rect,
    /// Where the room for the lower label ends, and that for the one at the left begins.
    pub under: f64,
    pub beside: f64,
}

impl Head {
    fn words_of<'a>(figure: &'a Figure, panel: Option<usize>, style: &Style) -> Option<Words<'a>> {
        macro_rules! words {
            ($of:expr) => {
                Words {
                    title: &$of.title,
                    title_font: $of.title_font.over(&style.fonts.figure_title),
                    title_align: $of.title_align,
                    labels: &$of.labels,
                    label_fonts: [0, 1].map(|i| $of.label_fonts[i].over(&style.fonts.figure_label)),
                    legend: $of.legend.as_ref(),
                }
            };
        }
        match panel {
            None => Some(words!(figure)),
            Some(i) => figure.panels.get(i).map(|p| words!(p)),
        }
    }

    pub fn words<'a>(&self, figure: &'a Figure, style: &Style) -> Words<'a> {
        Self::words_of(figure, self.panel, style).expect("it was made from them")
    }

    fn new(figure: &Figure, panel: Option<usize>, style: &Style, outer: Rect) -> Option<Self> {
        let words = Self::words_of(figure, panel, style)?;
        let face = panel.and_then(|i| figure.panels[i].face);
        // What has a colour of its own behind it needs an edge.
        let pad = if face.is_some() { PAD } else { 0.0 };
        let outer = Rect::new(
            outer.x + pad,
            outer.y + pad,
            (outer.w - 2.0 * pad).max(1.0),
            (outer.h - 2.0 * pad).max(1.0),
        );
        let title = match words.title {
            "" => Vec::new(),
            title => {
                let font = &words.title_font;
                let size = font.points(1.15 * style.title_size, style);
                wrap(title, size, font.cut(Weight::SemiBold, style), outer.w)
            }
        };
        let labels = [0, 1].map(|i| {
            let (words, font) = (&words.labels[i], &words.label_fonts[i]);
            (!words.is_empty()).then(|| font.line(words, style.text_size, Weight::Regular, style))
        });
        let legend = words.legend.and_then(|legend| {
            let block = legend::of_panel(legend, figure, panel, style, outer.w)?;
            Some((block, Point::default()))
        });
        Some(Self {
            panel,
            title,
            labels,
            legend,
            face,
            outer,
            inner: outer,
            under: outer.bottom(),
            beside: outer.x,
        })
    }

    /// The room that the title, the legend and the labels need left, above, right and below, in this order from the outside.
    fn room(&self, figure: &Figure, style: &Style) -> [[f64; 4]; 3] {
        let mut room = [[0.0; 4]; 3];
        if !self.title.is_empty() {
            room[0][1] = stacked(&self.title) + 0.4 * 1.15 * style.title_size;
        }
        if let (Some((block, _)), Some(legend)) = (&self.legend, legend_of(figure, self.panel)) {
            room[1] = block.sides(legend, style.text_size);
        }
        for (label, side) in self.labels.iter().zip([3, 0]) {
            if let Some(label) = label {
                room[2][side] = label.high() + (LINE + 0.35 - CAP) * style.text_size;
            }
        }
        room
    }

    /// Takes the room, which may be more than it needs itself.
    fn settle(&mut self, figure: &Figure, style: &Style, room: &[[f64; 4]; 3]) {
        let cut = |r: Rect, by: &[f64; 4]| {
            Rect::new(
                r.x + by[0],
                r.y + by[1],
                (r.w - by[0] - by[2]).max(1.0),
                (r.h - by[1] - by[3]).max(1.0),
            )
        };
        let under_title = cut(self.outer, &room[0]);
        if let (Some((block, at)), Some(legend)) = (&mut self.legend, legend_of(figure, self.panel))
        {
            *at = block.beside(legend, under_title, style.text_size);
        }
        let beside_legend = cut(under_title, &room[1]);
        (self.under, self.beside) = (beside_legend.bottom(), beside_legend.x);
        self.inner = cut(beside_legend, &room[2]);
    }
}

/// Where everything on a page is.
pub struct Laid {
    pub charts: Vec<(Rect, Measure)>,
    pub heads: Vec<Head>,
}

/// Figures that follow each other while they are laid out.
struct Desk<'a> {
    pages: &'a [Page<'a>],
    style: &'a Style,
    rects: Vec<Vec<Rect>>,
    measures: Vec<Vec<Measure>>,
    heads: Vec<Vec<Head>>,
    /// Where the dividers are, by their numbers.
    rooms: Vec<Vec<Rect>>,
}

impl Desk<'_> {
    /// Gives the charts of a panel their places within `outers`, one for each page, and then those of the panels in it.
    fn divide(&mut self, panel: Option<usize>, outers: &[Rect]) {
        let heads: Vec<Option<Head>> = self
            .pages
            .iter()
            .zip(outers)
            .map(|((figure, _), outer)| Head::new(figure, panel, self.style, *outer))
            .collect();
        // What stands still has the same room on all pages.
        let mut room = [[0.0_f64; 4]; 3];
        for (head, (figure, _)) in heads.iter().zip(self.pages) {
            let Some(own) = head.as_ref().map(|h| h.room(figure, self.style)) else {
                continue;
            };
            for (most, own) in room.iter_mut().flatten().zip(own.into_iter().flatten()) {
                *most = most.max(own);
            }
        }
        let most = self.pages.iter().map(|p| p.0.panels.len()).max();
        let most = most.unwrap_or(0);
        let mut inside = vec![vec![Rect::default(); self.pages.len()]; most];
        for (k, head) in heads.into_iter().enumerate() {
            let Some(mut head) = head else { continue };
            let figure = self.pages[k].0;
            head.settle(figure, self.style, &room);
            let area = head.inner;
            self.heads[k].push(head);

            let charts: Vec<usize> = (0..figure.axes.len())
                .filter(|&i| figure.under(i).panel == panel)
                .filter(|&i| matches!(figure.under(i).place, Site::Cell(_)))
                .collect();
            let panels: Vec<usize> = (0..figure.panels.len())
                .filter(|&i| figure.panels[i].parent == panel)
                .collect();
            let mut items: Vec<Item> = Vec::new();
            for &i in &charts {
                let m = &self.measures[k][i];
                let mut margin = m.around();
                if figure.axes[i].hidden {
                    margin = [0.0, 0.0, margin[2] - m.margin[2], 0.0];
                }
                let beside = self.beside(k, i);
                for side in 0..4 {
                    let free = if side == 2 { m.free } else { 0.0 };
                    margin[side] = margin[side].max(beside[side] - free);
                }
                let cell = match figure.under(i).place {
                    Site::Cell(cell) => cell,
                    _ => Cell::default(),
                };
                items.push(Item { cell, margin });
            }
            items.extend(panels.iter().map(|&i| Item {
                cell: figure.panels[i].cell,
                margin: [0.0; 4],
            }));
            let dividers: Vec<(usize, Cell)> = (figure.dividers.iter().enumerate())
                .filter(|(_, d)| d.panel == panel)
                .filter_map(|(i, d)| match d.place {
                    Site::Cell(cell) => Some((i, cell)),
                    _ => None,
                })
                .collect();
            for &(i, cell) in &dividers {
                let margin = self.solver(k, i).margin(self.rooms[k][i]);
                items.push(Item { cell, margin });
            }
            self.add_shared_bars(k, panel, &charts, &dividers, &mut items);
            let spacing = match panel {
                None => figure.spacing,
                Some(i) => figure.panels[i].spacing,
            };
            // The least room is counted from the edge of the page or the panel.
            let whole = match panel {
                None => page_rect(figure),
                Some(_) => outers[k],
            };
            let area = {
                let [left, top, right, bottom] = spacing.outside;
                let x = area.x.max(whole.x + left * whole.w);
                let y = area.y.max(whole.y + top * whole.h);
                let right = area.right().min(whole.right() - right * whole.w);
                let bottom = area.bottom().min(whole.bottom() - bottom * whole.h);
                Rect::new(x, y, (right - x).max(1.0), (bottom - y).max(1.0))
            };
            // So much for each of the rows or columns.
            let apart = |direction: usize, length: f64| {
                let own = spacing.apart[direction];
                let Some(part) = spacing.spread[direction] else {
                    return own;
                };
                let ends = items.iter().flat_map(|item| item.ends(direction));
                let mut lines: Vec<f64> = ends.chain([0.0, 1.0]).collect();
                lines.sort_by(f64::total_cmp);
                lines.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
                let count = (lines.len() - 1).max(1) as f64;
                Some(own.unwrap_or(0.0).max(part * length / count))
            };
            let least = |side: usize| {
                let part = spacing.around[side].unwrap_or(0.0);
                let wanted = part * [whole.w, whole.h][side % 2];
                let there = [
                    area.x - whole.x,
                    area.y - whole.y,
                    whole.right() - area.right(),
                    whole.bottom() - area.bottom(),
                ][side];
                (wanted - there).max(0.0)
            };
            let rows = Tracks::new(
                &items,
                0,
                (area.y, area.h),
                [least(1), least(3)],
                spacing.between[0],
                apart(0, area.h),
            );
            let columns = Tracks::new(
                &items,
                1,
                (area.x, area.w),
                [least(0), least(2)],
                spacing.between[1],
                apart(1, area.w),
            );
            let numbers = charts.iter().chain(&panels).copied();
            let numbers = numbers.chain(dividers.iter().map(|d| d.0));
            for (i, (number, item)) in numbers.zip(&items).enumerate() {
                let ((y, h), (x, w)) = (rows.span(item), columns.span(item));
                let rect = Rect::new(x, y, w, h);
                if i < charts.len() {
                    self.rects[k][number] = rect;
                    self.measures[k][number].title_top = y - rows.room(item);
                } else if i < charts.len() + panels.len() {
                    inside[number][k] = rect;
                } else {
                    self.rooms[k][number] = rect;
                }
            }
        }
        for (i, outers) in inside.iter().enumerate() {
            let here = |p: &Page| p.0.panels.get(i).is_some_and(|p| p.parent == panel);
            if self.pages.iter().any(here) {
                self.divide(Some(i), outers);
            }
        }
    }

    /// The room that bars need which stand beside several charts.
    fn add_shared_bars(
        &self,
        k: usize,
        panel: Option<usize>,
        charts: &[usize],
        dividers: &[(usize, Cell)],
        all: &mut Vec<Item>,
    ) {
        let figure = self.pages[k].0;
        for shared in &figure.bars {
            let BarPlace::Beside(of) = &shared.place else {
                continue;
            };
            // Of a chart in a divider it is the whole divider that the bar stands beside.
            let last = all.len() - dividers.len();
            let item = |i: usize| match figure.under(i).place {
                Site::Divided(at) => {
                    let found = dividers.iter().position(|d| d.0 == at.divider);
                    found.map(|at| last + at)
                }
                _ => charts.iter().position(|c| *c == i),
            };
            let mut found: Vec<usize> = of
                .iter()
                .filter(|i| figure.axes.get(**i).is_some_and(|ax| ax.panel == panel))
                .filter_map(|i| item(*i))
                .collect();
            found.sort_unstable();
            found.dedup();
            let items: Vec<&Item> = found.into_iter().map(|at| &all[at]).collect();
            let (Some(colors), Some(first)) = (shared.colors(figure, self.style), items.first())
            else {
                continue;
            };
            let mut cell = first.cell;
            for item in &items[1..] {
                for (ends, more) in [
                    (&mut cell.rows, item.cell.rows),
                    (&mut cell.columns, item.cell.columns),
                ] {
                    *ends = (ends.0.min(more.0), ends.1.max(more.1));
                }
            }
            let side = shared.bar.side.index();
            let end =
                |cell: &Cell| [cell.columns.0, cell.rows.0, cell.columns.1, cell.rows.1][side];
            // Only those at the end of the group are in the way.
            let at_end = items
                .iter()
                .filter(|i| (end(&i.cell) - end(&cell)).abs() < 1e-9);
            let reach = at_end.map(|i| i.margin[side]).fold(0.0, f64::max);
            let mut margin = [0.0; 4];
            margin[side] = reach
                + SIDE_GAP
                + figure.room_before(shared, self.style)
                + colors.room(&shared.bar, self.style);
            all.push(Item { cell, margin });
        }
    }

    fn solver(&self, page: usize, number: usize) -> Solver<'_> {
        let (figure, limits) = self.pages[page];
        Solver {
            figure,
            limits,
            measures: &self.measures[page],
            number,
        }
    }

    /// Puts the charts of a divider into its rows and columns.
    fn fill(&mut self, page: usize, number: usize) {
        let figure = self.pages[page].0;
        let divider = &figure.dividers[number];
        if let Site::At(part) = divider.place {
            let whole = match divider.panel {
                None => page_rect(figure),
                Some(_) => self.outer(page, divider.panel).unwrap_or_default(),
            };
            self.rooms[page][number] = within(whole, part);
        }
        let solver = self.solver(page, number);
        let lines = solver.lines(self.rooms[page][number]);
        for (i, rect) in solver.charts(&lines) {
            self.rects[page][i] = rect;
            if let Some(m) = self.measures[page].get_mut(i) {
                m.title_top = rect.y - m.margin[1];
            }
        }
    }

    /// How far charts that stand over chart `i`, but beyond its sides, reach out of it with all that is written there.
    fn beside(&self, k: usize, i: usize) -> [f64; 4] {
        let (figure, limits) = self.pages[k];
        let rect = &self.rects[k][i];
        let (w, h) = shape(rect, &figure.axes[i], &limits[i]);
        let mut reach = [0.0_f64; 4];
        for (ax, m) in figure.axes.iter().zip(&self.measures[k]) {
            let Some(at) = ax.outside_of(i) else { continue };
            // A chart with an aspect stands in the middle of its room from top to bottom.
            let spare = (rect.h - h) / 2.0;
            let sides = [
                -at.x * w,
                -at.y * h - spare,
                (at.right() - 1.0) * w,
                (at.bottom() - 1.0) * h - spare,
            ];
            for side in 0..4 {
                reach[side] = reach[side].max(sides[side] + m.margin[side]);
            }
        }
        reach
    }

    /// Puts the charts that have no cell where they belong. Those that they lie over come before them.
    fn put_free(&mut self) {
        for (k, (figure, limits)) in self.pages.iter().enumerate() {
            (0..figure.dividers.len()).for_each(|i| self.fill(k, i));
            for (i, ax) in figure.axes.iter().enumerate() {
                let base = figure.base(i);
                if base < i {
                    self.rects[k][i] = self.rects[k][base];
                    self.measures[k][i].title_top = self.measures[k][base].title_top;
                    continue;
                }
                let under = |rects: &[Rect], of: usize| {
                    let rect = rects[of];
                    let (w, h) = shape(&rect, &figure.axes[of], &limits[of]);
                    let [right, down] = loose(figure, of);
                    let (x, y) = (right * (rect.w - w), down * (rect.h - h));
                    Rect::new(rect.x + x, rect.y + y, w, h)
                };
                let rect = match &ax.place {
                    Site::Cell(_) | Site::Divided(_) => continue,
                    Site::Anchored(at) if at.of < i => {
                        let rects: Vec<Rect> = (0..i).map(|of| under(&self.rects[k], of)).collect();
                        anchored(at, i, (figure, limits), &rects)
                    }
                    Site::Anchored(_) => page_rect(figure),
                    Site::At(part) => {
                        let whole = match ax.panel {
                            None => page_rect(figure),
                            Some(_) => self.outer(k, ax.panel).unwrap_or_default(),
                        };
                        within(whole, *part)
                    }
                    Site::Inset(inset) if inset.of < i => {
                        within(under(&self.rects[k], inset.of), inset.rect)
                    }
                    Site::Inset(inset) => within(page_rect(figure), inset.rect),
                };
                self.rects[k][i] = rect;
                let m = &mut self.measures[k][i];
                m.title_top = rect.y - m.margin[1];
            }
        }
    }

    fn outer(&self, page: usize, panel: Option<usize>) -> Option<Rect> {
        let order = self.pages[page].0.panels_in_order();
        let at = order.iter().position(|p| *p == panel)?;
        self.heads[page].get(at).map(|h| h.outer)
    }
}

/// A part of a rectangle.
fn within(whole: Rect, part: Rect) -> Rect {
    Rect::new(
        whole.x + part.x * whole.w,
        whole.y + part.y * whole.h,
        (part.w * whole.w).max(1.0),
        (part.h * whole.h).max(1.0),
    )
}

/// Where a chart is that does not fill its room, as parts of what is free: at the left, where the title is, and half way down. In a
/// cell of a divider it is in the middle, between its neighbours.
fn loose(figure: &Figure, i: usize) -> [f64; 2] {
    if let Some(anchor) = figure.axes[i].anchor {
        return anchor;
    }
    match figure.axes[i].place {
        Site::Divided(at) if members(figure, at.divider).count() > 1 => [0.5, 0.5],
        _ => [0.0, 0.5],
    }
}

pub fn page_rect(figure: &Figure) -> Rect {
    Rect::new(0.0, 0.0, figure.size.0 * 72.0, figure.size.1 * 72.0)
}

/// About how large the dividers of a figure are.
fn rooms(figure: &Figure, area: Rect) -> Vec<Rect> {
    let room = |d: &crate::divider::Divider| {
        let (w, h) = figure.part_at(&d.place, d.panel);
        Rect::new(0.0, 0.0, 0.85 * w * area.w, 0.8 * h * area.h)
    };
    figure.dividers.iter().map(room).collect()
}

/// Where the charts go, and how much they can write there. Pages that follow each other have their charts in the same place.
pub fn arrange(pages: &[Page], style: &Style, area: Rect) -> Vec<Laid> {
    let first = |(figure, _): &Page| -> Vec<Rect> {
        let charts = figure.axes.iter();
        charts
            .map(|ax| {
                let (w, h) = figure.part_of(ax);
                Rect::new(0.0, 0.0, 0.8 * w * area.w, 0.75 * h * area.h)
            })
            .collect()
    };
    let mut desk = Desk {
        pages,
        style,
        rects: pages.iter().map(first).collect(),
        measures: Vec::new(),
        heads: Vec::new(),
        rooms: pages.iter().map(|p| rooms(p.0, area)).collect(),
    };
    desk.measures = pages.iter().map(|_| Vec::new()).collect();
    for (k, (figure, _)) in pages.iter().enumerate() {
        for i in 0..figure.dividers.len() {
            let solver = desk.solver(k, i);
            let lines = solver.lines(desk.rooms[k][i]);
            for (i, rect) in solver.charts(&lines) {
                desk.rects[k][i] = rect;
            }
        }
    }
    let most = desk.rects.iter().map(Vec::len).max().unwrap_or(0);
    // What fits depends on the size, and the size on what is written. Three rounds settle it, and more where the room beside a
    // chart is a part of its size.
    let mut charts = pages.iter().flat_map(|p| &p.0.axes);
    let beside =
        charts.any(|ax| matches!(ax.place, Site::Inset(i) if ax.outside_of(i.of).is_some()));
    for _ in 0..if beside { 7 } else { 3 } {
        desk.measures = pages.iter().map(|_| Vec::new()).collect();
        desk.heads = pages.iter().map(|_| Vec::new()).collect();
        for i in 0..most {
            let with_chart = desk.measures.iter_mut().zip(pages);
            let with_chart = with_chart.filter(|(_, page)| page.0.axes.len() > i);
            with_chart
                .zip(measure_alike(pages, i, style, &desk.rects))
                .for_each(|((page, _), m)| page.push(m));
        }
        make_room(pages, &desk.rects, &mut desk.measures);
        for ((figure, _), measures) in pages.iter().zip(&mut desk.measures) {
            let beside = measures.iter_mut().filter(|m| m.beside != [0.0; 4]);
            beside.for_each(|m| m.add_up(style));
            stack(figure, measures, style);
            align_names(figure, measures, style);
        }
        desk.divide(None, &vec![area; pages.len()]);
        desk.put_free();
    }
    let charts = desk.rects.iter_mut().zip(pages).zip(&mut desk.measures);
    for ((rects, (figure, limits)), measures) in charts {
        for (i, (rect, m)) in rects.iter_mut().zip(measures).enumerate() {
            let base = figure.base(i);
            let (w, h) = shape(rect, &figure.axes[base], &limits[base]);
            let [right, down] = loose(figure, base);
            let (right, down) = (right * (rect.w - w), down * (rect.h - h));
            *rect = Rect::new(rect.x + right, rect.y + down, w, h);
            m.title_top += down;
        }
    }
    let pages = desk.rects.into_iter().zip(desk.measures).zip(desk.heads);
    pages
        .map(|((rects, measures), heads)| Laid {
            charts: rects.into_iter().zip(measures).collect(),
            heads,
        })
        .collect()
}
