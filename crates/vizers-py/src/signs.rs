//! Markers that have no letter, and the layers that effects make of shapes.

use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;
use vizers::{Affine, Cap, Corners, Cut, Effect, Ends, Half, Hatch, Join, Marker, Pen, Stroke};

use crate::convert::{dash, fixed, size, wrong};
use crate::transform::Path;

/// A marker, by its letter or as it is drawn.
pub fn marker(value: &Bound<'_, PyAny>) -> PyResult<Marker> {
    if let Ok(sign) = value.cast::<Sign>() {
        return Ok(sign.get().0.clone());
    }
    if let Ok(text) = value.extract::<String>()
        && !(text.len() > 2 && text.starts_with('$') && text.ends_with('$'))
    {
        return Marker::parse(&text).map_err(wrong);
    }
    let of = value
        .py()
        .import("vizers.markers")?
        .getattr("MarkerStyle")?;
    let made = if value.is_instance(&of)? {
        value.clone()
    } else {
        of.call1((value,))?
    };
    let sign = made.getattr("_sign")?;
    Ok(sign
        .cast::<Sign>()
        .map_err(|_| PyValueError::new_err("this marker draws nothing"))?
        .get()
        .0
        .clone())
}

pub fn cap(name: &str) -> PyResult<Cap> {
    Ok(match name {
        "butt" => Cap::Butt,
        "round" => Cap::Round,
        "projecting" => Cap::Projecting,
        _ => {
            return Err(PyValueError::new_err(format!(
                "{name:?} is no end of a line: take 'butt', 'round' or 'projecting'"
            )));
        }
    })
}

pub fn join(name: &str) -> PyResult<Join> {
    Ok(match name {
        "miter" => Join::Miter,
        "round" => Join::Round,
        "bevel" => Join::Bevel,
        _ => {
            return Err(PyValueError::new_err(format!(
                "{name:?} is no corner of a line: take 'miter', 'round' or 'bevel'"
            )));
        }
    })
}

pub fn half(name: &str) -> PyResult<Half> {
    Ok(match name {
        "left" => Half::Left,
        "right" => Half::Right,
        "top" => Half::Top,
        "bottom" => Half::Bottom,
        _ => {
            return Err(PyValueError::new_err(format!(
                "{name:?} is no fillstyle: take 'full', 'left', 'right', 'bottom', 'top' or 'none'"
            )));
        }
    })
}

/// A marker as it is drawn.
#[pyclass(module = "vizers._vizers", frozen)]
pub struct Sign(pub Marker);

#[pymethods]
impl Sign {
    /// One of the markers with a letter.
    #[staticmethod]
    fn known(name: &str) -> PyResult<Self> {
        Marker::parse(name).map(Self).map_err(wrong)
    }

    #[staticmethod]
    fn outline(path: &Path) -> PyResult<Self> {
        let sign = vizers::Sign::new(&path.0).map_err(wrong)?;
        Ok(Self(sign.into()))
    }

    #[staticmethod]
    fn words(words: &str) -> PyResult<Self> {
        let sign = vizers::Sign::words(words, Cut::default()).map_err(wrong)?;
        Ok(Self(sign.into()))
    }

    /// So many corners: 0 is a polygon, 1 a star and 2 lines from the middle.
    #[staticmethod]
    fn corners(n: usize, kind: usize, degrees: f64) -> PyResult<Self> {
        let kind = match kind {
            0 => Corners::Polygon,
            1 => Corners::Star,
            2 => Corners::Asterisk,
            _ => {
                return Err(PyValueError::new_err(
                    "the style of such a marker is 0, 1 or 2",
                ));
            }
        };
        let sign = vizers::Sign::regular(n, kind, degrees).map_err(wrong)?;
        Ok(Self(sign.into()))
    }

    fn through(&self, numbers: [f64; 6]) -> Self {
        Self(self.0.through(Affine(numbers)))
    }

    fn halved(&self, name: &str) -> PyResult<Self> {
        Ok(Self(self.0.halved(half(name)?)))
    }

