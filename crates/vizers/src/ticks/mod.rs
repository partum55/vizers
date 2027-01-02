//! Round numbers for an axis, and how they are written.

pub mod dates;
pub mod find;
pub mod rule;
pub mod write;

/// The step nearest to `raw` among 1, 2, 2.5 and 5 times a power of ten.
fn round_step(raw: f64) -> f64 {
    let power = 10f64.powf(raw.log10().floor());
    let steps = [1.0, 2.0, 2.5, 5.0, 10.0].map(|m| m * power);
    let off = |s: f64| (s / raw).ln().abs();
    steps
        .into_iter()
        .min_by(|a, b| off(*a).total_cmp(&off(*b)))
        .unwrap_or(raw)
}

/// Round numbers from `lo` to `hi`, about `count` steps of them. `whole` keeps to whole numbers.
pub fn round_ticks(lo: f64, hi: f64, count: f64, whole: bool) -> Vec<f64> {
    let (lo, hi) = (lo.min(hi), lo.max(hi));
    let span = hi - lo;
    if !span.is_finite() || span <= 0.0 {
        return vec![lo];
    }
    let mut step = round_step(span / count.max(1.0));
    if whole {
        step = if step <= 1.0 {
            1.0
        } else if step == 2.5 {
            2.0
        } else {
            step
        };
    }
    // Half a thousandth of a step forgives rounding at the ends.
    let (first, last) = ((lo / step - 5e-4).ceil(), (hi / step + 5e-4).floor());
    if last - first >= 1000.0 {
        return vec![lo, hi];
    }
    let n = (last - first).max(-1.0) as i64;
    (0..=n).map(|i| (first + i as f64) * step + 0.0).collect()
}

/// Writes the numbers of one axis alike: as many decimals as the finest needs.
pub fn labels(ticks: &[f64]) -> Vec<String> {
    labels_within(ticks, -4, 9)
}

/// The same, with a power of ten where the largest number is under 10 to the power of `below`, or from 10 to the power of
/// `above` on.
pub fn labels_within(ticks: &[f64], below: i32, above: i32) -> Vec<String> {
    let top = ticks.iter().fold(0.0, |m: f64, t| m.max(t.abs()));
    if top == 0.0 || !top.is_finite() {
        return ticks.iter().map(|t| fixed(*t, 0)).collect();
    }
    let step = ticks
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .filter(|d| *d > 0.0)
        .fold(top, f64::min);
    let power = (top.log10() + 1e-12).floor() as i32;
    if power >= above || power < below {
        let unit = 10f64.powi(power);
        let digits = decimals(ticks.iter().map(|t| t / unit), step / unit);
        return ticks
            .iter()
            .map(|t| {
                if *t == 0.0 {
                    "0".into()
                } else {
                    format!("{}×10{}", fixed(t / unit, digits), superscript(power))
                }
            })
            .collect();
    }
    let digits = decimals(ticks.iter().copied(), step);
    ticks.iter().map(|t| fixed(*t, digits)).collect()
}

/// One number on its own, as short as it is exact.
pub fn short(v: f64) -> String {
    if v != 0.0 && !(1e-12..1e15).contains(&v.abs()) {
        return labels_within(&[v], -12, 15).remove(0);
    }
    let digits = (0..=15).find(|&d| {
        let scale = 10f64.powi(d);
        ((v * scale).round() / scale - v).abs() <= v.abs() * 1e-9
    });
    fixed(v, digits.unwrap_or(15) as usize)
}

/// Writes one value of data that spans `span`, with no more digits than can be seen.
pub fn value(v: f64, span: f64) -> String {
    // What can't be told from zero is zero.
    let v = if v.abs() < span.abs() / 2000.0 {
        0.0
    } else {
        v
    };
    let digits = (-(span.abs().max(f64::MIN_POSITIVE) / 200.0).log10())
        .ceil()
        .clamp(0.0, 12.0) as usize;
    if v != 0.0 && (v.abs() >= 1e9 || v.abs() < 1e-4) {
        return labels(&[v]).remove(0);
    }
    let text = fixed(v, digits);
    if digits == 0 {
        text
    } else {
        text.trim_end_matches('0').trim_end_matches('.').into()
    }
}

