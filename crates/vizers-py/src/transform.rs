//! Transforms, and the paths that go through them.

use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use vizers::{Affine, BoxOf, Clipping, Live, Point, Rect, Region, Warp2};

use crate::Figure;
use crate::axes::{guarded, note};
use crate::convert::{Floats, wrong};

/// Pairs of numbers from a row of them.
pub fn pairs(numbers: &[f64]) -> PyResult<Vec<[f64; 2]>> {
    match numbers.as_chunks::<2>() {
        (pairs, []) => Ok(pairs.to_vec()),
        _ => Err(PyValueError::new_err("the points are two numbers each")),
    }
}

/// What the numbers of a place mean.
#[pyclass(module = "vizers._vizers", frozen)]
pub struct Transform(pub vizers::Transform);

/// A function of many points, which gets and gives all their numbers in a row.
fn bend(f: Py<PyAny>) -> impl Fn(&[[f64; 2]]) -> Vec<[f64; 2]> + Send + Sync + 'static {
    move |points| {
        Python::attach(|py| {
            let found = f.call1(py, (points.concat(),));
            let found = found.and_then(|v| pairs(&v.extract::<Floats>(py)?.0));
            found.unwrap_or_else(|e| {
                note(e);
                Vec::new()
            })
        })
    }
}

fn no_such(what: &str) -> PyErr {
    PyTypeError::new_err(format!("this transform has no {what}"))
}

#[pymethods]
impl Transform {
    /// Turns, sizes and moves, by six numbers.
    #[staticmethod]
    fn affine(numbers: [f64; 6]) -> Self {
        Self(Affine(numbers).into())
    }

    #[staticmethod]
    fn data(chart: usize) -> Self {
        Self(vizers::Transform::Data(Some(chart)))
    }

    #[staticmethod]
    fn scale(chart: usize) -> Self {
        Self(vizers::Transform::Scale(Some(chart)))
    }

    #[staticmethod]
    fn limits(chart: usize) -> Self {
        Self(vizers::Transform::Limits(Some(chart)))
    }

    #[staticmethod]
    fn axes(chart: usize) -> Self {
        Self(vizers::Transform::Axes(Some(chart)))
    }

    #[staticmethod]
    #[pyo3(signature = (panel=None))]
    fn figure(panel: Option<usize>) -> Self {
        Self(vizers::Transform::Figure(panel))
    }

    /// An angle and a distance from the middle.
    #[staticmethod]
    fn polar() -> Self {
        Self(vizers::Transform::polar())
    }

    /// Longitudes and latitudes on a map of the earth.
    #[staticmethod]
    fn globe(name: &str, middle: (f64, f64)) -> PyResult<Self> {
        Ok(Self(crate::rails::globe(name, middle)?.transform()))
    }

    #[staticmethod]
    fn inches() -> Self {
        Self(vizers::Transform::Inches)
    }

    /// Parts of the box around an artist.
    #[staticmethod]
    fn artist(chart: usize, artist: usize) -> Self {
        Self(vizers::Transform::Artist(Some(chart), artist))
    }

    #[staticmethod]
    fn blend(x: &Self, y: &Self) -> Self {
        Self(vizers::Transform::blend(x.0.shared(), y.0.shared()))
    }

    #[staticmethod]
    fn shift(by: [f64; 2], of: &Self) -> Self {
        let of = Box::new(of.0.shared());
        Self(vizers::Transform::Shift(Live::new(by), of))
    }

    /// Parts of a box by two of its corners, whose places go through a transform.
    #[staticmethod]
    fn within(corners: [[f64; 2]; 2], through: &Self) -> Self {
        Self(vizers::Transform::Within(BoxOf::new(
            corners,
            through.0.shared(),
        )))
    }

    #[staticmethod]
    #[pyo3(signature = (forward, back=None))]
    fn custom(forward: Py<PyAny>, back: Option<Py<PyAny>>) -> Self {
        let mut warp = Warp2::new(bend(forward));
        if let Some(back) = back {
            warp = warp.back(bend(back));
        }
        Self(vizers::Transform::Custom(warp))
    }

    fn then(&self, next: &Self) -> Self {
        Self(self.0.shared().then(next.0.shared()))
    }

    fn inverse(&self) -> Self {
        Self(self.0.shared().inverse())
    }

    /// What it is now, without what is set on it later.
    fn frozen(&self) -> Self {
        Self(self.0.clone())
    }

    /// The six numbers of one that turns, sizes and moves.
    #[getter]
    fn numbers(&self) -> PyResult<[f64; 6]> {
        match &self.0 {
            vizers::Transform::Affine(live) => Ok(live.get().0),
            _ => Err(no_such("numbers")),
        }
    }

