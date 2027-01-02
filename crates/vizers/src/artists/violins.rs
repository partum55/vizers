use super::boxes::LineLook;
use super::group::{self, Row, edge, on};
use super::{Artist, Common, Scope, common_setters, one_or_each, pick, pick_hatch, same_length};
use crate::axes::Axes;
use crate::color::{Color, Paint};
use crate::error::Result;
use crate::geom::{Path, Point, Rect};
use crate::hatch::Hatch;
use crate::layout::{Chart, Extent, Marks};
use crate::scene::{Shape, Stroke};
use crate::stat::{Bandwidth, ViolinStats, violin_stats};
use crate::style::Marker;

/// Which halves of a violin are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    #[default]
    Both,
    /// Toward the start of the axis.
    Low,
    High,
}

/// Violins, one for each group of values: each is as wide as its values are dense.
#[derive(Clone, Debug, PartialEq)]
pub struct Violins {
    groups: Vec<Vec<f64>>,
    /// One for all, or one for each.
    bandwidth: Vec<Bandwidth>,
    points: usize,
    /// For each group; empty for none.
    quantiles: Vec<Vec<f64>>,
    stats: Vec<Option<ViolinStats>>,
    /// Where the violins stand: 1, 2, ... at first.
    pub at: Vec<f64>,
    /// Their names at the axis, in place of the numbers of their places.
    pub names: Vec<String>,
    /// Whether the axis has a mark for each of them.
    pub ticks: bool,
    /// The greatest width, one for all or one for each; empty for one that follows the style.
    pub width: Vec<f64>,
    /// One for all or one for each.
    pub colors: Vec<Paint>,
    /// The colours of a line around the body, one for all or one for each; empty for none.
    pub edges: Vec<Option<Color>>,
    /// Of the lines and marks inside and at the ends.
    pub line_color: Option<Paint>,
    /// The looks of the lines of each [`ViolinPart`], in their order, where that is not the usual one.
    looks: [LineLook; 4],
    /// One for all violins, or one for each.
    pub hatches: Vec<Option<Hatch>>,
    pub edge_width: Option<f64>,
    /// The same for each, where one differs.
    pub edge_widths: Vec<Option<f64>>,
    pub sideways: bool,
    pub side: Side,
    /// Whether the median is marked: between the quartiles in a whole violin, by a line in half of one.
    pub median: bool,
    pub mean: bool,
    /// Whether the least and the greatest value are marked by a line.
    pub ends: bool,
    pub common: Common,
}

common_setters!(Violins);

/// A kind of line or mark in violins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViolinPart {
    /// At the least and the greatest value.
    Ends,
    Quantiles,
    Median,
    Mean,
}

impl Violins {
    /// What was found in each group.
    pub fn stats(&self) -> &[Option<ViolinStats>] {
        &self.stats
    }

    fn count_again(&mut self) -> Result<&mut Self> {
        let none = Vec::new();
        let stats = self.groups.iter().enumerate().map(|(i, g)| {
            let quantiles = self.quantiles.get(i).unwrap_or(&none);
            if g.is_empty() {
                return Ok(self.stats[i].clone());
            }
            let bandwidth = pick(&self.bandwidth, i).unwrap_or_default();
            violin_stats(g, bandwidth, self.points, quantiles)
        });
        self.stats = stats.collect::<Result<_>>()?;
        Ok(self)
    }

    pub fn bandwidth(&mut self, bandwidth: Bandwidth) -> Result<&mut Self> {
        self.bandwidths(vec![bandwidth])
    }

    /// A bandwidth for each violin.
    pub fn bandwidths(&mut self, bandwidths: Vec<Bandwidth>) -> Result<&mut Self> {
        one_or_each("bandwidths", bandwidths.len(), self.groups.len())?;
        self.bandwidth = bandwidths;
        self.count_again()
    }

    /// The look of the lines or marks of one kind.
    pub fn part(&mut self, part: ViolinPart) -> &mut LineLook {
        &mut self.looks[part as usize]
    }

    /// At how many places the density is taken: 100 at first.
    pub fn points(&mut self, points: usize) -> Result<&mut Self> {
        self.points = points;
        self.count_again()
    }

    /// Lines at these quantiles, from 0 to 1, for each group.
    pub fn quantiles(&mut self, quantiles: Vec<Vec<f64>>) -> Result<&mut Self> {
        same_length(
            ("quantiles", quantiles.len()),
            ("violinplot", self.groups.len()),
        )?;
        self.quantiles = quantiles;
        self.count_again()
    }

    pub fn at(&mut self, at: Vec<f64>) -> Result<&mut Self> {
        same_length(("positions", at.len()), ("violinplot", self.groups.len()))?;
        self.at = at;
        Ok(self)
    }

