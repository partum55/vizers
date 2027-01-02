//! Where the axes end.

use super::fit::fitted;
use std::f64::consts::TAU;

use crate::artists::{Artist, Scope};
use crate::axes::{Axes, Over};
use crate::axis::Axis;
use crate::calendar::Calendar;
use crate::figure::Figure;
use crate::plane::Plane;
use crate::scale::{Scale, Warp, log, power};
use crate::space::View;
use crate::style::Style;
use crate::transform::{Affine, Transform};
use crate::tween::mix;

/// The ends of the three axes of an axes, and how its numbers are spread between them.
#[derive(Clone, Debug, PartialEq)]
pub struct Limits {
    pub ends: [(f64, f64); 3],
    /// Along which axes there are only whole numbers.
    pub whole: [bool; 3],
    scales: [Scale; 3],
    /// The ends on the scales.
    places: [(f64, f64); 3],
    /// The scale that the marks go by, where that is not the one of the axis: on an axis in other units.
    marks: [Option<Scale>; 3],
    dates: [Option<Calendar>; 3],
    /// Whether `x` goes around, so that an angle is also the one a turn further.
    round: bool,
    /// The number of the chart that they are of.
    pub(crate) chart: usize,
}

/// How far beyond the end something is that has no place at all, in lengths of the axis.
const FAR: f64 = 10.0;

impl Limits {
    fn new(
        ends: [(f64, f64); 3],
        whole: [bool; 3],
        scales: [Scale; 3],
        dates: [Option<Calendar>; 3],
        round: bool,
    ) -> Self {
        Self {
            ends,
            whole,
            places: std::array::from_fn(|i| on(&scales[i], ends[i])),
            scales,
            marks: [None, None, None],
            dates,
            round,
            chart: 0,
        }
    }

    /// Makes an axis that of another chart in other units.
    fn follow(&mut self, under: &Self, axis: usize, warp: &Warp) {
        let (lo, hi) = under.ends[axis];
        let (there, back) = (under.scales[axis].clone(), under.scales[axis].clone());
        let (forward, undo) = (warp.clone(), warp.clone());
        self.scales[axis] = Scale::custom(
            move |v| there.forward(undo.back(v)),
            move |u| forward.forward(back.back(u)),
        );
        self.ends[axis] = (warp.forward(lo), warp.forward(hi));
        self.places[axis] = under.places[axis];
        self.marks[axis] = Some(under.scales[axis].clone());
        self.whole[axis] = false;
    }

    /// The same with other ends of `x` and `y`.
    pub(crate) fn reaching(&self, ends: [(f64, f64); 2]) -> Self {
        let mut other = self.clone();
        for (axis, ends) in ends.into_iter().enumerate() {
            other.ends[axis] = ends;
            other.places[axis] = on(&other.scales[axis], ends);
        }
        other
    }

    /// Those of a page, which goes from 0 to 1 both ways.
    pub(crate) fn whole_page() -> Self {
        let scales = [Scale::Linear, Scale::Linear, Scale::Linear];
        Self::new(
            [(0.0, 1.0); 3],
            [false; 3],
            scales,
            [None, None, None],
            false,
        )
    }

    pub fn scale(&self, axis: usize) -> &Scale {
        &self.scales[axis]
    }

    /// Whether a step of `x` or `y` is as long everywhere.
    pub(crate) fn is_linear(&self) -> bool {
        self.scales[..2].iter().all(|s| *s == Scale::Linear)
    }

    /// The ends of an axis on its scale.
    pub(crate) fn places(&self, axis: usize) -> (f64, f64) {
        self.places[axis]
    }

    /// Other ends on the scale of an axis.
    pub(super) fn set_places(&mut self, axis: usize, (lo, hi): (f64, f64)) {
        let ends = (self.scales[axis].back(lo), self.scales[axis].back(hi));
        if ends.0.is_finite() && ends.1.is_finite() {
            (self.places[axis], self.ends[axis]) = ((lo, hi), ends);
        }
    }

    /// Makes an axis so many times longer, with the same middle.
    pub(super) fn widen(&mut self, axis: usize, times: f64) {
        let (lo, hi) = self.places[axis];
        let (middle, half) = ((lo + hi) / 2.0, (hi - lo) / 2.0 * times);
        self.set_places(axis, (middle - half, middle + half));
    }