    fn set_numbers(&self, numbers: [f64; 6]) -> PyResult<()> {
        match &self.0 {
            vizers::Transform::Affine(live) => live.set(Affine(numbers)),
            _ => return Err(no_such("numbers")),
        }
        Ok(())
    }

    /// The corners of a box, before they go through its transform.
    #[getter]
    fn corners(&self) -> PyResult<[[f64; 2]; 2]> {
        match &self.0 {
            vizers::Transform::Within(frame) => Ok(frame.corners.get()),
            _ => Err(no_such("corners")),
        }
    }

    fn set_corners(&self, corners: [[f64; 2]; 2]) -> PyResult<()> {
        match &self.0 {
            vizers::Transform::Within(frame) => frame.corners.set(corners),
            _ => return Err(no_such("corners")),
        }
        Ok(())
    }

    fn __eq__(&self, other: &Self) -> bool {
        self.0 == other.0
    }

    fn __hash__(&self) -> isize {
        std::ptr::from_ref(self) as isize
    }

    fn __repr__(&self) -> String {
        format!("{:?}", self.0)
    }
}

/// The six numbers that come from some of them, one after another: sizes, a turn, a slant and a move.
#[pyfunction]
pub fn affine_then(numbers: [f64; 6], what: &str, by: Vec<f64>) -> PyResult<[f64; 6]> {
    let now = Affine(numbers);
    let next = match (what, by.as_slice()) {
        ("scale", &[x, y]) => now.scale(x, y),
        ("rotate", &[angle]) => now.rotate(angle),
        ("rotate_about", &[x, y, angle]) => now.rotate_about([x, y], angle),
        ("translate", &[x, y]) => now.translate(x, y),
        ("skew", &[x, y]) => now.skew(x, y),
        ("affine", &[a, b, c, d, e, f]) => now.then(Affine([a, b, c, d, e, f])),
        _ => return Err(PyValueError::new_err(format!("no step {what:?}"))),
    };
    Ok(next.0)
}

/// Lines and curves.
#[pyclass(module = "vizers._vizers", frozen)]
pub struct Path(pub vizers::Path);

fn rect([x0, y0, x1, y1]: [f64; 4]) -> Rect {
    Rect::from_corners(Point::new(x0, y0), Point::new(x1, y1))
}

/// What is asked of a path by its name, for one that is always the same.
fn known(name: &str, given: &[f64]) -> Option<vizers::Path> {
    Some(match (name, given) {
        ("circle", &[x, y, r]) => {
            let mut round = vizers::Path::arc(-90.0, 270.0, 8, false);
            round.0.push(vizers::Step::Close);
            round.map(|p| Point::new(x + r * p.x, y + r * p.y))
        }
        ("half", []) => {
            let mut half = vizers::Path::arc(-90.0, 90.0, 4, false);
            half.0.push(vizers::Step::Close);
            half
        }
        ("rectangle", []) => vizers::Path::rect(Rect::new(0.0, 0.0, 1.0, 1.0)),
        ("polygon", &[corners]) => {
            vizers::Patch::regular([0.0, 0.0], corners as usize, 1.0).outline
        }
        ("star", &[corners, inner]) => {
            vizers::Patch::star([0.0, 0.0], corners as usize, 1.0, inner).outline
        }
        ("arc", &[from, to, n]) => vizers::Path::arc(from, to, n as usize, false),
        ("wedge", &[from, to, n]) => vizers::Path::arc(from, to, n as usize, true),
        _ => return None,
    })
}

#[pymethods]
impl Path {
    #[new]
    #[pyo3(signature = (points, codes=None))]
    fn new(points: Floats, codes: Option<Vec<u8>>) -> PyResult<Self> {
        let path = vizers::Path::from_codes(&pairs(&points.0)?, codes.as_deref());
        path.map(Self).map_err(wrong)
    }

    #[staticmethod]
    fn named(name: &str, given: Vec<f64>) -> PyResult<Self> {
        let path = known(name, &given);
        path.map(Self)
            .ok_or_else(|| PyValueError::new_err(format!("no path {name:?}")))
    }

    /// All numbers of its points, and its codes.
    fn parts(&self) -> (Vec<f64>, Vec<u8>) {
        let (points, codes) = self.0.to_codes();
        (points.concat(), codes)
    }

    fn reach(&self) -> Option<[f64; 4]> {
        let r = self.0.reach()?;
        Some([r.x, r.y, r.right(), r.bottom()])
    }

