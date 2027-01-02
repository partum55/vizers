//! Where the names and samples of a legend go.

use super::draw::{Chart, write};
use crate::artists::{Artist, ink_on};
use crate::axes::{Align, Axes};
use crate::color::Paint;
use crate::effects;
use crate::figure::Figure;
use crate::geom::{Path, Point, Rect};
use crate::legend::{Legend, Sample, Spacing};
use crate::scene::{Shape, Stroke};
use crate::style::Style;
use crate::text::{self, Weight};

/// A series in a legend.
struct Entry {
    line: text::Line,
    sample: Sample,
    handle: f64,
    color: Option<Paint>,
    /// Where its baseline begins, from the left top corner of the legend.
    at: Point,
}

/// A legend that knows how large it is.
pub struct Block {
    entries: Vec<Entry>,
    title: Option<(text::Line, Point)>,
    pub w: f64,
    pub h: f64,
    /// Of its letters.
    size: f64,
    /// Of a sample.
    high: f64,
    /// Between a sample and its name.
    beside: f64,
}

/// What is named in a chart, with its names.
fn named(axes: &Axes, sample: impl Fn(usize) -> Sample) -> Vec<(String, Sample)> {
    let artists = axes.artists.iter().enumerate();
    artists
        .filter(|(_, a)| a.common().is_named())
        .map(|(i, a)| (a.common().label.clone(), sample(i)))
        .collect()
}

/// The names in the legend of a chart.
pub fn of_axes(legend: &Legend, axes: &Axes) -> Vec<(String, Sample)> {
    given(legend).unwrap_or_else(|| named(axes, Sample::Artist))
}

/// The legend of a figure or a panel: the names in all its charts, each once.
pub fn of_panel(
    legend: &Legend,
    figure: &Figure,
    panel: Option<usize>,
    style: &Style,
    width: f64,
) -> Option<Block> {
    let all = figure.axes.iter().enumerate();
    let all = all.filter(|(_, ax)| !ax.hidden && figure.is_within(ax.panel, panel));
    let names = given(legend).unwrap_or_else(|| {
        let mut names: Vec<(String, Sample)> = Vec::new();
        for name in all.flat_map(|(k, ax)| named(ax, |i| Sample::Of(k, i))) {
            if names.iter().all(|known| known.0 != name.0) {
                names.push(name);
            }
        }
        names
    });
    // In rows over or under the charts, and in a column beside them.
    let flows = matches!(
        (legend.inside, legend.anchor),
        (None, _) | (Some((Align::Center, Align::Left | Align::Right)), None)
    );
    let width = flows.then_some(width);
    Block::new(
        legend,
        names,
        figure.axes.first()?,
        &figure.axes,
        style,
        width,
    )
}

fn given(legend: &Legend) -> Option<Vec<(String, Sample)>> {
    let handles = legend.handles.as_ref()?;
    Some(
        handles
            .iter()
            .map(|h| (h.label.clone(), h.sample.clone()))
            .collect(),
    )
}

/// The artist that a sample is of.
fn artist<'a>(sample: &'a Sample, axes: &'a Axes, all: &'a [Axes]) -> Option<&'a dyn Artist> {
    match sample {
        Sample::Artist(i) => axes.artists.get(*i),
        Sample::Of(k, i) => all.get(*k)?.artists.get(*i),
        Sample::Own(own) => Some(own),
        Sample::Several { .. } | Sample::Sheet(..) => None,
    }
    .map(|a| &**a)
}

/// How wide a sample is for text of this size. `None` for one of something that is not there.
fn width_of(sample: &Sample, axes: &Axes, all: &[Axes], size: f64) -> Option<f64> {
    match sample {
        Sample::Several {
            samples,
            pieces,
            apart,
        } => {
            let each = samples.iter().filter_map(|s| width_of(s, axes, all, size));
            let n = (*pieces).max(1) as f64;
            Some(each.reduce(f64::max)? * n + apart * size * (n - 1.0))
        }
        Sample::Sheet(..) => Some(2.0 * size),
        one => Some(artist(one, axes, all)?.sample_width(size)),
    }
}

