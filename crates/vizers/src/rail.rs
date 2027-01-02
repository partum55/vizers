//! Lines with marks, numbers and a name that are a part of a chart: along its sides, across it, or along the curves of a grid
//! that is not one of straight lines.

use std::fmt;
use std::sync::Arc;

use crate::axis::TickWay;
use crate::color::Paint;
use crate::error::{Error, Result};
use crate::font::Font;
use crate::layout::Limits;
use crate::plane::Plane;
use crate::ticks;
use crate::transform::Transform;

/// Where a rail runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Course {
    /// Along a side of the chart: left, right, below and above. `marks` is the axis whose numbers are written there, where that is
    /// not the usual one; only a chart with [`Curves`] can have another.
    Side { side: usize, marks: Option<usize> },
    /// Across the chart, along `x` (0) or `y` (1), where the other axis has this value.
    Through { axis: usize, value: f64 },
    /// Along a line of [`Curves`], where its coordinate `fixed` has this value, and the other one goes from one end to another.
    Curve {
        fixed: usize,
        value: f64,
        ends: (f64, f64),
    },
}

/// For which side of a line its words are laid out: how they are turned, and which of their edges is at the line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lead {
    Left,
    Right,
    #[default]
    Below,
    Above,
}

/// The words along a rail: its numbers, or its name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RailWords {
    pub hidden: bool,
    pub font: Font,
    /// Points between them and what is nearer to the line.
    pub gap: Option<f64>,
    pub lead: Lead,
    /// Whether they stand at the left of whoever goes along the line, and not at the right.
    pub at_left: bool,
    /// Degrees that they are turned by, more than they would be.
    pub turn: f64,
    /// Which part of a word is at its place, across and up from its baseline, where that is not for `lead` to say: 0 is its left end, and
    /// its foot.
    pub anchor: [Option<f64>; 2],
}

/// The short marks of a rail.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RailMarks {
    pub shown: Option<bool>,
    /// In points.
    pub length: Option<f64>,
    pub width: Option<f64>,
    pub color: Option<Paint>,
    pub way: TickWay,
}

/// What is at the end of the line of a rail.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RailTip {
    /// Two strokes, so many times as large as the numbers.
    Open(f64),
    /// A full arrow head, with its colour if that is not the one of the line.
    Full(f64, Option<Paint>),
}

/// The line of a rail.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RailLine {
    /// `None` leaves it to the style for those along a side of the chart. All others have a line.
    pub shown: Option<bool>,
    pub color: Option<Paint>,
    pub width: Option<f64>,
    pub tip: Option<RailTip>,
}

/// A line of a chart with marks, numbers and a name.
#[derive(Clone, Debug, PartialEq)]
pub struct Rail {
    pub course: Course,
    pub hidden: bool,
    /// Points that it is away from its place, to the right and up.
    pub offset: (f64, f64),
    pub line: RailLine,
    pub marks: RailMarks,
    pub small_marks: RailMarks,
    pub numbers: RailWords,
    pub name: RailWords,
    /// What its name says; `None` is the name of its axis.
    pub label: Option<String>,
    /// The axis whose name and fonts it has: 0 or 1.
    pub axis: usize,
    pub zorder: f64,
}

impl Rail {
    /// A rail whose words are laid out as those at this side of a chart are.
    pub fn new(course: Course, lead: Lead) -> Self {
        let words = RailWords {
            lead,
            at_left: matches!(lead, Lead::Left | Lead::Above),
            ..RailWords::default()
        };
        Self {
            course,
            hidden: false,
            offset: (0.0, 0.0),
            line: RailLine::default(),
            marks: RailMarks::default(),
            small_marks: RailMarks::default(),
            numbers: words.clone(),
            name: words,
            label: None,
            axis: usize::from(matches!(lead, Lead::Left | Lead::Right)),
            zorder: 2.5,
        }
    }

    /// The four sides of a chart, with numbers at the left and below.
    pub fn sides() -> [Self; 4] {
        let leads = [Lead::Left, Lead::Right, Lead::Below, Lead::Above];
        [0, 1, 2, 3].map(|side| {
            let course = Course::Side { side, marks: None };
            let mut rail = Self::new(course, leads[side]);
            (rail.numbers.hidden, rail.name.hidden) = (side % 2 == 1, side % 2 == 1);
            rail
        })
    }
}

