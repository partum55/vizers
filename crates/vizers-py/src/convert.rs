//! Arguments from Python as the core takes them.

use crate::axes::calendar;
use pyo3::buffer::PyBuffer;
use std::cell::RefCell;
use std::ffi::CString;
use std::path::PathBuf;

use pyo3::exceptions::{
    PyNotImplementedError, PyOSError, PyTypeError, PyUserWarning, PyValueError,
};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyMapping, PyTuple};
use vizers::{Align, Background, Color, Dash, Data, Error, Paint, Settings, Style, Value};

/// An error of the core as the exception that Python has for it.
pub fn wrong(e: Error) -> PyErr {
    match e {
        Error::Io(e) => PyOSError::new_err(e),
        Error::Lacking(words) => PyNotImplementedError::new_err(words),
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
        // One with its own alpha: `("green", 0.3)`.
        if obj.cast::<PyTuple>().is_ok_and(|t| t.len() == 2) {
            let made = obj.py().import("vizers.colors")?.getattr("to_rgba")?;
            return made.call1((obj,))?.extract();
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

thread_local! {
    /// The colours of the figure that is changed, for [`fixed`].
    static CYCLE: RefCell<Vec<Color>> = const { RefCell::new(Vec::new()) };
}

/// Does something with a figure of this style, where `"C0"` can be told as a colour.
pub fn in_style<T>(style: &Style, change: impl FnOnce() -> T) -> T {
    let cycle = style.cycle.iter().map(|look| look.color).collect();
    let before = CYCLE.replace(cycle);
    let done = change();
    CYCLE.set(before);
    done
}

/// A colour that does not change with the style. A place in the cycle is the colour that is there now.
pub fn fixed(value: &Bound<'_, PyAny>) -> PyResult<Color> {
    match value.extract::<Painted>()?.0 {
        Paint::Fixed(color) => Ok(color),
        Paint::Cycle(i) => CYCLE.with_borrow(|cycle| match cycle.len() {
            0 => Err(PyValueError::new_err(
                "this needs a colour of its own, not one of the cycle",
            )),
            n => Ok(cycle[i % n]),
        }),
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

/// What a setting is set to. A `cycler` is a cycle.
pub struct Setting(pub Value);

impl<'py> FromPyObject<'_, 'py> for Setting {
    type Error = PyErr;

    fn extract(obj: Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        let wrong = || PyTypeError::new_err("a setting is a number, a word, a list, or None");
        Ok(Self(if obj.is_none() {
            Value::None
        } else if let Ok(v) = obj.extract::<bool>() {
            Value::Bool(v)
        } else if let Ok(v) = obj.extract::<String>() {
            Value::Text(v)
        } else if let Ok(v) = obj.extract::<f64>() {
            Value::Number(v)
        } else if let Ok(by_key) = obj.getattr("by_key") {
            let all = by_key.call0()?;
            let all = all.cast::<PyDict>().map_err(|_| wrong())?;
            let lists = all.iter().map(|(name, values)| {
                let values = values.extract::<Vec<Setting>>()?;
                Ok((name.extract()?, values.into_iter().map(|v| v.0).collect()))
            });
            Value::Cycle(lists.collect::<PyResult<_>>()?)
        } else {
            let items = obj.try_iter().map_err(|_| wrong())?;
            let items = items.map(|v| v?.extract::<Setting>().map(|v| v.0));
            Value::List(items.collect::<PyResult<_>>()?)
        }))
    }
}

/// The same as Python has it: a cycle is a dict of lists.
pub fn told<'py>(py: Python<'py>, value: Value) -> PyResult<Bound<'py, PyAny>> {
    let all = |values: Vec<Value>| {
        let values = values.into_iter().map(|v| told(py, v));
        PyList::new(py, values.collect::<PyResult<Vec<_>>>()?)
    };
    Ok(match value {
        Value::None => py.None().into_bound(py),
        Value::Bool(v) => v.into_pyobject(py)?.to_owned().into_any(),
        Value::Number(v) => v.into_pyobject(py)?.into_any(),
        Value::Text(v) => v.into_pyobject(py)?.into_any(),
        Value::List(v) => all(v)?.into_any(),
        Value::Cycle(lists) => {
            let dict = PyDict::new(py);
            for (name, values) in lists {
                dict.set_item(name, all(values)?)?;
            }
            dict.into_any()
        }
    })
}

/// Takes a style into settings: a name, the path of a file, or a dict that changes some things: `{"base": "dark",
/// "bar_width": 0.8}`. What a file asks for and vizers lacks is a warning.
pub fn take_style(settings: &mut Settings, value: &Bound<'_, PyAny>) -> PyResult<()> {
    let use_style = |settings: &mut Settings, name: &str| -> PyResult<()> {
        let lacking = settings.use_style(name).map_err(wrong)?;
        if !lacking.is_empty() {
            let words = format!("vizers leaves out of {name:?}: {}", lacking.join("; "));
            let words = CString::new(words)?;
            let kind = value.py().get_type::<PyUserWarning>();
            PyErr::warn(value.py(), &kind, &words, 2)?;
        }
        Ok(())
    };
    if let Ok(name) = value.extract::<PathBuf>() {
        return use_style(settings, &name.to_string_lossy());
    }
    let changes = value.cast::<PyMapping>();
    let changes = changes.map_err(|_| PyTypeError::new_err("a style is a name or a dict"))?;
    let mut new = settings.clone();
    if changes.contains("base")? {
        use_style(&mut new, &changes.get_item("base")?.extract::<String>()?)?;
    }
    for pair in changes.items()?.iter() {
        let (key, value): (String, Setting) = pair.extract()?;
        if key != "base" {
            new.set(&key, value.0).map_err(wrong)?;
        }
    }
    *settings = new;
    Ok(())
}

/// A style as [`take_style`] takes it. A dict without a base changes the style that there is.
pub fn style(value: &Bound<'_, PyAny>, now: &Style) -> PyResult<Style> {
    let mut settings = Settings::new();
    settings.style = now.clone();
    take_style(&mut settings, value)?;
    if let Ok(name) = value.extract::<String>() {
        settings.style.name = name;
    }
    Ok(settings.style)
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
        Err(_) => {
            // Lengths, or how far into them the line begins and the lengths.
            let (offset, lengths) = match value.extract::<Vec<f64>>() {
                Ok(lengths) => (0.0, lengths),
                Err(_) => value.extract()?,
            };
            if lengths.is_empty() {
                return Ok(Dash::Solid);
            }
            Dash::custom(&lengths, offset).map_err(wrong)
        }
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
