//! Lines at limits, spans, filled areas, arrows, labels of bars and pies, tables, and patterns.

use pyo3::exceptions::{PyIndexError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;
use vizers::{
    Area, ArrowHalf, Arrows, Artist, BarLabels, Bars, Boxes, Color, Contours, Endless, ErrorBars,
    Guide, Hatch, KeyGround, KeySide, Line, MarkerStyle, Paint, Patch, Patches, PieLabels, Pointer,
    Scatter, Segments, Stairs, Stems, Table, TableCell, TablePlace, Toward, Violins, Wedge,
    Written,
};

use crate::convert::{Floats, Painted, Values, dash, fixed, paints, size, wrong};
use crate::text::{Words, across, font, known, turn};
use crate::{Figure, added};

pub const CLEAR: Color = Color {
    r: 0,
    g: 0,
    b: 0,
    a: 0,
};

/// The colour of a line around something. It keeps the width that may have been given before it.
pub fn set_edge(edge: &mut Option<(Color, f64)>, value: &Bound<'_, PyAny>) -> PyResult<()> {
    *edge = Some((fixed(value)?, edge.map_or(1.0, |e| e.1)));
    Ok(())
}

/// Its width, which may be given before there is a colour.
pub fn set_edge_width(edge: &mut Option<(Color, f64)>, value: &Bound<'_, PyAny>) -> PyResult<()> {
    edge.get_or_insert((CLEAR, 1.0)).1 = size(value)?;
    Ok(())
}

pub fn hatch(value: &Bound<'_, PyAny>) -> PyResult<Option<Hatch>> {
    let signs: Option<String> = value.extract()?;
    let signs = signs.filter(|s| !s.is_empty());
    signs.map(|s| Hatch::parse(&s).map_err(wrong)).transpose()
}

/// One pattern for all, or one for each.
pub fn hatches(value: &Bound<'_, PyAny>) -> PyResult<Vec<Option<Hatch>>> {
    if value.is_none() || value.extract::<String>().is_ok() {
        return Ok(vec![hatch(value)?]);
    }
    value.try_iter()?.map(|v| hatch(&v?)).collect()
}

/// The colours and the edge of a marker.
pub fn set_markers(look: &mut MarkerStyle, key: &str, value: &Bound<'_, PyAny>) -> PyResult<bool> {
    let seen = |value: &Bound<'_, PyAny>| -> PyResult<Option<Paint>> {
        let paint = value.extract::<Painted>()?.0;
        Ok(Some(paint).filter(|p| !matches!(p, Paint::Fixed(c) if c.a == 0)))
    };
    match key {
        "marker_fill" => {
            look.fill = seen(value)?;
            look.hollow = look.fill.is_none();
        }
        "marker_edge" => match seen(value)? {
            Some(paint) => look.edge = Some(paint),
            None => look.edge_width = Some(0.0),
        },
        "marker_edge_width" => look.edge_width = Some(size(value)?),
        _ => return Ok(false),
    }
    Ok(true)
}

