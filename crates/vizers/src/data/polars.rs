//! Columns and tables of the crate polars, with the feature `polars`.

use polars_core::prelude::{Column, DataFrame, DataType, Series, TimeUnit};

use super::Data;
use crate::columns::{Tabular, missing};
use crate::error::{Error, Result};

/// The values of a column, or `None` if it holds neither numbers nor names nor dates.
fn read(series: &Series) -> Option<Data> {
    let numbers = |series: &Series, parts: f64| -> Option<Vec<f64>> {
        let floats = series.cast(&DataType::Float64).ok()?;
        let floats = floats.f64().ok()?;
        let all = floats.iter().map(|v| v.unwrap_or(f64::NAN));
        Some(match parts {
            1.0 => all.collect(),
            parts => all.map(|v| v / parts).collect(),
        })
    };
    let day = |unit: &TimeUnit| match unit {
        TimeUnit::Milliseconds => 86_400e3,
        TimeUnit::Microseconds => 86_400e6,
        TimeUnit::Nanoseconds => 86_400e9,
    };
    match series.dtype() {
        DataType::Date => Some(Data::Dates(numbers(&series.to_physical_repr(), 1.0)?, None)),
        DataType::Datetime(unit, _) => {
            let days = numbers(&series.to_physical_repr(), day(unit))?;
            Some(Data::Dates(days, None))
        }
        DataType::Duration(unit) => {
            numbers(&series.to_physical_repr(), day(unit)).map(Data::Numbers)
        }
        DataType::Null => Some(Data::Numbers(vec![f64::NAN; series.len()])),
        DataType::Boolean => numbers(series, 1.0).map(Data::Numbers),
        dtype if dtype.is_numeric() => numbers(series, 1.0).map(Data::Numbers),
        dtype if dtype.is_nested() || matches!(dtype, DataType::Time | DataType::Binary) => None,
        // Text, and categories, which polars has only with a feature of its own.
        _ => {
            let words = series.cast(&DataType::String).ok()?;
            let words = words.str().ok()?.iter();
            Some(Data::Names(
                words.map(|w| w.unwrap_or_default().into()).collect(),
            ))
        }
    }
}

/// Numbers, names or dates of a column. What is null is a gap, and a name that is null is empty. A moment in a time zone is
/// shown in UTC unless the axis has a [`zone`](crate::Axis::zone). Anything else, such as a list, has no place on an axis and
/// becomes gaps.
impl From<&Series> for Data {
    fn from(series: &Series) -> Self {
        read(series).unwrap_or_else(|| Self::Numbers(vec![f64::NAN; series.len()]))
    }
}

/// The same as of a `Series`.
impl From<&Column> for Data {
    fn from(column: &Column) -> Self {
        column.as_materialized_series().into()
    }
}

impl Tabular for DataFrame {
    fn names(&self) -> Vec<String> {
        let columns = self.columns().iter();
        columns.map(|c| c.name().to_string()).collect()
    }

    fn column(&self, name: &str) -> Result<Data> {
        let found = DataFrame::column(self, name).map_err(|_| missing(self, name))?;
        read(found.as_materialized_series()).ok_or_else(|| {
            let holds = found.dtype();
            Error::value(format!(
                "{name:?} holds {holds}, which has no place in a chart"
            ))
        })
    }

    fn is_numeric(&self, name: &str) -> bool {
        DataFrame::column(self, name).is_ok_and(|c| c.dtype().is_numeric())
    }

    fn is_yes_or_no(&self, name: &str) -> bool {
        DataFrame::column(self, name).is_ok_and(|c| *c.dtype() == DataType::Boolean)
    }
}
