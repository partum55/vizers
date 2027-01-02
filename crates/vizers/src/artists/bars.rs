use super::{
    Artist, BarLabels, Common, Scope, common_setters, one_or_each, pick, pick_hatch, same_length,
};
use crate::axes::Axes;
use crate::color::{Color, Paint};
use crate::data::{Bins, Data, Histogram, histogram};
use crate::error::Result;
use crate::geom::{Path, Point, Rect};
use crate::hatch::Hatch;
use crate::layout::{Chart, Extent, Limits, Marks, Place};
use crate::scale::Scale;
use crate::scene::{Shape, Stroke};
use crate::style::{Dash, Style};
use crate::tween;

/// Bars, each from `bottom` by `height`: upright, or `sideways`.
#[derive(Clone, Debug, PartialEq)]
pub struct Bars {
    /// The middles.
    pub x: Vec<f64>,
    pub height: Vec<f64>,
    pub bottom: Vec<f64>,
    /// One for all bars or one for each; empty for the width of the style.
    pub width: Vec<f64>,
    /// Whether `x` is the left edges.
    pub from_edge: bool,
    /// One for all bars, or one for each.
    pub colors: Vec<Paint>,
    /// The colour of a line around each bar, and its width in points.
    pub edge: Option<(Color, f64)>,
    /// Whether the bars touch, as in a histogram.
    pub touching: bool,
    /// Whether the bars lie: `x` is then where they are on the `y` axis, and `height` how far they go across.
    pub sideways: bool,
    /// The room that each bar has on its axis, where that is not the distance of two: bars of several series stand between
    /// each other.
    pub room: Option<f64>,
    /// Lines around the bars where each has its own: colour and width. They win over `edge`.
    pub edges: Vec<(Color, f64)>,
    /// Of the lines around the bars.
    pub dash: Dash,
    /// Whether nothing is inside, and the colour is that of the line around them.
    pub hollow: bool,
    /// One for all bars, or one for each.
    pub hatches: Vec<Option<Hatch>>,
    pub labels: Vec<BarLabels>,
    /// How far what is drawn at the end of each bar goes on, such as the bar of its error.
    pub(super) beyond: Vec<f64>,
    pub common: Common,
}

common_setters!(Bars);

impl Bars {
    pub fn color(&mut self, color: impl Into<Paint>) -> &mut Self {
        self.colors = vec![color.into()];
        self
    }

    /// A colour for each bar.
    pub fn colors(&mut self, colors: Vec<Paint>) -> Result<&mut Self> {
        one_or_each("colours", colors.len(), self.x.len())?;
        self.colors = colors;
        Ok(self)
    }

    /// A line around each bar, and its width in points.
    pub fn edge(&mut self, color: Color, width: f64) -> &mut Self {
        self.edge = Some((color, width));
        self
    }

    /// A line around each bar with its own colour and width.
    pub fn edges(&mut self, edges: Vec<(Color, f64)>) -> Result<&mut Self> {
        one_or_each("edges", edges.len(), self.x.len())?;
        self.edges = edges;
        Ok(self)
    }

    /// A pattern on all bars.
    pub fn hatch(&mut self, hatch: Hatch) -> &mut Self {
        self.hatches = vec![Some(hatch)];
        self
    }

    /// A pattern for each bar.
    pub fn hatches(&mut self, hatches: Vec<Option<Hatch>>) -> Result<&mut Self> {
        one_or_each("hatches", hatches.len(), self.x.len())?;
        self.hatches = hatches;
        Ok(self)
    }

    /// The colour of a bar, the line around it, and the pattern on it.
    fn look(&self, i: usize, chart: &Chart) -> (Color, Option<Stroke>, Option<&Hatch>) {
        let color = chart.area_color(pick(&self.colors, i), &self.common);
        let own = self.hollow.then_some((color, 1.2));
        let edge = pick(&self.edges, i)
            .or(self.edge)
            .or(own)
            .filter(|e| e.1 > 0.0 && e.0.a > 0);
        let edge = edge.map(|(color, width)| Stroke {
            dash: self.dash.lengths(width),
            ..Stroke::solid(color.fade(self.common.alpha), width)
        });
        let edge = edge.filter(|_| self.dash != Dash::None);
        let color = if self.hollow { color.fade(0.0) } else { color };
        (color, edge, pick_hatch(&self.hatches, i))
    }

    /// The width of all bars, in units of the axis.
    pub fn width(&mut self, width: f64) -> &mut Self {
        self.width = vec![width];
        self
    }

    /// A width for each bar.
    pub fn widths(&mut self, widths: Vec<f64>) -> Result<&mut Self> {
        one_or_each("widths", widths.len(), self.x.len())?;
        self.width = widths;
        Ok(self)
    }

    /// Other heights for the same bars.
    pub fn set_heights(&mut self, height: Vec<f64>) -> Result<()> {
        same_length(("the bars", self.x.len()), ("the heights", height.len()))?;
        self.height = height;
        Ok(())
    }

