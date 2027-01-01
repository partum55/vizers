//! Where the axes end.

use crate::artists::Scope;
use crate::axes::Axes;
use crate::figure::Figure;
use crate::space::View;
use crate::style::Style;

/// The ends of the three axes of an axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub ends: [(f64, f64); 3],
    /// Along which axes there are only whole numbers.
    pub whole: [bool; 3],
}

impl Limits {
    /// Where values are in the box of the chart, from 0 to 1.
    pub fn unit(&self, axis: usize, v: f64) -> f64 {
        let (lo, hi) = self.ends[axis];
        (v - lo) / (hi - lo)
    }

    /// The value at a place in the box: the way back of [`unit`](Self::unit).
    pub fn value(&self, axis: usize, unit: f64) -> f64 {
        let (lo, hi) = self.ends[axis];
        lo + unit * (hi - lo)
    }

    pub fn holds(&self, axis: usize, v: f64) -> bool {
        (-1e-9..=1.0 + 1e-9).contains(&self.unit(axis, v))
    }

    /// Limits that hold what both do.
    pub fn union(&self, other: &Self) -> Self {
        let mut all = *self;
        for (a, b) in all.ends.iter_mut().zip(other.ends) {
            *a = if a.0 <= a.1 {
                (a.0.min(b.0), a.1.max(b.1))
            } else {
                (a.0.max(b.0), a.1.min(b.1))
            };
        }
        for (a, b) in all.whole.iter_mut().zip(other.whole) {
            *a &= b;
        }
        all
    }
}

/// How far the data goes along one axis, and what the axis may do about it.
#[derive(Clone, Copy, Debug)]
pub struct Extent {
    lo: f64,
    hi: f64,
    whole: bool,
    margin: f64,
    to_zero: bool,
    names: bool,
}

impl Extent {
    const NONE: Self = Self {
        lo: f64::INFINITY,
        hi: f64::NEG_INFINITY,
        whole: true,
        margin: 0.0,
        to_zero: false,
        names: false,
    };

    /// A value of the data. What is not finite is left out.
    pub fn add(&mut self, v: f64) {
        self.add_whole(v);
        self.reach(v);
    }

    /// Makes room for a value that is not one of the data, such as the edge of a bar.
    pub fn reach(&mut self, v: f64) {
        if v.is_finite() {
            self.lo = self.lo.min(v);
            self.hi = self.hi.max(v);
        }
    }

    /// Notes whether a value of the data is a whole number: an axis of whole numbers has no halves.
    pub fn add_whole(&mut self, v: f64) {
        self.whole &= !v.is_finite() || v.fract() == 0.0;
    }

    /// Asks for room beyond the data, as a part of how far it goes. The greatest wish counts.
    pub fn margin(&mut self, part: f64) {
        self.margin = self.margin.max(part);
    }

    /// Starts the axis at zero if that is near.
    pub fn to_zero(&mut self) {
        self.to_zero = true;
    }

    /// Gives every name on the axis, if it is one of names, as much room as the others.
    pub fn room_for_names(&mut self) {
        self.names = true;
    }

    fn merge(&mut self, other: &Self) {
        self.lo = self.lo.min(other.lo);
        self.hi = self.hi.max(other.hi);
        self.whole &= other.whole;
        self.margin = self.margin.max(other.margin);
        self.to_zero |= other.to_zero;
        self.names |= other.names;
    }

    fn of(ax: &Axes, axis: usize, style: &Style) -> Self {
        let mut e = Self::NONE;
        let flat = ax.view == View::Flat;
        for artist in ax.artists.iter().filter(|a| a.common().visible) {
            artist.extent(axis, Scope { style, flat }, &mut e);
        }
        let names = ax.axis(axis).names.len();
        if e.names && names > 0 && flat {
            e.reach(-0.5);
            e.reach(names as f64 - 0.5);
            e.margin = 0.0;
        }
        e
    }

    fn ends(&self) -> (f64, f64) {
        let (lo, hi) = (self.lo, self.hi);
        if lo > hi {
            return (0.0, 1.0);
        }
        let span = hi - lo;
        if span <= hi.abs().max(lo.abs()) * 1e-12 {
            let room = if lo == 0.0 {
                0.5
            } else {
                (lo.abs() * 0.05).max(lo.abs().min(1.0) * 0.5)
            };
            return if self.to_zero && lo == 0.0 {
                (0.0, 1.0)
            } else {
                (lo - room, hi + room)
            };
        }
        let near = |edge: f64| self.to_zero && edge <= 0.25 * span;
        (
            if lo >= 0.0 && near(lo) {
                0.0
            } else {
                lo - self.margin * span
            },
            if hi <= 0.0 && near(-hi) {
                0.0
            } else {
                hi + self.margin * span
            },
        )
    }
}

/// The ends of all axes of all charts.
pub fn limits(figure: &Figure, style: &Style) -> Vec<Limits> {
    ends(figure, &extents(figure, style))
}

/// The same for figures that follow each other. What follows the data holds the data of all of them, so that it is the same in
/// each; limits that were set are each figure's own, so that a window over the data can move.
pub fn limits_of_all(figures: &[Figure], style: &Style) -> Vec<Vec<Limits>> {
    let mut all: Vec<[Extent; 3]> = Vec::new();
    for figure in figures {
        for (i, extent) in extents(figure, style).iter().enumerate() {
            match all.get_mut(i) {
                Some(so_far) => (0..3).for_each(|axis| so_far[axis].merge(&extent[axis])),
                None => all.push(*extent),
            }
        }
    }
    figures.iter().map(|figure| ends(figure, &all)).collect()
}

