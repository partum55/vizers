//! Columns and tables of polars, pyarrow and others, read from their own memory by Arrow's C interface.
//!
//! It is the one place with `unsafe`: another library says where its memory is, and there is no way to check that in Rust. What
//! can be checked is: how many buffers there are, and that no place in them is negative or beyond the lengths that are told.
//! <https://arrow.apache.org/docs/format/CDataInterface.html> and `CStreamInterface.html` are what the structs follow.
#![allow(unsafe_code)]

use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr::{NonNull, null, null_mut};

use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyCapsule, PyList, PyString};

/// What a column holds.
#[repr(C)]
struct Schema {
    format: *const c_char,
    name: *const c_char,
    metadata: *const c_char,
    flags: i64,
    n_children: i64,
    children: *mut *mut Schema,
    dictionary: *mut Schema,
    release: Option<unsafe extern "C" fn(*mut Schema)>,
    private: *mut c_void,
}

/// A piece of a column.
#[repr(C)]
struct Array {
    length: i64,
    null_count: i64,
    offset: i64,
    n_buffers: i64,
    n_children: i64,
    buffers: *const *const c_void,
    children: *mut *mut Array,
    dictionary: *mut Array,
    release: Option<unsafe extern "C" fn(*mut Array)>,
    private: *mut c_void,
}

/// What gives the pieces one by one.
#[repr(C)]
struct Stream {
    get_schema: Option<unsafe extern "C" fn(*mut Stream, *mut Schema) -> c_int>,
    get_next: Option<unsafe extern "C" fn(*mut Stream, *mut Array) -> c_int>,
    get_last_error: Option<unsafe extern "C" fn(*mut Stream) -> *const c_char>,
    release: Option<unsafe extern "C" fn(*mut Stream)>,
    private: *mut c_void,
}

impl Schema {
    const fn empty() -> Self {
        Self {
            format: null(),
            name: null(),
            metadata: null(),
            flags: 0,
            n_children: 0,
            children: null_mut(),
            dictionary: null_mut(),
            release: None,
            private: null_mut(),
        }
    }

    fn format(&self) -> &str {
        if self.format.is_null() {
            return "";
        }
        // SAFETY: a schema has a text that ends in a zero here and keeps it until it is released.
        let format = unsafe { CStr::from_ptr(self.format) };
        format.to_str().unwrap_or_default()
    }

    fn dictionary(&self) -> Option<&Schema> {
        // SAFETY: it is null or a schema that lives as long as this one.
        unsafe { self.dictionary.as_ref() }
    }

    fn child(&self, i: usize) -> Option<&Schema> {
        if self.children.is_null() || i as i64 >= self.n_children {
            return None;
        }
        // SAFETY: there are `n_children` places, and each is a schema that lives as long as this one.
        unsafe { (*self.children.add(i)).as_ref() }
    }
}

impl Drop for Schema {
    fn drop(&mut self) {
        if let Some(release) = self.release {
            // SAFETY: what is not released yet says so by having this function, which is called once.
            unsafe { release(self) }
        }
    }
}

impl Array {
    const fn empty() -> Self {
        Self {
            length: 0,
            null_count: 0,
            offset: 0,
            n_buffers: 0,
            n_children: 0,
            buffers: null(),
            children: null_mut(),
            dictionary: null_mut(),
            release: None,
            private: null_mut(),
        }
    }

    /// Whether its lengths can be true. All that is read from it comes after this.
    fn is_sound(&self) -> bool {
        self.length >= 0
            && self.offset >= 0
            && self.length.checked_add(self.offset).is_some()
            && (self.n_buffers <= 0 || !self.buffers.is_null())
    }

    fn len(&self) -> usize {
        self.length as usize
    }

    /// The start of a buffer, `None` if it has none.
    fn buffer(&self, i: usize) -> Option<*const u8> {
        if i as i64 >= self.n_buffers {
            return None;
        }
        // SAFETY: there are `n_buffers` places.
        let buffer = unsafe { *self.buffers.add(i) };
        (!buffer.is_null()).then_some(buffer.cast())
    }

    fn dictionary(&self) -> Option<&Array> {
        // SAFETY: it is null or an array that lives as long as this one.
        unsafe { self.dictionary.as_ref() }
    }

