//! Ticks at whole years, months, days and hours, and what is written at them.

use crate::calendar::{Calendar, Parts, day_of, days_in};

/// What the marks of an axis of dates are steps of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unit {
    Micro,
    Second,
    Minute,
    Hour,
    Day,
    Month,
    Year,
}

/// Marks at every so many units of the calendar.
///
/// They begin where the next larger unit does: every 6 hours is at 0, 6, 12 and 18 o'clock, and every 3 months in January,
/// April, July and October. Every 7 or 14 days is on Mondays.
#[derive(Clone, Debug, PartialEq)]
pub struct Rhythm {
    pub unit: Unit,
    pub every: u32,
    /// Only at these of them: months of the year, days of the month or hours of the day. Empty for all.
    pub only: Vec<u32>,
    /// The days of the week, from Monday as 0, if it goes by weeks: then `every` counts these. The unit is the day.
    pub weekdays: Vec<u32>,
    /// The month and the day of the month that years, and the days of it that months, are marked at.
    pub start: (u32, u32),
}

const MICROS: f64 = 86_400e6;
/// No axis has more marks than this.
const MOST: usize = 5000;

impl Rhythm {
    pub fn new(unit: Unit, every: u32) -> Self {
        Self {
            unit,
            every: every.max(1),
            only: Vec::new(),
            weekdays: Vec::new(),
            start: (1, 1),
        }
    }

    /// These days of each month.
    pub fn on_days(days: &[u32]) -> Self {
        Self {
            only: days.to_vec(),
            ..Self::new(Unit::Day, 1)
        }
    }

    /// About how many days are between two marks.
    fn days(&self) -> f64 {
        if self.unit == Unit::Day && !self.only.is_empty() {
            return 30.44 / self.only.len() as f64;
        }
        let unit = match self.unit {
            Unit::Micro => 1.0 / MICROS,
            Unit::Second => 1.0 / 86_400.0,
            Unit::Minute => 1.0 / 1440.0,
            Unit::Hour => 1.0 / 24.0,
            Unit::Day => 1.0,
            Unit::Month => 30.44,
            Unit::Year => 365.25,
        };
        unit * f64::from(self.every)
    }

