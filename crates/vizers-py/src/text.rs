//! Words, arrows and legends.

use std::ffi::CString;
use std::path::PathBuf;

use pyo3::exceptions::{PyIndexError, PyNotImplementedError, PyUserWarning, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;
use vizers::{
    Across, Align, Arrow, Artist, Axes, Body, Dart, Dropped, Edge, Family, Font, FontSize,
    Formulas, Ground, Handle, Legend, Panel, Spot, Text, Title, TitleLook, Up, View, Way, Weight,
};

use crate::Figure;
use crate::convert::{Painted, align, dash, fixed, size, wrong};
use crate::shapes::Surround;
use crate::signs::effects;
use crate::transform::{self, Transform};

/// Words as the core takes them: a mistake in a formula is an error here, and not a formula that stays as it was written.
pub struct Words(pub String);

impl<'py> FromPyObject<'_, 'py> for Words {
    type Error = PyErr;

    fn extract(obj: Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        let words: String = obj.extract()?;
        vizers::check_words(&words).map_err(wrong)?;
        Ok(Self(words))
    }
}

/// A font, or Inter and a warning if the computer does not have what was asked for, as matplotlib does.
pub fn family(py: Python<'_>, found: vizers::Result<Family>) -> PyResult<Family> {
    match found {
        Err(vizers::Error::NoFont(words)) => {
            warn(py, &words)?;
            Ok(Family::SANS)
        }
        found => found.map_err(wrong),
    }
}

pub fn warn(py: Python<'_>, words: &str) -> PyResult<()> {
    let words = CString::new(words).unwrap_or_default();
    PyErr::warn(py, &py.get_type::<PyUserWarning>(), &words, 2)
}

/// matplotlib's names of fonts for formulas.
fn formulas(name: &str) -> PyResult<Formulas> {
    Ok(match name {
        "dejavusans" | "stixsans" => Formulas::Sans,
        "dejavuserif" | "cm" | "stix" => Formulas::Serif,
        _ => {
            return Err(PyValueError::new_err(
                "math_fontfamily is 'dejavusans', 'dejavuserif', 'cm', 'stix' or 'stixsans'",
            ));
        }
    })
}

/// Sets one thing of a font. Gives `false` if it is not one of those.
pub fn font(font: &mut Font, key: &str, value: &Bound<'_, PyAny>) -> PyResult<bool> {
    match key {
        "font_size" => {
            font.size = Some(match value.extract::<String>() {
                Ok(name) => FontSize::parse(&name).map_err(wrong)?,
                Err(_) => FontSize::Points(size(value)?),
            });
        }
        "weight" => {
            font.weight = Some(match value.extract::<String>() {
                Ok(name) => Weight::parse(&name).map_err(wrong)?,
                Err(_) => Weight::of_number(value.extract()?),
            });
        }
        "slant" => {
            font.italic = Some(match value.extract::<String>()?.as_str() {
                "normal" => false,
                "italic" | "oblique" => true,
                _ => {
                    return Err(PyValueError::new_err(
                        "a style of letters is 'normal', 'italic' or 'oblique'",
                    ));
                }
            });
        }
        "variant" => {
            font.small_caps = Some(match value.extract::<String>()?.as_str() {
                "normal" => false,
                "small-caps" => true,
                _ => {
                    return Err(PyValueError::new_err(
                        "a variant of letters is 'normal' or 'small-caps'",
                    ));
                }
            });
        }
        "family" => {
            let names = match value.extract::<String>() {
                Ok(name) => vec![name],
                Err(_) => value.extract()?,
            };
            font.family = Some(family(value.py(), Family::of(&names))?);
        }
        "font_file" => {
            font.family = Some(Family::read(value.extract::<PathBuf>()?).map_err(wrong)?)
        }
        "formulas" => font.formulas = Some(formulas(&value.extract::<String>()?)?),
        "color" => font.color = Some(value.extract::<Painted>()?.0),
        "alpha" => font.alpha = value.extract()?,
        "effects" => font.effects = effects(value)?,
        _ => return Ok(false),
    }
    Ok(true)
}

