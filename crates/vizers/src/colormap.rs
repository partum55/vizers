//! Colours for numbers.
//!
//! vizers has maps of its own, built here in OKLab so that lightness changes evenly: `azure`, `glow` for dark slides, `ink`
//! in greys, and `balance` and `balance_dark` with two hues that meet in grey. Beside them are all maps that matplotlib has,
//! under its names. Any name with `_r` at its end is the same map the other way round. `jet` and the other rainbows are
//! there for old code: their steps look larger and smaller than they are, so take another map for new charts.

mod formulas;
mod more;
mod tables;

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

use crate::color::Color;
use crate::error::{Error, Result};

/// How many steps a built-in map has.
pub const STEPS: usize = 256;

/// Colours from the lowest value to the highest, and those for values beyond.
#[derive(Clone, Debug, PartialEq)]
pub struct Colormap {
    pub name: String,
    /// Each takes an equal part of the way from 0 to 1. Never empty.
    pub stops: Vec<Color>,
    /// Below 0; `None` is the first stop.
    pub under: Option<Color>,
    /// Above 1; `None` is the last stop.
    pub over: Option<Color>,
    /// For what is not a number. Nothing is drawn by default.
    pub bad: Color,
}

/// OKLCH stops of the maps that vizers has of its own: position, lightness, chroma, hue in degrees.
type Stop = (f64, f64, f64, f64);

const AZURE: &[Stop] = &[
    (0.0, 0.955, 0.022, 238.0),
    (0.3, 0.768, 0.105, 246.0),
    (0.58, 0.585, 0.165, 256.0),
    (0.8, 0.44, 0.135, 259.0),
    (1.0, 0.305, 0.085, 262.0),
];
const GLOW: &[Stop] = &[
    (0.0, 0.265, 0.035, 262.0),
    (0.25, 0.42, 0.125, 260.0),
    (0.5, 0.6, 0.165, 255.0),
    (0.75, 0.785, 0.105, 236.0),
    (1.0, 0.96, 0.03, 210.0),
];
const INK: &[Stop] = &[(0.0, 0.955, 0.0, 0.0), (1.0, 0.215, 0.0, 0.0)];
const BALANCE: &[Stop] = &[
    (0.0, 0.34, 0.1, 260.0),
    (0.22, 0.56, 0.16, 256.0),
    (0.4, 0.82, 0.075, 250.0),
    (0.5, 0.95, 0.0, 250.0),
    (0.5, 0.95, 0.0, 45.0),
    (0.6, 0.84, 0.085, 48.0),
    (0.78, 0.62, 0.175, 42.0),
    (1.0, 0.37, 0.105, 38.0),
];
const BALANCE_DARK: &[Stop] = &[
    (0.0, 0.88, 0.07, 240.0),
    (0.22, 0.65, 0.16, 254.0),
    (0.4, 0.4, 0.08, 258.0),
    (0.5, 0.29, 0.0, 258.0),
    (0.5, 0.29, 0.0, 40.0),
    (0.6, 0.41, 0.085, 40.0),
    (0.78, 0.66, 0.17, 45.0),
    (1.0, 0.89, 0.07, 65.0),
];
const OWN: &[(&str, &[Stop])] = &[
    ("azure", AZURE),
    ("glow", GLOW),
    ("ink", INK),
    ("balance", BALANCE),
    ("balance_dark", BALANCE_DARK),
];

/// Maps that are straight lines between a few RGB colours, as matplotlib defines them.
const SIMPLE: &[(&str, &str)] = &[
    ("gray", "000000ffffff"),
    ("binary", "ffffff000000"),
    ("cool", "00ffffff00ff"),
    ("bwr", "0000ffffffffff0000"),
];

