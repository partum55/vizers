//! Numbers as colours, and the bar beside a chart that says which is which. What draws numbers as colours has a [`Shades`].

use std::borrow::Cow;

use super::color_bar::{ColorBar, Colors};
use crate::color::Color;
use crate::colormap::Colormap;
use crate::error::Result;
use crate::geom::Point;
use crate::norm::{FittedNorm, Norm, Spread};
use crate::scene::{Shape, Stroke};
use crate::style::Style;
use crate::ticks;

/// How the numbers of an artist become colours.
#[derive(Clone, Debug, PartialEq)]
pub struct Shades {
    /// `None` is the map of the style.
    pub map: Option<Colormap>,
    /// The bar beside the chart, if there is one.
    pub bar: Option<ColorBar>,
    norm: Norm,
    fitted: FittedNorm,
    /// Whether these are lines and arrows, and not areas.
    thin: bool,
}

/// An artist that draws numbers as colours.
pub trait Shaded {
    fn shades(&self) -> &Shades;

    fn shades_mut(&mut self) -> &mut Shades;

    /// Another norm. What it leaves open is taken from the data.
    fn set_norm(&mut self, norm: Norm) -> Result<()>;

    /// The numbers that it has colours of, if it has some now.
    fn numbers(&self) -> Option<&[f64]>;

    /// Another colour map.
    fn set_cmap(&mut self, map: Colormap) {
        self.shades_mut().map = Some(map);
    }

    /// The numbers that have the first and the last colour. What is `None` stays as it was.
    fn set_clim(&mut self, min: Option<f64>, max: Option<f64>) -> Result<()> {
        let norm = self.shades().norm().clone();
        let (min, max) = (min.or(norm.min), max.or(norm.max));
        self.set_norm(norm.between(min, max))
    }

    /// Adds the bar that says which colour is which number.
    fn colorbar(&mut self) -> &mut ColorBar {
        self.shades_mut().bar.get_or_insert_default()
    }
}

/// What is on a colour bar.
#[derive(Clone, Debug)]
pub(super) enum Filling {
    /// All colours, one into the next.
    Smooth,
    /// The colour of each step between two of these edges, and those beyond the first and the last.
    Steps {
        edges: Vec<f64>,
        colors: Vec<Color>,
        beyond: [Option<Color>; 2],
    },
    /// A line for each value.
    Lines(Vec<(f64, Stroke)>),
}

impl Shades {
    /// Colours for `data`, from its least number to its greatest.
    pub(super) fn new(data: &[f64]) -> Result<Self> {
        let norm = Norm::default();
        let fitted = norm.fit(data.iter().copied())?;
        Ok(Self {
            map: None,
            bar: None,
            norm,
            fitted,
            thin: false,
        })
    }

    /// Takes another norm, and takes what it leaves open from `data`.
    pub(super) fn fit(&mut self, norm: Norm, data: &[f64]) -> Result<()> {
        self.fitted = norm.fit(data.iter().copied())?;
        self.norm = norm;
        Ok(())
    }

    /// The norm as it was asked for.
    pub fn norm(&self) -> &Norm {
        &self.norm
    }

    /// The norm with the limits that it has for this data.
    pub fn fitted(&self) -> &FittedNorm {
        &self.fitted
    }

    /// The limits that come from data, if one does.
    pub(super) fn ends(&self) -> Option<(f64, f64)> {
        let open = self.norm.min.is_none() || self.norm.max.is_none();
        let bands = matches!(self.norm.spread, Spread::Bands(_));
        (open && !bands).then(|| (self.fitted.min(), self.fitted.max()))
    }

    /// Takes what the norm leaves open from these limits.
    pub(super) fn end_at(&mut self, (min, max): (f64, f64)) {
        if let Ok(fitted) = self.norm.fit([min, max]) {
            self.fitted = fitted;
        }
    }