    fn child(&self, i: usize) -> Option<&Array> {
        if self.children.is_null() || i as i64 >= self.n_children {
            return None;
        }
        // SAFETY: there are `n_children` places, and each is an array that lives as long as this one.
        unsafe { (*self.children.add(i)).as_ref() }
    }

    /// The marks of what is there, if something may not be.
    fn there(&self) -> Option<Bits> {
        let start = self.buffer(0).filter(|_| self.null_count != 0)?;
        Some(Bits {
            start,
            offset: self.offset as usize,
        })
    }

    /// Numbers of a fixed width in the buffer after the marks.
    fn numbers<T: Copy>(&self) -> Option<Fixed<T>> {
        let start = match self.buffer(1) {
            Some(start) => start,
            None if self.length == 0 => NonNull::<u8>::dangling().as_ptr(),
            None => return None,
        };
        Some(Fixed {
            // `wrapping_add` is never followed for an empty array.
            start: start.cast::<T>().wrapping_add(self.offset as usize),
            len: self.len(),
        })
    }
}

impl Drop for Array {
    fn drop(&mut self) {
        if let Some(release) = self.release {
            // SAFETY: as of a schema.
            unsafe { release(self) }
        }
    }
}

/// Bits in a row, the lowest of each byte first.
#[derive(Clone, Copy)]
struct Bits {
    start: *const u8,
    offset: usize,
}

impl Bits {
    /// `i` has to be less than the length of the array that it came from.
    fn at(self, i: usize) -> bool {
        let i = self.offset + i;
        // SAFETY: the buffer has a bit for each value of its array.
        unsafe { *self.start.add(i / 8) >> (i % 8) & 1 == 1 }
    }
}

/// Values of one width in a row, which may stand at any address.
#[derive(Clone, Copy)]
struct Fixed<T> {
    start: *const T,
    len: usize,
}

impl<T: Copy> Fixed<T> {
    fn iter(self) -> impl Iterator<Item = T> {
        // SAFETY: the buffer has a value for each of its array, and every row of bits is one of the types that it is used for.
        (0..self.len).map(move |i| unsafe { self.start.add(i).read_unaligned() })
    }
}

/// How long a unit of a moment or of a length of time is, in parts of a day.
fn unit(format: &str) -> Option<f64> {
    Some(match format {
        "s" => 86_400.0,
        "m" => 86_400e3,
        "u" => 86_400e6,
        "n" => 86_400e9,
        _ => return None,
    })
}

/// What the numbers of a column are, by the name that Arrow has for it.
#[derive(Clone, Copy)]
enum Kind {
    Null,
    Bool,
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    I64,
    U64,
    I128,
    U128,
    F16,
    F32,
    F64,
}

/// The kind of the numbers of a format, and by what they are divided. Dates are days, as are lengths of time.
fn kind(format: &str) -> Option<(Kind, f64)> {
    let one = |kind| Some((kind, 1.0));
    match format {
        "n" => one(Kind::Null),
        "b" => one(Kind::Bool),
        "c" => one(Kind::I8),
        "C" => one(Kind::U8),
        "s" => one(Kind::I16),
        "S" => one(Kind::U16),
        "i" | "tdD" => one(Kind::I32),
        "I" => one(Kind::U32),
        "l" => one(Kind::I64),
        "L" => one(Kind::U64),
        "e" => one(Kind::F16),
        "f" => one(Kind::F32),
        "g" => one(Kind::F64),
        "tdm" => Some((Kind::I64, 86_400e3)),
        // Names of polars' own.
        "_pli128" => one(Kind::I128),
        "_plu128" => one(Kind::U128),
        _ => {
            if let Some(length) = format.strip_prefix("tD") {
                return Some((Kind::I64, unit(length)?));
            }
            if let Some(moment) = format.strip_prefix("ts") {
                return Some((Kind::I64, unit(moment.split_once(':')?.0)?));
            }
            let mut decimal = format.strip_prefix("d:")?.split(',');
            let (_, scale) = (decimal.next()?, decimal.next()?.parse::<i32>().ok()?);
            matches!(decimal.next(), None | Some("128")).then(|| (Kind::I128, 10_f64.powi(scale)))
        }
    }
}

fn half(bits: u16) -> f64 {
    let sign = if bits >> 15 == 1 { -1.0 } else { 1.0 };
    let (power, rest) = (i32::from(bits >> 10 & 31), f64::from(bits & 1023));
    match power {
        0 => sign * rest * 2_f64.powi(-24),
        31 if rest == 0.0 => sign * f64::INFINITY,
        31 => f64::NAN,
        _ => sign * (1.0 + rest / 1024.0) * 2_f64.powi(power - 15),
    }
}