/// A colour part by part, each in straight lines between a few places.
type Parts = [&'static [(f64, f64)]; 3];

/// Maps whose red, green and blue turn at places of their own, as matplotlib defines them.
const PARTS: &[(&str, Parts)] = &[
    (
        "autumn",
        [&[(0.0, 1.0)], &[(0.0, 0.0), (1.0, 1.0)], &[(0.0, 0.0)]],
    ),
    (
        "spring",
        [
            &[(0.0, 1.0)],
            &[(0.0, 0.0), (1.0, 1.0)],
            &[(0.0, 1.0), (1.0, 0.0)],
        ],
    ),
    (
        "summer",
        [
            &[(0.0, 0.0), (1.0, 1.0)],
            &[(0.0, 0.5), (1.0, 1.0)],
            &[(0.0, 0.4)],
        ],
    ),
    (
        "winter",
        [
            &[(0.0, 0.0)],
            &[(0.0, 0.0), (1.0, 1.0)],
            &[(0.0, 1.0), (1.0, 0.5)],
        ],
    ),
    (
        "copper",
        [
            &[(0.0, 0.0), (0.809524, 1.0), (1.0, 1.0)],
            &[(0.0, 0.0), (1.0, 0.7812)],
            &[(0.0, 0.0), (1.0, 0.4975)],
        ],
    ),
    (
        "bone",
        [
            &[(0.0, 0.0), (0.746032, 0.652778), (1.0, 1.0)],
            &[
                (0.0, 0.0),
                (0.365079, 0.319444),
                (0.746032, 0.777778),
                (1.0, 1.0),
            ],
            &[(0.0, 0.0), (0.365079, 0.444444), (1.0, 1.0)],
        ],
    ),
    (
        "hot",
        [
            &[(0.0, 0.0416), (0.365079, 1.0), (1.0, 1.0)],
            &[(0.0, 0.0), (0.365079, 0.0), (0.746032, 1.0), (1.0, 1.0)],
            &[(0.0, 0.0), (0.746032, 0.0), (1.0, 1.0)],
        ],
    ),
];

fn part_at(part: &[(f64, f64)], t: f64) -> f64 {
    let after = part.partition_point(|p| p.0 < t);
    match (after.checked_sub(1).map(|i| part[i]), part.get(after)) {
        (Some(a), Some(b)) => a.1 + (b.1 - a.1) * (t - a.0) / (b.0 - a.0),
        (Some(a), None) => a.1,
        (None, b) => b.map_or(0.0, |b| b.1),
    }
}

/// The colour of one of [`PARTS`], or of `pink`, which is made of `hot` and grey.
fn of_parts(name: &str, t: f64) -> Option<Color> {
    let find = |name: &str| PARTS.iter().find(|m| m.0 == name).map(|m| m.1);
    let rgb = if name == "pink" {
        let hot = find("hot")?;
        // In 63 straight steps.
        let at = |k: f64| hot.map(|p| ((2.0 * k / 63.0 + part_at(p, k / 63.0)) / 3.0).sqrt());
        let k = (t * 63.0).floor().min(62.0);
        let (a, b, part) = (at(k), at(k + 1.0), t * 63.0 - k);
        [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * part)
    } else {
        find(name)?.map(|p| part_at(p, t))
    };
    let [r, g, b] = rgb.map(|v| (v * 255.0).round() as u8);
    Some(Color { r, g, b, a: 255 })
}

/// Maps that somebody gave a name to.
static REGISTERED: Mutex<BTreeMap<String, Colormap>> = Mutex::new(BTreeMap::new());

fn registered() -> MutexGuard<'static, BTreeMap<String, Colormap>> {
    REGISTERED.lock().unwrap_or_else(|e| e.into_inner())
}

/// The turns of one part of a colour: each is a place from 0 to 1, what the part comes to there, and what it goes on from.
pub type Turns = Vec<(f64, f64, f64)>;

