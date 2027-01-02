use std::f64::consts::TAU;

use super::bar_labels::behind;
use super::group::on;
use super::{Artist, Common, Scope, common_setters, one_or_each, pick, same_length};
use crate::axes::Axes;
use crate::color::{Color, Paint};
use crate::error::{Error, Result};
use crate::font::Font;
use crate::geom::{Path, Point, Rect, Step};
use crate::hatch::Hatch;
use crate::layout::{Chart, Extent, Limits, Marks, wrap};
use crate::scene::{Shape, Stroke};
use crate::stat::{arc, wedges};
use crate::style::{Dash, Style};
use crate::text::{self, CAP, LINE, Weight};

/// What a pie is made from, for [`Axes::pie`].
#[derive(Clone, Debug, PartialEq)]
pub struct Pie {
    pub values: Vec<f64>,
    /// Written beside the wedges and in a legend. Empty for none, or one for each.
    pub names: Vec<String>,
    /// Written on the wedges, and beside those that are too narrow. Empty for none, or one for each.
    pub shares: Vec<String>,
    /// Where the first wedge starts, in degrees against the clock from three o'clock.
    pub start: f64,
    pub clockwise: bool,
    /// Whether the values fill the circle. If not they are parts of it, and the rest stays open.
    pub whole: bool,
    /// How far the wedges are moved out, in radii. Empty for none, one for all or one for each.
    pub apart: Vec<f64>,
    pub center: [f64; 2],
    pub radius: f64,
    /// The radius of the hole of a ring, as a part of `radius`.
    pub hole: f64,
    /// One for each, and from the start again if there are fewer. Empty for those of the style.
    pub colors: Vec<Paint>,
    /// The colour of a line around each wedge, and its width in points.
    pub edge: Option<(Color, f64)>,
    /// How far from the middle the names are, in radii; `None` leaves them to the legend.
    pub name_distance: Option<f64>,
    /// How far from the middle the shares are, in radii; `None` is where they fit best.
    pub share_distance: Option<f64>,
    /// Patterns for the wedges, in turn.
    pub hatches: Vec<Option<Hatch>>,
    pub shadow: Option<Shadow>,
    pub name_font: Font,
    pub share_font: Font,
    /// Whether words go along their wedges, out from the middle.
    pub turned: bool,
}

impl Pie {
    /// The first wedge starts at twelve o'clock, and the others follow with the clock.
    pub fn new(values: impl Into<Vec<f64>>) -> Self {
        Self {
            values: values.into(),
            names: Vec::new(),
            shares: Vec::new(),
            start: 90.0,
            clockwise: true,
            whole: true,
            apart: Vec::new(),
            center: [0.0; 2],
            radius: 1.0,
            hole: 0.0,
            colors: Vec::new(),
            edge: None,
            name_distance: Some(1.1),
            share_distance: None,
            hatches: Vec::new(),
            shadow: None,
            name_font: Font::default(),
            share_font: Font::default(),
            turned: false,
        }
    }

    pub fn names<S: Into<String>>(mut self, names: impl IntoIterator<Item = S>) -> Self {
        self.names = names.into_iter().map(Into::into).collect();
        self
    }

    /// Writes the share of each wedge in percent, with so many decimals.
    pub fn percents(mut self, decimals: usize) -> Self {
        let sum: f64 = if self.whole {
            self.values.iter().sum()
        } else {
            1.0
        };
        let share = |v: &f64| format!("{:.decimals$}%", 100.0 * v / sum);
        self.shares = self.values.iter().map(share).collect();
        self
    }

    /// Cuts out the middle: a ring.
    pub fn hole(mut self, hole: f64) -> Self {
        self.hole = hole;
        self
    }
}

/// A wedge of a pie. The angles are in radians, against the clock from three o'clock.
#[derive(Clone, Debug, PartialEq)]
pub struct Wedge {
    pub center: [f64; 2],
    pub radius: f64,
    /// As a part of `radius`.
    pub hole: f64,
    pub start: f64,
    pub end: f64,
    pub color: Option<Paint>,
    pub edge: Option<(Color, f64)>,
    pub dash: Dash,
    pub hatch: Option<Hatch>,
    pub shadow: Option<Shadow>,
    /// Whether a line in the colour of the slide parts it from its neighbours.
    pub parted: bool,
    pub common: Common,
}