/// Where an artist keeps its patterns: several that are taken in turn, or one.
enum Patterns<'a> {
    Each(&'a mut Vec<Option<Hatch>>),
    One(&'a mut Option<Hatch>),
}

macro_rules! with_patterns {
    ($find:ident) => {
        $find!(
            Bars: hatches Each, Boxes: hatches Each, Violins: hatches Each, Contours: hatches Each,
            Scatter: hatches Each, Area: hatch One, Wedge: hatch One, Guide: hatch One, Patches: hatch One,
            Patch: hatch One, Stairs: hatch One
        );
    };
}

fn patterns_of<'a>(artist: &'a mut (dyn Artist + 'static)) -> Option<Patterns<'a>> {
    macro_rules! find {
        ($($kind:ty: $field:ident $how:ident),*) => {
            $(if artist.get::<$kind>().is_some() {
                return artist.get_mut::<$kind>().map(|a| Patterns::$how(&mut a.$field));
            })*
        };
    }
    with_patterns!(find);
    None
}

/// The patterns that an artist has.
pub fn hatches_of(artist: &(dyn Artist + 'static)) -> Vec<Option<Hatch>> {
    macro_rules! read {
        ($($kind:ty: $field:ident $how:ident),*) => {
            $(if let Some(a) = artist.get::<$kind>() {
                return read!(@$how a.$field);
            })*
        };
        (@Each $all:expr) => { $all.clone() };
        (@One $one:expr) => { vec![$one.clone()] };
    }
    with_patterns!(read);
    Vec::new()
}

/// Patterns and their colours, for all that can have one. Either may come first.
pub fn patterns(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    if !matches!(key, "hatch" | "hatch_color") {
        return Ok(false);
    }
    let count = artist.get::<Bars>().map(|bars| bars.x.len());
    let Some(place) = patterns_of(artist) else {
        return Ok(false);
    };
    let old: Vec<Option<Hatch>> = match &place {
        Patterns::Each(all) => all.to_vec(),
        Patterns::One(one) => vec![(*one).clone()],
    };
    let turn = |i: usize| old.get(i % old.len().max(1)).cloned().flatten();
    let new: Vec<Option<Hatch>> = if key == "hatch" {
        let given = hatches(value)?;
        let n = given.len().max(old.len());
        (0..n)
            .map(|i| {
                let signs = given[i % given.len()].clone()?;
                Some(match turn(i).and_then(|h| h.color) {
                    Some(color) => signs.colored(color),
                    None => signs,
                })
            })
            .collect()
    } else {
        let colors: Vec<vizers::Color> = match value.extract::<Painted>() {
            _ if value.is_none() => Vec::new(),
            Ok(_) => vec![fixed(value)?],
            Err(_) => {
                let all = value.try_iter()?;
                all.map(|c| fixed(&c?)).collect::<PyResult<_>>()?
            }
        };
        let none = Hatch::parse("").map_err(wrong)?;
        (0..colors.len().max(old.len()))
            .map(|i| {
                let mut hatch = turn(i).unwrap_or(none.clone());
                hatch.color = colors.get(i % colors.len().max(1)).copied();
                Some(hatch)
            })
            .collect()
    };
    if let Some(n) = count.filter(|n| new.len() > 1 && new.len() != *n) {
        return Err(PyValueError::new_err(format!(
            "{} hatches for {n} bars: give one for all or one for each",
            new.len()
        )));
    }
    match place {
        Patterns::Each(all) => *all = new,
        Patterns::One(one) => *one = new.into_iter().next().flatten(),
    }
    Ok(true)
}

pub fn guides(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    if let Some(a) = artist.get_mut::<Endless>() {
        match key {
            "color" => a.color = Some(value.extract::<Painted>()?.0),
            "width" => a.width = Some(size(value)?),
            "dash" => a.dash = Some(dash(value)?),
            _ => return Ok(false),
        }
        return Ok(true);
    }
    let Some(a) = artist.get_mut::<Guide>() else {
        return Ok(false);
    };
    match key {
        "color" => a.color = Some(value.extract::<Painted>()?.0),
        "width" => a.width = Some(size(value)?),
        "dash" => a.dash = Some(dash(value)?),
        "part" => a.part = value.extract()?,
        "edge" => a.edge = Some(fixed(value)?).filter(|c| c.a > 0),
        "hollow" => {
            if value.extract()? {
                a.color = Some(Paint::Fixed(CLEAR));
            }
        }
        "ends" => {
            let (from, to): (f64, Option<f64>) = value.extract()?;
            (a.from, a.to) = (from, to.or(a.to));
        }
        _ => return Ok(false),
    }
    Ok(true)
}

pub fn segments(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<Segments>() else {
        return Ok(false);
    };
    match key {
        "color" => a.colors = vec![value.extract::<Painted>()?.0],
        "colors" => drop(a.colors(paints(value)?).map_err(wrong)?.common.clone()),
        "width" => {
            let widths = match size(value) {
                Ok(one) => vec![one],
                Err(_) => value.extract::<Floats>()?.0,
            };
            a.widths(widths).map_err(wrong)?;
        }
        "dash" => {
            a.dashes(vec![dash(value)?]).map_err(wrong)?;
        }
        "dashes" => {
            let all = value.try_iter()?.map(|v| dash(&v?));
            a.dashes(all.collect::<PyResult<_>>()?).map_err(wrong)?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

pub fn patches(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<Patches>() else {
        return Ok(false);
    };
    match key {
        "color" => a.colors = vec![value.extract::<Painted>()?.0],
        "colors" => drop(a.colors(paints(value)?).map_err(wrong)?.common.clone()),
        "edge" => set_edge(&mut a.edge, value)?,
        "edge_width" => set_edge_width(&mut a.edge, value)?,
        "dash" => a.dash = dash(value)?,
        "hollow" => a.hollow = value.extract()?,
        _ => return Ok(false),
    }
    Ok(true)
}

pub fn pointer(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<Pointer>() else {
        return Ok(false);
    };
    match key {
        "color" => a.arrow.color = Some(value.extract::<Painted>()?.0),
        "edge" => a.arrow.edge = Some(value.extract::<Painted>()?.0),
        "width" => a.arrow.width = Some(size(value)?),
        "dash" => a.arrow.dash = dash(value)?,
        "sizes" => a.sizes = value.extract()?,
        "half" => {
            a.half = match value.extract::<String>()?.as_str() {
                "full" => None,
                "left" => Some(ArrowHalf::Left),
                "right" => Some(ArrowHalf::Right),
                _ => {
                    return Err(PyValueError::new_err(
                        "the shape of an arrow is 'full', 'left' or 'right'",
                    ));
                }
            }
        }
        "head_inside" => a.head_inside = value.extract()?,
        "place" => {
            let [x, y, dx, dy]: [f64; 4] = value.extract()?;
            (a.from, a.by) = ([x, y], [dx, dy]);
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// The words of a pie, one by one: the value is the number of the word, whether it is a share, and what is set.
pub fn pie_labels(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<PieLabels>() else {
        return Ok(false);
    };
    match key {
        "turned" => a.turned = value.extract()?,
        "one" => {
            type One<'py> = (usize, bool, String, Bound<'py, PyAny>);
            let (i, share, key, value): One = value.extract()?;
            let word = a.words.get_mut(i).ok_or_else(missing)?;
            let (words, look) = if share {
                (&mut word.share, &mut word.share_font)
            } else {
                (&mut word.name, &mut word.name_font)
            };
            if key == "words" {
                *words = value.extract::<Words>()?.0;
            } else {
                known(font(look, &key, &value)?, &key)?;
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

fn missing() -> PyErr {
    PyIndexError::new_err("there is no such thing in this chart")
}

pub fn table(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(a) = artist.get_mut::<Table>() else {
        return Ok(false);
    };
    let names = a.names;
    let set_cell = |cell: &mut TableCell, key: &str, value: &Bound<'_, PyAny>| -> PyResult<()> {
        match key {
            "words" => cell.words = value.extract::<Words>()?.0,
            "fill" => cell.fill = Some(value.extract::<Painted>()?.0),
            "align" => cell.align = Some(across(value)?),
            _ => known(font(&mut cell.font, key, value)?, key)?,
        }
        Ok(())
    };
    match key {
        "row_names" => {
            let names = value.extract::<Vec<Words>>()?.into_iter().map(|w| w.0);
            a.row_names(names).map_err(wrong)?;
        }
        "column_names" => {
            let names = value.extract::<Vec<Words>>()?.into_iter().map(|w| w.0);
            a.column_names(names).map_err(wrong)?;
        }
        "widths" => a.widths = value.extract::<Floats>()?.0,
        "scale" => a.scale = value.extract()?,
        "lines" => a.lines = value.extract()?,
        "at" => {
            a.at = match value.extract::<[f64; 4]>() {
                Ok(at) => TablePlace::Box(at),
                Err(_) => match value.extract::<String>()?.as_str() {
                    "bottom" => TablePlace::Below,
                    "top" => TablePlace::Above,
                    place => {
                        let part = |names: [&str; 2]| {
                            let has = names.map(|n| place.contains(n));
                            0.5 - 0.5 * f64::from(u8::from(has[0]))
                                + 0.5 * f64::from(u8::from(has[1]))
                        };
                        let (x, y) = (part(["left", "right"]), part(["upper", "lower"]));
                        let down = part(["top", "bottom"]);
                        TablePlace::Inside(x, if down == 0.5 { y } else { down })
                    }
                },
            }
        }
        // For one cell, counted with the names as matplotlib does: -1 is the column of the names of the rows.
        "cell" => {
            type One<'py> = (usize, isize, String, Bound<'py, PyAny>);
            let (row, column, key, value): One = value.extract()?;
            let column = column + isize::from(names[1]);
            let cell = usize::try_from(column).ok().and_then(|c| a.cell(row, c));
            set_cell(cell.ok_or_else(missing)?, &key, &value)?;
        }
        // For all cells of the values, or of the names of rows or columns.
        "cells" | "row_cells" | "column_cells" => {
            let (key2, value): (String, Bound<'_, PyAny>) = value.extract()?;
            for (i, row) in a.rows.iter_mut().enumerate() {
                for (k, cell) in row.iter_mut().enumerate() {
                    let (top, left) = (names[0] && i == 0, names[1] && k == 0);
                    let which = match (top, left) {
                        (true, true) => continue,
                        (true, false) => "column_cells",
                        (false, true) => "row_cells",
                        _ => "cells",
                    };
                    if which == key {
                        set_cell(cell, &key2, &value)?;
                    }
                }
            }
        }
        "color" => a.font.color = Some(value.extract::<Painted>()?.0),
        _ => return font(&mut a.font, key, value),
    }
    Ok(true)
}

fn written(format: &str) -> PyResult<Written> {
    Written::parse(format, &["x"]).map_err(wrong)
}

#[pymethods]
impl Figure {
    /// A line across the chart, or up if `upright`, and with `to` the band between two values.
    #[pyo3(signature = (ax, upright, from, to=None))]
    fn guide(
        &mut self,
        ax: usize,
        upright: bool,
        from: Values,
        to: Option<Values>,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        let mut at = |v: Values| -> PyResult<f64> {
            let value = match &v.0 {
                vizers::Data::Numbers(v) | vizers::Data::Dates(v, _) => v.first().copied(),
                vizers::Data::Names(v) => {
                    let axis = ax.axis_mut(usize::from(!upright));
                    v.first().map(|n| axis.place_of(n))
                }
            };
            value.ok_or_else(|| PyValueError::new_err("a line has one place"))
        };
        let (from, to) = (at(from)?, to.map(at).transpose()?);
        match (upright, to) {
            (false, None) => ax.axhline(from),
            (true, None) => ax.axvline(from),
            (false, Some(to)) => ax.axhspan(from, to),
            (true, Some(to)) => ax.axvspan(from, to),
        };
        Ok(added(ax))
    }

    #[pyo3(signature = (ax, through, point=None, slope=None))]
    fn endless(
        &mut self,
        ax: usize,
        through: [f64; 2],
        point: Option<[f64; 2]>,
        slope: Option<f64>,
    ) -> PyResult<usize> {
        let way = match (point, slope) {
            (Some(point), None) => Toward::Point(point),
            (None, Some(slope)) => Toward::Slope(slope),
            _ => {
                return Err(PyValueError::new_err(
                    "axline takes a second point or a slope, one of both",
                ));
            }
        };
        let ax = self.axes(ax)?;
        ax.axline(through, way).map_err(wrong)?;
        Ok(added(ax))
    }

    fn segments(
        &mut self,
        ax: usize,
        upright: bool,
        at: Values,
        from: Floats,
        to: Floats,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        if upright {
            ax.vlines(at.0, from.0, to.0).map_err(wrong)?;
        } else {
            ax.hlines(at.0, from.0, to.0).map_err(wrong)?;
        }
        Ok(added(ax))
    }

    fn fill(&mut self, ax: usize, x: Values, y: Values) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.fill(x.0, y.0).map_err(wrong)?;
        Ok(added(ax))
    }

    fn broken_bar(
        &mut self,
        ax: usize,
        pieces: Vec<(f64, f64)>,
        low: f64,
        high: f64,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.broken_barh(pieces, low, high);
        Ok(added(ax))
    }

    fn pointer(&mut self, ax: usize, x: f64, y: f64, dx: f64, dy: f64) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.arrow(x, y, dx, dy);
        Ok(added(ax))
    }

    /// Writes on the bars of an artist, or at their ends, and gives what is written.
    fn bar_labels(
        &mut self,
        ax: usize,
        artist: usize,
        words: Option<Vec<Option<String>>>,
        options: &Bound<'_, PyDict>,
    ) -> PyResult<Vec<String>> {
        let bars = self.axes(ax)?.artist::<Bars>(artist);
        let bars = bars.ok_or_else(|| PyValueError::new_err("these are no bars"))?;
        let mut labels = BarLabels::new();
        labels.words = words.unwrap_or_default();
        for (key, value) in options {
            match key.extract::<String>()?.as_str() {
                "format" => labels.format = written(&value.extract::<String>()?)?,
                "on_bars" => labels.on_bars = value.extract()?,
                "gaps" => labels.gaps = value.extract::<Floats>()?.0,
                "turn" => labels.turn = Some(turn(&value)?),
                key => known(font(&mut labels.font, key, &value)?, key)?,
            }
        }
        let all: Vec<String> = (0..bars.x.len())
            .map(|i| bars.words_of(&labels, i))
            .collect();
        for words in &all {
            vizers::check_words(words).map_err(wrong)?;
        }
        bars.labels(labels).map_err(wrong)?;
        Ok(all)
    }

    /// How uncertain the bars of an artist are, down and up. Gives the number of the artist that shows it.
    fn bar_errors(
        &mut self,
        ax: usize,
        artist: usize,
        down: Floats,
        up: Floats,
    ) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        ax.bar_errors(artist, &down.0, &up.0).map_err(wrong)?;
        Ok(added(ax))
    }

    /// How high the bars of an artist are.
    fn bar_values(&mut self, ax: usize, artist: usize) -> PyResult<Vec<f64>> {
        let bars = self.axes(ax)?.artist::<Bars>(artist);
        let bars = bars.ok_or_else(|| PyValueError::new_err("these are no bars"))?;
        Ok(bars.height.clone())
    }

    /// More words on wedges. Gives the number of their artist, and the words. A text with braces is a format for the value
    /// (`absval`) and the share (`frac`) of each.
    fn pie_label(
        &mut self,
        ax: usize,
        wedges: Vec<usize>,
        words: &Bound<'_, PyAny>,
        values: Floats,
        distance: f64,
    ) -> PyResult<(usize, Vec<String>)> {
        let ax = self.axes(ax)?;
        let words = match words.extract::<String>() {
            Err(_) => words
                .extract::<Vec<Words>>()?
                .into_iter()
                .map(|w| w.0)
                .collect(),
            Ok(format) => {
                let format = Written::parse(&format, &["absval", "frac"]).map_err(wrong)?;
                let mut all = Vec::new();
                for (i, value) in wedges.iter().zip(&values.0) {
                    let wedge = ax.artist::<Wedge>(*i).ok_or_else(missing)?;
                    let share = wedge.share();
                    all.push(format.write_all(&|n| if n == "frac" { share } else { *value }));
                }
                all
            }
        };
        ax.pie_label(&wedges, words.clone(), distance)
            .map_err(wrong)?;
        Ok((added(ax), words))
    }

    fn table(&mut self, ax: usize, cells: Vec<Vec<Words>>) -> PyResult<usize> {
        let ax = self.axes(ax)?;
        let row = |row: Vec<Words>| row.into_iter().map(|w| w.0).collect();
        ax.table(cells.into_iter().map(row).collect())
            .map_err(wrong)?;
        Ok(added(ax))
    }

    /// How many rows and columns a table has, with its names, and whether it has names of rows.
    fn table_shape(&mut self, ax: usize, artist: usize) -> PyResult<(usize, usize, bool)> {
        let table = self.axes(ax)?.artist::<Table>(artist).ok_or_else(missing)?;
        let columns = table.rows.first().map_or(0, Vec::len);
        Ok((table.rows.len(), columns, table.names[1]))
    }

    fn cell_words(
        &mut self,
        ax: usize,
        artist: usize,
        row: usize,
        column: isize,
    ) -> PyResult<String> {
        let table = self.axes(ax)?.artist::<Table>(artist).ok_or_else(missing)?;
        let column = usize::try_from(column + isize::from(table.names[1])).ok();
        let cell = column
            .and_then(|c| table.cell(row, c))
            .ok_or_else(missing)?;
        Ok(cell.words.clone())
    }

    /// An arrow of a known size beside the chart, for arrows that are in it.
    fn arrow_key(
        &mut self,
        ax: usize,
        artist: usize,
        key_size: f64,
        words: Words,
        options: &Bound<'_, PyDict>,
    ) -> PyResult<()> {
        let arrows = self.axes(ax)?.artist::<Arrows>(artist);
        let arrows =
            arrows.ok_or_else(|| PyValueError::new_err("a key is for the arrows of quiver"))?;
        let mut key = vizers::ArrowKey::new(key_size, words.0);
        for (name, value) in options {
            match name.extract::<String>()?.as_str() {
                "at" => key.at = value.extract()?,
                "of" => {
                    key.of = match value.extract::<String>()?.as_str() {
                        "axes" => KeyGround::Chart,
                        "data" => KeyGround::Data,
                        "figure" => KeyGround::Figure,
                        _ => {
                            let message = "coordinates is 'axes', 'data' or 'figure'";
                            return Err(PyValueError::new_err(message));
                        }
                    }
                }
                "angle" => key.angle = value.extract()?,
                "gap" => key.gap = Some(size(&value)?),
                "arrow_color" => key.color = Some(value.extract::<Painted>()?.0),
                "side" => {
                    key.side = match value.extract::<String>()?.as_str() {
                        "N" => KeySide::Above,
                        "S" => KeySide::Below,
                        "E" => KeySide::Right,
                        "W" => KeySide::Left,
                        _ => return Err(PyValueError::new_err("labelpos is 'N', 'S', 'E' or 'W'")),
                    }
                }
                name => known(font(&mut key.font, name, &value)?, name)?,
            }
        }
        arrows.key(key);
        Ok(())
    }

    /// The colour of an artist, as Python writes it: `"C0"` is that of the first series.
    fn color_of(&mut self, ax: usize, artist: usize) -> PyResult<String> {
        let a = self.axes(ax)?.artists.get(artist).ok_or_else(missing)?;
        let first = |colors: &[Paint]| colors.first().copied();
        let own = [
            a.get::<Line>().and_then(|a| a.color),
            a.get::<Scatter>().and_then(|a| first(&a.colors)),
            a.get::<Bars>().and_then(|a| first(&a.colors)),
            a.get::<Area>().and_then(|a| a.color),
            a.get::<Patches>().and_then(|a| first(&a.colors)),
            a.get::<Segments>().and_then(|a| first(&a.colors)),
            a.get::<Stems>().and_then(|a| a.color),
            a.get::<Wedge>().and_then(|a| a.color),
            a.get::<ErrorBars>().and_then(|a| a.line.color),
            a.get::<Guide>().and_then(|a| a.color),
            a.get::<Endless>().and_then(|a| a.color),
        ];
        let own = own.into_iter().flatten().next();
        Ok(own.unwrap_or(Paint::Cycle(a.common().series)).to_string())
    }
}
