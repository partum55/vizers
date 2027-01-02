//! Fonts as files: which there are, and what is in them.

use std::path::PathBuf;

use pyo3::prelude::*;
use pyo3::types::PyBytes;
use vizers::{Cut, Face, Family, Step, Weight};

use crate::convert::wrong;
use crate::text::family;

/// What is known of a font without reading all of it: family, style, name, weight, whether it is italic, width and file.
type Known = (String, String, String, u16, bool, f64, Option<PathBuf>);

#[pyfunction]
pub fn known_fonts() -> Vec<Known> {
    let all = Family::all().into_iter();
    all.map(|(a, file)| {
        (
            a.family, a.style, a.name, a.weight.0, a.italic, a.width, file,
        )
    })
    .collect()
}

/// Corners of an outline, and matplotlib's numbers for what goes to them.
type Outline = (Vec<(f64, f64)>, Vec<u8>);

fn outline(path: &vizers::Path) -> Outline {
    let (mut places, mut codes) = (Vec::new(), Vec::new());
    let mut start = (0.0, 0.0);
    for step in &path.0 {
        let (to, code): (Vec<_>, u8) = match *step {
            Step::Move(p) => (vec![p], 1),
            Step::Line(p) => (vec![p], 2),
            Step::Quad(a, p) => (vec![a, p], 3),
            Step::Cubic(a, b, p) => (vec![a, b, p], 4),
            Step::Close => {
                places.push(start);
                codes.push(79);
                continue;
            }
        };
        if code == 1 {
            start = (to[0].x, to[0].y);
        }
        codes.extend(to.iter().map(|_| code));
        places.extend(to.iter().map(|p| (p.x, p.y)));
    }
    (places, codes)
}

/// A font that was found or read.
#[pyclass(module = "vizers._vizers", frozen)]
pub struct Font(&'static Face);

#[pymethods]
impl Font {
    /// The font of a file.
    #[new]
    fn new(file: PathBuf) -> PyResult<Self> {
        let family = Family::read(file).map_err(wrong)?;
        Ok(Self(family.face(Weight::Regular, false)))
    }

    /// The font that words of these names would have.
    #[staticmethod]
    fn find(py: Python<'_>, names: Vec<String>, weight: f64, italic: bool) -> PyResult<Self> {
        let family = family(py, Family::of(&names))?;
        Ok(Self(family.face(Weight::of_number(weight), italic)))
    }

    #[getter]
    fn file(&self) -> Option<PathBuf> {
        self.0.file.clone()
    }

    /// Its file as it is.
    fn data<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, self.0.data)
    }

    /// Family, style, name, weight, whether it is italic, and whether all letters are as wide.
    fn about(&self) -> (&str, &str, &str, u16, bool, bool) {
        let a = &self.0.about;
        (
            &a.family,
            &a.style,
            &a.name,
            a.weight.0,
            a.italic,
            self.0.fixed,
        )
    }

    /// Units per size, over the line, under it, from line to line, the widest, bounds, and the line under words.
    fn measures(&self) -> (f64, f64, f64, f64, f64, [f64; 4], [f64; 2]) {
        let m = self.0.measures();
        (
            m.per_em,
            m.ascent,
            m.descent,
            m.line,
            m.widest,
            m.bounds,
            m.underline,
        )
    }

    fn counts(&self) -> (u32, usize, bool) {
        (self.0.count(), self.0.instances(), self.0.is_kerned())
    }

    fn letters(&self) -> Vec<(u32, u32)> {
        self.0.letters()
    }

    fn glyph_name(&self, glyph: u32) -> Option<String> {
        self.0.glyph_name(glyph)
    }

    /// How wide a glyph is, and its outline, in units of the font.
    fn glyph(&self, glyph: u32) -> (f64, Outline) {
        (self.0.advance(glyph), outline(&self.0.outline(glyph)))
    }

    fn kerning(&self, left: u32, right: u32) -> i32 {
        self.0.kerning(left, right).unwrap_or(0)
    }
}

/// The outline of words in points with `y` up, how wide they are, and how far they go over and under their line.
#[pyfunction]
pub fn words_outline(
    words: crate::text::Words,
    size: f64,
    look: &Bound<'_, pyo3::types::PyDict>,
) -> PyResult<(Outline, f64, f64, f64)> {
    let mut font = vizers::Font::default();
    for (key, value) in look {
        let key: String = key.extract()?;
        if !crate::text::font(&mut font, &key, &value)? {
            return Err(pyo3::exceptions::PyTypeError::new_err(format!(
                "letters have no {key:?}"
            )));
        }
    }
    let cut = Cut {
        family: font.family.unwrap_or_default(),
        weight: font.weight.unwrap_or_default(),
        italic: font.italic.unwrap_or_default(),
        small_caps: font.small_caps.unwrap_or_default(),
        formulas: font.formulas.unwrap_or_default(),
    };
    // Letters are set in steps of a part of a point, which are too long for those that are as small as a part of a chart.
    let large = size.max(100.0);
    let down = size / large;
    let line = vizers::words_line(&words.0, large, cut);
    let path = (line.path).map(|p| vizers::Point::new(p.x * down, -p.y * down));
    let [width, rise, fall] = [line.width, line.rise, line.fall].map(|v| v * down);
    Ok((outline(&path), width, rise, fall))
}