common_setters!(Wedge);

/// A copy of a wedge behind all of them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    /// How far it is moved, in units of the axes.
    pub by: [f64; 2],
    /// From 0 for the colour of the wedge to 1 for black.
    pub dark: f64,
    pub alpha: f64,
    /// A line around it: its colour and its width in points.
    pub edge: Option<(Color, f64)>,
}

impl Default for Shadow {
    fn default() -> Self {
        Self {
            by: [-0.02, -0.02],
            dark: 0.7,
            alpha: 0.5,
            edge: None,
        }
    }
}

/// Everything that is written on a pie and around it.
#[derive(Clone, Debug, PartialEq)]
pub struct PieLabels {
    pub words: Vec<WedgeWords>,
    /// Whether words go along their wedges, out from the middle.
    pub turned: bool,
    name_distance: Option<f64>,
    share_distance: f64,
    common: Common,
}

/// What is written at one wedge: a name beside it, and a share on it.
#[derive(Clone, Debug, PartialEq)]
pub struct WedgeWords {
    wedge: Wedge,
    pub name: String,
    pub share: String,
    pub name_font: Font,
    pub share_font: Font,
}

/// A line of text that has its place, from the left top corner of the chart.
struct Word {
    line: text::Line,
    at: Point,
    /// The part of its width that is left of `at`.
    align: f64,
    /// The wedge that it stands on.
    on: Option<usize>,
    color: Option<Color>,
    turn: f64,
}

/// Beside a pie a name goes to another line where it gets wider than this, in sizes of the text.
const WIDEST: f64 = 11.0;

/// Words beside a wedge.
struct Block {
    lines: Vec<text::Line>,
    high: f64,
    /// The middle of its height, at the circle that the words keep to.
    at: Point,
    center: Point,
    /// The radius of that circle.
    far: f64,
    right: bool,
    size: f64,
    color: Option<Color>,
}

impl Block {
    /// Moves it up or down, and along the circle.
    fn move_to(&mut self, y: f64) {
        if (self.at.y - y).abs() > 0.01 {
            let near = ((y - self.center.y).abs() - self.high / 2.0).max(0.0);
            let out = (self.far * self.far - near * near).max(0.0).sqrt();
            let x = if self.right {
                self.at.x.max(self.center.x + out)
            } else {
                self.at.x.min(self.center.x - out)
            };
            self.at = Point::new(x, y);
        }
    }
}

/// Where a line of words starts so that the middle of its letters is at a place, when it is turned.
fn under(p: Point, turn: f64, half: f64) -> Point {
    let (sin, cos) = turn.to_radians().sin_cos();
    Point::new(p.x + half * sin, p.y + half * cos)
}

/// Where things with these middles and heights go so that none touch, each as near to its place as the others let it.
fn apart(wanted: &[(f64, f64)]) -> Vec<f64> {
    let mut order: Vec<usize> = (0..wanted.len()).collect();
    order.sort_by(|&a, &b| wanted[a].0.total_cmp(&wanted[b].0));
    // Groups of neighbours that touch: the sum of where they want their common top to be, their number and their height.
    let mut groups: Vec<(f64, usize, f64)> = Vec::new();
    for &i in &order {
        let (middle, high) = wanted[i];
        let mut group = (middle - high / 2.0, 1, high);
        while let Some(&(sum, n, above)) = groups.last() {
            if sum / n as f64 + above <= group.0 / group.1 as f64 {
                break;
            }
            groups.pop();
            let moved = group.0 - group.1 as f64 * above;
            group = (sum + moved, n + group.1, above + group.2);
        }
        groups.push(group);
    }
    let mut places = vec![0.0; wanted.len()];
    let mut next = order.into_iter();
    for (sum, n, _) in groups {
        let mut top = sum / n as f64;
        for i in next.by_ref().take(n) {
            places[i] = top + wanted[i].1 / 2.0;
            top += wanted[i].1;
        }
    }
    places
}

