//! Charts in space.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use vizers::{
    Artist, Bars3, Camera, Color, Faces, Light, LightBlend, LightSource, Line, Matrix, Paint,
    Pivot, Scatter, Sheet, Sides, Stand, Strands, Surface, Wires,
};

use crate::artists::drop_ref;
use crate::convert::{Floats, Painted, Values, dash, fixed, paints, size, wrong};
use crate::triangles::Triangles;
use crate::{Figure, added};

/// How many rows or columns each step takes; nothing for the step that the core finds.
type Steps = [Option<usize>; 2];

/// Steps for the most rows and columns that there may be, where that is said.
fn most(sheet: &Sheet, steps: Steps, value: &Bound<'_, PyAny>) -> PyResult<Steps> {
    let most: Steps = value.extract()?;
    let found = sheet.steps(most[0].unwrap_or(0), most[1].unwrap_or(0));
    Ok([0, 1].map(|i| most[i].and(found[i]).or(steps[i])))
}

/// Whether there is light, or the degrees around and above that it comes from.
fn light(value: &Bound<'_, PyAny>) -> PyResult<Light> {
    if let Ok(on) = value.extract::<bool>() {
        return Ok(Light::from(on));
    }
    let (azimuth, altitude) = value.extract()?;
    Ok(LightSource { azimuth, altitude }.light())
}

/// Points, three numbers each, in rows of these lengths.
fn rows(points: &[f64], sizes: &[usize]) -> PyResult<Vec<Vec<[f64; 3]>>> {
    let mut points = points.as_chunks::<3>().0.iter().copied();
    let rows: Vec<Vec<[f64; 3]>> = (sizes.iter())
        .map(|n| points.by_ref().take(*n).collect())
        .collect();
    match rows.iter().zip(sizes).all(|(row, n)| row.len() == *n) && points.next().is_none() {
        true => Ok(rows),
        false => Err(PyValueError::new_err("the points are rows of x, y and z")),
    }
}

/// Colours that do not follow the style.
fn fixed_colors(value: &Bound<'_, PyAny>) -> PyResult<Vec<Color>> {
    let all = paints(value)?.into_iter().map(|p| match p {
        Paint::Fixed(color) => Ok(color),
        Paint::Cycle(_) => Err(PyValueError::new_err(
            "these colours are fixed ones, not those of the style",
        )),
    });
    all.collect()
}

/// A colour that nobody sees.
fn fixed_none() -> Color {
    Color::hex(0).fade(0.0)
}

fn faces(a: &mut Faces, key: &str, value: &Bound<'_, PyAny>) -> PyResult<bool> {
    match key {
        "color" => a.colors = vec![value.extract::<Painted>()?.0],
        "colors" => drop_ref(a.set_colors(paints(value)?).map_err(wrong)?),
        "edge" => {
            let edge = fixed(value)?;
            a.edges = vec![edge];
        }
        // Those of one thing of many.
        "color_at" => {
            let (i, color): (usize, Painted) = value.extract()?;
            let (n, rest) = (a.things(), Paint::Cycle(a.common.series));
            crate::stats::set_one(&mut a.colors, n, rest, i, color.0)?;
        }
        "edge_at" => {
            let (i, color): (usize, Bound<'_, PyAny>) = value.extract()?;
            let n = a.things();
            crate::stats::set_one(&mut a.edges, n, fixed_none(), i, fixed(&color)?)?;
        }
        "edges" => drop_ref(a.set_edges(fixed_colors(value)?).map_err(wrong)?),
        "edge_width" => a.edge_width = size(value)?,
        "light" => a.light = light(value)?,
        "numbers" => drop_ref(a.set_numbers(value.extract::<Floats>()?.0).map_err(wrong)?),
        "points" => {
            let (points, sizes): (Floats, Vec<usize>) = value.extract()?;
            drop_ref(a.set_faces(rows(&points.0, &sizes)?).map_err(wrong)?);
        }
        _ => return Ok(false),
    }
    Ok(true)
}

fn strands(a: &mut Strands, key: &str, value: &Bound<'_, PyAny>) -> PyResult<bool> {
    match key {
        "color" => a.colors = vec![value.extract::<Painted>()?.0],
        "colors" => drop_ref(a.set_colors(paints(value)?).map_err(wrong)?),
        "width" => {
            let widths = match value.extract::<Floats>() {
                Ok(widths) => widths.0,
                Err(_) => vec![size(value)?],
            };
            drop_ref(a.set_widths(widths).map_err(wrong)?);
        }
        "dash" => {
            // One for all, or for one line after the other.
            a.dashes = match dash(value) {
                Ok(one) => vec![one],
                Err(wrong) => match value.extract::<Vec<Bound<'_, PyAny>>>() {
                    Ok(each) => each.iter().map(dash).collect::<PyResult<_>>()?,
                    Err(_) => return Err(wrong),
                },
            };
        }
        "head" => a.head = Some(value.extract()?),
        "cap" => a.cap = size(value)?,
        "tips" => a.tips = value.extract()?,
        "cap_width" => a.cap_width = Some(size(value)?),
        "numbers" => drop_ref(a.set_numbers(value.extract::<Floats>()?.0).map_err(wrong)?),
        "points" => {
            let (points, sizes): (Floats, Vec<usize>) = value.extract()?;
            drop_ref(a.set_lines(rows(&points.0, &sizes)?).map_err(wrong)?);
        }
        _ => return Ok(false),
    }
    Ok(true)
}

