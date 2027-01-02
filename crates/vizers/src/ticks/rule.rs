//! Marks by rules such as "the last working day of each month" or "every fifth Easter": those of iCalendar, RFC 5545.

use crate::calendar::{Calendar, Parts, day_of, days_in};

/// How often a [`Rule`] comes back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Often {
    Yearly,
    Monthly,
    Weekly,
    #[default]
    Daily,
    Hourly,
    Minutely,
    Secondly,
}

/// Which moments of each year, month, week, day, hour, minute or second have a mark. Empty lists choose nothing.
///
/// Without `from`, steps of several are counted from the year 0 or from the first of January 1970, so that the marks stay where
/// they are when the axis moves, and what is not said is the first: of January, of the month, Monday or midnight.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rule {
    pub often: Often,
    /// At every so many of these; 0 is 1.
    pub every: u32,
    pub months: Vec<u32>,
    /// Days of the month from 1, and from its end as -1, -2, ...
    pub month_days: Vec<i32>,
    /// Days of the year, counted in the same way.
    pub year_days: Vec<i32>,
    /// Weeks of the year, of which the first has at least four days in it.
    pub weeks: Vec<i32>,
    /// Days of the week, from Monday as 0. With a number, only the one that is so many in the month or the year, or so many
    /// from its end.
    pub weekdays: Vec<(u32, Option<i32>)>,
    /// So many days after Easter Sunday.
    pub easter: Vec<i32>,
    pub hours: Vec<u32>,
    pub minutes: Vec<u32>,
    pub seconds: Vec<u32>,
    /// Of all moments in one year, month and so on, only those with these numbers, from 1 or from the end.
    pub places: Vec<i32>,
    /// The day that weeks begin with, from Monday as 0.
    pub week_start: u32,
    /// The first and the last moment, in days since 1970.
    pub from: Option<f64>,
    pub until: Option<f64>,
    /// Only so many from `from` on.
    pub count: Option<usize>,
}

/// No axis has more marks than this, and nobody waits for more steps than that.
const MOST: usize = 5000;
const STEPS: usize = 400_000;

/// The day of Easter Sunday, since 1970.
fn easter(year: i64) -> i64 {
    let (a, b, c) = (
        year.rem_euclid(19),
        year.div_euclid(100),
        year.rem_euclid(100),
    );
    let (d, e) = (b / 4, b % 4);
    let g = (8 * b + 13) / 25;
    let h = (19 * a + b - d - g + 15).rem_euclid(30);
    let l = (32 + 2 * e + 2 * (c / 4) - h - c % 4).rem_euclid(7);
    let m = (a + 11 * h + 22 * l) / 451;
    let at = h + l - 7 * m + 114;
    day_of(year, (at / 31) as u32, (at % 31 + 1) as u32)
}

/// From Monday as 0. The first of January 1970 was a Thursday.
fn weekday(day: i64) -> u32 {
    (day + 3).rem_euclid(7) as u32
}

/// Whether a list has a number that counts from 1, or from the end as -1.
fn has(list: &[i32], at: i64, count: i64) -> bool {
    let (at, from_end) = (at as i32, (at - count - 1) as i32);
    list.iter().any(|v| *v == at || *v == from_end)
}

impl Rule {
    /// The day with which the first week of a year begins.
    fn first_week(&self, year: i64) -> i64 {
        let first = day_of(year, 1, 1);
        let since = i64::from((weekday(first) + 7 - self.week_start % 7) % 7);
        if since <= 3 {
            first - since
        } else {
            first - since + 7
        }
    }

    fn week_fits(&self, day: i64, year: i64) -> bool {
        let owner = [year + 1, year, year - 1];
        let Some(own) = owner.into_iter().find(|y| day >= self.first_week(*y)) else {
            return false;
        };
        let begin = self.first_week(own);
        let count = (self.first_week(own + 1) - begin) / 7;
        has(&self.weeks, (day - begin) / 7 + 1, count)
    }