impl Axes {
    /// A pie or a ring. The axes are hidden, and a unit gets as long up as it is across.
    ///
    /// Gives the numbers of the wedges among the artists; what is written is the artist after them.
    pub fn pie(&mut self, pie: Pie) -> Result<std::ops::Range<usize>> {
        let n = pie.values.len();
        let slices = wedges(&pie.values, pie.start, !pie.clockwise, pie.whole)?;
        for (what, len) in [("names", pie.names.len()), ("shares", pie.shares.len())] {
            if len > 0 {
                same_length(("the pie", n), (what, len))?;
            }
        }
        one_or_each("distances", pie.apart.len(), n)?;
        let positive = |v: f64| v > 0.0 && v.is_finite();
        if !positive(pie.radius) || !(0.0..1.0).contains(&pie.hole) {
            return Err(Error::value(
                "the radius of a pie is over 0, and its hole from 0 to less than 1",
            ));
        }
        self.settle();
        let first = self.artists.len();
        let mut words = Vec::new();
        for (i, slice) in slices.iter().enumerate() {
            let middle = slice.middle();
            let apart = pick(&pie.apart, i).unwrap_or(0.0) * pie.radius;
            let wedge = Wedge {
                center: [
                    pie.center[0] + apart * middle.cos(),
                    pie.center[1] + apart * middle.sin(),
                ],
                radius: pie.radius,
                hole: pie.hole,
                start: slice.start,
                end: slice.end,
                color: (!pie.colors.is_empty()).then(|| pie.colors[i % pie.colors.len()]),
                edge: pie.edge,
                dash: Dash::Solid,
                shadow: pie.shadow,
                hatch: pie
                    .hatches
                    .get(i % pie.hatches.len().max(1))
                    .cloned()
                    .flatten(),
                parted: n > 1 && apart == 0.0 && pie.edge.is_none(),
                common: Common {
                    label: pie.names.get(i).cloned().unwrap_or_default(),
                    ..self.common_of_more(1.0)
                },
            };
            words.push(WedgeWords {
                wedge: wedge.clone(),
                name: pie.names.get(i).cloned().unwrap_or_default(),
                share: pie.shares.get(i).cloned().unwrap_or_default(),
                name_font: pie.name_font.clone(),
                share_font: pie.share_font.clone(),
            });
            self.add(wedge);
        }
        let common = Common {
            label: String::new(),
            ..self.common_of_more(3.0)
        };
        self.next_series -= 1;
        // In a full pie the widest place is near the edge, in a ring it is the middle of the ring.
        let middle = if pie.hole > 0.0 {
            (1.0 + pie.hole) / 2.0
        } else {
            0.65
        };
        self.add(PieLabels {
            words,
            turned: pie.turned,
            name_distance: pie.name_distance,
            share_distance: pie.share_distance.unwrap_or(middle),
            common,
        });
        self.hide_axes = true;
        self.aspect = Some(1.0);
        Ok(first..first + n)
    }
}

impl Axes {
    /// More words for wedges that are in the chart already, by their numbers: `distance` radii from the middle, and beside the
    /// pie from 1 on.
    pub fn pie_label(
        &mut self,
        wedges: &[usize],
        words: Vec<String>,
        distance: f64,
    ) -> Result<&mut PieLabels> {
        same_length(("the pie", wedges.len()), ("labels", words.len()))?;
        let beside = distance >= 1.0;
        let mut all = Vec::new();
        for (i, words) in wedges.iter().zip(words) {
            let wedge = self.artists.get(*i).and_then(|a| a.get::<Wedge>());
            let wedge = wedge.ok_or_else(|| Error::value("these are not the wedges of a pie"))?;
            let (name, share) = if beside {
                (words, String::new())
            } else {
                (String::new(), words)
            };
            all.push(WedgeWords {
                wedge: wedge.clone(),
                name,
                share,
                name_font: Font::default(),
                share_font: Font::default(),
            });
        }
        Ok(self.add(PieLabels {
            words: all,
            turned: false,
            name_distance: beside.then_some(distance),
            share_distance: distance,
            common: Common::plain(3.0),
        }))
    }
}

impl Wedge {
    /// Its share of the whole circle.
    pub fn share(&self) -> f64 {
        (self.end - self.start) / TAU
    }

    fn on(&self, angle: f64, radius: f64) -> [f64; 2] {
        let r = self.radius * radius;
        [
            self.center[0] + r * angle.cos(),
            self.center[1] + r * angle.sin(),
        ]
    }