/// Writes the numbers of an array into every `step`th place of `out`, and NaN where there is none.
fn write(array: &Array, (kind, parts): (Kind, f64), out: &mut [f64], step: usize) -> Option<()> {
    fn all<T: Copy>(
        array: &Array,
        out: &mut [f64],
        step: usize,
        number: impl Fn(T) -> f64,
    ) -> Option<()> {
        let values = array.numbers::<T>()?;
        for (place, v) in out.iter_mut().step_by(step).zip(values.iter()) {
            *place = number(v);
        }
        Some(())
    }
    // A whole number that is not divided stays exact, and a division by one would take time.
    macro_rules! whole {
        ($t:ty) => {
            if parts == 1.0 {
                all(array, out, step, |v: $t| v as f64)?
            } else {
                all(array, out, step, |v: $t| v as f64 / parts)?
            }
        };
    }
    match kind {
        Kind::Null => out.iter_mut().step_by(step).for_each(|v| *v = f64::NAN),
        Kind::Bool => {
            let Some(start) = array.buffer(1) else {
                return (array.length == 0).then_some(());
            };
            let offset = array.offset as usize;
            let bits = Bits { start, offset };
            let places = out.iter_mut().step_by(step).take(array.len());
            for (i, place) in places.enumerate() {
                *place = f64::from(u8::from(bits.at(i)));
            }
        }
        Kind::I8 => whole!(i8),
        Kind::U8 => whole!(u8),
        Kind::I16 => whole!(i16),
        Kind::U16 => whole!(u16),
        Kind::I32 => whole!(i32),
        Kind::U32 => whole!(u32),
        Kind::I64 => whole!(i64),
        Kind::U64 => whole!(u64),
        Kind::I128 => whole!(i128),
        Kind::U128 => whole!(u128),
        Kind::F16 => all(array, out, step, half)?,
        Kind::F32 => all(array, out, step, |v: f32| f64::from(v))?,
        Kind::F64 => all(array, out, step, |v: f64| v)?,
    }
    if let Some(there) = array.there() {
        let places = out.iter_mut().step_by(step).take(array.len());
        for (i, place) in places.enumerate() {
            if !there.at(i) {
                *place = f64::NAN;
            }
        }
    }
    Some(())
}

/// The words of an array, `None` where there is none. Bytes that are no text have no words either.
fn words<'a>(array: &'a Array, format: &str) -> Option<Vec<Option<&'a str>>> {
    let text = |start: *const u8, from: i64, to: i64| -> Option<&'a str> {
        let length = usize::try_from(to.checked_sub(from)?).ok()?;
        // SAFETY: the text from one place to the next is in the buffer, which lives as long as the array.
        let bytes =
            unsafe { std::slice::from_raw_parts(start.add(usize::try_from(from).ok()?), length) };
        std::str::from_utf8(bytes).ok()
    };
    let there = array.there();
    let is_there = |i: usize| there.is_none_or(|t| t.at(i));
    // One more place than there are values: where the last one ends.
    let ends = |at: &dyn Fn(usize) -> i64| {
        let empty = NonNull::<u8>::dangling().as_ptr().cast_const();
        let start = array.buffer(2).unwrap_or(empty);
        let one = |i| is_there(i).then(|| text(start, at(i), at(i + 1))).flatten();
        (0..array.len()).map(one).collect()
    };
    if array.length == 0 {
        return matches!(format, "u" | "U" | "vu").then(Vec::new);
    }
    let first = array.offset as usize;
    match format {
        "u" => {
            let places = array.buffer(1)?.cast::<i32>();
            // SAFETY: there are `offset + length + 1` of them.
            Some(ends(&|i| unsafe {
                places.add(first + i).read_unaligned().into()
            }))
        }
        "U" => {
            let places = array.buffer(1)?.cast::<i64>();
            // SAFETY: as above.
            Some(ends(&|i| unsafe { places.add(first + i).read_unaligned() }))
        }
        "vu" => {
            let views = array.numbers::<[u8; 16]>()?;
            // The marks, the views, the texts, and how long each of these is.
            let texts = usize::try_from(array.n_buffers - 3).ok()?;
            let lengths = array.buffer(2 + texts).map(|b| b.cast::<i64>());
            let one = |i: usize| -> Option<&'a str> {
                if !is_there(i) {
                    return None;
                }
                // SAFETY: there is a view for each value. The text of a short one is in itself, and so in the array.
                let view: &'a [u8; 16] = unsafe { &*views.start.add(i) };
                let part =
                    |k: usize| i32::from_ne_bytes([view[k], view[k + 1], view[k + 2], view[k + 3]]);
                let length = usize::try_from(part(0)).ok()?;
                if length <= 12 {
                    return std::str::from_utf8(&view[4..4 + length]).ok();
                }
                let (which, from) = (usize::try_from(part(8)).ok()?, i64::from(part(12)));
                let to = from + length as i64;
                // SAFETY: there is a length for each text.
                let whole = unsafe { lengths?.add(which).read_unaligned() };
                (which < texts && from >= 0 && to <= whole)
                    .then(|| text(array.buffer(2 + which)?, from, to))
                    .flatten()
            };
            Some((0..array.len()).map(one).collect())
        }
        _ => None,
    }
}

