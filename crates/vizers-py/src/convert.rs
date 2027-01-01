//! Arguments from Python as the core takes them.

use crate::axes::calendar;
use pyo3::buffer::PyBuffer;
use pyo3::exceptions::{PyOSError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;
use vizers::{Align, Background, Color, Colormap, Dash, Data, Error, Look, Marker, Paint, Style};

/// An error of the core as the exception that Python has for it.
pub fn wrong(e: Error) -> PyErr {
    match e {
        Error::Io(e) => PyOSError::new_err(e),
        e => PyValueError::new_err(e.to_string()),
    }
}

/// An array of `float64`, or a list of names.
pub struct Values(pub Data);

impl<'py> FromPyObject<'_, 'py> for Values {
    type Error = PyErr;

    fn extract(obj: Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        if let Ok(buffer) = PyBuffer::<f64>::get(&obj) {
            let numbers = buffer.to_vec(obj.py())?;
            // Dates say how clocks go where they are from, and in which language they are written.
            return Ok(Self(match obj.getattr_opt("_calendar")? {
                Some(found) => {
                    let (shifts, language): (_, String) = found.extract()?;
                    Data::Dates(numbers, Some(Box::new(calendar(shifts, &language)?)))
                }
                None => Data::Numbers(numbers),
            }));
        }
        obj.extract().map(|names| Self(Data::Names(names)))
    }
}

/// Numbers only.
pub struct Floats(pub Vec<f64>);

impl<'py> FromPyObject<'_, 'py> for Floats {
    type Error = PyErr;

    fn extract(obj: Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        if let Ok(buffer) = PyBuffer::<f64>::get(&obj) {
            return Ok(Self(buffer.to_vec(obj.py())?));
        }
        obj.extract().map(Self)
    }
}

/// `"C0"`, `"steelblue"`, `"#2a78d6"`, or three or four numbers from 0 to 1.
pub struct Painted(pub Paint);

impl<'py> FromPyObject<'_, 'py> for Painted {
    type Error = PyErr;

    fn extract(obj: Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        if let Ok(text) = obj.extract::<String>() {
            return Paint::parse(&text).map(Self).map_err(wrong);
        }
        let parts: Vec<f64> = obj
            .extract()
            .map_err(|_| PyTypeError::new_err("a colour is a string or a tuple of numbers"))?;
        if !matches!(parts.len(), 3 | 4) || !parts.iter().all(|p| (0.0..=1.0).contains(p)) {
            return Err(PyValueError::new_err(
                "a colour is three or four numbers from 0 to 1",
            ));
        }
        let byte = |i: usize| parts.get(i).map_or(255, |p| (p * 255.0).round() as u8);
        Ok(Self(Paint::Fixed(Color {
            r: byte(0),
            g: byte(1),
            b: byte(2),
            a: byte(3),
        })))
    }
}

/// A colour that is not a place in the cycle.
pub fn fixed(value: &Bound<'_, PyAny>) -> PyResult<Color> {
    match value.extract::<Painted>()?.0 {
        Paint::Fixed(color) => Ok(color),
        Paint::Cycle(_) => Err(PyValueError::new_err(
            "this needs a colour of its own, not one of the cycle",
        )),
    }
}

/// `"paper"` for the slide of the style, or a colour.
pub fn background(value: &Bound<'_, PyAny>) -> PyResult<Background> {
    if value.extract::<String>().is_ok_and(|b| b == "paper") {
        return Ok(Background::Paper);
    }
    fixed(value).map(Background::Color)
}

pub fn paints(value: &Bound<'_, PyAny>) -> PyResult<Vec<Paint>> {
    Ok(value
        .extract::<Vec<Painted>>()?
        .into_iter()
        .map(|p| p.0)
        .collect())
}

/// A name of a style, or a dict that changes some things of one: `{"base": "dark", "bar_width": 0.8}`.
pub fn style(value: &Bound<'_, PyAny>) -> PyResult<Style> {
    if let Ok(name) = value.extract::<String>() {
        return Style::named(&name).map_err(wrong);
    }
    let changes = value
        .cast::<PyDict>()
        .map_err(|_| PyTypeError::new_err("a style is a name or a dict"))?;
    let mut style = match changes.get_item("base")? {
        Some(base) => Style::named(&base.extract::<String>()?).map_err(wrong)?,
        None => Style::simple(),
    };
    for (key, v) in changes {
        let key: String = key.extract()?;
        match key.as_str() {
            "base" => {}
            "name" => style.name = v.extract()?,
            "paper" => style.paper = fixed(&v)?,
            "ink" => style.ink = fixed(&v)?,
            "muted" => style.muted = fixed(&v)?,
            "grid" => style.grid = if v.is_none() { None } else { Some(fixed(&v)?) },
            "axis_line" => style.axis_line = v.extract()?,
            "values" => style.values = v.extract()?,
            "colors" => {
                let simple = Look {
                    color: style.ink,
                    area: style.ink,
                    dash: Dash::Solid,
                    marker: Marker::Circle,
                    hollow: false,
                };
                style.cycle = v
                    .try_iter()?
                    .map(|c| {
                        fixed(&c?).map(|color| Look {
                            color,
                            area: color,
                            ..simple.clone()
                        })
                    })
                    .collect::<PyResult<_>>()?;
            }
            "text_size" => style.text_size = size(&v)?,
            "title_size" => style.title_size = size(&v)?,
            "line_width" => style.line_width = size(&v)?,
            "marker_size" => style.marker_size = size(&v)?,
            "halo" => style.halo = size(&v)?,
            "bar_width" => style.bar_width = size(&v)?,
            "colormap" => {
                style.colormap = Colormap::named(&v.extract::<String>()?)
                    .map_err(wrong)?
                    .name
            }
            "diverging" => {
                style.diverging = Colormap::named(&v.extract::<String>()?)
                    .map_err(wrong)?
                    .name
            }
            _ => return Err(PyValueError::new_err(format!("a style has no {key:?}"))),
        }
    }
    Ok(style)
}

pub fn size(value: &Bound<'_, PyAny>) -> PyResult<f64> {
    let size: f64 = value.extract()?;
    if size.is_finite() && size >= 0.0 {
        return Ok(size);
    }
    Err(PyValueError::new_err(
        "a size is a number that is not negative",
    ))
}

pub fn dash(value: &Bound<'_, PyAny>) -> PyResult<Dash> {
    match value.extract::<String>() {
        Ok(text) => Dash::parse(&text).map_err(wrong),
        Err(_) => value.extract().map(Dash::Custom),
    }
}

pub fn align(text: &str) -> PyResult<Align> {
    match text {
        "left" | "top" => Ok(Align::Left),
        "center" => Ok(Align::Center),
        "right" | "bottom" => Ok(Align::Right),
        _ => Err(PyValueError::new_err(format!(
            "{text:?} is not a place: take 'left', 'center' or 'right'"
        ))),
    }
}