    /// The scale that the marks of an axis go by.
    pub(crate) fn marks_on(&self, axis: usize) -> &Scale {
        self.marks[axis].as_ref().unwrap_or(&self.scales[axis])
    }

    /// How the dates of an axis are shown, if it is one of dates.
    pub fn dates(&self, axis: usize) -> Option<&Calendar> {
        self.dates[axis].as_ref()
    }

    /// Where values are in the box of the chart, from 0 to 1. What has no place on the scale is far beyond an end, or NaN.
    pub fn unit(&self, axis: usize, v: f64) -> f64 {
        let (lo, hi) = self.places[axis];
        let at = match &self.scales[axis] {
            Scale::Linear => v,
            scale if v.is_finite() => scale.forward(v),
            _ => f64::NAN,
        };
        if at.is_infinite() && v.is_finite() {
            return if (at > 0.0) == (hi > lo) {
                1.0 + FAR
            } else {
                -FAR
            };
        }
        let unit = (at - lo) / (hi - lo);
        if self.round && axis == 0 && !(-1e-9..=1.0 + 1e-9).contains(&unit) {
            // The same angle some turns away.
            let turn = TAU / (hi - lo).abs();
            let back = unit - ((unit + 1e-9) / turn).floor() * turn;
            return if back <= 1.0 + 1e-9 { back } else { unit };
        }
        unit
    }

    /// How far it is from one value to another, in lengths of the axis. Around a circle that may be more than one turn.
    pub(crate) fn apart(&self, axis: usize, from: f64, to: f64) -> f64 {
        let (lo, hi) = self.places[axis];
        let scale = &self.scales[axis];
        (scale.forward(to) - scale.forward(from)) / (hi - lo)
    }

    /// The value at a part of an axis.
    pub fn value(&self, axis: usize, unit: f64) -> f64 {
        let (lo, hi) = self.places[axis];
        self.scales[axis].back(lo + unit * (hi - lo))
    }

    pub fn holds(&self, axis: usize, v: f64) -> bool {
        (-1e-9..=1.0 + 1e-9).contains(&self.unit(axis, v))
    }

    /// What is between two limits, with `t` from 0 to 1. Where the scales differ there is nothing between them.
    pub(crate) fn between(&self, to: &Self, t: f64) -> Self {
        let near = if t < 0.5 { self } else { to };
        let mut all = near.clone();
        for i in 0..3 {
            if self.ends[i] != to.ends[i] && self.scales[i] == to.scales[i] {
                let (a, b) = (self.places[i], to.places[i]);
                all.places[i] = (mix(a.0, b.0, t), mix(a.1, b.1, t));
                all.ends[i] = if self.scales[i] == Scale::Linear {
                    all.places[i]
                } else {
                    let back = |v| self.scales[i].back(v);
                    (back(all.places[i].0), back(all.places[i].1))
                };
            }
        }
        all
    }
}

/// The ends on a scale.
fn on(scale: &Scale, (lo, hi): (f64, f64)) -> (f64, f64) {
    (scale.forward(lo), scale.forward(hi))
}

/// How far the data goes along one axis, and what the axis may do about it.
#[derive(Clone, Debug)]
pub struct Extent {
    lo: f64,
    hi: f64,
    /// The same with the room that marks want beside the first and the last of them.
    room: (f64, f64),
    whole: bool,
    margin: f64,
    to_zero: bool,
    stands: bool,
    names: bool,
    /// Where it ends at once, whatever room is asked for.
    sticky: Vec<f64>,
    /// What is not between these has no place on the axis.
    domain: (f64, f64),
}

impl Extent {
    fn on(scale: &Scale) -> Self {
        Self {
            lo: f64::INFINITY,
            hi: f64::NEG_INFINITY,
            room: (f64::INFINITY, f64::NEG_INFINITY),
            whole: true,
            margin: 0.0,
            to_zero: false,
            stands: false,
            names: false,
            sticky: Vec::new(),
            domain: scale.domain(),
        }
    }