/// The pieces of a column or a table, with what they hold. They have to go before the capsule that they came from.
struct Pieces {
    arrays: Vec<Array>,
    schema: Schema,
}

impl Pieces {
    fn of(capsule: &Bound<'_, PyCapsule>) -> PyResult<Self> {
        let stream = capsule.pointer_checked(Some(c"arrow_array_stream"))?;
        let stream = stream.cast::<Stream>().as_ptr();
        let failed = |code: c_int| {
            // SAFETY: the stream is not released, and its words live until it is called again.
            let words = unsafe {
                let found = (*stream).get_last_error.map(|last| last(stream));
                let found = found.filter(|words| !words.is_null());
                found.map(|words| CStr::from_ptr(words).to_string_lossy().into_owned())
            };
            PyValueError::new_err(match words {
                Some(words) => format!("the table could not be read: {words}"),
                None => format!("the table could not be read: error {code}"),
            })
        };
        let gone = || PyValueError::new_err("the table was read already");
        // SAFETY: a capsule of this name holds a stream, which has its functions until it is released; the capsule does that.
        let (get_schema, get_next) = unsafe {
            (*stream).release.ok_or_else(gone)?;
            (
                (*stream).get_schema.ok_or_else(gone)?,
                (*stream).get_next.ok_or_else(gone)?,
            )
        };
        let mut schema = Schema::empty();
        // SAFETY: the stream writes a schema there, or answers with an error.
        let code = unsafe { get_schema(stream, &mut schema) };
        if code != 0 {
            return Err(failed(code));
        }
        let mut arrays = Vec::new();
        loop {
            let mut array = Array::empty();
            // SAFETY: the stream writes an array there, or answers with an error. One that is released is the end.
            let code = unsafe { get_next(stream, &mut array) };
            if code != 0 {
                return Err(failed(code));
            }
            if array.release.is_none() {
                return Ok(Self { arrays, schema });
            }
            if !array.is_sound() {
                return Err(PyValueError::new_err(
                    "the table says that its length is negative",
                ));
            }
            arrays.push(array);
        }
    }

    fn len(&self) -> usize {
        self.arrays.iter().map(Array::len).sum()
    }
}

/// Bytes of `n` numbers that `write` fills in. `None` if it can't.
fn bytes<'py>(
    py: Python<'py>,
    n: usize,
    write: impl FnOnce(&mut [f64]) -> Option<()>,
) -> PyResult<Option<Bound<'py, PyBytes>>> {
    let mut numbers = vec![0.0; n];
    if write(&mut numbers).is_none() {
        return Ok(None);
    }
    // SAFETY: every `f64` is eight bytes that stand for themselves.
    let raw = unsafe { std::slice::from_raw_parts(numbers.as_ptr().cast::<u8>(), n * 8) };
    Ok(Some(PyBytes::new(py, raw)))
}

