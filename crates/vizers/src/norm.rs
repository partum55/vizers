//! From values of data to 0 to 1, where a colour map goes.

use std::fmt;
use std::sync::Arc;

use crate::error::{Error, Result};

/// How values spread over a colour map.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Spread {
    #[default]
    Linear,
    /// Equal ratios take equal parts. Values that are not positive have no colour.
    Log,
    /// Linear within `-threshold..=threshold`, logarithmic outside. `linear` is how many decades
    /// each half of the linear part takes.
    SymLog { threshold: f64, linear: f64 },
    /// Linear about zero and logarithmic far from it, with a smooth way between them. The number is about where the linear part
    /// ends.
    Asinh(f64),
    /// As a function of one's own goes.
    Custom(Function),
    /// `((v - min) / (max - min)).powf(gamma)`.
    Power(f64),
    /// `center` is the middle of the map, and each side has its own linear scale.
    TwoSlope { center: f64 },
    /// `center` is the middle of the map, and both sides have the same linear scale.
    Centered { center: f64 },
    /// Each interval between two neighbours has one colour. At least two increasing numbers.
    Bands(Vec<f64>),
}

/// A function that goes up between the limits, or down.
#[derive(Clone)]
pub struct Function(Arc<dyn Fn(f64) -> f64 + Send + Sync>);

impl fmt::Debug for Function {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Function")
    }
}

/// The same function, not one that gives the same.
impl PartialEq for Function {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// How many steps of a [`Function`] are kept. What is between two of them is on a straight line.
const STEPS: usize = 4096;

/// A [`Spread`] with its limits. A limit that is `None` comes from the data, see [`Norm::fit`].
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Norm {
    pub spread: Spread,
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// Values outside the limits become the limits, and so never get the colours for outside.
    pub clip: bool,
}

/// A norm whose limits are known.
#[derive(Clone, Debug, PartialEq)]
pub struct FittedNorm {
    spread: Spread,
    min: f64,
    max: f64,
    clip: bool,
    /// Where a function of one's own is at even steps from `min` to `max`, from 0 to 1. So it is asked only here, once.
    table: Vec<f64>,
}

impl Norm {
    pub fn linear(min: Option<f64>, max: Option<f64>) -> Self {
        Self {
            min,
            max,
            ..Self::default()
        }
    }

    fn of(spread: Spread) -> Self {
        Self {
            spread,
            ..Self::default()
        }
    }

    /// Evenly for equal ratios. Numbers that are not over zero have no colour.
    pub fn log() -> Self {
        Self::of(Spread::Log)
    }

    /// Logarithmic both ways, and linear between `-threshold` and `threshold`. `scale` is matplotlib's `linscale`: how many
    /// decades each half of the linear part is long, without the part of one that the curve takes below the threshold.
    pub fn symlog(threshold: f64, scale: f64) -> Self {
        Self::of(Spread::SymLog {
            threshold,
            linear: scale / 0.9,
        })
    }

    /// Linear about zero and logarithmic far from it, without a corner between the two. `width` is about where the linear part
    /// ends.
    pub fn asinh(width: f64) -> Self {
        Self::of(Spread::Asinh(width))
    }

    /// Evenly for what this function gives: `Norm::by(f64::sqrt)`. Between the limits it goes only up, or only down.
    pub fn by(function: impl Fn(f64) -> f64 + Send + Sync + 'static) -> Self {
        Self::of(Spread::Custom(Function(Arc::new(function))))
    }

    /// `((v - min) / (max - min)).powf(gamma)`.
    pub fn power(gamma: f64) -> Self {
        Self::of(Spread::Power(gamma))
    }

    /// `center` is the middle of the map, and each side goes evenly to its end.
    pub fn two_slopes(center: f64) -> Self {
        Self::of(Spread::TwoSlope { center })
    }

    /// `center` is the middle of the map, and both sides are as steep.
    pub fn centered(center: f64) -> Self {
        Self::of(Spread::Centered { center })
    }

    /// One colour between each two neighbours of `edges`.
    pub fn bands(edges: impl Into<Vec<f64>>) -> Self {
        Self::of(Spread::Bands(edges.into()))
    }

    /// The same between these limits. `None` is taken from the data.
    pub fn between(mut self, min: impl Into<Option<f64>>, max: impl Into<Option<f64>>) -> Self {
        (self.min, self.max) = (min.into(), max.into());
        self
    }

