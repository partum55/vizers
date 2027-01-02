//! Every line and letter of a figure.

use std::cell::OnceCell;
use std::sync::Arc;

use rayon::prelude::*;

use super::bodies::Bodies;
use super::legend;
use super::limits::Limits;
use super::measure::{
    Head, Laid, Measure, PAD, Page, SIDE_GAP, TICK_GAP, arrange, bar_label, end_label, line_ends,
    page_rect, title_words, written,
};
use super::numbers::Tick;
use super::{around, polar};
use crate::artists::{self, Artist, BarPlace, Bars, Common, Edge, Line, Nest, Region, Text, Up};
use crate::axes::{Align, Axes, Inset, Site, Spine};
use crate::axis::Mark;
use crate::backend::Image;
use crate::color::{Color, Paint};
use crate::divider::{Anchored, Zoomed, part};
use crate::effects;
use crate::figure::{Figure, Pasted};
use crate::geom::{Path, Point, Rect, Step};
use crate::hatch::Hatch;
use crate::legend::Legend;
use crate::scene::{Clip, Picture, Scene, Shape, Stroke};
use crate::space::{Space, View};
use crate::style::{Look, Marker, Style};
use crate::text::{self, CAP, LINE, Weight};
use crate::transform::{Affine, Boxes, Route, Seat, Stage, Transform};

/// A chart at its place.
pub(super) fn seat<'a>(ax: &Axes, limits: &'a Limits, rect: Rect) -> Seat<'a> {
    Seat {
        limits,
        space: match ax.view {
            View::Polar(polar) => polar::space(polar, limits, rect),
            view => Space::new(view, rect),
        },
    }
}

/// Everything within the edge of the page.
fn within(figure: &Figure) -> Rect {
    let page = page_rect(figure);
    let pad = figure.spacing.edge.unwrap_or(PAD);
    Rect::new(
        pad,
        pad,
        (page.w - 2.0 * pad).max(1.0),
        (page.h - 2.0 * pad).max(1.0),
    )
}

/// Where all charts are. One with an aspect, which may not need all the width that it has, goes to the right if words in it
/// would begin before the page does.
pub(super) fn lay_out(pages: &[Page], style: &Style) -> Vec<Laid> {
    let Some((first, _)) = pages.first() else {
        return Vec::new();
    };
    let area = within(first);
    let mut all = arrange(pages, style, area);
    let most = pages.iter().map(|p| p.0.axes.len()).max().unwrap_or(0);
    for i in 0..most {
        let way = |((figure, limits), laid): (&Page, &Laid)| -> Option<f64> {
            let ax = figure.axes.get(i)?;
            let (rect, m) = &laid.charts[i];
            let words =
                |a: &(dyn Artist + 'static)| a.get::<Text>().is_some_and(|t| t.common.visible);
            if figure.base(i) != i || ax.anchor.is_some() || m.free <= 1.0 {
                return None;
            }
            let notes: Vec<usize> = (0..ax.artists.len())
                .filter(|&k| words(&*ax.artists[k]))
                .collect();
            if notes.is_empty() {
                return None;
            }
            let whole = Whole::new(figure, limits, laid, style);
            let chart = whole.chart(i);
            let first = (notes.into_iter())
                .filter_map(|k| chart.words_of(ax.artists[k].get::<Text>()?))
                .map(|set| set.bounds().x)
                .fold(f64::INFINITY, f64::min);
            // The title goes along, and has to end on the page as well.
            let titles = m.titles.iter().flat_map(|t| &t.1).map(|line| line.width);
            let spare = m.free - (titles.fold(0.0, f64::max) - rect.w).max(0.0);
            Some((area.x - first).min(spare)).filter(|by| *by > 0.0)
        };
        let Some(by) = pages.iter().zip(&all).filter_map(way).reduce(f64::max) else {
            continue;
        };
        for ((figure, _), laid) in pages.iter().zip(&mut all) {
            for (k, (rect, _)) in laid.charts.iter_mut().enumerate() {
                if figure.stands_in(k, i) {
                    rect.x += by;
                }
            }
        }
    }
    all
}

/// A figure that is laid out: what its charts know of each other.
pub(crate) struct Whole<'a> {
    figure: &'a Figure,
    limits: &'a [Limits],
    style: &'a Style,
    charts: &'a [(Rect, Measure)],
    stage: Stage<'a>,
    /// Those of the page itself, which goes from 0 to 1 both ways.
    plain: Limits,
    nothing: Measure,
}

impl<'a> Whole<'a> {
    fn new(figure: &'a Figure, limits: &'a [Limits], laid: &'a Laid, style: &'a Style) -> Self {
        let seats = figure.axes.iter().zip(limits).zip(&laid.charts);
        let charts = seats.map(|((ax, limits), (rect, _))| seat(ax, limits, *rect));
        let panel = |i: usize| {
            let head = laid.heads.iter().find(|h| h.panel == Some(i));
            let r = head.map_or(Rect::default(), |h| h.outer);
            Rect::new(r.x - PAD, r.y - PAD, r.w + 2.0 * PAD, r.h + 2.0 * PAD)
        };
        Self {
            figure,
            limits,
            style,
            charts: &laid.charts,
            stage: Stage {
                page: page_rect(figure),
                dpi: figure.dpi,
                charts: charts.collect(),
                bends: figure.axes.iter().map(Axes::bend).collect(),
                panels: (0..figure.panels.len()).map(panel).collect(),
                only: None,
            },
            plain: Limits::whole_page(),
            nothing: Measure::default(),
        }
    }

    fn chart<'b>(&'b self, number: usize) -> Chart<'b> {
        let seat = self.stage.charts[number];
        let bent = self.stage.bends[number].is_some();
        let route = || {
            let data = Transform::Data(None);
            self.stage.route_to_page(&data, Some(number), &|_, _| None)
        };
        Chart {
            bent,
            route: bent.then(route),
            edge: edge(self.figure, self.limits, number, seat.space.rect).map(Arc::new),
            ax: &self.figure.axes[number],
            number: Some(number),
            limits: &self.limits[number],
            rect: seat.space.rect,
            space: seat.space,
            m: &self.charts[number].1,
            ..self.sheet()
        }
    }

    /// The page as a chart, for what stands on it and in no other.
    fn sheet<'b>(&'b self) -> Chart<'b> {
        let page = self.stage.page;
        Chart {
            whole: self,
            ax: &self.figure.sheet,
            figure: self.figure,
            number: None,
            limits: &self.plain,
            style: self.style,
            rect: page,
            space: Space::new(View::Flat, page),
            page,
            m: &self.nothing,
            texts: OnceCell::new(),
            route: None,
            bent: false,
            edge: None,
            open: false,
        }
    }

    /// The box around words that are on the figure itself.
    pub(crate) fn box_of_text(&self, i: usize) -> Option<Rect> {
        let text = self.figure.texts.get(i)?;
        artists::set_on_figure(text, &self.sheet()).map(|set| set.inner())
    }

    /// The box around one of the numbers of an axis.
    pub(crate) fn box_of_number(&self, chart: usize, axis: usize, value: f64) -> Option<Rect> {
        if chart >= self.figure.axes.len() || axis > 1 {
            return None;
        }
        self.chart(chart).box_of_number(axis, value)
    }

    /// The box around an artist, by the numbers of its chart and its own. Around words it is without their frame.
    pub(crate) fn box_of(&self, chart: Option<usize>, artist: usize) -> Option<Rect> {
        let chart = match chart {
            Some(i) if i >= self.figure.axes.len() => return None,
            Some(i) => self.chart(i),
            None => self.sheet(),
        };
        let artist = chart.ax.artists.get(artist)?;
        if let Some(text) = artist.get::<Text>() {
            return chart.words_of(text).map(artists::Set::inner);
        }
        if let Some(nest) = artist.get::<Nest>() {
            return nest.bounds(&chart);
        }
        let mut marks = Marks::default();
        chart.draw_one(&**artist, &mut marks);
        let mut shapes: Vec<Shape> = marks.flat.into_iter().map(|m| m.1).collect();
        marks.bodies.into_shapes(&mut shapes);
        shapes
            .iter()
            .filter_map(Shape::bounds)
            .reduce(|a, b| a.union(&b))
    }
}

