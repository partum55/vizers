//! The lines around a flat chart, the short marks on them, and the numbers beside them.

use super::draw::{Chart, write, write_turned};
use super::measure::{Direct, Plot, Tick, edge_of};
use crate::axes::Align;
use crate::axis::{TickMarks, TickWay};
use crate::color::{Color, Paint};
use crate::effects;
use crate::font::Font;
use crate::geom::{Path, Point, Rect};
use crate::scene::{Shape, Stroke};
use crate::text::{LINE, Line};

impl Chart<'_> {
    pub(super) fn plot(&self) -> Plot<'_> {
        Plot {
            ax: self.ax,
            limits: self.limits,
            style: self.style,
        }
    }

    fn paint(&self, paint: Paint) -> Color {
        match paint {
            Paint::Fixed(color) => color,
            Paint::Cycle(i) => self.style.look(i).color,
        }
    }

    /// Of what belongs to an axis: that of the style, or where two axes stand beside one chart and each is for one thing, that
    /// of the thing.
    pub(super) fn axis_color(&self, axis: usize) -> Color {
        let own = self.ax.over.as_ref().map_or(1, |over| over.axis);
        if self.m.tinted && axis == own {
            let things = self.ax.artists.iter();
            let mut shown = things.filter(|a| a.common().is_seen() && !a.is_note());
            if let (Some(only), None) = (shown.next(), shown.next())
                && only.shades_end().is_none()
            {
                let mut sample = Vec::new();
                only.sample(self, Rect::new(0.0, 0.0, 20.0, 9.0), &mut sample);
                let color = |s: &Shape| s.stroke.as_ref().map(|s| s.color).or(s.fill);
                if let Some(color) = sample.first().and_then(color).filter(|c| c.a > 0) {
                    return Color { a: 255, ..color };
                }
            }
        }
        self.style.muted
    }

    /// Of the numbers of an axis.
    pub(super) fn number_color(&self, axis: usize) -> Color {
        let font = self.number_font(axis);
        font.paint(self.axis_color(axis), self.style)
    }

    fn number_font(&self, axis: usize) -> Font {
        let font = &self.ax.axis(axis).tick_font;
        font.over(&self.style.fonts.ticks[axis.min(1)])
    }

    /// Of the name of an axis.
    pub(super) fn name_color(&self, axis: usize) -> Color {
        let font = self.name_font(axis);
        font.paint(self.axis_color(axis), self.style)
    }

    fn name_font(&self, axis: usize) -> Font {
        let font = &self.ax.axis(axis).label_font;
        font.over(&self.style.fonts.label)
    }

    /// Where a line around the chart goes: its place across, and the ends along it.
    fn edge_line(&self, edge: usize) -> Path {
        let r = self.rect;
        let out = self.plot().edge_at(edge, (r.w, r.h), self.m.out[edge]);
        match edge {
            0 | 1 => {
                let x = if edge == 0 {
                    r.x - out
                } else {
                    r.right() + out
                };
                Path::segment(Point::new(x, r.y), Point::new(x, r.bottom()))
            }
            _ => {
                let y = if edge == 2 {
                    r.bottom() + out
                } else {
                    r.y - out
                };
                Path::segment(Point::new(r.x, y), Point::new(r.right(), y))
            }
        }
    }

    /// The lines around the chart that the style or the person wants, each with its colour and width.
    pub(super) fn frame(&self, covered: bool) -> Vec<(f64, Shape)> {
        let mut out = Vec::new();
        let border = &self.style.frame;
        let [left, right, above, below] = border.sides;
        let sideways = self.ax.is_sideways();
        for (edge, look) in self.ax.frame.iter().enumerate() {
            let axis = usize::from(edge < 2);
            let second = self.ax.over.is_some();
            // The one line of the style is under upright things and left of those that lie.
            let usual = if second {
                // An axis that stands away from the chart needs a line to belong to.
                self.ax.axis(axis).side.has(edge % 2)
                    && (self.m.out[edge] > 0.0
                        || self.ax.over.as_ref().is_some_and(|o| o.warp.is_some()))
            } else {
                self.style.axis_line
                    && border.width > 0.0
                    && !covered
                    && edge == if sideways { 0 } else { 2 }
            };
            // Of the lines at the sides that a style may want as well, each chart has one set.
            let side = !second && border.width > 0.0 && [left, right, below, above][edge];
            if !look.shown.unwrap_or(usual || side) {
                continue;
            }
            let color = look
                .color
                .map(|c| self.style.color(c))
                .unwrap_or(if second {
                    self.axis_color(axis)
                } else {
                    border.color.unwrap_or(self.style.muted)
                });
            let usual_width = if border.width > 0.0 {
                border.width
            } else {
                1.0
            };
            let line = Stroke::solid(color, look.width.unwrap_or(usual_width));
            if side && look.at == crate::axes::EdgeAt::Side && look.bounds.is_none() {
                out.push((2.5, Shape::stroked(self.edge_line(edge), line.clone())));
            }
            let mut path = self.edge_line(edge);
            if look.at == crate::axes::EdgeAt::Side && usual && !second {
                // Bars stand on zero, and so does the line.
                let bars = self.ax.artists.iter().any(|a| a.stands_on_zero());
                let zero = self.limits.unit(1 - axis, 0.0);
                if bars && zero > 0.0 && zero < 1.0 {
                    let r = self.rect;
                    path = path.map(|p| {
                        if edge == 0 {
                            Point::new(r.x + zero * r.w, p.y)
                        } else {
                            Point::new(p.x, r.bottom() - zero * r.h)
                        }
                    });
                }
            }
            if let Some((from, to)) = look.bounds {
                let r = self.rect;
                let ends = [from, to].map(|v| self.limits.unit(axis, v));
                let first = path.bounds().unwrap_or(r);
                path = if axis == 0 {
                    let at = |u: f64| Point::new(r.x + u * r.w, first.y);
                    Path::segment(at(ends[0]), at(ends[1]))
                } else {
                    let at = |u: f64| Point::new(first.x, r.bottom() - u * r.h);
                    Path::segment(at(ends[0]), at(ends[1]))
                };
            }
            out.push((1.5, Shape::stroked(path, line)));
        }
        out
    }

    /// The short marks of both axes.
    pub(super) fn tick_marks(&self, out: &mut Vec<Shape>) {
        let r = self.rect;
        for axis in 0..2 {
            let own = self.ax.axis(axis);
            let small = !self.m.minor[axis].is_empty();
            let lengths = self.plot().mark_lengths(axis, small);
            let rows = [
                (&self.m.ticks[axis], &own.marks, lengths[0], 1.0),
                (&self.m.minor[axis], &own.minor_marks, lengths[1], 0.8),
            ];
            for (ticks, look, length, width) in rows {
                if length <= 0.0 || ticks.is_empty() {
                    continue;
                }
                let TickMarks { color, way, .. } = look;
                let (out_by, in_by) = match way {
                    TickWay::Out => (length, 0.0),
                    TickWay::In => (0.0, length),
                    TickWay::Both => (length, length),
                };
                let mut path = Path::new();
                for side in (0..2).filter(|s| look.side.unwrap_or(own.side).has(*s)) {
                    let edge = edge_of(axis, side);
                    let at = self.plot().edge_at(edge, (r.w, r.h), self.m.out[edge]);
                    for t in ticks {
                        let (from, to) = (at - in_by, at + out_by);
                        path.extend(match edge {
                            0 | 1 => {
                                let y = r.bottom() - t.unit * r.h;
                                let x = |d: f64| if edge == 0 { r.x - d } else { r.right() + d };
                                Path::segment(Point::new(x(from), y), Point::new(x(to), y))
                            }
                            _ => {
                                let x = r.x + t.unit * r.w;
                                let y = |d: f64| if edge == 2 { r.bottom() + d } else { r.y - d };
                                Path::segment(Point::new(x, y(from)), Point::new(x, y(to)))
                            }
                        });
                    }
                }
                let color = color.map_or_else(|| self.axis_color(axis), |c| self.paint(c));
                let width = look.width.unwrap_or(width);
                if !path.is_empty() && width > 0.0 {
                    out.push(Shape::stroked(path, Stroke::solid(color, width)));
                }
            }
        }
    }

    /// The numbers and the names of both axes.
    pub(super) fn axis_words(&self, out: &mut Vec<Shape>) {
        let (r, m) = (self.rect, self.m);
        let rows = |axis: usize| m.ticks[axis].iter().chain(&m.minor[axis]);
        for side in 0..2 {
            if self.ax.x.side.has(side) {
                let edge = edge_of(0, side);
                let at = self.plot().edge_at(edge, (r.w, r.h), m.out[edge]);
                let crossed = self.crossed(0, edge);
                let drawn = out.len();
                for t in rows(0).filter(|t| !crossed(t)) {
                    self.number_of_x(t, side, at, out);
                }
                effects::over(out, drawn, &self.number_font(0).effects);
            }
            if self.ax.y.side.has(side) {
                let edge = edge_of(1, side);
                let at = self.plot().edge_at(edge, (r.w, r.h), m.out[edge]);
                let crossed = self.crossed(1, edge);
                let drawn = out.len();
                for t in rows(1).filter(|t| !crossed(t)) {
                    self.number_of_y(t, side, at, out);
                }
                effects::over(out, drawn, &self.number_font(1).effects);
            }
        }
        for (axis, name) in m.label.iter().take(2).enumerate() {
            let own = self.ax.axis(axis);
            let (Some(name), Some([x, y])) = (name, own.label_at) else {
                continue;
            };
            let side = own.label_side.unwrap_or(own.side);
            let far = side.has(1) && !side.has(0);
            let pad = own.label_pad(self.style);
            let at = Point::new(r.x + x * r.w, r.bottom() - y * r.h);
            if axis == 0 {
                let y = if far {
                    at.y - name.fall - pad
                } else {
                    at.y + name.rise + pad
                };
                self.name(0, name, Point::new(at.x, y), 0.5, 0.0, out);
                continue;
            }
            let turn = own.label_turn.unwrap_or(90.0);
            let (sin, cos) = turn.to_radians().sin_cos();
            let half = (name.width * cos.abs() + name.high() * sin.abs()) / 2.0 + pad;
            let x = if far { at.x + half } else { at.x - half };
            let down = name.middle();
            let at = Point::new(x + down * sin, at.y + down * cos);
            self.name(1, name, at, 0.5, turn, out);
        }
        let size = self.style.text_size;
        for (edge, far) in m.names.iter().enumerate().filter(|(_, far)| **far != 0.0) {
            let axis = usize::from(edge < 2);
            let own = self.ax.axis(axis);
            let Some(name) = &m.label[axis] else { continue };
            let pad = own.label_pad(self.style);
            if axis == 0 {
                let (x, align) = match own.label_align {
                    Align::Left => (r.x, 0.0),
                    Align::Center => (r.x + r.w / 2.0, 0.5),
                    Align::Right => (r.right(), 1.0),
                };
                let y = if edge == 2 {
                    r.bottom() + far - 0.25 * size - name.fall - pad
                } else {
                    r.y - far + name.rise + pad
                };
                self.name(0, name, Point::new(x, y), align, 0.0, out);
                continue;
            }
            let turn = own.label_turn.unwrap_or(90.0);
            let (sin, cos) = turn.to_radians().sin_cos();
            let half = (name.width * cos.abs() + name.high() * sin.abs()) / 2.0 + pad;
            // Its middle, from the top.
            let long = name.width * sin.abs() + name.high() * cos.abs();
            let y = match own.label_align {
                Align::Left => r.y + long / 2.0,
                Align::Center => r.y + r.h / 2.0,
                Align::Right => r.bottom() - long / 2.0,
            };
            let x = if edge == 0 {
                r.x - far + half
            } else {
                r.right() + far - half
            };
            let down = name.middle();
            let at = Point::new(x + down * sin, y + down * cos);
            self.name(1, name, at, 0.5, turn, out);
        }
        match m.direct {
            Direct::Lines => self.values_at_lines(out),
            Direct::Bars => self.values_at_bars(out),
            Direct::No => {}
        }
    }

    /// Writes the name of an axis, with what is behind it.
    fn name(
        &self,
        axis: usize,
        name: &Line,
        at: Point,
        align: f64,
        turn: f64,
        out: &mut Vec<Shape>,
    ) {
        if let Some(panel) = &self.ax.axis(axis).label_panel {
            let (sin, cos) = turn.to_radians().sin_cos();
            let back = align * name.width;
            let begin = Point::new(at.x - back * cos, at.y + back * sin);
            out.push(panel.shape(name, begin, turn, name.size(), 1.0, self.style));
        }
        let drawn = out.len();
        write_turned(out, name, at, align, self.name_color(axis), turn);
        effects::over(out, drawn, &self.name_font(axis).effects);
    }

    /// Whether a number stands where the other axis crosses this one inside the chart, and so would be on that line.
    fn crossed(&self, axis: usize, edge: usize) -> impl Fn(&&Tick) -> bool {
        use crate::axes::EdgeAt;
        let r = self.rect;
        let inside = |edge: usize| {
            let at = self.plot().edge_at(edge, (r.w, r.h), 0.0);
            (self.ax.frame[edge].at != EdgeAt::Side && at < 0.0).then_some(-at)
        };
        let other = edge_of(1 - axis, 0);
        let shown = self.ax.frame[other].shown != Some(false);
        let cross = inside(edge).and(inside(other)).filter(|_| shown);
        let length = if axis == 0 { r.w } else { r.h };
        move |t| cross.is_some_and(|at| (t.unit * length - at).abs() < 1.0)
    }

    /// The box around the number that an axis has at a value.
    pub(crate) fn box_of_number(&self, axis: usize, value: f64) -> Option<Rect> {
        let (r, m) = (self.rect, self.m);
        let mut rows = m.ticks[axis].iter().chain(&m.minor[axis]);
        let near = |t: &&Tick| (t.value - value).abs() <= 1e-9 * value.abs().max(1.0);
        let tick = rows.find(near)?;
        let side = (0..2).find(|side| self.ax.axis(axis).side.has(*side))?;
        let edge = edge_of(axis, side);
        let at = self.plot().edge_at(edge, (r.w, r.h), m.out[edge]);
        let mut out = Vec::new();
        if axis == 0 {
            self.number_of_x(tick, side, at, &mut out);
        } else {
            self.number_of_y(tick, side, at, &mut out);
        }
        let boxes = out.iter().filter_map(Shape::bounds);
        boxes.reduce(|a, b| a.union(&b))
    }

    fn number_of_y(&self, t: &Tick, side: usize, at: f64, out: &mut Vec<Shape>) {
        let r = self.rect;
        let size = self.plot().text_size(1);
        let gap = self.plot().gap(1, !self.m.minor[1].is_empty());
        let (x, align) = if side == 0 {
            (r.x - at - gap, 1.0)
        } else {
            (r.right() + at + gap, 0.0)
        };
        let mut y = r.bottom() - t.unit * r.h + t.line.middle() - t.depth(size) / 2.0;
        for line in std::iter::once(&t.line).chain(&t.under) {
            write(out, line, Point::new(x, y), align, self.number_color(1));
            y += LINE * size;
        }
    }

    fn number_of_x(&self, t: &Tick, side: usize, at: f64, out: &mut Vec<Shape>) {
        let (r, m) = (self.rect, self.m);
        let (size, color) = (self.plot().text_size(0), self.number_color(0));
        let x = r.x + t.unit * r.w;
        let gap = m.drop + at;
        if m.rotation == 0.0 {
            let mut y = if side == 0 {
                r.bottom() + gap + t.line.rise
            } else {
                r.y - gap - t.depth(size)
            };
            for line in std::iter::once(&t.line).chain(&t.under) {
                write(out, line, Point::new(x, y), 0.5, color);
                y += LINE * size;
            }
            return;
        }
        let (sin, cos) = m.rotation.to_radians().sin_cos();
        let upright = m.rotation.abs() > 80.0;
        // The end of the word that is nearer to the chart is at the mark.
        let starts = (sin > 0.0) == (side == 1);
        let align = if starts { 0.0 } else { 1.0 };
        let near = if upright { 0.0 } else { t.line.rise * cos };
        // Upright words have the middle of their letters under the mark.
        let beside = if upright { t.line.middle() * sin } else { 0.0 };
        let y = if side == 0 {
            r.bottom() + gap + near
        } else {
            r.y - gap
        };
        for (k, line) in std::iter::once(&t.line).chain(&t.under).enumerate() {
            let down = k as f64 * LINE * size;
            let at = Point::new(x + beside + down * sin, y + down * cos);
            write_turned(out, line, at, align, color, m.rotation);
        }
    }
}