pub fn across(value: &Bound<'_, PyAny>) -> PyResult<Across> {
    Ok(match value.extract::<String>()?.as_str() {
        "left" => Across::Left,
        "center" => Across::Center,
        "right" => Across::Right,
        _ => return Err(PyValueError::new_err("ha is 'left', 'center' or 'right'")),
    })
}

fn up(value: &Bound<'_, PyAny>) -> PyResult<Up> {
    Ok(match value.extract::<String>()?.as_str() {
        "top" => Up::Top,
        "center" | "center_baseline" => Up::Center,
        "baseline" => Up::Baseline,
        "bottom" => Up::Bottom,
        _ => {
            return Err(PyValueError::new_err(
                "va is 'top', 'center', 'baseline' or 'bottom'",
            ));
        }
    })
}

/// Degrees, or "horizontal" or "vertical".
pub fn turn(value: &Bound<'_, PyAny>) -> PyResult<f64> {
    match value.extract::<String>() {
        Ok(name) if name == "horizontal" => Ok(0.0),
        Ok(name) if name == "vertical" => Ok(90.0),
        Ok(name) => Err(PyValueError::new_err(format!("{name:?} is not a rotation"))),
        Err(_) => value.extract(),
    }
}

/// What is not known of a dict of matplotlib's.
fn unknown(of: &str, key: &str) -> PyErr {
    pyo3::exceptions::PyTypeError::new_err(format!("vizers does not have {key:?} of {of} yet"))
}

/// Where short lines stand under long ones.
fn lines(value: &Bound<'_, PyAny>) -> PyResult<f64> {
    Ok(match across(value)? {
        Across::Left => 0.0,
        Across::Center => 0.5,
        Across::Right => 1.0,
    })
}

fn some_panel(value: &Bound<'_, PyAny>) -> PyResult<Option<Panel>> {
    match value.is_none() {
        true => Ok(None),
        false => panel(value.cast::<PyDict>()?).map(Some),
    }
}

/// What a title has that is not usual. Says whether there is such a thing.
fn title_look(look: &mut TitleLook, key: &str, value: &Bound<'_, PyAny>) -> PyResult<bool> {
    match key {
        "x" => look.x = value.extract()?,
        "y" => look.y = value.extract()?,
        "up" => look.up = Some(up(value)?),
        "lines" => look.lines = Some(lines(value)?),
        "panel" => look.panel = some_panel(value)?,
        _ => return Ok(false),
    }
    Ok(true)
}

/// The title at the left or at the right, which is made when it is first asked for.
fn title_at<'a>(ax: &'a mut Axes, which: &str) -> &'a mut Title {
    let align = match which {
        "title_left" => Align::Left,
        _ => Align::Right,
    };
    let titles = &mut ax.more_titles;
    let i = titles.iter().position(|t| t.align == align);
    let i = i.unwrap_or_else(|| {
        let title = Title {
            align,
            ..Title::default()
        };
        titles.push(title);
        titles.len() - 1
    });
    &mut titles[i]
}

/// matplotlib's `bbox`.
pub fn panel(given: &Bound<'_, PyDict>) -> PyResult<Panel> {
    let mut panel = match given.get_item("boxstyle")? {
        Some(style) => match style.cast::<Surround>() {
            Ok(own) => Panel {
                frame: own.get().0.clone(),
                ..Panel::default()
            },
            Err(_) => Panel::parse(&style.extract::<String>()?).map_err(wrong)?,
        },
        None => Panel::default(),
    };
    for (key, value) in given {
        if value.is_none() {
            continue;
        }
        let key: String = key.extract()?;
        match key.as_str() {
            "boxstyle" => {}
            "facecolor" | "fc" => panel.fill = Some(value.extract::<Painted>()?.0),
            "edgecolor" | "ec" => panel.edge = Some(value.extract::<Painted>()?.0),
            "color" => {
                panel.fill = Some(value.extract::<Painted>()?.0);
                panel.edge = panel.fill;
            }
            "linewidth" | "lw" => panel.width = size(&value)?,
            "linestyle" | "ls" => panel.dash = dash(&value)?,
            "alpha" => panel.alpha = value.extract()?,
            // In matplotlib's points, where 10 is the usual size of letters.
            "pad" => panel.frame.pad = size(&value)? / 10.0,
            "path_effects" => panel.effects = effects(&value)?,
            _ => return Err(unknown("bbox", &key)),
        }
    }
    Ok(panel)
}

