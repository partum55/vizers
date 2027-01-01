//! Every line and letter of a figure.

use std::cell::OnceCell;

use rayon::prelude::*;

use super::around;
use super::bodies::Bodies;
use super::legend;
use super::limits::Limits;
use super::measure::{
    Direct, Measure, Page, SIDE_GAP, TICK_GAP, arrange, bar_label, end_label, line_ends, stacked,
    title_gap, wrap, written,
};
use crate::artists::{self, Bars, Common, Line, Text};
use crate::axes::{Align, Axes};
use crate::color::{Color, Paint};
use crate::geom::{Path, Point, Rect};
use crate::hatch::Hatch;
use crate::scene::{Scene, Shape, Stroke};
use crate::space::Space;
use crate::style::{Marker, Style};
use crate::text::{self, CAP, LINE, Weight};

/// Around the figure, in points.
const PAD: f64 = 8.0;

/// Figures as shapes, within these limits. Where there are several they follow each other, and what does not change stands
/// still.
pub fn scenes(pages: &[Page], style: &Style) -> Vec<Scene> {
    let Some((width, height)) = pages.first().map(|(figure, _)| figure.size) else {
        return Vec::new();
    };
    let (width, height) = (width * 72.0, height * 72.0);
    let mut area = Rect::new(
        PAD,
        PAD,
        (width - 2.0 * PAD).max(1.0),
        (height - 2.0 * PAD).max(1.0),
    );
    let titles: Vec<Vec<text::Line>> = pages
        .iter()
        .map(|(figure, _)| match figure.title.as_str() {
            "" => Vec::new(),
            title => {
                let font = &figure.title_font;
                let size = font.points(1.15 * style.title_size, style);
                wrap(title, size, font.cut(Weight::SemiBold), area.w)
            }
        })
        .collect();
    let page = area;
    let titles_high = titles.iter().map(|t| stacked(t)).fold(0.0, f64::max);
    let take = |area: &mut Rect, side: usize, used: f64| match side {
        0 => *area = Rect::new(area.x + used, area.y, (area.w - used).max(1.0), area.h),
        1 => *area = Rect::new(area.x, area.y + used, area.w, (area.h - used).max(1.0)),
        2 => area.w = (area.w - used).max(1.0),
        _ => area.h = (area.h - used).max(1.0),
    };
    if titles_high > 0.0 {
        take(&mut area, 1, titles_high + 0.4 * 1.15 * style.title_size);
    }
    let legends = legend::of_pages(pages, style, &mut area, take);
    let places = arrange(pages, style, area);
    (pages, titles, places, legends)
        .into_par_iter()
        .map(|((figure, limits), title, places, legend)| {
            let mut shapes = Vec::new();
            let color = figure.title_font.paint(style.ink, style);
            write_lines(&mut shapes, &title, page, page.y, figure.title_align, color);
            let charts: Vec<Chart> = figure
                .axes
                .iter()
                .zip(*limits)
                .zip(&places)
                .map(|((ax, limits), (rect, m))| Chart {
                    ax,
                    limits,
                    style,
                    rect: *rect,
                    space: Space::new(ax.view, *rect),
                    page: Rect::new(0.0, 0.0, width, height),
                    m,
                    texts: OnceCell::new(),
                })
                .collect();
            for chart in &charts {
                chart.draw(&mut shapes);
            }
            if let (Some((block, at)), Some(asked), Some(chart)) =
                (legend, &figure.legend, charts.first())
            {
                block.draw(asked, chart, &figure.axes, at, &mut shapes);
            }
            let whole = Rect::new(0.0, 0.0, width, height);
            artists::on_figure(&figure.texts, style, whole, &mut shapes);
            Scene {
                width,
                height,
                background: None,
                shapes,
            }
        })
        .collect()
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
fn write_turned(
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
    pub(crate) ax: &'a Axes,
    pub limits: &'a Limits,
    pub style: &'a Style,
    /// Where the data is on the page.
    pub rect: Rect,
    pub space: Space,
    /// The whole figure.
    pub page: Rect,
    pub(super) m: &'a Measure,
    /// Where the words of the artists are, by their numbers, from when they are first asked for.
    pub(super) texts: OnceCell<Vec<Option<artists::Set>>>,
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
        clip: Option<Rect>,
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
    clip: Option<Rect>,
    chart: &Chart,
) -> Vec<Shape> {
    let ground = Shape {
        clip,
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
    out.extend(hatch.shapes(path, color, clip));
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
    pub every: Every,
}

/// Which points have a marker.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Every {
    #[default]
    One,
    /// The first of them, and how many there are from one to the next.
    Nth(usize, usize),
    At(Vec<usize>),
}

impl Every {
    pub(crate) fn has(&self, i: usize) -> bool {
        match self {
            Self::One => true,
            Self::Nth(first, step) => i >= *first && (i - first).is_multiple_of((*step).max(1)),
            Self::At(at) => at.contains(&i),
        }
    }
}

/// The look of a marker.
#[derive(Clone, Debug)]
pub struct MarkerLook {
    pub path: Path,
    pub fill: Option<Color>,
    pub stroke: Option<Stroke>,
}

impl MarkerLook {
    /// It at these places.
    pub fn at(&self, places: Vec<Point>) -> Shape {
        let Self { path, fill, stroke } = self.clone();
        Shape {
            path,
            at: places,
            fill,
            stroke: stroke.filter(|s| s.width > 0.0),
            ..Shape::default()
        }
    }
}

impl Chart<'_> {
    fn draw(&self, out: &mut Vec<Shape>) {
        let mut marks = Marks::default();
        if !self.ax.hide_axes {
            if self.space.is_flat() {
                self.grid(out)
            } else {
                self.walls(out)
            }
            self.axis_line(&mut marks);
        }
        let mut artists: Vec<_> = self
            .ax
            .artists
            .iter()
            .filter(|a| a.common().visible)
            .collect();
        if !self.space.is_flat() {
            // There depth decides, and this only where nothing is in front.
            artists.sort_by(|a, b| a.common().zorder.total_cmp(&b.common().zorder));
        }
        for artist in artists {
            marks.next_layer();
            artist.draw(self, &mut marks);
            if !self.space.is_flat() {
                for (key, shape) in std::mem::take(&mut marks.flat) {
                    marks.bodies.flat(key, shape);
                }
            }
        }
        marks.flat.sort_by(|a, b| a.0.total_cmp(&b.0));
        out.extend(marks.flat.into_iter().map(|m| m.1));
        marks.bodies.into_shapes(out);
        let mut x = self.rect.right() + (self.m.margin[2] - self.sides_width());
        for &(i, width) in &self.m.sides {
            self.ax.artists[i].draw_side(self, Rect::new(x, self.rect.y, width, self.rect.h), out);
            x += width + SIDE_GAP;
        }
        self.words(out);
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
        let mut shown = self.ax.artists.iter().filter(|a| a.common().visible);
        shown.any(|a| a.covers())
    }

    fn sides_width(&self) -> f64 {
        self.m.sides.iter().map(|s| s.1 + SIDE_GAP).sum::<f64>() - SIDE_GAP
    }

    /// Where a point of the data is, and the key to draw it by. `None` for what is not finite.
    pub fn place(&self, v: [f64; 3], zorder: f64) -> Option<Place> {
        let placed = self.space.place(self.unit(v)?);
        let key = if self.space.is_flat() {
            zorder
        } else {
            -placed.depth
        };
        Some((placed.point, key))
    }

    fn grid(&self, out: &mut Vec<Shape>) {
        let r = self.rect;
        // Lines across help to read heights. Lines up are for points, where both coordinates matter.
        let points = self.ax.artists.iter().any(|a| a.wants_full_grid());
        let sideways = self.ax.is_sideways();
        let free = !self.covered();
        let wanted = [
            self.ax.x.grid.unwrap_or(free && (points || sideways)),
            self.ax.y.grid.unwrap_or(free && (points || !sideways)),
        ];
        let forced = [self.ax.x.grid, self.ax.y.grid].map(|g| g == Some(true));
        for i in 0..2 {
            // A style without a grid still has a colour for one that is asked for.
            let Some(color) = self
                .style
                .grid
                .or(forced[i].then(|| self.style.muted.fade(0.2)))
            else {
                continue;
            };
            let mut path = Path::new();
            for t in self.m.ticks[i].iter().filter(|_| wanted[i]) {
                path.extend(if i == 0 {
                    let x = r.x + t.unit * r.w;
                    Path::segment(Point::new(x, r.y), Point::new(x, r.bottom()))
                } else {
                    let y = r.bottom() - t.unit * r.h;
                    Path::segment(Point::new(r.x, y), Point::new(r.right(), y))
                });
            }
            if !path.is_empty() {
                out.push(Shape::stroked(path, Stroke::solid(color, 1.0)));
            }
        }
    }

    fn axis_line(&self, marks: &mut Marks) {
        if !self.style.axis_line || !self.space.is_flat() || self.covered() {
            return;
        }
        let r = self.rect;
        // Bars stand on zero, and so does the line.
        let bars = self.ax.artists.iter().any(|a| a.stands_on_zero());
        let sideways = self.ax.is_sideways();
        let zero = self.limits.unit(usize::from(!sideways), 0.0);
        let zero = if bars && zero > 0.0 && zero < 1.0 {
            zero
        } else {
            0.0
        };
        let path = if sideways {
            let x = r.x + zero * r.w;
            Path::segment(Point::new(x, r.y), Point::new(x, r.bottom()))
        } else {
            let y = r.bottom() - zero * r.h;
            Path::segment(Point::new(r.x, y), Point::new(r.right(), y))
        };
        marks.push(
            1.5,
            Shape::stroked(path, Stroke::solid(self.style.muted, 1.0)),
        );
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
            if !path.is_empty() {
                out.push(Shape::stroked(path, Stroke::solid(color, 1.0)));
            }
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

    /// The colour of lines and points: the one that was asked for, or that of the series.
    pub fn color(&self, paint: Option<Paint>, common: &Common) -> Color {
        match paint {
            Some(Paint::Fixed(color)) => color,
            Some(Paint::Cycle(i)) => self.style.look(i).color,
            None => self.style.look(common.series).color,
        }
        .fade(common.alpha)
    }

    /// The colour of areas, such as bars.
    pub fn area_color(&self, paint: Option<Paint>, common: &Common) -> Color {
        match paint {
            Some(Paint::Fixed(color)) => color,
            Some(Paint::Cycle(i)) => self.style.look(i).area,
            None => self.style.look(common.series).area,
        }
        .fade(common.alpha)
    }

    /// Whether a point is inside the limits of a flat chart. In space, ask [`holds`](Self::holds).
    pub fn shown(&self, x: f64, y: f64) -> bool {
        !self.space.is_flat() || (self.limits.holds(0, x) && self.limits.holds(1, y))
    }

    /// What to clip a shape through these points to: nothing, unless some are beyond the limits. So a line at the edge keeps
    /// its full width.
    pub fn clip(&self, mut points: impl Iterator<Item = [f64; 2]>) -> Option<Rect> {
        let out = |p: [f64; 2]| p[0].is_finite() && p[1].is_finite() && !self.shown(p[0], p[1]);
        points.any(out).then_some(self.rect)
    }

    /// A marker with a thin edge in the colour of the slide, which parts it from its neighbours.
    pub fn marker(&self, marker: Marker, size: f64, color: Color) -> MarkerLook {
        let path = marker.path(size);
        if marker.is_lines() {
            return MarkerLook {
                path,
                fill: None,
                stroke: Some(Stroke::solid(color, 1.6)),
            };
        }
        let halo = Stroke::solid(
            self.style.paper.fade(f64::from(color.a) / 255.0),
            self.style.halo,
        );
        MarkerLook {
            path,
            fill: Some(color),
            stroke: Some(halo),
        }
    }

    /// A marker as it was asked for.
    pub fn marker_as(
        &self,
        as_asked: &MarkerStyle,
        marker: Marker,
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
            look.stroke = Some(Stroke::solid(color, width.unwrap_or(1.6)));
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
            look.stroke = Some(Stroke::solid(color, width.unwrap_or(1.2)));
        }
        look
    }

    /// Markers at many places, as [`place`](Self::place) gives them.
    pub fn markers(&self, look: &MarkerLook, places: Vec<Place>, marks: &mut Marks) {
        if !self.space.is_flat() {
            places.into_iter().for_each(|p| marks.marker(p, look));
        } else if let Some(&(_, key)) = places.first() {
            marks.push(key, look.at(places.into_iter().map(|p| p.0).collect()));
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
            &text::line(words, self.style.text_size, weight),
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
        let (r, m, style, size) = (self.rect, self.m, self.style, self.style.text_size);
        if self.space.is_flat() {
            let color = self.ax.x.tick_font.paint(style.muted, style);
            for t in &m.ticks[0] {
                let x = r.x + t.unit * r.w;
                let top = r.bottom() + m.drop;
                if m.rotation == 0.0 {
                    write(out, &t.line, Point::new(x, top + t.line.rise), 0.5, color);
                } else {
                    let (sin, cos) = m.rotation.to_radians().sin_cos();
                    let (align, drop) = if m.rotation.abs() > 80.0 {
                        (if sin > 0.0 { 1.0 } else { 0.0 }, 0.0)
                    } else if sin > 0.0 {
                        (1.0, t.line.rise * cos)
                    } else {
                        (0.0, t.line.rise * cos)
                    };
                    // Upright words have the middle of their letters under the tick.
                    let side = if m.rotation.abs() > 80.0 {
                        t.line.middle() * sin
                    } else {
                        0.0
                    };
                    let at = Point::new(x + side, top + drop);
                    write_turned(out, &t.line, at, align, color, m.rotation);
                }
            }
            let color = self.ax.y.tick_font.paint(style.muted, style);
            for t in &m.ticks[1] {
                let y = r.bottom() - t.unit * r.h + t.line.middle();
                write(out, &t.line, Point::new(r.x - TICK_GAP, y), 1.0, color);
            }
            if let Some(label) = &m.label[0] {
                let (x, align) = match self.ax.x.label_align {
                    Align::Left => (r.x, 0.0),
                    Align::Center => (r.x + r.w / 2.0, 0.5),
                    Align::Right => (r.right(), 1.0),
                };
                let at = Point::new(
                    x,
                    r.bottom() + m.margin[3] - m.below - 0.25 * size - label.fall,
                );
                let color = self.ax.x.label_font.paint(style.muted, style);
                write(out, label, at, align, color);
            }
            if let Some(label) = &m.label[1] {
                let (sin, cos) = self.ax.y.label_turn.unwrap_or(90.0).to_radians().sin_cos();
                let half = (label.width * cos.abs() + label.high() * sin.abs()) / 2.0;
                // Its middle, from the top.
                let long = label.width * sin.abs() + label.high() * cos.abs();
                let y = match self.ax.y.label_align {
                    Align::Left => r.y + long / 2.0,
                    Align::Center => r.y + r.h / 2.0,
                    Align::Right => r.bottom() - long / 2.0,
                };
                let middle = Point::new(r.x - m.beside + half, y);
                let down = label.middle();
                let at = Point::new(middle.x + down * sin, middle.y + down * cos);
                let color = self.ax.y.label_font.paint(style.muted, style);
                let turn = self.ax.y.label_turn.unwrap_or(90.0);
                write_turned(out, label, at, 0.5, color, turn);
            }
            match m.direct {
                Direct::Lines => self.values_at_lines(out),
                Direct::Bars => self.values_at_bars(out),
                Direct::No => {}
            }
        }

        let color = self.ax.title_font.paint(style.ink, style);
        write_lines(out, &m.title, r, m.title_top, self.ax.title_align, color);
        let Some(legend) = &self.ax.legend else {
            return;
        };
        if let Some(block) = &m.legend {
            // Next to the chart, under the title.
            let title = if m.title.is_empty() {
                0.0
            } else {
                stacked(&m.title) + title_gap(self.ax, style)
            };
            let at = Point::new(r.x, r.y - m.margin[1] + title);
            block.draw(legend, self, &[], at, out);
        }
        if let Some((block, at)) = legend::inside(self.ax, style, (r.w, r.h)) {
            block.draw(legend, self, &[], Point::new(r.x + at.x, r.y + at.y), out);
        }
    }

    fn values_at_lines(&self, out: &mut Vec<Shape>) {
        let (r, size) = (self.rect, self.style.text_size);
        let mut ends = Vec::new();
        for artist in self.ax.artists.iter().filter(|a| a.common().visible) {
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
            let label = end_label(line, last, self.ax, self.limits, size);
            write(
                out,
                &label,
                Point::new(b.x + 0.8 * size, stops[i] + CAP * size / 2.0),
                0.0,
                self.style.ink,
            );
            let start = text::line(&written(first, self.limits, 1), size, Weight::Regular);
            write(
                out,
                &start,
                Point::new(a.x - TICK_GAP, starts[i] + CAP * size / 2.0),
                1.0,
                self.style.muted,
            );
        }
    }

    fn values_at_bars(&self, out: &mut Vec<Shape>) {
        let size = self.style.text_size;
        for artist in self.ax.artists.iter().filter(|a| a.common().visible) {
            let Some(bars) = artist.get::<Bars>().filter(|b| b.labels.is_empty()) else {
                continue;
            };
            for i in 0..bars.x.len() {
                let [left, right, bottom, top] = bars.bar(i, self.style.bar_width);
                let label = bar_label(bars, i, self.limits, size);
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