    /// A name for each group, written at the axis.
    pub fn names<S: Into<String>>(
        &mut self,
        names: impl IntoIterator<Item = S>,
    ) -> Result<&mut Self> {
        let names: Vec<String> = names.into_iter().map(Into::into).collect();
        group::one_for_each_group(names.len(), self.groups.len())?;
        self.names = names;
        Ok(self)
    }

    pub fn widths(&mut self, widths: Vec<f64>) -> Result<&mut Self> {
        one_or_each("widths", widths.len(), self.groups.len())?;
        self.width = widths;
        Ok(self)
    }

    pub fn color(&mut self, color: impl Into<Paint>) -> &mut Self {
        self.colors = vec![color.into()];
        self
    }

    /// A colour for each violin.
    pub fn colors(&mut self, colors: Vec<Paint>) -> Result<&mut Self> {
        one_or_each("colours", colors.len(), self.groups.len())?;
        self.colors = colors;
        Ok(self)
    }

    /// Lays the violins down.
    pub fn sideways(&mut self) -> &mut Self {
        self.sideways = true;
        self
    }

    /// Draws half of each, so that two can stand back to back.
    pub fn side(&mut self, side: Side) -> &mut Self {
        self.side = side;
        self
    }

    fn row(&self) -> Row<'_> {
        Row {
            at: &self.at,
            sideways: self.sideways,
        }
    }
}

impl Axes {
    /// A violin for each group. What is not finite is left out.
    pub fn violinplot(&mut self, groups: Vec<Vec<f64>>) -> Result<&mut Violins> {
        let stats = groups
            .iter()
            .map(|g| violin_stats(g, Bandwidth::default(), 100, &[]));
        let stats = stats.collect::<Result<_>>()?;
        Ok(self.add_violins(groups, stats))
    }

    /// Violins of statistics that were found before. Widths may have any scale; quartiles that are not known are NaN.
    pub fn violin(&mut self, stats: Vec<ViolinStats>) -> Result<&mut Violins> {
        let mut shown = Vec::new();
        for mut s in stats {
            same_length(("coords", s.at.len()), ("vals", s.width.len()))?;
            let widest = s.width.iter().copied().fold(0.0, f64::max);
            s.width
                .iter_mut()
                .for_each(|w| *w /= widest.max(f64::MIN_POSITIVE));
            shown.push((!s.at.is_empty()).then_some(s));
        }
        let groups = vec![Vec::new(); shown.len()];
        Ok(self.add_violins(groups, shown))
    }

    fn add_violins(
        &mut self,
        groups: Vec<Vec<f64>>,
        stats: Vec<Option<ViolinStats>>,
    ) -> &mut Violins {
        let common = self.common(1.0);
        self.add(Violins {
            at: (1..=groups.len()).map(|i| i as f64).collect(),
            names: Vec::new(),
            ticks: true,
            groups,
            bandwidth: vec![Bandwidth::default()],
            points: 100,
            quantiles: Vec::new(),
            stats,
            width: Vec::new(),
            colors: Vec::new(),
            line_color: None,
            looks: Default::default(),
            hatches: Vec::new(),
            edges: Vec::new(),
            edge_width: None,
            edge_widths: Vec::new(),
            sideways: false,
            side: Side::Both,
            median: true,
            mean: false,
            ends: false,
            common,
        })
    }
}

/// How wide a violin is at a value, as a share of the widest place.
fn width_at(s: &ViolinStats, value: f64) -> f64 {
    let i = s.at.partition_point(|v| *v < value);
    let Some((&b, j)) = s.at.get(i).zip(i.checked_sub(1)) else {
        return s.width[i.min(s.width.len() - 1)];
    };
    let t = (value - s.at[j]) / (b - s.at[j]);
    s.width[j] + t * (s.width[i] - s.width[j])
}

impl Artist for Violins {
    fn common(&self) -> &Common {
        &self.common
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.common
    }

    fn has_own_color(&self) -> bool {
        !self.colors.is_empty()
    }

    fn group_ticks(&self, axis: usize) -> Vec<(f64, Option<String>)> {
        if self.ticks {
            self.row().ticks(axis, &self.names)
        } else {
            Vec::new()
        }
    }