/// What was read: numbers, moments with the name of their time zone, names, or the numbers of a table row by row.
#[derive(IntoPyObject)]
pub enum Read<'py> {
    #[pyo3(transparent)]
    Numbers(Bound<'py, PyBytes>),
    Dates(Bound<'py, PyBytes>, Option<String>),
    #[pyo3(transparent)]
    Names(Bound<'py, PyList>),
    Table(Bound<'py, PyBytes>, usize, usize),
}

/// A column or a table of anything that has `__arrow_c_stream__`. `None` if it holds something else than numbers, dates and
/// names, which its owner then has to give in another way.
#[pyfunction]
pub fn read_arrow<'py>(
    py: Python<'py>,
    stream: &Bound<'py, PyCapsule>,
) -> PyResult<Option<Read<'py>>> {
    let pieces = Pieces::of(stream)?;
    let (arrays, schema, n) = (&pieces.arrays, &pieces.schema, pieces.len());
    let format = schema.format();
    if format.starts_with("tt") {
        return Err(PyTypeError::new_err(
            "a time of day has no place on an axis of dates: add it to a date",
        ));
    }
    if format == "+s" {
        return table(py, &pieces);
    }
    if let Some(dictionary) = schema.dictionary() {
        let mut all: Vec<Bound<'py, PyAny>> = Vec::with_capacity(n);
        for array in arrays {
            let Some(known) = array.dictionary().filter(|d| d.is_sound()) else {
                return Ok(None);
            };
            let Some(known) = words(known, dictionary.format()) else {
                return Ok(None);
            };
            let known: Vec<_> = known.into_iter().map(|w| word(py, w)).collect();
            let mut places = vec![f64::NAN; array.len()];
            let whole = kind(format).and_then(|kind| write(array, kind, &mut places, 1));
            if whole.is_none() {
                return Ok(None);
            }
            let none = py.None().into_bound(py);
            let name = |at: f64| at.is_nan().then_some(&none).or(known.get(at as usize));
            all.extend(
                places
                    .into_iter()
                    .map(|at| name(at).unwrap_or(&none).clone()),
            );
        }
        return Ok(Some(Read::Names(PyList::new(py, all)?)));
    }
    if matches!(format, "u" | "U" | "vu") {
        let list = PyList::empty(py);
        for array in arrays {
            let Some(words) = words(array, format) else {
                return Ok(None);
            };
            for w in words {
                list.append(word(py, w))?;
            }
        }
        return Ok(Some(Read::Names(list)));
    }
    let Some(kind) = kind(format) else {
        return Ok(None);
    };
    let numbers = bytes(py, n, |mut out| {
        for array in arrays {
            let (here, rest) = out.split_at_mut(array.len());
            write(array, kind, here, 1)?;
            out = rest;
        }
        Some(())
    })?;
    let Some(numbers) = numbers else {
        return Ok(None);
    };
    let zone = format.strip_prefix("ts").and_then(|f| f.split_once(':'));
    Ok(Some(match zone {
        Some((_, zone)) => Read::Dates(numbers, (!zone.is_empty()).then(|| zone.into())),
        None if format.starts_with("td") => Read::Dates(numbers, None),
        None => Read::Numbers(numbers),
    }))
}

fn word<'py>(py: Python<'py>, word: Option<&str>) -> Bound<'py, PyAny> {
    match word {
        Some(word) => PyString::new(py, word).into_any(),
        None => py.None().into_bound(py),
    }
}

/// A table of which all columns are numbers.
fn table<'py>(py: Python<'py>, pieces: &Pieces) -> PyResult<Option<Read<'py>>> {
    let (schema, rows) = (&pieces.schema, pieces.len());
    let columns = usize::try_from(schema.n_children).unwrap_or(0);
    let kinds: Option<Vec<_>> = (0..columns)
        .map(|i| {
            let format = schema.child(i).filter(|c| c.dictionary.is_null())?.format();
            kind(format).filter(|_| !format.starts_with('t'))
        })
        .collect();
    let Some(kinds) = kinds.filter(|k| !k.is_empty()) else {
        return Ok(None);
    };
    let numbers = bytes(py, rows * columns, |mut out| {
        for piece in &pieces.arrays {
            let (here, rest) = out.split_at_mut(piece.len() * columns);
            for (i, kind) in kinds.iter().enumerate() {
                let column = piece.child(i).filter(|c| c.is_sound())?;
                // A piece of a table that does not begin at its start, or marks whole rows as not there, is rare.
                if column.length != piece.length || piece.offset != 0 || piece.there().is_some() {
                    return None;
                }
                if !here.is_empty() {
                    write(column, *kind, &mut here[i..], columns)?;
                }
            }
            out = rest;
        }
        Some(())
    })?;
    Ok(numbers.map(|numbers| Read::Table(numbers, rows, columns)))
}
