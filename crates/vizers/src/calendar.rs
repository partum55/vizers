//! Days, hours and their names. A moment is a number of days since the start of 1970, as in matplotlib, so an axis of dates is an
//! axis of numbers with other words on it.

use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::{Error, Result};

const SECONDS: f64 = 86_400.0;

/// A moment: a day and the time on the clock.
///
/// ```
/// use vizers::Date;
/// let noon = Date::new(2026, 3, 14)?.at(12, 30, 0.0)?;
/// assert_eq!(noon, "2026-03-14 12:30".parse()?);
/// # Ok::<(), vizers::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Date(f64);

/// A moment taken apart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Parts {
    pub year: i64,
    /// From 1.
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub micro: u32,
    /// From Monday, which is 0.
    pub weekday: u32,
}

/// The day with this date, counted from the start of 1970, in the calendar of today.
pub(crate) fn day_of(year: i64, month: u32, day: u32) -> i64 {
    // Years from March on have their leap day at the end.
    let (y, m) = if month > 2 {
        (year, i64::from(month) - 3)
    } else {
        (year - 1, i64::from(month) + 9)
    };
    let before = (153 * m + 2) / 5 + i64::from(day) - 1;
    y * 365 + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) + before - 719_468
}

pub(crate) fn days_in(year: i64, month: u32) -> u32 {
    let next = if month == 12 {
        day_of(year + 1, 1, 1)
    } else {
        day_of(year, month + 1, 1)
    };
    (next - day_of(year, month, 1)) as u32
}

impl Parts {
    /// The nearest microsecond to so many days since 1970.
    pub fn of(days: f64) -> Self {
        const MICROS: i64 = 86_400_000_000;
        let mut day = days.floor();
        let mut micros = ((days - day) * MICROS as f64).round() as i64;
        if micros >= MICROS {
            (day, micros) = (day + 1.0, 0);
        }
        // A float is not as exact as that: what is within its error of a whole second is that second.
        let blur = (days.abs() * f64::EPSILON * MICROS as f64).ceil() as i64;
        let over = micros % 1_000_000;
        if over <= blur {
            micros -= over;
        } else if 1_000_000 - over <= blur {
            micros += 1_000_000 - over;
            if micros >= MICROS {
                (day, micros) = (day + 1.0, 0);
            }
        }
        let day = day.clamp(-4e9, 4e9) as i64;
        let (year, month, dom) = civil(day);
        let second = micros / 1_000_000;
        Self {
            year,
            month,
            day: dom,
            hour: (second / 3600) as u32,
            minute: (second / 60 % 60) as u32,
            second: (second % 60) as u32,
            micro: (micros % 1_000_000) as u32,
            weekday: (day + 3).rem_euclid(7) as u32,
        }
    }

    /// The number of its day in the year, from 1.
    pub fn day_of_year(&self) -> i64 {
        day_of(self.year, self.month, self.day) - day_of(self.year, 1, 1) + 1
    }
}

/// Year, month and day of a day counted from 1970.
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let m = (5 * doy + 2) / 153;
    let month = if m < 10 { m + 3 } else { m - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, (doy - (153 * m + 2) / 5 + 1) as u32)
}

impl Date {
    /// The start of a day. Months and days count from 1.
    pub fn new(year: i32, month: u32, day: u32) -> Result<Self> {
        let year = i64::from(year);
        if !(1..=12).contains(&month) || day == 0 || day > days_in(year, month) {
            return Err(Error::value(format!(
                "there is no day {year}-{month:02}-{day:02}"
            )));
        }
        Ok(Self(day_of(year, month, day) as f64))
    }

    /// Another time on the same day.
    pub fn at(self, hour: u32, minute: u32, second: f64) -> Result<Self> {
        if hour > 23 || minute > 59 || !(0.0..60.0).contains(&second) {
            return Err(Error::value(format!(
                "there is no time {hour:02}:{minute:02}:{second:02}"
            )));
        }
        let seconds = f64::from(hour * 3600 + minute * 60) + second;
        Ok(Self(self.0.floor() + seconds / SECONDS))
    }

    /// The moment so many days after the start of 1970.
    pub fn from_days(days: f64) -> Self {
        Self(days)
    }

    /// Days since the start of 1970, with the time as a part of a day: where it stands on an axis.
    pub fn days(self) -> f64 {
        self.0
    }

    pub fn from_seconds(seconds: f64) -> Self {
        Self(seconds / SECONDS)
    }