    /// A value of the data. What is not finite is left out.
    pub fn add(&mut self, v: f64) {
        self.add_whole(v);
        self.reach(v);
    }

    /// Makes room for a value that is not one of the data, such as the edge of a bar.
    pub fn reach(&mut self, v: f64) {
        if self.takes(v) {
            self.lo = self.lo.min(v);
            self.hi = self.hi.max(v);
        }
    }

    /// Makes room up to a value, unless the person says how much room there is.
    pub fn around(&mut self, v: f64) {
        if self.takes(v) {
            self.room = (self.room.0.min(v), self.room.1.max(v));
        }
    }

    fn takes(&self, v: f64) -> bool {
        v.is_finite() && v > self.domain.0 && v < self.domain.1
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
        self.room = (self.room.0.min(other.room.0), self.room.1.max(other.room.1));
        self.whole &= other.whole;
        self.margin = self.margin.max(other.margin);
        self.to_zero |= other.to_zero;
        self.stands |= other.stands;
        self.names |= other.names;
        self.sticky.extend(&other.sticky);
    }

    fn of(ax: &Axes, own: usize, axis: usize, scale: &Scale, style: &Style) -> Self {
        let mut e = Self::on(scale);
        let flat = !matches!(ax.view, View::Orbit(_));
        let upright = usize::from(!ax.is_sideways());
        for artist in ax.artists.iter().filter(|a| a.common().is_seen()) {
            let scope = Scope {
                style,
                flat,
                scale,
                own,
            };
            match &artist.common().transform {
                Some(way) if flat && axis < 2 && !artist.places_itself() => {
                    if !e.through(&**artist, way, axis, scope) {
                        continue;
                    }
                }
                _ => artist.extent(axis, scope, &mut e),
            }
            if let Some(sticky) = artist.common().sticky.get(axis) {
                e.sticky.extend(sticky);
            }
            e.stands |= flat && axis == upright && artist.stands_on_zero();
        }
        let names = ax.axis(axis).names.len();
        if e.names && names > 0 && flat {
            e.around(-0.5);
            e.around(names as f64 - 0.5);
            e.margin = 0.0;
        }
        e
    }

    /// Takes an artist whose numbers go through a transform. `false` if they are not those of the data along this axis.
    fn through(&mut self, artist: &dyn Artist, way: &Transform, axis: usize, scope: Scope) -> bool {
        let Some(before) = way.before_data(scope.own, axis) else {
            return false;
        };
        if before.affine() == Some(Affine::SAME) {
            artist.extent(axis, scope, self);
            return true;
        }
        let points = artist.corners().unwrap_or_else(|| {
            let [x, y] = [0, 1].map(|i| {
                let mut own = Self::on(&Scale::Linear);
                let scale = &Scale::Linear;
                artist.extent(i, Scope { scale, ..scope }, &mut own);
                [own.lo, own.hi]
            });
            vec![[x[0], y[0]], [x[1], y[0]], [x[1], y[1]], [x[0], y[1]]]
        });
        self.add_through(points, way, axis, scope);
        true
    }

    /// Takes points whose numbers go through a transform, if they end up among the data along this axis.
    pub(crate) fn add_through(
        &mut self,
        mut points: Vec<[f64; 2]>,
        way: &Transform,
        axis: usize,
        scope: Scope,
    ) {
        if let Some(before) = way.before_data(scope.own, axis) {
            before.apply_all(&mut points);
            points.iter().for_each(|p| self.add(p[axis]));
            self.margin(0.05);
        }
    }