    /// The marks between two moments, in days since 1970.
    pub fn between(&self, lo: f64, hi: f64, calendar: &Calendar) -> Vec<f64> {
        let (lo, hi) = (lo.min(hi), lo.max(hi));
        if !(lo.is_finite() && hi.is_finite()) || lo.abs().max(hi.abs()) > 3e8 {
            return Vec::new();
        }
        let zone = &calendar.zone;
        let (from, to) = (Parts::of(zone.local(lo)), Parts::of(zone.local(hi)));
        let (first, last) = (zone.local(lo).floor() as i64, zone.local(hi).floor() as i64);
        let wanted = |v: u32| self.only.is_empty() || self.only.contains(&v);
        let every = i64::from(self.every);
        // Half a millionth of the step forgives rounding at the ends.
        let slack = (self.days() * 5e-7).max((lo.abs() + hi.abs()) * f64::EPSILON);
        let mut out: Vec<f64> = Vec::new();
        let mut add = |local: f64| {
            let utc = zone.utc_of(local);
            if utc >= lo - slack && utc <= hi + slack {
                out.push(utc);
            }
            out.len() < MOST
        };
        match self.unit {
            Unit::Year => {
                let mut year = from.year.div_euclid(every) * every;
                while year <= to.year {
                    let (month, day) = self.start;
                    let month = month.clamp(1, 12);
                    let day = day.clamp(1, days_in(year, month));
                    if !add(day_of(year, month, day) as f64) {
                        break;
                    }
                    year += every;
                }
            }
            Unit::Month => {
                let count = |p: &Parts| p.year * 12 + i64::from(p.month) - 1;
                let mut month = count(&from).div_euclid(every) * every;
                while month <= count(&to) {
                    let (year, m) = (month.div_euclid(12), month.rem_euclid(12) as u32 + 1);
                    let day = self.start.1.clamp(1, days_in(year, m));
                    if wanted(m) && !add(day_of(year, m, day) as f64) {
                        break;
                    }
                    month += every;
                }
            }
            Unit::Day => {
                for day in first..=last {
                    // The first of January 1970 was a Thursday.
                    let (week, weekday) = ((day + 3).div_euclid(7), (day + 3).rem_euclid(7));
                    let fits = if !self.weekdays.is_empty() {
                        week.rem_euclid(every) == 0 && self.weekdays.contains(&(weekday as u32))
                    } else if !self.only.is_empty() {
                        wanted(Parts::of(day as f64).day)
                    } else if every % 7 == 0 {
                        (day + 3).rem_euclid(every) == 0
                    } else {
                        day.rem_euclid(every) == 0
                    };
                    if fits && !add(day as f64) {
                        break;
                    }
                }
            }
            Unit::Hour | Unit::Minute | Unit::Second | Unit::Micro => {
                // So many of them in the next larger unit, and so many of those in a day.
                let (inner, outer) = match self.unit {
                    Unit::Hour => (24, 1),
                    Unit::Minute => (60, 24),
                    Unit::Second => (60, 1440),
                    _ => (1_000_000, 86_400),
                };
                let part = |local: f64| (local * f64::from(outer)).floor() as i64;
                'all: for block in part(zone.local(lo) - slack)..=part(zone.local(hi) + slack) {
                    for v in (0..inner).step_by(self.every as usize) {
                        let day = block.div_euclid(i64::from(outer));
                        let within = block.rem_euclid(i64::from(outer)) as f64;
                        let time = (within + f64::from(v) / f64::from(inner)) / f64::from(outer);
                        if wanted(v) && !add(day as f64 + time) {
                            break 'all;
                        }
                    }
                }
            }
        }
        out
    }

    /// What is used where nothing was asked for, from the finest to the coarsest, as far as an axis of `span` days has from two
    /// to `most` marks of it.
    pub fn ladder(span: f64, most: f64) -> Vec<Self> {
        let steps: [(Unit, &[u32]); 7] = [
            (
                Unit::Micro,
                &[
                    1, 2, 5, 10, 20, 50, 100, 200, 500, 1000, 2000, 5000, 10_000, 20_000, 50_000,
                    100_000, 200_000, 500_000,
                ],
            ),
            (Unit::Second, &[1, 2, 5, 10, 15, 30]),
            (Unit::Minute, &[1, 2, 5, 10, 15, 30]),
            (Unit::Hour, &[1, 2, 3, 6, 12]),
            // Over two, days are counted from the start of each month, so that the first of them is always marked.
            (Unit::Day, &[1, 2, 7, 14]),
            (Unit::Month, &[1, 2, 3, 6]),
            (
                Unit::Year,
                &[1, 2, 5, 10, 20, 50, 100, 200, 500, 1000, 2000, 5000, 10_000],
            ),
        ];
        steps
            .into_iter()
            .flat_map(|(unit, every)| every.iter().map(move |n| Self::new(unit, *n)))
            .map(|rhythm| match (rhythm.unit, rhythm.every) {
                (Unit::Day, 7) => Self::on_days(&[1, 8, 15, 22]),
                (Unit::Day, 14) => Self::on_days(&[1, 15]),
                _ => rhythm,
            })
            .filter(|r| span / r.days() <= most)
            // Over many weeks the months say more.
            .filter(|r| r.only.is_empty() || span <= 10.0 * r.days())
            .collect()
    }
}