impl Colormap {
    /// Gives a map to all who ask for it by its name, styles too. A name that a built-in map has is an error, and so is one that
    /// is taken unless `again`.
    pub fn register(self, again: bool) -> Result<()> {
        let (name, mut all) = (self.name.clone(), registered());
        let built_in = Self::names().contains(&name.trim_end_matches("_r"));
        if built_in || !again && all.contains_key(&name) {
            return Err(Error::value(format!(
                "there is a colour map {name:?} already"
            )));
        }
        all.insert(name, self);
        Ok(())
    }

    /// Takes the name from a map that was registered.
    pub fn unregister(name: &str) -> Option<Self> {
        registered().remove(name)
    }

    /// The names that were registered.
    pub fn registered() -> Vec<String> {
        registered().keys().cloned().collect()
    }

    /// A map in `n` steps whose red, green, blue and opacity each turn at places of their own, which go up from 0 to 1. With a
    /// `gamma` over 1 the steps are finer at the low end.
    pub fn by_parts(name: &str, parts: [&Turns; 4], n: usize, gamma: f64) -> Result<Self> {
        for turns in parts {
            let ends = turns.first().zip(turns.last());
            let whole = ends.is_some_and(|(a, b)| a.0 == 0.0 && b.0 == 1.0);
            if !whole || turns.windows(2).any(|w| w[0].0 > w[1].0) {
                return Err(Error::value(
                    "the places of each part of a colour go up from 0 to 1",
                ));
            }
        }
        if !(gamma > 0.0 && gamma.is_finite()) {
            return Err(Error::value("gamma is a number over 0"));
        }
        let part = |turns: &Turns, i: usize| {
            if i == 0 {
                return turns[0].2;
            }
            if i + 1 == n {
                return turns[turns.len() - 1].1;
            }
            let t = (i as f64 / (n - 1) as f64).powf(gamma);
            let k = turns.partition_point(|p| p.0 < t).max(1);
            let (a, b) = (turns[k - 1], turns[k]);
            a.2 + (b.1 - a.2) * (t - a.0) / (b.0 - a.0)
        };
        let color = |i| Color::from_parts(parts.map(|p| part(p, i)));
        Self::listed(name, (0..n).map(color).collect())
    }

    /// A built-in map: one of [`names`](Self::names), or with `_r` at its end the same the other way round. Or one that was
    /// [registered](Self::register).
    pub fn named(name: &str) -> Result<Self> {
        if let Some(map) = registered().get(name) {
            return Ok(map.clone());
        }
        if let Some(base) = name.strip_suffix("_r") {
            return Ok(Self::named(base)?.reversed());
        }
        let key = match name {
            "grey" => "gray",
            "Grays" => "Greys",
            "gist_gray" | "gist_grey" => "gray",
            "gist_yarg" | "gist_yerg" => "binary",
            _ => name,
        };
        if name == "twilight_shifted" {
            // It starts in the middle of the other.
            let mut map = Self::named("twilight")?;
            let half = map.stops.len() / 2;
            map.stops.rotate_left(half);
            map.stops.reverse();
            map.name = name.into();
            return Ok(map);
        }
        let find = |set: &[(&str, &str)]| Some(parse(set.iter().find(|m| m.0 == key)?.1));
        let own = OWN.iter().find(|m| m.0 == key).map(|(_, stops)| {
            let t = |i| i as f64 / (STEPS - 1) as f64;
            (0..STEPS).map(|i| oklch(at_stops(stops, t(i)))).collect()
        });
        let blend = |colors: Vec<Color>| between(&colors, STEPS);
        let lines = more::LINES.iter().find(|m| m.0 == key);
        let lines = lines.map(|(_, parts)| tabled(|t| parts.map(|p| on_lines(p, t))));
        own.or_else(|| find(tables::LISTED))
            .or_else(|| find(more::SMOOTH))
            .or_else(|| find(more::GROUPS))
            .or(lines)
            .or_else(|| formulas::named(key).map(tabled))
            .or_else(|| find(tables::BREWER).map(blend))
            .or_else(|| find(SIMPLE).map(blend))
            .or_else(|| {
                let t = |i| i as f64 / (STEPS - 1) as f64;
                (0..STEPS).map(|i| of_parts(key, t(i))).collect()
            })
            .map(|stops| Self::from_stops(key, stops))
            .ok_or_else(|| {
                Error::value(format!(
                    "no colour map {name:?}: there are {}, and each with _r at its end",
                    Self::names().join(", ")
                ))
            })
    }