    /// Takes the missing limits from the finite numbers in `data`. With none there, 0 and 1.
    pub fn fit(&self, data: impl IntoIterator<Item = f64>) -> Result<FittedNorm> {
        let positive = self.spread == Spread::Log;
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        if self.min.is_none() || self.max.is_none() {
            for v in data
                .into_iter()
                .filter(|v| v.is_finite() && (!positive || *v > 0.0))
            {
                low = low.min(v);
                high = high.max(v);
            }
        }
        if low > high {
            (low, high) = if positive { (0.1, 1.0) } else { (0.0, 1.0) };
            // A limit that was given decides where the other one may be.
            low = self.max.map_or(low, |max| low.min(max));
            high = self.min.map_or(high, |min| high.max(min));
        }
        let (mut min, mut max) = (self.min.unwrap_or(low), self.max.unwrap_or(high));
        match &self.spread {
            Spread::Bands(edges) => {
                if edges.len() < 2 || !edges.windows(2).all(|w| w[0] < w[1]) {
                    return Err(Error::value(
                        "boundaries are at least two numbers that go up",
                    ));
                }
                (min, max) = (edges[0], edges[edges.len() - 1]);
            }
            Spread::Log if min <= 0.0 || max <= 0.0 => {
                return Err(Error::value(
                    "a logarithmic norm needs vmin and vmax over zero",
                ));
            }
            Spread::SymLog { threshold, linear } if !(*threshold > 0.0 && *linear > 0.0) => {
                return Err(Error::value("linthresh and linscale are over zero"));
            }
            Spread::Asinh(width) if width.is_nan() || *width <= 0.0 => {
                return Err(Error::value("linear_width is over zero"));
            }
            Spread::Power(gamma) if gamma.is_nan() || *gamma <= 0.0 => {
                return Err(Error::value("gamma is over zero"));
            }
            Spread::TwoSlope { center } => {
                // Data on one side of the centre only is allowed, a given limit there is not.
                min = if self.min.is_none() {
                    min.min(*center)
                } else {
                    min
                };
                max = if self.max.is_none() {
                    max.max(*center)
                } else {
                    max
                };
                if !(min <= *center && *center <= max) {
                    return Err(Error::value("vcenter is between vmin and vmax"));
                }
            }
            Spread::Centered { center } => {
                let half = (center - min).abs().max((max - center).abs());
                (min, max) = (center - half, center + half);
            }
            _ => {}
        }
        if !(min.is_finite() && max.is_finite() && min <= max) {
            return Err(Error::value("vmin is not above vmax, and both are finite"));
        }
        let mut table = Vec::new();
        if let Spread::Custom(Function(f)) = &self.spread
            && min < max
        {
            let at = |i: usize| f(min + (max - min) * i as f64 / STEPS as f64);
            table.extend((0..=STEPS).map(at));
            let (first, last) = (table[0], table[STEPS]);
            table
                .iter_mut()
                .for_each(|v| *v = (*v - first) / (last - first));
            if !table.iter().all(|v| v.is_finite()) || !table.windows(2).all(|w| w[0] <= w[1]) {
                return Err(Error::value(
                    "the function of a norm has to go only up or only down between vmin and vmax",
                ));
            }
        }
        Ok(FittedNorm {
            table,
            spread: self.spread.clone(),
            min,
            max,
            clip: self.clip,
        })
    }
}

impl FittedNorm {
    pub fn min(&self) -> f64 {
        self.min
    }

    pub fn max(&self) -> f64 {
        self.max
    }

    pub fn spread(&self) -> &Spread {
        &self.spread
    }

    /// The place of `v` on the map: below 0 and above 1 outside the limits, NaN where there is no
    /// colour. If the limits are equal, everything that is not outside is 0.
    pub fn apply(&self, v: f64) -> f64 {
        let v = if self.clip {
            v.clamp(self.min, self.max)
        } else {
            v
        };
        if v.is_nan() || (self.spread == Spread::Log && v <= 0.0) {
            return f64::NAN;
        }
        if v < self.min {
            return -1.0;
        } else if v > self.max {
            return 2.0;
        } else if self.min == self.max {
            return 0.0;
        }
        let part = |f: &dyn Fn(f64) -> f64| (f(v) - f(self.min)) / (f(self.max) - f(self.min));
        let t = match &self.spread {
            Spread::Linear | Spread::Centered { .. } => part(&|v| v),
            Spread::Log => part(&f64::ln),
            Spread::SymLog { threshold, linear } => part(&|v| symlog(v, *threshold, *linear)),
            Spread::Asinh(width) => part(&|v| (v / width).asinh()),
            Spread::Custom(_) => {
                let at = part(&|v| v) * STEPS as f64;
                let i = (at as usize).min(STEPS - 1);
                self.table[i] + (at - i as f64) * (self.table[i + 1] - self.table[i])
            }
            Spread::Power(gamma) => part(&|v| v).powf(*gamma),
            Spread::TwoSlope { center } if v < *center => {
                0.5 * (v - self.min) / (center - self.min)
            }
            Spread::TwoSlope { center } if v > *center => {
                0.5 + 0.5 * (v - center) / (self.max - center)
            }
            Spread::TwoSlope { .. } => 0.5,
            Spread::Bands(edges) => {
                let bands = edges.len() - 1;
                let i = edges.partition_point(|e| *e <= v).clamp(1, bands) - 1;
                if bands == 1 {
                    0.5
                } else {
                    i as f64 / (bands - 1) as f64
                }
            }
        };
        t.clamp(0.0, 1.0)
    }

