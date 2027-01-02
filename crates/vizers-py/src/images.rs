//! Pictures as numbers: reading, writing, and putting them on the page.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyBytes;
use vizers::{About, Color, Colormap, FileFormat, Image, Matrix, Pixels, Style};

use crate::Figure;
use crate::convert::{Floats, wrong};
use crate::fields::{colormap, norm};
use crate::settings::Settings;

/// Rows, columns, numbers of a pixel, all numbers, and then a map and a norm for those that are no colours.
type Data<'py> = (
    usize,
    usize,
    usize,
    Floats,
    Option<Bound<'py, PyAny>>,
    Bound<'py, PyAny>,
    bool,
);

/// One number for each pixel becomes a colour, and three or four from 0 to 255 are one. `down` puts the first row on top.
fn picture((rows, cols, parts, data, map, by, down): Data<'_>, style: &Style) -> PyResult<Image> {
    let image = if parts == 1 {
        let map = match map {
            Some(map) => colormap(&map)?,
            None => Colormap::named(&style.colormap).map_err(wrong)?,
        };
        let fitted = norm(&by)?.fit(data.0.iter().copied()).map_err(wrong)?;
        let numbers = Matrix::new(rows, cols, data.0).map_err(wrong)?;
        Image::of_numbers(&numbers, &map, &fitted)
    } else {
        let byte = |v: &f64| v.round().clamp(0.0, 255.0) as u8;
        let pixel = |p: &[f64]| {
            [
                byte(&p[0]),
                byte(&p[1]),
                byte(&p[2]),
                p.get(3).map_or(255, byte),
            ]
        };
        if !(3..=4).contains(&parts) || data.0.len() != rows * cols * parts {
            return Err(PyValueError::new_err(
                "a picture has one, three or four numbers for each pixel",
            ));
        }
        Image {
            width: cols as u32,
            height: rows as u32,
            pixels: data.0.chunks(parts).flat_map(pixel).collect(),
        }
    };
    Ok(if down { image } else { image.upside_down() })
}

/// Rows, columns, numbers of a pixel, and all of them as bytes, two for each if it is fine, and whether it was a PNG.
#[pyfunction]
fn read_image<'py>(
    py: Python<'py>,
    file: &[u8],
) -> PyResult<(usize, usize, usize, Bound<'py, PyBytes>, bool, bool)> {
    let read = Pixels::read(file).map_err(wrong)?;
    let bytes: Vec<u8> = if read.fine {
        read.values.iter().flat_map(|v| v.to_ne_bytes()).collect()
    } else {
        read.values.iter().map(|v| *v as u8).collect()
    };
    let bytes = PyBytes::new(py, &bytes);
    Ok((
        read.height,
        read.width,
        read.channels,
        bytes,
        read.fine,
        read.png,
    ))
}

#[pyfunction]
fn write_image<'py>(
    py: Python<'py>,
    data: Data<'py>,
    settings: PyRef<'py, Settings>,
    format: &str,
    dpi: f64,
    info: Vec<(String, String)>,
    quality: Option<u8>,
) -> PyResult<Bound<'py, PyBytes>> {
    let image = picture(data, &settings.0.style)?;
    let format = FileFormat::named(format).map_err(wrong)?;
    let about = About { quality, info };
    let bytes = image
        .to_bytes(format, dpi, Color::hex(0xffffff), &about)
        .map_err(wrong)?;
    Ok(PyBytes::new(py, &bytes))
}

#[pymethods]
impl Figure {
    /// Puts a picture behind the charts, so many pixels from the left and from the bottom.
    fn figimage(
        &mut self,
        data: Data<'_>,
        at: (f64, f64),
        alpha: f64,
        resize: bool,
        over: bool,
    ) -> PyResult<usize> {
        let image = picture(data, &self.0.style)?;
        if resize {
            self.0.fit(&image);
        }
        let picture = self.0.figimage(image, at.0, at.1);
        (picture.alpha, picture.over) = (alpha, over);
        Ok(self.0.pictures.len() - 1)
    }

    fn set_picture_alpha(&mut self, index: usize, alpha: f64) -> PyResult<()> {
        let picture = self.0.pictures.get_mut(index);
        picture
            .ok_or_else(|| PyValueError::new_err("there is no such picture"))?
            .alpha = alpha;
        Ok(())
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(read_image, m)?)?;
    m.add_function(wrap_pyfunction!(write_image, m)?)?;
    Ok(())
}
