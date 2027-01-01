//! How the numbers of an axis are spread along it.

use std::fmt;
use std::sync::Arc;

use crate::error::{Error, Result};

/// A function of numbers that can be used from several threads.
pub type Function = Arc<dyn Fn(f64) -> f64 + Send + Sync>;

/// How the numbers of an axis are spread along it.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Scale {
    #[default]
    Linear,
    /// Every power of the base is as far from the next. Only numbers over zero have a place.
    Log { base: f64, beyond: Beyond },
    /// Linear from `-linear` to `linear` and logarithmic beyond, for data on both sides of zero. The linear part takes, on each
    /// side of zero, as much room as `stretch` powers of the base.
    SymLog {
        base: f64,
        linear: f64,
        stretch: f64,
    },
    /// Nearly linear up to about `linear` and nearly logarithmic far beyond it, with no seam between the two.
    Asinh { linear: f64 },
    /// For shares between 0 and 1, with room for what is close to either.
    Logit { beyond: Beyond },
    /// A function of your own.
    Custom(Warp),
}

/// What happens to a value that has no place on the axis, such as zero on a logarithmic one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Beyond {
    /// It is far beyond the end of the chart: a line goes down to it, and a bar starts from it.
    #[default]
    Far,
    /// It is a gap.
    Gap,
}

/// A function that only goes up or only goes down, and the one that undoes it.
#[derive(Clone)]
pub struct Warp {
    forward: Function,
    back: Function,
}

impl Warp {
    pub fn new(
        forward: impl Fn(f64) -> f64 + Send + Sync + 'static,
        back: impl Fn(f64) -> f64 + Send + Sync + 'static,
    ) -> Self {
        Self {
            forward: Arc::new(forward),
            back: Arc::new(back),
        }
    }

    pub fn forward(&self, v: f64) -> f64 {
        (self.forward)(v)
    }

    pub fn back(&self, v: f64) -> f64 {
        (self.back)(v)
    }
}

impl fmt::Debug for Warp {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        // Which functions these are can only be told by where they are.
        write!(f, "Warp({:p}, {:p})", self.forward, self.back)
    }
}

impl PartialEq for Warp {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.forward, &other.forward) && Arc::ptr_eq(&self.back, &other.back)
    }
}

impl Scale {
    /// Logarithmic with this base. What is not over zero is far beyond the end.
    pub fn log(base: f64) -> Self {
        Self::Log {
            base,
            beyond: Beyond::Far,
        }
    }

    /// Linear up to `linear` on both sides of zero, and powers of ten beyond.
    pub fn sym_log(linear: f64) -> Self {
        Self::SymLog {
            base: 10.0,
            linear,
            stretch: 1.0,
        }
    }

    pub fn logit() -> Self {
        Self::Logit {
            beyond: Beyond::Far,
        }
    }

    /// Functions of your own: one that only goes up or only goes down, and the one that undoes it.
    pub fn custom(
        forward: impl Fn(f64) -> f64 + Send + Sync + 'static,
        back: impl Fn(f64) -> f64 + Send + Sync + 'static,
    ) -> Self {
        Self::Custom(Warp::new(forward, back))
    }

    /// Whether its numbers make sense, such as a base over 1.
    pub fn check(&self) -> Result<()> {
        let over = |what: &str, v: f64, least: f64| {
            if v.is_finite() && v > least {
                return Ok(());
            }
            Err(Error::value(format!(
                "the {what} of a scale is a number over {least}"
            )))
        };
        match *self {
            Self::Log { base, .. } => over("base", base, 1.0),
            Self::SymLog {
                base,
                linear,
                stretch,
            } => {
                over("base", base, 1.0)?;
                over("linear part", linear, 0.0)?;
                over("room for the linear part", stretch, 0.0)
            }
            Self::Asinh { linear } => over("linear part", linear, 0.0),
            _ => Ok(()),
        }
    }

    /// Where a number is, in units that are even along the axis. What is far beyond an end is infinite, and a gap is NaN.
    pub fn forward(&self, v: f64) -> f64 {
        let outside = |beyond: Beyond, far: f64| match beyond {
            Beyond::Far => far,
            Beyond::Gap => f64::NAN,
        };
        match self {
            Self::Linear => v,
            Self::Log { base, beyond } => {
                if v <= 0.0 {
                    outside(*beyond, f64::NEG_INFINITY)
                } else {
                    log(v, *base)
                }
            }
            Self::SymLog {
                base,
                linear,
                stretch,
            } => {
                let inner = stretch / (1.0 - 1.0 / base);
                if v.abs() <= *linear {
                    v * inner
                } else {
                    v.signum() * linear * (inner + log(v.abs() / linear, *base))
                }
            }
            Self::Asinh { linear } => linear * (v / linear).asinh(),
            Self::Logit { beyond } => {
                if v <= 0.0 {
                    outside(*beyond, f64::NEG_INFINITY)
                } else if v >= 1.0 {
                    outside(*beyond, f64::INFINITY)
                } else {
                    (v / (1.0 - v)).log10()
                }
            }
            Self::Custom(warp) => warp.forward(v),
        }
    }

