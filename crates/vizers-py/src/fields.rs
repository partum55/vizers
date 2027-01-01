//! Matrices as colours, contours and arrows, and how numbers become colours.

use pyo3::exceptions::{PyIndexError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use vizers::{
    Arrows, Artist, Barbs, Blend, Color, ColorBar, Colormap, Contours, Heat, Hexes, Length, Levels,
    LineLabels, Matrix, Norm, Paint, Pivot, Scatter, Shaded, Spread,
};

use crate::Figure;
use crate::added;
use crate::convert::{Floats, Painted, Values, dash, fixed, paints, size, wrong};

/// The artist as one that draws numbers as colours, if its kind is in this list.
fn shaded<'a>(artist: &'a mut (dyn Artist + 'static)) -> Option<&'a mut dyn Shaded> {
    macro_rules! first {
        ($($kind:ty),*) => {$(
            if artist.get::<$kind>().is_some() {
                return artist.get_mut::<$kind>().map(|a| a as _);
            }
        )*};
    }
    first!(Heat, Contours, Arrows, Scatter, Hexes, Barbs);
    None
}

/// A name, or a name, all colours, and those for values under, over and missing.
fn colormap(value: &Bound<'_, PyAny>) -> PyResult<Colormap> {
    if let Ok(name) = value.extract::<String>() {
        return Colormap::named(&name).map_err(wrong);
    }
    type Parts<'py> = (
        String,
        Vec<Bound<'py, PyAny>>,
        [Option<Bound<'py, PyAny>>; 3],
    );
    let (name, colors, beyond): Parts = value.extract()?;
    let colors = colors.iter().map(fixed).collect::<PyResult<Vec<_>>>()?;
    let [under, over, bad] = beyond.map(|c| c.map(|c| fixed(&c)).transpose());
    let mut map = Colormap::listed(&name, colors).map_err(wrong)?;
    (map.under, map.over) = (under?, over?);
    if let Some(bad) = bad? {
        map.bad = bad;
    }
    Ok(map)
}

/// A kind with its numbers, the limits, and whether values are kept inside them.
fn norm(value: &Bound<'_, PyAny>) -> PyResult<Norm> {
    let (kind, numbers, min, max, clip): (String, Vec<f64>, Option<f64>, Option<f64>, bool) =
        value.extract()?;
    let scale = match (kind.as_str(), numbers.as_slice()) {
        ("linear", []) => Spread::Linear,
        ("log", []) => Spread::Log,
        ("symlog", &[threshold, linear]) => Spread::SymLog { threshold, linear },
        ("power", &[gamma]) => Spread::Power(gamma),
        ("two slopes", &[center]) => Spread::TwoSlope { center },
        ("centered", &[center]) => Spread::Centered { center },
        ("bands", _) => Spread::Bands(numbers),
        _ => return Err(PyValueError::new_err(format!("there is no norm {kind:?}"))),
    };
    Ok(Norm {
        spread: scale,
        min,
        max,
        clip,
    })
}

/// Sets one thing of an artist that draws numbers as colours.
pub fn shades(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = shaded(artist) else {
        return Ok(false);
    };
    match key {
        "map" => a.shades_mut().map = Some(colormap(value)?),
        "norm" => a.set_norm(norm(value)?).map_err(wrong)?,
        "bar" => {
            type Parts = (
                String,
                Option<Floats>,
                Option<Vec<String>>,
                f64,
                Option<(bool, bool)>,
            );
            let (label, ticks, names, length, pointed): Parts = value.extract()?;
            a.shades_mut().bar = Some(ColorBar {
                label,
                ticks: ticks.map(|t| t.0),
                names,
                length,
                pointed,
            });
        }
        _ => return Ok(false),
    }
    Ok(true)
}

pub fn heat(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<Heat>() else {
        return Ok(false);
    };
    match key {
        "blend" => {
            a.blend = match value.extract::<String>()?.as_str() {
                "nearest" => Blend::None,
                "bilinear" => Blend::Linear,
                "bicubic" => Blend::Cubic,
                other => {
                    let message =
                        format!("{other:?} is not one of 'nearest', 'bilinear' and 'bicubic'");
                    return Err(PyValueError::new_err(message));
                }
            }
        }
        "edge" => a.edge = Some((fixed(value)?, a.edge.map_or(1.0, |e| e.1))).filter(|e| e.0.a > 0),
        "edge_width" => {
            let width = size(value)?;
            if let Some(edge) = &mut a.edge {
                edge.1 = width;
            }
        }
        "values" => a.values = Some(value.extract()?),
        "data" => {
            let (rows, cols, z): (usize, usize, Floats) = value.extract()?;
            a.set_data(Matrix::new(rows, cols, z.0).map_err(wrong)?)
                .map_err(wrong)?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

pub fn contours(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<Contours>() else {
        return Ok(false);
    };
    match key {
        "levels" => {
            let levels = match value.extract::<usize>() {
                Ok(count) => Levels::About(count),
                Err(_) => Levels::At(value.extract::<Floats>()?.0),
            };
            a.set_levels(levels).map_err(wrong)?;
        }
        "beyond" => {
            let (below, above) = value.extract()?;
            a.set_beyond(below, above).map_err(wrong)?;
        }
        "color" => a.colors = vec![value.extract::<Painted>()?.0],
        "colors" => a.colors = paints(value)?,
        "widths" => a.widths = value.extract::<Floats>()?.0,
        "dash" => a.dash = Some(dash(value)?),
        "line_labels" => {
            let (size, levels, words): (Option<f64>, Vec<f64>, Vec<String>) = value.extract()?;
            a.labels = Some(LineLabels {
                size,
                levels,
                words,
            });
        }
        _ => return Ok(false),
    }
    Ok(true)
}

pub fn arrows(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<Arrows>() else {
        return Ok(false);
    };
    match key {
        "color" => a.color = Some(value.extract::<Painted>()?.0),
        "numbers" => {
            a.set_numbers(value.extract::<Floats>()?.0).map_err(wrong)?;
        }
        "arrows" => {
            let (u, v): (Floats, Floats) = value.extract()?;
            a.set_arrows(u.0, v.0).map_err(wrong)?;
        }
        "along_axes" => a.along_axes = value.extract()?,
        "width" => a.width = Some(size(value)?),
        "length" => {
            let (unit, scale): (String, f64) = value.extract()?;
            if !(scale.is_finite() && scale > 0.0) {
                return Err(PyValueError::new_err("the scale is a number over zero"));
            }
            a.length = match unit.as_str() {
                "xy" => Length::PerUnit(scale),
                "width" => Length::PerWidth(scale),
                "height" => Length::PerHeight(scale),
                "inches" => Length::PerInch(scale),
                _ => {
                    let message =
                        format!("{unit:?} is not one of 'width', 'height', 'inches' and 'xy'");
                    return Err(PyValueError::new_err(message));
                }
            };
        }
        "pivot" => {
            a.pivot = match value.extract::<String>()?.as_str() {
                "tail" => Pivot::Tail,
                "mid" | "middle" => Pivot::Middle,
                "tip" => Pivot::Tip,
                other => {
                    return Err(PyValueError::new_err(format!(
                        "{other:?} is not one of 'tail', 'mid' and 'tip'"
                    )));
                }
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

#[pymethods]
impl Figure {
    /// A matrix as a picture. `extent` is left, right, bottom and top, and `down` puts the first row on top.
    #[allow(clippy::too_many_arguments)]
    fn image(
        &mut self,
        ax: usize,
        rows: usize,
        cols: usize,
        z: Floats,
        extent: Option<[f64; 4]>,
        down: bool,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        let z = Matrix::new(rows, cols, z.0).map_err(wrong)?;
        ax.imshow_in(z, None, extent, down).map_err(wrong)?;
        Ok(ax.artists.len() - 1)
    }

    /// Red, green, blue and alpha of each cell, from 0 to 255.
    #[allow(clippy::too_many_arguments)]
    fn image_colors(
        &mut self,
        ax: usize,
        rows: usize,
        cols: usize,
        rgba: Floats,
        extent: Option<[f64; 4]>,
        down: bool,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        let byte = |v: f64| v.round().clamp(0.0, 255.0) as u8;
        let (colors, _) = rgba.0.as_chunks::<4>();
        let color = |c: &[f64; 4]| {
            let [r, g, b, a] = c.map(byte);
            Color { r, g, b, a }
        };
        let colors: Vec<Color> = colors.iter().map(color).collect();
        let z = Matrix::new(rows, cols, vec![0.0; colors.len()]).map_err(wrong)?;
        ax.imshow_in(z, Some(colors), extent, down).map_err(wrong)?;
        Ok(ax.artists.len() - 1)
    }

    fn mesh(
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
        ax.pcolormesh(&x.0, &y.0, z).map_err(wrong)?;
        Ok(ax.artists.len() - 1)
    }

    #[allow(clippy::too_many_arguments)]
    fn contours(
        &mut self,
        ax: usize,
        x: Floats,
        y: Floats,
        rows: usize,
        cols: usize,
        z: Floats,
        filled: bool,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        let z = Matrix::new(rows, cols, z.0).map_err(wrong)?;
        if filled {
            ax.contourf(&x.0, &y.0, z).map_err(wrong)?;
        } else {
            ax.contour(&x.0, &y.0, z).map_err(wrong)?;
        }
        Ok(ax.artists.len() - 1)
    }

    fn arrows(
        &mut self,
        ax: usize,
        x: Values,
        y: Values,
        u: Floats,
        v: Floats,
        own_color: bool,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.quiver(x.0, y.0, u.0, v.0).map_err(wrong)?;
        Ok(added(ax, own_color))
    }

    /// The limits of the norm of an artist, for the data that it has.
    fn color_limits(&mut self, ax: usize, artist: usize) -> PyResult<(f64, f64)> {
        let artist = self.axes(ax)?.artists.get_mut(artist);
        let shaded = artist.and_then(|a| shaded(&mut **a));
        let fitted = shaded.map(|a| a.shades().fitted().clone());
        fitted
            .map(|n| (n.min(), n.max()))
            .ok_or_else(|| PyTypeError::new_err("this does not draw numbers as colours"))
    }

    fn contour_levels(&mut self, ax: usize, artist: usize) -> PyResult<Vec<f64>> {
        self.axes(ax)?
            .artist::<Contours>(artist)
            .map(|c| c.levels().to_vec())
            .ok_or_else(|| PyIndexError::new_err("these are no contours"))
    }
}

/// All colours of a built-in map, as red, green, blue and alpha from 0 to 255.
#[pyfunction]
fn map_colors(name: &str) -> PyResult<Vec<[u8; 4]>> {
    let map = Colormap::named(name).map_err(wrong)?;
    Ok(map.stops.iter().map(|c| [c.r, c.g, c.b, c.a]).collect())
}

/// One colour in the same form.
#[pyfunction]
fn color_parts(color: Painted) -> PyResult<[u8; 4]> {
    match color.0 {
        Paint::Fixed(c) => Ok([c.r, c.g, c.b, c.a]),
        Paint::Cycle(_) => Err(PyValueError::new_err(
            "a colour map has colours of its own, not those of a style",
        )),
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("COLORMAPS", Colormap::names())?;
    m.add_function(wrap_pyfunction!(map_colors, m)?)?;
    m.add_function(wrap_pyfunction!(color_parts, m)?)?;
    Ok(())
}