    fn extent(&self, axis: usize, _: Scope, extent: &mut Extent) {
        if axis == self.row().axis() {
            return self.row().extent(extent);
        }
        if axis == 2 {
            return extent.add(0.0);
        }
        self.groups
            .iter()
            .flatten()
            .for_each(|v| extent.add_whole(*v));
        for s in self.stats.iter().flatten() {
            extent.reach(s.min);
            extent.reach(s.max);
        }
        extent.margin(0.05);
        extent.to_zero();
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let (row, key) = (self.row(), self.common.zorder);
        let (low, high) = match self.side {
            Side::Both => (1.0, 1.0),
            Side::Low => (1.0, 0.0),
            Side::High => (0.0, 1.0),
        };
        for (i, s) in self.stats.iter().enumerate() {
            let Some(s) = s else { continue };
            let (at, paint) = (self.at[i], pick(&self.colors, i));
            let area = chart.area_color(paint, &self.common);
            let half =
                pick(&self.width, i).unwrap_or(1.5 * chart.style.bar_width * row.step()) / 2.0;
            let ends = [[at - low * half, s.min], [at + high * half, s.max]];
            let clip = chart.clip(ends.into_iter().map(|[d, v]| row.turn(d, v)));
            let across = |value: f64, width: f64| {
                let line = [[at - low * width, value], [at + high * width, value]];
                let mut path = Path::new();
                path.line_through(&row.points(chart, &line));
                path
            };

            let outline = s.at.iter().zip(&s.width);
            let right = outline.clone().map(|(v, w)| [at + high * half * w, *v]);
            let left = outline.rev().map(|(v, w)| [at - low * half * w, *v]);
            let body = row.points(chart, &right.chain(left).collect::<Vec<_>>());
            if s.min == s.max {
                // All values are one: a line is all there is to see.
                let line = Stroke::solid(area, chart.style.line_width);
                let line = Shape::stroked(across(s.min, half), line);
                marks.push(key, Shape { clip, ..line });
                continue;
            }
            let around = edge(
                &self.edges,
                i,
                pick(&self.edge_widths, i).flatten().or(self.edge_width),
                self.common.alpha,
            );
            let hatch = pick_hatch(&self.hatches, i);
            marks.area(
                key,
                &Path::polygon(&body),
                area,
                around,
                hatch,
                clip.clone(),
                chart,
            );
            let mut push = |shape: Shape| {
                marks.push(
                    key,
                    Shape {
                        clip: clip.clone(),
                        ..shape
                    },
                )
            };

            let inside = self.line_color.map(|c| chart.color(Some(c), &self.common));
            let cut = inside.unwrap_or(on(chart, area));
            let stroke = |part: ViolinPart, color: Color, width: f64| {
                self.looks[part as usize].stroke(&Stroke::solid(color, width), chart, &self.common)
            };
            let edge = inside.unwrap_or(chart.color(paint, &self.common));
            let ends = stroke(ViolinPart::Ends, edge, 0.75 * chart.style.line_width);
            if let Some(line) = ends.filter(|_| self.ends) {
                for v in [s.min, s.max] {
                    push(Shape::stroked(across(v, half / 2.0), line.clone()));
                }
            }
            if let Some(line) = stroke(ViolinPart::Quantiles, cut, 1.2) {
                for &q in &s.quantiles {
                    push(Shape::stroked(
                        across(q, half * width_at(s, q)),
                        line.clone(),
                    ));
                }
            }
            let whole = self.side == Side::Both;
            let width = if whole { 3.0 } else { chart.style.line_width };
            let median = stroke(ViolinPart::Median, cut, width).filter(|_| self.median);
            if let (Some(line), false) = (&median, whole) {
                push(Shape::stroked(
                    across(s.median, half * width_at(s, s.median)),
                    line.clone(),
                ));
            } else if let Some(line) = median {
                let cut = line.color;
                let bar = row.points(chart, &[[at, s.q1], [at, s.q3]]);
                if let ([a, b], true) = (&bar[..], s.q1.is_finite() && s.q3.is_finite()) {
                    push(Shape::stroked(Path::segment(*a, *b), line));
                }
                if let Some((p, _)) = row.place(chart, at, s.median, key) {
                    let dot = Path::circle(0.55 * chart.style.marker_size);
                    push(Shape::filled(dot.translated(p.x, p.y), cut));
                }
            }
            if let Some(line) = stroke(ViolinPart::Mean, cut, 1.4).filter(|_| self.mean)
                && let Some((p, _)) = row.place(chart, at, s.mean, key)
            {
                let mut look = chart.marker(&Marker::Diamond, 0.9 * chart.style.marker_size, area);
                look.fill = Some(area);
                look.stroke = Some(line);
                look.at(vec![Point::new(p.x, p.y)])
                    .into_iter()
                    .for_each(&mut push);
            }
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let color = chart.area_color(self.colors.first().copied(), &self.common);
        chart.sample_area(area, color, None, pick_hatch(&self.hatches, 0), out);
    }

    fn is_sideways(&self) -> bool {
        self.sideways
    }
}