/// A place along a coordinate of a grid, with its words.
#[derive(Clone, Debug, PartialEq)]
pub struct Level {
    pub value: f64,
    pub words: String,
}

/// Places that were found along a coordinate, as whole numbers of a part of its unit: minutes have the factor 60.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub marks: Vec<f64>,
    pub factor: f64,
}

type Find = dyn Fn(f64, f64) -> Found + Send + Sync;
type Write = dyn Fn(&Found) -> Vec<String> + Send + Sync;

/// How the places along one coordinate of [`Curves`] are found and written.
#[derive(Clone)]
pub struct Marking {
    find: Arc<Find>,
    write: Arc<Write>,
}

impl fmt::Debug for Marking {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Marking({:p}, {:p})", self.find, self.write)
    }
}

impl PartialEq for Marking {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.find, &other.find) && Arc::ptr_eq(&self.write, &other.write)
    }
}

impl Default for Marking {
    fn default() -> Self {
        Self::round(10)
    }
}

impl Marking {
    /// Functions of your own.
    pub fn new(
        find: impl Fn(f64, f64) -> Found + Send + Sync + 'static,
        write: impl Fn(&Found) -> Vec<String> + Send + Sync + 'static,
    ) -> Self {
        Self {
            find: Arc::new(find),
            write: Arc::new(write),
        }
    }

    /// Round numbers, at most about so many steps.
    pub fn round(most: usize) -> Self {
        Self::new(move |lo, hi| Found::round(lo, hi, most), Found::as_numbers)
    }

    /// These places.
    pub fn at(places: Vec<f64>) -> Self {
        let find = move |_, _| Found {
            marks: places.clone(),
            factor: 1.0,
        };
        Self::new(find, Found::as_numbers)
    }

    /// Angles in degrees, in about so many steps of whole degrees, minutes or seconds.
    pub fn degrees(steps: usize) -> Self {
        Self::new(
            move |lo, hi| Found::angles(lo, hi, steps, false, 3600.0, true),
            |found| found.as_angles(false),
        )
    }

    /// Angles in degrees as hours of 15 degrees.
    pub fn hours(steps: usize) -> Self {
        Self::new(
            move |lo, hi| Found::angles(lo, hi, steps, true, 3600.0, true),
            |found| found.as_angles(true),
        )
    }

    /// The same places with these words, by a function of your own.
    pub fn written(
        mut self,
        write: impl Fn(&Found) -> Vec<String> + Send + Sync + 'static,
    ) -> Self {
        self.write = Arc::new(write);
        self
    }

    pub fn levels(&self, lo: f64, hi: f64) -> Vec<Level> {
        if !(lo.is_finite() && hi.is_finite()) || lo == hi {
            return Vec::new();
        }
        let found = (self.find)(lo.min(hi), lo.max(hi));
        let mut words = (self.write)(&found).into_iter();
        let level = |mark: &f64| Level {
            value: mark / found.factor,
            words: words.next().unwrap_or_default(),
        };
        found.marks.iter().map(level).collect()
    }
}

/// The parts of a degree or of an hour: the widest that is still one step, the step, and how many of its units there are.
fn step_of(apart: f64, hours: bool) -> (f64, f64) {
    const DEGREES: [(f64, f64); 10] = [
        (1.5, 1.0),
        (3.0, 2.0),
        (7.0, 5.0),
        (13.0, 10.0),
        (20.0, 15.0),
        (40.0, 30.0),
        (70.0, 45.0),
        (120.0, 90.0),
        (270.0, 180.0),
        (520.0, 360.0),
    ];
    const HOURS: [(f64, f64); 9] = [
        (1.5, 1.0),
        (2.5, 2.0),
        (3.5, 3.0),
        (5.0, 4.0),
        (7.0, 6.0),
        (10.0, 8.0),
        (15.0, 12.0),
        (21.0, 18.0),
        (36.0, 24.0),
    ];
    const SMALL: [(f64, f64); 9] = [
        (1.5, 1.0),
        (2.5, 2.0),
        (3.5, 3.0),
        (8.0, 5.0),
        (11.0, 10.0),
        (18.0, 15.0),
        (25.0, 20.0),
        (45.0, 30.0),
        (60.0, 60.0),
    ];
    let whole: &[(f64, f64)] = if hours { &HOURS } else { &DEGREES };
    let rows = [(&SMALL[..8], 3600.0), (&SMALL[..8], 60.0), (whole, 1.0)];
    for (row, factor) in rows {
        if let Some(found) = row.iter().find(|(most, _)| apart * factor <= *most) {
            return (found.1, factor);
        }
    }
    (if hours { 24.0 } else { 360.0 }, 1.0)
}