/// The largest unit that all of these moments are at the start of. One alone says no more than its day.
pub fn unit_of(at: &[f64], calendar: &Calendar) -> Unit {
    let unit = |v: &f64| {
        let p = Parts::of(calendar.zone.local(*v));
        if p.micro > 0 {
            Unit::Micro
        } else if p.second > 0 {
            Unit::Second
        } else if p.minute > 0 {
            Unit::Minute
        } else if p.hour > 0 {
            Unit::Hour
        } else if p.day > 1 {
            Unit::Day
        } else if p.month > 1 {
            Unit::Month
        } else {
            Unit::Year
        }
    };
    let least = at.iter().map(unit).min().unwrap_or(Unit::Day);
    if at.len() > 1 {
        least
    } else {
        least.min(Unit::Day)
    }
}

/// What is written at each mark, and what is written under it where a larger unit begins: the year under the first month, or the
/// month under the first day.
pub fn labels(at: &[f64], unit: Unit, calendar: &Calendar) -> Vec<(String, Option<String>)> {
    let words = &calendar.words;
    let locals: Vec<f64> = at.iter().map(|v| calendar.zone.local(*v)).collect();
    let decimals = (0..=6)
        .find(|d| {
            let step = 10u32.pow(6 - d);
            locals
                .iter()
                .all(|v| Parts::of(*v).micro.is_multiple_of(step))
        })
        .unwrap_or(6) as usize;
    let mut before: Option<Parts> = None;
    let mut out = Vec::new();
    for local in locals {
        let p = Parts::of(local);
        let new_year = before.is_none_or(|b| b.year != p.year);
        let new_month = new_year || before.is_none_or(|b| b.month != p.month);
        let new_day = new_month || before.is_none_or(|b| b.day != p.day);
        let write = |pattern: &str| words.write(pattern, local);
        let day = if words.day_first { "%-d %b" } else { "%b %-d" };
        out.push(match unit {
            Unit::Year => (write("%Y"), None),
            Unit::Month => (write("%b"), new_year.then(|| write("%Y"))),
            Unit::Day => (
                write("%-d"),
                new_month.then(|| write(if new_year { "%b %Y" } else { "%b" })),
            ),
            _ => {
                let time = match unit {
                    Unit::Hour | Unit::Minute => write("%H:%M"),
                    Unit::Second => write("%H:%M:%S"),
                    _ => {
                        let part = format!("{:06}", p.micro);
                        write("%H:%M:%S.") + &part[..decimals.max(1)]
                    }
                };
                (time, new_day.then(|| write(day)))
            }
        });
        before = Some(p);
    }
    out
}

/// The two in one line, for a place with room for one.
pub fn joined((word, under): (String, Option<String>), unit: Unit, day_first: bool) -> String {
    match under {
        None => word,
        Some(under) if unit == Unit::Day && !day_first => {
            // "Jan 5 2026" and not "5 Jan 2026".
            match under.split_once(' ') {
                Some((month, year)) => format!("{month} {word}, {year}"),
                None => format!("{under} {word}"),
            }
        }
        Some(under) if unit < Unit::Day => format!("{under}, {word}"),
        Some(under) => format!("{word} {under}"),
    }
}

