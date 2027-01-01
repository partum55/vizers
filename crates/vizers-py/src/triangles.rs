//! Triangles between points, and what is drawn on them.

use pyo3::prelude::*;
use vizers::{Artist, Matrix, Mesh};

use crate::convert::{Floats, fixed, size, wrong};
use crate::{Figure, added};

/// Points with triangles between them.
#[pyclass(name = "Triangles", module = "vizers._vizers", frozen)]
pub struct Triangles(pub vizers::Triangles);

#[pymethods]
impl Triangles {
    /// The triangles between points, or those with the given corners. The ones in `mask` are not drawn.
    #[new]
    #[pyo3(signature = (x, y, corners=None, mask=None))]
    fn new(
        x: Floats,
        y: Floats,
        corners: Option<Vec<[usize; 3]>>,
        mask: Option<Vec<bool>>,
    ) -> PyResult<Self> {
        let mut found = match corners {
            Some(corners) => vizers::Triangles::new(x.0, y.0, corners),
            None => vizers::Triangles::between(x.0, y.0),
        }
        .map_err(wrong)?;
        if let Some(mask) = mask {
            found.hide(mask).map_err(wrong)?;
        }
        Ok(Self(found))
    }

    fn corners(&self) -> Vec<[usize; 3]> {
        self.0.corners().to_vec()
    }

    fn edges(&self) -> Vec<[usize; 2]> {
        self.0.edges()
    }

    /// The triangle at each side of each triangle, or -1.
    fn neighbours(&self) -> Vec<[i64; 3]> {
        let number = |n: Option<usize>| n.map_or(-1, |n| n as i64);
        let all = self.0.neighbours();
        all.into_iter().map(|t| t.map(number)).collect()
    }
}

pub fn mesh(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<Mesh>() else {
        return Ok(false);
    };
    match key {
        "values" => a.set_values(value.extract::<Floats>()?.0).map_err(wrong)?,
        "edge" => a.edge = Some((fixed(value)?, a.edge.map_or(0.5, |e| e.1))).filter(|e| e.0.a > 0),
        "edge_width" => {
            let width = size(value)?;
            if let Some(edge) = &mut a.edge {
                edge.1 = width;
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

#[pymethods]
impl Figure {
    fn triplot(&mut self, ax: usize, triangles: &Triangles) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.triplot(&triangles.0).map_err(wrong)?;
        Ok(added(ax))
    }

    /// One number for each triangle or for each point, which are blended with "gouraud".
    fn tripcolor(
        &mut self,
        ax: usize,
        triangles: &Triangles,
        values: Floats,
        how: &str,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        let triangles = triangles.0.clone();
        let made = match how {
            "gouraud" => ax.tripcolor_smooth(triangles, values.0),
            "faces" => ax.tripcolor_faces(triangles, values.0),
            _ => ax.tripcolor(triangles, values.0),
        };
        made.map_err(wrong)?;
        Ok(added(ax))
    }

    fn mesh_smooth(
        &mut self,
        ax: usize,
        x: Floats,
        y: Floats,
        rows: usize,
        cols: usize,
        z: Floats,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        let z = Matrix::new(rows, cols, z.0).map_err(wrong)?;
        ax.pcolormesh_smooth(&x.0, &y.0, z).map_err(wrong)?;
        Ok(added(ax))
    }

    fn tricontours(
        &mut self,
        ax: usize,
        triangles: &Triangles,
        z: Floats,
        filled: bool,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        let triangles = triangles.0.clone();
        if filled {
            ax.tricontourf(triangles, z.0).map_err(wrong)?;
        } else {
            ax.tricontour(triangles, z.0).map_err(wrong)?;
        }
        Ok(added(ax))
    }
}