/// The same for what is less than a second.
fn step_under(apart: f64) -> (f64, f64) {
    let part = 10_f64.powf(apart.log10().trunc() - 1.0);
    match apart / part {
        d if d <= 1.5 => (1.0, 1.0 / part),
        d if d <= 3.0 => (2.0, 1.0 / part),
        d if d <= 7.0 => (5.0, 1.0 / part),
        _ => (1.0, 0.1 / part),
    }
}

impl Found {
    /// Round numbers from one before the first to one after the last, in at most about so many steps.
    pub fn round(lo: f64, hi: f64, most: usize) -> Self {
        let parts = most.max(1) as f64;
        let mut marks = ticks::round_ticks(lo, hi, parts, false);
        // Steps of 2.5 are long to read along a curve: 5 is the next.
        if let [a, b, ..] = marks[..]
            && ((b - a) / 10_f64.powf((b - a).log10().floor()) - 2.5).abs() < 1e-6
        {
            marks = ticks::round_ticks(lo, hi, parts / 1.7, false);
        }
        Self { marks, factor: 1.0 }
    }

    /// Angles in degrees, in about so many steps. `least` is how many of the smallest units a degree has: 1, 60 or 3600, and what is
    /// shorter than that goes by powers of ten. With `last` the end of a full turn is there beside its start.
    pub fn angles(lo: f64, hi: f64, steps: usize, hours: bool, least: f64, last: bool) -> Self {
        let unit = if hours { 15.0 } else { 1.0 };
        let (lo, hi) = (lo / unit, hi / unit);
        let apart = (hi - lo) / steps.max(1) as f64;
        let (step, factor) = if apart > 1.0 / least {
            step_of(apart, hours)
        } else {
            let (step, factor) = step_under(apart * least);
            (step, factor * least)
        };
        let first = (lo * factor / step).floor();
        let count = ((hi * factor / step).ceil() - first) as usize + 1;
        let turn = if hours { 24.0 } else { 360.0 };
        let around = (turn / step) as usize;
        let count = if factor == 1.0 && (count - 1) as f64 * step >= turn {
            around + usize::from(last)
        } else {
            count
        };
        let marks = (0..count.min(2000)).map(|i| (first + i as f64) * step * unit);
        Self {
            marks: marks.collect(),
            factor,
        }
    }

    pub fn as_numbers(&self) -> Vec<String> {
        let values: Vec<f64> = self.marks.iter().map(|m| m / self.factor).collect();
        ticks::labels(&values)
    }

    /// As degrees, minutes and seconds, or as hours. What a mark has in common with the one before it is not said again.
    pub fn as_angles(&self, hours: bool) -> Vec<String> {
        let unit = if hours { 15.0 } else { 1.0 };
        let sign = if hours {
            ["$^\\mathrm{h}$", "$^\\mathrm{m}$", "$^\\mathrm{s}$"]
        } else {
            ["°", "′", "″"]
        };
        // Of each unit, how many there are in the next one.
        let (base, places) = match self.factor {
            f if f < 60.0 => (1.0, f),
            f if f < 3600.0 => (60.0, f / 60.0),
            f => (3600.0, f / 3600.0),
        };
        let digits = places.log10().round().max(0.0) as usize;
        let mut before = None;
        let mut write = |mark: &f64| {
            let value = mark / unit / places;
            let minus = if value < 0.0 { "−" } else { "" };
            let value = value.abs();
            let last = |v: f64, wide: usize| {
                let dot = if digits > 0 { digits + 1 } else { 0 };
                format!("{v:0width$.digits$}", width = wide + dot)
            };
            if base == 1.0 {
                return format!("{minus}{}{}", last(value, 1), sign[0]);
            }
            let whole = (value / base + 1e-9).floor();
            let rest = (value - whole * base).max(0.0);
            if base == 60.0 {
                return format!("{minus}{whole}{} {}{}", sign[0], last(rest, 2), sign[1]);
            }
            let minutes = (rest / 60.0 + 1e-9).floor();
            let seconds = (rest - minutes * 60.0).max(0.0);
            let seconds = format!("{}{}", last(seconds, 2), sign[2]);
            let here = (value < 0.0, whole as i64, minutes as i64);
            if before.replace(here) == Some(here) {
                return seconds;
            }
            format!(
                "{minus}{whole}{} {minutes:02}{} {seconds}",
                sign[0], sign[1]
            )
        };
        self.marks.iter().map(&mut write).collect()
    }
}

