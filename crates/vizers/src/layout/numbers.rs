//! Which marks an axis of this length has room for, and what stands at them.

use std::f64::consts::TAU;

use super::limits::Limits;
use crate::axes::Axes;
use crate::calendar::Calendar;
use crate::font::Font;
use crate::scale::Scale;
use crate::space::View;
use crate::style::Style;
use crate::text::{self, LINE, Weight};
use crate::ticks::dates::{Rhythm, Unit};
use crate::ticks::find::{self, Ticks};
use crate::ticks::write::{Context, Writing};
use crate::ticks::{self, round_ticks};

/// A mark along an axis.
pub struct Tick {
    pub value: f64,
    pub unit: f64,
    pub line: text::Line,
    /// What is under the first line, such as the year under the name of a month.
    pub under: Vec<text::Line>,
}

impl Tick {
    pub fn width(&self) -> f64 {
        let under = self.under.iter().map(|l| l.width);
        under.fold(self.line.width, f64::max)
    }

    /// How high the lines under the first are.
    pub fn depth(&self, size: f64) -> f64 {
        self.under.len() as f64 * LINE * size
    }

    pub fn is_bare(&self) -> bool {
        self.width() == 0.0
    }
}

/// An axis of a chart, for the time that its marks are looked for.
#[derive(Clone, Copy)]
pub struct Ruler<'a> {
    pub ax: &'a Axes,
    pub limits: &'a Limits,
    pub axis: usize,
    /// In points.
    pub length: f64,
    /// Whether the words stand beside each other, and not over each other.
    pub across: bool,
    pub style: &'a Style,
}

/// About how far numbers are from each other, in points, where they are 13 points high.
const APART: (f64, f64) = (46.0, 34.0);