/// Asks something of a figure that is laid out.
pub(crate) fn ask<T>(
    figure: &Figure,
    limits: &[Limits],
    style: &Style,
    question: impl FnOnce(&Whole) -> T,
) -> Option<T> {
    let laid = lay_out(&[(figure, limits)], style).pop()?;
    Some(question(&Whole::new(figure, limits, &laid, style)))
}

impl Whole<'_> {
    /// Where points come to on their way through a transform, in pixels.
    pub(crate) fn follow(&self, transform: &Transform, points: &mut Vec<[f64; 2]>) {
        let boxes = |of: usize, i: usize| self.box_of(Some(of), i);
        self.stage.route(transform, None, &boxes).apply_all(points);
    }

    /// The same as one matrix, if it is the same everywhere.
    pub(crate) fn matrix(&self, transform: &Transform) -> Option<Affine> {
        let boxes = |of: usize, i: usize| self.box_of(Some(of), i);
        self.stage.route(transform, None, &boxes).affine()
    }
}

/// Where the data of each chart is.
pub fn places(figure: &Figure, limits: &[Limits], style: &Style) -> Vec<Rect> {
    let laid = lay_out(&[(figure, limits)], style).pop();
    laid.map_or(Vec::new(), |laid| laid.charts.iter().map(|c| c.0).collect())
}

/// Where the colour bar of artist `i` in a chart is.
pub fn bar_place(
    figure: &Figure,
    limits: &[Limits],
    style: &Style,
    chart: usize,
    i: usize,
) -> Option<Rect> {
    let laid = lay_out(&[(figure, limits)], style).pop()?;
    let (rect, m) = laid.charts.get(chart)?;
    let (_, area) = bar_rooms(*rect, m).into_iter().find(|b| b.0 == i)?;
    let colors = figure.axes.get(chart)?.colors_of(i, style)?;
    Some(colors.own()?.body(area))
}

/// The room of each bar that belongs to an artist of a chart, by the number of the artist, one further out than the other.
fn bar_rooms(rect: Rect, m: &Measure) -> Vec<(usize, Rect)> {
    let mut used = m.within;
    let rooms = m.bars.iter().map(|&(i, side, room)| {
        let used = &mut used[side.index()];
        let area = strip(rect, side, *used, room);
        *used += room + SIDE_GAP;
        (i, area)
    });
    rooms.collect()
}

/// What stands along an axis of a chart.
pub fn marks(
    figure: &Figure,
    limits: &[Limits],
    style: &Style,
    chart: usize,
    axis: usize,
) -> Vec<Mark> {
    let laid = lay_out(&[(figure, limits)], style).pop();
    let Some((_, m)) = laid.as_ref().and_then(|laid| laid.charts.get(chart)) else {
        return Vec::new();
    };
    let of = |ticks: &[Tick], minor: bool| -> Vec<Mark> {
        let one = |t: &Tick| {
            let lines = std::iter::once(&t.line).chain(&t.under);
            let words: Vec<&str> = lines.map(|l| l.text.as_str()).collect();
            Mark {
                value: t.value,
                words: words.join("\n"),
                minor,
            }
        };
        ticks.iter().map(one).collect()
    };
    let axis = axis.min(2);
    [of(&m.ticks[axis], false), of(&m.minor[axis], true)].concat()
}

/// Figures as shapes, within these limits. Where there are several they follow each other, and what does not change stands
/// still.
pub fn scenes(pages: &[Page], style: &Style) -> Vec<Scene> {
    let Some((first, _)) = pages.first() else {
        return Vec::new();
    };
    let page = page_rect(first);
    let laid = lay_out(pages, style);
    (pages, laid)
        .into_par_iter()
        .map(|((figure, limits), laid)| {
            let pictures = |over: bool| {
                let some = figure.pictures.iter().filter(move |p| p.over == over);
                some.map(|p| pasted(p, figure))
            };
            let mut shapes: Vec<Shape> = pictures(false).collect();
            let whole = Whole::new(figure, limits, &laid, style);
            let charts: Vec<Chart> = (0..figure.axes.len()).map(|i| whole.chart(i)).collect();
            for head in &laid.heads {
                draw_head(head, figure, &charts, style, &mut shapes);
            }
            let sheet = whole.sheet();
            sheet.on_page(|zorder| zorder < 0.0, &mut shapes);
            let mut order: Vec<&Chart> = charts.iter().collect();
            order.sort_by(|a, b| a.ax.zorder.total_cmp(&b.ax.zorder));
            for (i, chart) in order.iter().enumerate() {
                if chart.ax.hidden {
                    continue;
                }
                match chart.ax.place {
                    // It lies over another one on purpose.
                    _ if chart.ax.over.is_some() => {}
                    Site::Inset(Inset { of, .. }) | Site::Anchored(Anchored { of, .. }) => {
                        let marked = matches!(chart.ax.place, Site::Inset(i) if i.marked);
                        let under = charts.get(of);
                        // Beside a chart nothing is under it.
                        let covers = under.is_some_and(|c| c.rect.overlaps(&chart.rect));
                        if let Some(zoomed) = &chart.ax.zoomed {
                            if let Some(of) = charts.get(zoomed.of) {
                                chart.zoomed(zoomed, of, &mut shapes);
                            }
                        } else if marked || covers {
                            chart.over(under.filter(|_| marked), &mut shapes);
                        }
                    }
                    Site::At(_) | Site::Cell(_) => {
                        let mut others = order[..i].iter().filter(|c| !c.ax.hidden);
                        if others.any(|c| c.rect.overlaps(&chart.rect)) {
                            chart.over(None, &mut shapes);
                        }
                    }
                    Site::Divided(_) => {}
                }
                chart.draw(&mut shapes);
            }
            sheet.on_page(|zorder| zorder >= 0.0, &mut shapes);
            artists::on_figure(&figure.texts, &sheet, &mut shapes);
            shared_bars(figure, &charts, style, &mut shapes);
            shapes.extend(pictures(true));
            if let Some(sketch) = &style.sketch {
                shapes.iter_mut().for_each(|shape| sketch.draw(shape));
            }
            Scene {
                width: page.w,
                height: page.h,
                background: figure.face,
                paper: style.paper,
                shapes,
            }
        })
        .collect()
}

/// The room beside a rectangle that begins so far from it and is so wide.
fn strip(of: Rect, side: Edge, from: f64, wide: f64) -> Rect {
    match side {
        Edge::Left => Rect::new(of.x - from - wide, of.y, wide, of.h),
        Edge::Above => Rect::new(of.x, of.y - from - wide, of.w, wide),
        Edge::Right => Rect::new(of.right() + from, of.y, wide, of.h),
        Edge::Below => Rect::new(of.x, of.bottom() + from, of.w, wide),
    }
}

/// The bars that stand beside several charts, or in charts of their own.
fn shared_bars(figure: &Figure, charts: &[Chart], style: &Style, out: &mut Vec<Shape>) {
    for shared in &figure.bars {
        let Some(colors) = shared.colors(figure, style) else {
            continue;
        };
        match &shared.place {
            BarPlace::Inside(i) => {
                if let Some(chart) = charts.get(*i) {
                    colors.fill(&shared.dressed(figure), chart, chart.rect, out);
                }
            }
            BarPlace::Beside(all) => {
                let of: Vec<&Chart> = all.iter().filter_map(|i| charts.get(*i)).collect();
                let Some(first) = of.first() else { continue };
                // Around the charts, and around all that is written beside them.
                let around = |far: bool| {
                    let edge = |c: &&Chart| {
                        let (r, m) = (c.rect, if far { c.m.margin } else { [0.0; 4] });
                        [
                            r.x - m[0],
                            r.y - m[1],
                            -(r.right() + m[2]),
                            -(r.bottom() + m[3]),
                        ]
                    };
                    let least = |a: [f64; 4], b: [f64; 4]| [0, 1, 2, 3].map(|i| a[i].min(b[i]));
                    let [x, y, r, b] = of.iter().map(edge).fold([f64::INFINITY; 4], least);
                    Rect::new(x, y, -r - x, -b - y)
                };
                let (near, far) = (around(false), around(true));
                let side = shared.bar.side;
                let reach = [
                    near.x - far.x,
                    near.y - far.y,
                    far.right() - near.right(),
                    far.bottom() - near.bottom(),
                ][side.index()];
                let from = reach + SIDE_GAP + figure.room_before(shared, style);
                let room = colors.room(&shared.bar, style);
                colors.beside(&shared.bar, first, strip(near, side, from, room), out);
            }
        }
    }
}

