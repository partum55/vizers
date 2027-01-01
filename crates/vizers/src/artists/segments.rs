use super::{Artist, Common, Scope, common_setters, one_or_each, pick, same_length};
use crate::axes::Axes;
use crate::color::Paint;
use crate::data::Data;
use crate::error::Result;
use crate::geom::{Path, Point, Rect};
use crate::layout::{Chart, Extent, Marks};
use crate::scene::{Shape, Stroke};
use crate::style::{Dash, Style};
use crate::tween::mix_all;

/// Lines that lie, or stand, each from one value to another.
#[derive(Clone, Debug, PartialEq)]
pub struct Segments {
    /// Where each line is: on `y`, or on `x` if they stand.
    pub at: Vec<f64>,
    /// One for all lines, or one for each.
    pub from: Vec<f64>,
    pub to: Vec<f64>,
    pub upright: bool,
    /// One for all lines or one for each, here and below. Empty is as the style has them.
    pub colors: Vec<Paint>,
    pub widths: Vec<f64>,
    pub dashes: Vec<Dash>,
    pub common: Common,
}

common_setters!(Segments);

impl Segments {
    pub fn color(&mut self, color: impl Into<Paint>) -> &mut Self {
        self.colors = vec![color.into()];
        self
    }

    /// A colour for each line.
    pub fn colors(&mut self, colors: Vec<Paint>) -> Result<&mut Self> {
        one_or_each("colours", colors.len(), self.at.len())?;
        self.colors = colors;
        Ok(self)
    }

    /// In points: one for all, or one for each.
    pub fn widths(&mut self, widths: Vec<f64>) -> Result<&mut Self> {
        one_or_each("widths", widths.len(), self.at.len())?;
        self.widths = widths;
        Ok(self)
    }

    /// One for all, or one for each.
    pub fn dashes(&mut self, dashes: Vec<Dash>) -> Result<&mut Self> {
        one_or_each("line styles", dashes.len(), self.at.len())?;
        self.dashes = dashes;
        Ok(self)
    }

    fn stroke(&self, i: usize, chart: &Chart) -> Option<Stroke> {
        let width = pick(&self.widths, i).unwrap_or(0.75 * chart.style.line_width);
        let dash = match self.dashes.as_slice() {
            [one] => one.clone(),
            each => each.get(i).cloned().unwrap_or_default(),
        };
        (dash != Dash::None && width > 0.0).then(|| Stroke {
            dash: dash.lengths(width),
            ..Stroke::solid(chart.color(pick(&self.colors, i), &self.common), width)
        })
    }
}

impl Axes {
    /// Lines that lie at these values of `y`, each from one value of `x` to another: one for all, or one for each.
    pub fn hlines(
        &mut self,
        y: impl Into<Data>,
        from: impl Into<Vec<f64>>,
        to: impl Into<Vec<f64>>,
    ) -> Result<&mut Segments> {
        self.segments(y.into(), from.into(), to.into(), false)
    }

    /// Lines that stand at these values of `x`, each from one value of `y` to another.
    pub fn vlines(
        &mut self,
        x: impl Into<Data>,
        from: impl Into<Vec<f64>>,
        to: impl Into<Vec<f64>>,
    ) -> Result<&mut Segments> {
        self.segments(x.into(), from.into(), to.into(), true)
    }

    fn segments(
        &mut self,
        at: Data,
        from: Vec<f64>,
        to: Vec<f64>,
        upright: bool,
    ) -> Result<&mut Segments> {
        for (what, ends) in [("the starts", &from), ("the ends", &to)] {
            if ends.len() != 1 {
                same_length(("the lines", at.len()), (what, ends.len()))?;
            }
        }
        let blank = Data::Numbers(vec![0.0; at.len()]);
        let at = if upright {
            self.numbers(at, blank)?.0
        } else {
            self.numbers(blank, at)?.1
        };
        let (colors, widths, dashes) = Default::default();
        Ok(self.add(Segments {
            at,
            from,
            to,
            upright,
            colors,
            widths,
            dashes,
            // The first colour, as in matplotlib, and that of the points that often stand at their ends.
            common: Common::plain(1.95),
        }))
    }
}

impl Artist for Segments {
    fn common(&self) -> &Common {
        &self.common
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.common
    }

    fn extent(&self, axis: usize, _: Scope, extent: &mut Extent) {
        if axis == 2 {
            return extent.add(0.0);
        }
        if axis == usize::from(!self.upright) {
            self.at.iter().for_each(|v| extent.add(*v));
            extent.room_for_names();
        } else {
            let ends = self.from.iter().chain(&self.to);
            ends.for_each(|v| extent.add(*v));
            extent.to_zero();
        }
        extent.margin(0.05);
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        for (i, &at) in self.at.iter().enumerate() {
            let (Some(from), Some(to)) = (pick(&self.from, i), pick(&self.to, i)) else {
                continue;
            };
            let ends = [from, to].map(|v| if self.upright { [at, v] } else { [v, at] });
            let places = ends.map(|[x, y]| chart.place([x, y, 0.0], self.common.zorder));
            let (Some(a), Some(b), Some(stroke)) = (places[0], places[1], self.stroke(i, chart))
            else {
                continue;
            };
            marks.push(
                (a.1 + b.1) / 2.0,
                Shape {
                    clip: chart.clip(ends.into_iter()),
                    ..Shape::stroked(Path::segment(a.0, b.0), stroke)
                },
            );
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let y = area.y + area.h / 2.0;
        let path = Path::segment(Point::new(area.x, y), Point::new(area.right(), y));
        out.extend(self.stroke(0, chart).map(|s| Shape::stroked(path, s)));
    }

    fn sample_width(&self, text_size: f64) -> f64 {
        1.5 * text_size
    }

    fn between(&self, to: &(dyn Artist + 'static), t: f64, _: &Style) -> Option<Box<dyn Artist>> {
        let to: &Self = to.get()?;
        let alike = self.at.len() == to.at.len() && self.upright == to.upright;
        let alike = alike && self.from.len() == to.from.len() && self.to.len() == to.to.len();
        alike.then(|| {
            let near = if t < 0.5 { self } else { to };
            Box::new(Self {
                at: mix_all(&self.at, &to.at, t),
                from: mix_all(&self.from, &to.from, t),
                to: mix_all(&self.to, &to.to, t),
                ..near.clone()
            }) as Box<dyn Artist>
        })
    }
}
