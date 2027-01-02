//! Where marks go.

use std::fmt;
use std::sync::Arc;

use super::dates::Rhythm;
use super::round_ticks;
use super::rule::Rule;
use crate::scale::{Scale, log, power};

/// Where the marks along an axis are.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Ticks {
    /// What the axis needs: round numbers, powers, dates or names, and as many as fit. Of small marks, as [`Axis::minor`] has
    /// them, those between the powers of a logarithmic axis, and none on others.
    ///
    /// [`Axis::minor`]: crate::Axis::minor
    #[default]
    Auto,
    None,
    At(Vec<f64>),
    /// With these words in place of the numbers.
    Named(Vec<f64>, Vec<String>),
    /// At round numbers, in no more steps than asked for.
    Round(Round),
    /// At whole steps from `from`.
    Every {
        step: f64,
        from: f64,
    },
    /// This many, evenly from end to end.
    Even(usize),
    /// At powers of a base, times each of `parts`, which are from 1 to less than the base. Of the powers there are no more than
    /// `most`.
    Powers {
        base: f64,
        parts: Vec<f64>,
        most: usize,
    },
    /// The same on both sides of zero, for an axis that is linear up to `linear`: nothing is marked there but zero.
    Mirrored {
        base: f64,
        parts: Vec<f64>,
        linear: f64,
        most: usize,
    },
    /// By the calendar, on an axis of dates.
    Dates(Rhythm),
    /// By a rule of the calendar, as the last working day of each month.
    Rule(Box<Rule>),
    /// So many steps between two large marks, for small ones. 0 is what goes with them: 4 or 5.
    Parts(usize),
    /// A function of your own, from the two ends.
    Custom(Finder),
}

/// How [`Ticks::Round`] chooses its numbers.
#[derive(Clone, Debug, PartialEq)]
pub struct Round {
    /// At most so many steps; 0 for as many as fit.
    pub steps: usize,
    /// What a step may be, from 1 to 10, times a power of ten.
    pub of: Vec<f64>,
    /// Only whole numbers.
    pub whole: bool,
    /// Whether the first and the last mark are left out, as where two charts meet.
    pub prune: (bool, bool),
    /// At least so many marks, with smaller steps than `of` allows if need be.
    pub least: usize,
}

impl Default for Round {
    fn default() -> Self {
        Self {
            steps: 0,
            of: vec![1.0, 2.0, 2.5, 5.0, 10.0],
            whole: false,
            prune: (false, false),
            least: 2,
        }
    }
}

/// A function that finds marks between two numbers.
#[derive(Clone)]
pub struct Finder(Arc<dyn Fn(f64, f64) -> Vec<f64> + Send + Sync>);

impl Finder {
    pub fn new(find: impl Fn(f64, f64) -> Vec<f64> + Send + Sync + 'static) -> Self {
        Self(Arc::new(find))
    }
}

impl fmt::Debug for Finder {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Finder({:p})", self.0)
    }
}

impl PartialEq for Finder {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// No axis has more marks than this.
const MOST: usize = 1000;

impl Ticks {
    /// A power of this base at each of its marks.
    pub fn powers(base: f64) -> Self {
        Self::Powers {
            base,
            parts: vec![1.0],
            most: 9,
        }
    }

    /// Its marks between two numbers, where it finds them without looking at the chart: an axis that chooses by itself has none.
    /// For dates the numbers are days since 1970.
    pub fn find(&self, lo: f64, hi: f64, calendar: &crate::calendar::Calendar) -> Vec<f64> {
        self.between(lo, hi, 9, calendar).unwrap_or_default()
    }