    /// The number that is there.
    pub fn back(&self, u: f64) -> f64 {
        match self {
            Self::Linear => u,
            Self::Log { base, .. } => power(*base, u),
            Self::SymLog {
                base,
                linear,
                stretch,
            } => {
                let inner = stretch / (1.0 - 1.0 / base);
                if u.abs() <= linear * inner {
                    u / inner
                } else {
                    u.signum() * linear * base.powf(u.abs() / linear - inner)
                }
            }
            Self::Asinh { linear } => linear * (u / linear).sinh(),
            Self::Logit { .. } => 1.0 / (1.0 + 10f64.powf(-u)),
            Self::Custom(warp) => warp.back(u),
        }
    }

    /// The numbers that have a place on it are between these two, without them.
    pub fn domain(&self) -> (f64, f64) {
        match self {
            Self::Log { .. } => (0.0, f64::INFINITY),
            Self::Logit { .. } => (0.0, 1.0),
            _ => (f64::NEG_INFINITY, f64::INFINITY),
        }
    }

    pub fn holds(&self, v: f64) -> bool {
        let (lo, hi) = self.domain();
        v > lo && v < hi
    }

    /// As in matplotlib: `"linear"`, `"log"`, `"symlog"`, `"asinh"`, `"logit"` or `"function"`.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Log { .. } => "log",
            Self::SymLog { .. } => "symlog",
            Self::Asinh { .. } => "asinh",
            Self::Logit { .. } => "logit",
            Self::Custom(_) => "function",
        }
    }
}

/// Exact for powers of the bases that people use.
pub(crate) fn log(v: f64, base: f64) -> f64 {
    if base == 10.0 {
        v.log10()
    } else if base == 2.0 {
        v.log2()
    } else {
        v.ln() / base.ln()
    }
}

/// The same the other way.
pub(crate) fn power(base: f64, n: f64) -> f64 {
    if n.fract() == 0.0 && n.abs() < 400.0 {
        if base == 10.0 {
            // As it is written: 10 to the power of -3 is the number 0.001.
            return format!("1e{n}").parse().unwrap_or(f64::NAN);
        }
        return base.powi(n as i32);
    }
    base.powf(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<Scale> {
        vec![
            Scale::Linear,
            Scale::log(10.0),
            Scale::log(2.0),
            Scale::sym_log(2.0),
            Scale::Asinh { linear: 0.5 },
            Scale::logit(),
            Scale::custom(f64::cbrt, |u| u * u * u),
        ]
    }

    #[test]
    fn back_undoes_forward() {
        for scale in all() {
            for v in [-250.0, -1.5, -0.2, 0.001, 0.5, 0.97, 3.0, 1e5] {
                if scale.holds(v) {
                    let again = scale.back(scale.forward(v));
                    assert!(
                        (again - v).abs() <= 1e-9 * v.abs(),
                        "{scale:?}: {v} {again}"
                    );
                }
            }
        }
    }

    #[test]
    fn all_go_up() {
        for scale in all() {
            let places = [0.01, 0.1, 0.4, 0.5, 0.9, 0.99].map(|v| scale.forward(v));
            assert!(places.is_sorted_by(|a, b| a < b), "{scale:?}");
        }
    }

    #[test]
    fn what_has_no_place_is_far_or_a_gap() {
        assert_eq!(Scale::log(10.0).forward(0.0), f64::NEG_INFINITY);
        assert_eq!(Scale::logit().forward(1.0), f64::INFINITY);
        let gaps = Scale::Log {
            base: 10.0,
            beyond: Beyond::Gap,
        };
        assert!(gaps.forward(-1.0).is_nan());
        assert!(!gaps.holds(0.0) && Scale::Linear.holds(0.0));
    }

    #[test]
    fn powers_are_exact() {
        assert_eq!(power(10.0, -3.0), 0.001);
        assert_eq!(power(10.0, 15.0), 1e15);
        assert_eq!(power(2.0, 10.0), 1024.0);
        assert!(Scale::log(1.0).check().is_err() && Scale::log(2.0).check().is_ok());
    }
}