    /// Its outline, with `place` for every point.
    fn outline(&self, place: impl Fn([f64; 2]) -> Point) -> Path {
        let mut path = Path::new();
        let round = self.end - self.start > TAU - 1e-9;
        let mut go = |from: f64, to: f64, radius: f64, new: bool| {
            let at = |p: [f64; 2]| {
                let r = self.radius * radius;
                place([self.center[0] + r * p[0], self.center[1] + r * p[1]])
            };
            let (start, pieces) = arc(from, to);
            path.0.push(if new {
                Step::Move(at(start))
            } else {
                Step::Line(at(start))
            });
            let pieces = pieces.into_iter().map(|p| p.map(&at));
            path.0.extend(pieces.map(|[a, b, c]| Step::Cubic(a, b, c)));
            if new && round {
                path.0.push(Step::Close);
            }
        };
        go(self.start, self.end, 1.0, true);
        if self.hole > 0.0 {
            go(self.end, self.start, self.hole, round);
        } else if !round {
            path.0.push(Step::Line(place(self.center)));
        }
        if !round {
            path.0.push(Step::Close);
        }
        path
    }
}

impl Artist for Wedge {
    fn has_own_color(&self) -> bool {
        self.color.is_some()
    }

    fn common(&self) -> &Common {
        &self.common
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.common
    }

