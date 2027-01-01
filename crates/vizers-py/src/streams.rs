//! Lines that follow a field of arrows.

use pyo3::exceptions::PyIndexError;
use pyo3::prelude::*;
use vizers::{Artist, Matrix, Streaming, Streams};

use crate::convert::{Floats, Painted, dash, size, wrong};
use crate::{Figure, added};

type Grid = (usize, usize, Floats);

fn matrix((rows, cols, values): Grid) -> PyResult<Matrix> {
    Matrix::new(rows, cols, values.0).map_err(wrong)
}

pub fn streams(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<Streams>() else {
        return Ok(false);
    };
    match key {
        "color" => a.color = Some(value.extract::<Painted>()?.0),
        "width" => a.width = Some(size(value)?),
        "dash" => a.dash = dash(value)?,
        "heads" => a.heads = value.extract()?,
        "open_heads" => a.open_heads = value.extract()?,
        "head_size" => a.head_size = size(value)?,
        "numbers" => {
            a.set_numbers(matrix(value.extract()?)?).map_err(wrong)?;
        }
        "widths" => {
            a.set_widths(matrix(value.extract()?)?).map_err(wrong)?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

#[pymethods]
impl Figure {
    #[expect(clippy::too_many_arguments)]
    #[pyo3(signature = (ax, x, y, u, v, *, density, least, most, ways, broken, starts, step_scale, error_scale))]
    fn streams(
        &mut self,
        ax: usize,
        x: Floats,
        y: Floats,
        u: Grid,
        v: Grid,
        density: [f64; 2],
        least: f64,
        most: f64,
        ways: [bool; 2],
        broken: bool,
        starts: Option<Vec<[f64; 2]>>,
        step_scale: f64,
        error_scale: f64,
    ) -> PyResult<usize> {
        let how = Streaming {
            density,
            least,
            most,
            ways,
            broken,
            starts,
            step_scale,
            error_scale,
        };
        let ax = self.axes(ax)?;
        ax.streamplot(&x.0, &y.0, matrix(u)?, matrix(v)?, &how)
            .map_err(wrong)?;
        Ok(added(ax))
    }

    /// The points of each line.
    fn stream_lines(&mut self, ax: usize, artist: usize) -> PyResult<Vec<Vec<[f64; 2]>>> {
        let streams = self.axes(ax)?.artist::<Streams>(artist);
        streams
            .map(|s| s.lines())
            .ok_or_else(|| PyIndexError::new_err("these are no streams"))
    }
}