    /// Where the bars start: the tops of the ones they are stacked on.
    pub fn bottom(&mut self, bottom: Vec<f64>) -> Result<&mut Self> {
        one_or_each("bottoms", bottom.len(), self.x.len())?;
        self.bottom = bottom;
        Ok(self)
    }

    /// Where a bar ends, along its length.
    pub fn end(&self, i: usize) -> f64 {
        pick(&self.bottom, i).unwrap_or(0.0) + self.height[i]
    }

    /// The middle of a bar on the axis that it stands on.
    pub(super) fn middle(&self, i: usize) -> f64 {
        let width = pick(&self.width, i).unwrap_or(Style::simple().bar_width);
        self.x[i] + if self.from_edge { width / 2.0 } else { 0.0 }
    }

    /// The least distance between two bars on the scale of their axis.
    pub(crate) fn step(&self, scale: &Scale) -> f64 {
        let at: Vec<f64> = self.x.iter().map(|x| scale.forward(*x)).collect();
        let steps = at.windows(2).map(|w| (w[1] - w[0]).abs());
        let steps = steps.filter(|d| *d > 0.0 && d.is_finite());
        steps.reduce(f64::min).unwrap_or(match scale {
            Scale::Linear => 1.0,
            // As wide as to double the number, or a part of the axis that is seen.
            _ => 0.3,
        })
    }

    /// The left edge, the right edge, the bottom and the top of every bar, as they are drawn. `scale` is that of the axis that
    /// they stand on: where no width was given, all are equally wide on the page.
    pub fn rects(&self, style: &Style, scale: &Scale) -> Vec<[f64; 4]> {
        let usual = style.bar_width * self.step(scale);
        let one = |i: usize| {
            let (x, width) = (self.x[i], pick(&self.width, i));
            let (left, right) = match width {
                Some(width) if self.from_edge => (x, x + width),
                Some(width) => (x - width / 2.0, x + width / 2.0),
                None if *scale == Scale::Linear && self.from_edge => (x, x + usual),
                None if *scale == Scale::Linear => (x - usual / 2.0, x + usual / 2.0),
                None => {
                    let at = scale.forward(x);
                    let from = if self.from_edge { at } else { at - usual / 2.0 };
                    (scale.back(from), scale.back(from + usual))
                }
            };
            let bottom = pick(&self.bottom, i).unwrap_or(0.0);
            let top = bottom + self.height[i];
            if self.sideways {
                [bottom, top, left, right]
            } else {
                [left, right, bottom, top]
            }
        };
        (0..self.x.len()).map(one).collect()
    }
}

impl Axes {
    /// Bars of these heights, in the middle over `x`. One height does for all.
    pub fn bar(&mut self, x: impl Into<Data>, height: impl Into<Data>) -> Result<&mut Bars> {
        let x = x.into();
        let height = height.into().for_all(x.len());
        let (x, height) = self.numbers(x, height)?;
        Ok(self.add_bars(x, height))
    }

    /// Bars that lie, at `y` on the axis of names, from zero to `width`.
    pub fn barh(&mut self, y: impl Into<Data>, width: impl Into<Data>) -> Result<&mut Bars> {
        let y = y.into();
        let width = width.into().for_all(y.len());
        let (width, y) = self.numbers(width, y)?;
        let bars = self.add_bars(y, width);
        bars.sideways = true;
        Ok(bars)
    }

    /// How often values fall into each bin, as bars. Gives the counts too.
    pub fn hist(&mut self, data: impl Into<Data>, bins: Bins) -> Result<(Histogram, &mut Bars)> {
        let data = self.x.place(data.into());
        self.hist_in(&data, &bins, None, false)
    }

    /// The same for the values in a range, and with `density` as parts of an area of 1.
    pub fn hist_in(
        &mut self,
        data: &[f64],
        bins: &Bins,
        range: Option<(f64, f64)>,
        density: bool,
    ) -> Result<(Histogram, &mut Bars)> {
        let histogram = histogram(data, bins, range, density)?;
        let bars = self.hist_bars(&histogram);
        Ok((histogram, bars))
    }

    /// The bars of a histogram that is counted already.
    pub fn hist_bars(&mut self, histogram: &Histogram) -> &mut Bars {
        let edges = histogram.edges.windows(2);
        let (middles, widths) = edges.map(|e| ((e[0] + e[1]) / 2.0, e[1] - e[0])).unzip();
        let bars = self.add_bars(middles, histogram.counts.clone());
        bars.width = widths;
        bars.touching = true;
        bars
    }