impl Ruler<'_> {
    pub fn size(&self) -> f64 {
        let font = self.font();
        font.points(self.style.text_size, self.style)
    }

    fn font(&self) -> Font {
        let usual = &self.style.fonts.ticks[self.axis.min(1)];
        self.ax.axis(self.axis).tick_font.over(usual)
    }

    fn context(&self) -> Context<'_> {
        Context {
            scale: self.limits.marks_on(self.axis),
            dates: self.limits.dates(self.axis),
            angles: self.axis == 0 && matches!(self.ax.view, View::Polar(_))
                || self.ax.projection.as_ref().is_some_and(|p| p.angles),
        }
    }

    fn tick(&self, v: f64, words: &str) -> Tick {
        let size = self.size();
        let font = self.font();
        let written = |l: &str| font.line(l, size, Weight::Regular, self.style);
        let mut lines = words.split('\n');
        let first = written(lines.next().unwrap_or_default());
        Tick {
            value: v,
            unit: self.limits.unit(self.axis, v),
            line: first,
            under: lines.map(written).collect(),
        }
    }

    fn named(&self, at: &[f64], words: &[String]) -> Vec<Tick> {
        at.iter()
            .zip(words)
            .filter(|(v, _)| self.limits.holds(self.axis, **v))
            .map(|(v, w)| self.tick(*v, w))
            .collect()
    }

    /// Marks at these places with what the axis writes there.
    fn written(&self, at: &[f64]) -> Vec<Tick> {
        // Words depend on each other, so only those that are seen count.
        let holds = |v: &&f64| self.limits.holds(self.axis, **v);
        let at: Vec<f64> = at.iter().filter(holds).copied().collect();
        let writing = &self.ax.axis(self.axis).writing;
        let in_line = !self.across || matches!(self.ax.view, View::Orbit(_));
        let words = match (writing, self.limits.dates(self.axis)) {
            (Writing::Auto, Some(calendar)) if in_line => Writing::dates_in_line(&at, calendar),
            _ => writing.write(&at, self.context()),
        };
        self.named(&at, &words)
    }

    /// Whether the words keep clear of each other.
    fn fits(&self, marks: &[Tick]) -> bool {
        let size = self.size();
        let turned = self
            .ax
            .axis(self.axis)
            .rotation
            .is_some_and(|r| r.abs() > 20.0);
        if let (View::Polar(polar), 1) = (self.ax.view, self.axis) {
            // Along a line from the middle: beside each other, or one over the other.
            let way = if polar.clockwise { -1.0 } else { 1.0 };
            let whole = (self.limits.ends[0].1 - self.limits.ends[0].0).abs() > TAU - 1e-6;
            let along = match polar.numbers_at {
                Some(degrees) => degrees.to_radians(),
                None if whole => 22.5_f64.to_radians(),
                None => self.limits.ends[0].0,
            };
            let (sin, cos) = (polar.zero + way * along).sin_cos();
            return marks.windows(2).all(|t| {
                let apart = (t[1].unit - t[0].unit).abs() * self.length;
                let wide = (t[0].line.width + t[1].line.width) / 2.0 + 0.25 * size;
                apart * cos.abs() >= wide || apart * sin.abs() >= 1.05 * size
            });
        }
        marks.windows(2).all(|t| {
            let apart = (t[1].unit - t[0].unit).abs() * self.length;
            let needed = if !self.across {
                (LINE + 0.1) * size + t[0].depth(size).max(t[1].depth(size))
            } else if turned {
                (LINE + 0.2) * size
            } else {
                // What stands under the first line is looked at later.
                (t[0].line.width + t[1].line.width) / 2.0 + 0.6 * size
            };
            apart >= needed
        })
    }

    /// Takes out what stands too near to the mark before it.
    fn thinned(&self, marks: Vec<Tick>) -> Vec<Tick> {
        let mut out: Vec<Tick> = Vec::new();
        for mark in marks {
            out.push(mark);
            if out.len() > 1 && !self.fits(&out[out.len() - 2..]) {
                out.pop();
            }
        }
        out
    }

    /// How many steps of round numbers have room.
    fn steps(&self) -> f64 {
        let apart = if self.axis == 1 && matches!(self.ax.view, View::Polar(_)) {
            18.0
        } else if self.across {
            APART.0
        } else {
            APART.1
        };
        self.length / apart * 13.0 / self.size()
    }

    /// The marks with words, and the small ones.
    pub fn marks(&self) -> (Vec<Tick>, Vec<Tick>) {
        let large = self.large();
        let small = self.small(&large);
        (large, small)
    }

    fn large(&self) -> Vec<Tick> {
        let (axis, i) = (self.ax.axis(self.axis), self.axis);
        let (lo, hi) = self.limits.ends[i];
        let none = Calendar::default();
        let calendar = self.limits.dates(i).unwrap_or(&none);
        let steps = self.steps().ceil().clamp(1.0, 9.0) as usize;
        if let Ticks::Named(at, words) = &axis.ticks {
            return self.named(at, words);
        }
        if let Some(at) = axis.ticks.between(lo, hi, steps, calendar) {
            return self.written(&at);
        }
        let groups = self.ax.group_ticks(i);
        if !groups.is_empty() && self.limits.dates(i).is_none() {
            let (at, words): (Vec<f64>, Vec<String>) = groups.into_iter().unzip();
            return self.named(&at, &words);
        }
        if !axis.names.is_empty() {
            // Where there are too many names, every second one, every third, ...
            let every = (self.size() * LINE * (hi - lo).abs() / self.length)
                .ceil()
                .max(1.0) as usize;
            let some = axis.names.iter().enumerate().step_by(every);
            let (at, words): (Vec<f64>, Vec<String>) =
                some.map(|(v, w)| (v as f64, w.clone())).unzip();
            return self.named(&at, &words);
        }
        if self.context().angles && self.limits.scale(i) == &Scale::Linear {
            return self.by_degrees(lo, hi);
        }
        if self.limits.dates(i).is_some() {
            return self.by_calendar(lo, hi, calendar);
        }
        match self.limits.marks_on(i) {
            Scale::Linear if self.limits.scale(i) == &Scale::Linear => self.round(lo, hi),
            Scale::Linear | Scale::Custom(_) => {
                let mut count = self.steps();
                while count >= 4.0 {
                    let marks = self.written(&round_ticks(lo, hi, count, false));
                    if marks.len() > 3 && self.fits(&marks) {
                        return marks;
                    }
                    count *= 0.8;
                }
                // The distances between round numbers are not even here, so some have room and others do not.
                self.thinned(self.written(&round_ticks(lo, hi, 1.5 * self.steps(), false)))
            }
            scale => {
                let mut last = Vec::new();
                for row in find::ladder(scale, lo, hi, self.steps()) {
                    let mut marks = self.written(&row);
                    let mut fits = self.fits(&marks);
                    // The widest word of a logarithmic axis is at its end: without that one the others may have room.
                    let most = marks.len().saturating_sub(1);
                    if !fits && most > 3 && matches!(scale, Scale::Log { .. }) {
                        fits = self.fits(&marks[..most]);
                        marks.truncate(if fits { most } else { most + 1 });
                    }
                    if fits && marks.len() > 1 {
                        return marks;
                    }
                    if marks.len() > 1 || last.is_empty() {
                        last = marks;
                    }
                }
                self.thinned(last)
            }
        }
    }

    /// The parts of a circle that are easy to count. All the way around that is every 45°.
    fn by_degrees(&self, lo: f64, hi: f64) -> Vec<Tick> {
        const STEPS: [f64; 8] = [1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 45.0, 90.0];
        let (from, to) = (lo.min(hi).to_degrees(), lo.max(hi).to_degrees());
        let map = self.ax.projection.is_some();
        let whole = to - from > 360.0 - 1e-6 && !map;
        let least = if whole { 45.0 } else { 0.0 };
        let apart = |step: &f64| self.length * step / (to - from);
        let step = STEPS.into_iter().filter(|s| *s >= least);
        // The parallels of a map are as far from each other as its meridians.
        let room = if map && self.axis == 1 { 22.0 } else { 45.0 };
        let step = step.clone().find(|s| apart(s) >= room).unwrap_or(90.0);
        let first = (from / step - 1e-9).ceil() as i64;
        let last = (to / step + 1e-9).floor() as i64;
        // All the way around the last is the first.
        let last = if whole {
            last.min(first + (360.0 / step) as i64 - 1)
        } else {
            last
        };
        let at: Vec<f64> = (first..=last)
            .map(|n| (n as f64 * step).to_radians())
            .collect();
        self.written(&at)
    }

    /// Round numbers, as many as have room.
    fn round(&self, lo: f64, hi: f64) -> Vec<Tick> {
        let mut count = self.steps();
        loop {
            let at = round_ticks(lo, hi, count, self.limits.whole[self.axis]);
            let marks = self.written(&at);
            if marks.len() < 3 || self.fits(&marks) {
                return marks;
            }
            count *= 0.75;
        }
    }

    /// Years, months, days or hours: the finest that have room.
    fn by_calendar(&self, lo: f64, hi: f64, calendar: &Calendar) -> Vec<Tick> {
        let least = if self.across { 2.3 } else { 1.9 } * self.size();
        let mut best = Vec::new();
        // Where all data is whole days there is nothing at the hours between them.
        let days = self.limits.whole[self.axis];
        for rhythm in Rhythm::ladder((hi - lo).abs(), self.length / least) {
            if days && rhythm.unit < Unit::Day {
                continue;
            }
            let marks = self.written(&rhythm.between(lo, hi, calendar));
            if marks.len() > usize::from(!days) && self.fits(&marks) {
                best = marks;
                break;
            }
            if best.is_empty() {
                best = marks;
            }
        }
        if best.is_empty() {
            // Less than one step of anything: the ends of the axis say where it is.
            best = self.written(&[lo, hi]);
        }
        self.clear_under(&mut best);
        best
    }

    /// Takes out the word under the first mark if it would touch the next one under the marks.
    fn clear_under(&self, marks: &mut [Tick]) {
        let under: Vec<usize> = (0..marks.len())
            .filter(|i| !marks[*i].under.is_empty())
            .collect();
        for pair in under.windows(2) {
            let (a, b) = (&marks[pair[0]], &marks[pair[1]]);
            let needed = (a.width() + b.width()) / 2.0 + 0.6 * self.size();
            if self.across && (b.unit - a.unit).abs() * self.length < needed {
                marks[pair[0]].under.clear();
            }
        }
    }

    fn small(&self, large: &[Tick]) -> Vec<Tick> {
        let (axis, i) = (self.ax.axis(self.axis), self.axis);
        let (lo, hi) = self.limits.ends[i];
        let scale = self.limits.marks_on(i);
        let at: Vec<f64> = large.iter().map(|t| t.value).collect();
        let parts = match &axis.minor {
            Ticks::Auto if matches!(scale, Scale::Log { .. } | Scale::SymLog { .. }) => 0,
            Ticks::Auto => return Vec::new(),
            Ticks::Parts(n) => *n,
            ticks => {
                let none = Calendar::default();
                let calendar = self.limits.dates(i).unwrap_or(&none);
                let at = ticks.between(lo, hi, 9, calendar).unwrap_or_default();
                let words = match (&axis.minor_writing, ticks) {
                    (None, Ticks::Named(_, words)) => words.clone(),
                    (writing, _) => self.small_words(writing.as_ref(), &at),
                };
                // Not where a large one is already.
                let taken = |v: f64| {
                    let near = |t: &Tick| (t.unit - self.limits.unit(i, v)).abs() < 1e-6;
                    large.iter().any(near)
                };
                let mut marks = self.named(&at, &words);
                marks.retain(|t| !taken(t.value));
                return marks;
            }
        };
        let at = if *scale == Scale::Linear && self.limits.scale(i) == scale || parts > 0 {
            find::between(&at, lo, hi, &Scale::Linear, parts)
        } else {
            find::between(&at, lo, hi, scale, parts)
        };
        let marks = self.named(&at, &self.small_words(axis.minor_writing.as_ref(), &at));
        // Where they are too close they would be a thick line.
        let close = marks
            .windows(2)
            .any(|t| (t[1].unit - t[0].unit).abs() * self.length < 1.5);
        if close && axis.minor == Ticks::Auto {
            return Vec::new();
        }
        marks
    }

    fn small_words(&self, writing: Option<&Writing>, at: &[f64]) -> Vec<String> {
        let none = || vec![String::new(); at.len()];
        writing.map_or_else(none, |w| w.write(at, self.context()))
    }
}

/// A value as it stands on the chart. Between two whole numbers, as in a transition, it stays whole.
pub fn written(v: f64, ax: &Axes, limits: &Limits, axis: usize) -> String {
    let (lo, hi) = limits.ends[axis];
    let writing = &ax.axis(axis).writing;
    if *writing != Writing::Auto {
        let context = Context {
            scale: limits.marks_on(axis),
            dates: limits.dates(axis),
            angles: false,
        };
        return writing.write(&[v], context).remove(0);
    }
    if let Some(calendar) = limits.dates(axis) {
        return ticks::dates::one(v, (hi - lo).abs(), calendar);
    }
    let v = if limits.whole[axis] { v.round() } else { v };
    // On other scales a small number may be far from its neighbour: then its own size says how exact it is.
    let span = match limits.scale(axis) {
        Scale::Linear => hi - lo,
        _ => v,
    };
    ticks::value(v, span)
}