/// Draws a sample into `area`, for text of this size.
fn draw_sample(
    sample: &Sample,
    chart: &Chart,
    all: &[Axes],
    area: Rect,
    size: f64,
    out: &mut Vec<Shape>,
) {
    match sample {
        Sample::Several {
            samples,
            pieces,
            apart,
        } => {
            let n = (*pieces).max(1);
            let apart = apart * size;
            let wide = (area.w - apart * (n as f64 - 1.0)) / n as f64;
            for (i, sample) in samples.iter().enumerate() {
                let x = area.x + (i % n) as f64 * (wide + apart);
                let piece = Rect { x, w: wide, ..area };
                draw_sample(sample, chart, all, piece, size, out);
            }
        }
        Sample::Sheet(of, artists) => {
            let shapes = chart.beside(*of).map(|chart| chart.on_sheet(artists));
            let (x, y) = (area.x, area.bottom());
            let shapes = shapes.into_iter().flatten();
            out.extend(shapes.map(|shape| shape.shifted(x, y)));
        }
        one => {
            if let Some(artist) = artist(one, chart.ax, all) {
                let drawn = out.len();
                artist.sample(chart, area, out);
                effects::over(out, drawn, &artist.common().effects);
            }
        }
    }
}

impl Block {
    /// Names in rows that are no wider than `width`, or in columns if so many are asked for.
    pub fn new(
        legend: &Legend,
        names: Vec<(String, Sample)>,
        axes: &Axes,
        all: &[Axes],
        style: &Style,
        width: Option<f64>,
    ) -> Option<Self> {
        let font = legend.font.over(&style.fonts.legend);
        let size = font.points(style.text_size, style);
        let Spacing {
            rows,
            columns,
            sample,
            high,
            beside,
            around,
        } = legend.spacing;
        let pad = around.unwrap_or(if width.is_some() { 0.0 } else { 0.5 }) * size;
        let between = columns.unwrap_or(1.3) * size;
        let beside = beside.map_or(7.0, |b| b * size);
        let mut entries: Vec<Entry> = names
            .into_iter()
            .enumerate()
            .filter_map(|(i, (label, of))| {
                let usual = width_of(&of, axes, all, size)?;
                Some(Entry {
                    line: font.line(&label, size, Weight::Regular, style),
                    handle: sample.map_or(usual, |s| s * size),
                    color: legend.colors.get(i).copied(),
                    sample: of,
                    at: Point::default(),
                })
            })
            .collect();
        if legend.reversed {
            entries.reverse();
        }
        if entries.is_empty() {
            return None;
        }
        let wide = |e: &Entry| e.handle + beside + e.line.width;
        let step = rows.map_or(1.45, |r| r + text::CAP + 0.1) * size;
        let title = (!legend.title.is_empty()).then(|| {
            legend.title_font.over(&style.fonts.legend_title).line(
                &legend.title,
                size,
                Weight::SemiBold,
                style,
            )
        });
        let flows = width.filter(|_| legend.columns.is_none());
        // Beside the names if they are in rows, and over them if they are in columns.
        let (mut left, mut top) = (pad, pad);
        if let Some(title) = &title {
            if flows.is_some() {
                left += title.width + between;
            } else {
                top += title.high() + (step - text::CAP * size).max(0.0);
            }
        }
        let mut right = title.as_ref().map_or(0.0, |t| pad + t.width);
        // The rows, each with its entries.
        let mut grid: Vec<Vec<usize>> = Vec::new();
        if let Some(width) = flows {
            let mut x = left;
            for (i, entry) in entries.iter_mut().enumerate() {
                match grid.last_mut() {
                    Some(row) if x + wide(entry) <= width => row.push(i),
                    _ => {
                        x = left;
                        grid.push(vec![i]);
                    }
                }
                entry.at.x = x;
                right = right.max(x + wide(entry));
                x += wide(entry) + between;
            }
        } else {
            let n = entries.len();
            let columns = legend.columns.unwrap_or(1).clamp(1, n);
            // As matplotlib does: down each column, and the first ones are longer if it does not come out even.
            let (least, longer) = (n / columns, n % columns);
            let (mut first, mut x) = (0, left);
            for column in 0..columns {
                let long = least + usize::from(column < longer);
                let mut widest = 0.0_f64;
                for i in first..first + long {
                    entries[i].at.x = x;
                    widest = widest.max(wide(&entries[i]));
                    if grid.len() <= i - first {
                        grid.push(Vec::new());
                    }
                    grid[i - first].push(i);
                }
                right = right.max(x + widest);
                x += widest + between;
                first += long;
            }
        }
        let mut y = top;
        let mut bottom = y;
        for row in &grid {
            let of_row = |f: fn(&text::Line) -> f64| {
                row.iter().map(|&i| f(&entries[i].line)).fold(0.0, f64::max)
            };
            let (rise, fall) = (of_row(|l| l.rise), of_row(|l| l.fall));
            // High samples go as far over the words as under them.
            let more = high.map_or(0.0, |h| ((h * size - rise - fall) / 2.0).max(0.0));
            let (rise, fall) = (rise + more, fall + more);
            for &i in row {
                entries[i].at.y = y + rise;
            }
            bottom = y + rise + fall;
            y = bottom + step - text::CAP * size;
        }
        let title = title.map(|line| {
            let at = Point::new(pad, pad + line.rise);
            (line, at)
        });
        if let Some((line, at)) = &title {
            bottom = bottom.max(at.y + line.fall);
        }
        Some(Self {
            entries,
            title,
            w: right + pad,
            h: bottom + pad,
            size,
            high: high.unwrap_or(text::CAP) * size,
            beside,
        })
    }