    /// Writes it as `strftime` does: `"%d.%m.%Y"`, `"%H:%M"`. The names are English; [`Words::write`] has others.
    pub fn format(self, pattern: &str) -> String {
        Words::english().write(pattern, self.0)
    }
}

impl std::str::FromStr for Date {
    type Err = Error;

    /// `2026-03-14`, `2026-03`, or with a time after a space or a `T`: `2026-03-14T12:30:05.5`. A `Z` or `+02:00` at the end is
    /// taken into account: the moment is then the one in UTC.
    fn from_str(text: &str) -> Result<Self> {
        let wrong = || Error::value(format!("{text:?} is not a date such as 2026-03-14 12:30"));
        let whole = |t: &str| t.parse::<u32>().ok();
        let trimmed = text.trim();
        let (sign, rest) = match trimmed.strip_prefix('-') {
            Some(rest) => (-1, rest),
            None => (1, trimmed),
        };
        let (date, time) = match rest.find(['T', ' ']) {
            Some(i) => (&rest[..i], rest[i + 1..].trim()),
            None => (rest, ""),
        };
        let mut parts = date.split('-').map(whole);
        let mut next = |missing: Option<u32>| match parts.next() {
            Some(part) => part.ok_or_else(wrong),
            None => missing.ok_or_else(wrong),
        };
        let (year, month, day) = (next(None)?, next(None)?, next(Some(1))?);
        if parts.next().is_some() {
            return Err(wrong());
        }
        let date = Self::new(sign * year as i32, month, day)?;
        if time.is_empty() {
            return Ok(date);
        }
        let (time, ahead) = match time.strip_suffix(['Z', 'z']) {
            Some(time) => (time, 0.0),
            None => match time.rfind(['+', '-']) {
                Some(i) => {
                    let digits = time[i + 1..].replace(':', "");
                    let (h, m) = digits.split_at(digits.len().min(2));
                    let minutes = if m.is_empty() { Some(0) } else { whole(m) };
                    let (h, m) = whole(h).zip(minutes).ok_or_else(wrong)?;
                    let ahead = f64::from(h * 60 + m) / 1440.0;
                    (
                        &time[..i],
                        if time[i..].starts_with('-') {
                            -ahead
                        } else {
                            ahead
                        },
                    )
                }
                None => (time, 0.0),
            },
        };
        let mut parts = time.trim().split(':');
        let hour = parts.next().and_then(whole).ok_or_else(wrong)?;
        let minute = parts.next().map_or(Some(0), whole).ok_or_else(wrong)?;
        let second = parts
            .next()
            .map_or(Some(0.0), |t| t.parse().ok())
            .ok_or_else(wrong)?;
        if parts.next().is_some() {
            return Err(wrong());
        }
        Ok(Self(date.at(hour, minute, second)?.0 - ahead))
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let p = Parts::of(self.0);
        write!(f, "{:04}-{:02}-{:02}", p.year, p.month, p.day)?;
        if (p.hour, p.minute, p.second, p.micro) != (0, 0, 0, 0) {
            write!(f, " {:02}:{:02}:{:02}", p.hour, p.minute, p.second)?;
        }
        Ok(())
    }
}

impl From<SystemTime> for Date {
    fn from(time: SystemTime) -> Self {
        Self::from_seconds(match time.duration_since(UNIX_EPOCH) {
            Ok(after) => after.as_secs_f64(),
            Err(before) => -before.duration().as_secs_f64(),
        })
    }
}

#[cfg(feature = "chrono")]
mod from_chrono {
    use super::Date;
    use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, TimeZone};

    impl From<NaiveDateTime> for Date {
        fn from(time: NaiveDateTime) -> Self {
            let time = time.and_utc();
            let (seconds, rest) = (time.timestamp(), time.timestamp_subsec_nanos());
            let day = seconds.div_euclid(86_400);
            let within = seconds.rem_euclid(86_400) as f64 + f64::from(rest) * 1e-9;
            Self(day as f64 + within / super::SECONDS)
        }
    }

    impl From<NaiveDate> for Date {
        fn from(day: NaiveDate) -> Self {
            day.and_time(NaiveTime::MIN).into()
        }
    }

    /// The moment in UTC. An [`Axis`](crate::Axis) shows it in another zone if it is told which.
    impl<Z: TimeZone> From<DateTime<Z>> for Date {
        fn from(time: DateTime<Z>) -> Self {
            time.naive_utc().into()
        }
    }
}

/// How far clocks are ahead of UTC, which may change in spring and in autumn.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Zone {
    /// From when on, and by how much, both in days. In rising order; what is before the first has the first.
    shifts: Vec<(f64, f64)>,
}