    #[pyo3(signature = (cap=None, join=None))]
    fn ending(&self, cap: Option<&str>, join: Option<&str>) -> PyResult<Self> {
        let ends = Ends {
            cap: cap.map(self::cap).transpose()?,
            join: join.map(self::join).transpose()?,
        };
        Ok(Self(self.0.ending(ends)))
    }

    /// The outline of one that is as large as 1, with `y` up, and that of its other half.
    fn paths(&self) -> (Path, Option<Path>) {
        let (own, other) = self.0.sign().outlines();
        (Path(own), other.map(Path))
    }

    #[getter]
    fn filled(&self) -> bool {
        self.0.sign().is_filled()
    }

    fn __eq__(&self, other: &Self) -> bool {
        self.0 == other.0
    }

    fn __hash__(&self) -> isize {
        std::ptr::from_ref(self) as isize
    }
}

/// The layers of a list of effects.
pub fn effects(value: &Bound<'_, PyAny>) -> PyResult<Vec<Effect>> {
    let mut out = Vec::new();
    if value.is_none() {
        return Ok(out);
    }
    for effect in value.try_iter()? {
        let layers = effect?.getattr("_layers").map_err(|_| {
            PyTypeError::new_err("path effects are a list of those of vizers.patheffects")
        })?;
        for layer in layers.try_iter()? {
            let (kind, given): (String, Bound<'_, PyDict>) = layer?.extract()?;
            out.push(effect_of(&kind, &given)?);
        }
    }
    Ok(out)
}

fn effect_of(kind: &str, given: &Bound<'_, PyDict>) -> PyResult<Effect> {
    let get = |key: &str| -> PyResult<Option<Bound<'_, PyAny>>> {
        Ok(given.get_item(key)?.filter(|v| !v.is_none()))
    };
    let number = |key: &str, usual: f64| -> PyResult<f64> {
        get(key)?.map_or(Ok(usual), |v| v.extract())
    };
    let color = |key: &str| get(key)?.map(|v| fixed(&v)).transpose();
    let pen = Pen {
        color: color("color")?,
        width: get("width")?.map(|v| size(&v)).transpose()?,
        alpha: get("alpha")?.map(|v| v.extract()).transpose()?,
        dash: get("dash")?.map(|v| dash(&v)).transpose()?,
        ends: Ends {
            cap: get("cap")?
                .map(|v| cap(&v.extract::<String>()?))
                .transpose()?,
            join: get("join")?
                .map(|v| join(&v.extract::<String>()?))
                .transpose()?,
        },
    };
    let by = get("by")?.map_or(Ok([0.0; 2]), |v| v.extract())?;
    Ok(match kind {
        "normal" => Effect::Normal,
        "stroke" => Effect::Stroke { by, pen },
        "shadow" => Effect::Shadow {
            by,
            color: color("fill")?,
            dark: number("dark", 0.3)?,
            pen,
        },
        "line_shadow" => Effect::LineShadow {
            by,
            color: color("fill")?,
            dark: number("dark", 0.3)?,
            pen,
        },
        "area" => {
            let edge = pen.color.filter(|c| c.a > 0).map(|c| {
                let width = pen.width.unwrap_or(1.0);
                Stroke {
                    dash: pen.dash.as_ref().map_or(Vec::new(), |d| d.lengths(width)),
                    ends: pen.ends,
                    ..Stroke::solid(c, width)
                }
            });
            let hatch = get("hatch")?
                .map(|v| Hatch::parse(&v.extract::<String>()?).map_err(wrong))
                .transpose()?;
            Effect::Area {
                by,
                fill: color("fill")?.filter(|c| c.a > 0),
                edge: edge.filter(|e| e.width > 0.0),
                hatch,
            }
        }
        "ticks" => Effect::Ticks {
            by,
            apart: number("apart", 10.0)?,
            degrees: number("degrees", 45.0)?,
            length: number("length", std::f64::consts::SQRT_2)?,
            pen,
        },
        _ => return Err(PyValueError::new_err(format!("no effect {kind:?}"))),
    })
}