    fn extent(&self, axis: usize, _: Scope, extent: &mut Extent) {
        // The whole circle, so that a pie with a gap is no larger than another.
        if let Some(c) = self.center.get(axis) {
            extent.reach(c - self.radius);
            extent.reach(c + self.radius);
        } else {
            extent.add(0.0);
        }
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let key = self.common.zorder;
        if self.end - self.start < 1e-9 {
            return;
        }
        let place = |p: [f64; 2]| {
            let place = chart.place([p[0], p[1], 0.0], key);
            place.map_or(Point::default(), |p| p.0)
        };
        let corners = [-1.0, 1.0].map(|s| [0, 1].map(|i| self.center[i] + s * self.radius));
        let clip = chart.clip(corners.into_iter());
        let color = chart.area_color(self.color, &self.common);
        let edge = self
            .edge
            .filter(|e| e.1 > 0.0 && e.0.a > 0 && self.dash != Dash::None);
        let edge = edge.map(|(color, width)| Stroke {
            round: self.dash == Dash::Solid,
            dash: self.dash.lengths(width),
            ..Stroke::solid(color.fade(self.common.alpha), width)
        });
        if let Some(shadow) = self.shadow {
            let there = |p: [f64; 2]| place([p[0] + shadow.by[0], p[1] + shadow.by[1]]);
            let dark = |v: u8| (f64::from(v) * (1.0 - shadow.dark)).round() as u8;
            let Color { r, g, b, a } = color;
            let (r, g, b) = (dark(r), dark(g), dark(b));
            let shade = Color { r, g, b, a }.fade(shadow.alpha);
            let edge = shadow
                .edge
                .map(|(c, w)| Stroke::solid(c.fade(shadow.alpha), w));
            let under = Shape {
                stroke: edge,
                ..Shape::filled(self.outline(there), shade)
            };
            marks.push(key - 0.1, under);
        }
        let hatch = self.hatch.as_ref();
        marks.area(
            key,
            &self.outline(place),
            color,
            edge,
            hatch,
            clip.clone(),
            chart,
        );
        if self.parted && self.edge.is_none_or(|e| e.0.a == 0) {
            let mut sides = Path::new();
            for angle in [self.start, self.end] {
                let [a, b] = [self.hole, 1.0].map(|r| place(self.on(angle, r)));
                sides.extend(Path::segment(a, b));
            }
            // Over the neighbours too, whichever of them is drawn last.
            let line = Stroke::solid(chart.style.paper, 1.6 * chart.style.halo);
            marks.push(
                key + 1e-6,
                Shape {
                    clip: clip.clone(),
                    ..Shape::stroked(sides, line)
                },
            );
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let color = chart.area_color(self.color, &self.common);
        chart.sample_area(area, color, None, self.hatch.as_ref(), out);
    }
}

impl PieLabels {
    /// Where everything is written in a chart of this size.
    fn lay_out(&self, limits: &Limits, style: &Style, (w, h): (f64, f64)) -> Vec<Word> {
        let at =
            |p: [f64; 2]| Point::new(limits.unit(0, p[0]) * w, (1.0 - limits.unit(1, p[1])) * h);
        let mut words = Vec::new();
        let mut beside: Vec<Block> = Vec::new();
        for (i, part) in self.words.iter().enumerate() {
            let wedge = &part.wedge;
            let (middle, span) = (0.5 * (wedge.start + wedge.end), wedge.end - wedge.start);
            let center = at(wedge.center);
            let edge = at(wedge.on(middle, 1.0));
            let radius = (edge.x - center.x).hypot(edge.y - center.y);
            let (cos, sin) = ((edge.x - center.x) / radius, (edge.y - center.y) / radius);
            let size = part.share_font.points(style.text_size, style);
            let share = part
                .share_font
                .line(&part.share, size, Weight::SemiBold, style);
            let paint = |font: &Font| {
                let asked = font.color.is_some() || font.alpha.is_some();
                asked.then(|| font.paint(style.ink, style))
            };
            // Out from the middle, and never upside down.
            let out = middle.to_degrees().rem_euclid(360.0);
            let back = self.turned && (90.0..270.0).contains(&out);
            let turn = match self.turned {
                true if back => out - 180.0,
                true => out,
                false => 0.0,
            };
            // Its box against the chord of the wedge there, and against how deep the wedge is.
            let (tw, th) = (share.width + 4.0, CAP * size + 4.0);
            let chord = if span < TAU / 2.0 {
                2.0 * radius * self.share_distance * (span / 2.0).sin()
            } else {
                f64::INFINITY
            };
            let deep = radius * (1.0 - wedge.hole);
            let fits = if self.turned {
                th <= chord && tw <= deep
            } else {
                tw * sin.abs() + th * cos.abs() <= chord && tw * cos.abs() + th * sin.abs() <= deep
            };
            // Words that were given for this place only, and have no name to stand with, stay on it.
            let fits = fits || self.name_distance.is_none() && part.name.is_empty();
            let has_share = !part.share.is_empty() && span > 1e-9;
            if has_share && fits {
                let p = at(wedge.on(middle, self.share_distance));
                words.push(Word {
                    line: share,
                    at: under(p, turn, CAP * size / 2.0),
                    align: 0.5,
                    on: Some(i),
                    color: paint(&part.share_font),
                    turn,
                });
            }
            let mut text = match self.name_distance {
                Some(_) => part.name.clone(),
                None => String::new(),
            };
            if has_share && !fits {
                let gap = if text.is_empty() { "" } else { ", " };
                text = format!("{text}{gap}{}", part.share);
            }
            if text.is_empty() || span <= 1e-9 {
                continue;
            }
            let far = self.name_distance.unwrap_or(1.1) * radius;
            let (font, size) = (
                &part.name_font,
                part.name_font.points(style.text_size, style),
            );
            if self.turned {
                let p = Point::new(center.x + far * cos, center.y + far * sin);
                words.push(Word {
                    line: font.line(&text, size, Weight::Regular, style),
                    at: under(p, turn, CAP * size / 2.0),
                    align: if back { 1.0 } else { 0.0 },
                    on: None,
                    color: paint(font),
                    turn,
                });
                continue;
            }
            let lines = wrap(&text, size, font.cut(Weight::Regular, style), WIDEST * size);
            let high = ((lines.len() - 1) as f64 * LINE + CAP) * size;
            beside.push(Block {
                lines,
                high,
                // Over and under the pie it stands on the circle or hangs from it.
                at: Point::new(center.x + far * cos, center.y + (far + high / 2.0) * sin),
                center,
                far,
                right: cos >= 0.0,
                size,
                color: paint(font),
            });
        }
        for right in [true, false] {
            let side: Vec<&mut Block> = beside.iter_mut().filter(|b| b.right == right).collect();
            let wanted = side
                .iter()
                .map(|b| (b.at.y, b.high + (LINE - CAP) * b.size));
            let wanted: Vec<(f64, f64)> = wanted.collect();
            for (block, y) in side.into_iter().zip(apart(&wanted)) {
                block.move_to(y);
            }
        }
        for block in beside {
            // Over and under the pie words stand in the middle, beside it they start at it.
            let cos = (block.at.x - block.center.x) / block.far;
            let (size, color) = (block.size, block.color);
            let top = block.at.y - block.high / 2.0 + CAP * size;
            for (k, line) in block.lines.into_iter().enumerate() {
                words.push(Word {
                    line,
                    at: Point::new(block.at.x, top + k as f64 * LINE * size),
                    align: 0.5 - 0.5 * (2.5 * cos).clamp(-1.0, 1.0),
                    on: None,
                    color,
                    turn: 0.0,
                });
            }
        }
        words
    }
}

impl Artist for PieLabels {
    fn common(&self) -> &Common {
        &self.common
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.common
    }

