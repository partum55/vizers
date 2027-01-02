//! What new figures have: a style and matplotlib's `rcParams`. One description of a style, in a file or in a program, serves
//! Rust and Python.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::axes::Align;
use crate::backend::FileFormat;
use crate::color::{Color, Paint};
use crate::colormap::Colormap;
use crate::error::{Error, Result};
use crate::figure::{Background, Figure, Output};
use crate::font::{Font, FontSize};
use crate::grid::GridSpec;
use crate::sketch::Sketch;
use crate::style::{Dash, LegendLook, Look, Marker, Style};
use crate::text::{Family, Formulas};
use crate::value::Value;

/// matplotlib's settings that vizers lacks or has no use for, each with what it is set to there.
const LACKING: &str = include_str!("matplotlibrc");

/// Styles by the names that matplotlib gave them.
const NAMED: &str = include_str!("named.mplstyle");

/// Settings that vizers takes, and that change nothing here. Some are about windows and programs that it does without, and
/// the rest ask for what it does anyway: it makes room for words, cuts off nothing, and writes real minus signs.
const IDLE: [&str; 43] = [
    "_internal.",
    "agg.",
    "animation.bitrate",
    "animation.codec",
    "animation.convert_",
    "animation.ffmpeg_",
    "animation.frame_format",
    "animation.writer",
    "axes.axisbelow",
    "axes.unicode_minus",
    "backend",
    "date.epoch",
    "docstring.",
    "figure.autolayout",
    "figure.constrained_layout.",
    "figure.edgecolor",
    "figure.max_open_warning",
    "figure.raise_window",
    "image.composite_image",
    "image.resample",
    "interactive",
    "keymap.",
    "lines.antialiased",
    "macosx.",
    "patch.antialiased",
    "path.chunksize",
    "path.simplify",
    "path.snap",
    "pcolormesh.snap",
    "pdf.",
    "pgf.",
    "ps.",
    "savefig.bbox",
    "savefig.directory",
    "savefig.edgecolor",
    "savefig.orientation",
    "savefig.pad_inches",
    "text.antialiased",
    "text.hinting",
    "text.kerning_factor",
    "tk.",
    "toolbar",
    "webagg.",
];

/// The names of our own things that a style can change, beside matplotlib's.
const OWN: [&str; 15] = [
    "paper",
    "ink",
    "muted",
    "grid",
    "axis_line",
    "values",
    "colors",
    "text_size",
    "title_size",
    "line_width",
    "marker_size",
    "halo",
    "bar_width",
    "colormap",
    "diverging",
];

/// matplotlib's names for the parts of a style.
const STYLED: [&str; 66] = [
    "axes.edgecolor",
    "axes.facecolor",
    "axes.grid",
    "axes.grid.axis",
    "axes.labelcolor",
    "axes.labelsize",
    "axes.labelweight",
    "axes.linewidth",
    "axes.prop_cycle",
    "axes.spines.bottom",
    "axes.spines.left",
    "axes.spines.right",
    "axes.spines.top",
    "axes.titlecolor",
    "axes.titlelocation",
    "axes.titlepad",
    "axes.titlesize",
    "axes.titleweight",
    "axes.titley",
    "contour.negative_linestyle",
    "figure.labelsize",
    "figure.labelweight",
    "figure.titlesize",
    "figure.titleweight",
    "font.family",
    "font.monospace",
    "font.sans-serif",
    "font.serif",
    "font.size",
    "font.style",
    "font.variant",
    "font.weight",
    "grid.alpha",
    "grid.color",
    "grid.linestyle",
    "grid.linewidth",
    "image.cmap",
    "legend.edgecolor",
    "legend.facecolor",
    "legend.fontsize",
    "legend.framealpha",
    "legend.frameon",
    "legend.labelcolor",
    "legend.title_fontsize",
    "lines.linestyle",
    "lines.linewidth",
    "lines.marker",
    "lines.markersize",
    "mathtext.fontset",
    "mathtext.rm",
    "path.sketch",
    "text.color",
    "xtick.bottom",
    "xtick.color",
    "xtick.labelcolor",
    "xtick.labelsize",
    "xtick.major.size",
    "xtick.minor.size",
    "xtick.top",
    "ytick.color",
    "ytick.labelcolor",
    "ytick.labelsize",
    "ytick.left",
    "ytick.major.size",
    "ytick.minor.size",
    "ytick.right",
];

/// What belongs to the figure and its files, and not to the style.
const FIGURE: [&str; 10] = [
    "axes.autolimit_mode",
    "figure.dpi",
    "figure.facecolor",
    "figure.figsize",
    "savefig.dpi",
    "savefig.facecolor",
    "savefig.format",
    "savefig.transparent",
    "animation.embed_limit",
    "animation.html",
];

/// The fonts that matplotlib tries for its general names.
const SANS: &str = "DejaVu Sans, Bitstream Vera Sans, Computer Modern Sans Serif, Lucida Grande, Verdana, Geneva, Lucid, Arial, Helvetica, Avant Garde, sans-serif";
const SERIF: &str = "DejaVu Serif, Bitstream Vera Serif, Computer Modern Roman, New Century Schoolbook, Century Schoolbook L, Utopia, ITC Bookman, Bookman, Nimbus Roman No9 L, Times New Roman, Times, Palatino, Charter, serif";
const MONO: &str = "DejaVu Sans Mono, Bitstream Vera Sans Mono, Computer Modern Typewriter, Andale Mono, Nimbus Mono L, Courier New, Courier, Fixed, Terminal, monospace";

/// What is only kept for who asks for it, with what it is at first: the defaults of arguments.
const KEPT: [(&str, &str); 5] = [
    ("backend", "auto"),
    ("errorbar.capsize", "0"),
    ("hist.bins", "10"),
    ("legend.loc", "best"),
    ("scatter.marker", "o"),
];