/// matplotlib's `arrowprops`. Without an `arrowstyle` it is an area with a head.
pub fn arrow(given: &Bound<'_, PyDict>) -> PyResult<Arrow> {
    let mut arrow = Arrow::default();
    let get = |key: &str| -> PyResult<Option<Bound<'_, PyAny>>> {
        Ok(given.get_item(key)?.filter(|v| !v.is_none()))
    };
    if let Some(scale) = get("mutation_scale")? {
        arrow.size = Some(size(&scale)?);
    }
    let number = |key: &str, usual: f64| get(key)?.map_or(Ok(usual), |v| size(&v));
    let style = get("arrowstyle")?;
    arrow.body = match &style {
        Some(style) => {
            let style: String = style.extract()?;
            Body::parse(&style, arrow.size.unwrap_or(20.0)).map_err(wrong)?
        }
        None => {
            let width = number("width", 3.0)?;
            Body::Dart(Dart {
                tail: [width; 3],
                head: [number("headwidth", 11.0)?, number("headlength", 10.0)?],
                ..Dart::default()
            })
        }
    };
    let filled = matches!(arrow.body, Body::Dart(_));
    for (key, value) in given {
        if value.is_none() {
            continue;
        }
        let key: String = key.extract()?;
        match key.as_str() {
            "arrowstyle" | "mutation_scale" => {}
            "width" | "headwidth" | "headlength" | "shrink" if style.is_none() => {
                if key == "shrink" {
                    arrow.shrink = size(&value)?;
                }
            }
            "connectionstyle" => {
                arrow.way = Way::parse(&value.extract::<String>()?).map_err(wrong)?;
            }
            "color" => arrow.color = Some(value.extract::<Painted>()?.0),
            "facecolor" | "fc" => {
                let color = Some(value.extract::<Painted>()?.0);
                if filled {
                    arrow.color = color;
                } else {
                    arrow.fill = color;
                }
            }
            "edgecolor" | "ec" => {
                let color = Some(value.extract::<Painted>()?.0);
                if filled {
                    arrow.edge = color;
                } else {
                    arrow.color = color;
                }
            }
            "linewidth" | "lw" => arrow.width = Some(size(&value)?),
            "linestyle" | "ls" => arrow.dash = dash(&value)?,
            "alpha" => arrow.alpha = value.extract()?,
            "shrinkA" => arrow.gaps[0] = size(&value)?,
            "shrinkB" => arrow.gaps[1] = size(&value)?,
            "path_effects" => arrow.effects = effects(&value)?,
            "relpos" => arrow.start = value.extract()?,
            "patchA" => arrow.keeps_off[0] = transform::region(&value)?,
            "patchB" => arrow.keeps_off[1] = transform::region(&value)?,
            _ => return Err(unknown("arrowprops", &key)),
        }
    }
    Ok(arrow)
}