    fn holds(&self, points: Floats, room: f64) -> PyResult<Vec<bool>> {
        let points: Vec<Point> = pairs(&points.0)?.into_iter().map(Point::from).collect();
        Ok(self.0.holds_all(&points, room))
    }

    fn crosses(&self, other: &Self, filled: bool) -> bool {
        self.0.crosses(&other.0, filled)
    }

    fn crosses_box(&self, corners: [f64; 4], filled: bool) -> bool {
        self.0.crosses(&vizers::Path::rect(rect(corners)), filled)
    }

    fn within(&self, corners: [f64; 4]) -> Self {
        Self(self.0.within(rect(corners)))
    }

    /// Its parts as straight lines, and whether each is closed.
    fn lines(&self) -> Vec<(Vec<f64>, bool)> {
        let lines = self.0.lines().into_iter();
        let row = |line: Vec<Point>| line.iter().flat_map(|p| [p.x, p.y]).collect();
        lines.map(|(line, shut)| (row(line), shut)).collect()
    }

    fn finer(&self, n: usize) -> Self {
        Self(self.0.finer(n))
    }
}

/// An area, and what its numbers mean.
type Area<'py> = (Bound<'py, PyAny>, PyRef<'py, Transform>);

pub fn region(value: &Bound<'_, PyAny>) -> PyResult<Option<Region>> {
    let Some((outline, through)) = value.extract::<Option<Area<'_>>>()? else {
        return Ok(None);
    };
    Ok(Some(Region {
        outline: crate::state::outline(&outline)?.outline,
        through: through.0.shared(),
    }))
}

pub fn clipping(clipping: &mut Clipping, key: &str, value: &Bound<'_, PyAny>) -> PyResult<bool> {
    match key {
        "clip_on" => clipping.on = value.extract()?,
        "clip_box" => clipping.within = region(value)?,
        "clip_path" => clipping.inside = region(value)?,
        _ => return Ok(false),
    }
    Ok(true)
}

/// A transform, or `None` for the numbers of the data.
pub fn transform(value: &Bound<'_, PyAny>) -> PyResult<Option<vizers::Transform>> {
    let given: Option<PyRef<'_, Transform>> = value.extract()?;
    Ok(given.map(|t| t.0.shared()))
}

/// A box of the page as its left, lower, right and upper end in pixels, `y` up.
fn in_pixels(figure: &vizers::Figure, r: Rect) -> [f64; 4] {
    let (size, high) = (figure.dpi / 72.0, 72.0 * figure.size.1);
    let up = |y: f64| (high - y) * size;
    [r.x * size, up(r.bottom()), r.right() * size, up(r.y)]
}

#[pymethods]
impl Figure {
    /// Where points come to, in pixels from the left lower corner of the page.
    fn send_through(&self, py: Python<'_>, way: &Transform, points: Floats) -> PyResult<Vec<f64>> {
        let (figure, points) = (&self.0, pairs(&points.0)?);
        let way = way.0.shared();
        Ok(guarded(py, || figure.follow(&way, points))?.concat())
    }

    /// What a transform does, as six numbers, if that is the same everywhere.
    fn matrix(&self, py: Python<'_>, way: &Transform) -> PyResult<Option<[f64; 6]>> {
        let (figure, way) = (&self.0, way.0.shared());
        Ok(guarded(py, || figure.matrix(&way))?.map(|m| m.0))
    }

    fn box_of_number(
        &self,
        py: Python<'_>,
        chart: usize,
        axis: usize,
        value: f64,
    ) -> PyResult<Option<[f64; 4]>> {
        let figure = &self.0;
        let found = guarded(py, || figure.box_of_number(chart, axis, value))?;
        Ok(found.map(|r| in_pixels(figure, r)))
    }

    /// The box around an artist, in pixels from the left lower corner of the page.
    #[pyo3(signature = (chart, artist))]
    fn box_of(
        &self,
        py: Python<'_>,
        chart: Option<usize>,
        artist: usize,
    ) -> PyResult<Option<[f64; 4]>> {
        let figure = &self.0;
        let found = guarded(py, || figure.box_of(chart, artist))?;
        Ok(found.map(|r| in_pixels(figure, r)))
    }

    /// The same for words on the figure itself.
    fn box_of_text(&self, py: Python<'_>, text: usize) -> PyResult<Option<[f64; 4]>> {
        let figure = &self.0;
        let found = guarded(py, || figure.box_of_text(text))?;
        Ok(found.map(|r| in_pixels(figure, r)))
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Transform>()?;
    m.add_class::<Path>()?;
    m.add_function(wrap_pyfunction!(affine_then, m)?)
}
