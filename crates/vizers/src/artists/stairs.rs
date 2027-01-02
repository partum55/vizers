use super::contours::bent;
use super::{Artist, Common, Scope, common_setters, one_or_each, pick};
use crate::axes::Axes;
use crate::color::{Color, Paint};
use crate::error::{Error, Result};
use crate::geom::{Path, Point, Rect};
use crate::hatch::Hatch;
use crate::layout::{Chart, Extent, Marks};
use crate::scene::{Shape, Stroke};
use crate::style::Dash;

/// Values that each hold from one edge to the next, as one outline: a histogram that is counted already, or a price over time.
#[derive(Clone, Debug, PartialEq)]
pub struct Stairs {
    values: Vec<f64>,
    /// One more than there are values.
    edges: Vec<f64>,
    /// Where the stairs start and end: one for all or one for each. Empty leaves both ends open, and a filled one on zero.
    pub base: Vec<f64>,
    /// Whether the area under the stairs is drawn, in place of a line.
    pub filled: bool,
    /// Whether the edges are on the `y` axis.
    pub sideways: bool,
    pub color: Option<Paint>,
    /// The colour of a line around an area.
    pub edge: Option<Color>,
    /// Of the line, in points.
    pub width: Option<f64>,
    pub dash: Option<Dash>,
    /// On the area.
    pub hatch: Option<Hatch>,
    pub common: Common,
}

common_setters!(Stairs);

impl Stairs {
    pub fn color(&mut self, color: impl Into<Paint>) -> &mut Self {
        self.color = Some(color.into());
        self
    }

    /// Draws the area in place of the line.
    pub fn filled(&mut self) -> &mut Self {
        self.filled = true;
        self.common.zorder = 1.0;
        self
    }

    /// What the stairs stand on: one for all or one for each.
    pub fn base(&mut self, base: Vec<f64>) -> Result<&mut Self> {
        one_or_each("base lines", base.len(), self.values.len())?;
        self.base = base;
        Ok(self)
    }

    /// The values and the edges.
    pub fn data(&self) -> (&[f64], &[f64]) {
        (&self.values, &self.edges)
    }

    /// Other values, and other edges if there are some.
    pub fn set_data(&mut self, values: Vec<f64>, edges: Option<Vec<f64>>) -> Result<()> {
        let edges = edges.unwrap_or_else(|| self.edges.clone());
        check(&values, &edges)?;
        one_or_each("base lines", self.base.len(), values.len())?;
        (self.values, self.edges) = (values, edges);
        Ok(())
    }

    fn turn(&self, [along, value]: [f64; 2]) -> [f64; 2] {
        if self.sideways {
            [value, along]
        } else {
            [along, value]
        }
    }

    fn base_at(&self, i: usize) -> f64 {
        pick(&self.base, i).unwrap_or(0.0)
    }

    /// The corners of each part without gaps: along the top, and back along the base.
    fn parts(&self) -> Vec<[Vec<[f64; 2]>; 2]> {
        let mut parts = Vec::new();
        let (mut top, mut base) = (Vec::new(), Vec::new());
        for (i, &v) in self.values.iter().enumerate() {
            if !v.is_finite() {
                if !top.is_empty() {
                    parts.push([std::mem::take(&mut top), std::mem::take(&mut base)]);
                }
                continue;
            }
            for e in &self.edges[i..i + 2] {
                top.push([*e, v]);
                base.push([*e, self.base_at(i)]);
            }
        }
        if !top.is_empty() {
            parts.push([top, base]);
        }
        parts
    }

    fn stroke(&self, chart: &Chart) -> Option<Stroke> {
        let color = if self.filled {
            self.edge?.fade(self.common.alpha)
        } else {
            self.edge.map_or_else(
                || chart.color(self.color, &self.common),
                |c| c.fade(self.common.alpha),
            )
        };
        let usual = if self.filled {
            1.0
        } else {
            0.8 * chart.style.line_width
        };
        let width = self.width.unwrap_or(usual);
        let dash = self.dash.clone().unwrap_or_else(|| {
            if self.filled {
                Dash::Solid
            } else {
                chart.look(&self.common).dash
            }
        });
        (dash != Dash::None && width > 0.0).then(|| Stroke {
            dash: dash.lengths(width),
            round: false,
            ..Stroke::solid(color, width)
        })
    }
}