    /// Where the axis ends. `margin` is the room that the person asked for.
    fn ends(&self, scale: &Scale, margin: Option<f64>, round: bool) -> (f64, f64) {
        let (mut lo, mut hi) = (self.lo, self.hi);
        if margin.is_none() {
            (lo, hi) = (lo.min(self.room.0), hi.max(self.room.1));
        }
        if lo > hi {
            return match scale {
                Scale::Log { base, .. } => (1.0, *base),
                Scale::Logit { .. } => (0.1, 0.9),
                _ => (0.0, 1.0),
            };
        }
        let (a, b) = on(scale, (lo, hi));
        let span = b - a;
        if span.abs() <= a.abs().max(b.abs()) * 1e-12 || lo == hi {
            return self.about(lo, hi, scale);
        }
        let holds_zero = scale.holds(0.0);
        let near = |edge: f64| self.to_zero && margin.is_none() && edge <= 0.25 * (hi - lo);
        let wide = margin.unwrap_or(self.margin) * span;
        // Bars stand on the axis, whatever room is asked for.
        let on_floor = |edge: f64| self.stands && edge == 0.0;
        let stuck = |edge: f64| {
            self.sticky
                .iter()
                .any(|v| (v - edge).abs() <= 1e-9 * span.abs())
        };
        // A function may have no number there.
        let back = |at: f64, edge: f64| {
            Some(scale.back(at))
                .filter(|v| v.is_finite())
                .unwrap_or(edge)
        };
        let from = if holds_zero && lo >= 0.0 && (near(lo) || on_floor(lo) || round) {
            0.0
        } else if stuck(lo) {
            lo
        } else if let (Scale::Log { base, .. }, true) = (scale, self.stands && margin.is_none()) {
            // The lowest bar is a bar too.
            power(*base, (a - 0.05).floor())
        } else if wide == 0.0 {
            lo
        } else {
            back(a - wide, lo)
        };
        let to = if holds_zero && hi <= 0.0 && (near(-hi) || on_floor(hi)) {
            0.0
        } else if wide == 0.0 || stuck(hi) {
            hi
        } else {
            back(b + wide, hi)
        };
        (from, to)
    }

    /// The same where all values are one.
    fn about(&self, lo: f64, hi: f64, scale: &Scale) -> (f64, f64) {
        match scale {
            Scale::Log { base, .. } => {
                let half = base.sqrt();
                let floor = power(*base, (log(lo, *base) - 0.05).floor());
                return (if self.stands { floor } else { lo / half }, hi * half);
            }
            Scale::Logit { .. } => {
                let at = scale.forward(lo);
                return (scale.back(at - 0.5), scale.back(at + 0.5));
            }
            _ => {}
        }
        let room = if lo == 0.0 {
            0.5
        } else {
            (lo.abs() * 0.05).max(lo.abs().min(1.0) * 0.5)
        };
        if self.to_zero && lo == 0.0 {
            (0.0, 1.0)
        } else {
            (lo - room, hi + room)
        }
    }
}

/// The ends of all axes of all charts.
pub fn limits(figure: &Figure, style: &Style) -> Vec<Limits> {
    fitted(figure, ends(figure, &extents(figure, style)), style)
}

