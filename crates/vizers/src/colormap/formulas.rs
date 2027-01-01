//! Maps of matplotlib that are formulas: those of gnuplot and a few more.

use std::f64::consts::PI;

/// Red, green and blue at a place from 0 to 1. What is beyond that range is cut.
type Formula = fn(f64) -> [f64; 3];

pub(super) const NAMES: &[&str] = &[
    "afmhot",
    "cubehelix",
    "flag",
    "gist_heat",
    "gnuplot",
    "gnuplot2",
    "ocean",
    "pink",
    "prism",
    "rainbow",
];

pub(super) fn named(name: &str) -> Option<Formula> {
    Some(match name {
        "afmhot" => |x| [2.0 * x, 2.0 * x - 0.5, 2.0 * x - 1.0],
        "cubehelix" => cubehelix,
        "flag" => |x| {
            let wave = |turn: f64| ((x * 31.5 + turn) * PI).sin();
            [0.75 * wave(0.25) + 0.5, wave(0.0), 0.75 * wave(-0.25) + 0.5]
        },
        "gist_heat" => |x| [1.5 * x, 2.0 * x - 1.0, 4.0 * x - 3.0],
        "gnuplot" => |x| [x.sqrt(), x.powi(3), (2.0 * PI * x).sin()],
        "gnuplot2" => |x| {
            let blue = if x < 0.25 {
                4.0 * x
            } else if x < 0.92 {
                -2.0 * x + 1.84
            } else {
                x / 0.08 - 11.5
            };
            [x / 0.32 - 0.78125, 2.0 * x - 0.84, blue]
        },
        "ocean" => |x| [3.0 * x - 2.0, ((3.0 * x - 1.0) / 2.0).abs(), x],
        "pink" => pink,
        "prism" => |x| {
            let wave = |turn: f64| ((x * 20.9 + turn) * PI).sin();
            [
                0.75 * wave(0.25) + 0.67,
                0.75 * wave(-0.25) + 0.33,
                -1.1 * wave(0.0),
            ]
        },
        "rainbow" => |x| [(2.0 * x - 0.5).abs(), (PI * x).sin(), (PI / 2.0 * x).cos()],
        _ => return None,
    })
}

/// Between grey and `hot`, and lighter. It is known at 64 places with straight lines between them.
fn pink(x: f64) -> [f64; 3] {
    let known = |i: f64| {
        let x = i / 63.0;
        let hot = [
            0.0416 + (1.0 - 0.0416) * x / 0.365_079,
            (x - 0.365_079) / (0.746_032 - 0.365_079),
            (x - 0.746_032) / (1.0 - 0.746_032),
        ];
        hot.map(|v| ((2.0 * x + v.clamp(0.0, 1.0)) / 3.0).sqrt())
    };
    let low = (x * 63.0).floor().min(62.0);
    let (a, b) = (known(low), known(low + 1.0));
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * (x * 63.0 - low))
}

/// A spiral around the greys that gets lighter evenly, by D. A. Green.
fn cubehelix(x: f64) -> [f64; 3] {
    let size = x * (1.0 - x) / 2.0;
    let (sin, cos) = (2.0 * PI * (0.5 / 3.0 - 1.5 * x)).sin_cos();
    let part = |a: f64, b: f64| x + size * (a * cos + b * sin);
    [
        part(-0.14861, 1.78277),
        part(-0.29227, -0.90649),
        part(1.97294, 0.0),
    ]
}