/// The least number of decimals that shows all values to a thousandth of a step.
fn decimals(values: impl Iterator<Item = f64> + Clone, step: f64) -> usize {
    (0..12)
        .find(|&d| {
            let scale = 10f64.powi(d);
            values
                .clone()
                .all(|v| ((v * scale).round() / scale - v).abs() <= step * 1e-3)
        })
        .unwrap_or(12) as usize
}

/// A true minus, and thin spaces between thousands from 10 000 on.
fn fixed(v: f64, digits: usize) -> String {
    let text = format!("{:.digits$}", v.abs());
    let (whole, rest) = text.split_at(text.find('.').unwrap_or(text.len()));
    let mut out = String::new();
    if v < 0.0 && text.bytes().any(|b| (b'1'..=b'9').contains(&b)) {
        out.push('−');
    }
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && whole.len() > 4 && (whole.len() - i) % 3 == 0 {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    out + rest
}

fn superscript(n: i32) -> String {
    n.to_string()
        .chars()
        .map(|c| match c {
            '-' => '⁻',
            '1' => '¹',
            '2' => '²',
            '3' => '³',
            '0' => '⁰',
            d => char::from_u32('⁰' as u32 + (d as u32 - '0' as u32)).unwrap_or(d),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_are_round() {
        assert_eq!(round_ticks(0.0, 70.0, 3.5, false), [0.0, 20.0, 40.0, 60.0]);
        assert_eq!(
            round_ticks(-1.0, 1.0, 4.0, false),
            [-1.0, -0.5, 0.0, 0.5, 1.0]
        );
        assert_eq!(
            round_ticks(0.8, 12.2, 5.7, true),
            [2.0, 4.0, 6.0, 8.0, 10.0, 12.0]
        );
        // Years, or counts of three: no halves.
        assert_eq!(
            round_ticks(2019.0, 2022.0, 8.0, true),
            [2019.0, 2020.0, 2021.0, 2022.0]
        );
        assert_eq!(round_ticks(5.0, 0.0, 5.0, false).len(), 6);
    }

    #[test]
    fn ticks_of_odd_limits() {
        assert_eq!(round_ticks(3.0, 3.0, 5.0, false), [3.0]);
        assert_eq!(round_ticks(f64::NAN, 1.0, 5.0, false).len(), 1);
        for (lo, hi) in [
            (1e-300, 3e-300),
            (1e300, 3e300),
            (1e15, 1e15 + 1.0),
            (-1e-9, 1e-9),
        ] {
            let t = round_ticks(lo, hi, 5.0, false);
            assert!(t.len() < 20 && t.iter().all(|t| t.is_finite()), "{t:?}");
        }
    }

    #[test]
    fn labels_are_alike() {
        assert_eq!(labels(&[0.0, 0.25, 0.5]), ["0.00", "0.25", "0.50"]);
        assert_eq!(labels(&[-10.0, 0.0, 10.0]), ["−10", "0", "10"]);
        assert_eq!(labels(&[0.1 + 0.2, 0.4]), ["0.3", "0.4"]);
        assert_eq!(labels(&[0.0, 2000.0, 4000.0]), ["0", "2000", "4000"]);
        assert_eq!(labels(&[0.0, 50_000.0]), ["0", "50\u{202f}000"]);
        assert_eq!(labels(&[0.0, 1e9, 2.5e9]), ["0", "1.0×10⁹", "2.5×10⁹"]);
        assert_eq!(labels(&[2e-5]), ["2×10⁻⁵"]);
        assert_eq!(labels(&[0.0]), ["0"]);
    }

    #[test]
    fn values_have_the_digits_one_can_see() {
        assert_eq!(value(64.0, 50.0), "64");
        assert_eq!(value(12.3456, 50.0), "12.3");
        assert_eq!(value(0.123456, 1.0), "0.123");
        assert_eq!(value(-0.0, 1.0), "0");
        assert_eq!(value(123456.0, 1e5), "123\u{202f}456");
    }
}