    /// The same for thin marks on the slide: a style's own map keeps away from the colours that can't be seen there.
    pub(super) fn for_marks(data: &[f64]) -> Result<Self> {
        Ok(Self {
            thin: true,
            ..Self::new(data)?
        })
    }

    /// For thin marks that have no numbers yet.
    pub(super) fn plain() -> Self {
        let norm = Norm::default();
        let Ok(fitted) = norm.fit([]) else {
            unreachable!("a norm without limits takes 0 and 1")
        };
        Self {
            map: None,
            bar: None,
            norm,
            fitted,
            thin: true,
        }
    }

    /// The map that it has, or that of the style. Norms about a middle have one of two hues.
    pub fn map(&self, style: &Style) -> Colormap {
        if let Some(map) = &self.map {
            return map.clone();
        }
        let two_hues = matches!(
            self.norm.spread,
            Spread::TwoSlope { .. } | Spread::Centered { .. }
        );
        let name = if two_hues {
            &style.diverging
        } else {
            &style.colormap
        };
        // A style may name a map that there is not.
        let plain = || Colormap::blended(name, &[style.paper, style.ink]);
        let Ok(mut map) = Colormap::named(name).or_else(|_| plain()) else {
            unreachable!("two colours make a map")
        };
        if self.thin && two_hues {
            map.stops
                .iter_mut()
                .for_each(|c| *c = c.apart_from(style.paper, style.muted));
        } else if self.thin {
            let n = map.stops.len();
            map.stops.drain(..n * 3 / 10);
        }
        map
    }

    /// All colours, in steps if the norm has steps.
    pub(super) fn filling(&self, style: &Style, alpha: f64) -> Filling {
        let Spread::Bands(edges) = self.fitted.spread() else {
            return Filling::Smooth;
        };
        let map = self.map(style);
        let middle = |e: &[f64]| (e[0] + e[1]) / 2.0;
        let color = |e| map.at(self.fitted.apply(middle(e))).fade(alpha);
        Filling::Steps {
            edges: edges.clone(),
            colors: edges.windows(2).map(color).collect(),
            beyond: [None; 2],
        }
    }