/// Sets one thing of words that are an artist, or that stand on the figure.
fn set_text(a: &mut Text, key: &str, value: &Bound<'_, PyAny>) -> PyResult<bool> {
    match key {
        "words" => a.words = value.extract::<Words>()?.0,
        "place" => {
            let [x, y]: [f64; 2] = value.extract()?;
            match &mut a.at {
                Some(spot) => spot.at = [x, y, spot.at[2]],
                None => a.at = Some([x, y].into()),
            }
        }
        "across" => a.across = Some(across(value)?),
        "up" => a.up = Some(up(value)?),
        "lines" => {
            a.lines = Some(lines(value)?);
        }
        "turn" => a.turn = turn(value)?,
        "wrap" => a.wrap = value.extract()?,
        "turn_mode" => {
            a.turn_at_place = match value.extract::<String>()?.as_str() {
                "anchor" => true,
                "default" => false,
                _ => {
                    return Err(PyValueError::new_err(
                        "rotation_mode is 'default' or 'anchor'",
                    ));
                }
            }
        }
        "turn_in_data" => a.turn_in_data = value.extract()?,
        "along" => a.along = value.extract()?,
        "only_inside" => a.only_inside = value.extract()?,
        "about" => {
            let [x, y]: [f64; 2] = value.extract()?;
            if let Some(spot) = &mut a.about {
                spot.at = [x, y, spot.at[2]];
            }
        }
        "transform" => a.common.transform = transform::transform(value)?,
        "clip_on" | "clip_box" | "clip_path" => {
            return transform::clipping(&mut a.common.clipping, key, value);
        }
        "panel_effects" => match &mut a.panel {
            Some(panel) => panel.effects = effects(value)?,
            None => return Err(PyValueError::new_err("these words have no frame")),
        },
        "arrow_effects" => match &mut a.arrow {
            Some(arrow) => arrow.effects = effects(value)?,
            None => return Err(PyValueError::new_err("this has no arrow")),
        },
        "panel" => a.panel = Some(panel(value.cast::<PyDict>()?)?),
        "arrow" => a.arrow = Some(arrow(value.cast::<PyDict>()?)?),
        // That of the artist, which fades its frame and its arrow too.
        "alpha" => a.common.alpha = value.extract()?,
        "zorder" => a.common.zorder = value.extract()?,
        "visible" => a.common.visible = value.extract()?,
        _ => return font(&mut a.font, key, value),
    }
    Ok(true)
}

pub fn text(
    artist: &mut (dyn Artist + 'static),
    key: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    match artist.get_mut::<Text>() {
        Some(a) => set_text(a, key, value),
        None => Ok(false),
    }
}

/// A place on an axis: a number, or one of its names.
#[derive(FromPyObject)]
pub enum Coordinate {
    Number(f64),
    Name(String),
}

/// Numbers of a place, and what they mean.
pub type Place<'py> = (Coordinate, Coordinate, f64, Meaning<'py>, Meaning<'py>);

/// What a number of a place is counted in: a name of matplotlib's, or a transform of both numbers.
#[derive(FromPyObject)]
pub enum Meaning<'py> {
    Name(String),
    Through(PyRef<'py, Transform>),
}

impl Meaning<'_> {
    fn ground(&self) -> PyResult<Ground> {
        match self {
            Self::Name(name) => Ground::parse(name).map_err(wrong),
            Self::Through(way) => Ok(Ground::Through(way.0.shared())),
        }
    }
}

impl Figure {
    pub fn spot(&mut self, ax: usize, (x, y, z, of_x, of_y): Place<'_>) -> PyResult<Spot> {
        let ax = self.axes(ax)?;
        let mut number = |c, i| match c {
            Coordinate::Number(v) => v,
            Coordinate::Name(name) => ax.axis_mut(i).place_of(&name),
        };
        Ok(Spot {
            at: [number(x, 0), number(y, 1), z],
            of: [of_x.ground()?, of_y.ground()?],
        })
    }
}

pub fn missing() -> PyErr {
    PyIndexError::new_err("these words are not on the figure")
}

