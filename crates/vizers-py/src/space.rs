//! Charts in space.

use pyo3::prelude::*;
use vizers::{Artist, Bars3, Camera, Color, Line, Sheet, Surface, Wires};

use crate::artists::drop_ref;
use crate::convert::{Floats, Painted, Values, fixed, paints, size, wrong};
use crate::fields::colormap;
use crate::{Figure, added};

/// How many rows or columns each step takes; nothing for the step that the core finds.
type Steps = [Option<usize>; 2];

/// Steps for the most rows and columns that there may be, where that is said.
fn most(sheet: &Sheet, steps: Steps, value: &Bound<'_, PyAny>) -> PyResult<Steps> {
    let most: Steps = value.extract()?;
    let found = sheet.steps(most[0].unwrap_or(0), most[1].unwrap_or(0));
    Ok([0, 1].map(|i| most[i].and(found[i]).or(steps[i])))
}

pub fn bodies(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    if let Some(a) = artist.get_mut::<Surface>() {
        match key {
            "color" => a.color = Some(value.extract::<Painted>()?.0),
            "map" => a.map = Some(colormap(value)?),
            "range" => a.range = value.extract()?,
            "edge" => a.edge = Some(fixed(value)?),
            "edge_width" => a.edge_width = size(value)?,
            "shade" => a.shade = value.extract()?,
            "steps" => a.steps = value.extract::<Steps>()?,
            "most" => a.steps = most(&a.sheet, a.steps, value)?,
            _ => return Ok(false),
        }
    } else if let Some(a) = artist.get_mut::<Wires>() {
        match key {
            "color" => a.color = Some(value.extract::<Painted>()?.0),
            "width" => a.width = Some(size(value)?),
            "steps" => a.steps = value.extract::<Steps>()?,
            "most" => a.steps = most(&a.sheet, a.steps, value)?,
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
        a.set_data3(x.0, y.0, z.0).map_err(wrong)?;
    } else {
        return Ok(false);
    }
    Ok(true)
}

#[pymethods]
impl Figure {
    /// Turns the camera of a chart, which becomes a 3D one.
    fn view(&mut self, ax: usize, elevation: f64, azimuth: f64) -> PyResult<()> {
        self.axes(ax)?
            .view_init(elevation, azimuth)
            .map_err(wrong)?;
        Ok(())
    }

    /// The degrees of the camera over the floor and around it.
    fn angles(&mut self, ax: usize) -> PyResult<(f64, f64)> {
        let camera = self.axes(ax)?.camera();
        Ok((camera.elevation, camera.azimuth))
    }

    /// How far the camera is, in sizes of the data. Infinity is without perspective.
    fn view_from(&mut self, ax: usize, distance: f64) -> PyResult<()> {
        self.axes(ax)?.camera().distance = distance;
        Ok(())
    }

    /// The sides of the box; `None` is as it was at first.
    fn box_sides(&mut self, ax: usize, sides: Option<[f64; 3]>) -> PyResult<()> {
        let sides = sides.unwrap_or(Camera::default().sides);
        self.axes(ax)?.set_box_aspect(sides).map_err(wrong)?;
        Ok(())
    }

    fn equal_box(&mut self, ax: usize) -> PyResult<()> {
        self.axes(ax)?;
        self.0.set_equal_box(ax).map_err(wrong)?;
        Ok(())
    }

    fn line3(&mut self, ax: usize, x: Values, y: Values, z: Values) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.plot3(x.0, y.0, z.0).map_err(wrong)?;
        Ok(added(ax))
    }

    fn scatter3(&mut self, ax: usize, x: Values, y: Values, z: Values) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.scatter3(x.0, y.0, z.0).map_err(wrong)?;
        Ok(added(ax))
    }

    fn surface(
        &mut self,
        ax: usize,
        x: Floats,
        y: Floats,
        z: Floats,
        columns: usize,
        wires: bool,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        if wires {
            ax.plot_wireframe(x.0, y.0, z.0, columns).map_err(wrong)?;
        } else {
            ax.plot_surface(x.0, y.0, z.0, columns).map_err(wrong)?;
        }
        Ok(added(ax))
    }

    fn bars3(
        &mut self,
        ax: usize,
        corner: (Values, Values, Values),
        sizes: [Floats; 3],
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        let (x, y, z) = corner;
        ax.bar3d(x.0, y.0, z.0, sizes.map(|s| s.0)).map_err(wrong)?;
        Ok(added(ax))
    }
}

/// Numbers as the colours of a map, each as red, green, blue and alpha from 0 to 1.
#[pyfunction]
pub fn mapped(
    values: Floats,
    map: &Bound<'_, PyAny>,
    lo: Option<f64>,
    hi: Option<f64>,
) -> PyResult<Vec<[f64; 4]>> {
    let colors = colormap(map)?.colors_of(&values.0, lo, hi);
    let parts = |c: Color| [c.r, c.g, c.b, c.a].map(|v| f64::from(v) / 255.0);
    Ok(colors.into_iter().map(parts).collect())
}
