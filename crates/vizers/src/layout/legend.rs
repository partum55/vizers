//! Where the names and samples of a legend go.

use super::draw::{Chart, write};
use crate::artists::{Artist, ink_on};
use crate::axes::{Align, Axes};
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
    /// Where its baseline begins, from the left top corner of the legend.
    at: Point,
}

/// A legend that knows how large it is.
pub struct Block {
    entries: Vec<Entry>,
    title: Option<(text::Line, Point)>,
    pub w: f64,
    pub h: f64,
    size: f64,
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

/// The names in the legend of a figure: those of all its charts.
pub fn of_figure(legend: &Legend, figure: &Figure) -> Vec<(String, Sample)> {
    let all = figure.axes.iter().enumerate();
    given(legend).unwrap_or_else(|| {
        all.flat_map(|(k, ax)| named(ax, |i| Sample::Of(k, i)))
            .collect()
    })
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
    }
    .map(|a| &**a)
}

impl Block {
    /// Names in rows that are no wider than `width`, or in columns if so many are asked for.
    pub fn new(
        legend: &Legend,
        mut names: Vec<(String, Sample)>,
        axes: &Axes,
        all: &[Axes],
        style: &Style,
        width: Option<f64>,
    ) -> Option<Self> {
        if legend.reversed {
            names.reverse();
        }
        let size = legend.font.points(style.text_size, style);
        let Spacing {
            rows,
            columns,
            sample,
            beside,
            around,
        } = legend.spacing;
        let pad = around.unwrap_or(if width.is_some() { 0.0 } else { 0.5 }) * size;
        let between = columns.unwrap_or(1.3) * size;
        let beside = beside.map_or(7.0, |b| b * size);
        let mut entries: Vec<Entry> = names
            .into_iter()
            .filter_map(|(label, of)| {
                let usual = artist(&of, axes, all)?.sample_width(size);
                Some(Entry {
                    line: legend.font.line(&label, size, Weight::Regular, style),
                    handle: sample.map_or(usual, |s| s * size),
                    sample: of,
                    at: Point::default(),
                })
            })
            .collect();
        if entries.is_empty() {
            return None;
        }
        let wide = |e: &Entry| e.handle + beside + e.line.width;
        let step = rows.map_or(1.45, |r| r + text::CAP + 0.1) * size;
        let title = (!legend.title.is_empty()).then(|| {
            legend
                .title_font
                .line(&legend.title, size, Weight::SemiBold, style)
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
        let framed = legend.inside.is_some() && !legend.bare;
        let ink = legend.fill.map_or(style.ink, |fill| ink_on(fill, style));
        if framed || legend.fill.is_some() || legend.edge.is_some() {
            // Lines under the names fade, so that both can be read.
            let fill = legend.fill.unwrap_or(style.paper);
            let opacity = legend
                .opacity
                .unwrap_or(if legend.fill.is_some() { 1.0 } else { 0.85 });
            out.push(Shape {
                stroke: legend.edge.map(|c| Stroke {
                    round: true,
                    ..Stroke::solid(c, 1.0)
                }),
                ..Shape::filled(
                    Path::rect(Rect::new(at.x, at.y, self.w, self.h)),
                    fill.fade(opacity),
                )
            });
        }
        if let Some((line, from)) = &self.title {
            let color = legend.title_font.paint(ink, style);
            write(
                out,
                line,
                Point::new(at.x + from.x, at.y + from.y),
                0.0,
                color,
            );
        }
        let high = text::CAP * self.size;
        for entry in &self.entries {
            let p = Point::new(at.x + entry.at.x, at.y + entry.at.y);
            // Beside the middle of a name with several lines.
            let middle = p.y - entry.line.middle();
            if let Some(artist) = artist(&entry.sample, chart.ax, all) {
                let area = Rect::new(p.x, middle - high / 2.0, entry.handle, high);
                artist.sample(chart, area, out);
            }
            let color = legend.font.paint(ink, style);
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

/// The names above a chart, if they stand there.
pub fn above(ax: &Axes, style: &Style, width: f64) -> Option<Block> {
    let legend = ax.legend.as_ref().filter(|l| l.inside.is_none())?;
    Block::new(legend, of_axes(legend, ax), ax, &[], style, Some(width))
}

/// The legend that is in a chart of this size or beside it, and where its left top corner is from that of the chart.
pub fn inside(ax: &Axes, style: &Style, (w, h): (f64, f64)) -> Option<(Block, Point)> {
    let legend = ax.legend.as_ref().filter(|l| l.inside.is_some())?;
    let block = Block::new(legend, of_axes(legend, ax), ax, &[], style, None)?;
    let at = block.place(legend, Rect::new(0.0, 0.0, w, h), style.text_size);
    Some((block, at))
}

/// Room under a legend that stands above a chart, in sizes of its text.
pub const UNDER: f64 = 1.45 + 0.35 - text::CAP;

/// The legends of figures that follow each other, and where they go: over the charts, or beside them where `inside` and
/// `anchor` put them beyond the figure's edge. What they need is taken from `area`, the same for all.
pub fn of_pages(
    pages: &[super::measure::Page],
    style: &Style,
    area: &mut Rect,
    take: impl Fn(&mut Rect, usize, f64),
) -> Vec<Option<(Block, Point)>> {
    let whole = *area;
    let blank = Axes::default();
    let blocks: Vec<Option<(&Legend, Block)>> = pages
        .iter()
        .map(|(figure, _)| {
            let legend = figure.legend.as_ref()?;
            let width = legend.inside.is_none().then_some(whole.w);
            let names = of_figure(legend, figure);
            let axes = figure.axes.first().unwrap_or(&blank);
            let block = Block::new(legend, names, axes, &figure.axes, style, width)?;
            Some((legend, block))
        })
        .collect();
    let size = style.text_size;
    let gap = 0.9 * size;
    // The side that the legend stands on, if it does not lie on the charts.
    let mut used = [0.0_f64; 4];
    for (legend, block) in blocks.iter().flatten() {
        match (legend.inside, legend.anchor) {
            (None, _) => used[1] = used[1].max(block.h + gap),
            (Some((Align::Right, Align::Center)), None) => {
                used[2] = used[2].max(block.w + 1.3 * size)
            }
            (Some((Align::Left, Align::Center)), None) => {
                used[0] = used[0].max(block.w + 1.3 * size)
            }
            (Some((Align::Center, Align::Left)), None) => used[1] = used[1].max(block.h + gap),
            (Some((Align::Center, Align::Right)), None) => used[3] = used[3].max(block.h + gap),
            _ => {}
        }
    }
    for (side, used) in used.into_iter().enumerate().filter(|(_, u)| *u > 0.0) {
        take(area, side, used);
    }
    let place = |block: Option<(&Legend, Block)>| {
        let (legend, block) = block?;
        let at = match legend.inside {
            None => Point::new(whole.x, whole.y),
            Some(_) => {
                let pad = 0.5 * size;
                let at = block.place(legend, whole, size);
                // At the edge of the figure there is room around it already.
                match (legend.inside, legend.anchor) {
                    (Some((across, down)), None) => {
                        let push = |a| match a {
                            Align::Left => -pad,
                            Align::Center => 0.0,
                            Align::Right => pad,
                        };
                        Point::new(at.x + push(across), at.y + push(down))
                    }
                    _ => at,
                }
            }
        };
        Some((block, at))
    };
    blocks.into_iter().map(place).collect()
}