    fn add_bars(&mut self, x: Vec<f64>, height: Vec<f64>) -> &mut Bars {
        let common = self.common(1.0);
        let (bottom, width, colors, edge) = Default::default();
        let (edges, dash, hatches, labels) = Default::default();
        self.add(Bars {
            x,
            height,
            bottom,
            width,
            from_edge: false,
            colors,
            edge,
            touching: false,
            sideways: false,
            room: None,
            edges,
            dash,
            hollow: false,
            hatches,
            labels,
            beyond: Vec::new(),
            common,
        })
    }
}

impl Artist for Bars {
    fn common(&self) -> &Common {
        &self.common
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.common
    }

    fn has_own_color(&self) -> bool {
        !self.colors.is_empty()
    }

    fn extent(&self, axis: usize, scope: Scope, extent: &mut Extent) {
        // Whole numbers are judged by what was given, not by the edges.
        let along = usize::from(self.sideways);
        let given = if axis == along { &self.x } else { &self.height };
        given.iter().for_each(|&v| extent.add_whole(v));
        if axis > 1 {
            extent.reach(0.0);
        }
        // Asked about the other axis, the width of the bars does not matter.
        let scale = if axis == along {
            scope.scale
        } else {
            &Scale::Linear
        };
        for [left, right, bottom, top] in self.rects(scope.style, scale) {
            match axis {
                0 => [left, right].into_iter().for_each(|v| extent.reach(v)),
                1 => [bottom, top].into_iter().for_each(|v| extent.reach(v)),
                _ => {}
            }
        }
        if axis == along && !self.touching && !self.from_edge {
            // Half a step beside the first and the last bar.
            let room = self.room.filter(|_| *scale == Scale::Linear);
            let half = room.unwrap_or_else(|| self.step(scale)) / 2.0;
            for x in &self.x {
                let at = scale.forward(*x);
                for v in [at - half, at + half] {
                    extent.around(scale.back(v));
                }
            }
        }
        if axis != along {
            extent.to_zero();
            extent.margin(0.05);
        }
        extent.room_for_names();
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let scale = chart.limits.scale(usize::from(self.sideways));
        for (i, b) in self.rects(chart.style, scale).into_iter().enumerate() {
            let corners = [
                [b[0], b[2], 0.0],
                [b[1], b[2], 0.0],
                [b[1], b[3], 0.0],
                [b[0], b[3], 0.0],
            ];
            let places: Vec<Place> = corners
                .iter()
                .filter_map(|&c| chart.place(c, self.common.zorder))
                .collect();
            if places.len() < 4 || self.height[i] == 0.0 {
                continue;
            }
            let mut points: Vec<Point> = places.iter().map(|p| p.0).collect();
            // A sliver of the slide between neighbours.
            let inset = |from: f64, to: f64| match (to - from).abs() {
                d if d > 3.0 => 0.5 * (to - from).signum(),
                _ => 0.0,
            };
            let beside = self.touching && chart.space.is_flat() && !chart.space.is_round();
            if beside && self.sideways {
                let inset = inset(points[0].y, points[3].y);
                for (k, p) in points.iter_mut().enumerate() {
                    p.y += if k < 2 { inset } else { -inset };
                }
            } else if beside {
                let inset = inset(points[0].x, points[1].x);
                for (k, p) in points.iter_mut().enumerate() {
                    p.x += if k == 0 || k == 3 { inset } else { -inset };
                }
            }
            let path = match chart.outline(&corners.map(|c| [c[0], c[1]])) {
                Some(path) if chart.space.is_round() => path,
                _ => Path::polygon(&points),
            };
            let (color, edge, hatch) = self.look(i, chart);
            let clip = chart.clip([[b[0], b[2]], [b[1], b[3]]].into_iter());
            let key = places.iter().map(|p| p.1).sum::<f64>() / 4.0;
            marks.area(key, &path, color, edge, hatch, clip, chart);
        }
        self.draw_labels(chart, marks);
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let (color, edge, hatch) = self.look(0, chart);
        chart.sample_area(area, color, edge, hatch, out);
    }

    fn room(&self, limits: &Limits, style: &Style, size: (f64, f64)) -> [f64; 4] {
        self.labels_room(limits, style, size)
    }

    fn obstacles(&self, chart: &Chart, out: &mut Vec<Rect>) {
        let scale = chart.limits.scale(usize::from(self.sideways));
        for b in self.rects(chart.style, scale) {
            let corner = |x, y| chart.place([x, y, 0.0], 0.0).map(|p| p.0);
            if let (Some(a), Some(b)) = (corner(b[0], b[2]), corner(b[1], b[3])) {
                out.push(Rect::from_corners(a, b));
            }
        }
    }

    fn between(
        &self,
        to: &(dyn Artist + 'static),
        t: f64,
        style: &Style,
    ) -> Option<Box<dyn Artist>> {
        Some(Box::new(tween::bars(self, to.get()?, t, style)))
    }

    fn stands_on_zero(&self) -> bool {
        true
    }

    fn is_sideways(&self) -> bool {
        self.sideways
    }
}