    /// Draws it with its left top corner at `at`.
    pub fn draw(
        &self,
        legend: &Legend,
        chart: &Chart,
        all: &[Axes],
        at: Point,
        out: &mut Vec<Shape>,
    ) {
        let style = chart.style;
        let usual = &style.legend;
        let bare = legend.bare || usual.bare;
        let framed = legend.inside.is_some() && !bare;
        let ink = legend
            .fill
            .or(usual.fill)
            .map_or(style.ink, |fill| ink_on(fill, style));
        if framed || legend.fill.is_some() || legend.edge.is_some() {
            let (own, edge) = (legend.fill.or(usual.fill), legend.edge.or(usual.edge));
            // Lines under the names fade, so that both can be read.
            let fill = own.unwrap_or(chart.behind());
            let opacity = legend
                .opacity
                .or(usual.opacity)
                .unwrap_or(if own.is_some() { 1.0 } else { 0.85 });
            let frame = Rect::new(at.x, at.y, self.w, self.h);
            if let Some(shadow) = legend.shadow {
                let [right, up] = shadow.by;
                let under = Rect::new(frame.x + right, frame.y - up, frame.w, frame.h);
                let color = shadow.color.map_or(style.ink, |paint| style.color(paint));
                let color = color.fade(shadow.alpha);
                out.push(Shape::filled(Path::rect(under), color));
            }
            let drawn = out.len();
            out.push(Shape {
                stroke: edge.map(|c| Stroke {
                    round: true,
                    ..Stroke::solid(c, 1.0)
                }),
                ..Shape::filled(Path::rect(frame), fill.fade(opacity))
            });
            effects::over(out, drawn, &legend.effects);
        }
        if let Some((line, from)) = &self.title {
            let color = legend
                .title_font
                .over(&style.fonts.legend_title)
                .paint(ink, style);
            write(
                out,
                line,
                Point::new(at.x + from.x, at.y + from.y),
                0.0,
                color,
            );
        }
        let high = self.high;
        for entry in &self.entries {
            let p = Point::new(at.x + entry.at.x, at.y + entry.at.y);
            // Beside the middle of a name with several lines.
            let middle = p.y - entry.line.middle();
            let area = Rect::new(p.x, middle - high / 2.0, entry.handle, high);
            draw_sample(&entry.sample, chart, all, area, self.size, out);
            let usual = || legend.font.over(&style.fonts.legend).paint(ink, style);
            let color = entry.color.map_or_else(usual, |c| style.color(c));
            let from = Point::new(p.x + entry.handle + self.beside, p.y);
            write(out, &entry.line, from, 0.0, color);
        }
    }

    /// The left top corner that a legend has in or about a rectangle.
    pub fn place(&self, legend: &Legend, r: Rect, size: f64) -> Point {
        let part = |a| match a {
            Align::Left => 0.0,
            Align::Center => 0.5,
            Align::Right => 1.0,
        };
        let corner = legend.inside.unwrap_or((Align::Right, Align::Left));
        let (across, down) = (part(corner.0), part(corner.1));
        let pad = 0.5 * size;
        if let Some([x, y]) = legend.anchor {
            return Point::new(
                r.x + x * r.w - across * self.w,
                r.bottom() - y * r.h - down * self.h,
            );
        }
        Point::new(
            r.x + pad + across * (r.w - self.w - 2.0 * pad),
            r.y + pad + down * (r.h - self.h - 2.0 * pad),
        )
    }
}

