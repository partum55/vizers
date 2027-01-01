//! How much room words need, and where that leaves the charts.

use rayon::prelude::*;

use super::around;
use super::legend::{self, Block};
use super::limits::Limits;
use crate::artists::{Artist, Bars, Line};
use crate::axes::{Axes, Cell};
use crate::axis::Ticks;
use crate::figure::Figure;
use crate::geom::Rect;
use crate::space::View;
use crate::style::Style;
use crate::text::{self, CAP, LINE, Weight};
use crate::ticks;

/// Between two charts.
const GAP: f64 = 20.0;
/// Between the chart and the words at its ticks.
pub const TICK_GAP: f64 = 7.0;

/// How small names along an axis may get before they are turned, of the size that they have.
const SMALLEST: f64 = 0.78;

/// Between the chart and what is beside it.
pub const SIDE_GAP: f64 = 12.0;

/// A mark along an axis.
pub struct Tick {
    pub unit: f64,
    pub line: text::Line,
}

/// Which values are written on the chart itself.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Direct {
    No,
    /// At both ends of every line.
    Lines,
    /// Over every bar.
    Bars,
}

/// Everything about a chart that depends on its size.
pub struct Measure {
    pub ticks: [Vec<Tick>; 3],
    /// Degrees that the words along `x` are turned by.
    pub rotation: f64,
    /// How much smaller they would have to be to stand side by side, from 0 to 1.
    pub scale: f64,
    pub direct: Direct,
    pub title: Vec<text::Line>,
    pub label: [Option<text::Line>; 3],
    /// The legend above the chart.
    pub legend: Option<Block>,
    /// From the left edge of the chart to the far side of the label of `y`.
    pub beside: f64,
    /// Room between the chart and the words at the ticks of `x`.
    pub drop: f64,
    /// How wide each artist draws beside the chart, by its number.
    pub sides: Vec<(usize, f64)>,
    /// Where the title begins on the page: at one height for all charts of a row, whatever else stands above them.
    pub title_top: f64,
    /// Room that is needed left, above, right and below.
    pub margin: [f64; 4],
    /// What of the room below is for artists, such as a table, under all words of the chart.
    pub below: f64,
    /// What of the room on the right is there already, since the chart does not fill its place.
    free: f64,
}

