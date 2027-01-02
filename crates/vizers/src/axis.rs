use crate::artists::Panel;
use crate::axes::Align;
use crate::calendar::{Calendar, Date, Words, Zone};
use crate::color::{Color, Paint};
use crate::data::Data;
use crate::effects::{self, Effect};
use crate::font::Font;
use crate::geom::Path;
use crate::scale::{Beyond, Scale};
use crate::scene::{Clip, Shape, Stroke};
use crate::style::{Dash, Style};
use crate::ticks::find::Ticks;
use crate::ticks::write::Writing;

/// One axis of an axes: what it is called, where it ends and what is written along it.
#[derive(Clone, Debug, PartialEq)]
pub struct Axis {
    pub label: String,
    pub label_font: Font,
    /// Where along the axis the label is: for `y` the left is the top.
    pub label_align: Align,
    /// Degrees that the label of `y` is turned by, against the clock. `None` is upwards.
    pub label_turn: Option<f64>,
    /// More points between the label and the numbers.
    pub label_gap: f64,
    /// Where short lines of the label stand under long ones, from 0 at the left to 1.
    pub label_lines: f64,
    /// What is behind the label.
    pub label_panel: Option<Panel>,
    /// A place of its own for the label, in parts of the chart from its left lower corner: of its middle along the axis, and of
    /// the side that is nearer to the chart.
    pub label_at: Option<[f64; 2]>,
    /// The look of what is written at the ticks.
    pub tick_font: Font,
    /// The ends; what is `None` follows the data. The first may be the greater one, which turns the axis round.
    pub limits: (Option<f64>, Option<f64>),
    /// Whether the two ends change places.
    pub inverted: bool,
    /// The room beyond the data at both ends, as a part of how far it goes. `None` is what the charts on it need, and with it an
    /// axis may begin at zero where that is near.
    pub margin: Option<f64>,
    /// How the numbers are spread along it.
    pub scale: Scale,
    /// How dates are shown, if this is an axis of dates.
    pub dates: Option<Calendar>,
    pub ticks: Ticks,
    /// Small marks between the others, which have no lines across the chart.
    pub minor: Ticks,
    /// What is written at the ticks.
    pub writing: Writing,
    /// The same at the small marks, where there is nothing at first.
    pub minor_writing: Option<Writing>,
    pub marks: TickMarks,
    pub minor_marks: TickMarks,
    /// On which sides of the chart the numbers stand.
    pub side: AxisSide,
    /// On which side its name is; `None` is where the numbers are.
    pub label_side: Option<AxisSide>,
    /// Degrees that the words at the ticks are turned by; `None` turns long names by themselves.
    pub rotation: Option<f64>,
    /// Whether anything is written at the ticks.
    pub hide_labels: bool,
    /// How far the numbers are from the chart, in points.
    pub gap: Option<f64>,
    /// Lines across the chart at the ticks; `None` leaves it to the style.
    pub grid: Option<bool>,
    /// Lines across the chart at the small marks.
    pub minor_grid: bool,
    /// The look of the lines at the marks, and at the small ones.
    pub grid_look: [GridLook; 2],
    /// The names that stand at 0, 1, 2, ... if this is an axis of names.
    pub names: Vec<String>,
}

/// What was asked of the lines across a chart. The style has the rest.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GridLook {
    pub color: Option<Paint>,
    pub alpha: Option<f64>,
    pub width: Option<f64>,
    pub dash: Option<Dash>,
    /// What is drawn of them besides or in place of them.
    pub effects: Vec<Effect>,
}

impl GridLook {
    /// How the lines are drawn, or nothing if they are not to be seen. `thick` is a part of the width that the style has.
    pub(crate) fn stroke(&self, style: &Style, color: Color, thick: f64) -> Option<Stroke> {
        let mut color = self.color.map_or(color, |paint| style.color(paint));
        if let Some(alpha) = self.alpha {
            color = Color { a: 255, ..color }.fade(alpha);
        }
        let width = self.width.unwrap_or(thick * style.grid_width);
        let dash = self.dash.as_ref().unwrap_or(&style.grid_dash);
        (width > 0.0 && *dash != Dash::None).then(|| Stroke {
            dash: dash.lengths(width),
            ..Stroke::solid(color, width)
        })
    }

    /// Adds the lines to what is drawn, if there are any.
    pub(crate) fn draw(
        &self,
        out: &mut Vec<Shape>,
        path: Path,
        clip: Option<Clip>,
        style: &Style,
        (color, thick): (Color, f64),
    ) {
        if let (false, Some(line)) = (path.is_empty(), self.stroke(style, color, thick)) {
            let drawn = out.len();
            out.push(Shape {
                clip,
                ..Shape::stroked(path, line)
            });
            effects::over(out, drawn, &self.effects);
        }
    }
}