    /// Whether a day is one that the rule speaks of.
    fn day_fits(&self, day: i64) -> bool {
        let at = Parts::of(day as f64);
        let long = i64::from(days_in(at.year, at.month));
        let (first, next) = (day_of(at.year, 1, 1), day_of(at.year + 1, 1, 1));
        let of_month = self.often == Often::Monthly || !self.months.is_empty();
        let weekday_fits = |&(wanted, number): &(u32, Option<i32>)| {
            if wanted != weekday(day) {
                return false;
            }
            let Some(number) = number.filter(|_| self.often <= Often::Monthly) else {
                return true;
            };
            let (since, left) = if of_month {
                (i64::from(at.day) - 1, long - i64::from(at.day))
            } else {
                (day - first, next - 1 - day)
            };
            let number = i64::from(number);
            number == since / 7 + 1 || number == -(left / 7 + 1)
        };
        (self.months.is_empty() || self.months.contains(&at.month))
            && (self.month_days.is_empty() || has(&self.month_days, i64::from(at.day), long))
            && (self.year_days.is_empty() || has(&self.year_days, day - first + 1, next - first))
            && (self.weeks.is_empty() || self.week_fits(day, at.year))
            && (self.weekdays.is_empty() || self.weekdays.iter().any(weekday_fits))
            && (self.easter.is_empty()
                || (self.easter.iter()).any(|e| easter(at.year) + i64::from(*e) == day))
    }

    /// With what it leaves open filled in.
    fn whole(&self, zone: &crate::calendar::Zone) -> Self {
        let mut rule = self.clone();
        let from = self.from.map(|at| Parts::of(zone.local(at)));
        let days = self.month_days.len()
            + self.year_days.len()
            + self.weeks.len()
            + self.weekdays.len()
            + self.easter.len();
        if days == 0 {
            match self.often {
                Often::Yearly => {
                    if rule.months.is_empty() {
                        rule.months = vec![from.as_ref().map_or(1, |p| p.month)];
                    }
                    rule.month_days = vec![from.as_ref().map_or(1, |p| p.day as i32)];
                }
                Often::Monthly => {
                    rule.month_days = vec![from.as_ref().map_or(1, |p| p.day as i32)];
                }
                Often::Weekly => {
                    let of = |at: f64| weekday(zone.local(at).floor() as i64);
                    rule.weekdays = vec![(self.from.map_or(0, of), None)];
                }
                _ => {}
            }
        }
        // The time of the day, where the step is longer than that.
        let second = self.from.map_or(0, |at| {
            let local = zone.local(at);
            ((local - local.floor()) * 86_400.0).round() as u32
        });
        let usual = [
            (&mut rule.hours, second / 3600, Often::Hourly),
            (&mut rule.minutes, second / 60 % 60, Often::Minutely),
            (&mut rule.seconds, second % 60, Often::Secondly),
        ];
        for (list, value, own) in usual {
            if list.is_empty() && self.often < own {
                *list = vec![value];
            }
            list.sort_unstable();
            list.dedup();
        }
        rule
    }

