//! Charts in space.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use vizers::{Artist, Bars3, Camera, Colormap, Line, Surface, View, Wires};

use crate::artists::drop_ref;
use crate::convert::{Floats, Painted, Values, fixed, paints, size, wrong};
use crate::{Figure, added};

/// How many rows or columns each step takes; nothing for the step that the core finds.
type Steps = [Option<usize>; 2];

pub fn bodies(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    if let Some(a) = artist.get_mut::<Surface>() {
        match key {
            "color" => a.color = Some(value.extract::<Painted>()?.0),
            "map" => a.map = Some(Colormap::named(&value.extract::<String>()?).map_err(wrong)?),
            "range" => a.range = value.extract()?,
            "edge" => a.edge = Some(fixed(value)?),
            "edge_width" => a.edge_width = size(value)?,
            "shade" => a.shade = value.extract()?,
            "steps" => a.steps = value.extract::<Steps>()?,
            _ => return Ok(false),
        }
    } else if let Some(a) = artist.get_mut::<Wires>() {
        match key {
            "color" => a.color = Some(value.extract::<Painted>()?.0),
            "width" => a.width = Some(size(value)?),
            "steps" => a.steps = value.extract::<Steps>()?,
            _ => return Ok(false),
        }
    } else if let Some(a) = artist.get_mut::<Bars3>() {
        match key {
            "color" => a.colors = vec![value.extract::<Painted>()?.0],
            "colors" => drop_ref(a.colors(paints(value)?).map_err(wrong)?),
            "edge" => a.edge = Some(fixed(value)?),
            "edge_width" => a.edge_width = Some(size(value)?),
            "shade" => a.shade = value.extract()?,
            _ => return Ok(false),
        }
    } else if let (Some(a), "data3") = (artist.get_mut::<Line>(), key) {
        let (x, y, z): (Floats, Floats, Floats) = value.extract()?;
        if x.0.len() != y.0.len() || x.0.len() != z.0.len() {
            return Err(PyValueError::new_err("x, y and z have to be equally long"));
        }
        (a.x, a.y, a.z) = (x.0, y.0, Some(z.0));
    } else {
        return Ok(false);
    }
    Ok(true)
}

#[pymethods]
impl Figure {
    /// Makes an axes a 3D chart, seen from here.
    fn view(
        &mut self,
        ax: usize,
        elevation: f64,
        azimuth: f64,
        distance: f64,
        sides: [f64; 3],
    ) -> PyResult<()> {
        if !elevation.is_finite() || !azimuth.is_finite() {
            return Err(PyValueError::new_err(
                "elev and azim are numbers of degrees",
            ));
        }
        if !sides.iter().all(|s| s.is_finite() && *s > 0.0) {
            return Err(PyValueError::new_err(
                "the sides of the box are three numbers over zero",
            ));
        }
        self.axes(ax)?.view = View::Orbit(Camera {
            azimuth,
            elevation,
            distance,
            sides,
        });
        Ok(())
    }

    fn line3(
        &mut self,
        ax: usize,
        x: Values,
        y: Values,
        z: Values,
        own_color: bool,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.plot3(x.0, y.0, z.0).map_err(wrong)?;
        Ok(added(ax, own_color))
    }

    fn scatter3(
        &mut self,
        ax: usize,
        x: Values,
        y: Values,
        z: Values,
        own_color: bool,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.scatter3(x.0, y.0, z.0).map_err(wrong)?;
        Ok(added(ax, own_color))
    }

    #[expect(clippy::too_many_arguments)]
    fn surface(
        &mut self,
        ax: usize,
        x: Floats,
        y: Floats,
        z: Floats,
        columns: usize,
        wires: bool,
        own_color: bool,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        if wires {
            ax.plot_wireframe(x.0, y.0, z.0, columns).map_err(wrong)?;
        } else {
            ax.plot_surface(x.0, y.0, z.0, columns).map_err(wrong)?;
        }
        Ok(added(ax, own_color))
    }

    fn bars3(
        &mut self,
        ax: usize,
        corner: (Values, Values, Values),
        sizes: [Floats; 3],
        own_color: bool,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        let (x, y, z) = corner;
        ax.bar3d(x.0, y.0, z.0, sizes.map(|s| s.0)).map_err(wrong)?;
        Ok(added(ax, own_color))
    }
}

/// Numbers as the colours of a map, each as red, green, blue and alpha from 0 to 1.
#[pyfunction]
pub fn mapped(
    values: Floats,
    map: &str,
    lo: Option<f64>,
    hi: Option<f64>,
) -> PyResult<Vec<[f64; 4]>> {
    let map = Colormap::named(map).map_err(wrong)?;
    let finite = || values.0.iter().copied().filter(|v| v.is_finite());
    let lo = lo.unwrap_or_else(|| finite().fold(f64::INFINITY, f64::min));
    let hi = hi.unwrap_or_else(|| finite().fold(f64::NEG_INFINITY, f64::max));
    let part = |v: f64| if hi == lo { 0.5 } else { (v - lo) / (hi - lo) };
    let colors = values.0.iter().map(|&v| {
        let c = map.at(if v.is_finite() { part(v) } else { f64::NAN });
        [c.r, c.g, c.b, c.a].map(|v| f64::from(v) / 255.0)
    });
    Ok(colors.collect())
}