/// What new figures have, and the files that are made of them. It is set by matplotlib's names and by those of vizers:
///
/// ```
/// # fn main() -> vizers::Result<()> {
/// let mut settings = vizers::Settings::new();
/// settings.set("figure.figsize", (8.0, 4.5))?.set("axes.titlesize", "x-large")?;
/// let mut figure = settings.subplots(1, 2);
/// # Ok(())
/// # }
/// ```
#[derive(Clone, Debug)]
pub struct Settings {
    pub style: Style,
    /// Width and height of a figure in inches.
    pub size: (f64, f64),
    /// Pixels per inch.
    pub dpi: f64,
    /// Behind the charts.
    pub face: Option<Color>,
    /// Whether limits that follow the data go on to the next mark.
    pub round_limits: bool,
    /// What files have that the figure does not say itself.
    pub output: Output,
    /// What a file is whose name does not say it.
    pub format: FileFormat,
    /// What was set by name, as it was said.
    said: BTreeMap<String, Value>,
}

impl Default for Settings {
    fn default() -> Self {
        let Figure {
            size, dpi, style, ..
        } = Figure::new();
        Self {
            style,
            size,
            dpi,
            face: None,
            round_limits: false,
            output: Output::new(),
            format: FileFormat::Png,
            said: BTreeMap::new(),
        }
    }
}

impl Settings {
    pub fn new() -> Self {
        Self::default()
    }

    /// An empty figure with these settings.
    pub fn figure(&self) -> Figure {
        Figure {
            size: self.size,
            dpi: self.dpi,
            style: self.style.clone(),
            face: self.face,
            round_limits: self.round_limits,
            ..Figure::new()
        }
    }

    /// The same with a grid of charts.
    pub fn subplots(&self, rows: usize, columns: usize) -> Figure {
        self.in_grid(&GridSpec::new(rows, columns))
            .unwrap_or_default()
    }

    /// The same with rows and columns of their own sizes.
    pub fn in_grid(&self, grid: &GridSpec) -> Result<Figure> {
        Ok(Figure {
            axes: Figure::in_grid(grid)?.axes,
            ..self.figure()
        })
    }

    /// Writes a figure as these settings say: `savefig.dpi`, `savefig.transparent` and the like.
    pub fn save(&self, figure: &Figure, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        if path.extension().is_some() {
            return figure.save_as(path, &self.output);
        }
        let bytes = figure.to_bytes(self.format, &self.output)?;
        let mut path = path.as_os_str().to_owned();
        path.push(format!(".{}", self.format.name()));
        Ok(std::fs::write(path, bytes)?)
    }

    /// Sets one thing by its name: one of matplotlib's `rcParams`, such as `"font.size"`, or one of a style of vizers, such as
    /// `"bar_width"`. What vizers lacks is an error that says so, unless it is set to what matplotlib has anyway.
    pub fn set(&mut self, key: &str, value: impl Into<Value>) -> Result<&mut Self> {
        match self.take(key, value.into())? {
            None => Ok(self),
            Some(lack) => Err(Error::Lacking(format!("vizers does not have {lack}"))),
        }
    }

    /// Sets one thing, or says what matplotlib has and vizers lacks.
    fn take(&mut self, key: &str, value: Value) -> Result<Option<String>> {
        let said = |e: Error| match e {
            Error::Lacking(words) => Error::Lacking(format!("{key}: {words}")),
            e => Error::value(format!("{key}: {e}")),
        };
        // A file of matplotlib may name fonts that this computer lacks. What was asked for is kept, and the built-in ones are taken.
        let set = self.style.set(key, &value);
        if let Err(Error::NoFont(words)) = set {
            self.said.insert(key.into(), value);
            return Err(Error::NoFont(format!("{key}: {words}")));
        }
        if set.map_err(said)? {
            if key == "axes.grid" {
                // A style without a grid had nothing to give them to.
                for of in ["grid.color", "grid.alpha"] {
                    if let Some(value) = self.said.get(of) {
                        self.style.set(of, value)?;
                    }
                }
            }
            // Two names of one thing: the last one counts.
            for twin in twins(key) {
                self.said.remove(*twin);
            }
        } else if !self.set_figure(key, &value).map_err(said)? {
            let kept = KEPT.iter().any(|k| k.0 == key) || is_idle(key);
            if let Some(lack) = (!kept).then(|| lacks(key, &value)).transpose()?.flatten() {
                return Ok(Some(lack));
            }
        }
        // However it was written, it is read as a cycle, with colours that say what they are.
        let value = match key {
            "axes.prop_cycle" => {
                Value::Cycle(value.cycle()?.into_iter().map(named_colors).collect())
            }
            _ => value,
        };
        self.said.insert(key.into(), value);
        if matches!(key, "mathtext.fontset" | "mathtext.rm") {
            self.set_formulas()?;
        }
        Ok(None)
    }

    /// The letters of formulas, which two settings say together.
    fn set_formulas(&mut self) -> Result<()> {
        let formulas = match self.said.get("mathtext.fontset").map(Value::text) {
            Some(Ok("dejavusans" | "stixsans")) => Some(Formulas::Sans),
            Some(Ok("custom")) => {
                let name = self.get("mathtext.rm")?;
                // Such as "serif:bold": what is after the name is about the weight, which formulas have from their words.
                let name = name.text()?.split(':').next().unwrap_or_default();
                Some(Formulas::Of(Family::named(name)?))
            }
            Some(_) => Some(Formulas::Serif),
            None => None,
        };
        self.style.fonts.all.formulas = formulas;
        Ok(())
    }