/// The same for figures that follow each other. What follows the data holds the data of all of them, so that it is the same in
/// each; limits that were set are each figure's own, so that a window over the data can move.
pub fn limits_of_all(figures: &[Figure], style: &Style) -> Vec<Vec<Limits>> {
    let mut all: Vec<[Extent; 3]> = Vec::new();
    for figure in figures {
        for (i, extent) in extents(figure, style).iter().enumerate() {
            match all.get_mut(i) {
                Some(so_far) => (0..3).for_each(|axis| so_far[axis].merge(&extent[axis])),
                None => all.push(extent.clone()),
            }
        }
    }
    let one = |figure| fitted(figure, ends(figure, &all), style);
    figures.iter().map(one).collect()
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

/// All charts that have this axis together, the one that leads first, then this one.
pub fn together(figure: &Figure, i: usize, axis: usize) -> Vec<usize> {
    let first = leader(figure, i, axis);
    let others = (0..figure.axes.len()).filter(|k| ![first, i].contains(k));
    let others = others.filter(|k| leader(figure, *k, axis) == first);
    let mut all = vec![first];
    all.extend([i].into_iter().filter(|k| *k != first));
    all.extend(others);
    all
}

/// The scale of an axis: that of the first of those who share it that has one.
fn scale(figure: &Figure, i: usize, axis: usize) -> Scale {
    let scales = together(figure, i, axis).into_iter();
    let mut scales = scales.map(|k| &figure.axes[k].axis(axis).scale);
    let found = scales.find(|s| **s != Scale::Linear);
    found.cloned().unwrap_or_default()
}

/// How far the data of each chart goes, and with it that of the charts that share its axes.
fn extents(figure: &Figure, style: &Style) -> Vec<[Extent; 3]> {
    let charts = figure.axes.iter().enumerate();
    let mut extents: Vec<[Extent; 3]> = charts
        .map(|(i, ax)| [0, 1, 2].map(|k| Extent::of(ax, i, k, &scale(figure, i, k), style)))
        .collect();
    for axis in 0..3 {
        for i in 0..extents.len() {
            let own = extents[i][axis].clone();
            extents[leader(figure, i, axis)][axis].merge(&own);
        }
    }
    extents
}

fn ends(figure: &Figure, extents: &[[Extent; 3]]) -> Vec<Limits> {
    let one = |i: usize| {
        let polar = matches!(figure.axes[i].view, View::Polar(_));
        let whole = [0, 1, 2].map(|axis| extents[leader(figure, i, axis)][axis].whole);
        let scales = [0, 1, 2].map(|axis| scale(figure, i, axis));
        let mut calendars = [None, None, None];
        let ends = [0, 1, 2].map(|axis| {
            let all: Vec<&Axis> = together(figure, i, axis)
                .into_iter()
                .map(|k| figure.axes[k].axis(axis))
                .collect();
            calendars[axis] = all.iter().find_map(|a| a.dates.clone());
            // Own limits first, then those of the chart that it shares with, then those of the others that do.
            let own = figure.axes[i].axis(axis);
            let asked = |end: fn(&Axis) -> Option<f64>| {
                let mut all = std::iter::once(&own).chain(&all);
                all.find_map(|a| end(a).filter(|v| scales[axis].holds(*v)))
            };
            let margin = all.iter().find_map(|a| a.margin);
            let (lo, hi) = if polar && axis == 0 {
                (0.0, TAU)
            } else {
                let extent = &extents[leader(figure, i, axis)][axis];
                if calendars[axis].is_some() && extent.lo == extent.hi {
                    (extent.lo - 1.0, extent.hi + 1.0) // one date, and a day on each side
                } else {
                    extent.ends(&scales[axis], margin, polar)
                }
            };
            let (from, to) = (asked(|a| a.limits.0), asked(|a| a.limits.1));
            let (mut lo, mut hi) = (from.unwrap_or(lo), to.unwrap_or(hi));
            if lo == hi {
                (lo, hi) = match scales[axis] {
                    Scale::Linear => (lo - 0.5, hi + 0.5),
                    _ => extents[i][axis].about(lo, hi, &scales[axis]),
                };
            }
            if own.inverted || all.iter().any(|a| a.inverted) {
                (hi, lo)
            } else {
                (lo, hi)
            }
        });
        Limits {
            chart: i,
            ..Limits::new(ends, whole, scales, calendars, polar)
        }
    };
    let mut all: Vec<Limits> = (0..figure.axes.len()).map(one).collect();
    // Of what goes through a function of the plane, each axis goes with its side of the chart under it.
    for i in 0..all.len() {
        let ax = &figure.axes[i];
        let (Some(through), Some(over)) = (&ax.through, &ax.over) else {
            continue;
        };
        if !through.own_numbers {
            continue;
        }
        let under = all[over.of].clone();
        let (plane, ends) = (Plane::free(&through.by), under.ends);
        let first = plane.inverted().at([ends[0].0, ends[1].0]);
        for axis in 0..2 {
            let (there, back) = (plane.clone(), plane.inverted());
            let corner = [ends[0].0, ends[1].0];
            let along = move |plane: &Plane, from: [f64; 2], v: f64| {
                let mut p = from;
                p[axis] = v;
                plane.at(p)[axis]
            };
            let warp = Warp::new(
                move |v| along(&back, corner, v),
                move |v| along(&there, first, v),
            );
            all[i].follow(&under, axis, &warp);
        }
    }
    // Axes in other units follow the one that they are of.
    for i in 0..all.len() {
        let Some(Over {
            of,
            axis,
            warp: Some(warp),
        }) = figure.axes[i].over.clone()
        else {
            continue;
        };
        let under = all[of].clone();
        all[i].follow(&under, axis, &warp);
    }
    all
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