#[pymethods]
impl Figure {
    /// Words at a place, or about one: then `at` is where they stand, if that was asked for.
    #[pyo3(signature = (ax, words, place, at=None, about=false))]
    fn text(
        &mut self,
        ax: usize,
        words: Words,
        place: Place<'_>,
        at: Option<Place<'_>>,
        about: bool,
    ) -> PyResult<usize> {
        let place = self.spot(ax, place)?;
        let at = at.map(|p| self.spot(ax, p)).transpose()?;
        let ax = self.axes(ax)?;
        if about {
            ax.annotate(words.0, place).at = at;
        } else {
            ax.add(Text::new(words.0, place));
        }
        Ok(ax.artists.len() - 1)
    }

    /// Words on the figure itself. Gives their number.
    fn figure_text(&mut self, x: f64, y: f64, words: Words) -> usize {
        self.0.text(x, y, words.0);
        self.0.texts.len() - 1
    }

    fn set_figure_text(&mut self, i: usize, key: &str, value: &Bound<'_, PyAny>) -> PyResult<()> {
        let text = self.0.texts.get_mut(i).ok_or_else(missing)?;
        if let ("transform", Some(spot)) = (key, &mut text.at) {
            let way = transform::transform(value)?.unwrap_or(vizers::Transform::Figure(None));
            spot.of = [Ground::Through(way.shared()), Ground::Through(way.shared())];
            return Ok(());
        }
        known(set_text(text, key, value)?, key)
    }

    /// Sets one thing of the words that a chart or the figure has of itself: a title, the name of an axis, what is at its
    /// ticks, a legend.
    fn set_words(
        &mut self,
        which: &str,
        of: Option<usize>,
        key: &str,
        value: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        // The words of the figure, or of a part of it.
        if let Some((words, side, usual)) = self.heading(which, of)? {
            match key {
                "words" => *words = value.extract::<Words>()?.0,
                "align" => match side {
                    Some(side) => *side = align(&value.extract::<String>()?)?,
                    None => return known(false, key),
                },
                _ => return known(font(usual, key, value)?, key),
            }
            return Ok(());
        }
        if which == "figure_legend" {
            let legend = self.legend_of(of)?.as_mut().ok_or_else(missing)?;
            return legend_title(legend, key, value);
        }
        let ax = self.axes(of.ok_or_else(missing)?)?;
        if let Some(slot) = which.strip_prefix("legend") {
            let legend = match slot.parse::<usize>() {
                Ok(slot) => ax.more_legends.get_mut(slot),
                Err(_) => ax.legend.as_mut(),
            };
            return legend_title(legend.ok_or_else(missing)?, key, value);
        }
        match which {
            "title" => match key {
                "words" => ax.title = value.extract::<Words>()?.0,
                "align" => {
                    let side = value.extract::<Option<String>>()?;
                    ax.title_align = side.map(|side| align(&side)).transpose()?;
                }
                "gap" => ax.title_gap = value.extract()?,
                _ if title_look(&mut ax.title_look, key, value)? => {}
                _ => return known(font(&mut ax.title_font, key, value)?, key),
            },
            "title_left" | "title_right" => {
                let title = title_at(ax, which);
                match key {
                    "words" => title.words = value.extract::<Words>()?.0,
                    "gap" => title.gap = value.extract()?,
                    _ if title_look(&mut title.look, key, value)? => {}
                    _ => return known(font(&mut title.font, key, value)?, key),
                }
            }
            "xlabel" | "ylabel" | "zlabel" => {
                let i = usize::from(which.as_bytes()[0] - b'x');
                let flat = ax.view == View::Flat;
                let axis = ax.axis_mut(i);
                match key {
                    "words" => axis.label = value.extract::<Words>()?.0,
                    "align" => axis.label_align = align(&value.extract::<String>()?)?,
                    // matplotlib has four points by itself.
                    "gap" => axis.label_gap = value.extract::<f64>()? - 4.0,
                    "turn" if i == 1 => axis.label_turn = Some(turn(value)?),
                    "lines" => axis.label_lines = lines(value)?,
                    "panel" | "at" if !flat => {
                        return Err(PyNotImplementedError::new_err(
                            "the names of a polar and of a 3D chart have neither a frame nor a place of their own",
                        ));
                    }
                    "panel" => axis.label_panel = some_panel(value)?,
                    "at" => axis.label_at = value.extract()?,
                    _ => return known(font(&mut axis.label_font, key, value)?, key),
                }
            }
            "xticks" | "yticks" | "zticks" => {
                let i = usize::from(which.as_bytes()[0] - b'x');
                return known(font(&mut ax.axis_mut(i).tick_font, key, value)?, key);
            }
            _ => return Err(PyValueError::new_err(format!("no words {which:?}"))),
        }
        Ok(())
    }