/// The short lines at the edge of a chart. Without a length there are none at the large marks, unless there are small ones too.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TickMarks {
    /// In points.
    pub length: Option<f64>,
    pub width: Option<f64>,
    pub color: Option<Paint>,
    pub way: TickWay,
    /// On which sides of the chart they are; `None` is where the numbers are.
    pub side: Option<AxisSide>,
}

/// Which way the short lines go from the edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TickWay {
    #[default]
    Out,
    In,
    Both,
}

/// A mark as it is in a chart: where it is, and what is written there.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub value: f64,
    pub words: String,
    /// Whether it is one of the small ones.
    pub minor: bool,
}

/// A side of the chart that an axis can be on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AxisSide {
    /// Below for `x`, and at the left for `y`.
    #[default]
    Near,
    /// Above, and at the right.
    Far,
    Both,
    None,
}

impl AxisSide {
    /// Whether it is on the near side (0) or the far one (1).
    pub fn has(self, side: usize) -> bool {
        match self {
            Self::Near => side == 0,
            Self::Far => side == 1,
            Self::Both => true,
            Self::None => false,
        }
    }
}

impl Default for Axis {
    fn default() -> Self {
        let (label, label_font, label_turn, label_gap, tick_font) = Default::default();
        let (limits, inverted, margin, scale, dates) = Default::default();
        let (ticks, minor, writing, minor_writing) = Default::default();
        let (marks, minor_marks, side, label_side) = Default::default();
        let (rotation, hide_labels, gap, grid, minor_grid, names) = Default::default();
        Self {
            label,
            label_font,
            label_align: Align::Center,
            label_turn,
            label_gap,
            label_lines: 0.5,
            label_panel: None,
            label_at: None,
            tick_font,
            limits,
            inverted,
            margin,
            scale,
            dates,
            ticks,
            minor,
            writing,
            minor_writing,
            marks,
            minor_marks,
            side,
            label_side,
            rotation,
            hide_labels,
            gap,
            grid,
            minor_grid,
            grid_look: Default::default(),
            names,
        }
    }
}

impl Axis {
    /// How far the panel behind the label goes beyond its words.
    pub(crate) fn label_pad(&self, style: &Style) -> f64 {
        let size = self.label_font.over(&style.fonts.label);
        let size = size.points(style.text_size, style);
        self.label_panel
            .as_ref()
            .map_or(0.0, |p| p.frame.pad * size)
    }

    /// Where a name stands. A new one goes to the end.
    pub fn place_of(&mut self, name: &str) -> f64 {
        let i = self
            .names
            .iter()
            .position(|n| n == name)
            .unwrap_or_else(|| {
                self.names.push(name.into());
                self.names.len() - 1
            });
        i as f64
    }

    /// Where data is on it, with names put on it. Dates make it an axis of dates.
    pub fn place(&mut self, data: Data) -> Vec<f64> {
        match data {
            Data::Numbers(v) => v,
            Data::Names(names) => names.iter().map(|n| self.place_of(n)).collect(),
            Data::Dates(days, calendar) => {
                if calendar.is_some() {
                    self.dates = calendar.map(|c| *c);
                }
                self.dates.get_or_insert_default();
                days
            }
        }
    }

    /// Makes it logarithmic, with powers of ten.
    pub fn log(&mut self) -> &mut Self {
        self.scale(Scale::log(10.0))
    }

    pub fn scale(&mut self, scale: Scale) -> &mut Self {
        self.scale = scale;
        self
    }

    pub fn ticks(&mut self, ticks: Ticks) -> &mut Self {
        self.ticks = ticks;
        self
    }

    pub fn writing(&mut self, writing: Writing) -> &mut Self {
        self.writing = writing;
        self
    }

    /// Shows dates on a clock in this zone. The dates themselves are in UTC.
    pub fn zone(&mut self, zone: Zone) -> &mut Self {
        self.dates.get_or_insert_default().zone = zone;
        self
    }

    /// Names months and days with these words.
    pub fn words(&mut self, words: Words) -> &mut Self {
        self.dates.get_or_insert_default().words = words;
        self
    }

    /// Whether a number can be seen on it that is not over zero, or not under 1 on a scale of shares: as a gap, and not as a
    /// line that leaves the chart.
    pub fn gaps(&mut self) -> &mut Self {
        if let Scale::Log { beyond, .. } | Scale::Logit { beyond } = &mut self.scale {
            *beyond = Beyond::Gap;
        }
        self
    }
}

/// A number or a date at which an axis ends, or `None` to follow the data.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct End(pub Option<f64>);

impl From<f64> for End {
    fn from(v: f64) -> Self {
        Self(Some(v))
    }
}

impl From<i32> for End {
    fn from(v: i32) -> Self {
        Self(Some(v.into()))
    }
}

impl From<Option<f64>> for End {
    fn from(v: Option<f64>) -> Self {
        Self(v)
    }
}

impl From<Date> for End {
    fn from(v: Date) -> Self {
        Self(Some(v.days()))
    }
}