    fn set_figure(&mut self, key: &str, value: &Value) -> Result<bool> {
        let clear = |value: &Value| match value.text() {
            Ok("auto") => Ok(Background::Own),
            _ => value.color().map(Background::Color),
        };
        match key {
            "figure.figsize" => {
                let (w, h) = value.pair()?;
                if w <= 0.0 || h <= 0.0 {
                    return Err(Error::value("a figure is two numbers over zero large"));
                }
                self.size = (w, h);
            }
            "axes.autolimit_mode" => {
                self.round_limits = match value.text()? {
                    "data" => false,
                    "round_numbers" => true,
                    _ => return Err(Error::value("take 'data' or 'round_numbers'")),
                }
            }
            "figure.dpi" => self.dpi = dots(value)?,
            "figure.facecolor" => self.face = Some(value.color()?).filter(|c| c.a > 0),
            "savefig.dpi" => {
                self.output.dpi = match value.text() {
                    Ok("figure") => None,
                    _ => Some(dots(value)?),
                }
            }
            "savefig.format" => self.format = FileFormat::named(value.text()?)?,
            "savefig.facecolor" => self.output.background = clear(value)?,
            "savefig.transparent" => {
                self.output.background = match value.bool()? {
                    true => Background::Clear,
                    false => match self.said.get("savefig.facecolor") {
                        Some(color) => clear(color)?,
                        None => Background::Paper,
                    },
                }
            }
            "animation.embed_limit" => {
                value.size()?;
            }
            "animation.html" => {
                if !["none", "html5", "jshtml"].contains(&value.text()?) {
                    return Err(Error::value("take 'none', 'html5' or 'jshtml'"));
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Whether matplotlib or vizers has a setting with this name.
    pub fn knows(key: &str) -> bool {
        Self::has(key) || is_idle(key) || lacking().any(|(k, _)| k == key)
    }

    /// Whether a setting changes something in vizers.
    pub fn has(key: &str) -> bool {
        OWN.contains(&key)
            || STYLED.contains(&key)
            || FIGURE.contains(&key)
            || KEPT.iter().any(|k| k.0 == key)
    }

    /// What a setting is now.
    pub fn get(&self, key: &str) -> Result<Value> {
        if let Some(value) = self.said.get(key) {
            return Ok(value.clone());
        }
        if let Some(value) = self.style.get(key) {
            return Ok(value);
        }
        let color = |color: Option<Color>| color.map_or("none".into(), Value::from);
        Ok(match key {
            "figure.figsize" => self.size.into(),
            "axes.autolimit_mode" => "data".into(),
            "figure.dpi" => self.dpi.into(),
            "figure.facecolor" => color(self.face),
            "savefig.dpi" => "figure".into(),
            "savefig.format" => self.format.name().into(),
            "savefig.facecolor" => "auto".into(),
            "savefig.transparent" => true.into(),
            "animation.embed_limit" => 20.0.into(),
            "animation.html" => "none".into(),
            "font.family" => "sans-serif".into(),
            "font.style" | "font.variant" | "font.weight" => "normal".into(),
            // The first of each is the built-in one, under the name that it has in matplotlib.
            "font.sans-serif" => Value::parse(SANS),
            "font.serif" => Value::parse(SERIF),
            "font.monospace" => Value::parse(MONO),
            "mathtext.fontset" => "dejavusans".into(),
            "mathtext.rm" => "sans".into(),
            _ => {
                let usual = KEPT.into_iter().chain(lacking()).find(|k| k.0 == key);
                let (_, usual) =
                    usual.ok_or_else(|| Error::value(format!("there is no setting {key:?}")))?;
                Value::parse(usual)
            }
        })
    }

    /// The names of all settings that change something, sorted.
    pub fn keys() -> Vec<&'static str> {
        let mut keys: Vec<&str> = [&OWN[..], &STYLED, &FIGURE].concat();
        keys.extend(KEPT.iter().map(|k| k.0));
        keys.sort_unstable();
        keys
    }

    /// Takes a style: one of the built-in ones by its [name](Style::NAMES), one of your own by the name of its file in the
    /// folder of [`Style::folders`], or a file by its path. `"default"` takes back all settings too; another style takes back
    /// only what is its own, and leaves sizes as they are. Returns what [`read`](Self::read) does.
    pub fn use_style(&mut self, name: &str) -> Result<Vec<String>> {
        if name == "default" {
            *self = Self::default();
            return Ok(Vec::new());
        }
        let Some(style) = Style::built_in(name) else {
            let text = Style::file(name)?;
            return self.read(&text);
        };
        let of_words = |key: &str| key.starts_with("font.") || key.starts_with("mathtext.");
        let look = |key: &str| STYLED.contains(&key) || OWN.contains(&key);
        let sizes = |key: &str| key.contains("size") || key.ends_with("width") || key == "halo";
        let keep: Vec<(String, Value)> = (self.said.iter())
            .filter(|(key, _)| look(key) && (sizes(key) || of_words(key)))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        self.said.retain(|key, _| !look(key));
        self.style = style;
        for (key, value) in keep {
            match self.set(&key, value) {
                Ok(_) | Err(Error::NoFont(_)) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(Vec::new())
    }

    /// Takes settings as matplotlib's `matplotlibrc` and `.mplstyle` files write them: a line `font.size: 14` for each. A line
    /// `base: dark` starts from a built-in style. Returns what matplotlib has and vizers lacks, which is left out, in words; whatever else
    /// is wrong is an error, and then nothing is taken.
    pub fn read(&mut self, text: &str) -> Result<Vec<String>> {
        let (mut new, mut lacking) = (self.clone(), Vec::new());
        let lines = lines(text)?;
        if let Some((n, base)) = lines.iter().find(|l| l.1 == "base").map(|l| (l.0, l.2)) {
            let base = Style::built_in(base);
            let base = base.ok_or_else(|| Error::value(format!("line {n}: no such base")))?;
            new.use_style(&base.name)?;
        }
        for (n, key, value) in lines {
            if key != "base" {
                match new.take(key, Value::parse(value)) {
                    Ok(lack) => lacking.extend(lack),
                    Err(Error::Lacking(words) | Error::NoFont(words)) => lacking.push(words),
                    Err(e) => return Err(Error::value(format!("line {n}: {e}"))),
                }
            }
        }
        *self = new;
        Ok(lacking)
    }

    /// The same from a file.
    pub fn load(&mut self, path: impl AsRef<Path>) -> Result<Vec<String>> {
        let text = std::fs::read_to_string(path)?;
        self.read(&text)
    }
}

/// The settings of a file: the number of the line, the name and the value.
fn lines(text: &str) -> Result<Vec<(usize, &str, &str)>> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let line = without_comment(line).trim();
        if line.is_empty() {
            continue;
        }
        let (key, value) = line.split_once(':').ok_or_else(|| {
            Error::value(format!("line {}: {line:?} is not \"name: value\"", i + 1))
        })?;
        let value = value.trim();
        let whole = |q| value.strip_prefix(q).and_then(|v| v.strip_suffix(q));
        let inner = [whole('"'), whole('\'')].into_iter().flatten().next();
        out.push((i + 1, key.trim(), inner.unwrap_or(value)));
    }
    Ok(out)
}

/// A line up to its comment. A `#` in quotation marks, or with the digits of a colour after it, is not one.
fn without_comment(line: &str) -> &str {
    let mut quote = None;
    for (i, c) in line.char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '#') => {
                let digits = line[i + 1..]
                    .bytes()
                    .take_while(|b| b.is_ascii_alphanumeric());
                let digits: Vec<u8> = digits.collect();
                let color = matches!(digits.len(), 3 | 6 | 8)
                    && digits.iter().all(u8::is_ascii_hexdigit)
                    && line[..i].trim_end().ends_with([':', ',', '[']);
                if !color {
                    return &line[..i];
                }
            }
            _ => {}
        }
    }
    line
}

