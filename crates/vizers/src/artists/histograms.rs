//! Groups of bars and outlines from one call: histograms of several data sets, and bars side by side. They are made of the
//! artists that there are.

use std::ops::Range;

use super::{Bars, Stairs, same_length};
use crate::axes::Axes;
use crate::error::{Error, Result};
use crate::stat::Histograms;

/// What a histogram is drawn as.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HistKind {
    #[default]
    Bars,
    /// Only an outline.
    Outline,
    /// The area under the outline.
    Filled,
}

/// How the bars of a histogram stand.
#[derive(Clone, Debug, PartialEq)]
pub struct HistLook {
    pub kind: HistKind,
    /// Whether the data sets are on top of each other. They have to be counted so.
    pub stacked: bool,
    /// How much of a bin all its bars take. `None` is all of it, and 0.8 for several side by side.
    pub width: Option<f64>,
    /// Where the bars stand: 0 is over the left edge of the bin, 0.5 in its middle and 1 over the right edge.
    pub align: f64,
    pub sideways: bool,
    /// What the bars stand on, one for all or one for each; empty for zero.
    pub base: Vec<f64>,
}

impl Default for HistLook {
    fn default() -> Self {
        Self {
            kind: HistKind::Bars,
            stacked: false,
            width: None,
            align: 0.5,
            sideways: false,
            base: Vec::new(),
        }
    }
}

impl Axes {
    /// Bars or outlines for histograms that are counted already: one artist for each data set, in their order.
    pub fn hist_groups(&mut self, counted: &Histograms, look: &HistLook) -> Result<Range<usize>> {
        let (edges, groups) = (&counted.edges, counted.tops.len());
        let bins = edges.len() - 1;
        super::one_or_each("bottoms", look.base.len(), bins)?;
        let base = |i: usize| super::pick(&look.base, i).unwrap_or(0.0);
        let first = self.artists.len();
        if look.kind != HistKind::Bars {
            let shift = (look.align - 0.5) * (edges[1] - edges[0]);
            let edges: Vec<f64> = edges.iter().map(|e| e + shift).collect();
            for (g, top) in counted.tops.iter().enumerate() {
                let values = (0..bins).map(|i| top[i] + base(i)).collect();
                let stairs = self.stairs(values, edges.clone())?;
                stairs.sideways = look.sideways;
                let below = look.stacked && g > 0;
                if look.kind == HistKind::Filled {
                    stairs.filled();
                }
                if !look.base.is_empty() || below {
                    let under = |i| base(i) + if below { counted.tops[g - 1][i] } else { 0.0 };
                    let under: Vec<f64> = (0..bins).map(under).collect();
                    let flat = under.iter().all(|v| *v == under[0]);
                    stairs.base = if flat { vec![under[0]] } else { under };
                }
            }
            return Ok(first..first + groups);
        }
        let beside = if look.stacked { 1 } else { groups.max(1) };
        let usual = if beside > 1 { 0.8 } else { 1.0 };
        let part = look.width.map_or(usual, |w| w.clamp(0.0, 1.0));
        for (g, top) in counted.tops.iter().enumerate() {
            let (mut middles, mut widths, mut heights, mut bottoms) =
                (Vec::new(), Vec::new(), Vec::new(), Vec::new());
            for i in 0..bins {
                let bin = edges[i + 1] - edges[i];
                let width = part * bin / beside as f64;
                let place = if look.stacked { 0 } else { g };
                let off = (place as f64 - (beside - 1) as f64 / 2.0) * width;
                let below = if look.stacked && g > 0 {
                    counted.tops[g - 1][i]
                } else {
                    0.0
                };
                middles.push(edges[i] + look.align * bin + off);
                widths.push(width);
                heights.push(top[i] - below);
                bottoms.push(base(i) + below);
            }
            let bars = self.bar(middles, heights)?;
            bars.width = widths;
            bars.touching = true;
            bars.sideways = look.sideways;
            if bottoms.iter().any(|b| *b != 0.0) {
                bars.bottom = bottoms;
            }
        }
        Ok(first..first + groups)
    }

    /// Bars side by side: a row of heights for each series, and a group for each place. `between` is the room between two
    /// groups and `gap` that between two bars, both in widths of a bar.
    pub fn grouped_bar(
        &mut self,
        places: &[f64],
        series: &[Vec<f64>],
        between: f64,
        gap: f64,
        sideways: bool,
    ) -> Result<Range<usize>> {
        for heights in series {
            same_length(("the groups", places.len()), ("a series", heights.len()))?;
        }
        let steps: Vec<f64> = places.windows(2).map(|p| p[1] - p[0]).collect();
        let step = steps.first().copied().unwrap_or(1.0);
        if steps
            .iter()
            .any(|s| (s - step).abs() > 1e-8 + 1e-5 * step.abs())
            || step <= 0.0
        {
            return Err(Error::value("the groups are evenly apart"));
        }
        let n = series.len() as f64;
        let width = step / (n + (n - 1.0) * gap + between);
        let first = self.artists.len();
        for (i, heights) in series.iter().enumerate() {
            let off = (i as f64 - (n - 1.0) / 2.0) * width * (1.0 + gap);
            let middles: Vec<f64> = places.iter().map(|p| p + off).collect();
            let bars = if sideways {
                self.barh(middles, heights.clone())?
            } else {
                self.bar(middles, heights.clone())?
            };
            bars.width(width);
            bars.room = Some(width * (1.0 + between));
        }
        Ok(first..first + series.len())
    }

    /// The bars that one of these calls made.
    pub fn bars_of(&mut self, made: Range<usize>) -> impl Iterator<Item = &mut Bars> {
        self.artists[made].iter_mut().filter_map(|a| a.get_mut())
    }

    /// The outlines that one of these calls made.
    pub fn stairs_of(&mut self, made: Range<usize>) -> impl Iterator<Item = &mut Stairs> {
        self.artists[made].iter_mut().filter_map(|a| a.get_mut())
    }
}