/// `across` says that the words stand beside each other, and not over each other.
fn axis_ticks(
    ax: &Axes,
    limits: &Limits,
    i: usize,
    length: f64,
    across: bool,
    style: &Style,
) -> Vec<Tick> {
    let axis = ax.axis(i);
    let (lo, hi) = limits.ends[i];
    let size = axis.tick_font.points(style.text_size, style);
    let tick = |v: f64, words: &str| Tick {
        unit: limits.unit(i, v),
        line: axis.tick_font.line(words, size, Weight::Regular, style),
    };
    let named = |at: &[f64], words: &[String]| -> Vec<Tick> {
        at.iter()
            .zip(words)
            .filter(|(v, _)| limits.holds(i, **v))
            .map(|(v, w)| tick(*v, w))
            .collect()
    };
    let groups = ax.group_ticks(i);
    match &axis.ticks {
        Ticks::At(at) => named(at, &ticks::labels(at)),
        Ticks::Named(at, words) => named(at, words),
        Ticks::Auto if !groups.is_empty() => {
            let (at, words): (Vec<f64>, Vec<String>) = groups.into_iter().unzip();
            named(&at, &words)
        }
        Ticks::Auto if !axis.names.is_empty() => {
            // Where there are too many names, every second one, every third, ...
            let every = (size * LINE * (hi - lo).abs() / length).ceil().max(1.0) as usize;
            let at: Vec<f64> = (0..axis.names.len()).map(|v| v as f64).collect();
            let some: Vec<(f64, String)> = at
                .into_iter()
                .zip(axis.names.iter().cloned())
                .step_by(every)
                .collect();
            some.iter()
                .filter(|(v, _)| limits.holds(i, *v))
                .map(|(v, w)| tick(*v, w))
                .collect()
        }
        Ticks::Auto => {
            let mut count = length / if across { 60.0 } else { 46.0 } * 13.0 / size;
            loop {
                let at = ticks::round_ticks(lo, hi, count, limits.whole[i]);
                let marks = named(&at, &ticks::labels(&at));
                let widest = marks.iter().map(|t| t.line.width).fold(0.0, f64::max);
                let step = marks
                    .windows(2)
                    .map(|t| (t[1].unit - t[0].unit).abs() * length)
                    .fold(length, f64::min);
                let needed = if across {
                    widest + 0.8 * size
                } else {
                    LINE * size
                };
                if needed <= step || marks.len() < 3 {
                    return marks;
                }
                count *= 0.75;
            }
        }
    }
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

pub fn end_label(line: &Line, y: f64, ax: &Axes, limits: &Limits, size: f64) -> text::Line {
    let value = written(y, limits, 1);
    let named =
        ax.legend.is_some() && !line.common.label.is_empty() && !line.common.label.starts_with('_');
    let words = if named {
        format!("{} {value}", line.common.label)
    } else {
        value
    };
    text::line(&words, size, Weight::SemiBold)
}

pub fn bar_label(bars: &Bars, i: usize, limits: &Limits, size: f64) -> text::Line {
    let value_axis = usize::from(!bars.sideways);
    text::line(
        &written(bars.height[i], limits, value_axis),
        size,
        Weight::SemiBold,
    )
}

/// A value as it stands on the chart. Between two whole numbers, as in a transition, it stays whole.
pub fn written(v: f64, limits: &Limits, axis: usize) -> String {
    let v = if limits.whole[axis] { v.round() } else { v };
    ticks::value(v, limits.ends[axis].1 - limits.ends[axis].0)
}

/// Whether the values can stand on the chart in place of an axis.
fn direct(ax: &Axes, limits: &Limits, (w, h): (f64, f64), style: &Style) -> Direct {
    let sideways = ax.is_sideways();
    let values = if sideways { &ax.x } else { &ax.y };
    if !style.values
        || ax.view != View::Flat
        || values.ticks != Ticks::Auto
        || !values.names.is_empty()
        || ax.hide_axes
    {
        return Direct::No;
    }
    let shown: Vec<&dyn Artist> = ax
        .artists
        .iter()
        .filter(|a| a.common().visible && !a.is_note())
        .map(|a| &**a)
        .collect();
    if shown.is_empty() {
        return Direct::No;
    }
    if shown.len() <= 6
        && shown
            .iter()
            .all(|a| a.get().is_some_and(|l| line_ends(l, limits).is_some()))
    {
        return Direct::Lines;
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
        for i in (0..bars.x.len()).filter(|&i| bars.height[i].is_finite()) {
            let [left, right, bottom, top] = bars.bar(i, style.bar_width);
            let middle = |axis, a, b| (limits.unit(axis, a) + limits.unit(axis, b)) / 2.0;
            labels.push(if !sideways {
                let label = bar_label(bars, i, limits, style.text_size);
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
fn turned(line: &text::Line, degrees: f64) -> (f64, f64) {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let height = line.width * sin.abs() + line.high() * cos.abs();
    (
        height,
        if degrees == 0.0 || degrees.abs() > 80.0 {
            line.width * cos.abs() / 2.0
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

/// Between the title and what is under it.
pub fn title_gap(ax: &Axes, style: &Style) -> f64 {
    ax.title_gap
        .unwrap_or(0.35 * ax.title_font.points(style.title_size, style))
}

/// How much room a name beside the chart takes across. It is turned to go up unless told otherwise.
fn across(line: &text::Line, turn: Option<f64>) -> f64 {
    let (sin, cos) = turn.unwrap_or(90.0).to_radians().sin_cos();
    line.width * cos.abs() + line.high() * sin.abs()
}

fn measure(ax: &Axes, limits: &Limits, style: &Style, w: f64, h: f64, agreed: Agreed) -> Measure {
    let size = style.text_size;
    let flat = ax.view == View::Flat;
    let direct = agreed
        .direct
        .unwrap_or_else(|| direct(ax, limits, (w, h), style));
    let sideways = ax.is_sideways();
    let mut ticks: [Vec<Tick>; 3] = if ax.hide_axes {
        Default::default()
    } else if flat {
        [
            axis_ticks(ax, limits, 0, w, true, style),
            axis_ticks(ax, limits, 1, h, false, style),
            Vec::new(),
        ]
    } else {
        // About how long the edges of the box are. Those of the floor go across or down, as the camera turns.
        let lengths = [0.85, 0.85, 0.6].map(|part| w.min(h) * part);
        [0, 1, 2].map(|i| axis_ticks(ax, limits, i, lengths[i], i < 2, style))
    };
    if direct != Direct::No {
        ticks[usize::from(!sideways)].clear();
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
        let words = at.iter().map(|&v| ticks::value(v, hi - lo));
        ticks[0] = at
            .iter()
            .zip(words)
            .map(|(&v, t)| Tick {
                unit: limits.unit(0, v),
                line: text::line(&t, size, Weight::Regular),
            })
            .collect();
    }

    // Names that would touch are written a little smaller, and turned if that is not enough.
    let scale = ticks[0].windows(2).fold(agreed.scale, |scale: f64, t| {
        let step = (t[1].unit - t[0].unit).abs() * w;
        scale.min(step / ((t[0].line.width + t[1].line.width) / 2.0 + 0.4 * size))
    });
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
        (!axis.label.is_empty() && !ax.hide_axes && (flat || i < 3)).then(|| {
            axis.label_font
                .line(&axis.label, size, Weight::Regular, style)
        })
    });
    let title = if ax.title.is_empty() {
        Vec::new()
    } else {
        let size = ax.title_font.points(style.title_size, style);
        wrap(&ax.title, size, ax.title_font.cut(Weight::SemiBold), w)
    };

    // At the ends of lines stand their names, so that a legend would say them twice.
    let named = direct == Direct::Lines && ax.legend.as_ref().is_some_and(|l| l.handles.is_none());
    let legend = legend::above(ax, style, w).filter(|_| !named);

    let mut margin = [0.0_f64; 4];
    let (mut beside, mut drop) = (0.0, TICK_GAP);
    for (i, marks) in ticks.iter_mut().enumerate() {
        if ax.axis(i).hide_labels {
            marks
                .iter_mut()
                .for_each(|t| t.line = text::line("", size, Weight::Regular));
        }
    }
    if flat {
        let widest = ticks[1].iter().map(|t| t.line.width).fold(0.0, f64::max);
        margin[0] = if widest > 0.0 { widest + TICK_GAP } else { 0.0 };
        // Between the numbers and the name beside them, which is turned.
        let name = label[1]
            .as_ref()
            .map_or(CAP * size, |l| across(l, ax.y.label_turn));
        let name = name + (LINE + 0.2 - CAP) * size + ax.y.label_gap;
        beside = margin[0] + name;
        let down = |b: &Bars| b.height.iter().any(|h| *h < 0.0);
        if direct == Direct::Bars && ax.artists.iter().any(|a| a.get().is_some_and(down)) {
            drop += size;
        }
        let mut below: f64 = 0.0;
        for t in ticks[0].iter().filter(|t| t.line.width > 0.0) {
            let (high, left) = turned(&t.line, rotation);
            below = below.max(high + drop);
            margin[0] = margin[0].max(left - t.unit * w);
            let right = if rotation == 0.0 {
                t.line.width / 2.0
            } else if rotation < 0.0 {
                t.line.width
            } else {
                0.0
            };
            margin[2] = margin[2].max(right - (1.0 - t.unit) * w);
        }
        margin[3] = below + if below > 0.0 { 0.2 * size } else { 0.0 };
        match direct {
            Direct::Lines => {
                margin[1] = CAP * size / 2.0;
                for artist in &ax.artists {
                    let Some(line) = artist.get() else { continue };
                    let Some([first, last]) = line_ends(line, limits) else {
                        continue;
                    };
                    let label = end_label(line, last.1, ax, limits, size);
                    margin[2] =
                        margin[2].max(label.width + size - (1.0 - limits.unit(0, last.0)) * w);
                    let start = text::line(&written(first.1, limits, 1), size, Weight::Regular);
                    margin[0] = margin[0].max(start.width + TICK_GAP - limits.unit(0, first.0) * w);
                    beside = margin[0] + name;
                }
            }
            Direct::Bars if sideways => {
                let bars = ax.artists.iter().filter_map(|a| a.get::<Bars>());
                for bars in bars.filter(|b| b.labels.is_empty()) {
                    for i in (0..bars.x.len()).filter(|&i| bars.height[i].is_finite()) {
                        let beyond = (limits.unit(0, bars.height[i]) - 1.0) * w;
                        let label = bar_label(bars, i, limits, size).width + 0.45 * size;
                        margin[2] = margin[2].max(beyond + label);
                    }
                }
            }
            Direct::Bars => margin[1] = size,
            Direct::No => {}
        }
        // Half of the highest number.
        margin[1] = margin[1].max(
            ticks[1]
                .iter()
                .map(|t| t.line.high() / 2.0 - (1.0 - t.unit) * h)
                .fold(0.0, f64::max),
        );
        if let Some(label) = &label[0] {
            margin[3] += label.high() + (LINE + 0.2 - CAP) * size + ax.x.label_gap;
        }
        if label[1].is_some() {
            margin[0] = margin[0].max(beside);
        }
    }
    if let View::Orbit(camera) = ax.view {
        margin = around::margin(camera, (w, h), &ticks, &label, size);
    }
    let shown = ax
        .artists
        .iter()
        .enumerate()
        .filter(|(_, a)| a.common().visible);
    for (_, artist) in shown.clone() {
        let room = artist.room(limits, style, (w, h));
        for (margin, room) in margin.iter_mut().zip(room) {
            *margin = margin.max(room);
        }
    }
    let below = shown.clone().map(|(_, a)| a.below(style, w));
    let below = below.fold(0.0, f64::max);
    let sides: Vec<(usize, f64)> = shown
        .map(|(i, a)| (i, a.side(style)))
        .filter(|s| s.1 > 0.0)
        .collect();
    if !sides.is_empty() {
        margin[2] =
            margin[2].max(SIDE_GAP) + sides.iter().map(|s| s.1 + SIDE_GAP).sum::<f64>() - SIDE_GAP;
    }
    if let Some((block, at)) = legend::inside(ax, style, (w, h)) {
        let beyond = [-at.x, -at.y, at.x + block.w - w, at.y + block.h - h];
        (0..4).for_each(|i| margin[i] = margin[i].max(beyond[i]));
    }
    if let Some(block) = &legend {
        margin[1] += block.h + legend::UNDER * size;
    }
    if !title.is_empty() {
        margin[1] += stacked(&title) + title_gap(ax, style);
    }
    margin[3] += below;
    Measure {
        ticks,
        rotation,
        scale,
        direct,
        title,
        label,
        legend,
        beside,
        drop,
        sides,
        title_top: 0.0,
        margin,
        below,
        free: 0.0,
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
    fn ends(cell: Cell, direction: usize) -> [f64; 2] {
        let (at, span, n) = (
            cell.at[direction],
            cell.span[direction],
            cell.grid[direction] as f64,
        );
        [at as f64 / n, (at + span) as f64 / n]
    }

    fn find(lines: &[f64], line: f64) -> usize {
        lines
            .iter()
            .position(|l| (l - line).abs() < 1e-9)
            .unwrap_or(0)
    }

    /// `sides` are the margins before and after a chart in this direction.
    fn new(
        figure: &Figure,
        measures: &[Measure],
        direction: usize,
        sides: [usize; 2],
        start: f64,
        length: f64,
    ) -> Self {
        let mut lines = vec![0.0, 1.0];
        lines.extend(
            figure
                .axes
                .iter()
                .flat_map(|ax| Self::ends(ax.cell, direction)),
        );
        lines.sort_by(f64::total_cmp);
        lines.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        let mut before = vec![0.0_f64; lines.len()];
        let mut after = before.clone();
        for (ax, m) in figure.axes.iter().zip(measures) {
            let [first, last] = Self::ends(ax.cell, direction).map(|l| Self::find(&lines, l));
            before[first] = before[first].max(m.margin[sides[0]]);
            let free = if direction == 1 { m.free } else { 0.0 };
            after[last] = after[last].max(m.margin[sides[1]] - free);
        }
        let gaps = GAP * (lines.len() - 2) as f64;
        let words: f64 = before.iter().chain(&after).sum();
        let free = (length - gaps - words).max(4.0);
        let mut used = start;
        let mut places = Vec::new();
        for i in 0..lines.len() {
            let end = used
                + if i > 0 {
                    (lines[i] - lines[i - 1]) * free
                } else {
                    0.0
                };
            let gap = if i > 0 && i + 1 < lines.len() {
                GAP
            } else {
                0.0
            };
            used = end + after[i] + gap + before[i];
            places.push((used, end));
        }
        Self {
            direction,
            lines,
            places,
            before,
        }
    }

    /// Where a chart begins, and how long it is.
    fn span(&self, cell: Cell) -> (f64, f64) {
        let [first, last] =
            Self::ends(cell, self.direction).map(|l| self.places[Self::find(&self.lines, l)]);
        (first.0, last.1 - first.0)
    }
}

/// As large as fits into the room of a chart with the aspect that it has to have.
fn shape(room: &Rect, ax: &Axes, limits: &Limits) -> (f64, f64) {
    let Some(aspect) = ax.aspect.filter(|a| *a > 0.0 && ax.view == View::Flat) else {
        return (room.w, room.h);
    };
    let [(x0, x1), (y0, y1), _] = limits.ends;
    let wanted = (y1 - y0).abs() * aspect / (x1 - x0).abs();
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
                let ax = figure.axes.get(i)?;
                let (w, h) = shape(&rects[i], ax, &limits[i]);
                let mut m = measure(ax, &limits[i], style, w, h, agreed);
                m.free = rects[i].w - w;
                Some(m)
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
                .any(|a| a.common().visible && !empty(&**a))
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

    let (mut margin, mut beside, mut drop) = ([0.0_f64; 4], 0.0_f64, 0.0_f64);
    let free = all.iter().flatten().map(|m| m.free);
    let free = free.fold(f64::INFINITY, f64::min);
    for m in all.iter().flatten() {
        (0..4).for_each(|k| margin[k] = margin[k].max(m.margin[k]));
        (beside, drop) = (beside.max(m.beside), drop.max(m.drop));
    }
    let mut all: Vec<Measure> = all.into_iter().flatten().collect();
    for m in &mut all {
        (m.margin, m.beside, m.drop, m.free) = (margin, beside, drop, free);
    }
    all
}

/// Where the charts go, and how much they can write there. Pages that follow each other have their charts in the same place.
pub fn arrange(pages: &[Page], style: &Style, area: Rect) -> Vec<Vec<(Rect, Measure)>> {
    let full = |ax: &Axes, i: usize| {
        (if i == 0 { area.h } else { area.w }) * ax.cell.span[i] as f64 / ax.cell.grid[i] as f64
    };
    let first = |(figure, _): &Page| -> Vec<Rect> {
        let charts = figure.axes.iter();
        charts
            .map(|ax| Rect::new(0.0, 0.0, 0.8 * full(ax, 1), 0.75 * full(ax, 0)))
            .collect()
    };
    let mut rects: Vec<Vec<Rect>> = pages.iter().map(first).collect();
    let most = rects.iter().map(Vec::len).max().unwrap_or(0);
    let mut measures: Vec<Vec<Measure>> = Vec::new();
    // What fits depends on the size, and the size on what is written. Three rounds settle it.
    for _ in 0..3 {
        measures = pages.iter().map(|_| Vec::new()).collect();
        for i in 0..most {
            let with_chart = measures.iter_mut().zip(pages);
            let with_chart = with_chart.filter(|(_, page)| page.0.axes.len() > i);
            with_chart
                .zip(measure_alike(pages, i, style, &rects))
                .for_each(|((page, _), m)| page.push(m));
        }
        for ((rects, (figure, _)), measures) in rects.iter_mut().zip(pages).zip(&mut measures) {
            let rows = Tracks::new(figure, measures, 0, [1, 3], area.y, area.h);
            let columns = Tracks::new(figure, measures, 1, [0, 2], area.x, area.w);
            for ((rect, ax), m) in rects.iter_mut().zip(&figure.axes).zip(measures) {
                let ((y, h), (x, w)) = (rows.span(ax.cell), columns.span(ax.cell));
                m.title_top =
                    y - rows.before[Tracks::find(&rows.lines, Tracks::ends(ax.cell, 0)[0])];
                *rect = Rect::new(x, y, w, h);
            }
        }
    }
    for ((rects, (figure, limits)), measures) in rects.iter_mut().zip(pages).zip(&mut measures) {
        let charts = rects.iter_mut().zip(&figure.axes).zip(*limits);
        for (((rect, ax), limits), m) in charts.zip(measures) {
            // At the left, where the title is.
            let (w, h) = shape(rect, ax, limits);
            let down = (rect.h - h) / 2.0;
            *rect = Rect::new(rect.x, rect.y + down, w, h);
            m.title_top += down;
        }
    }
    let pages = rects.into_iter().zip(measures);
    pages.map(|(r, m)| r.into_iter().zip(m).collect()).collect()
}