    fn extent(&self, _: usize, _: Scope, _: &mut Extent) {}

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let r = chart.rect;
        for word in self.lay_out(chart.limits, chart.style, (r.w, r.h)) {
            let at = Point::new(r.x + word.at.x, r.y + word.at.y);
            let color = match word.on {
                Some(i) => {
                    let wedge = &self.words[i].wedge;
                    on(chart, chart.area_color(wedge.color, &wedge.common))
                }
                None => chart.style.ink,
            };
            let color = word.color.unwrap_or(color).fade(self.common.alpha);
            if let Some(shape) = word.line.shape(color) {
                let back = Point::new(-word.align * word.line.width, 0.0);
                let shape = shape.moved(1.0, 0.0, back).moved(1.0, word.turn, at);
                let wedge = word.on.map(|i| &self.words[i].wedge);
                if let Some(wedge) = wedge.filter(|w| w.hatch.is_some()) {
                    let ground = chart.area_color(wedge.color, &wedge.common);
                    marks.push(self.common.zorder, behind(&shape, ground));
                }
                marks.push(self.common.zorder, shape);
            }
        }
    }

    fn sample(&self, _: &Chart, _: Rect, _: &mut Vec<Shape>) {}

    fn room(&self, limits: &Limits, style: &Style, (w, h): (f64, f64)) -> [f64; 4] {
        // The pie takes the largest square, at the left and in the middle of the height.
        let span = [0, 1].map(|i| (limits.ends[i].1 - limits.ends[i].0).abs());
        let unit = (w / span[0]).min(h / span[1]);
        let (rw, rh) = (span[0] * unit, span[1] * unit);
        let top = (h - rh) / 2.0;
        // How far the words reach beyond that square, and how much room there is beside it.
        let mut beyond = [0.0_f64; 4];
        for word in self.lay_out(limits, style, (rw, rh)) {
            let size = word.line.size();
            let (sin, cos) = word.turn.to_radians().sin_cos();
            let (from, to) = (
                -word.align * word.line.width,
                (1.0 - word.align) * word.line.width,
            );
            let corners = [(from, 0.25), (to, 0.25), (from, -CAP), (to, -CAP)].map(|(x, y)| {
                let y = y * size;
                Point::new(word.at.x + x * cos + y * sin, word.at.y - x * sin + y * cos)
            });
            let most = |of: fn(&Point) -> f64| corners.iter().map(of).fold(f64::MIN, f64::max);
            let reach = [
                most(|p| -p.x),
                most(|p| -p.y),
                most(|p| p.x) - rw,
                most(|p| p.y) - rh,
            ];
            for (beyond, reach) in beyond.iter_mut().zip(reach) {
                *beyond = beyond.max(reach);
            }
        }
        let free = [0.0, top, w - rw, top];
        // Less room makes the pie smaller only once nothing is free, so all of it is asked for, or none.
        std::array::from_fn(|i| if beyond[i] <= free[i] { 0.0 } else { beyond[i] })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_that_touch_are_moved_apart() {
        assert_eq!(apart(&[(50.0, 10.0), (10.0, 10.0)]), [50.0, 10.0]);
        assert_eq!(apart(&[(20.0, 10.0), (20.0, 10.0)]), [15.0, 25.0]);
        assert_eq!(apart(&[(0.0, 30.0), (1.0, 10.0)]), [-9.5, 10.5]);
        assert!(apart(&[]).is_empty());
    }
}