impl Zone {
    pub fn utc() -> Self {
        Self::default()
    }

    /// Always so many hours ahead of UTC.
    pub fn hours(hours: f64) -> Self {
        Self {
            shifts: vec![(f64::NEG_INFINITY, hours / 24.0)],
        }
    }

    /// From each of these moments in UTC on, clocks are so many hours ahead of it.
    pub fn changing(mut shifts: Vec<(Date, f64)>) -> Self {
        shifts.sort_by(|a, b| a.0.0.total_cmp(&b.0.0));
        Self {
            shifts: shifts.into_iter().map(|(d, h)| (d.0, h / 24.0)).collect(),
        }
    }

    fn ahead(&self, utc: f64) -> f64 {
        let i = self.shifts.partition_point(|s| s.0 <= utc);
        self.shifts.get(i.saturating_sub(1)).map_or(0.0, |s| s.1)
    }

    /// What the clock on the wall shows.
    pub fn local(&self, utc: f64) -> f64 {
        utc + self.ahead(utc)
    }

    /// When the clock on the wall shows this. An hour that is there twice is the later one.
    pub fn utc_of(&self, local: f64) -> f64 {
        let guess = local - self.ahead(local);
        let again = local - self.ahead(guess);
        // In the hour that is left out in spring the two do not agree, and either will do.
        if self.local(again) == local {
            again
        } else {
            guess
        }
    }
}

/// The names of months and days in a language.
#[derive(Clone, Debug, PartialEq)]
pub struct Words {
    pub months: [String; 12],
    /// From Monday on.
    pub weekdays: [String; 7],
    pub short_months: [String; 12],
    pub short_weekdays: [String; 7],
    /// Whether the day goes before the month.
    pub day_first: bool,
}

fn all<const N: usize>(words: &str) -> [String; N] {
    let mut words = words.split(' ');
    std::array::from_fn(|_| words.next().unwrap_or_default().into())
}

impl Default for Words {
    fn default() -> Self {
        Self::english()
    }
}

impl Words {
    pub fn english() -> Self {
        Self {
            months: all(
                "January February March April May June July August September October November December",
            ),
            weekdays: all("Monday Tuesday Wednesday Thursday Friday Saturday Sunday"),
            short_months: all("Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec"),
            short_weekdays: all("Mon Tue Wed Thu Fri Sat Sun"),
            day_first: false,
        }
    }

    pub fn ukrainian() -> Self {
        Self {
            months: all(
                "січень лютий березень квітень травень червень липень серпень вересень жовтень листопад грудень",
            ),
            weekdays: all("понеділок вівторок середа четвер п’ятниця субота неділя"),
            short_months: all("січ лют бер кві тра чер лип сер вер жов лис гру"),
            short_weekdays: all("пн вт ср чт пт сб нд"),
            day_first: true,
        }
    }

    /// `"en"` or `"uk"`.
    pub fn named(language: &str) -> Result<Self> {
        match language {
            "en" => Ok(Self::english()),
            "uk" => Ok(Self::ukrainian()),
            _ => Err(Error::value(format!(
                "vizers knows the months in \"en\" and \"uk\", and not in {language:?}"
            ))),
        }
    }

    /// Writes a moment as `strftime` does. What is not a code of it stays as it is.
    pub fn write(&self, pattern: &str, days: f64) -> String {
        let p = Parts::of(days);
        let mut out = String::new();
        let mut rest = pattern.chars();
        while let Some(c) = rest.next() {
            if c != '%' {
                out.push(c);
                continue;
            }
            let Some(mut code) = rest.next() else {
                out.push('%');
                break;
            };
            // `%-d` is without a zero in front.
            let bare = code == '-' || code == '#';
            if bare {
                let Some(next) = rest.next() else { break };
                code = next;
            }
            let two = |v: u32| {
                if bare {
                    v.to_string()
                } else {
                    format!("{v:02}")
                }
            };
            let hour = (p.hour + 11) % 12 + 1;
            let week = |first: u32| {
                // Weeks start on this day, and what is before the first one is week 0.
                let day = (p.weekday + 7 - first) % 7;
                (p.day_of_year() as u32 + 6 - day) / 7
            };
            out += &match code {
                'Y' => p.year.to_string(),
                'y' => two(p.year.rem_euclid(100) as u32),
                'm' => two(p.month),
                'b' | 'h' => self.short_months[p.month as usize - 1].clone(),
                'B' => self.months[p.month as usize - 1].clone(),
                'd' => two(p.day),
                'e' => format!("{:2}", p.day),
                'a' => self.short_weekdays[p.weekday as usize].clone(),
                'A' => self.weekdays[p.weekday as usize].clone(),
                'H' => two(p.hour),
                'I' => two(hour),
                'p' => if p.hour < 12 { "AM" } else { "PM" }.into(),
                'M' => two(p.minute),
                'S' => two(p.second),
                'f' => format!("{:06}", p.micro),
                'j' if bare => p.day_of_year().to_string(),
                'j' => format!("{:03}", p.day_of_year()),
                'u' => (p.weekday + 1).to_string(),
                'w' => ((p.weekday + 1) % 7).to_string(),
                'W' => two(week(0)),
                'U' => two(week(6)),
                'F' => self.write("%Y-%m-%d", days),
                'T' | 'X' => self.write("%H:%M:%S", days),
                'R' => self.write("%H:%M", days),
                'D' | 'x' => self.write("%m/%d/%y", days),
                'c' => self.write("%a %b %e %H:%M:%S %Y", days),
                'n' => "\n".into(),
                't' => "\t".into(),
                '%' => "%".into(),
                other => format!("%{other}"),
            };
        }
        out
    }
}