    /// The moments in one step, in local days. `n` counts the years, months and so on from the beginning.
    fn step(&self, n: i64) -> Vec<f64> {
        let all = |list: &[u32], of: u32| -> Vec<u32> {
            match list.is_empty() {
                true => (0..of).collect(),
                false => list.to_vec(),
            }
        };
        let fits = |list: &[u32], v: i64| list.is_empty() || list.contains(&(v as u32));
        let (days, hours, minutes, seconds) = match self.often {
            Often::Yearly | Often::Monthly | Often::Weekly | Often::Daily => {
                let (from, to) = match self.often {
                    Often::Yearly => (day_of(n, 1, 1), day_of(n + 1, 1, 1)),
                    Often::Monthly => {
                        let (year, month) = (n.div_euclid(12), n.rem_euclid(12) as u32 + 1);
                        let first = day_of(year, month, 1);
                        (first, first + i64::from(days_in(year, month)))
                    }
                    Often::Weekly => {
                        let first = 7 * n - 3 + i64::from(self.week_start % 7);
                        (first, first + 7)
                    }
                    _ => (n, n + 1),
                };
                let days: Vec<i64> = (from..to).filter(|day| self.day_fits(*day)).collect();
                let times = (&self.hours, &self.minutes, &self.seconds);
                (days, all(times.0, 24), all(times.1, 60), all(times.2, 60))
            }
            Often::Hourly | Often::Minutely | Often::Secondly => {
                let (day, hour, minute, second) = match self.often {
                    Often::Hourly => (n.div_euclid(24), n.rem_euclid(24), None, None),
                    Often::Minutely => {
                        let hour = n.div_euclid(60);
                        let minute = Some(n.rem_euclid(60));
                        (hour.div_euclid(24), hour.rem_euclid(24), minute, None)
                    }
                    _ => {
                        let (minute, second) = (n.div_euclid(60), Some(n.rem_euclid(60)));
                        let hour = minute.div_euclid(60);
                        let minute = Some(minute.rem_euclid(60));
                        (hour.div_euclid(24), hour.rem_euclid(24), minute, second)
                    }
                };
                let good = fits(&self.hours, hour)
                    && minute.is_none_or(|m| fits(&self.minutes, m))
                    && second.is_none_or(|s| fits(&self.seconds, s))
                    && self.day_fits(day);
                if !good {
                    return Vec::new();
                }
                (
                    vec![day],
                    vec![hour as u32],
                    minute.map_or_else(|| all(&self.minutes, 60), |m| vec![m as u32]),
                    second.map_or_else(|| all(&self.seconds, 60), |s| vec![s as u32]),
                )
            }
        };
        let mut found = Vec::new();
        for day in days {
            for h in &hours {
                for m in &minutes {
                    for s in &seconds {
                        let second = f64::from(h * 3600 + m * 60 + s);
                        found.push(day as f64 + second / 86_400.0);
                    }
                }
            }
        }
        if self.places.is_empty() {
            return found;
        }
        let count = found.len() as i64;
        let at = found.iter().enumerate();
        at.filter(|(i, _)| has(&self.places, *i as i64 + 1, count))
            .map(|(_, v)| *v)
            .collect()
    }

    /// The number of the step that a local moment is in.
    fn number(&self, local: f64) -> i64 {
        let day = local.floor() as i64;
        let at = Parts::of(local);
        let parts = |of: f64| (local * of + 1e-6).floor() as i64;
        match self.often {
            Often::Yearly => at.year,
            Often::Monthly => at.year * 12 + i64::from(at.month) - 1,
            Often::Weekly => (day + 3 - i64::from(self.week_start % 7)).div_euclid(7),
            Often::Daily => day,
            Often::Hourly => parts(24.0),
            Often::Minutely => parts(1440.0),
            Often::Secondly => parts(86_400.0),
        }
    }