    /// Gives the words back.
    fn words(&mut self, which: &str, of: Option<usize>) -> PyResult<String> {
        if let Some((words, ..)) = self.heading(which, of)? {
            return Ok(words.clone());
        }
        let title = |legend: Option<&Legend>| legend.map(|l| l.title.clone()).ok_or_else(missing);
        if which == "figure_legend" {
            return title(self.legend_of(of)?.as_ref());
        }
        let ax = self.axes(of.ok_or_else(missing)?)?;
        if let Some(slot) = which.strip_prefix("legend") {
            return title(match slot.parse::<usize>() {
                Ok(slot) => ax.more_legends.get(slot),
                Err(_) => ax.legend.as_ref(),
            });
        }
        Ok(match which {
            "title" => &ax.title,
            "title_left" | "title_right" => &title_at(ax, which).words,
            "xlabel" => &ax.x.label,
            "ylabel" => &ax.y.label,
            _ => &ax.z.label,
        }
        .clone())
    }

    /// A legend of a chart, or without `ax` one of the whole figure or of a part of it. Each handle is a name
    /// and what stands before it. `slot` is the number of one that a chart has besides its first.
    #[pyo3(signature = (ax, place, options, handles=None, panel=None, slot=None))]
    fn set_legend(
        slf: &Bound<'_, Self>,
        ax: Option<usize>,
        place: &str,
        options: &Bound<'_, PyDict>,
        handles: Option<Vec<(Words, Bound<'_, PyAny>)>>,
        panel: Option<usize>,
        slot: Option<usize>,
    ) -> PyResult<()> {
        let mut legend = Legend::named(place).map_err(wrong)?;
        if let Some(handles) = handles {
            let mut all = Vec::new();
            for (Words(label), of) in handles {
                let sample = crate::nests::sample(&of, slf, ax)?;
                all.push(Handle { label, sample });
            }
            legend.handles = Some(all);
        }
        for (key, value) in options {
            let key: String = key.extract()?;
            match key.as_str() {
                "anchor" => {
                    let at: Vec<f64> = value.extract()?;
                    let anchor = match at[..] {
                        [x, y] => [x, y],
                        // The corner of a box that the legend is in.
                        [x, y, w, h] => {
                            let part = |a| match a {
                                Align::Left => 0.0,
                                Align::Center => 0.5,
                                Align::Right => 1.0,
                            };
                            let (a, b) = legend.inside.unwrap_or((Align::Left, Align::Left));
                            [x + w * part(a), y + h * (1.0 - part(b))]
                        }
                        _ => {
                            let message = "bbox_to_anchor is two numbers, or four";
                            return Err(PyValueError::new_err(message));
                        }
                    };
                    legend.anchor = Some(anchor);
                    legend.inside.get_or_insert((Align::Left, Align::Left));
                }
                "columns" => legend.columns = Some(value.extract::<usize>()?.max(1)),
                "reversed" => legend.reversed = value.extract()?,
                "title" => legend.title = value.extract::<Words>()?.0,
                "effects" => legend.effects = effects(&value)?,
                "framed" => legend.bare = !value.extract::<bool>()?,
                "fill" => legend.fill = Some(fixed(&value)?),
                "opacity" => legend.opacity = value.extract()?,
                "edge" => legend.edge = Some(fixed(&value)?).filter(|c| c.a > 0),
                "colors" => {
                    let colors: Vec<Painted> = value.extract()?;
                    legend.colors = colors.into_iter().map(|c| c.0).collect();
                }
                "rows" => legend.spacing.rows = value.extract()?,
                "column_gap" => legend.spacing.columns = value.extract()?,
                "sample" => legend.spacing.sample = value.extract()?,
                "outside" => {
                    legend.outside = Some(match value.extract::<String>()?.as_str() {
                        "left" => Edge::Left,
                        "right" => Edge::Right,
                        "upper" => Edge::Above,
                        _ => Edge::Below,
                    });
                }
                "shadow" => {
                    let usual = Dropped::default();
                    let (color, alpha, by): (Option<Painted>, Option<f64>, Option<[f64; 2]>) =
                        value.extract()?;
                    let color = color.map(|c| c.0);
                    legend.shadow = Some(Dropped {
                        color,
                        alpha: alpha.unwrap_or(usual.alpha),
                        by: by.unwrap_or(usual.by),
                    });
                }
                "zorder" => legend.zorder = value.extract()?,
                "sample_high" => legend.spacing.high = value.extract()?,
                "beside" => legend.spacing.beside = value.extract()?,
                "around" => legend.spacing.around = value.extract()?,
                _ => match key.strip_prefix("title_") {
                    Some(key) => known(font(&mut legend.title_font, key, &value)?, key)?,
                    None => known(font(&mut legend.font, &key, &value)?, &key)?,
                },
            }
        }
        let mut figure = slf.borrow_mut();
        match ax {
            Some(ax) => match slot {
                None => figure.axes(ax)?.legend = Some(legend),
                Some(slot) => {
                    let kept = figure.axes(ax)?.more_legends.get_mut(slot);
                    *kept.ok_or_else(missing)? = legend;
                }
            },
            None => *figure.legend_of(panel)? = Some(legend),
        }
        Ok(())
    }
}

/// What a title of the figure is: its words, their side if they have a choice, and their letters.
type Heading<'a> = (&'a mut String, Option<&'a mut Align>, &'a mut Font);