/// One moment of data that spans so many days.
pub fn one(v: f64, span: f64, calendar: &Calendar) -> String {
    let words = &calendar.words;
    let day = if words.day_first { "%-d %b" } else { "%b %-d" };
    let pattern = if span > 1500.0 {
        "%Y"
    } else if span > 150.0 {
        "%b %Y"
    } else if span > 2.0 {
        day
    } else if span > 0.002 {
        "%H:%M"
    } else {
        "%H:%M:%S"
    };
    words.write(pattern, calendar.zone.local(v))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::{Date, Words, Zone};

    fn at(text: &str) -> f64 {
        text.parse::<Date>().unwrap().days()
    }

    fn found(rhythm: Rhythm, lo: &str, hi: &str) -> Vec<String> {
        let found = rhythm.between(at(lo), at(hi), &Calendar::default());
        found
            .into_iter()
            .map(|d| Date::from_days(d).to_string())
            .collect()
    }

    #[test]
    fn marks_are_where_the_calendar_has_them() {
        assert_eq!(
            found(Rhythm::new(Unit::Month, 3), "2025-12-05", "2026-08-01"),
            ["2026-01-01", "2026-04-01", "2026-07-01"]
        );
        // Mondays.
        assert_eq!(
            found(Rhythm::new(Unit::Day, 7), "2026-01-01", "2026-01-20"),
            ["2026-01-05", "2026-01-12", "2026-01-19"]
        );
        assert_eq!(
            found(Rhythm::new(Unit::Year, 10), "1988-01-01", "2011-01-01"),
            ["1990-01-01", "2000-01-01", "2010-01-01"]
        );
        assert_eq!(
            found(Rhythm::new(Unit::Hour, 12), "2026-01-01", "2026-01-02"),
            ["2026-01-01", "2026-01-01 12:00:00", "2026-01-02"]
        );
        let fridays = Rhythm {
            weekdays: vec![4],
            ..Rhythm::new(Unit::Day, 1)
        };
        assert_eq!(
            found(fridays, "2026-01-01", "2026-01-10"),
            ["2026-01-02", "2026-01-09"]
        );
        // The 31st is the last day where there is none.
        let last = Rhythm {
            start: (1, 31),
            ..Rhythm::new(Unit::Month, 1)
        };
        assert_eq!(
            found(last, "2026-01-15", "2026-03-01"),
            ["2026-01-31", "2026-02-28"]
        );
    }

    #[test]
    fn midnight_is_where_the_clock_says() {
        let calendar = Calendar {
            zone: Zone::hours(2.0),
            ..Calendar::default()
        };
        let marks = Rhythm::new(Unit::Day, 1).between(
            at("2026-01-01 12:00"),
            at("2026-01-03 12:00"),
            &calendar,
        );
        assert_eq!(marks, [at("2026-01-01 22:00"), at("2026-01-02 22:00")]);
        assert_eq!(unit_of(&marks, &calendar), Unit::Day);
        assert_eq!(labels(&marks, Unit::Day, &calendar)[0].0, "2");
    }

    #[test]
    fn larger_units_are_written_where_they_begin() {
        let months: Vec<f64> = ["2025-11-01", "2025-12-01", "2026-01-01", "2026-02-01"]
            .map(at)
            .to_vec();
        let calendar = Calendar::default();
        assert_eq!(unit_of(&months, &calendar), Unit::Month);
        let words = labels(&months, Unit::Month, &calendar);
        let words: Vec<_> = words.iter().map(|w| (&*w.0, w.1.as_deref())).collect();
        assert_eq!(
            words,
            [
                ("Nov", Some("2025")),
                ("Dec", None),
                ("Jan", Some("2026")),
                ("Feb", None)
            ]
        );
        let day = labels(&[at("2026-01-05")], Unit::Day, &calendar).remove(0);
        assert_eq!(joined(day.clone(), Unit::Day, false), "Jan 5, 2026");
        assert_eq!(joined(day, Unit::Day, true), "5 Jan 2026");
        let uk = Calendar {
            words: Words::ukrainian(),
            ..Calendar::default()
        };
        let hours = labels(&[at("2026-01-05 06:30")], Unit::Minute, &uk);
        assert_eq!(hours, [("06:30".into(), Some("5 січ".into()))]);
        let parts = labels(
            &[at("2026-01-05"), at("2026-01-05") + 0.25 / 86_400.0],
            Unit::Micro,
            &uk,
        );
        assert_eq!(parts[1].0, "00:00:00.25");
    }

    #[test]
    fn a_ladder_has_no_step_that_is_too_fine() {
        for span in [1e-9, 0.01, 1.0, 40.0, 400.0, 1e5] {
            let ladder = Rhythm::ladder(span, 20.0);
            assert!(!ladder.is_empty());
            assert!(ladder.iter().all(|r| span / r.days() <= 20.0));
        }
    }
}