    /// What [`named`](Self::named) knows.
    pub fn names() -> Vec<&'static str> {
        let own = OWN.iter().map(|m| m.0);
        let rest = [
            tables::LISTED,
            tables::BREWER,
            SIMPLE,
            more::SMOOTH,
            more::GROUPS,
        ];
        own.chain(rest.into_iter().flatten().map(|m| m.0))
            .chain(["twilight_shifted"])
            .chain(more::LINES.iter().map(|m| m.0))
            .chain(formulas::NAMES.iter().copied())
            .collect()
    }

    /// A map that blends evenly from each of these colours to the next.
    pub fn blended(name: &str, colors: &[Color]) -> Result<Self> {
        Self::listed(name, between(colors, STEPS))
    }

    /// A map in `n` steps through these colours, each at its place. The first is at 0, the last at 1, and none goes back.
    pub fn through(name: &str, stops: &[(f64, Color)], n: usize) -> Result<Self> {
        let rising = stops.windows(2).all(|w| w[0].0 <= w[1].0);
        let ends = stops.first().zip(stops.last());
        let whole = ends.is_some_and(|(a, b)| a.0 == 0.0 && (b.0 == 1.0 || stops.len() == 1));
        if !(rising && whole) {
            return Err(Error::value("the places of the colours go up from 0 to 1"));
        }
        let last = (n.max(2) - 1) as f64;
        let mut k = 0;
        let color = |i: usize| {
            let t = i as f64 / last;
            while k + 2 < stops.len() && t > stops[k + 1].0 {
                k += 1;
            }
            let (a, b) = (stops[k], stops[(k + 1).min(stops.len() - 1)]);
            let part = if b.0 > a.0 {
                (t - a.0) / (b.0 - a.0)
            } else {
                t - a.0
            };
            mixed(a.1, b.1, part.min(1.0))
        };
        Self::listed(name, (0..n).map(color).collect())
    }

    /// The colours of numbers, evenly from `low` to `high`; `None` is the least and the greatest of them.
    pub fn colors_of(&self, values: &[f64], low: Option<f64>, high: Option<f64>) -> Vec<Color> {
        let finite = || values.iter().copied().filter(|v| v.is_finite());
        let low = low.unwrap_or_else(|| finite().fold(f64::INFINITY, f64::min));
        let high = high.unwrap_or_else(|| finite().fold(f64::NEG_INFINITY, f64::max));
        let part = |v: f64| match v {
            v if !v.is_finite() => f64::NAN,
            _ if high == low => 0.5,
            v => (v - low) / (high - low),
        };
        values.iter().map(|v| self.at(part(*v))).collect()
    }

    /// A map of just these colours, with sharp steps between them.
    pub fn listed(name: &str, colors: Vec<Color>) -> Result<Self> {
        if colors.is_empty() {
            return Err(Error::value("a colour map needs at least one colour"));
        }
        Ok(Self::from_stops(name, colors))
    }

    fn from_stops(name: &str, stops: Vec<Color>) -> Self {
        Self {
            name: name.into(),
            stops,
            under: None,
            over: None,
            bad: Color {
                a: 0,
                ..Color::hex(0)
            },
        }
    }

    /// The same map the other way round. The colours for values beyond change places too.
    pub fn reversed(mut self) -> Self {
        self.stops.reverse();
        std::mem::swap(&mut self.under, &mut self.over);
        self.name = match self.name.strip_suffix("_r") {
            Some(base) => base.into(),
            None => self.name + "_r",
        };
        self
    }

    /// The same map in `n` sharp steps.
    pub fn resampled(mut self, n: usize) -> Self {
        let last = n.saturating_sub(1).max(1) as f64;
        self.stops = (0..n.max(1)).map(|i| self.at(i as f64 / last)).collect();
        self
    }

    /// The colour at `t`, where the map goes from 0 to 1.
    pub fn at(&self, t: f64) -> Color {
        let n = self.stops.len();
        let stop = |i: usize| self.stops.get(i).copied().unwrap_or(self.bad);
        if t.is_nan() {
            self.bad
        } else if t < 0.0 {
            self.under.unwrap_or(stop(0))
        } else if t > 1.0 {
            self.over.unwrap_or(stop(n.saturating_sub(1)))
        } else {
            stop(((t * n as f64) as usize).min(n.saturating_sub(1)))
        }
    }
}