fn check(values: &[f64], edges: &[f64]) -> Result<()> {
    if edges.len() != values.len() + 1 || edges.iter().any(|e| !e.is_finite()) {
        return Err(Error::value(format!(
            "{} edges for {} values: there is one more edge, and none is a gap",
            edges.len(),
            values.len()
        )));
    }
    Ok(())
}

impl Axes {
    /// An outline that holds each value from one edge to the next. There is one more edge than values.
    pub fn stairs(&mut self, values: Vec<f64>, edges: Vec<f64>) -> Result<&mut Stairs> {
        check(&values, &edges)?;
        let common = self.common(2.0);
        let (color, edge, width, dash) = Default::default();
        Ok(self.add(Stairs {
            values,
            edges,
            base: vec![0.0],
            filled: false,
            sideways: false,
            color,
            edge,
            width,
            dash,
            hatch: None,
            common,
        }))
    }
}

impl Artist for Stairs {
    fn common(&self) -> &Common {
        &self.common
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.common
    }

    fn has_own_color(&self) -> bool {
        self.color.is_some()
    }

    fn extent(&self, axis: usize, _: Scope, extent: &mut Extent) {
        if axis == 2 {
            return extent.add(0.0);
        }
        if axis == usize::from(self.sideways) {
            return self.edges.iter().for_each(|&v| extent.add(v));
        }
        self.values.iter().for_each(|&v| extent.add(v));
        self.base.iter().for_each(|&v| extent.reach(v));
        if self.filled {
            extent.reach(self.base_at(0));
        }
        extent.margin(0.05);
        extent.to_zero();
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let key = self.common.zorder;
        let page = |line: &[[f64; 2]]| -> Vec<Point> {
            let mut line: Vec<[f64; 2]> = line.iter().map(|p| self.turn(*p)).collect();
            if chart.space.is_round() {
                line = bent(&line, false);
            }
            let place = |p: &[f64; 2]| chart.place([p[0], p[1], 0.0], key).map(|p| p.0);
            line.iter().filter_map(place).collect()
        };
        let parts = self.parts();
        let corners = parts.iter().flat_map(|p| p.iter().flatten());
        let clip = chart.clip(corners.map(|p| self.turn(*p)));
        let (mut area, mut line) = (Path::new(), Path::new());
        for [top, base] in &parts {
            let (top, mut back) = (page(top), page(base));
            back.reverse();
            let around: Vec<Point> = top.iter().chain(&back).copied().collect();
            if self.filled || self.hatch.is_some() {
                area.extend(Path::polygon(&around));
            }
            if self.base.is_empty() {
                line.line_through(&top);
            } else if self.filled || self.base.len() > 1 {
                line.extend(Path::polygon(&around));
            } else if let (Some(last), Some(first)) = (back.first(), back.last()) {
                let mut open = vec![*first];
                open.extend(&top);
                open.push(*last);
                line.line_through(&open);
            }
        }
        let hatch = self.hatch.as_ref();
        if self.filled {
            let color = chart.area_color(self.color, &self.common);
            marks.area(key, &area, color, None, hatch, clip.clone(), chart);
        } else if let (Some(hatch), Some(stroke)) = (hatch, self.stroke(chart)) {
            for shape in hatch.shapes(&area, stroke.color, clip.clone()) {
                marks.push(key, shape);
            }
        }
        if let Some(stroke) = self.stroke(chart) {
            marks.push(
                key,
                Shape {
                    clip,
                    ..Shape::stroked(line, stroke)
                },
            );
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let square = Rect::new(area.x + (area.w - area.h) / 2.0, area.y, area.h, area.h);
        if self.filled {
            let color = chart.area_color(self.color, &self.common);
            return match &self.hatch {
                Some(_) => chart.sample_area(area, color, None, self.hatch.as_ref(), out),
                None => out.push(Shape::filled(Path::rect(square), color)),
            };
        }
        if let Some(stroke) = self.stroke(chart) {
            let y = area.y + area.h / 2.0;
            let path = Path::segment(Point::new(area.x, y), Point::new(area.right(), y));
            out.push(Shape::stroked(path, stroke));
        }
    }

    fn sample_width(&self, text_size: f64) -> f64 {
        if self.filled {
            0.75 * text_size
        } else {
            1.5 * text_size
        }
    }

    fn stands_on_zero(&self) -> bool {
        self.base == [0.0]
    }

    fn is_sideways(&self) -> bool {
        self.sideways
    }
}