    /// The value at `t`; what [`FittedNorm::apply`] undoes. For bands, `t` runs evenly over them.
    pub fn invert(&self, t: f64) -> f64 {
        let back = |f: &dyn Fn(f64) -> f64, g: &dyn Fn(f64) -> f64| {
            g(f(self.min) + t * (f(self.max) - f(self.min)))
        };
        match &self.spread {
            Spread::Linear | Spread::Centered { .. } => back(&|v| v, &|v| v),
            Spread::Log => back(&f64::ln, &f64::exp),
            Spread::SymLog { threshold, linear } => {
                back(&|v| symlog(v, *threshold, *linear), &|v| {
                    symlog_back(v, *threshold, *linear)
                })
            }
            Spread::Asinh(width) => back(&|v| (v / width).asinh(), &|v| v.sinh() * width),
            Spread::Custom(_) if self.table.is_empty() => self.min,
            Spread::Custom(_) => {
                let i = self.table.partition_point(|v| *v <= t).clamp(1, STEPS) - 1;
                let (a, b) = (self.table[i], self.table[i + 1]);
                let part = if a < b { (t - a) / (b - a) } else { 0.0 };
                self.min + (self.max - self.min) * (i as f64 + part) / STEPS as f64
            }
            Spread::Power(gamma) => self.min + t.powf(1.0 / gamma) * (self.max - self.min),
            Spread::TwoSlope { center } if t < 0.5 => self.min + 2.0 * t * (center - self.min),
            Spread::TwoSlope { center } => center + (2.0 * t - 1.0) * (self.max - center),
            Spread::Bands(edges) => {
                let at = t * (edges.len() - 1) as f64;
                let i = (at.max(0.0) as usize).min(edges.len() - 2);
                edges[i] + (at - i as f64) * (edges[i + 1] - edges[i])
            }
        }
    }