/// A picture that has its pixels on the page.
fn pasted(picture: &Pasted, figure: &Figure) -> Shape {
    let point = 72.0 / figure.dpi;
    let image = &picture.image;
    let (w, h) = (
        f64::from(image.width) * point,
        f64::from(image.height) * point,
    );
    let bottom = page_rect(figure).h - picture.at[1] * point;
    let image = if picture.alpha < 1.0 {
        let mut faded = Image::clone(image);
        let (pixels, _) = faded.pixels.as_chunks_mut::<4>();
        for p in pixels {
            p[3] = (f64::from(p[3]) * picture.alpha.max(0.0)).round() as u8;
        }
        Arc::new(faded)
    } else {
        Arc::clone(image)
    };
    Shape::from(Picture {
        image,
        area: Rect::new(picture.at[0] * point, bottom - h, w, h),
        smooth: false,
        turned: None,
    })
}

/// What stands around the charts of a figure or a panel.
fn draw_head(head: &Head, figure: &Figure, charts: &[Chart], style: &Style, out: &mut Vec<Shape>) {
    let (size, outer, inner) = (style.text_size, head.outer, head.inner);
    if let Some(face) = head.face {
        let all = Rect::new(
            outer.x - PAD,
            outer.y - PAD,
            outer.w + 2.0 * PAD,
            outer.h + 2.0 * PAD,
        );
        out.push(Shape::filled(Path::rect(all), face));
    }
    let words = head.words(figure, style);
    let color = words.title_font.paint(style.ink, style);
    let drawn = out.len();
    write_lines(out, &head.title, outer, outer.y, words.title_align, color);
    effects::over(out, drawn, &words.title_font.effects);
    if let Some(label) = &head.labels[0] {
        let at = Point::new(
            inner.x + inner.w / 2.0,
            head.under - 0.25 * size - label.fall,
        );
        let color = words.label_fonts[0].paint(style.muted, style);
        let drawn = out.len();
        write(out, label, at, 0.5, color);
        effects::over(out, drawn, &words.label_fonts[0].effects);
    }
    if let Some(label) = &head.labels[1] {
        let at = Point::new(head.beside + label.rise, inner.y + inner.h / 2.0);
        let color = words.label_fonts[1].paint(style.muted, style);
        let drawn = out.len();
        write_turned(out, label, at, 0.5, color, 90.0);
        effects::over(out, drawn, &words.label_fonts[1].effects);
    }
    let first = figure
        .axes
        .iter()
        .position(|ax| figure.is_within(ax.panel, head.panel));
    if let (Some((block, at)), Some(legend), Some(i)) = (&head.legend, words.legend, first) {
        // Beside the charts there is nothing that it would have to cover.
        let bare = legend.bare || block.sides(legend, size) != [0.0; 4];
        let legend = Legend {
            bare,
            ..legend.clone()
        };
        block.draw(&legend, &charts[i], &figure.axes, *at, out);
    }
}

/// Puts a line of text with the fraction `align` of its width left of `at`.
pub(super) fn write(
    shapes: &mut Vec<Shape>,
    line: &text::Line,
    at: Point,
    align: f64,
    color: Color,
) {
    write_turned(shapes, line, at, align, color, 0.0);
}

/// The same, turned about `at` against the clock.
pub(super) fn write_turned(
    shapes: &mut Vec<Shape>,
    line: &text::Line,
    at: Point,
    align: f64,
    color: Color,
    degrees: f64,
) {
    let back = Point::new(-align * line.width, 0.0);
    let shape = line.shape(color);
    shapes.extend(shape.map(|s| s.moved(1.0, 0.0, back).moved(1.0, degrees, at)));
}

/// A little of the slide around words that stand on the data, to go behind them.
pub(super) fn halo(words: &Shape, style: &Style) -> Shape {
    Shape {
        fill: None,
        stroke: Some(Stroke {
            round: true,
            ..Stroke::solid(style.paper.fade(0.85), 3.0)
        }),
        text: None,
        ..words.clone()
    }
}

/// Writes lines over each other from `top`, at the left, in the middle or at the right of a rectangle. Gives where they end.
fn write_lines(
    shapes: &mut Vec<Shape>,
    lines: &[text::Line],
    r: Rect,
    top: f64,
    align: Align,
    color: Color,
) -> f64 {
    let (x, part) = match align {
        Align::Left => (r.x, 0.0),
        Align::Center => (r.x + r.w / 2.0, 0.5),
        Align::Right => (r.right(), 1.0),
    };
    let mut y = top;
    for line in lines {
        write(shapes, line, Point::new(x, y + line.rise), part, color);
        y += line.over() + LINE * line.size() + line.fall;
    }
    y
}

/// Moves values that stand too close to each other apart, and keeps them near their places.
fn spread(wanted: &[f64], gap: f64, lo: f64, hi: f64) -> Vec<f64> {
    let mut order: Vec<usize> = (0..wanted.len()).collect();
    order.sort_by(|&a, &b| wanted[a].total_cmp(&wanted[b]));
    let mut places = wanted.to_vec();
    // Groups of neighbours that touch, each around the mean of where its members want to be.
    let mut groups: Vec<(f64, usize)> = Vec::new();
    for &i in &order {
        let mut group = (wanted[i], 1);
        while let Some(&(middle, n)) = groups.last() {
            if group.0 - middle >= (n + group.1) as f64 / 2.0 * gap {
                break;
            }
            groups.pop();
            let all = n + group.1;
            group = (
                (middle * n as f64 + group.0 * group.1 as f64) / all as f64,
                all,
            );
        }
        groups.push(group);
    }
    let mut next = order.into_iter();
    for (middle, n) in groups {
        let half = (n - 1) as f64 / 2.0 * gap;
        let middle = middle.min(hi - half).max(lo + half);
        for k in 0..n {
            if let Some(i) = next.next() {
                places[i] = middle - half + k as f64 * gap;
            }
        }
    }
    places
}

/// A chart that has its place on the page: what an artist draws with.
pub struct Chart<'a> {
    pub(crate) whole: &'a Whole<'a>,
    pub(crate) ax: &'a Axes,
    pub(crate) figure: &'a Figure,
    /// Of this chart in the figure. The page itself has none.
    pub(crate) number: Option<usize>,
    pub limits: &'a Limits,
    pub style: &'a Style,
    /// Where the data is on the page.
    pub rect: Rect,
    pub space: Space,
    /// Whether its data goes through a function of the plane to its rectangle.
    bent: bool,
    /// The line around the chart where it is not the rectangle.
    pub(super) edge: Option<Arc<Path>>,
    /// The whole figure.
    pub page: Rect,
    pub(super) m: &'a Measure,
    /// Where the words of the artists are, by their numbers, from when they are first asked for.
    pub(super) texts: OnceCell<Vec<Option<artists::Set>>>,
    /// What happens to the numbers of the artist that is drawn, if they are not those of the data.
    route: Option<Route<'a>>,
    /// Whether that artist goes on beyond the chart.
    open: bool,
}

/// The line around chart `i` if it is not a rectangle.
fn edge(figure: &Figure, limits: &[Limits], i: usize, r: Rect) -> Option<Path> {
    let base = figure.base(i);
    let (ax, limits) = (&figure.axes[base], limits.get(base)?);
    let units: Vec<[f64; 2]> = if let Some(projection) = &ax.projection {
        let outline = projection.outline.as_ref()?;
        outline.iter().map(|p| projection.unit(*p)).collect()
    } else {
        let curves = ax.curves.as_ref()?;
        let outline = curves.outline(&curves.plane(limits))?;
        outline
            .iter()
            .map(|p| [0, 1].map(|i| limits.unit(i, p[i])))
            .collect()
    };
    let units = units
        .iter()
        .filter(|u| u[0].is_finite() && u[1].is_finite());
    let points = units.map(|u| Point::new(r.x + u[0] * r.w, r.bottom() - u[1] * r.h));
    Some(Path::polygon(&points.collect::<Vec<_>>()))
}