    /// What a colour bar of them shows, where `alpha` of them is seen.
    pub fn colors(&self, style: &Style, alpha: f64) -> Colors<'_> {
        Colors {
            filling: self.filling(style, alpha),
            shades: Cow::Borrowed(self),
            alpha,
        }
    }

    /// The same of shades that belong to nobody else.
    pub(super) fn owned_colors(self, style: &Style, alpha: f64) -> Colors<'static> {
        Colors {
            filling: self.filling(style, alpha),
            shades: Cow::Owned(self),
            alpha,
        }
    }

    /// A map and a norm with both limits, which nothing has to draw by.
    pub fn of(map: Option<Colormap>, norm: Norm) -> Result<Self> {
        Ok(Self {
            map,
            bar: None,
            fitted: norm.fit([])?,
            norm,
            thin: false,
        })
    }

    /// Where a value is along the bar, from 0 to 1. Steps are all as long.
    pub(super) fn position(&self, v: f64, filling: &Filling, proportional: bool) -> f64 {
        let Filling::Steps { edges, .. } = filling else {
            return self.fitted.position(v);
        };
        let Some(last) = edges.len().checked_sub(1).filter(|n| *n > 0) else {
            return 0.5;
        };
        if v < edges[0] || v > edges[last] {
            return f64::NAN;
        }
        if proportional {
            return (v - edges[0]) / (edges[last] - edges[0]);
        }
        let i = edges.partition_point(|e| *e <= v).clamp(1, last) - 1;
        (i as f64 + (v - edges[i]) / (edges[i + 1] - edges[i])) / last as f64
    }

    /// Positions and words of about `count` numbers.
    pub(super) fn ticks(
        &self,
        bar: &ColorBar,
        filling: &Filling,
        count: f64,
    ) -> Vec<(f64, String)> {
        let (min, max) = (self.fitted.min(), self.fitted.max());
        let thin = |all: &[f64]| {
            let needed = (all.len() as f64 / (1.3 * count + 1.0)).ceil().max(1.0) as usize;
            // Every third of 0, 1.5, 3, ... is 4.5, and every fourth is 6: a little fewer, but round.
            let round = |every: &usize| {
                let v = all.get(*every).map_or(1.0, |v| (v - all[0]).abs());
                let first = v / 10f64.powf((v.log10() + 1e-9).floor());
                let nice = [1.0, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 8.0];
                nice.iter().any(|n| (n - first).abs() < 1e-6)
            };
            let every = (needed..=2 * needed).find(round).unwrap_or(needed);
            // Zero is one of them, if it is there.
            let first = all.iter().position(|v| *v == 0.0).unwrap_or(0) % every;
            all.iter().copied().skip(first).step_by(every).collect()
        };
        let tens = |from: f64, to: f64| -> Vec<f64> {
            let ends = (
                (from.log10() - 1e-9).ceil() as i32,
                (to.log10() + 1e-9).floor() as i32,
            );
            (ends.0..=ends.1).map(|k| 10f64.powi(k)).collect()
        };
        let mut each_alone = false;
        let at: Vec<f64> = match (&bar.ticks, filling, self.fitted.spread()) {
            (Some(at), ..) => at.clone(),
            (None, Filling::Steps { edges, .. }, spread) => {
                each_alone = matches!(spread, Spread::Log | Spread::SymLog { .. });
                thin(edges)
            }
            (None, Filling::Lines(lines), _) => {
                thin(&lines.iter().map(|l| l.0).collect::<Vec<_>>())
            }
            (None, _, Spread::Bands(edges)) => thin(edges),
            (None, _, Spread::Log) => {
                each_alone = true;
                let whole = tens(min, max);
                if whole.len() > 2 {
                    thin(&whole)
                } else {
                    // Less than three powers of ten: some numbers between them too.
                    let low = 10f64.powf(min.log10().floor());
                    let steps =
                        (0..4).flat_map(|k| [1.0, 2.0, 5.0].map(|m| m * low * 10f64.powi(k)));
                    steps.filter(|v| (min..=max).contains(v)).collect()
                }
            }
            (None, _, Spread::SymLog { threshold, .. } | Spread::Asinh(threshold)) => {
                each_alone = true;
                let side = |end: f64| {
                    if end > *threshold {
                        thin(&tens(*threshold, end))
                    } else {
                        Vec::new()
                    }
                };
                let mut at: Vec<f64> = side(-min).iter().rev().map(|v| -v).collect();
                at.push(0.0);
                at.extend(side(max));
                at
            }
            (None, _, Spread::TwoSlope { center }) => {
                let half = (count / 2.0).max(1.0);
                let mut at = ticks::round_ticks(min, *center, half, false);
                at.retain(|v| self.fitted.position(*v) < 0.45);
                at.push(*center);
                let above = ticks::round_ticks(*center, max, half, false);
                at.extend(
                    above
                        .into_iter()
                        .filter(|v| self.fitted.position(*v) > 0.55),
                );
                at
            }
            _ => ticks::round_ticks(min, max, count, false),
        };
        let words = match &bar.names {
            Some(names) => names.clone(),
            None if each_alone => at.iter().map(|v| ticks::value(*v, v.abs())).collect(),
            None => ticks::labels(&at),
        };
        at.iter()
            .map(|v| self.position(*v, filling, bar.proportional))
            .zip(words)
            .filter(|t| (-1e-9..=1.0 + 1e-9).contains(&t.0))
            .collect()
    }
}

/// Words that were written about the origin, turned against the clock and put at `at`.
pub(super) fn turned(words: Shape, at: Point, degrees: f64) -> Shape {
    words.moved(1.0, degrees, at)
}