fn lacking() -> impl Iterator<Item = (&'static str, &'static str)> {
    LACKING
        .lines()
        .filter_map(|line| line.split_once(':'))
        .map(|(key, value)| (key.trim(), value.trim()))
}

/// What vizers does not do for this setting of matplotlib, unless it is the value that it has there.
fn lacks(key: &str, value: &Value) -> Result<Option<String>> {
    let Some((_, usual)) = lacking().find(|(k, _)| *k == key) else {
        return Err(Error::value(format!("there is no setting {key:?}")));
    };
    if same(value, &usual.into()) {
        return Ok(None);
    }
    Ok(Some(format!("{key} other than {usual:?}")))
}

fn is_idle(key: &str) -> bool {
    IDLE.iter().any(|idle| key.starts_with(idle))
}

fn same(a: &Value, b: &Value) -> bool {
    let (x, y) = (a.list(), b.list());
    match (a.number(), b.number(), a.bool(), b.bool()) {
        (Ok(a), Ok(b), ..) => a == b,
        (.., Ok(a), Ok(b)) => a == b,
        _ if a.is_none() || b.is_none() => a.is_none() && b.is_none(),
        _ if x.len() > 1 || y.len() > 1 => {
            x.len() == y.len() && x.iter().zip(&y).all(|(a, b)| same(a, b))
        }
        _ => match (x.first(), y.first()) {
            (Some(a), Some(b)) => a.text().ok().is_some_and(|a| Some(a) == b.text().ok()),
            _ => x.is_empty() && y.is_empty(),
        },
    }
}

fn dots(value: &Value) -> Result<f64> {
    match value.size()? {
        0.0 => Err(Error::value("there are no pixels in an inch")),
        dpi => Ok(dpi),
    }
}

/// Other names for what a setting changes.
fn twins(key: &str) -> &'static [&'static str] {
    match key {
        "text_size" => &["font.size"],
        "font.size" => &["text_size"],
        "title_size" => &["axes.titlesize"],
        "axes.titlesize" => &["title_size"],
        "line_width" => &["lines.linewidth"],
        "lines.linewidth" => &["line_width"],
        "marker_size" => &["lines.markersize"],
        "lines.markersize" => &["marker_size"],
        "colormap" => &["image.cmap"],
        "image.cmap" => &["colormap"],
        "colors" => &["axes.prop_cycle"],
        "axes.prop_cycle" => &["colors"],
        "ink" => &["text.color"],
        "text.color" => &["ink"],
        "grid" => &["axes.grid", "grid.color"],
        "axis_line" => &["axes.spines.bottom"],
        "axes.spines.bottom" => &["axis_line"],
        _ => &[],
    }
}

/// The grey of matplotlib's grid, for a style that has none of its own.
fn faint(style: &Style) -> Color {
    style.muted.fade(0.2)
}

