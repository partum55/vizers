//! What new figures have.

use pyo3::exceptions::PyKeyError;
use pyo3::prelude::*;
use vizers::{Background, Value};

use crate::convert::{Setting, take_style, told, wrong};
use crate::text::warn;

/// `rcParams` by their names.
#[pyclass(module = "vizers._vizers", from_py_object)]
#[derive(Clone, Default)]
pub struct Settings(pub vizers::Settings);

fn known(key: &str) -> PyResult<()> {
    match vizers::Settings::knows(key) {
        true => Ok(()),
        false => Err(PyKeyError::new_err(format!("there is no setting {key:?}"))),
    }
}

#[pymethods]
impl Settings {
    #[new]
    fn new() -> Self {
        Self::default()
    }

    /// The names of all settings that change something.
    #[staticmethod]
    fn keys() -> Vec<&'static str> {
        vizers::Settings::keys()
    }

    #[staticmethod]
    fn knows(key: &str) -> bool {
        vizers::Settings::knows(key)
    }

    fn copy(&self) -> Self {
        self.clone()
    }

    fn get<'py>(&self, py: Python<'py>, key: &str) -> PyResult<Bound<'py, PyAny>> {
        known(key)?;
        told(py, self.0.get(key).map_err(wrong)?)
    }

    /// Sets several things, or none of them if one is wrong.
    fn set(&mut self, py: Python<'_>, changes: Vec<(String, Setting)>) -> PyResult<()> {
        let mut new = self.0.clone();
        for (key, value) in changes {
            known(&key)?;
            match new.set(&key, value.0) {
                // It is kept as it was asked for, and the built-in font is taken.
                Err(vizers::Error::NoFont(words)) => warn(py, &words)?,
                set => {
                    set.map_err(wrong)?;
                }
            }
        }
        self.0 = new;
        Ok(())
    }

    fn use_style(&mut self, style: &Bound<'_, PyAny>) -> PyResult<()> {
        take_style(&mut self.0, style)
    }

    /// Takes the settings of a file, and returns what is left out of it.
    fn read(&mut self, text: &str) -> PyResult<Vec<String>> {
        self.0.read(text).map_err(wrong)
    }

    /// What is behind the charts in a file, as `Figure.file` takes it; `None` leaves it to the figure.
    fn background<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let value = match self.0.output.background {
            Background::Own => Value::None,
            Background::Clear => "none".into(),
            Background::Paper => "paper".into(),
            Background::Color(color) => color.into(),
        };
        told(py, value)
    }

    /// What lines have by these settings and not by earlier ones, by the names of their arguments. They are for figures that
    /// were made before.
    fn lines_since<'py>(
        &self,
        py: Python<'py>,
        before: &Self,
    ) -> PyResult<Vec<(&'static str, Bound<'py, PyAny>)>> {
        let (now, then) = (&self.0.style, &before.0.style);
        let mut out: Vec<(&str, Value)> = Vec::new();
        let get = |key: &str| self.0.get(key).map_err(wrong);
        if now.line_width != then.line_width {
            out.push(("linewidth", now.line_width.into()));
        }
        if now.marker_size != then.marker_size {
            out.push(("markersize", now.marker_size.into()));
        }
        if now.line_dash != then.line_dash {
            out.push(("linestyle", get("lines.linestyle")?));
        }
        if now.line_marker != then.line_marker {
            out.push(("marker", get("lines.marker")?));
        }
        out.into_iter()
            .map(|(key, value)| Ok((key, told(py, value)?)))
            .collect()
    }

    /// The same for a title.
    fn titles_since<'py>(
        &self,
        py: Python<'py>,
        before: &Self,
    ) -> PyResult<Vec<(&'static str, Bound<'py, PyAny>)>> {
        let (now, then) = (&self.0.style, &before.0.style);
        let changed = [
            (
                "loc",
                "axes.titlelocation",
                now.title_align != then.title_align,
            ),
            ("pad", "axes.titlepad", now.title_gap != then.title_gap),
            ("y", "axes.titley", now.title_y != then.title_y),
            (
                "fontsize",
                "axes.titlesize",
                now.title_size != then.title_size,
            ),
        ];
        let changed = changed.into_iter().filter(|c| c.2);
        changed
            .map(|(key, name, _)| Ok((key, told(py, self.0.get(name).map_err(wrong)?)?)))
            .collect()
    }
}