impl Block {
    /// The room that it needs left of the charts, above, right of and below them, if it does not lie on them.
    pub fn sides(&self, legend: &Legend, size: f64) -> [f64; 4] {
        let (wide, high) = (self.w + 1.3 * size, self.h + 0.9 * size);
        if let (Some(edge), None) = (legend.outside, legend.anchor) {
            let mut sides = [0.0; 4];
            sides[edge.index()] = if edge.is_upright() { wide } else { high };
            return sides;
        }
        match (legend.inside, legend.anchor) {
            (None, _) | (Some((Align::Center, Align::Left)), None) => [0.0, high, 0.0, 0.0],
            (Some((Align::Right, Align::Center)), None) => [0.0, 0.0, wide, 0.0],
            (Some((Align::Left, Align::Center)), None) => [wide, 0.0, 0.0, 0.0],
            (Some((Align::Center, Align::Right)), None) => [0.0, 0.0, 0.0, high],
            _ => [0.0; 4],
        }
    }

    /// Its left top corner about the charts of a figure: over them, or where `inside` and `anchor` put it.
    pub fn beside(&self, legend: &Legend, whole: Rect, size: f64) -> Point {
        let Some((across, down)) = legend.inside else {
            return Point::new(whole.x, whole.y);
        };
        let at = self.place(legend, whole, size);
        if legend.anchor.is_some() {
            return at;
        }
        // At the edge of the figure there is room around it already.
        let push = |a| match a {
            Align::Left => -0.5 * size,
            Align::Center => 0.0,
            Align::Right => 0.5 * size,
        };
        Point::new(at.x + push(across), at.y + push(down))
    }
}

/// The legend of chart `i`, and the names in it. Charts that lie over each other have one legend where theirs would be at the
/// same place: that of the first of them has all the names.
fn together(figure: &Figure, i: usize, above: bool) -> Option<(&Legend, Vec<(String, Sample)>)> {
    let base = figure.base(i);
    let wanted = |k: &usize| {
        let legend = figure.axes[*k].legend.as_ref();
        legend.is_some_and(|l| l.inside.is_none() == above)
    };
    let all: Vec<usize> = (0..figure.axes.len())
        .filter(|k| figure.base(*k) == base)
        .filter(wanted)
        .collect();
    let legend = |k: usize| figure.axes[k].legend.as_ref();
    let place = |k: usize| legend(k).map(|l| (l.inside, l.anchor));
    // Above there is one place for all, and it belongs to the chart at the bottom.
    let own = if above && i == base {
        *all.first()?
    } else {
        *all.iter().find(|k| **k == i)?
    };
    let alike = all.into_iter().filter(|k| place(*k) == place(own));
    let alike: Vec<usize> = alike.collect();
    if alike[0] != own || (above && i != base) {
        return None;
    }
    let names = alike.iter().flat_map(|&k| {
        let names = legend(k).map_or(Vec::new(), |l| of_axes(l, &figure.axes[k]));
        names.into_iter().map(move |(name, sample)| match sample {
            Sample::Artist(n) => (name, Sample::Of(k, n)),
            other => (name, other),
        })
    });
    Some((legend(own)?, names.collect()))
}

/// The legend above chart `i`.
pub fn of_above(figure: &Figure, i: usize) -> Option<&Legend> {
    together(figure, i, true).map(|t| t.0)
}

/// The names above chart `i`, if they stand there.
pub fn above(figure: &Figure, i: usize, style: &Style, width: f64) -> Option<Block> {
    let (legend, names) = together(figure, i, true)?;
    let ax = &figure.axes[i];
    Block::new(legend, names, ax, &figure.axes, style, Some(width))
}

/// The legend that is in chart `i` of this size or beside it, and where its left top corner is from that of the chart.
pub fn inside<'a>(
    figure: &'a Figure,
    i: usize,
    style: &Style,
    (w, h): (f64, f64),
) -> Option<(&'a Legend, Block, Point)> {
    let (legend, names) = together(figure, i, false)?;
    let block = Block::new(legend, names, &figure.axes[i], &figure.axes, style, None)?;
    let at = block.place(legend, Rect::new(0.0, 0.0, w, h), style.text_size);
    Some((legend, block, at))
}

/// A legend that a chart has besides its first one, and where its left top corner is from that of the chart.
pub fn alone(
    legend: &Legend,
    axes: &Axes,
    all: &[Axes],
    style: &Style,
    (w, h): (f64, f64),
) -> Option<(Block, Point)> {
    let block = Block::new(legend, of_axes(legend, axes), axes, all, style, None)?;
    let at = block.place(legend, Rect::new(0.0, 0.0, w, h), style.text_size);
    Some((block, at))
}

/// Room under a legend that stands above a chart, in sizes of its text.
pub const UNDER: f64 = 1.45 + 0.35 - text::CAP;
