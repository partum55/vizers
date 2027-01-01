//! Colours for numbers.

use crate::color::Color;
use crate::error::{Error, Result};

/// Colours from the lowest value to the highest, evenly apart, with everything between two of them blended.
#[derive(Clone, Debug, PartialEq)]
pub struct Colormap {
    pub stops: Vec<Color>,
}

// One hue from light to dark, and two hues that meet in grey: the blue of the styles, and a red.
const BLUES: &[u32] = &[
    0xe4effc, 0xcce3fd, 0x9dc8f7, 0x6aabf1, 0x338ced, 0x2370cd, 0x1757ac, 0x0e3d7e, 0x0a2a58,
];
const DIVERGING: &[u32] = &[
    0x0f4a96, 0x2a78d6, 0x84b9f3, 0xefefef, 0xf4a9a9, 0xdc3c3d, 0x8f1d22,
];
const GRAY: &[u32] = &[0x000000, 0xffffff];

// The maps of matplotlib by Nathaniel Smith and Stéfan van der Walt, in the public domain (CC0), at 33 places.
const VIRIDIS: &[u32] = &[
    0x440154, 0x470d60, 0x48186a, 0x482374, 0x472d7b, 0x453781, 0x424086, 0x3e4989, 0x3b528b,
    0x375b8d, 0x33638d, 0x2f6b8e, 0x2c728e, 0x297a8e, 0x26828e, 0x23898e, 0x21918c, 0x1f988b,
    0x1fa088, 0x22a785, 0x28ae80, 0x32b67a, 0x3fbc73, 0x4ec36b, 0x5ec962, 0x70cf57, 0x84d44b,
    0x98d83e, 0xaddc30, 0xc2df23, 0xd8e219, 0xece51b, 0xfde725,
];

const MAGMA: &[u32] = &[
    0x000004, 0x030312, 0x0a0822, 0x130d34, 0x1d1147, 0x29115a, 0x36106b, 0x440f76, 0x51127c,
    0x5d177f, 0x6a1c81, 0x762181, 0x832681, 0x902a81, 0x9c2e7f, 0xaa337d, 0xb73779, 0xc43c75,
    0xd0416f, 0xdc4869, 0xe75263, 0xef5d5e, 0xf56b5c, 0xf9795d, 0xfc8961, 0xfd9869, 0xfea772,
    0xfeb67c, 0xfec488, 0xfed395, 0xfde2a3, 0xfcf0b2, 0xfcfdbf,
];

const INFERNO: &[u32] = &[
    0x000004, 0x040312, 0x0b0724, 0x150b37, 0x210c4a, 0x2f0a5b, 0x3d0965, 0x4a0c6b, 0x57106e,
    0x64156e, 0x71196e, 0x7d1e6d, 0x8a226a, 0x972766, 0xa32c61, 0xb0315b, 0xbc3754, 0xc73e4c,
    0xd24644, 0xdb503b, 0xe45a31, 0xeb6628, 0xf1731d, 0xf68013, 0xf98e09, 0xfb9d07, 0xfcac11,
    0xfbbc21, 0xf9cb35, 0xf5db4c, 0xf2ea69, 0xf3f68a, 0xfcffa4,
];

const PLASMA: &[u32] = &[
    0x0d0887, 0x220690, 0x310597, 0x3f049c, 0x4c02a1, 0x5901a5, 0x6600a7, 0x7201a8, 0x7e03a8,
    0x8a09a5, 0x9511a1, 0xa01a9c, 0xaa2395, 0xb32c8e, 0xbc3587, 0xc43e7f, 0xcc4778, 0xd35171,
    0xda5a6a, 0xe06363, 0xe66c5c, 0xeb7655, 0xf0804e, 0xf58b47, 0xf89540, 0xfba139, 0xfdac33,
    0xfeb82c, 0xfdc527, 0xfcd225, 0xf8df25, 0xf4ed27, 0xf0f921,
];

impl Colormap {
    pub const NAMES: [&str; 7] = [
        "blues",
        "diverging",
        "gray",
        "viridis",
        "magma",
        "inferno",
        "plasma",
    ];

    /// One of [`NAMES`](Self::NAMES), or with `_r` at its end the same the other way round.
    pub fn named(name: &str) -> Result<Self> {
        let (base, turned) = name
            .strip_suffix("_r")
            .map_or((name, false), |base| (base, true));
        let stops = match base {
            "blues" | "Blues" => BLUES,
            "diverging" | "coolwarm" => DIVERGING,
            "gray" | "grey" => GRAY,
            "viridis" => VIRIDIS,
            "magma" => MAGMA,
            "inferno" => INFERNO,
            "plasma" => PLASMA,
            _ => {
                return Err(Error::value(format!(
                    "no colour map {name:?}: there are {}",
                    Self::NAMES.join(", ")
                )));
            }
        };
        let mut stops: Vec<Color> = stops.iter().copied().map(Color::hex).collect();
        if turned {
            stops.reverse();
        }
        Ok(Self { stops })
    }

    /// The colour at `t` from 0 to 1. What is beyond gets the colour at the end, and what is not a number none at all.
    pub fn at(&self, t: f64) -> Color {
        let (Some(&first), false) = (self.stops.first(), t.is_nan()) else {
            return Color::hex(0).fade(0.0);
        };
        let place = t.clamp(0.0, 1.0) * (self.stops.len() - 1) as f64;
        let i = place as usize;
        let (a, b) = (
            self.stops.get(i).copied().unwrap_or(first),
            self.stops.get(i + 1),
        );
        let Some(&b) = b else { return a };
        let part = place - i as f64;
        let mix =
            |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * part).round() as u8;
        Color {
            r: mix(a.r, b.r),
            g: mix(a.g, b.g),
            b: mix(a.b, b.b),
            a: mix(a.a, b.a),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_run_from_end_to_end() {
        for name in Colormap::NAMES {
            let map = Colormap::named(name).unwrap();
            assert_eq!(map.at(0.0), map.stops[0]);
            assert_eq!(map.at(1.0), *map.stops.last().unwrap());
            assert_eq!(
                Colormap::named(&format!("{name}_r")).unwrap().at(0.0),
                map.at(1.0)
            );
        }
        assert_eq!(
            Colormap::named("gray").unwrap().at(0.5),
            Color::hex(0x808080)
        );
        assert_eq!(Colormap::named("viridis").unwrap().at(f64::NAN).a, 0);
        assert!(Colormap::named("jet").is_err());
    }
}
