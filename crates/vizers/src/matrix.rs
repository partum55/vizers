#[cfg(feature = "numers")]
use crate::data::Data;
use crate::error::{Error, Result};

/// Numbers in rows and columns.
///
/// Made from nested arrays and vectors, and with the feature `numers` from a `numers::Array` of two dimensions.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Matrix {
    pub(crate) rows: usize,
    pub(crate) cols: usize,
    pub(crate) values: Vec<f64>,
}

impl Matrix {
    /// From all numbers, row by row.
    pub fn new(rows: usize, cols: usize, values: Vec<f64>) -> Result<Self> {
        if rows == 0 || cols == 0 || rows.checked_mul(cols) != Some(values.len()) {
            return Err(Error::value(format!(
                "{} values are not {rows} rows by {cols} columns",
                values.len()
            )));
        }
        Ok(Self { rows, cols, values })
    }

    /// From a function of the row and the column.
    pub fn from_fn(rows: usize, cols: usize, mut f: impl FnMut(usize, usize) -> f64) -> Self {
        let mut values = Vec::with_capacity(rows * cols);
        for row in 0..rows {
            values.extend((0..cols).map(|col| f(row, col)));
        }
        Self { rows, cols, values }
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn cols(&self) -> usize {
        self.cols
    }

    /// All numbers, row by row.
    pub fn values(&self) -> &[f64] {
        &self.values
    }
}

impl<const R: usize, const C: usize> From<[[f64; C]; R]> for Matrix {
    fn from(rows: [[f64; C]; R]) -> Self {
        Self {
            rows: R,
            cols: C,
            values: rows.into_iter().flatten().collect(),
        }
    }
}

/// Rows that are shorter than the longest end in gaps.
impl From<Vec<Vec<f64>>> for Matrix {
    fn from(rows: Vec<Vec<f64>>) -> Self {
        let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
        Self::from_fn(rows.len(), cols, |r, c| {
            rows[r].get(c).copied().unwrap_or(f64::NAN)
        })
    }
}

#[cfg(feature = "numers")]
impl TryFrom<&numers::Array> for Matrix {
    type Error = Error;

    fn try_from(x: &numers::Array) -> Result<Self> {
        let &[rows, cols] = x.shape() else {
            return Err(Error::value(format!(
                "this takes an array of two dimensions, not {}",
                x.shape().len()
            )));
        };
        match x.into() {
            Data::Numbers(values) | Data::Dates(values, _) => Self::new(rows, cols, values),
            Data::Names(_) => Err(Error::value("a matrix has numbers and not names")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_may_be_short_but_not_missing() {
        let m = Matrix::from(vec![vec![1.0, 2.0], vec![3.0]]);
        assert_eq!((m.rows(), m.cols()), (2, 2));
        assert!(m.values()[3].is_nan());
        assert_eq!(Matrix::from([[1.0, 2.0]]).values(), [1.0, 2.0]);
        assert!(Matrix::new(2, 2, vec![0.0; 3]).is_err() && Matrix::new(0, 2, vec![]).is_err());
    }

    #[cfg(feature = "numers")]
    #[test]
    fn arrays_of_numers_of_any_kind_are_taken() {
        let array =
            |shape: &[usize]| numers::Array::from_vec(vec![1_i64, 2, 3, 4, 5, 6], shape).unwrap();
        assert!(Matrix::try_from(&array(&[6])).is_err());
        let m = Matrix::try_from(&array(&[2, 3])).unwrap();
        assert_eq!(
            (m.cols(), m.values()),
            (3, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0].as_slice())
        );
    }
}