    /// Those of its marks that are from `lo` to `hi`, if that can be told without the size of the chart. `steps` is how many
    /// have room.
    pub(crate) fn between(
        &self,
        lo: f64,
        hi: f64,
        steps: usize,
        calendar: &crate::calendar::Calendar,
    ) -> Option<Vec<f64>> {
        let (lo, hi) = (lo.min(hi), lo.max(hi));
        let slack = 1e-10 * (hi - lo);
        let mut at = match self {
            Self::Auto | Self::Parts(_) => return None,
            Self::None => Vec::new(),
            Self::At(at) | Self::Named(at, _) => at.clone(),
            Self::Round(round) => {
                let steps = if round.steps == 0 { steps } else { round.steps };
                let mut at = at_most(lo, hi, steps, round);
                at.retain(|v| *v >= lo - slack && *v <= hi + slack);
                if round.prune.1 {
                    at.pop();
                }
                if round.prune.0 && !at.is_empty() {
                    at.remove(0);
                }
                at
            }
            Self::Every { step, from } => every(lo, hi, step.abs(), *from),
            Self::Even(n) => match n {
                0 => Vec::new(),
                1 => vec![lo],
                n => (0..*n)
                    .map(|i| lo + (hi - lo) * i as f64 / (n - 1) as f64)
                    .collect(),
            },
            Self::Powers { base, parts, most } => powers(lo, hi, *base, parts, *most),
            Self::Mirrored {
                base,
                parts,
                linear,
                most,
            } => {
                let side = |far: f64| match far >= *linear {
                    true => powers(*linear, far, *base, parts, *most),
                    false => Vec::new(),
                };
                let below = side(-lo).into_iter().rev().map(|v| -v);
                let zero = parts.contains(&1.0).then_some(0.0);
                below.chain(zero).chain(side(hi)).collect()
            }
            Self::Dates(rhythm) => rhythm.between(lo, hi, calendar),
            Self::Rule(rule) => rule.between(lo, hi, calendar),
            Self::Custom(finder) => (finder.0)(lo, hi),
        };
        at.retain(|v| *v >= lo - slack && *v <= hi + slack);
        at.truncate(MOST);
        Some(at)
    }
}

/// At whole steps from `from`.
fn every(lo: f64, hi: f64, step: f64, from: f64) -> Vec<f64> {
    if !(step > 0.0 && (hi - lo) / step < MOST as f64) {
        return Vec::new();
    }
    let (first, last) = (
        ((lo - from) / step - 1e-9).ceil(),
        ((hi - from) / step + 1e-9).floor(),
    );
    let n = (last - first).max(-1.0) as i64;
    (0..=n)
        .map(|i| from + (first + i as f64) * step + 0.0)
        .collect()
}

/// The smallest allowed step that makes no more than `steps` of them, as matplotlib's `MaxNLocator` takes it.
fn at_most(lo: f64, hi: f64, steps: usize, round: &Round) -> Vec<f64> {
    let span = hi - lo;
    if !(span > 0.0 && span.is_finite()) || round.of.is_empty() {
        return vec![lo];
    }
    let raw = span / steps.max(1) as f64;
    let unit = power(10.0, raw.log10().floor());
    let mut all: Vec<f64> = round
        .of
        .iter()
        .flat_map(|m| [m * unit * 0.1, m * unit, m * unit * 10.0])
        .collect();
    all.sort_by(f64::total_cmp);
    if round.whole {
        all.retain(|s| *s < 1.0 || (s - s.round()).abs() < 1e-3 * s);
    }
    let fits = all.iter().position(|s| *s >= raw * (1.0 - 1e-10));
    let last = fits.unwrap_or(all.len() - 1);
    let mut best = Vec::new();
    for step in all[..=last].iter().rev() {
        let step = if round.whole && hi.floor() - lo.ceil() >= round.least as f64 - 1.0 {
            step.max(1.0)
        } else {
            *step
        };
        best = every(lo, hi, step, 0.0);
        if best.len() >= round.least {
            break;
        }
    }
    best
}

/// Powers of `base` times each of `parts`. Where there would be more than `most` powers, only every second, every third, ...
fn powers(lo: f64, hi: f64, base: f64, parts: &[f64], most: usize) -> Vec<f64> {
    if hi <= 0.0 || base <= 1.0 {
        return Vec::new();
    }
    let lo = if lo > 0.0 { lo } else { hi * 1e-12 };
    let (first, last) = (
        (log(lo, base) - 1e-10).ceil() as i64,
        (log(hi, base) + 1e-10).floor() as i64,
    );
    let n = (last - first + 1).max(0) as usize;
    let most = most.max(1);
    let stride = (n.div_ceil(most)).max(1) as i64;
    let mut at = Vec::new();
    for k in first - 1..=last {
        if k.rem_euclid(stride) == 0 || parts.len() > 1 && stride == 1 {
            at.extend(parts.iter().map(|p| p * power(base, k as f64)));
        }
    }
    at.retain(|v| *v >= lo * (1.0 - 1e-10) && *v <= hi * (1.0 + 1e-10));
    at.sort_by(f64::total_cmp);
    at
}

/// Rows of marks for a scale that is not linear, from the densest to the sparsest. The first that fits is the one to take.
pub fn ladder(scale: &Scale, lo: f64, hi: f64, most: f64) -> Vec<Vec<f64>> {
    let (lo, hi) = (lo.min(hi), lo.max(hi));
    let mut rows: Vec<Vec<f64>> = Vec::new();
    let inside = |v: &f64| {
        let slack = 1e-10;
        let (a, b) = (scale.forward(lo), scale.forward(hi));
        let u = scale.forward(*v);
        u >= a.min(b) - slack * (b - a).abs() && u <= a.max(b) + slack * (b - a).abs()
    };
    let linear = |rows: &mut Vec<Vec<f64>>| {
        let mut count = most;
        while count >= 1.0 {
            let mut row = round_ticks(lo, hi, count, false);
            row.retain(|v| scale.holds(*v) && inside(v));
            rows.push(row);
            count *= 0.75;
        }
    };
    match scale {
        Scale::Log { base, .. } => {
            let (a, b) = (log(lo, *base), log(hi, *base));
            if !(a.is_finite() && b.is_finite()) {
                return rows;
            }
            if b - a < 0.9 {
                linear(&mut rows);
                return rows;
            }
            if *base == 10.0 && b - a <= 2.6 {
                rows.push(powers(lo, hi, 10.0, &[1.0, 2.0, 5.0], MOST));
            }
            for most in [60, 40, 24, 16, 12, 9, 7, 5, 4, 3, 2] {
                rows.push(powers(lo, hi, *base, &[1.0], most));
            }
        }
        Scale::SymLog { linear: near, .. } | Scale::Asinh { linear: near } => {
            let base = match scale {
                Scale::SymLog { base, .. } => *base,
                _ => 10.0,
            };
            let far = lo.abs().max(hi.abs());
            if far <= 2.0 * near || lo * hi > 0.0 && hi / lo < base && lo / hi < base {
                linear(&mut rows);
                return rows;
            }
            let (first, last) = (
                (log(*near, base) - 1e-10).ceil() as i64,
                (log(far, base) + 1e-10).floor() as i64,
            );
            for stride in 1..=(last - first).max(1) {
                let mut row = vec![0.0];
                // The largest power is always there.
                for k in (first..=last).rev().step_by(stride as usize) {
                    let v = power(base, k as f64);
                    row.extend([-v, v]);
                }
                row.sort_by(f64::total_cmp);
                row.retain(inside);
                rows.push(row);
            }
        }
        Scale::Logit { .. } => {
            let depth = (-log(lo.min(1.0 - hi).max(1e-15), 10.0)).ceil().max(1.0) as i32;
            if lo >= 0.1 && hi <= 0.9 {
                linear(&mut rows);
                return rows;
            }
            for stride in 1..=depth {
                let mut row = vec![0.5];
                for k in (1..=depth).step_by(stride as usize) {
                    let share = power(10.0, f64::from(-k));
                    row.extend([share, 1.0 - share]);
                }
                row.sort_by(f64::total_cmp);
                row.retain(inside);
                rows.push(row);
            }
        }
        _ => linear(&mut rows),
    }
    rows
}

/// Small marks between the large ones, for an axis that was not told where.
pub fn between(large: &[f64], lo: f64, hi: f64, scale: &Scale, parts: usize) -> Vec<f64> {
    let (lo, hi) = (lo.min(hi), lo.max(hi));
    let near = |v: f64| {
        let same = |l: &f64| (l - v).abs() <= 1e-9 * l.abs().max(v.abs());
        large.iter().any(same)
    };
    let mut at = Vec::new();
    match scale {
        Scale::Log { base, .. } => {
            let first = (log(lo, *base) - 1e-10).floor() as i64;
            let last = (log(hi, *base) + 1e-10).floor() as i64;
            let is_power = |v: &&f64| (log(**v, *base) - log(**v, *base).round()).abs() < 1e-9;
            let shown = large.iter().filter(is_power).count() as i64;
            let there = (log(hi, *base) + 1e-10).floor() - (log(lo, *base) - 1e-10).ceil() + 1.0;
            if last - first > 400 {
                return at;
            }
            for k in first..=last {
                let unit = power(*base, k as f64);
                if there as i64 > shown {
                    // Powers that have no number.
                    at.push(unit);
                } else {
                    at.extend(
                        (2..)
                            .map(f64::from)
                            .take_while(|m| m < base)
                            .map(|m| m * unit),
                    );
                }
            }
        }
        Scale::SymLog { linear, .. } | Scale::Asinh { linear } => {
            let base = match scale {
                Scale::SymLog { base, .. } => *base,
                _ => 10.0,
            };
            let first = (log(*linear, base) - 1e-10).ceil() as i64;
            let last = (log(lo.abs().max(hi.abs()), base) + 1e-10).floor() as i64;
            for k in first..=last.min(first + 400) {
                let unit = power(base, k as f64);
                let more = (2..).map(f64::from).take_while(|m| *m < base);
                at.extend(more.flat_map(|m| [-m * unit, m * unit]));
            }
        }
        _ => {
            let Some(step) = large
                .windows(2)
                .map(|w| (w[1] - w[0]).abs())
                .reduce(f64::min)
            else {
                return at;
            };
            let parts = match parts {
                0 => {
                    // Fifths of 1, 5 and 10, quarters of 2.
                    let lead = step / power(10.0, (step.log10() + 1e-9).floor());
                    let fifths = [1.0, 2.5, 5.0, 10.0]
                        .iter()
                        .any(|m| (lead - m).abs() < 1e-6);
                    if fifths { 5 } else { 4 }
                }
                n => n,
            };
            at = every(lo, hi, step / parts as f64, large[0]);
        }
    }
    at.retain(|v| *v >= lo && *v <= hi && !near(*v));
    at.sort_by(f64::total_cmp);
    at.truncate(MOST);
    at
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::Calendar;

    fn found(ticks: Ticks, lo: f64, hi: f64) -> Vec<f64> {
        ticks.between(lo, hi, 9, &Calendar::default()).unwrap()
    }

    #[test]
    fn each_kind_keeps_its_word() {
        let every = Ticks::Every {
            step: 3.0,
            from: 1.0,
        };
        assert_eq!(found(every, 0.0, 10.0), [1.0, 4.0, 7.0, 10.0]);
        assert_eq!(found(Ticks::Even(3), 0.0, 1.0), [0.0, 0.5, 1.0]);
        assert_eq!(
            found(Ticks::powers(10.0), 0.5, 2e3),
            [1.0, 10.0, 100.0, 1e3]
        );
        let parts = Ticks::Powers {
            base: 10.0,
            parts: vec![1.0, 3.0],
            most: 9,
        };
        assert_eq!(found(parts, 1.0, 40.0), [1.0, 3.0, 10.0, 30.0]);
        let squares = Finder::new(|_, hi| {
            (0..)
                .map(|i| f64::from(i * i))
                .take_while(|v| *v <= hi)
                .collect()
        });
        assert_eq!(
            found(Ticks::Custom(squares), 0.0, 10.0),
            [0.0, 1.0, 4.0, 9.0]
        );
        assert!(found(Ticks::None, 0.0, 1.0).is_empty());
        // What is silly does not hang.
        let tiny = Ticks::Every {
            step: 1e-300,
            from: 0.0,
        };
        assert!(found(tiny, 0.0, 1.0).is_empty());
    }

    #[test]
    fn round_numbers_are_no_more_than_asked_for() {
        let round = |steps, whole| {
            Ticks::Round(Round {
                steps,
                whole,
                ..Round::default()
            })
        };
        assert_eq!(
            found(round(5, false), 0.0, 1.0),
            [0.0, 0.2, 0.4, 0.6000000000000001, 0.8, 1.0]
        );
        assert_eq!(
            found(round(4, false), 0.0, 10.0),
            [0.0, 2.5, 5.0, 7.5, 10.0]
        );
        assert_eq!(found(round(4, true), 0.0, 10.0), [0.0, 5.0, 10.0]);
        let pruned = Ticks::Round(Round {
            steps: 2,
            prune: (true, false),
            ..Round::default()
        });
        assert_eq!(found(pruned, 0.0, 10.0), [5.0, 10.0]);
    }

    #[test]
    fn rows_for_other_scales() {
        let log = ladder(&Scale::log(10.0), 1.0, 1e4, 9.0);
        assert_eq!(log[0], [1.0, 10.0, 100.0, 1e3, 1e4]);
        let short = ladder(&Scale::log(10.0), 1.0, 100.0, 9.0);
        assert_eq!(short[0], [1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0]);
        // Less than one power has round numbers.
        assert!(ladder(&Scale::log(10.0), 20.0, 60.0, 5.0)[0].contains(&30.0));
        let sym = ladder(&Scale::sym_log(1.0), -100.0, 1000.0, 9.0);
        assert_eq!(sym[0], [-100.0, -10.0, -1.0, 0.0, 1.0, 10.0, 100.0, 1000.0]);
        let logit = ladder(&Scale::logit(), 0.005, 0.99, 9.0);
        assert_eq!(logit[0], [0.01, 0.1, 0.5, 0.9, 0.99]);
    }

    #[test]
    fn small_marks_are_between_the_large() {
        let log = between(&[1.0, 10.0], 1.0, 10.0, &Scale::log(10.0), 0);
        assert_eq!(log, [2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0]);
        let skipped = between(&[1.0, 100.0], 1.0, 1000.0, &Scale::log(10.0), 0);
        assert_eq!(skipped, [10.0, 1000.0]);
        assert_eq!(
            between(&[0.0, 2.0], 0.0, 2.0, &Scale::Linear, 0),
            [0.5, 1.0, 1.5]
        );
        assert_eq!(
            between(&[0.0, 2.0], 0.0, 3.0, &Scale::Linear, 2),
            [1.0, 3.0]
        );
    }
}
