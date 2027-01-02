use crate::calendar::{Calendar, Date};
use crate::stat::BinRule;

#[cfg(feature = "polars")]
mod polars;

/// The values of an axis: numbers, names that stand at 0, 1, 2, ..., or dates.
///
/// Made from vectors, slices and arrays of numbers, text or [`Date`]s, and with the feature `numers` from a `numers::Array`.
/// A gap in numbers is a NaN, or a `None` among `Option`s.
#[derive(Clone, Debug, PartialEq)]
pub enum Data {
    Numbers(Vec<f64>),
    Names(Vec<String>),
    /// Days since the start of 1970 in UTC, and how they are shown; `None` is as the axis has it.
    Dates(Vec<f64>, Option<Box<Calendar>>),
}

impl Data {
    pub fn len(&self) -> usize {
        match self {
            Self::Numbers(x) => x.len(),
            Self::Names(x) => x.len(),
            Self::Dates(x, _) => x.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// One value as many times as needed; more than one stay as they are.
    pub(crate) fn for_all(self, n: usize) -> Self {
        match self {
            Self::Numbers(v) if v.len() == 1 => Self::Numbers(vec![v[0]; n]),
            Self::Names(v) if v.len() == 1 => Self::Names(vec![v[0].clone(); n]),
            Self::Dates(v, calendar) if v.len() == 1 => Self::Dates(vec![v[0]; n], calendar),
            _ => self,
        }
    }
}

/// Rows of one length, where one value of a row does for all.
pub(crate) fn alike<const N: usize>(rows: [Data; N]) -> [Data; N] {
    let longest = rows.iter().map(Data::len).max().unwrap_or(0);
    rows.map(|row| row.for_all(longest))
}

macro_rules! numbers {
    ($($t:ty),*) => {$(
        impl From<$t> for Data {
            fn from(x: $t) -> Self {
                Self::Numbers(vec![x as f64])
            }
        }

        impl From<Vec<$t>> for Data {
            fn from(x: Vec<$t>) -> Self {
                Self::Numbers(x.into_iter().map(|v| v as f64).collect())
            }
        }

        impl From<&[$t]> for Data {
            fn from(x: &[$t]) -> Self {
                Self::Numbers(x.iter().map(|&v| v as f64).collect())
            }
        }

        impl From<&Vec<$t>> for Data {
            fn from(x: &Vec<$t>) -> Self {
                x.as_slice().into()
            }
        }

        impl<const N: usize> From<[$t; N]> for Data {
            fn from(x: [$t; N]) -> Self {
                x.as_slice().into()
            }
        }

        impl<const N: usize> From<&[$t; N]> for Data {
            fn from(x: &[$t; N]) -> Self {
                x.as_slice().into()
            }
        }

        /// What is `None` is a gap.
        impl From<Vec<Option<$t>>> for Data {
            fn from(x: Vec<Option<$t>>) -> Self {
                x.as_slice().into()
            }
        }

        /// What is `None` is a gap.
        impl From<&[Option<$t>]> for Data {
            fn from(x: &[Option<$t>]) -> Self {
                Self::Numbers(x.iter().map(|v| v.map_or(f64::NAN, |v| v as f64)).collect())
            }
        }

        /// What is `None` is a gap.
        impl<const N: usize> From<[Option<$t>; N]> for Data {
            fn from(x: [Option<$t>; N]) -> Self {
                x.as_slice().into()
            }
        }
    )*};
}
numbers!(f64, f32, i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);

impl From<&str> for Data {
    fn from(x: &str) -> Self {
        Self::Names(vec![x.into()])
    }
}

impl From<Date> for Data {
    fn from(x: Date) -> Self {
        [x].into()
    }
}

impl From<Vec<Date>> for Data {
    fn from(x: Vec<Date>) -> Self {
        x.as_slice().into()
    }
}

impl From<&[Date]> for Data {
    fn from(x: &[Date]) -> Self {
        Self::Dates(x.iter().map(|d| d.days()).collect(), None)
    }
}

impl From<&Vec<Date>> for Data {
    fn from(x: &Vec<Date>) -> Self {
        x.as_slice().into()
    }
}

impl<const N: usize> From<[Date; N]> for Data {
    fn from(x: [Date; N]) -> Self {
        x.as_slice().into()
    }
}

#[cfg(feature = "chrono")]
mod from_chrono {
    use super::{Data, Date};
    use chrono::{DateTime, NaiveDate, NaiveDateTime, TimeZone};

    impl From<Vec<NaiveDate>> for Data {
        fn from(x: Vec<NaiveDate>) -> Self {
            x.into_iter().map(Date::from).collect::<Vec<_>>().into()
        }
    }

    impl From<Vec<NaiveDateTime>> for Data {
        fn from(x: Vec<NaiveDateTime>) -> Self {
            x.into_iter().map(Date::from).collect::<Vec<_>>().into()
        }
    }

    impl<Z: TimeZone> From<Vec<DateTime<Z>>> for Data {
        fn from(x: Vec<DateTime<Z>>) -> Self {
            x.into_iter().map(Date::from).collect::<Vec<_>>().into()
        }
    }
}

impl From<Vec<String>> for Data {
    fn from(x: Vec<String>) -> Self {
        Self::Names(x)
    }
}

impl From<&[String]> for Data {
    fn from(x: &[String]) -> Self {
        Self::Names(x.to_vec())
    }
}

impl From<&[&str]> for Data {
    fn from(x: &[&str]) -> Self {
        Self::Names(x.iter().map(|s| (*s).into()).collect())
    }
}

impl From<Vec<&str>> for Data {
    fn from(x: Vec<&str>) -> Self {
        x.as_slice().into()
    }
}

impl<const N: usize> From<[&str; N]> for Data {
    fn from(x: [&str; N]) -> Self {
        x.as_slice().into()
    }
}

/// All elements, row by row. Text and complex numbers have no place on an axis of numbers and become gaps.
#[cfg(feature = "numers")]
impl From<&numers::Array> for Data {
    fn from(x: &numers::Array) -> Self {
        if x.dtype().kind_char() == 'M' {
            let days = numers::TimeUnit::new(numers::TimeBase::Micro, 1)
                .ok()
                .and_then(|unit| x.astype(numers::DType::Datetime(unit)).ok())
                .and_then(|x| x.astype(numers::DType::I64).ok()?.to_vec::<i64>())
                .unwrap_or_default();
            let day = |v: i64| match v {
                i64::MIN => f64::NAN,
                v => v as f64 / 86_400e6,
            };
            return Self::Dates(days.into_iter().map(day).collect(), None);
        }
        let real = matches!(x.dtype().kind_char(), 'b' | 'i' | 'u' | 'f');
        let numbers = real
            .then(|| x.astype(numers::DType::F64).ok()?.to_vec())
            .flatten();
        Self::Numbers(numbers.unwrap_or_else(|| vec![f64::NAN; x.len()]))
    }
}

/// What a histogram of some data is.
#[derive(Clone, Debug, PartialEq)]
pub struct Histogram {
    pub counts: Vec<f64>,
    /// One more than `counts`.
    pub edges: Vec<f64>,
}

/// The bins of a histogram: how many, where they begin and the last one ends, or a rule that finds them.
#[derive(Clone, Debug, PartialEq)]
pub enum Bins {
    Count(usize),
    Edges(Vec<f64>),
    Rule(BinRule),
}

/// Where the bins of `data` begin and the last one ends, as `numpy.histogram_bin_edges` has it.
pub fn bin_edges(data: &[f64], bins: &Bins, range: Option<(f64, f64)>) -> crate::Result<Vec<f64>> {
    let count = match bins {
        Bins::Count(0) => return Err(crate::Error::value("a histogram needs at least one bin")),
        Bins::Count(n) => *n,
        Bins::Rule(_) => 0,
        Bins::Edges(edges) => {
            if edges.len() < 2 || !edges.iter().all(|e| e.is_finite()) || !edges.is_sorted() {
                return Err(crate::Error::value(
                    "the edges of bins must be at least two finite numbers in rising order",
                ));
            }
            return Ok(edges.clone());
        }
    };
    let finite = || data.iter().copied().filter(|v| v.is_finite());
    let (mut lo, mut hi) = range.unwrap_or_else(|| match finite().next() {
        Some(_) => (
            finite().fold(f64::INFINITY, f64::min),
            finite().fold(f64::NEG_INFINITY, f64::max),
        ),
        None => (0.0, 1.0),
    });
    if !(lo <= hi && lo.is_finite() && hi.is_finite()) {
        return Err(crate::Error::value(
            "the range of a histogram must be finite and not end before it begins",
        ));
    }
    if lo == hi {
        (lo, hi) = (lo - 0.5, hi + 0.5);
    }
    let count = match bins {
        Bins::Rule(rule) => {
            let inside: Vec<f64> = finite().filter(|v| (lo..=hi).contains(v)).collect();
            rule.count(&inside, (lo, hi))
        }
        _ => count,
    };
    let edge = |i: usize| {
        if i == count {
            hi
        } else {
            lo + (hi - lo) * i as f64 / count as f64
        }
    };
    Ok((0..=count).map(edge).collect())
}

/// Counts as `numpy.histogram` does: every bin has its left edge, and the last one both. What is not finite is left out.
pub fn histogram(
    data: &[f64],
    bins: &Bins,
    range: Option<(f64, f64)>,
    density: bool,
) -> crate::Result<Histogram> {
    let edges = bin_edges(data, bins, range)?;
    let last = edges.len() - 1;
    let mut counts = vec![0.0; last];
    for &v in data {
        if v >= edges[0] && v <= edges[last] {
            counts[(edges.partition_point(|&e| e <= v) - 1).min(last - 1)] += 1.0;
        }
    }
    if density {
        let total: f64 = counts.iter().sum();
        for (c, e) in counts.iter_mut().zip(edges.windows(2)) {
            *c = if total > 0.0 && e[1] > e[0] {
                *c / total / (e[1] - e[0])
            } else {
                0.0
            };
        }
    }
    Ok(Histogram { counts, edges })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_none_is_a_gap() {
        let Data::Numbers(x) = Data::from(vec![Some(1_u8), None, Some(3)]) else {
            panic!("these are numbers");
        };
        assert!(x[0] == 1.0 && x[1].is_nan() && x[2] == 3.0);
        assert_eq!(Data::from([Some(2.5)]), Data::Numbers(vec![2.5]));
        let names = ["a".to_string(), "b".to_string()];
        assert_eq!(Data::from(names.as_slice()), Data::from(["a", "b"]));
    }

    #[test]
    fn a_histogram_counts_each_value_once() {
        let h = histogram(
            &[0.0, 1.0, 1.0, 2.0, 4.0, f64::NAN],
            &Bins::Count(4),
            None,
            false,
        )
        .unwrap();
        assert_eq!(h.edges, [0.0, 1.0, 2.0, 3.0, 4.0]);
        assert_eq!(h.counts, [1.0, 2.0, 1.0, 1.0]);
        let h = histogram(
            &[0.5, 1.5, 1.6, 9.0],
            &Bins::Edges(vec![0.0, 1.0, 3.0]),
            None,
            true,
        )
        .unwrap();
        assert!((h.counts[0] - 1.0 / 3.0).abs() < 1e-12 && (h.counts[1] - 1.0 / 3.0).abs() < 1e-12);
    }

    #[test]
    fn histograms_of_odd_data() {
        assert_eq!(
            histogram(&[], &Bins::Count(2), None, false).unwrap().edges,
            [0.0, 0.5, 1.0]
        );
        assert_eq!(
            histogram(&[3.0], &Bins::Count(1), None, false)
                .unwrap()
                .edges,
            [2.5, 3.5]
        );
        assert!(histogram(&[1.0], &Bins::Count(0), None, false).is_err());
        assert!(histogram(&[1.0], &Bins::Edges(vec![1.0, 0.0]), None, false).is_err());
        assert!(histogram(&[1.0], &Bins::Count(2), Some((2.0, 1.0)), false).is_err());
    }
}