impl Style {
    /// Changes one thing by its name: one of matplotlib's, such as `"axes.titlesize"`, or the name of a field here, such as
    /// `"bar_width"`, with `"colors"` for the cycle. Returns whether a style has it.
    pub fn set(&mut self, key: &str, value: &Value) -> Result<bool> {
        let font_color = |font: &mut Font| -> Result<()> {
            font.color = match value.text() {
                Ok("auto" | "inherit" | "None" | "none") => None,
                _ => Some(value.paint()?),
            };
            Ok(())
        };
        match key {
            "name" => self.name = value.text()?.into(),
            "paper" => self.paper = value.color()?,
            "ink" | "text.color" => self.ink = value.color()?,
            "muted" => self.muted = value.color()?,
            "grid" => {
                self.grid = match value.is_none() {
                    true => None,
                    false => Some(value.color()?),
                }
            }
            "axis_line" => self.axis_line = value.bool()?,
            "values" => self.values = value.bool()?,
            "colors" | "axes.prop_cycle" => self.set_cycle(value)?,
            "text_size" => self.text_size = value.size()?,
            "font.size" => {
                // The sizes of other words follow, as they do in matplotlib.
                let size = value.size()?;
                if self.text_size > 0.0 {
                    self.title_size *= size / self.text_size;
                }
                self.text_size = size;
            }
            "font.family" => {
                self.fonts.all.family = None;
                self.fonts.all.family = Some(Family::of(&value.texts()?)?);
            }
            "font.sans-serif" | "font.serif" | "font.monospace" => {
                let which = match key {
                    "font.sans-serif" => 0,
                    "font.serif" => 1,
                    _ => 2,
                };
                self.fonts.general[which] = None;
                self.fonts.general[which] = Some(Family::first(&value.texts()?)?);
            }
            "font.weight" => self.fonts.all.weight = Some(value.weight()?),
            "font.style" => {
                self.fonts.all.italic = Some(match value.text()? {
                    "normal" => false,
                    "italic" | "oblique" => true,
                    _ => return Err(Error::value("take 'normal', 'italic' or 'oblique'")),
                });
            }
            "font.variant" => {
                self.fonts.all.small_caps = Some(match value.text()? {
                    "normal" => false,
                    "small-caps" => true,
                    _ => return Err(Error::value("take 'normal' or 'small-caps'")),
                });
            }
            "mathtext.fontset" => {
                let known = [
                    "dejavusans",
                    "dejavuserif",
                    "cm",
                    "stix",
                    "stixsans",
                    "custom",
                ];
                if !known.contains(&value.text()?) {
                    return Err(Error::value(format!("take one of {}", known.join(", "))));
                }
            }
            "mathtext.rm" => {
                value.text()?;
            }
            "title_size" => {
                self.title_size = value.size()?;
                self.fonts.title.size = None;
            }
            "line_width" | "lines.linewidth" => self.line_width = value.size()?,
            "marker_size" | "lines.markersize" => self.marker_size = value.size()?,
            "halo" => self.halo = value.size()?,
            "bar_width" => self.bar_width = value.size()?,
            "colormap" | "image.cmap" => self.colormap = Colormap::named(value.text()?)?.name,
            "diverging" => self.diverging = Colormap::named(value.text()?)?.name,

            "axes.titlesize" => self.fonts.title.size = Some(value.font_size()?),
            "axes.titleweight" => self.fonts.title.weight = Some(value.weight()?),
            "axes.titlecolor" => font_color(&mut self.fonts.title)?,
            "axes.titlepad" => self.title_gap = Some(value.number()?),
            "axes.titley" => {
                self.title_y = match value.is_none() {
                    true => None,
                    false => Some(value.number()?),
                }
            }
            "contour.negative_linestyle" => self.negative_dash = value.dash()?,
            "path.sketch" => {
                self.sketch = match value.list().as_slice() {
                    _ if value.is_none() => None,
                    [scale, length, randomness] => Some(Sketch {
                        scale: scale.number()?,
                        length: length.number()?,
                        randomness: randomness.number()?,
                    }),
                    _ => {
                        return Err(Error::value(
                            "take None, or three numbers: how far, how long and how unevenly lines sway",
                        ));
                    }
                }
            }
            "axes.titlelocation" => {
                self.title_align = match value.text()? {
                    "left" => Align::Left,
                    "center" => Align::Center,
                    "right" => Align::Right,
                    _ => return Err(Error::value("take 'left', 'center' or 'right'")),
                }
            }
            "axes.labelsize" => self.fonts.label.size = Some(value.font_size()?),
            "axes.labelweight" => self.fonts.label.weight = Some(value.weight()?),
            "axes.labelcolor" => font_color(&mut self.fonts.label)?,
            "figure.titlesize" => self.fonts.figure_title.size = Some(value.font_size()?),
            "figure.titleweight" => self.fonts.figure_title.weight = Some(value.weight()?),
            "figure.labelsize" => self.fonts.figure_label.size = Some(value.font_size()?),
            "figure.labelweight" => self.fonts.figure_label.weight = Some(value.weight()?),
            "xtick.labelsize" => self.fonts.ticks[0].size = Some(value.font_size()?),
            "ytick.labelsize" => self.fonts.ticks[1].size = Some(value.font_size()?),
            // The marks that would have the other of the two colours are not drawn.
            "xtick.color" | "xtick.labelcolor" => font_color(&mut self.fonts.ticks[0])?,
            "ytick.color" | "ytick.labelcolor" => font_color(&mut self.fonts.ticks[1])?,
            "xtick.bottom" | "xtick.top" | "ytick.left" | "ytick.right" | "xtick.major.size"
            | "xtick.minor.size" | "ytick.major.size" | "ytick.minor.size" => {
                no_marks(key, value)?;
            }

            "axes.edgecolor" => self.frame.color = Some(value.color()?),
            "axes.linewidth" => self.frame.width = value.size()?,
            "axes.facecolor" => self.face = Some(value.color()?).filter(|c| c.a > 0),
            "axes.spines.left" => self.frame.sides[0] = value.bool()?,
            "axes.spines.right" => self.frame.sides[1] = value.bool()?,
            "axes.spines.top" => self.frame.sides[2] = value.bool()?,
            "axes.spines.bottom" => self.axis_line = value.bool()?,

            "axes.grid" => {
                self.grid = match value.bool()? {
                    true => self.grid.or(Some(faint(self))),
                    false => None,
                };
                // matplotlib's grid goes both ways.
                self.grid_axes = self.grid_axes.or(self.grid.map(|_| [true, true]));
            }
            "axes.grid.axis" => {
                self.grid_axes = Some(match value.text()? {
                    "both" => [true, true],
                    "x" => [true, false],
                    "y" => [false, true],
                    _ => return Err(Error::value("take 'both', 'x' or 'y'")),
                })
            }
            "grid.color" => {
                let color = value.color()?;
                self.grid = self.grid.map(|_| color);
            }
            "grid.alpha" => {
                let alpha = value.size()?.min(1.0);
                self.grid = self.grid.map(|c| Color { a: 255, ..c }.fade(alpha));
            }
            "grid.linewidth" => self.grid_width = value.size()?,
            "grid.linestyle" => self.grid_dash = value.dash()?,

            "lines.linestyle" => {
                self.line_dash = Some(value.dash()?).filter(|dash| *dash != Dash::Solid);
            }
            "lines.marker" => self.line_marker = value.marker()?,

            "legend.fontsize" => self.fonts.legend.size = Some(value.font_size()?),
            "legend.title_fontsize" => {
                self.fonts.legend_title.size = match value.is_none() {
                    true => None,
                    false => Some(value.font_size()?),
                }
            }
            "legend.labelcolor" => font_color(&mut self.fonts.legend)?,
            "legend.frameon" => self.legend.bare = !value.bool()?,
            "legend.framealpha" => {
                self.legend.opacity = match value.is_none() {
                    true => None,
                    false => Some(value.size()?.min(1.0)),
                }
            }
            "legend.facecolor" => {
                self.legend.fill = match value.text() {
                    Ok("inherit") => None,
                    _ => Some(value.color()?),
                }
            }
            "legend.edgecolor" => {
                self.legend.edge = match value.text() {
                    Ok("inherit") => self.frame.color,
                    _ => Some(value.color()?).filter(|c| c.a > 0),
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The looks of a cycle. Colours alone take the dashes and markers of the series back to plain ones.
    fn set_cycle(&mut self, value: &Value) -> Result<()> {
        let cycle = value.cycle()?;
        let named = |name: &str| cycle.iter().find(|c| c.0 == name || alias(&c.0) == name);
        let colors = named("color");
        let mut looks = Vec::new();
        for i in 0..cycle[0].1.len() {
            let mut look = match colors {
                Some((_, colors)) => Look::plain(colors[i].color()?),
                None => self.look(i),
            };
            for (name, values) in &cycle {
                match alias(name) {
                    "color" => {}
                    "linestyle" => look.dash = values[i].dash()?,
                    "marker" => {
                        look.marker = values[i].marker()?.ok_or_else(|| {
                            Error::value("a cycle of markers has a marker for each series")
                        })?;
                    }
                    "area" => look.area = values[i].color()?,
                    "hollow" => look.hollow = values[i].bool()?,
                    _ => {
                        return Err(Error::Lacking(format!(
                            "a cycle of vizers is of color, linestyle and marker, and not of {name}"
                        )));
                    }
                }
            }
            looks.push(look);
        }
        self.cycle = looks;
        self.marked = named("marker").is_some();
        Ok(())
    }

    /// What [`set`](Self::set) would have to be told for what this style has. `None` for what no style has.
    pub(crate) fn get(&self, key: &str) -> Option<Value> {
        let color = |c: Option<Color>, other: &str| c.map_or(other.into(), Value::from);
        let paint = |p: Option<Paint>, other: Color| match p {
            Some(Paint::Fixed(c)) => c.into(),
            Some(Paint::Cycle(i)) => format!("C{i}").into(),
            None => other.into(),
        };
        let size = |font: &Font, other: f64| -> Value {
            match font.size {
                Some(FontSize::Points(points)) => points.into(),
                Some(FontSize::Times(times)) => (times * self.text_size).into(),
                None => other.into(),
            }
        };
        let weight = |font: &Font, bold: bool| -> Value {
            match font.weight {
                Some(weight) => match weight.name() {
                    Some(name) => name.into(),
                    None => f64::from(weight.0).into(),
                },
                None => if bold { "bold" } else { "normal" }.into(),
            }
        };
        let LegendLook {
            fill,
            edge,
            opacity,
            bare,
        } = self.legend;
        Some(match key {
            "paper" => self.paper.into(),
            "ink" | "text.color" => self.ink.into(),
            "muted" => self.muted.into(),
            "grid" => self.grid.map_or(Value::None, Value::from),
            "axis_line" | "axes.spines.bottom" => self.axis_line.into(),
            "values" => self.values.into(),
            "colors" => Value::List(self.cycle.iter().map(|l| l.color.into()).collect()),
            "axes.prop_cycle" => {
                let each = |of: fn(&Look) -> Value| self.cycle.iter().map(of).collect();
                let mut all = vec![("color".to_string(), each(|l| l.color.into()))];
                if self.cycle.iter().any(|l| l.dash != Dash::Solid) {
                    all.push(("linestyle".into(), each(|l| l.dash.value())));
                }
                if self.marked {
                    all.push(("marker".into(), each(|l| l.marker.name().into())));
                }
                Value::Cycle(all)
            }
            "text_size" | "font.size" => self.text_size.into(),
            "title_size" => self.title_size.into(),
            "line_width" | "lines.linewidth" => self.line_width.into(),
            "marker_size" | "lines.markersize" => self.marker_size.into(),
            "halo" => self.halo.into(),
            "bar_width" => self.bar_width.into(),
            "colormap" | "image.cmap" => self.colormap.as_str().into(),
            "diverging" => self.diverging.as_str().into(),
            "axes.titlesize" => size(&self.fonts.title, self.title_size),
            "axes.titleweight" => weight(&self.fonts.title, true),
            "axes.titlecolor" => paint(self.fonts.title.color, self.ink),
            "axes.titlepad" => self.title_gap.unwrap_or(0.35 * self.title_size).into(),
            "axes.titley" => self.title_y.map_or(Value::None, Value::from),
            "contour.negative_linestyle" => self.negative_dash.value(),
            "path.sketch" => self.sketch.map_or(Value::None, |s| {
                Value::List([s.scale, s.length, s.randomness].map(Value::from).to_vec())
            }),
            "axes.titlelocation" => match self.title_align {
                Align::Left => "left",
                Align::Center => "center",
                Align::Right => "right",
            }
            .into(),
            "axes.labelsize" => size(&self.fonts.label, self.text_size),
            "axes.labelweight" => weight(&self.fonts.label, false),
            "axes.labelcolor" => paint(self.fonts.label.color, self.muted),
            "figure.titlesize" => size(&self.fonts.figure_title, 1.15 * self.title_size),
            "figure.titleweight" => weight(&self.fonts.figure_title, true),
            "figure.labelsize" => size(&self.fonts.figure_label, self.text_size),
            "figure.labelweight" => weight(&self.fonts.figure_label, false),
            "xtick.labelsize" => size(&self.fonts.ticks[0], self.text_size),
            "ytick.labelsize" => size(&self.fonts.ticks[1], self.text_size),
            "xtick.color" | "xtick.labelcolor" => paint(self.fonts.ticks[0].color, self.muted),
            "ytick.color" | "ytick.labelcolor" => paint(self.fonts.ticks[1].color, self.muted),
            "xtick.bottom" | "xtick.top" | "ytick.left" | "ytick.right" => false.into(),
            "xtick.major.size" | "xtick.minor.size" | "ytick.major.size" | "ytick.minor.size" => {
                0.0.into()
            }
            "axes.edgecolor" => color(self.frame.color.or(Some(self.muted)), "none"),
            "axes.linewidth" => self.frame.width.into(),
            "axes.facecolor" => color(self.face, "none"),
            "axes.spines.left" => self.frame.sides[0].into(),
            "axes.spines.right" => self.frame.sides[1].into(),
            "axes.spines.top" => self.frame.sides[2].into(),
            "axes.grid" => self.grid.is_some().into(),
            "axes.grid.axis" => match self.grid_axes {
                Some([true, false]) => "x",
                Some([false, true]) => "y",
                _ => "both",
            }
            .into(),
            "grid.color" => self.grid.unwrap_or(faint(self)).into(),
            "grid.alpha" => (f64::from(self.grid.map_or(255, |c| c.a)) / 255.0).into(),
            "grid.linewidth" => self.grid_width.into(),
            "grid.linestyle" => self.grid_dash.value(),
            "lines.linestyle" => self.line_dash.clone().unwrap_or_default().value(),
            "lines.marker" => self
                .line_marker
                .as_ref()
                .map_or("None", Marker::name)
                .into(),
            "legend.fontsize" => size(&self.fonts.legend, self.text_size),
            "legend.title_fontsize" => match self.fonts.legend_title.size {
                Some(_) => size(&self.fonts.legend_title, self.text_size),
                None => Value::None,
            },
            "legend.labelcolor" => paint(self.fonts.legend.color, self.ink),
            "legend.frameon" => (!bare).into(),
            "legend.framealpha" => opacity.unwrap_or(0.85).into(),
            "legend.facecolor" => color(fill, "inherit"),
            "legend.edgecolor" => color(edge, "none"),
            _ => return None,
        })
    }

    /// One of the four by its name, or by the name that matplotlib has for one that is next to it.
    fn built_in(name: &str) -> Option<Self> {
        Some(match name {
            "simple" | "default" | "_mpl-gallery" => Self::simple(),
            "dark" | "dark_background" => Self::dark(),
            "mono" | "grayscale" => Self::mono(),
            "minimal" | "_mpl-gallery-nogrid" => Self::minimal(),
            _ => return None,
        })
    }

    /// Where styles of your own are looked for by name: each is a file `name.mplstyle`. These are the folders that the variable
    /// `VIZERS_STYLES` names, and `vizers/styles` in the folder for settings of your system.
    pub fn folders() -> Vec<PathBuf> {
        let mut folders: Vec<PathBuf> = std::env::var_os("VIZERS_STYLES")
            .map(|all| std::env::split_paths(&all).collect())
            .unwrap_or_default();
        let var = |name| std::env::var_os(name).filter(|v| !v.is_empty());
        let config = var("XDG_CONFIG_HOME")
            .or_else(|| var("APPDATA"))
            .map(PathBuf::from)
            .or_else(|| var("HOME").map(|home| PathBuf::from(home).join(".config")));
        folders.extend(config.map(|c| c.join("vizers").join("styles")));
        folders
    }

    /// The names of your own styles.
    pub fn own_names() -> Vec<String> {
        let mut names: Vec<String> = Self::folders()
            .iter()
            .filter_map(|folder| std::fs::read_dir(folder).ok())
            .flatten()
            .filter_map(|entry| {
                let path = entry.ok()?.path();
                let fits = path.extension().is_some_and(|e| e == "mplstyle");
                fits.then(|| path.file_stem()?.to_str().map(String::from))?
            })
            .collect();
        names.sort();
        names.dedup();
        names
    }

    /// The names of the styles that code written for matplotlib asks for, such as `ggplot`. Each changes some colours and what is
    /// behind the data.
    pub fn their_names() -> Vec<&'static str> {
        let heads = NAMED.lines().filter_map(|line| line.strip_prefix('['));
        heads.filter_map(|line| line.strip_suffix(']')).collect()
    }

    /// What is in the file of a style, by its path or its name.
    fn file(name: &str) -> Result<String> {
        if name.ends_with(".mplstyle") || name.contains(['/', '\\']) {
            return Ok(std::fs::read_to_string(name)?);
        }
        let found = Self::folders()
            .into_iter()
            .map(|folder| folder.join(format!("{name}.mplstyle")))
            .find(|path| path.is_file());
        let theirs = || {
            let after = NAMED.split_once(&format!("\n[{name}]\n"))?.1;
            Some(after.split_once("\n[").map_or(after, |parts| parts.0))
        };
        match (found, theirs()) {
            (Some(path), _) => Ok(std::fs::read_to_string(path)?),
            (None, Some(text)) => Ok(text.into()),
            (None, None) => {
                let names: Vec<String> = Self::NAMES
                    .iter()
                    .map(|n| n.to_string())
                    .chain(Self::own_names())
                    .collect();
                Err(Error::value(format!(
                    "no style {name:?}: there are {}, and some of matplotlib's, such as ggplot",
                    names.join(", ")
                )))
            }
        }
    }

    /// A style by its name: one of [`NAMES`](Self::NAMES), or one of your own, which is a file `name.mplstyle` in one of the
    /// [`folders`](Self::folders). A path that ends in `.mplstyle` is a file too. It is an error if the file asks for something
    /// that vizers lacks; [`Settings::load`] goes on without it.
    pub fn named(name: &str) -> Result<Self> {
        if let Some(style) = Self::built_in(name) {
            return Ok(style);
        }
        let mut settings = Settings::new();
        let lacking = settings.use_style(name)?;
        if !lacking.is_empty() {
            return Err(Error::Lacking(format!(
                "vizers does not have all that {name:?} asks for: {}",
                lacking.join("; ")
            )));
        }
        let path = Path::new(name);
        let stem = path.file_stem().and_then(|s| s.to_str());
        settings.style.name = stem.unwrap_or(name).into();
        Ok(settings.style)
    }
}

/// The colours of a cycle as `#348abd`, where a file has only `348ABD`.
fn named_colors((name, mut values): (String, Vec<Value>)) -> (String, Vec<Value>) {
    for value in values.iter_mut().filter(|_| name == "color") {
        if let (Ok(text), Ok(color)) = (value.text(), value.color())
            && text.len() == 6
            && text.bytes().all(|b| b.is_ascii_hexdigit())
        {
            *value = color.into();
        }
    }
    (name, values)
}

/// matplotlib's short names.
fn alias(name: &str) -> &str {
    match name {
        "c" => "color",
        "ls" => "linestyle",
        "facecolor" => "area",
        name => name,
    }
}

/// The charts have no marks beside the numbers, so asking for none is always granted.
fn no_marks(key: &str, value: &Value) -> Result<()> {
    let wanted = match key.ends_with("size") {
        true => value.size()? > 0.0,
        false => value.bool()?,
    };
    if wanted {
        return Err(Error::Lacking(
            "the charts of vizers have no marks beside the numbers".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_can_be_set_to_what_it_is() {
        for name in Style::NAMES {
            let mut settings = Settings::new();
            settings.use_style(name).unwrap();
            let before = settings.clone();
            for key in Settings::keys() {
                let value = settings.get(key).unwrap();
                settings
                    .set(key, value.clone())
                    .unwrap_or_else(|e| panic!("{name}, {key}: {e}"));
                let again = settings.get(key).unwrap();
                assert!(
                    again == value || same(&again, &value),
                    "{key}: {again:?} {value:?}"
                );
            }
            assert_eq!(settings.size, before.size);
            assert_eq!(settings.style.title_size, before.style.title_size);
        }
    }

    #[test]
    fn what_vizers_lacks_is_said() {
        let mut settings = Settings::new();
        let wrong = settings.set("font.sizes", 3).unwrap_err().to_string();
        assert!(wrong.contains("no setting"), "{wrong}");
        assert!(!Settings::knows("font.sizes"));
        for (key, value) in [
            ("font.stretch", "condensed"),
            ("text.usetex", "True"),
            ("xtick.major.size", "3.5"),
        ] {
            assert!(Settings::knows(key), "{key}");
            let wrong = settings.set(key, value).unwrap_err();
            assert!(matches!(wrong, Error::Lacking(_)), "{key}: {wrong}");
        }
        // What matplotlib has anyway, and what means nothing here.
        settings.set("text.usetex", false).unwrap();
        settings.set("axes.formatter.limits", [-5, 6]).unwrap();
        settings.set("savefig.bbox", "tight").unwrap();
        assert!(settings.set("font.size", "large").is_err());
        assert!(settings.set("figure.figsize", (0.0, 3.0)).is_err());
    }

    #[test]
    fn the_sizes_of_words_follow_that_of_the_font() {
        let mut settings = Settings::new();
        settings.set("font.size", 26).unwrap();
        assert_eq!(settings.style.title_size, 34.0);
        settings.set("axes.titlesize", "medium").unwrap();
        assert_eq!(settings.get("axes.titlesize").unwrap(), "medium".into());
        // Another style keeps the sizes, and takes its own colours.
        settings.set("axes.edgecolor", "red").unwrap();
        settings.use_style("dark").unwrap();
        assert_eq!(settings.style.text_size, 26.0);
        assert_eq!(settings.style.frame.color, None);
        settings.use_style("default").unwrap();
        assert_eq!(settings.style, Style::simple());
    }

    #[test]
    fn files_of_matplotlib_are_read() {
        let text = "
# A style for papers
base: mono
figure.figsize: 3.5, 2.6   # one column
axes.prop_cycle: cycler('color', ['0057b7', '#ffd700'])
axes.facecolor: #f7f7f7    # with its own sign
axes.spines.right: True
lines.linewidth : 1.25
text.usetex: True
savefig.transparent: False
";
        let mut settings = Settings::new();
        let lacking = settings.read(text).unwrap();
        assert_eq!(lacking.len(), 1, "{lacking:?}");
        assert!(lacking[0].contains("text.usetex"));
        assert_eq!(settings.size, (3.5, 2.6));
        assert_eq!(settings.style.line_width, 1.25);
        assert_eq!(settings.style.cycle[0], Look::plain(Color::hex(0x0057b7)));
        assert_eq!(settings.style.face, Some(Color::hex(0xf7f7f7)));
        assert_eq!(settings.style.frame.sides, [false, true, false, false]);
        assert_eq!(settings.style.colormap, "ink");
        assert_eq!(settings.output.background, Background::Paper);

        let wrong = settings.read("lines.linewidth: 2\nlines.linewidth: wide");
        assert!(wrong.unwrap_err().to_string().starts_with("line 2"));
        assert_eq!(settings.style.line_width, 1.25);
        assert!(settings.read("no colon").is_err());
        assert!(settings.read("base: gothic").is_err());
    }

    #[test]
    fn a_cycle_can_have_dashes_and_markers() {
        let mut settings = Settings::new();
        let cycle = "cycler(linestyle=['-', '--'], marker=['o', 's'])";
        settings.set("axes.prop_cycle", cycle).unwrap();
        let cycle = &settings.style.cycle;
        assert_eq!((cycle.len(), &cycle[1].dash), (2, &Dash::Dashed));
        assert_eq!(cycle[1].marker, Marker::Square);
        assert_eq!(cycle[1].color, Style::simple().cycle[1].color);
        assert!(settings.style.marked);
        let wide = "cycler('linewidth', [1, 2])";
        assert!(settings.set("axes.prop_cycle", wide).is_err());
    }

    #[test]
    fn what_matplotlib_has_is_told_apart_from_what_vizers_has() {
        for (key, _) in lacking() {
            assert!(!Settings::has(key), "{key}");
        }
        assert!(lacking().count() > 100);
    }

    #[test]
    fn styles_that_matplotlib_named_are_whole() {
        let names = Style::their_names();
        assert!(names.len() > 20 && names.contains(&"ggplot"), "{names:?}");
        for name in names {
            let mut settings = Settings::new();
            assert_eq!(settings.use_style(name).unwrap(), Vec::<String>::new());
            assert_eq!(Style::named(name).unwrap().name, name);
        }
        let error = Style::named("gplot").unwrap_err().to_string();
        assert!(error.contains("simple, dark, mono, minimal"), "{error}");
    }
}