/// Which part of its coordinates a grid of curves shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Extremes {
    /// What is seen, found by looking at so many places across and up.
    Seen {
        places: [usize; 2],
        /// How far each coordinate goes until it begins again.
        cycles: [Option<f64>; 2],
        /// What neither goes beyond.
        bounds: [(f64, f64); 2],
    },
    /// From these ends of the first coordinate, and these of the second. The chart then has the shape of this part, and not that of a
    /// rectangle.
    Fixed([(f64, f64); 2]),
}

impl Default for Extremes {
    fn default() -> Self {
        Self::Seen {
            places: [20, 20],
            cycles: [None, None],
            bounds: [(f64::NEG_INFINITY, f64::INFINITY); 2],
        }
    }
}

/// A grid of curves under a chart: lines along which one of two coordinates stays the same. The data of the chart is not in these
/// coordinates, but in those that `through` leads to.
#[derive(Clone, Debug, PartialEq)]
pub struct Curves {
    pub through: Transform,
    pub extremes: Extremes,
    pub steps: [Marking; 2],
}

impl Curves {
    pub fn new(through: Transform) -> Self {
        Self {
            through,
            extremes: Extremes::default(),
            steps: [Marking::default(), Marking::default()],
        }
    }

    pub(crate) fn plane<'a>(&self, limits: &'a Limits) -> Plane<'a> {
        Plane::new(&self.through, limits)
    }

    /// Where the coordinates begin and end in a chart with these limits.
    pub(crate) fn ends(&self, plane: &Plane, x: (f64, f64), y: (f64, f64)) -> [(f64, f64); 2] {
        let (places, cycles, bounds) = match &self.extremes {
            Extremes::Fixed(ends) => return *ends,
            Extremes::Seen {
                places,
                cycles,
                bounds,
            } => (places, cycles, bounds),
        };
        let at =
            |(a, b): (f64, f64), i: usize, n: usize| a + (b - a) * i as f64 / (n.max(2) - 1) as f64;
        let mut all = Vec::with_capacity(places[0] * places[1]);
        for j in 0..places[1].max(2) {
            for i in 0..places[0].max(2) {
                all.push([at(x, i, places[0]), at(y, j, places[1])]);
            }
        }
        plane.inverted().all(&mut all);
        [0, 1].map(|k| {
            let seen = || all.iter().map(|p| p[k]).filter(|v| v.is_finite());
            let least = seen().fold(f64::INFINITY, f64::min);
            // An angle that begins again is brought near to the others.
            let near = |v: f64| match cycles[k] {
                Some(cycle) if v - least > cycle / 2.0 => v - cycle,
                _ => v,
            };
            let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
            for v in seen().map(near) {
                (lo, hi) = (lo.min(v), hi.max(v));
            }
            if lo > hi {
                return (0.0, 0.0);
            }
            // Between two places it can go further.
            let more = (hi - lo) / places[k].max(1) as f64;
            (lo, hi) = (lo - more, hi + more);
            if let Some(cycle) = cycles[k] {
                hi = hi.min(lo + cycle);
            }
            (lo.max(bounds[k].0), hi.min(bounds[k].1))
        })
    }

    /// The line around the part that is shown, if that is not the rectangle, in the coordinates of the chart.
    pub(crate) fn outline(&self, plane: &Plane) -> Option<Vec<[f64; 2]>> {
        let Extremes::Fixed([(a, b), (c, d)]) = self.extremes else {
            return None;
        };
        let corners = [[a, c], [b, c], [b, d], [a, d], [a, c]];
        let side = |k: usize| {
            let mut side = plane.line(corners[k], corners[k + 1], 100);
            side.pop();
            side
        };
        Some((0..4).flat_map(side).collect())
    }

    /// The limits of a chart that holds its outline.
    pub fn limits(&self) -> Result<[(f64, f64); 2]> {
        let all = self
            .outline(&Plane::free(&self.through))
            .ok_or_else(|| Error::value("only a grid with fixed ends has limits of its own"))?;
        Ok([0, 1].map(|k| {
            let seen = || all.iter().map(|p| p[k]).filter(|v| v.is_finite());
            let lo = seen().fold(f64::INFINITY, f64::min);
            let hi = seen().fold(f64::NEG_INFINITY, f64::max);
            let more = 0.01 * (hi - lo);
            (lo - more, hi + more)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transform::Affine;

    #[test]
    fn angles_go_by_round_parts() {
        let f = Found::angles(0.0, 95.0, 4, false, 3600.0, true);
        assert_eq!(f.marks, [0.0, 30.0, 60.0, 90.0, 120.0]);
        assert_eq!(f.as_angles(false)[1], "30°");
        // All the way around the last is there too, or not.
        let all = |last| {
            Found::angles(0.0, 360.0, 12, false, 3600.0, last)
                .marks
                .len()
        };
        assert_eq!((all(true), all(false)), (13, 12));
        let f = Found::angles(120.0, 210.0, 3, true, 3600.0, true);
        assert_eq!(f.marks, [120.0, 150.0, 180.0, 210.0]);
        assert_eq!(f.as_angles(true)[1], "10$^\\mathrm{h}$");
        let f = Found::angles(10.0, 11.0, 4, false, 3600.0, true);
        assert_eq!(f.factor, 60.0);
        assert_eq!(f.as_angles(false)[..2], ["10° 00′", "10° 15′"]);
        let f = Found::angles(10.0, 10.01, 4, false, 3600.0, true);
        assert_eq!(f.as_angles(false)[..2], ["10° 00′ 00″", "10″"]);
        let f = Found::angles(0.0, 0.0001, 4, false, 3600.0, true);
        assert_eq!(f.as_angles(false)[1], "00.1″");
    }

    #[test]
    fn a_grid_knows_what_is_seen_of_it() {
        // A polar grid with its middle in the chart: all the way around.
        let mut curves = Curves::new(
            Transform::from(Affine::SAME.scale(1_f64.to_radians(), 1.0)).then(Transform::polar()),
        );
        curves.extremes = Extremes::Seen {
            places: [20, 20],
            cycles: [Some(360.0), None],
            bounds: [(f64::NEG_INFINITY, f64::INFINITY), (0.0, f64::INFINITY)],
        };
        let plane = Plane::free(&curves.through);
        let [angle, r] = curves.ends(&plane, (-5.0, 12.0), (-5.0, 10.0));
        assert!((angle.1 - angle.0 - 360.0).abs() < 1e-9);
        assert!(r.0 == 0.0 && r.1 > 15.6, "{r:?}");
        // And only a part of it, over the jump from 360 to 0.
        let [angle, _] = curves.ends(&plane, (5.0, 10.0), (-1.0, 1.0));
        assert!(angle.0 < -11.0 && angle.1 < 15.0, "{angle:?}");
    }

    #[test]
    fn a_part_with_fixed_ends_has_its_shape() {
        let mut curves = Curves::new(Transform::polar());
        assert!(curves.limits().is_err());
        curves.extremes = Extremes::Fixed([(std::f64::consts::FRAC_PI_2, 0.0), (2.0, 1.0)]);
        let [x, y] = curves.limits().unwrap();
        assert!((x.0 + 0.02).abs() < 1e-9 && (x.1 - 2.02).abs() < 1e-9);
        assert!((y.0 - x.0).abs() < 1e-9 && (y.1 - x.1).abs() < 1e-9);
    }
}