/// Where something is on the page, and the key to draw it by.
pub type Place = (Point, f64);

/// Shapes with the order to draw them in: what has the greater key is later, so it covers the rest. In space what is nearer
/// does, and [`face`](Self::face), [`line`](Self::line) and [`marker`](Self::marker) tell what is in front part by part.
#[derive(Debug, Default)]
pub struct Marks {
    flat: Vec<(f64, Shape)>,
    pub(super) bodies: Bodies,
}

impl Marks {
    /// The key is the one that [`Chart::place`] gives, or the `zorder` in a flat chart.
    pub fn push(&mut self, key: f64, shape: Shape) {
        if !shape.path.is_empty() || shape.picture.is_some() {
            self.flat.push((key, shape));
        }
    }

    /// The address that the last shape leads to, in a flat chart.
    pub fn link_last(&mut self, link: Option<Arc<str>>) {
        if let (Some(link), Some((_, shape))) = (link, self.flat.last_mut()) {
            shape.link = Some(link);
        }
    }
}

impl Marks {
    /// An area with a pattern on it and a line around it. What is not asked for is `None`.
    #[allow(clippy::too_many_arguments)]
    pub fn area(
        &mut self,
        key: f64,
        path: &Path,
        fill: Color,
        edge: Option<Stroke>,
        hatch: Option<&Hatch>,
        clip: Option<Clip>,
        chart: &Chart,
    ) {
        for shape in area(path, fill, edge, hatch, clip, chart) {
            self.push(key, shape);
        }
    }
}

/// An area, the pattern on it, and the line around both.
fn area(
    path: &Path,
    fill: Color,
    edge: Option<Stroke>,
    hatch: Option<&Hatch>,
    clip: Option<Clip>,
    chart: &Chart,
) -> Vec<Shape> {
    let ground = Shape {
        clip: clip.clone(),
        fill: Some(fill).filter(|c| c.a > 0),
        ..Shape::filled(path.clone(), fill)
    };
    let Some(hatch) = hatch else {
        return vec![Shape {
            stroke: edge,
            ..ground
        }];
    };
    // In the colour of the edge, as in matplotlib, or in one that can be seen on the area.
    let color = match &edge {
        Some(edge) => edge.color,
        None => artists::on(chart, fill).fade(f64::from(fill.a.max(130)) / 255.0),
    };
    let mut out = vec![ground];
    out.extend(hatch.shapes(path, color, clip.clone()));
    out.extend(edge.map(|edge| Shape {
        clip,
        ..Shape::stroked(path.clone(), edge)
    }));
    out
}

/// What was asked of the look of markers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MarkerStyle {
    /// Of the inside, if not that of the line.
    pub fill: Option<Paint>,
    /// Whether they are only outlines.
    pub hollow: bool,
    pub edge: Option<Paint>,
    /// In points.
    pub edge_width: Option<f64>,
}

/// The look of a marker.
#[derive(Clone, Debug)]
pub struct MarkerLook {
    pub path: Path,
    pub fill: Option<Color>,
    pub stroke: Option<Stroke>,
    /// The other half of one that has two, and what is in it.
    pub other: Option<(Path, Option<Color>)>,
}

impl MarkerLook {
    /// It at these places: one shape, or one for each half.
    pub fn at(&self, places: Vec<Point>) -> Vec<Shape> {
        let of = |path: &Path, fill: Option<Color>| Shape {
            path: path.clone(),
            at: places.clone(),
            fill,
            stroke: self.stroke.clone().filter(|s| s.width > 0.0),
            ..Shape::default()
        };
        let other = self.other.as_ref().map(|(path, fill)| of(path, *fill));
        std::iter::once(of(&self.path, self.fill))
            .chain(other)
            .collect()
    }
}