impl Color {
    /// Whether dark words read better on this colour than light ones.
    pub fn is_light(self) -> bool {
        to_oklab(self)[0] > 0.67
    }

    /// This colour, blended with `other` until its lightness is well away from that of `paper`.
    pub(crate) fn apart_from(self, paper: Self, other: Self) -> Self {
        let far = |c: Self| (to_oklab(c)[0] - to_oklab(paper)[0]).abs() > 0.3;
        let blends = (0..=10).map(|k| other.fade(f64::from(k) / 10.0).over(self));
        blends.into_iter().find(|c| far(*c)).unwrap_or(other)
    }

    /// What is seen where this lies on `below`, which is opaque.
    pub(crate) fn over(self, below: Self) -> Self {
        let part = f64::from(self.a) / 255.0;
        let mix = |a: u8, b: u8| (f64::from(a) * part + f64::from(b) * (1.0 - part)).round() as u8;
        Self {
            r: mix(self.r, below.r),
            g: mix(self.g, below.g),
            b: mix(self.b, below.b),
            a: 255,
        }
    }
}

fn parse(hex: &str) -> Vec<Color> {
    let digit = |b: u8| char::from(b).to_digit(16).unwrap_or(0);
    let (colors, _) = hex.as_bytes().as_chunks::<6>();
    let number = |c: &[u8; 6]| c.iter().fold(0, |n, b| n << 4 | digit(*b));
    colors.iter().map(|c| Color::hex(number(c))).collect()
}

/// The colour that is so far on the way from one to another.
fn mixed(a: Color, b: Color, t: f64) -> Color {
    let mix = |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * t).round() as u8;
    Color {
        r: mix(a.r, b.r),
        g: mix(a.g, b.g),
        b: mix(a.b, b.b),
        a: mix(a.a, b.a),
    }
}

/// `n` colours on straight lines through `colors`, or none through none.
fn between(colors: &[Color], n: usize) -> Vec<Color> {
    let Some(last) = colors.len().checked_sub(1) else {
        return Vec::new();
    };
    let step = |i: usize| {
        let at = i as f64 / (n.max(2) - 1) as f64 * last as f64;
        let low = (at as usize).min(last.saturating_sub(1));
        mixed(colors[low], colors[(low + 1).min(last)], at - low as f64)
    };
    (0..n).map(step).collect()
}

/// The colours of a map that gives red, green and blue for each place, in all its steps.
fn tabled(parts: impl Fn(f64) -> [f64; 3]) -> Vec<Color> {
    let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let step = |i: usize| {
        let [r, g, b] = parts(i as f64 / (STEPS - 1) as f64).map(byte);
        Color { r, g, b, a: 255 }
    };
    (0..STEPS).map(step).collect()
}

/// The height at `t` of a line through points.
fn on_lines(points: &[(f64, f64)], t: f64) -> f64 {
    let reached = |w: &[(f64, f64)]| t <= w[1].0 && w[1].0 > w[0].0;
    let i = points.windows(2).position(reached);
    let (a, b) = match i {
        Some(i) => (points[i], points[i + 1]),
        None => return points.last().map_or(0.0, |p| p.1),
    };
    a.1 + (b.1 - a.1) * (t - a.0) / (b.0 - a.0)
}