impl Figure {
    /// The title, or the label under or beside all charts, of the figure or of a part of it.
    fn heading(&mut self, which: &str, panel: Option<usize>) -> PyResult<Option<Heading<'_>>> {
        let axis = match which {
            "suptitle" => None,
            "supxlabel" => Some(0),
            "supylabel" => Some(1),
            _ => return Ok(None),
        };
        let (title, side, font, labels, fonts) = match panel {
            Some(i) => {
                let p = self.panel(i)?;
                (
                    &mut p.title,
                    &mut p.title_align,
                    &mut p.title_font,
                    &mut p.labels,
                    &mut p.label_fonts,
                )
            }
            None => {
                let f = &mut self.0;
                (
                    &mut f.title,
                    &mut f.title_align,
                    &mut f.title_font,
                    &mut f.labels,
                    &mut f.label_fonts,
                )
            }
        };
        Ok(Some(match axis {
            None => (title, Some(side), font),
            Some(i) => (&mut labels[i], None, &mut fonts[i]),
        }))
    }

    fn legend_of(&mut self, panel: Option<usize>) -> PyResult<&mut Option<Legend>> {
        Ok(match panel {
            Some(i) => &mut self.panel(i)?.legend,
            None => &mut self.0.legend,
        })
    }
}

fn legend_title(legend: &mut Legend, key: &str, value: &Bound<'_, PyAny>) -> PyResult<()> {
    if key == "words" {
        legend.title = value.extract::<Words>()?.0;
        return Ok(());
    }
    known(font(&mut legend.title_font, key, value)?, key)
}

pub fn known(known: bool, key: &str) -> PyResult<()> {
    if known {
        return Ok(());
    }
    Err(PyValueError::new_err(format!("words have no {key:?}")))
}
