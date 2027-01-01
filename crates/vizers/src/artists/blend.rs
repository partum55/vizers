//! How the numbers between the middles of cells are made, where cells are larger than a pixel.

use std::f64::consts::PI;

use crate::error::{Error, Result};

/// How cells that are larger than a pixel are filled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Blend {
    /// Each in its own colour.
    #[default]
    None,
    /// On straight lines between the middles of cells.
    Linear,
    /// On smooth curves through them, after Catmull and Rom.
    Cubic,
    /// On smooth curves near them. A single high value spreads and gets lower, as in all that follow but the splines, `Sinc`,
    /// `Lanczos` and `Blackman`, which go through the numbers too.
    Soft,
    Spline16,
    Spline36,
    Hanning,
    Hamming,
    Hermite,
    Kaiser,
    Quadric,
    Gaussian,
    Bessel,
    Mitchell,
    Sinc,
    Lanczos,
    Blackman,
}

/// The mean of `f` over half a turn, which is how Bessel's functions are integrals.
fn half_turn(f: impl Fn(f64) -> f64) -> f64 {
    let n = 48;
    (0..n)
        .map(|i| f((f64::from(i) + 0.5) / f64::from(n) * PI))
        .sum::<f64>()
        / f64::from(n)
}

fn sinc(x: f64) -> f64 {
    if x == 0.0 {
        1.0
    } else {
        (PI * x).sin() / (PI * x)
    }
}

impl Blend {
    /// matplotlib's names, and their `bicubic` is the softer of the two that have that name.
    const NAMES: [(&'static str, Self); 18] = [
        ("nearest", Self::None),
        ("bilinear", Self::Linear),
        ("bicubic", Self::Soft),
        ("catrom", Self::Cubic),
        ("spline16", Self::Spline16),
        ("spline36", Self::Spline36),
        ("hanning", Self::Hanning),
        ("hamming", Self::Hamming),
        ("hermite", Self::Hermite),
        ("kaiser", Self::Kaiser),
        ("quadric", Self::Quadric),
        ("gaussian", Self::Gaussian),
        ("bessel", Self::Bessel),
        ("mitchell", Self::Mitchell),
        ("sinc", Self::Sinc),
        ("lanczos", Self::Lanczos),
        ("blackman", Self::Blackman),
        ("none", Self::None),
    ];

    /// One by matplotlib's name for it.
    pub fn named(name: &str) -> Result<Self> {
        let found = Self::NAMES.iter().find(|n| n.0 == name);
        found.map(|n| n.1).ok_or_else(|| {
            let names: Vec<_> = Self::NAMES.iter().map(|n| n.0).collect();
            Error::value(format!("{name:?} is not one of {}", names.join(", ")))
        })
    }

    pub fn name(self) -> &'static str {
        let found = Self::NAMES.iter().find(|n| n.1 == self);
        found.map_or("nearest", |n| n.0)
    }

    /// How many cells away a cell still counts. `wide` is that of the three that can have any.
    pub(super) fn reach(self, wide: f64) -> f64 {
        match self {
            Self::None => 0.5,
            Self::Linear | Self::Hanning | Self::Hamming | Self::Hermite | Self::Kaiser => 1.0,
            Self::Quadric => 1.5,
            Self::Cubic | Self::Soft | Self::Spline16 | Self::Gaussian | Self::Mitchell => 2.0,
            Self::Spline36 => 3.0,
            // It is not zero there, and matplotlib too goes on to the next whole cell.
            Self::Bessel => 4.0,
            Self::Sinc | Self::Lanczos | Self::Blackman => wide,
        }
    }

    /// How much a cell counts whose middle is so many cells away.
    pub(super) fn weight(self, x: f64, wide: f64) -> f64 {
        let reach = self.reach(wide);
        let x = x.abs();
        if x >= reach {
            return 0.0;
        }
        let t = x - x.floor();
        match self {
            Self::None => 1.0,
            Self::Linear => 1.0 - x,
            Self::Hanning => 0.5 + 0.5 * (PI * x).cos(),
            Self::Hamming => 0.54 + 0.46 * (PI * x).cos(),
            Self::Hermite => (2.0 * x - 3.0) * x * x + 1.0,
            Self::Kaiser => {
                let bessel = |v: f64| half_turn(|a| (v * a.cos()).exp());
                bessel(6.33 * (1.0 - x * x).sqrt()) / bessel(6.33)
            }
            Self::Quadric if x < 0.5 => 0.75 - x * x,
            Self::Quadric => 0.5 * (x - 1.5) * (x - 1.5),
            Self::Soft => {
                let cube = |v: f64| v.max(0.0).powi(3);
                (cube(x + 2.0) - 4.0 * cube(x + 1.0) + 6.0 * cube(x) - 4.0 * cube(x - 1.0)) / 6.0
            }
            Self::Cubic if x < 1.0 => 0.5 * (2.0 + x * x * (-5.0 + 3.0 * x)),
            Self::Cubic => 0.5 * (4.0 + x * (-8.0 + x * (5.0 - x))),
            Self::Mitchell if x < 1.0 => (16.0 + x * x * (21.0 * x - 36.0)) / 18.0,
            Self::Mitchell => (32.0 + x * (-60.0 + x * (36.0 - 7.0 * x))) / 18.0,
            Self::Spline16 if x < 1.0 => ((x - 1.8) * x - 0.2) * x + 1.0,
            Self::Spline16 => ((-t / 3.0 + 0.8) * t - 7.0 / 15.0) * t,
            Self::Spline36 if x < 1.0 => {
                ((13.0 / 11.0 * x - 453.0 / 209.0) * x - 3.0 / 209.0) * x + 1.0
            }
            Self::Spline36 if x < 2.0 => {
                ((-6.0 / 11.0 * t + 270.0 / 209.0) * t - 156.0 / 209.0) * t
            }
            Self::Spline36 => ((t / 11.0 - 45.0 / 209.0) * t + 26.0 / 209.0) * t,
            Self::Gaussian => (-2.0 * x * x).exp(),
            Self::Bessel if x == 0.0 => PI / 4.0,
            Self::Bessel => half_turn(|a| (a - PI * x * a.sin()).cos()) / (2.0 * x),
            Self::Sinc => sinc(x),
            Self::Lanczos => sinc(x) * sinc(x / reach),
            Self::Blackman => {
                let y = PI * x / reach;
                sinc(x) * (0.42 + 0.5 * y.cos() + 0.08 * (2.0 * y).cos())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_have_names_and_weights_that_end() {
        for (name, blend) in Blend::NAMES {
            assert_eq!(Blend::named(name).unwrap(), blend);
            let reach = blend.reach(4.0);
            assert_eq!(blend.weight(reach, 4.0), 0.0, "{name}");
            assert!(blend.weight(0.0, 4.0) > 0.3, "{name}");
            assert_eq!(blend.weight(0.3, 4.0), blend.weight(-0.3, 4.0));
        }
        assert!(Blend::named("fuzzy").is_err());
        for exact in [
            Blend::Cubic,
            Blend::Spline16,
            Blend::Spline36,
            Blend::Lanczos,
        ] {
            assert!((exact.weight(0.0, 4.0) - 1.0).abs() < 1e-12);
            assert!(exact.weight(1.0, 4.0).abs() < 1e-12);
        }
    }
}