/// Lightness, chroma and hue at `t`, on straight lines between stops.
fn at_stops(stops: &[Stop], t: f64) -> [f64; 3] {
    let i = stops
        .windows(2)
        .position(|w| t <= w[1].0 && w[1].0 > w[0].0)
        .unwrap_or(stops.len() - 2);
    let (a, b) = (stops[i], stops[i + 1]);
    let u = (t - a.0) / (b.0 - a.0);
    let mix = |x: f64, y: f64| x + (y - x) * u;
    [mix(a.1, b.1), mix(a.2, b.2), mix(a.3, b.3)]
}

/// OKLCH to sRGB (B. Ottosson, <https://bottosson.github.io/posts/oklab/>), with less chroma where sRGB ends.
fn oklch([l, mut c, h]: [f64; 3]) -> Color {
    let (sin, cos) = h.to_radians().sin_cos();
    loop {
        let (a, b) = (c * cos, c * sin);
        let lms = [
            l + 0.396_337_777_4 * a + 0.215_803_757_3 * b,
            l - 0.105_561_345_8 * a - 0.063_854_172_8 * b,
            l - 0.089_484_177_5 * a - 1.291_485_548 * b,
        ]
        .map(|v| v * v * v);
        let rgb = [
            4.076_741_662_1 * lms[0] - 3.307_711_591_3 * lms[1] + 0.230_969_929_2 * lms[2],
            -1.268_438_004_6 * lms[0] + 2.609_757_401_1 * lms[1] - 0.341_319_396_5 * lms[2],
            -0.004_196_086_3 * lms[0] - 0.703_418_614_7 * lms[1] + 1.707_614_701 * lms[2],
        ];
        if c <= 0.0 || rgb.iter().all(|v| (-1e-4..=1.0001).contains(v)) {
            let [r, g, b] = rgb.map(|v| {
                let v = v.clamp(0.0, 1.0);
                let v = if v <= 0.003_130_8 {
                    12.92 * v
                } else {
                    1.055 * v.powf(1.0 / 2.4) - 0.055
                };
                (v * 255.0).round() as u8
            });
            return Color { r, g, b, a: 255 };
        }
        c = (c - 0.002).max(0.0);
    }
}