    /// Where `v` stands along a colorbar, from 0 to 1; what [`FittedNorm::invert`] undoes.
    pub fn position(&self, v: f64) -> f64 {
        match &self.spread {
            Spread::Bands(edges) => {
                let i = edges.partition_point(|e| *e <= v).clamp(1, edges.len() - 1) - 1;
                (i as f64 + (v - edges[i]) / (edges[i + 1] - edges[i])) / (edges.len() - 1) as f64
            }
            _ => self.apply(v),
        }
    }
}

fn symlog(v: f64, threshold: f64, linear: f64) -> f64 {
    let size = v.abs() / threshold;
    v.signum()
        * if size <= 1.0 {
            size * linear
        } else {
            linear + size.log10()
        }
}

fn symlog_back(v: f64, threshold: f64, linear: f64) -> f64 {
    let size = v.abs();
    v.signum()
        * threshold
        * if size <= linear {
            size / linear
        } else {
            10f64.powf(size - linear)
        }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scales() -> Vec<Spread> {
        vec![
            Spread::Linear,
            Spread::Log,
            Spread::SymLog {
                threshold: 2.0,
                linear: 0.5,
            },
            Spread::Power(0.4),
            Spread::TwoSlope { center: 10.0 },
            Spread::Centered { center: 10.0 },
            Spread::Bands(vec![1.0, 2.0, 10.0, 50.0]),
            Spread::Asinh(3.0),
            Norm::by(|v| v * v).spread,
            Norm::by(|v| -v).spread,
        ]
    }

    #[test]
    fn invert_undoes_position() {
        for spread in scales() {
            let norm = Norm {
                spread,
                ..Norm::default()
            }
            .fit([1.0, 50.0])
            .unwrap();
            for v in [1.0, 1.5, 3.0, 10.0, 24.0, 50.0] {
                assert!(
                    (norm.invert(norm.position(v)) - v).abs() < 1e-9 * v,
                    "{norm:?} {v}"
                );
            }
        }
    }

    #[test]
    fn a_norm_of_ones_own_follows_its_function() {
        let norm = Norm::by(f64::sqrt).fit([0.0, 100.0]).unwrap();
        for v in [0.0, 1.0, 25.0, 64.0, 100.0] {
            assert!((norm.apply(v) - v.sqrt() / 10.0).abs() < 1e-4, "{v}");
        }
        assert_eq!((norm.apply(-1.0), norm.apply(101.0)), (-1.0, 2.0));
        assert!(Norm::by(|v| (v - 50.0).abs()).fit([0.0, 100.0]).is_err());
        assert!(Norm::by(f64::ln).fit([0.0, 1.0]).is_err());
        // One number for all data is its first colour, as with the other norms.
        assert_eq!(Norm::by(f64::sqrt).fit([4.0]).unwrap().apply(4.0), 0.0);
        // As matplotlib has it.
        let asinh = Norm::asinh(1.0).fit([-10.0, 10.0]).unwrap();
        assert!(
            (asinh.apply(1.0) - 0.646_982_663).abs() < 1e-6,
            "{}",
            asinh.apply(1.0)
        );
    }

    #[test]
    fn limits_come_from_finite_data() {
        let data = [f64::NAN, -4.0, f64::INFINITY, 2.0, 8.0];
        let norm = Norm::default().fit(data).unwrap();
        assert_eq!((norm.min(), norm.max()), (-4.0, 8.0));
        assert_eq!(norm.apply(2.0), 0.5);
        assert!(norm.apply(-5.0) < 0.0 && norm.apply(9.0) > 1.0 && norm.apply(f64::NAN).is_nan());
        let log = Norm {
            spread: Spread::Log,
            ..Norm::default()
        }
        .fit(data)
        .unwrap();
        assert_eq!((log.min(), log.max()), (2.0, 8.0));
        assert!((log.apply(4.0) - 0.5).abs() < 1e-12 && log.apply(-4.0).is_nan());
        let empty = Norm::default().fit([f64::NAN]).unwrap();
        assert_eq!((empty.min(), empty.max()), (0.0, 1.0));
    }

    #[test]
    fn a_centre_is_the_middle_of_the_map() {
        let two = Norm {
            spread: Spread::TwoSlope { center: 0.0 },
            ..Norm::default()
        }
        .fit([-1.0, 9.0])
        .unwrap();
        assert_eq!([-0.5, 0.0, 4.5].map(|v| two.apply(v)), [0.25, 0.5, 0.75]);
        let same = Norm {
            spread: Spread::Centered { center: 0.0 },
            ..Norm::default()
        }
        .fit([-1.0, 9.0])
        .unwrap();
        assert_eq!((same.min(), same.max()), (-9.0, 9.0));
        // All the data is above the centre.
        let up = Norm {
            spread: Spread::TwoSlope { center: 0.0 },
            ..Norm::default()
        }
        .fit([3.0, 9.0])
        .unwrap();
        assert_eq!((up.apply(0.0), up.apply(4.5)), (0.5, 0.75));
    }

    #[test]
    fn bands_have_one_colour_each() {
        let norm = Norm {
            spread: Spread::Bands(vec![0.0, 1.0, 5.0, 6.0]),
            ..Norm::default()
        }
        .fit([])
        .unwrap();
        assert_eq!(
            [0.0, 0.9, 1.0, 4.9, 5.5, 6.0].map(|v| norm.apply(v)),
            [0.0, 0.0, 0.5, 0.5, 1.0, 1.0]
        );
    }

    #[test]
    fn wrong_norms_are_refused() {
        let fit = |spread, min, max| {
            Norm {
                spread,
                min,
                max,
                clip: false,
            }
            .fit([1.0, 2.0])
            .unwrap_err()
            .to_string()
        };
        assert!(fit(Spread::Linear, Some(3.0), Some(1.0)).contains("above vmax"));
        assert!(fit(Spread::Log, Some(-1.0), None).contains("over zero"));
        assert!(fit(Spread::TwoSlope { center: 0.0 }, Some(1.0), None).contains("vcenter"));
        assert!(fit(Spread::Bands(vec![1.0]), None, None).contains("boundaries"));
        assert!(fit(Spread::Power(0.0), None, None).contains("gamma"));
    }

    #[test]
    fn equal_limits_and_clip() {
        let flat = Norm::default().fit([5.0, 5.0]).unwrap();
        assert_eq!((flat.apply(5.0), flat.apply(6.0)), (0.0, 2.0));
        let clip = Norm {
            clip: true,
            ..Norm::linear(Some(0.0), Some(1.0))
        }
        .fit([])
        .unwrap();
        assert_eq!([-3.0, 3.0].map(|v| clip.apply(v)), [0.0, 1.0]);
    }
}