pub fn bodies(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    if let Some(a) = artist.get_mut::<Surface>() {
        match key {
            "color" => a.color = Some(value.extract::<Painted>()?.0),
            "edge" => a.edge = Some(fixed(value)?),
            "edge_width" => a.edge_width = size(value)?,
            "light" => a.light = light(value)?,
            "steps" => a.steps = value.extract::<Steps>()?,
            "most" => a.steps = most(&a.sheet, a.steps, value)?,
            "cells" => {
                let (columns, colors): (usize, Bound<'_, PyAny>) = value.extract()?;
                drop_ref(
                    a.set_cells(columns, fixed_colors(&colors)?)
                        .map_err(wrong)?,
                );
            }
            _ => return Ok(false),
        }
    } else if let Some(a) = artist.get_mut::<Faces>() {
        return faces(a, key, value);
    } else if let Some(a) = artist.get_mut::<Strands>() {
        return strands(a, key, value);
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
            "light" => a.light = light(value)?,
            _ => return Ok(false),
        }
    } else if let (Some(a), "fading") = (artist.get_mut::<Scatter>(), key) {
        a.fading = value.extract()?;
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

    /// How far the camera is tilted, in degrees, and how large the box is.
    fn tilt(&mut self, ax: usize, roll: Option<f64>, zoom: Option<f64>) -> PyResult<(f64, f64)> {
        let camera = self.axes(ax)?.camera();
        camera.roll = roll.unwrap_or(camera.roll);
        camera.zoom = zoom.unwrap_or(camera.zoom);
        Ok((camera.roll, camera.zoom))
    }

    fn equal_box(&mut self, ax: usize, which: [bool; 3]) -> PyResult<()> {
        self.axes(ax)?;
        self.0.set_equal_axes(ax, which).map_err(wrong)?;
        Ok(())
    }

    fn line3(&mut self, ax: usize, x: Values, y: Values, z: Values) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.plot3(x.0, y.0, z.0).map_err(wrong)?;
        Ok(added(ax))
    }

    fn data3(&mut self, ax: usize, artist: usize) -> PyResult<(Vec<f64>, Vec<f64>, Vec<f64>)> {
        let line = self.axes(ax)?.artist::<Line>(artist);
        let line = line.ok_or_else(|| PyValueError::new_err("this is no line"))?;
        let z = line.z.clone().unwrap_or_else(|| vec![0.0; line.x.len()]);
        Ok((line.x.clone(), line.y.clone(), z))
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

    fn faces3(&mut self, ax: usize, points: Floats, sizes: Vec<usize>) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.add_faces(rows(&points.0, &sizes)?).map_err(wrong)?;
        Ok(added(ax))
    }

    /// Lines or polygons on a flat chart, which have a third number too.
    fn flat_rows(
        &mut self,
        ax: usize,
        points: Floats,
        sizes: Vec<usize>,
        closed: bool,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        let all = rows(&points.0, &sizes)?.into_iter();
        let all = all.map(|row| row.into_iter().map(|[x, y, _]| [x, y]).collect());
        if closed {
            ax.add_polygons(all.collect());
        } else {
            ax.add_flat_lines(all.collect());
        }
        Ok(added(ax))
    }

    fn lines3(&mut self, ax: usize, points: Floats, sizes: Vec<usize>) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.add_lines(rows(&points.0, &sizes)?).map_err(wrong)?;
        Ok(added(ax))
    }

    /// The points of faces or lines, with how many each has.
    fn points3(&mut self, ax: usize, artist: usize) -> PyResult<(Vec<f64>, Vec<usize>)> {
        let ax = self.axes(ax)?;
        let all = if let Some(a) = ax.artist::<Faces>(artist) {
            a.faces()
        } else if let Some(a) = ax.artist::<Strands>(artist) {
            a.lines()
        } else {
            return Err(PyValueError::new_err(
                "these are no lines or faces in space",
            ));
        };
        let points = all.iter().flatten().flatten().copied().collect();
        Ok((points, all.iter().map(Vec::len).collect()))
    }

    fn trisurf(&mut self, ax: usize, triangles: &Triangles, z: Floats) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.plot_trisurf(&triangles.0, &z.0).map_err(wrong)?;
        Ok(added(ax))
    }

    fn voxels(
        &mut self,
        ax: usize,
        filled: Vec<bool>,
        shape: [usize; 3],
        corners: Option<[Floats; 3]>,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        let corners = corners.map(|c| c.map(|c| c.0));
        ax.voxels(&filled, shape, corners).map_err(wrong)?;
        Ok(added(ax))
    }

    /// Flat bars: their places, heights and planes, the axis across which they stand, widths and bottoms.
    #[allow(clippy::too_many_arguments)]
    fn bars_standing(
        &mut self,
        ax: usize,
        places: Values,
        heights: Values,
        at: Values,
        axis: usize,
        width: Floats,
        bottom: Floats,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.bar_across(places.0, heights.0, at.0, axis, &width.0, &bottom.0)
            .map_err(wrong)?;
        Ok(added(ax))
    }

    fn between3(
        &mut self,
        ax: usize,
        first: [Floats; 3],
        second: [Floats; 3],
        shown: Vec<bool>,
        mode: &str,
    ) -> PyResult<usize> {
        let sides = match mode {
            "auto" => Sides::Auto,
            "quad" => Sides::Pieces,
            "polygon" => Sides::One,
            _ => {
                return Err(PyValueError::new_err("mode is 'auto', 'quad' or 'polygon'"));
            }
        };
        let ax = self.axes(ax)?;
        let [first, second] = [first, second].map(|line| line.map(|row| row.0));
        ax.fill_between3(first, second, &shown, sides)
            .map_err(wrong)?;
        Ok(added(ax))
    }

    /// Arrows from `at` along `along`, this many times as long, or all this long.
    fn arrows3(
        &mut self,
        ax: usize,
        at: [Floats; 3],
        along: [Floats; 3],
        length: f64,
        pivot: &str,
        even: bool,
    ) -> PyResult<usize> {
        let pivot = match pivot {
            "tail" => Pivot::Tail,
            "middle" | "mid" => Pivot::Middle,
            "tip" => Pivot::Tip,
            _ => {
                return Err(PyValueError::new_err("pivot is 'tail', 'middle' or 'tip'"));
            }
        };
        let ax = self.axes(ax)?;
        let [at, along] = [at, along].map(|rows| rows.map(|row| row.0));
        ax.quiver3(at, along, length, pivot, even).map_err(wrong)?;
        Ok(added(ax))
    }

    /// The bars of errors along one axis.
    fn errors3(
        &mut self,
        ax: usize,
        points: Floats,
        axis: usize,
        down: Floats,
        up: Floats,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        let points = points.0.as_chunks::<3>().0;
        ax.errors3(points, axis.min(2), &down.0, &up.0)
            .map_err(wrong)?;
        Ok(added(ax))
    }

    fn stems3(
        &mut self,
        ax: usize,
        x: Values,
        y: Values,
        z: Values,
        axis: usize,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.stem3(x.0, y.0, z.0, axis).map_err(wrong)?;
        Ok(added(ax))
    }

    /// Contours across an axis, all of them at `stand.1` if that is given, and as ribbons if the last is true.
    #[allow(clippy::too_many_arguments)]
    fn contours3(
        &mut self,
        ax: usize,
        x: Floats,
        y: Floats,
        rows: usize,
        cols: usize,
        z: Floats,
        filled: bool,
        stand: (usize, Option<f64>, bool),
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        let z = Matrix::new(rows, cols, z.0).map_err(wrong)?;
        ax.contour3(&x.0, &y.0, z, filled, standing(stand))
            .map_err(wrong)?;
        Ok(added(ax))
    }

    fn tricontours3(
        &mut self,
        ax: usize,
        triangles: &Triangles,
        z: Floats,
        filled: bool,
        stand: (usize, Option<f64>, bool),
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.tricontour3(triangles.0.clone(), z.0, filled, standing(stand))
            .map_err(wrong)?;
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

fn standing((axis, offset, ribbons): (usize, Option<f64>, bool)) -> Stand {
    Stand {
        axis: axis.min(2),
        offset,
        ribbons,
    }
}

/// The light on heights of a lamp at these degrees from the north and above the ground.
#[pyfunction]
#[allow(clippy::too_many_arguments)]
fn hillshade(
    lamp: (f64, f64),
    heights: Floats,
    rows: usize,
    cols: usize,
    exaggeration: f64,
    steps: (f64, f64),
    contrast: f64,
) -> PyResult<Vec<f64>> {
    let (azimuth, altitude) = lamp;
    let heights = Matrix::new(rows, cols, heights.0).map_err(wrong)?;
    LightSource { azimuth, altitude }
        .hillshade(&heights, exaggeration, steps, contrast)
        .map_err(wrong)
}

/// East, north and up on the way to a lamp.
#[pyfunction]
fn lamp_direction(lamp: (f64, f64)) -> [f64; 3] {
    let (azimuth, altitude) = lamp;
    LightSource { azimuth, altitude }.direction()
}

/// The same for the ways that surfaces face, three numbers each.
#[pyfunction]
fn shade_normals(lamp: (f64, f64), normals: Floats, contrast: f64) -> Vec<f64> {
    let (azimuth, altitude) = lamp;
    LightSource { azimuth, altitude }.shade(normals.0.as_chunks::<3>().0, contrast)
}

/// Rows of red, green and blue with light on them. `ends` are the values and the saturations in the dark and in the light.
#[pyfunction]
fn blend_light(
    colors: Floats,
    light: Floats,
    how: &str,
    ends: ((f64, f64), (f64, f64)),
) -> PyResult<Vec<f64>> {
    let (values, saturations) = ends;
    let blend = match how {
        "hsv" => LightBlend::Hsv {
            values,
            saturations,
        },
        "soft" => LightBlend::Soft,
        "overlay" => LightBlend::Overlay,
        _ => {
            return Err(PyValueError::new_err(
                "blend_mode is 'hsv', 'soft' or 'overlay', or a function",
            ));
        }
    };
    let rows = colors.0.as_chunks::<3>().0;
    if rows.len() != light.0.len() {
        return Err(PyValueError::new_err(
            "the colours and the heights are of different shapes",
        ));
    }
    let lit = rows.iter().zip(light.0).map(|(c, l)| blend.apply(*c, l));
    Ok(lit.flatten().collect())
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(hillshade, m)?)?;
    m.add_function(wrap_pyfunction!(lamp_direction, m)?)?;
    m.add_function(wrap_pyfunction!(shade_normals, m)?)?;
    m.add_function(wrap_pyfunction!(blend_light, m)?)?;
    Ok(())
}