fn to_oklab(c: Color) -> [f64; 3] {
    let [r, g, b] = [c.r, c.g, c.b].map(|v| {
        let v = f64::from(v) / 255.0;
        if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    });
    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
    [
        0.210_454_255_3 * l + 0.793_617_785 * m - 0.004_072_046_8 * s,
        1.977_998_495_1 * l - 2.428_592_205 * m + 0.450_593_709_9 * s,
        0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766 * s,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lightness(name: &str) -> Vec<f64> {
        let map = Colormap::named(name).unwrap();
        map.stops.iter().map(|c| to_oklab(*c)[0]).collect()
    }

    #[test]
    fn every_name_is_a_full_opaque_map() {
        for name in Colormap::names() {
            let map = Colormap::named(name).unwrap();
            assert!(!map.stops.is_empty(), "{name}");
            assert!(map.stops.iter().all(|c| c.a == 255), "{name}");
            let back = Colormap::named(&format!("{name}_r")).unwrap();
            assert_eq!((back.at(0.0), back.at(1.0)), (map.at(1.0), map.at(0.0)));
            assert_eq!(back.reversed(), map);
        }
        let wrong = Colormap::named("rainbows").unwrap_err().to_string();
        assert!(wrong.contains("azure"), "{wrong}");
    }

    #[test]
    fn own_maps_of_one_hue_change_lightness_one_way() {
        for (name, sign) in [("azure", -1.0), ("ink", -1.0), ("glow", 1.0)] {
            let l = lightness(name);
            // Rounding to whole bytes can undo a little.
            let even = l.windows(2).all(|w| (w[1] - w[0]) * sign > -0.003);
            assert!(even && (l[255] - l[0]) * sign > 0.6, "{name}");
        }
    }

    #[test]
    fn own_maps_of_two_hues_meet_in_grey() {
        for name in ["balance", "balance_dark"] {
            let c = Colormap::named(name).unwrap().at(0.5);
            assert!(c.r.abs_diff(c.g) < 6 && c.g.abs_diff(c.b) < 6, "{c:?}");
            let l = lightness(name);
            let even = (0..128).all(|i| (l[i] - l[255 - i]).abs() < 0.08);
            assert!(even, "{name}");
        }
    }

    #[test]
    fn values_beyond_have_their_own_colours() {
        let mut map = Colormap::named("gray").unwrap();
        let (black, white) = (Color::hex(0), Color::hex(0xffffff));
        assert_eq!(
            [-1.0, 0.0, 1.0, 9.0].map(|t| map.at(t)),
            [black, black, white, white]
        );
        assert_eq!(map.at(f64::NAN).a, 0);
        let [low, high, bad] = [0x010203, 0x040506, 0x070809].map(Color::hex);
        (map.under, map.over, map.bad) = (Some(low), Some(high), bad);
        assert_eq!([-0.1, 1.1, f64::NAN].map(|t| map.at(t)), [low, high, bad]);
        assert_eq!(map.reversed().at(-0.1), high);
    }

    #[test]
    fn a_listed_map_has_only_its_colours() {
        let colors = [10, 20, 30].map(Color::hex).to_vec();
        let map = Colormap::listed("three", colors.clone()).unwrap();
        let blue = [0.0, 0.33, 0.34, 0.66, 0.67, 1.0].map(|t| map.at(t).b);
        assert_eq!(blue, [10, 10, 20, 20, 30, 30]);
        assert!(
            Colormap::listed("none", vec![]).is_err() && Colormap::blended("none", &[]).is_err()
        );
        assert_eq!(
            Colormap::blended("one", &colors[..1]).unwrap().at(0.7),
            colors[0]
        );
        let few = Colormap::named("viridis").unwrap().resampled(3);
        assert_eq!(few.stops.len(), 3);
    }

    #[test]
    fn a_registered_map_is_known_by_its_name() {
        let map = Colormap::listed("mine", vec![Color::hex(1), Color::hex(2)]).unwrap();
        map.clone().register(false).unwrap();
        assert!(map.clone().register(false).is_err() && map.clone().register(true).is_ok());
        assert_eq!(Colormap::named("mine").unwrap(), map);
        assert_eq!(Colormap::named("mine_r").unwrap().stops[0], Color::hex(2));
        assert_eq!(Colormap::unregister("mine"), Some(map));
        assert!(Colormap::named("mine").is_err());
        let taken = Colormap::named("gray").unwrap();
        assert!(taken.register(true).is_err());
    }

    #[test]
    fn parts_turn_where_they_say() {
        let flat = vec![(0.0, 0.0, 0.0), (1.0, 0.0, 0.0)];
        let red = vec![(0.0, 9.0, 0.0), (0.5, 0.4, 1.0), (1.0, 0.0, 9.0)];
        let full = vec![(0.0, 1.0, 1.0), (1.0, 1.0, 1.0)];
        let map = Colormap::by_parts("m", [&red, &flat, &flat, &full], 5, 1.0).unwrap();
        let reds: Vec<u8> = map.stops.iter().map(|c| c.r).collect();
        assert_eq!(reds, [0, 51, 102, 128, 0]);
        assert!(Colormap::by_parts("m", [&flat, &flat, &flat, &vec![]], 5, 1.0).is_err());
    }

    #[test]
    fn words_turn_light_on_dark_colours() {
        assert!(Color::hex(0xffffff).is_light() && !Color::hex(0x14285a).is_light());
    }
}
