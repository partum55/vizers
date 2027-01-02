//! What is written on bars, or at their ends.

use super::group::on;
use super::{Bars, Guide, one_or_each, pick};
use crate::color::Color;
use crate::error::Result;
use crate::font::Font;
use crate::geom::{Point, Rect};
use crate::layout::{Chart, Limits, Marks};
use crate::scene::{Shape, Stroke};
use crate::style::Style;
use crate::text::{CAP, Line, Weight};
use crate::written::Written;

/// Words for the bars of one call, one for each.
#[derive(Clone, Debug, PartialEq)]
pub struct BarLabels {
    /// What is written; `None` for the height of the bar, without what it stands on. Bars without one have that too.
    pub words: Vec<Option<String>>,
    /// How values are written.
    pub format: Written,
    /// Whether they stand on the bars, and not at the ends.
    pub on_bars: bool,
    /// From the end of the bar, or from its middle, in points: one for all or one for each.
    pub gaps: Vec<f64>,
    pub font: Font,
    /// In degrees against the clock. Without it words that are too wide for their bars go up.
    pub turn: Option<f64>,
}

impl BarLabels {
    /// The values, at the ends of the bars.
    pub fn new() -> Self {
        Self {
            words: Vec::new(),
            format: Written::plain(),
            on_bars: false,
            gaps: Vec::new(),
            font: Font::default(),
            turn: None,
        }
    }

    /// The values, on the bars.
    pub fn on_bars() -> Self {
        Self {
            on_bars: true,
            ..Self::new()
        }
    }

    pub fn words<S: Into<String>>(mut self, words: impl IntoIterator<Item = S>) -> Self {
        self.words = words.into_iter().map(|w| Some(w.into())).collect();
        self
    }

    /// Writes values with a format such as `%.1f` or `{:,.0f} €`.
    pub fn format(mut self, format: &str) -> Result<Self> {
        self.format = Written::parse(format, &[""])?;
        Ok(self)
    }

    pub fn font(mut self, font: Font) -> Self {
        self.font = font;
        self
    }
}

impl Default for BarLabels {
    fn default() -> Self {
        Self::new()
    }
}

/// A label that has its place, from the left top corner of the chart.
struct Placed {
    line: Line,
    /// Its middle.
    middle: Point,
    turn: f64,
    bar: usize,
}

/// Smaller than this, of their size, words do not get to fit in.
const LEAST: f64 = 0.72;

/// Words drawn wider in the colour of what they stand on, to go under them.
pub(super) fn behind(words: &Shape, ground: Color) -> Shape {
    Shape {
        stroke: Some(Stroke {
            round: true,
            ..Stroke::solid(ground, 6.0)
        }),
        ..Shape::filled(words.path.clone(), ground)
    }
}

/// Whether a line across the chart goes through these words.
fn crossed(chart: &Chart, words: Rect) -> bool {
    let mut guides = chart.ax.artists.iter().filter_map(|a| a.get::<Guide>());
    guides.any(|guide| {
        let at = chart.limits.unit(usize::from(!guide.upright), guide.from);
        let (at, lo, hi) = if guide.upright {
            (chart.rect.x + at * chart.rect.w, words.x, words.right())
        } else {
            (
                chart.rect.bottom() - at * chart.rect.h,
                words.y,
                words.bottom(),
            )
        };
        guide.to.is_none() && guide.common.visible && (lo - 1.5..=hi + 1.5).contains(&at)
    })
}

impl Bars {
    /// Writes something on each bar or at its end. Several calls go together: a share on the bar and a sum above it.
    pub fn labels(&mut self, labels: BarLabels) -> Result<&mut Self> {
        one_or_each("distances", labels.gaps.len(), self.x.len())?;
        self.labels.push(labels);
        Ok(self)
    }

    /// What is written for a bar.
    pub fn words_of(&self, labels: &BarLabels, i: usize) -> String {
        let value = self.height[i];
        match labels.words.get(i).cloned().flatten() {
            Some(words) => words,
            None if value.is_finite() => labels.format.write(value),
            None => String::new(),
        }
    }

