//! How a transition is paced between its two end states.

use crate::error::{Error, Result};
/// A pacing curve: maps elapsed time in `0..=1` to progress in `0..=1`.
///
/// None of the curves overshoots. A chart that swings past its real value shows, for a moment,
/// a number that is not in the data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Easing {
    /// Constant speed.
    Linear,
    /// Starts slowly (cubic).
    In,
    /// Arrives slowly (cubic).
    Out,
    /// Starts and arrives slowly (cubic).
    #[default]
    InOut,
}

impl Easing {
    /// Progress at elapsed time `t`. Values outside `0..=1` are clamped; the ends are exact.
    pub fn at(self, t: f64) -> f64 {
        let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) };
        match self {
            Self::Linear => t,
            Self::In => t * t * t,
            Self::Out => 1.0 - (1.0 - t).powi(3),
            Self::InOut if t < 0.5 => 4.0 * t * t * t,
            Self::InOut => 1.0 - (2.0 - 2.0 * t).powi(3) / 2.0,
        }
    }
}

impl Easing {
    /// `linear`, `ease-in`, `ease-out` or `ease-in-out`, as in CSS.
    pub fn named(name: &str) -> Result<Self> {
        match name {
            "linear" => Ok(Self::Linear),
            "ease-in" => Ok(Self::In),
            "ease-out" => Ok(Self::Out),
            "ease-in-out" => Ok(Self::InOut),
            _ => Err(Error::value(format!(
                "{name:?} is no easing: take 'linear', 'ease-in', 'ease-out' or 'ease-in-out'"
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Easing; 4] = [Easing::Linear, Easing::In, Easing::Out, Easing::InOut];

    #[test]
    fn ends_are_exact_and_out_of_range_time_is_clamped() {
        for e in ALL {
            assert_eq!(e.at(0.0), 0.0);
            assert_eq!(e.at(1.0), 1.0);
            assert_eq!(e.at(-3.0), 0.0);
            assert_eq!(e.at(7.0), 1.0);
            assert_eq!(e.at(f64::NAN), 0.0);
        }
    }

    #[test]
    fn curves_never_go_back_or_overshoot() {
        for e in ALL {
            let mut last = 0.0;
            for i in 0..=1000 {
                let v = e.at(f64::from(i) / 1000.0);
                assert!(v >= last && v <= 1.0, "{e:?} at {i}: {v} after {last}");
                last = v;
            }
        }
    }

    #[test]
    fn in_and_out_mirror_each_other() {
        for i in 0..=100 {
            let t = f64::from(i) / 100.0;
            assert!((Easing::In.at(t) - (1.0 - Easing::Out.at(1.0 - t))).abs() < 1e-12);
            assert!((Easing::InOut.at(t) - (1.0 - Easing::InOut.at(1.0 - t))).abs() < 1e-12);
        }
    }

    #[test]
    fn names_parse() {
        assert_eq!(Easing::named("ease-in-out").unwrap(), Easing::InOut);
        assert!(Easing::named("bouncy").is_err());
    }
}