    /// The marks between two moments, in days since 1970.
    pub fn between(&self, lo: f64, hi: f64, calendar: &Calendar) -> Vec<f64> {
        let (lo, hi) = (lo.min(hi), lo.max(hi));
        if !(lo.is_finite() && hi.is_finite()) || lo.abs().max(hi.abs()) > 3e8 {
            return Vec::new();
        }
        let zone = &calendar.zone;
        let rule = self.whole(zone);
        let every = i64::from(self.every.max(1));
        let base = self.from.map_or(0, |at| rule.number(zone.local(at)));
        let slack = (hi - lo) * 1e-9 + (lo.abs() + hi.abs()) * f64::EPSILON;
        // What is counted has to be counted from the beginning.
        let counted = self.count.and(self.from);
        let begin = rule.number(zone.local(counted.unwrap_or(lo)));
        let first = base + (begin - base).div_euclid(every) * every;
        let last = rule.number(zone.local(hi));
        let (mut out, mut left) = (Vec::new(), self.count.unwrap_or(usize::MAX));
        for n in (first..=last).step_by(every as usize).take(STEPS) {
            for local in rule.step(n) {
                let utc = zone.utc_of(local);
                if self.from.is_some_and(|from| utc < from - slack) {
                    continue;
                }
                if left == 0 || self.until.is_some_and(|until| utc > until + slack) {
                    return out;
                }
                left -= 1;
                if utc >= lo - slack && utc <= hi + slack {
                    out.push(utc);
                }
            }
            if out.len() >= MOST {
                break;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::Date;

    fn found(rule: &Rule, lo: &str, hi: &str) -> Vec<String> {
        let at = |text: &str| text.parse::<Date>().unwrap().days();
        let calendar = Calendar::default();
        let marks = rule.between(at(lo), at(hi), &calendar).into_iter();
        marks
            .map(|v| Date::from_days(v).format("%Y-%m-%d %H:%M"))
            .collect()
    }

    #[test]
    fn easter_is_when_the_church_says() {
        let of = |year| Date::from_days(easter(year) as f64).format("%m-%d");
        let years = [1954, 1961, 2000, 2024, 2025, 2027, 2038];
        let days = years.map(of);
        assert_eq!(
            days,
            [
                "04-18", "04-02", "04-23", "03-31", "04-20", "03-28", "04-25"
            ]
        );
    }

    #[test]
    fn the_last_working_day_of_each_month() {
        let rule = Rule {
            often: Often::Monthly,
            weekdays: (0..5).map(|d| (d, None)).collect(),
            places: vec![-1],
            ..Rule::default()
        };
        let days = found(&rule, "2000-02-01", "2000-07-01");
        let wanted = [
            "2000-02-29",
            "2000-03-31",
            "2000-04-28",
            "2000-05-31",
            "2000-06-30",
        ];
        assert_eq!(days, wanted.map(|d| format!("{d} 00:00")));
    }

    #[test]
    fn days_are_counted_from_both_ends() {
        let second = Rule {
            often: Often::Monthly,
            weekdays: vec![(1, Some(2)), (4, Some(-1))],
            ..Rule::default()
        };
        // The second Tuesday and the last Friday.
        assert_eq!(
            found(&second, "2026-01-01", "2026-02-01"),
            ["2026-01-13 00:00", "2026-01-30 00:00"]
        );
        let ends = Rule {
            often: Often::Monthly,
            month_days: vec![15, -1],
            ..Rule::default()
        };
        assert_eq!(
            found(&ends, "2024-02-01", "2024-03-01"),
            ["2024-02-15 00:00", "2024-02-29 00:00"]
        );
        let weeks = Rule {
            often: Often::Yearly,
            weeks: vec![1],
            weekdays: vec![(0, None)],
            ..Rule::default()
        };
        // The first week of 2026 begins in December.
        assert_eq!(
            found(&weeks, "2025-12-01", "2026-12-01"),
            ["2025-12-29 00:00"]
        );
    }

    #[test]
    fn steps_times_and_ends() {
        let from = "2026-03-02T09:30".parse::<Date>().unwrap().days();
        let rule = Rule {
            often: Often::Weekly,
            every: 2,
            from: Some(from),
            count: Some(3),
            ..Rule::default()
        };
        assert_eq!(
            found(&rule, "2026-03-10", "2026-12-01"),
            ["2026-03-16 09:30", "2026-03-30 09:30"]
        );
        let hours = Rule {
            often: Often::Hourly,
            hours: vec![9, 17],
            minutes: vec![0, 30],
            weekdays: vec![(5, None)],
            ..Rule::default()
        };
        assert_eq!(
            found(&hours, "2026-03-06", "2026-03-09"),
            [
                "2026-03-07 09:00",
                "2026-03-07 09:30",
                "2026-03-07 17:00",
                "2026-03-07 17:30"
            ]
        );
    }
}
