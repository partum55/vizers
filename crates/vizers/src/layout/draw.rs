//! Every line and letter of a figure.

use rayon::prelude::*;

use super::bodies::Bodies;
use super::limits::Limits;
use super::measure::{
    Direct, Entry, Measure, Page, SIDE_GAP, TICK_GAP, arrange, bar_label, end_label, entries,
    line_ends, wrap, written,
};
use crate::artists::{Bars, Common, Line};
use crate::axes::{Align, Axes, Legend};
use crate::color::{Color, Paint};
use crate::geom::{Path, Point, Rect};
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
    let size = style.title_size * 1.15;
    let titles: Vec<Vec<text::Line>> = pages
        .iter()
        .map(|(figure, _)| match figure.title.as_str() {
            "" => Vec::new(),
            title => wrap(title, size, Weight::SemiBold, area.w),
        })
        .collect();
    let at = Point::new(area.x, area.y);
    let lines = titles.iter().map(Vec::len).max().unwrap_or(0);
    if lines > 0 {
        let used = (lines as f64 * LINE + 0.4) * size;
        area = Rect::new(area.x, area.y + used, area.w, (area.h - used).max(1.0));
    }
    let places = arrange(pages, style, area);
    (pages, titles, places)
        .into_par_iter()
        .map(|((figure, limits), title, places)| {
            let mut shapes = Vec::new();
            for (i, line) in title.iter().enumerate() {
                let at = Point::new(at.x, at.y + (i as f64 * LINE + CAP) * size);
                write(&mut shapes, line, at, 0.0, style.ink);
            }
            for ((ax, limits), (rect, m)) in figure.axes.iter().zip(*limits).zip(places) {
                Chart {
                    ax,
                    limits,
                    style,
                    rect,
                    space: Space::new(ax.view, rect),
                    m: &m,
                }
                .draw(&mut shapes);
            }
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
fn write(shapes: &mut Vec<Shape>, line: &text::Line, at: Point, align: f64, color: Color) {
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
    if line.path.is_empty() {
        return;
    }
    let (sin, cos) = degrees.to_radians().sin_cos();
    let path = line.path.map(|p| {
        let x = p.x - align * line.width;
        if degrees == 0.0 {
            return Point::new(at.x + x, at.y + p.y);
        }
        Point::new(at.x + x * cos + p.y * sin, at.y - x * sin + p.y * cos)
    });
    shapes.push(Shape {
        text: Some(line.text.clone()),
        ..Shape::filled(path, color)
    });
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
    pub(super) ax: &'a Axes,
    pub limits: &'a Limits,
    pub style: &'a Style,
    /// Where the data is on the page.
    pub rect: Rect,
    pub space: Space,
    pub(super) m: &'a Measure,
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
        let wanted = [
            self.ax.x.grid.unwrap_or(points || sideways),
            self.ax.y.grid.unwrap_or(points || !sideways),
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
        if !self.style.axis_line || !self.space.is_flat() {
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
        let middle = at([0.5; 3]);
        for i in 0..3 {
            // Along the edge that is in front on the floor, and for heights along the one on the left.
            let mut edge = [1.0 - back[0], 1.0 - back[1], back[2]];
            if i == 2 {
                let (a, b) = ([back[0], 1.0 - back[1], 0.5], [1.0 - back[0], back[1], 0.5]);
                edge = if at(a).x < at(b).x { a } else { b };
            }
            let on_edge = |u: f64| {
                let mut p = edge;
                p[i] = u;
                at(p)
            };
            let (a, b, center) = (on_edge(0.0), on_edge(1.0), on_edge(0.5));
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let long = dx.hypot(dy);
            // An edge that is seen from its end has no room for numbers.
            if long < 3.0 * size {
                continue;
            }
            // Away from the edge, on the side where the box is not.
            let (mut nx, mut ny) = (-dy / long, dx / long);
            if nx * (center.x - middle.x) + ny * (center.y - middle.y) < 0.0 {
                (nx, ny) = (-nx, -ny);
            }
            let out_by = |p: Point, d: f64| Point::new(p.x + nx * d, p.y + ny * d);
            // A word goes with its near side to the edge, so that at a corner the numbers of two edges part.
            let (across, down) = ((nx * 2.5).clamp(-1.0, 1.0), (ny * 2.5).clamp(-1.0, 1.0));
            let gap = 0.5 * size;
            let mut widest: f64 = 0.0;
            let mut last: Option<(Point, f64)> = None;
            for t in &self.m.ticks[i] {
                let (width, height) = (t.line.width, CAP * size);
                let near = out_by(on_edge(t.unit), gap);
                let p = Point::new(near.x + across * width / 2.0, near.y + down * height / 2.0);
                // Far ends of a perspective have room for fewer numbers.
                let touches = last.is_some_and(|(q, w)| {
                    (p.x - q.x).abs() < (width + w) / 2.0 + 0.35 * size
                        && (p.y - q.y).abs() < 1.15 * size
                });
                if touches {
                    continue;
                }
                last = Some((p, width));
                widest = widest.max((nx * across * width) + (ny * down * height));
                let base = Point::new(p.x, p.y + height / 2.0);
                write(out, &t.line, base, 0.5, self.style.muted);
            }
            if let Some(label) = &self.m.label[i] {
                // Along the edge: that of the heights reads up, and the others from left to right.
                let (rx, ry) = if (i == 2 && dy > 0.0) || (i < 2 && dx < 0.0) {
                    (-dx, -dy)
                } else {
                    (dx, dy)
                };
                let turn = (-ry).atan2(rx).to_degrees();
                let (sin, cos) = turn.to_radians().sin_cos();
                let p = out_by(center, gap + widest + gap + CAP * size / 2.0);
                let half = CAP * size / 2.0;
                write_turned(
                    out,
                    label,
                    Point::new(p.x + half * sin, p.y + half * cos),
                    0.5,
                    self.style.muted,
                    turn,
                );
            }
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

    /// Everything that is written in a chart, and above it.
    fn words(&self, out: &mut Vec<Shape>) {
        let (r, m, style, size) = (self.rect, self.m, self.style, self.style.text_size);
        if self.space.is_flat() {
            for t in &m.ticks[0] {
                let x = r.x + t.unit * r.w;
                let top = r.bottom() + m.drop;
                if m.rotation == 0.0 {
                    write(
                        out,
                        &t.line,
                        Point::new(x, top + CAP * size),
                        0.5,
                        style.muted,
                    );
                } else {
                    let (sin, cos) = m.rotation.to_radians().sin_cos();
                    let (align, drop) = if m.rotation.abs() > 80.0 {
                        (if sin > 0.0 { 1.0 } else { 0.0 }, 0.0)
                    } else if sin > 0.0 {
                        (1.0, CAP * size * cos)
                    } else {
                        (0.0, CAP * size * cos)
                    };
                    // Upright words have the middle of their letters under the tick.
                    let side = if m.rotation.abs() > 80.0 {
                        CAP * size / 2.0 * sin
                    } else {
                        0.0
                    };
                    write_turned(
                        out,
                        &t.line,
                        Point::new(x + side, top + drop),
                        align,
                        style.muted,
                        m.rotation,
                    );
                }
            }
            for t in &m.ticks[1] {
                let y = r.bottom() - t.unit * r.h + CAP * size / 2.0;
                write(
                    out,
                    &t.line,
                    Point::new(r.x - TICK_GAP, y),
                    1.0,
                    style.muted,
                );
            }
            if let Some(label) = &m.label[0] {
                write(
                    out,
                    label,
                    Point::new(r.x + r.w / 2.0, r.bottom() + m.margin[3] - 0.25 * size),
                    0.5,
                    style.muted,
                );
            }
            if let Some(label) = &m.label[1] {
                let at = Point::new(r.x - m.beside + CAP * size, r.y + r.h / 2.0);
                write_turned(out, label, at, 0.5, style.muted, 90.0);
            }
            match m.direct {
                Direct::Lines => self.values_at_lines(out),
                Direct::Bars => self.values_at_bars(out),
                Direct::No => {}
            }
        }

        let mut y = m.title_top;
        for line in &m.title {
            let (x, align) = match self.ax.title_align {
                Align::Left => (r.x, 0.0),
                Align::Center => (r.x + r.w / 2.0, 0.5),
                Align::Right => (r.right(), 1.0),
            };
            write(
                out,
                line,
                Point::new(x, y + CAP * style.title_size),
                align,
                style.ink,
            );
            y += LINE * style.title_size;
        }
        // The legend is next to the chart.
        y = r.y - m.margin[1];
        if !m.title.is_empty() {
            y += (m.title.len() as f64 * LINE + 0.35) * style.title_size;
        }
        for row in &m.legend {
            let mut x = r.x;
            for entry in row {
                self.entry(entry, Point::new(x, y + CAP * size), out);
                x += entry.width() + 1.3 * size;
            }
            y += 1.45 * size;
        }
        if let Some(Legend {
            inside: Some(corner),
        }) = self.ax.legend
        {
            self.legend_inside(corner, out);
        }
    }

    fn legend_inside(&self, corner: (Align, Align), out: &mut Vec<Shape>) {
        let size = self.style.text_size;
        let list = entries(self.ax, self.style);
        let step = 1.45 * size;
        let pad = 0.5 * size;
        let w = list.iter().map(Entry::width).fold(0.0, f64::max) + 2.0 * pad;
        let h = list.len() as f64 * step - (step - CAP * size) + 2.0 * pad;
        let part = |a| match a {
            Align::Left => 0.0,
            Align::Center => 0.5,
            Align::Right => 1.0,
        };
        let r = self.rect;
        let at = Point::new(
            r.x + pad + part(corner.0) * (r.w - w - 2.0 * pad),
            r.y + pad + part(corner.1) * (r.h - h - 2.0 * pad),
        );
        if list.is_empty() {
            return;
        }
        // Lines under the names fade, so that both can be read.
        out.push(Shape::filled(
            Path::rect(Rect::new(at.x, at.y, w, h)),
            self.style.paper.fade(0.85),
        ));
        for (i, entry) in list.iter().enumerate() {
            self.entry(
                entry,
                Point::new(at.x + pad, at.y + pad + CAP * size + i as f64 * step),
                out,
            );
        }
    }

    /// A sample of a series and its name, from the left end of the baseline.
    fn entry(&self, entry: &Entry, at: Point, out: &mut Vec<Shape>) {
        let high = CAP * self.style.text_size;
        self.ax.artists[entry.artist].sample(
            self,
            Rect::new(at.x, at.y - high, entry.handle, high),
            out,
        );
        write(
            out,
            &entry.line,
            Point::new(at.x + entry.handle + Entry::GAP, at.y),
            0.0,
            self.style.ink,
        );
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
            let Some(bars) = artist.get::<Bars>() else {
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