impl Chart<'_> {
    /// Makes room for this chart on what is under it, and shows which part of the chart `of` it is, if that is asked for.
    fn over(&self, of: Option<&Chart>, out: &mut Vec<Shape>) {
        if self.ax.see_through && of.is_none() {
            return;
        }
        let (r, m) = (self.rect, self.m.margin);
        let pad = 0.4 * self.style.text_size;
        let all = Rect::new(
            r.x - m[0] - pad,
            r.y - m[1] - pad,
            r.w + m[0] + m[2] + 2.0 * pad,
            r.h + m[1] + m[3] + 2.0 * pad,
        );
        let look = match &self.ax.place {
            Site::Inset(inset) => inset.look,
            _ => Spine::default(),
        };
        let color = look.color.map_or(self.style.muted, |c| self.style.color(c));
        let line = Stroke::solid(color, look.width.unwrap_or(1.0));
        let part = of.filter(|of| of.space.is_flat() && self.space.is_flat());
        let part = part.and_then(|of| {
            let [x, y, _] = self.limits.ends;
            let corner = |x, y| of.place([x, y, 0.0], 0.0).map(|p| p.0);
            Some(Rect::from_corners(corner(x.0, y.0)?, corner(x.1, y.1)?))
        });
        if let Some(part) = part {
            let mut lines = Path::rect(part);
            let corners = |r: Rect| {
                [
                    Point::new(r.x, r.y),
                    Point::new(r.right(), r.y),
                    Point::new(r.x, r.bottom()),
                    Point::new(r.right(), r.bottom()),
                ]
            };
            // Along the two sides that cross neither.
            let right = all.x + all.w / 2.0 > part.x + part.w / 2.0;
            let down = all.y + all.h / 2.0 > part.y + part.h / 2.0;
            let sides = if right == down { [1, 2] } else { [0, 3] };
            for i in sides {
                lines.extend(Path::segment(corners(part)[i], corners(all)[i]));
            }
            out.push(Shape::stroked(lines, line.clone()));
        }
        // What is under it fades, so that both can be read.
        let fade = if part.is_some() { 0.95 } else { 0.85 };
        out.push(Shape {
            stroke: part.is_some().then_some(line),
            ..Shape::filled(Path::rect(all), self.style.paper.fade(fade))
        });
    }

    /// Makes room for this chart on what is under it, and joins it to the part of the chart `of` that it shows.
    fn zoomed(&self, look: &Zoomed, of: &Chart, out: &mut Vec<Shape>) {
        let [x, y, _] = self.limits.ends;
        let corner = |x, y| of.place([x, y, 0.0], 0.0).map(|p| p.0);
        let (Some(a), Some(b)) = (corner(x.0, y.0), corner(x.1, y.1)) else {
            return;
        };
        let (shown, own) = (Rect::from_corners(a, b), self.rect);
        let line = Stroke {
            dash: look.dash.lengths(look.width),
            ..Stroke::solid(look.color.unwrap_or(self.style.muted), look.width)
        };
        let at = |r: Rect, (across, down): (Align, Align)| {
            Point::new(r.x + part(across) * r.w, r.y + part(down) * r.h)
        };
        let mut lines = Path::new();
        for corner in &look.corners {
            lines.extend(Path::segment(at(shown, *corner), at(own, *corner)));
        }
        let frame = Shape {
            fill: look.fill,
            ..Shape::stroked(Path::rect(shown), line.clone())
        };
        out.push(frame);
        out.push(Shape::stroked(lines, line.clone()));
        out.push(Shape {
            stroke: Some(line),
            ..Shape::filled(Path::rect(own), self.style.paper)
        });
    }

    fn draw(&self, out: &mut Vec<Shape>) {
        let mut marks = Marks::default();
        if let Some(face) = self.face() {
            let around = self.edge.as_ref().map(|e| (**e).clone());
            out.push(Shape::filled(
                around.unwrap_or_else(|| Path::rect(self.rect)),
                face,
            ));
        }
        if !self.ax.hide_axes {
            if !self.space.is_flat() {
                self.walls(out)
            } else if !self.ax.grid_over {
                self.grid(out)
            }
            self.edges(&mut marks);
        }
        let mut artists: Vec<_> = self
            .ax
            .artists
            .iter()
            .filter(|a| a.common().is_seen())
            .collect();
        if !self.space.is_flat() {
            // There depth decides, and this only where nothing is in front.
            artists.sort_by(|a, b| a.common().zorder.total_cmp(&b.common().zorder));
        }
        for artist in artists {
            marks.next_layer();
            self.draw_one(&**artist, &mut marks);
            if !self.space.is_flat() {
                for (key, shape) in std::mem::take(&mut marks.flat) {
                    marks.bodies.flat(key, shape);
                }
            }
        }
        if let Some((legend, block, at)) = self.legend_inside()
            && let (Some(key), true) = (legend.zorder, self.space.is_flat())
        {
            let mut shapes = Vec::new();
            block.draw(legend, self, &self.figure.axes, at, &mut shapes);
            marks.next_layer();
            shapes.into_iter().for_each(|shape| marks.push(key, shape));
        }
        marks.flat.sort_by(|a, b| a.0.total_cmp(&b.0));
        out.extend(marks.flat.into_iter().map(|m| m.1));
        marks.bodies.into_shapes(out);
        self.color_bars(out);
        if self.ax.grid_over && !self.ax.hide_axes && self.space.is_flat() {
            self.grid(out);
        }
        self.words(out);
    }

    /// The legend that is in the chart or beside it, and where its left top corner is.
    fn legend_inside(&self) -> Option<(&Legend, legend::Block, Point)> {
        let r = self.rect;
        let (legend, block, at) =
            legend::inside(self.figure, self.number?, self.style, (r.w, r.h))?;
        Some((legend, block, Point::new(r.x + at.x, r.y + at.y)))
    }

    /// What a transform does here, down to points of the page.
    pub(crate) fn route(&self, transform: &Transform, boxes: Boxes) -> Route<'_> {
        self.whole
            .stage
            .route_to_page(transform, self.number, boxes)
    }

    /// This chart as an artist with a transform sees it, or one that does not end with the chart.
    pub(crate) fn seen_by(&self, common: &Common, boxes: Boxes) -> Option<Chart<'_>> {
        let open = common.clipping.on == Some(false);
        if common.transform.is_none() && !open {
            return None;
        }
        Some(Chart {
            texts: OnceCell::new(),
            route: match &common.transform {
                Some(t) => Some(self.route(t, boxes)),
                None => self.route.clone(),
            },
            bent: self.bent && common.transform.is_none(),
            edge: self.edge.clone(),
            open,
            ..*self
        })
    }

    /// Pixels in an inch of the figure.
    pub(crate) fn dpi(&self) -> f64 {
        self.whole.stage.dpi
    }

    /// The box around another artist of the figure.
    pub(crate) fn box_of(&self, chart: usize, artist: usize) -> Option<Rect> {
        self.whole.box_of(Some(chart), artist)
    }

    /// The line around an area on the page.
    pub(crate) fn outline_of(&self, region: &Region) -> Path {
        let boxes = |of, i| self.box_of(of, i);
        self.route(&region.through, &boxes).path(&region.outline)
    }

    /// An artist through its transform, cut to what it was told to end at, and with its effects.
    fn draw_one(&self, artist: &dyn Artist, marks: &mut Marks) {
        let before = marks.flat.len();
        self.draw_cut(artist, marks);
        let plain = |(_, shape): &(f64, Shape)| artist.effects_on(shape).is_empty();
        if !marks.flat[before..].iter().all(plain) {
            let own = marks.flat.split_off(before);
            let all = own.into_iter().flat_map(|(key, shape)| {
                let layers = effects::layers(artist.effects_on(&shape), shape);
                layers.into_iter().map(move |layer| (key, layer))
            });
            marks.flat.extend(all);
        }
    }

    fn draw_cut(&self, artist: &dyn Artist, marks: &mut Marks) {
        let (common, boxes) = (artist.common(), |of, i| self.box_of(of, i));
        let before = marks.flat.len();
        match self
            .seen_by(common, &boxes)
            .filter(|_| !artist.places_itself())
        {
            Some(chart) => artist.draw(&chart, marks),
            None => artist.draw(self, marks),
        }
        if let Some(sketch) = &common.sketch {
            (marks.flat[before..].iter_mut()).for_each(|(_, shape)| sketch.draw(shape));
        }
        if let Some(link) = &common.link {
            for (_, shape) in &mut marks.flat[before..] {
                shape.link.get_or_insert_with(|| link.clone());
            }
        }
        if !common.id.is_empty() {
            let id: Arc<str> = common.id.as_str().into();
            for (_, shape) in &mut marks.flat[before..] {
                shape.id = Some(id.clone());
            }
        }
        let clipping = &common.clipping;
        if clipping.within.is_none() && clipping.inside.is_none() || clipping.on == Some(false) {
            return;
        }
        let region = |region: &Region| Clip::Path(Arc::new(self.outline_of(region)));
        let (within, inside) = (clipping.within.as_ref(), clipping.inside.as_ref());
        let (within, inside) = (within.map(region), inside.map(region));
        for (_, shape) in &mut marks.flat[before..] {
            let first = within.clone().or(shape.clip.take());
            shape.clip = match (first, inside.clone()) {
                (Some(a), Some(b)) => Some(Clip::Both(Box::new(a), Box::new(b))),
                (a, b) => a.or(b),
            };
        }
    }

    /// Another chart of the figure.
    pub(super) fn beside(&self, number: usize) -> Option<Chart<'_>> {
        (number < self.figure.axes.len()).then(|| self.whole.chart(number))
    }

    /// Artists on a sheet whose zero is that of the page and whose `y` goes up, drawn in their order.
    pub(crate) fn on_sheet(&self, artists: &[usize]) -> Vec<Shape> {
        self.hosted(artists, Affine::SAME.scale(1.0, -1.0).into())
    }

    /// The same artists in the numbers of a transform, where that takes them.
    pub(crate) fn on_sheet_through(&self, way: &Transform, artists: &[usize]) -> Vec<Shape> {
        let boxes = |of, i| self.box_of(of, i);
        self.hosted(artists, self.route(way, &boxes))
    }

    fn hosted(&self, artists: &[usize], route: Route) -> Vec<Shape> {
        let sheet = Chart {
            texts: OnceCell::new(),
            route: Some(route),
            open: true,
            edge: None,
            space: Space::new(View::Flat, self.rect),
            ..*self
        };
        let all = artists.iter().filter_map(|i| self.ax.artists.get(*i));
        let mut shown: Vec<&Box<dyn Artist>> = all.filter(|a| a.common().visible).collect();
        shown.sort_by(|a, b| a.common().zorder.total_cmp(&b.common().zorder));
        let mut out = Vec::new();
        for artist in shown {
            if let Some(text) = artist.get::<Text>() {
                let set = artists::set_in(text, &sheet);
                out.extend(set.into_iter().flat_map(|s| text.shapes(&s, self)));
                continue;
            }
            let mut marks = Marks::default();
            sheet.draw_one(&**artist, &mut marks);
            marks.flat.sort_by(|a, b| a.0.total_cmp(&b.0));
            out.extend(marks.flat.into_iter().map(|m| m.1));
        }
        out
    }

    /// Where a transform puts the square between 0 and 1 on the page.
    pub(crate) fn rect_of(&self, way: &Transform) -> Option<Rect> {
        let boxes = |of, i| self.box_of(of, i);
        let route = self.route(way, &boxes);
        let [a, b] = [[0.0; 2], [1.0; 2]].map(|p| route.apply(p));
        let all = [a, b].concat();
        (all.iter().all(|v| v.is_finite())).then(|| Rect::from_corners(a.into(), b.into()))
    }

    /// What is on the page and in no chart, those of them that are this far up.
    fn on_page(&self, which: impl Fn(f64) -> bool, out: &mut Vec<Shape>) {
        let mut marks = Marks::default();
        let shown = self.ax.artists.iter().filter(|a| a.common().is_seen());
        for artist in shown.filter(|a| which(a.common().zorder)) {
            self.draw_one(&**artist, &mut marks);
        }
        marks.flat.sort_by(|a, b| a.0.total_cmp(&b.0));
        out.extend(marks.flat.into_iter().map(|m| m.1));
    }

    /// The colour behind the data, if there is one.
    fn face(&self) -> Option<Color> {
        let usual = || {
            self.style
                .face
                .filter(|_| self.space.is_flat() && !self.ax.hide_axes)
        };
        (!self.ax.see_through)
            .then(|| self.ax.face.or_else(usual))
            .flatten()
    }

    /// The colour that the data is seen on.
    pub(crate) fn behind(&self) -> Color {
        self.face()
            .filter(|c| c.a == 255)
            .unwrap_or(self.style.paper)
    }

    /// Where words that are one of the artists are.
    pub(crate) fn words_of(&self, text: &Text) -> Option<&artists::Set> {
        let all = &self.ax.artists;
        let i = all
            .iter()
            .position(|a| a.get::<Text>().is_some_and(|t| std::ptr::eq(t, text)))?;
        let places = self.texts.get_or_init(|| artists::places(self, all));
        places.get(i)?.as_ref()
    }

    /// Where the room under the chart ends.
    pub(crate) fn bottom(&self) -> f64 {
        self.rect.bottom() + self.m.margin[3]
    }

    /// Whether something covers the whole chart.
    fn covered(&self) -> bool {
        let mut shown = self.ax.artists.iter().filter(|a| a.common().is_seen());
        shown.any(|a| a.covers())
    }

    /// The bars that belong to artists of this chart.
    fn color_bars(&self, out: &mut Vec<Shape>) {
        for (i, area) in bar_rooms(self.rect, self.m) {
            let colors = self.ax.colors_of(i, self.style);
            if let Some((colors, bar)) = colors.as_ref().and_then(|c| Some((c, c.own()?))) {
                colors.beside(bar, self, area, out);
            }
        }
    }

    /// Where a point of the data is, and the key to draw it by. `None` for what is not finite.
    pub fn place(&self, v: [f64; 3], zorder: f64) -> Option<Place> {
        if let Some(route) = &self.route {
            let [x, y] = route.apply([v[0], v[1]]);
            // In space it is a sign on the glass, and in front of everything.
            let key = if self.space.is_flat() {
                zorder
            } else {
                f64::MAX / 4.0
            };
            return (x.is_finite() && y.is_finite()).then(|| (Point::new(x, y), key));
        }
        let placed = self.space.place(self.unit(v)?);
        let key = if self.space.is_flat() {
            zorder
        } else {
            -placed.depth
        };
        Some((placed.point, key))
    }

    /// The outline of something with these corners in the data. Around a polar chart a side along which `y` stays the same is a
    /// part of a circle.
    pub fn outline(&self, corners: &[[f64; 2]]) -> Option<Path> {
        if let Some(route) = &self.route {
            let corners: Vec<Point> = corners.iter().map(|c| Point::new(c[0], c[1])).collect();
            let path = route.path(&Path::polygon(&corners));
            return path.is_finite().then_some(path);
        }
        let units: Option<Vec<[f64; 3]>> = corners
            .iter()
            .map(|c| self.unit([c[0], c[1], 0.0]))
            .collect();
        let mut units = units?;
        let Some(disc) = self.space.disc else {
            let points: Vec<Point> = units.iter().map(|u| self.space.place(*u).point).collect();
            return Some(Path::polygon(&points));
        };
        // From the first on, without a jump where the circle begins again.
        for i in 1..units.len() {
            units[i][0] = units[0][0] + self.limits.apart(0, corners[0][0], corners[i][0]);
        }
        let mut path = Path::new();
        for (i, a) in units.iter().enumerate() {
            let b = units[(i + 1) % units.len()];
            let side = if (a[1] - b[1]).abs() < 1e-9 && (a[0] - b[0]).abs() > 1e-9 {
                // No nearer than the middle.
                disc.arc(a[0], b[0], a[1].max(-disc.hole / (1.0 - disc.hole)))
            } else {
                Path::segment(self.space.place(*a).point, self.space.place(b).point)
            };
            path.join(side);
        }
        path.0.push(Step::Close);
        Some(path)
    }

    /// Whether straight lines among the numbers are bent on the page, as around a polar chart and on a map of the earth.
    pub fn is_bent(&self) -> bool {
        self.space.is_round() || self.bent
    }

    /// Whether a line between two points of the data is not straight here either, as on a map of the earth.
    pub(crate) fn bends_lines(&self) -> bool {
        let bent = self.route.as_ref().is_some_and(|r| r.affine().is_none());
        self.ax.projection.is_some() && bent
    }

    /// Points with others between them, so that a line through them bends as the chart does.
    pub(crate) fn along(&self, x: &[f64], y: &[f64]) -> Vec<Option<Place>> {
        const STEP: f64 = 6.0;
        let at = |i: usize| self.place([x[i], y[i], 0.0], 0.0).map(|p| p.0);
        let mut all = Vec::with_capacity(x.len());
        for i in 0..x.len() {
            all.push([x[i], y[i]]);
            let (Some(a), Some(b)) = (at(i), (i + 1 < x.len()).then(|| at(i + 1)).flatten()) else {
                continue;
            };
            let parts = ((b.x - a.x).hypot(b.y - a.y) / STEP).clamp(1.0, 100.0) as usize;
            for k in 1..parts {
                let t = k as f64 / parts as f64;
                all.push([x[i] + t * (x[i + 1] - x[i]), y[i] + t * (y[i + 1] - y[i])]);
            }
        }
        let place = |p: [f64; 2]| self.place([p[0], p[1], 0.0], 0.0);
        all.into_iter().map(place).collect()
    }

    /// The line where `axis` has this value, from one part of the other axis to another.
    pub(crate) fn line_across(&self, axis: usize, value: f64, [from, to]: [f64; 2]) -> Path {
        let at = |i: u32| {
            let along = self
                .limits
                .value(1 - axis, from + (to - from) * f64::from(i) / 120.0);
            let p = if axis == 0 {
                [value, along, 0.0]
            } else {
                [along, value, 0.0]
            };
            self.place(p, 0.0).map(|p| p.0)
        };
        let points: Vec<Option<Point>> = (0..=120).map(at).collect();
        let mut path = Path::new();
        for run in points.split(Option::is_none) {
            path.line_through(&run.iter().flatten().copied().collect::<Vec<_>>());
        }
        path
    }

    /// What to clip a shape to that goes beyond the chart.
    pub(crate) fn whole_clip(&self) -> Clip {
        match (&self.space.disc, &self.edge) {
            (Some(disc), _) => Clip::Path(Arc::new(disc.outline())),
            (_, Some(edge)) => Clip::Path(Arc::clone(edge)),
            _ => Clip::Rect(self.rect),
        }
    }

    fn grid(&self, out: &mut Vec<Shape>) {
        if let Some(curves) = &self.ax.curves {
            return self.curves(curves, out);
        }
        if let Some(projection) = &self.ax.projection {
            return self.meridians(projection, self.covered(), out);
        }
        let r = self.rect;
        // Lines across help to read heights. Lines up are for points, where both coordinates matter.
        let points = self.ax.artists.iter().any(|a| a.wants_full_grid());
        let sideways = self.ax.is_sideways();
        if let Some(disc) = self.space.disc {
            return self.rings(&disc, self.covered(), out);
        }
        // One grid is enough for charts that lie over each other.
        let free = !self.covered() && self.ax.over.is_none();
        let usual = match self.style.grid_axes {
            Some(axes) => axes.map(|wanted| free && wanted),
            None => [free && (points || sideways), free && (points || !sideways)],
        };
        let wanted = [
            self.ax.x.grid.unwrap_or(usual[0]),
            self.ax.y.grid.unwrap_or(usual[1]),
        ];
        for i in 0..2 {
            let axis = self.ax.axis(i);
            // A style without a grid still has a colour for one that is asked for.
            let forced = axis.grid == Some(true) || axis.minor_grid;
            let faint = forced.then(|| self.style.muted.fade(0.2));
            let Some(color) = self.style.grid.or(faint) else {
                continue;
            };
            let [look, small] = &axis.grid_look;
            let rows = [
                (&self.m.minor[i], axis.minor_grid, 0.5, small),
                (&self.m.ticks[i], wanted[i], 1.0, look),
            ];
            for (ticks, wanted, thick, look) in rows {
                let mut path = Path::new();
                for t in ticks.iter().filter(|_| wanted) {
                    path.extend(if i == 0 {
                        let x = r.x + t.unit * r.w;
                        Path::segment(Point::new(x, r.y), Point::new(x, r.bottom()))
                    } else {
                        let y = r.bottom() - t.unit * r.h;
                        Path::segment(Point::new(r.x, y), Point::new(r.right(), y))
                    });
                }
                look.draw(out, path, None, self.style, (color, thick));
            }
        }
    }

    /// The lines around the chart and the short marks on them.
    fn edges(&self, marks: &mut Marks) {
        if !self.space.is_flat() {
            return;
        }
        if let Some(disc) = &self.space.disc {
            if let Some(rim) = self.rim(disc, self.covered()) {
                marks.push(1.5, rim);
            }
            return;
        }
        if let Some(projection) = &self.ax.projection {
            if let Some(around) = self.around(projection, self.covered()) {
                marks.push(1.5, around);
            }
            return;
        }
        if self.ax.rails.is_some() {
            for (key, shape) in self.rails(self.covered()) {
                marks.push(key, shape);
            }
            return;
        }
        let mut short = Vec::new();
        self.tick_marks(&mut short);
        for shape in short {
            marks.push(1.5, shape);
        }
        for (key, shape) in self.frame(self.covered()) {
            marks.push(key, shape);
        }
    }

    /// The three walls behind the data of a 3D chart, with their grid and numbers.
    fn walls(&self, out: &mut Vec<Shape>) {
        let back = self.space.back_walls();
        let at = |unit: [f64; 3]| self.space.place(unit).point;
        // A line along one axis, at a place on the two others.
        let along = |axis: usize, mut from: [f64; 3]| {
            from[axis] = 0.0;
            let mut to = from;
            to[axis] = 1.0;
            Path::segment(at(from), at(to))
        };
        let forced = [0, 1, 2].map(|i| self.ax.axis(i).grid == Some(true));
        let faint = self.style.muted.fade(0.2);
        for i in 0..3 {
            let wanted = self.ax.axis(i).grid.unwrap_or(true);
            let Some(color) = self.style.grid.or(forced[i].then_some(faint)) else {
                continue;
            };
            let mut path = Path::new();
            for t in self.m.ticks[i].iter().filter(|_| wanted) {
                // Across the two walls that this axis lies in.
                for wall in [(i + 1) % 3, (i + 2) % 3] {
                    let mut from = back;
                    from[i] = t.unit;
                    path.extend(along(3 - i - wall, from));
                }
            }
            let look = &self.ax.axis(i).grid_look[0];
            look.draw(out, path, None, self.style, (color, 1.0));
        }
        // Where the walls meet, and around the floor.
        let mut corners = Path::new();
        for i in 0..3 {
            corners.extend(along(i, back));
        }
        corners.extend(along(0, [0.0, 1.0 - back[1], back[2]]));
        corners.extend(along(1, [1.0 - back[0], 0.0, back[2]]));
        out.push(Shape::stroked(
            corners,
            Stroke::solid(self.style.grid.unwrap_or(faint), 1.0),
        ));

        let size = self.style.text_size;
        for word in around::words(&self.space, &self.m.ticks, &self.m.label, size) {
            // From the middle of the capitals to the line that they stand on.
            let (sin, cos) = word.turn.to_radians().sin_cos();
            let half = CAP * size / 2.0;
            let base = Point::new(word.middle.x + half * sin, word.middle.y + half * cos);
            write_turned(out, word.line, base, 0.5, self.style.muted, word.turn);
        }
    }

    /// The look that it has from the cycle.
    pub fn look(&self, common: &Common) -> Look {
        self.ax.look(self.style, common.series)
    }

    /// The colour of lines and points: the one that was asked for, or that of the series.
    pub fn color(&self, paint: Option<Paint>, common: &Common) -> Color {
        let color = paint.map_or_else(|| self.look(common).color, |p| self.style.color(p));
        color.fade(common.alpha)
    }

    /// The colour of areas, such as bars.
    pub fn area_color(&self, paint: Option<Paint>, common: &Common) -> Color {
        let color = paint.map_or_else(|| self.look(common).area, |p| self.style.area_color(p));
        color.fade(common.alpha)
    }

    /// Whether a point is inside the limits of a flat chart. In space, ask [`holds`](Self::holds).
    pub fn shown(&self, x: f64, y: f64) -> bool {
        if self.open || !self.space.is_flat() {
            return true;
        }
        if self.route.is_some() {
            let place = self.place([x, y, 0.0], 0.0);
            return place.is_some_and(|(p, _)| self.is_inside(p));
        }
        self.limits.holds(0, x) && self.limits.holds(1, y)
    }

    /// Whether a point of the page is in the chart.
    pub(crate) fn is_inside(&self, p: Point) -> bool {
        const NEAR: f64 = 1e-6;
        let r = self.rect;
        match &self.space.disc {
            Some(d) => (p.x - d.center.x).hypot(p.y - d.center.y) <= d.radius + NEAR,
            None => {
                (r.x - NEAR..=r.right() + NEAR).contains(&p.x)
                    && (r.y - NEAR..=r.bottom() + NEAR).contains(&p.y)
            }
        }
    }

    /// What the transform of the artist does, if it has one and that is the same everywhere.
    pub(crate) fn turned(&self) -> Option<Affine> {
        self.route.as_ref()?.affine()
    }

    /// Whether the numbers of the artist are not those of the data.
    pub(crate) fn is_moved(&self) -> bool {
        self.route.is_some()
    }

    /// What to clip a shape through these points to: nothing, unless some are beyond the limits. So a line at the edge keeps
    /// its full width.
    pub fn clip(&self, mut points: impl Iterator<Item = [f64; 2]>) -> Option<Clip> {
        let out = |p: [f64; 2]| p[0].is_finite() && p[1].is_finite() && !self.shown(p[0], p[1]);
        // What is within the limits can still be beyond a line around the chart that the limits know nothing of.
        let round = self.edge.is_some() && !self.ax.projection.is_some();
        (round || points.any(out)).then(|| self.whole_clip())
    }

    /// The same for a shape that is on the page already.
    pub(crate) fn clip_page(&self, path: &Path) -> Option<Clip> {
        let r = self.rect;
        let inside = |b: Rect| {
            b.x >= r.x && b.y >= r.y && b.right() <= r.right() && b.bottom() <= r.bottom()
        };
        let straight = self.space.disc.is_none() && self.edge.is_none();
        let whole = self.open || straight && path.reach().is_some_and(inside);
        (!whole).then(|| self.whole_clip())
    }

    /// A marker with a thin edge in the colour of the slide, which parts it from its neighbours.
    pub fn marker(&self, marker: &Marker, size: f64, color: Color) -> MarkerLook {
        let path = marker.path(size);
        if marker.is_lines() {
            return MarkerLook {
                path,
                fill: None,
                stroke: Some(marker.stroke(color, 1.6)),
                other: None,
            };
        }
        let behind = self.behind().fade(f64::from(color.a) / 255.0);
        let (words, other) = match marker {
            Marker::Own(sign) => (sign.is_words(), sign.other(size)),
            _ => (false, None),
        };
        MarkerLook {
            path,
            fill: Some(color),
            stroke: (!words).then(|| marker.stroke(behind, self.style.halo)),
            other: other.map(|path| (path, None)),
        }
    }

    /// A marker as it was asked for.
    pub fn marker_as(
        &self,
        as_asked: &MarkerStyle,
        marker: &Marker,
        size: f64,
        color: Color,
    ) -> MarkerLook {
        let mut look = self.marker(marker, size, color);
        let paint = |paint: Paint| {
            let alpha = f64::from(color.a) / 255.0;
            match paint {
                Paint::Fixed(color) => color,
                Paint::Cycle(i) => self.style.look(i).color,
            }
            .fade(alpha)
        };
        let width = as_asked.edge_width;
        if marker.is_lines() {
            let color = as_asked.edge.map_or(color, paint);
            look.stroke = Some(marker.stroke(color, width.unwrap_or(1.6)));
            return look;
        }
        if let Some(fill) = as_asked.fill {
            look.fill = Some(paint(fill));
        }
        if as_asked.hollow {
            look.fill = None;
        }
        // An edge of its own if one was asked for, or where the inside alone would not be seen in the colour of the series.
        let hidden = look.fill.is_none_or(|c| c.a == 0) || as_asked.fill.is_some();
        if as_asked.edge.is_some() || width.is_some() || hidden {
            let color = as_asked.edge.map_or(color, paint);
            look.stroke = Some(marker.stroke(color, width.unwrap_or(1.2)));
        }
        look
    }

    /// Markers at many places, as [`place`](Self::place) gives them.
    pub fn markers(&self, look: &MarkerLook, places: Vec<Place>, marks: &mut Marks) {
        if !self.space.is_flat() {
            places.into_iter().for_each(|p| marks.marker(p, look));
        } else if let Some(&(_, key)) = places.first() {
            for shape in look.at(places.into_iter().map(|p| p.0).collect()) {
                marks.push(key, shape);
            }
        }
    }

    /// A line of text in the size of the labels, with the fraction `align` of its width left of `at`, which is on the
    /// baseline. `bold` is for values, and the colour of titles.
    pub fn label(&self, words: &str, at: Point, align: f64, bold: bool) -> Option<Shape> {
        let weight = if bold {
            Weight::SemiBold
        } else {
            Weight::Regular
        };
        let mut out = Vec::new();
        let color = if bold {
            self.style.ink
        } else {
            self.style.muted
        };
        write(
            &mut out,
            &text::line(words, self.style.text_size, self.style.cut(weight)),
            at,
            align,
            color,
        );
        out.pop()
    }

    /// A sample of an area for a legend: a square, or something wider if there is a pattern on it.
    pub(crate) fn sample_area(
        &self,
        r: Rect,
        fill: Color,
        edge: Option<Stroke>,
        hatch: Option<&Hatch>,
        out: &mut Vec<Shape>,
    ) {
        let side = r.h.min(r.w);
        let square = Rect::new(r.x + (r.w - side) / 2.0, r.y, side, r.h);
        let path = Path::rect(if hatch.is_some() { r } else { square });
        out.extend(area(&path, fill, edge, hatch, None, self));
    }

    /// Everything that is written in a chart, and above it.
    fn words(&self, out: &mut Vec<Shape>) {
        let (r, m, style) = (self.rect, self.m, self.style);
        match (self.space.disc, self.ax.view) {
            (Some(disc), View::Polar(polar)) => {
                if !self.ax.hide_axes {
                    self.words_around(&disc, polar, out);
                }
            }
            (_, View::Flat) => match &self.ax.projection {
                Some(projection) if !self.ax.hide_axes => {
                    self.degrees(projection, out);
                }
                _ if self.ax.is_plain() => self.axis_words(out),
                _ => {}
            },
            _ => {}
        }

        for (title, lines, room) in &m.titles {
            let top = m.title_top + m.title_high - room;
            if title.look.panel.is_none() {
                let color = title.font.paint(style.ink, style);
                let x = title.look.x.map_or(r, |x| {
                    let part = match title.align {
                        Align::Left => 0.0,
                        Align::Center => 0.5,
                        Align::Right => 1.0,
                    };
                    Rect::new(r.x + (x - part) * r.w, r.y, r.w, r.h)
                });
                let drawn = out.len();
                write_lines(out, lines, x, top, title.align, color);
                effects::over(out, drawn, &title.font.effects);
                continue;
            }
            let (mut text, gap) = title_words(title, r.w, style);
            text.up = Some(Up::Bottom);
            out.extend(text.standing(self, top + room - gap - r.y));
        }
        for title in &m.placed {
            let (text, gap) = title_words(title, r.w, style);
            out.extend(text.standing(self, -gap));
        }
        let all = &self.figure.axes;
        if let (Some(block), Some(legend)) = (
            &m.legend,
            self.number.and_then(|i| legend::of_above(self.figure, i)),
        ) {
            // Next to the chart, under the title.
            let at = Point::new(r.x, r.y - m.margin[1] + m.title_high);
            block.draw(legend, self, all, at, out);
        }
        let over = |found: &(&Legend, _, _)| found.0.zorder.is_none() || !self.space.is_flat();
        if let Some((legend, block, at)) = self.legend_inside().filter(over) {
            block.draw(legend, self, all, at, out);
        }
        for legend in &self.ax.more_legends {
            if let Some((block, at)) = legend::alone(legend, self.ax, all, style, (r.w, r.h)) {
                block.draw(legend, self, all, Point::new(r.x + at.x, r.y + at.y), out);
            }
        }
    }

    pub(super) fn values_at_lines(&self, out: &mut Vec<Shape>) {
        let (r, size) = (self.rect, self.style.text_size);
        let mut ends = Vec::new();
        for artist in self.ax.artists.iter().filter(|a| a.common().is_seen()) {
            let Some(line) = artist.get::<Line>() else {
                continue;
            };
            let Some([first, last]) = line_ends(line, self.limits) else {
                continue;
            };
            let at = |p: (f64, f64)| self.place([p.0, p.1, 0.0], 0.0).map(|p| p.0);
            if let (Some(a), Some(b)) = (at(first), at(last)) {
                ends.push((line, first.1, a, last.1, b));
            }
        }
        let (gap, lo, hi) = (1.15 * size, r.y, r.bottom() - 0.3 * size);
        let starts = spread(&ends.iter().map(|e| e.2.y).collect::<Vec<_>>(), gap, lo, hi);
        let stops = spread(&ends.iter().map(|e| e.4.y).collect::<Vec<_>>(), gap, lo, hi);
        for (i, (line, first, a, last, b)) in ends.into_iter().enumerate() {
            let color = self.color(line.color, &line.common);
            out.push(Shape {
                at: vec![b],
                stroke: Some(Stroke::solid(self.style.paper, 1.5)),
                ..Shape::filled(Path::circle(4.0), color)
            });
            let label = end_label(line, last, self.ax, self.limits, self.style, size);
            write(
                out,
                &label,
                Point::new(b.x + 0.8 * size, stops[i] + CAP * size / 2.0),
                0.0,
                self.style.ink,
            );
            let start = text::line(
                &written(first, self.ax, self.limits, 1),
                size,
                self.style.cut(Weight::Regular),
            );
            write(
                out,
                &start,
                Point::new(a.x - TICK_GAP, starts[i] + CAP * size / 2.0),
                1.0,
                self.style.muted,
            );
        }
    }

    pub(super) fn values_at_bars(&self, out: &mut Vec<Shape>) {
        let size = self.style.text_size;
        for artist in self.ax.artists.iter().filter(|a| a.common().is_seen()) {
            let Some(bars) = artist.get::<Bars>().filter(|b| b.labels.is_empty()) else {
                continue;
            };
            let scale = self.limits.scale(usize::from(bars.sideways));
            for (i, rect) in bars.rects(self.style, scale).into_iter().enumerate() {
                let [left, right, bottom, top] = rect;
                let label = bar_label(bars, i, self.ax, self.limits, self.style, size);
                if bars.sideways {
                    if let Some((p, _)) = self.place([right, (bottom + top) / 2.0, 0.0], 0.0) {
                        let at = Point::new(p.x + 0.45 * size, p.y + CAP * size / 2.0);
                        write(out, &label, at, 0.0, self.style.ink);
                    }
                    continue;
                }
                let Some((p, _)) = self.place([(left + right) / 2.0, top, 0.0], 0.0) else {
                    continue;
                };
                let y = if bars.height[i] < 0.0 {
                    p.y + 0.35 * size + CAP * size
                } else {
                    p.y - 0.35 * size
                };
                write(out, &label, Point::new(p.x, y), 0.5, self.style.ink);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_that_touch_are_spread() {
        assert_eq!(spread(&[10.0, 50.0], 10.0, 0.0, 100.0), [10.0, 50.0]);
        assert_eq!(spread(&[20.0, 20.0], 10.0, 0.0, 100.0), [15.0, 25.0]);
        assert_eq!(spread(&[99.0, 98.0], 10.0, 0.0, 100.0), [100.0, 90.0]);
        let close = spread(&[1.0, 2.0, 3.0, 50.0], 10.0, 0.0, 100.0);
        assert!(
            close.windows(2).all(|p| p[1] - p[0] >= 10.0 - 1e-9),
            "{close:?}"
        );
    }
}