/// What an axis of dates knows beyond its numbers: where the clocks are, and the names of the months.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Calendar {
    pub zone: Zone,
    pub words: Words,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(text: &str) -> Date {
        text.parse().unwrap()
    }

    #[test]
    fn days_there_and_back() {
        assert_eq!(day_of(1970, 1, 1), 0);
        assert_eq!(day_of(2000, 3, 1), 11_017);
        for day in (-800_000..800_000).step_by(37) {
            let (y, m, d) = civil(day);
            assert_eq!(day_of(y, m, d), day);
        }
        assert_eq!((days_in(2024, 2), days_in(1900, 2)), (29, 28));
        // The first of January 2027 is a Friday.
        assert_eq!(Parts::of(date("2027-01-01").0).weekday, 4);
    }

    #[test]
    fn dates_are_read() {
        assert_eq!(date("2026-03-14").days(), 20_526.0);
        assert_eq!(date("2026-03"), date("2026-03-01"));
        assert_eq!(date("2026-03-14T12:00").days(), 20_526.5);
        assert_eq!(date("2026-03-14 02:00+02:00"), date("2026-03-14"));
        assert_eq!(date("2026-03-14T00:00:00Z"), date("2026-03-14"));
        for wrong in [
            "",
            "2026",
            "2026-13-01",
            "2026-02-30",
            "2026-01-01 25:00",
            "x",
        ] {
            assert!(wrong.parse::<Date>().is_err(), "{wrong}");
        }
        assert_eq!(
            date("2026-03-14 05:06:07").to_string(),
            "2026-03-14 05:06:07"
        );
        let now = Date::from(UNIX_EPOCH + std::time::Duration::from_secs(43_200));
        assert_eq!(now.days(), 0.5);
    }

    #[test]
    fn every_second_stays_that_second() {
        let day = date("2026-03-14").0;
        for s in (0..86_400).step_by(7) {
            let p = Parts::of(day + f64::from(s) / SECONDS);
            assert_eq!((p.hour * 3600 + p.minute * 60 + p.second, p.micro), (s, 0));
        }
    }

    #[test]
    fn written_as_strftime() {
        let d = date("2026-03-04 15:06:07");
        assert_eq!(d.format("%Y-%m-%d %H:%M:%S"), "2026-03-04 15:06:07");
        assert_eq!(
            d.format("%-d %B %y, %A, %I %p, %j, 100%%"),
            "4 March 26, Wednesday, 03 PM, 063, 100%"
        );
        let uk = Words::ukrainian();
        assert_eq!(uk.write("%d %b\n%a", d.0), "04 бер\nср");
    }

    #[test]
    fn clocks_change() {
        // Kyiv: three hours ahead from 01:00 UTC on 29 March 2026.
        let kyiv = Zone::changing(vec![
            (date("2025-10-26 01:00"), 2.0),
            (date("2026-03-29 01:00"), 3.0),
        ]);
        let wall = |t: &str| Date(kyiv.local(date(t).0)).to_string();
        assert_eq!(wall("2026-03-28 22:00"), "2026-03-29");
        assert_eq!(wall("2026-03-29 21:00"), "2026-03-30");
        for t in ["2026-03-29", "2026-03-30", "2026-07-01 12:00"] {
            let t = date(t).0;
            assert_eq!(kyiv.local(kyiv.utc_of(t)), t);
        }
    }
}