    fn lay_out(
        &self,
        labels: &BarLabels,
        limits: &Limits,
        style: &Style,
        (w, h): (f64, f64),
    ) -> Vec<Placed> {
        let across = usize::from(self.sideways);
        let size = labels.font.points(style.text_size, style);
        let weight = if labels.on_bars {
            Weight::Regular
        } else {
            Weight::SemiBold
        };
        let (along_w, value_w) = if self.sideways { (h, w) } else { (w, h) };
        let rects = self.rects(style, limits.scale(across));
        let mut found = Vec::new();
        for i in (0..self.x.len()).filter(|&i| self.height[i].is_finite() && self.x[i].is_finite())
        {
            let words = self.words_of(labels, i);
            if words.is_empty() {
                continue;
            }
            let [left, right, bottom, top] = rects[i];
            let (sides, ends) = if self.sideways {
                ([bottom, top], [left, right])
            } else {
                ([left, right], [bottom, top])
            };
            let sides = sides.map(|v| limits.unit(across, v) * along_w);
            let way = if self.height[i] < 0.0 { -1.0 } else { 1.0 };
            let beyond = self.beyond.get(i).copied().unwrap_or(0.0);
            let beyond = if labels.on_bars { 0.0 } else { way * beyond };
            let ends = [ends[0], ends[1] + beyond];
            let ends = ends.map(|v| limits.unit(1 - across, v) * value_w);
            let line = labels.font.line(&words, size, weight, style);
            found.push((i, line, sides, ends));
        }
        // How much room there is for each from side to side: the bar itself, or as far as its neighbours let it.
        let mut middles: Vec<f64> = found.iter().map(|f| (f.2[0] + f.2[1]) / 2.0).collect();
        middles.sort_by(f64::total_cmp);
        let steps = middles.windows(2).map(|p| p[1] - p[0]);
        let step = steps.filter(|d| *d > 1e-6).fold(along_w, f64::min);
        // All have one size and one direction, or it would look as if some said something else.
        let (mut scale, mut turn) = (1.0_f64, labels.turn.unwrap_or(0.0));
        if !self.sideways && labels.turn.is_none() {
            let fits = found.iter().map(|(_, line, sides, _)| {
                let room = if labels.on_bars {
                    (sides[1] - sides[0]).abs() - 2.0
                } else {
                    step - 3.0
                };
                room / line.width.max(1.0)
            });
            scale = fits.fold(1.0, f64::min);
            if scale < LEAST {
                (scale, turn) = (1.0, 90.0);
            }
        }
        if labels.font.size.is_some() {
            scale = 1.0;
        }
        let mut placed = Vec::new();
        for (i, mut line, sides, ends) in found {
            line.shrink(scale);
            let (sin, cos) = turn.to_radians().sin_cos();
            let (wide, high) = (line.width, line.high().max(CAP * size * scale));
            let long = if self.sideways {
                wide * cos.abs() + high * sin.abs()
            } else {
                wide * sin.abs() + high * cos.abs()
            };
            // Words on a bar that is too short for them would be read as those of its neighbour.
            if labels.on_bars && labels.turn.is_none() && long > (ends[1] - ends[0]).abs() {
                continue;
            }
            // Away from where the bar starts.
            let way = if ends[1] < ends[0] { -1.0 } else { 1.0 };
            let gap = pick(&labels.gaps, i);
            let value = if labels.on_bars {
                (ends[0] + ends[1]) / 2.0 + way * gap.unwrap_or(0.0)
            } else {
                ends[1] + way * (gap.unwrap_or(0.35 * size) + long / 2.0)
            };
            let along = (sides[0] + sides[1]) / 2.0;
            let shown = |v: f64, most: f64| v > -0.5 && v < most + 0.5;
            let end = if labels.on_bars { value } else { ends[1] };
            if !shown(along, along_w) || !shown(end, value_w) {
                continue;
            }
            let middle = if self.sideways {
                Point::new(value, h - along)
            } else {
                Point::new(along, h - value)
            };
            placed.push(Placed {
                line,
                middle,
                turn,
                bar: i,
            });
        }
        placed
    }

    pub(super) fn draw_labels(&self, chart: &Chart, marks: &mut Marks) {
        if !chart.space.is_flat() {
            return;
        }
        let r = chart.rect;
        for labels in &self.labels {
            for label in self.lay_out(labels, chart.limits, chart.style, (r.w, r.h)) {
                let usual = if labels.on_bars {
                    let color = chart.area_color(pick(&self.colors, label.bar), &self.common);
                    on(chart, color)
                } else {
                    chart.style.ink
                };
                let color = labels.font.paint(usual, chart.style);
                let (sin, cos) = label.turn.to_radians().sin_cos();
                let down = label.line.middle();
                let at = Point::new(
                    r.x + label.middle.x + down * sin,
                    r.y + label.middle.y + down * cos,
                );
                let back = Point::new(-label.line.width / 2.0, 0.0);
                // On pale bars they can still be read. They go when the bars go.
                let alpha = (10.0 * self.common.alpha).min(1.0);
                if let Some(shape) = label.line.shape(color.fade(alpha)) {
                    let shape = shape.moved(1.0, 0.0, back).moved(1.0, label.turn, at);
                    // Lines under the words are broken: those of a pattern, or a guide that goes through them.
                    let ground = if !labels.on_bars {
                        let bounds = shape.path.bounds().unwrap_or_default();
                        crossed(chart, bounds).then_some(chart.style.paper)
                    } else {
                        let hatched = super::pick_hatch(&self.hatches, label.bar).is_some();
                        let paint = pick(&self.colors, label.bar);
                        hatched.then(|| chart.area_color(paint, &self.common))
                    };
                    let halo = ground.map(|ground| behind(&shape, ground));
                    halo.into_iter()
                        .for_each(|s| marks.push(self.common.zorder + 2.5, s));
                    marks.push(self.common.zorder + 2.5, shape);
                }
            }
        }
    }

    /// How far the labels reach beyond a chart of this size.
    pub(super) fn labels_room(
        &self,
        limits: &Limits,
        style: &Style,
        (w, h): (f64, f64),
    ) -> [f64; 4] {
        let mut room = [0.0_f64; 4];
        for labels in self.labels.iter().filter(|l| !l.on_bars) {
            for label in self.lay_out(labels, limits, style, (w, h)) {
                let (sin, cos) = label.turn.to_radians().sin_cos();
                let (wide, high) = (label.line.width, label.line.high());
                let half_w = (wide * cos.abs() + high * sin.abs()) / 2.0;
                let half_h = (wide * sin.abs() + high * cos.abs()) / 2.0;
                let Point { x, y } = label.middle;
                let reach = [half_w - x, half_h - y, x + half_w - w, y + half_h - h];
                for (room, reach) in room.iter_mut().zip(reach) {
                    *room = room.max(reach);
                }
            }
        }
        room
    }
}