/// The chart whose limits along `axis` chart `i` has. It may share with one that shares in turn.
fn leader(figure: &Figure, mut i: usize, axis: usize) -> usize {
    for _ in 0..figure.axes.len() {
        match figure.axes[i].share.get(axis).copied().flatten() {
            Some(of) => i = of,
            None => break,
        }
    }
    i
}

/// How far the data of each chart goes, and with it that of the charts that share its axes.
fn extents(figure: &Figure, style: &Style) -> Vec<[Extent; 3]> {
    let mut extents: Vec<[Extent; 3]> = figure
        .axes
        .iter()
        .map(|ax| [0, 1, 2].map(|i| Extent::of(ax, i, style)))
        .collect();
    for axis in 0..2 {
        for i in 0..extents.len() {
            let own = extents[i][axis];
            extents[leader(figure, i, axis)][axis].merge(&own);
        }
    }
    extents
}

fn ends(figure: &Figure, extents: &[[Extent; 3]]) -> Vec<Limits> {
    let leader = |i, axis| leader(figure, i, axis);
    (0..figure.axes.len())
        .map(|i| {
            let whole = [0, 1, 2].map(|axis| extents[leader(i, axis)][axis].whole);
            let ends = [0, 1, 2].map(|axis| {
                let (lo, hi) = extents[leader(i, axis)][axis].ends();
                // Own limits first, then those of the chart that it shares with.
                let (own, shared) = (
                    figure.axes[i].axis(axis).limits,
                    figure.axes[leader(i, axis)].axis(axis).limits,
                );
                let (lo, hi) = (
                    own.0.or(shared.0).unwrap_or(lo),
                    own.1.or(shared.1).unwrap_or(hi),
                );
                let (lo, hi) = if lo == hi {
                    (lo - 0.5, hi + 0.5)
                } else {
                    (lo, hi)
                };
                if figure.axes[i].axis(axis).inverted
                    || figure.axes[leader(i, axis)].axis(axis).inverted
                {
                    (hi, lo)
                } else {
                    (lo, hi)
                }
            });
            Limits { ends, whole }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ends(ax: impl Fn(&mut Axes)) -> [(f64, f64); 3] {
        let mut figure = Figure::subplots(1, 1);
        ax(figure.ax(0));
        figure.limits(&Style::simple())[0].ends
    }

    #[test]
    fn limits_follow_the_data() {
        // Bars stand on zero with room above them, and half a step beside them.
        let e = ends(|ax| {
            ax.bar(["a", "b", "c"], [1.0, 2.0, 4.0]).unwrap();
        });
        assert_eq!(e[0], (-0.5, 2.5));
        assert_eq!(e[1], (0.0, 4.2));
        // A line far from zero stays there, and one near to it goes down to it.
        let e = ends(|ax| {
            ax.plot([0.0, 100.0], [1000.0, 1100.0]).unwrap();
        });
        assert_eq!(e[1], (995.0, 1105.0));
        assert_eq!(e[0], (-2.0, 102.0));
        assert_eq!(
            ends(|ax| {
                ax.plot([0, 1], [12, 64]).unwrap();
            })[1]
                .0,
            0.0
        );
        // Gaps, one value and no data.
        assert_eq!(
            ends(|ax| {
                ax.plot([0.0, 1.0, 2.0], [-1.0, f64::NAN, 1.0]).unwrap();
            })[1],
            (-1.1, 1.1)
        );
        assert_eq!(
            ends(|ax| {
                ax.plot([1], [5]).unwrap();
            })[1],
            (4.5, 5.5)
        );
        assert_eq!(ends(|_| {})[0], (0.0, 1.0));
        // What is asked for wins, half of it too.
        let e = ends(|ax| {
            ax.plot([0, 10], [0, 10]).unwrap();
            ax.x.limits = (Some(20.0), None);
        });
        assert_eq!(e[0], (20.0, 10.2));
    }

    #[test]
    fn shared_axes_end_together() {
        let mut f = Figure::subplots(2, 1);
        f.ax(0).plot([0, 1], [-5, 1]).unwrap();
        f.ax(1).plot([0, 1], [0, 5]).unwrap();
        f.share(1, 0, 1);
        let limits = f.limits(&Style::simple());
        assert_eq!(limits[0].ends[1], limits[1].ends[1]);
        assert_eq!(limits[1].ends[1], (-5.5, 5.5));
        // In a ring too, where each asks for the limits of the next one.
        f.share(0, 1, 1);
        f.share(0, 0, 1);
        assert_eq!(f.limits(&Style::simple())[0].ends[1], (-5.5, 5.5));
    }

    #[test]
    fn figures_that_follow_each_other_hold_all_data() {
        let figure = |y: &[f64], window: Option<f64>| {
            let mut f = Figure::subplots(1, 1);
            let x: Vec<f64> = (0..y.len()).map(|i| i as f64).collect();
            f.ax(0).plot(&x, y).unwrap();
            f.ax(0).x.limits = (None, window);
            f
        };
        // A frame without data yet says nothing of where the axes end.
        let all = [figure(&[], None), figure(&[1000.0, 1100.0], None)];
        let limits = limits_of_all(&all, &Style::simple());
        assert_eq!(limits[0][0].ends[1], (995.0, 1105.0));
        assert_eq!(limits[0], limits[1]);
        // Limits that were set are each figure's own: a window that moves.
        let all = [
            figure(&[0.0, 1.0], Some(3.0)),
            figure(&[0.0, 9.0], Some(4.0)),
        ];
        let limits = limits_of_all(&all, &Style::simple());
        assert_eq!((limits[0][0].ends[0].1, limits[1][0].ends[0].1), (3.0, 4.0));
        assert_eq!(limits[0][0].ends[1], limits[1][0].ends[1]);
    }
}
