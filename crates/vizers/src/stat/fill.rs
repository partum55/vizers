//! The outlines of the area between two curves.

use super::Steps;
use crate::error::{Error, Result};

/// The closed outlines of the area between `low` and `high` over `x`, one for each run where `keep` holds and all three
/// are finite. With `interpolate` a run reaches to where the curves cross, rather than stopping at its last point.
pub fn between(
    x: &[f64],
    low: &[f64],
    high: &[f64],
    keep: Option<&[bool]>,
    interpolate: bool,
    step: Option<Steps>,
) -> Result<Vec<Vec<[f64; 2]>>> {
    let n = x.len();
    if low.len() != n || high.len() != n || keep.is_some_and(|k| k.len() != n) {
        return Err(Error::value(
            "x, both curves and where must have the same length",
        ));
    }
    let finite = |i: usize| x[i].is_finite() && low[i].is_finite() && high[i].is_finite();
    let inside = |i: usize| finite(i) && keep.is_none_or(|k| k[i]);
    let mut outlines = vec![];
    let mut i = 0;
    while i < n {
        if !inside(i) {
            i += 1;
            continue;
        }
        let from = i;
        while i < n && inside(i) {
            i += 1;
        }
        // The crossing between two neighbours, where there is one to reach for.
        let crossing = |a: usize, b: usize| {
            let (da, db) = (high[a] - low[a], high[b] - low[b]);
            if !interpolate || !finite(a) || !finite(b) || da == db || da * db > 0.0 {
                return None;
            }
            let t = da / (da - db);
            Some([x[a] + t * (x[b] - x[a]), high[a] + t * (high[b] - high[a])])
        };
        let side = |curve: &[f64]| match step {
            Some(at) => at.corners(&x[from..i], &curve[from..i]),
            None => (x[from..i].to_vec(), curve[from..i].to_vec()),
        };
        let (top_x, top) = side(high);
        let (low_x, bottom) = side(low);
        let mut outline = Vec::with_capacity(2 * top.len() + 2);
        outline.extend((from > 0).then(|| crossing(from - 1, from)).flatten());
        outline.extend(top_x.iter().zip(&top).map(|(&x, &y)| [x, y]));
        outline.extend((i < n).then(|| crossing(i - 1, i)).flatten());
        outline.extend(low_x.iter().zip(&bottom).rev().map(|(&x, &y)| [x, y]));
        outlines.push(outline);
    }
    Ok(outlines)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(p: &[[f64; 2]]) -> f64 {
        let next = p.iter().cycle().skip(1);
        0.5 * p
            .iter()
            .zip(next)
            .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
            .sum::<f64>()
            .abs()
    }

    #[test]
    fn covers_the_area_between() {
        let o = between(
            &[0.0, 1.0, 3.0],
            &[0.0; 3],
            &[2.0, 2.0, 4.0],
            None,
            false,
            None,
        )
        .unwrap();
        assert_eq!(o.len(), 1);
        assert_eq!(area(&o[0]), 8.0);
    }

    #[test]
    fn gaps_split_it() {
        let (x, y) = ([0.0, 1.0, 2.0, 3.0, 4.0], [1.0, 1.0, f64::NAN, 1.0, 1.0]);
        assert_eq!(
            between(&x, &[0.0; 5], &y, None, false, None).unwrap().len(),
            2
        );
        let keep = [true, true, true, false, true];
        assert_eq!(
            between(&x, &[0.0; 5], &[1.0; 5], Some(&keep), false, None)
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn interpolation_reaches_the_crossing() {
        let (x, y, keep) = ([0.0, 1.0, 2.0], [-1.0, 1.0, 1.0], [false, true, true]);
        let short = between(&x, &[0.0; 3], &y, Some(&keep), false, None).unwrap();
        let full = between(&x, &[0.0; 3], &y, Some(&keep), true, None).unwrap();
        assert_eq!((area(&short[0]), area(&full[0])), (1.0, 1.25));
        assert_eq!(full[0][0], [0.5, 0.0]);
    }

    #[test]
    fn steps_make_rectangles() {
        let o = between(
            &[0.0, 1.0, 2.0],
            &[0.0; 3],
            &[1.0, 2.0, 5.0],
            None,
            false,
            Some(Steps::After),
        )
        .unwrap();
        assert_eq!(area(&o[0]), 3.0);
    }
}
