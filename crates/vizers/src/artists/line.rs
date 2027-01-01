use super::{Artist, Common, Scope, common_setters, same_length};
use crate::axes::Axes;
use crate::color::Paint;
use crate::data::{Data, alike};
use crate::error::Result;
use crate::geom::{Path, Point, Rect, thin};
use crate::layout::{Chart, Extent, MarkerLook, MarkerStyle, Marks, Place};
use crate::scene::{Shape, Stroke};
use crate::stat::Steps;
use crate::style::{Dash, LineFormat, Marker, Style};
use crate::tween;

/// Points joined in their order. What is not finite is a gap.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    /// Heights over the floor of a 3D chart; zero where absent.
    pub z: Option<Vec<f64>>,
    pub color: Option<Paint>,
    pub width: Option<f64>,
    pub dash: Option<Dash>,
    pub marker: Option<Marker>,
    pub marker_size: Option<f64>,
    pub markers: MarkerStyle,
    /// Whether its ends and corners are round. By itself a solid line has them round, and a dashed one has not.
    pub round: Option<bool>,
    /// Joins the points by steps in place of straight lines.
    pub steps: Option<Steps>,
    pub common: Common,
}

common_setters!(Line);

impl Line {
    pub fn color(&mut self, color: impl Into<Paint>) -> &mut Self {
        self.color = Some(color.into());
        self
    }

    /// Colour, dashes and marker in matplotlib's short form: `"r--o"`. What it does not say stays.
    pub fn format(&mut self, text: &str) -> Result<&mut Self> {
        let format = LineFormat::parse(text)?;
        self.color = format.color.or(self.color);
        self.dash = format.dash.or(self.dash.take());
        self.marker = format.marker.or(self.marker);
        Ok(self)
    }

    /// In points.
    pub fn width(&mut self, width: f64) -> &mut Self {
        self.width = Some(width);
        self
    }

    pub fn dash(&mut self, dash: Dash) -> &mut Self {
        self.dash = Some(dash);
        self
    }

    pub fn marker(&mut self, marker: Marker) -> &mut Self {
        self.marker = Some(marker);
        self
    }

    /// Where the line jumps from one value to the next, in place of going there straight.
    pub fn steps(&mut self, at: Steps) -> &mut Self {
        self.steps = Some(at);
        self
    }

    /// The diameter of the markers, in points.
    pub fn marker_size(&mut self, size: f64) -> &mut Self {
        self.marker_size = Some(size);
        self
    }

    /// Other points in space in place of these.
    pub fn set_data3(&mut self, x: Vec<f64>, y: Vec<f64>, z: Vec<f64>) -> Result<()> {
        same_length(("x", x.len()), ("y", y.len()))?;
        same_length(("x", x.len()), ("z", z.len()))?;
        (self.x, self.y, self.z) = (x, y, Some(z));
        Ok(())
    }

    /// Other points in place of these.
    pub fn set_data(&mut self, x: Vec<f64>, y: Vec<f64>) -> Result<()> {
        same_length(("x", x.len()), ("y", y.len()))?;
        if let Some(z) = &self.z {
            same_length(("x", x.len()), ("z", z.len()))?;
        }
        (self.x, self.y) = (x, y);
        Ok(())
    }
}

impl Axes {
    /// A line through the points.
    pub fn plot(&mut self, x: impl Into<Data>, y: impl Into<Data>) -> Result<&mut Line> {
        let (x, y) = self.numbers(x.into(), y.into())?;
        Ok(self.add_line(x, y, None))
    }

    /// A line in space, where one number does for all points. The axes become a 3D chart if they were flat.
    pub fn plot3(
        &mut self,
        x: impl Into<Data>,
        y: impl Into<Data>,
        z: impl Into<Data>,
    ) -> Result<&mut Line> {
        let [x, y, z] = alike([x.into(), y.into(), z.into()]);
        let (x, y) = self.numbers(x, y)?;
        let z = self.heights(z, x.len())?;
        Ok(self.add_line(x, y, Some(z)))
    }

    fn add_line(&mut self, x: Vec<f64>, y: Vec<f64>, z: Option<Vec<f64>>) -> &mut Line {
        let common = self.common(2.0);
        let (color, width, dash, marker, marker_size, steps) = Default::default();
        let (markers, round) = Default::default();
        self.add(Line {
            x,
            y,
            z,
            color,
            width,
            dash,
            marker,
            marker_size,
            markers,
            round,
            steps,
            common,
        })
    }
}

impl Line {
    fn stroke(&self, chart: &Chart) -> Option<Stroke> {
        let width = self.width.unwrap_or(chart.style.line_width);
        let dash = self
            .dash
            .clone()
            .unwrap_or_else(|| chart.style.look(self.common.series).dash);
        (dash != Dash::None && width > 0.0).then(|| Stroke {
            color: chart.color(self.color, &self.common),
            width,
            round: self.round.unwrap_or(dash == Dash::Solid),
            dash: dash.lengths(width),
        })
    }

    fn marker_look(&self, chart: &Chart, most: f64) -> Option<MarkerLook> {
        let size = self
            .marker_size
            .unwrap_or(chart.style.marker_size)
            .min(most);
        self.marker.map(|marker| {
            let color = chart.color(self.color, &self.common);
            chart.marker_as(&self.markers, marker, size, color)
        })
    }
}

impl Artist for Line {
    fn common(&self) -> &Common {
        &self.common
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.common
    }

    fn has_own_color(&self) -> bool {
        self.color.is_some()
    }

    fn extent(&self, axis: usize, scope: Scope, extent: &mut Extent) {
        match [Some(&self.x), Some(&self.y), self.z.as_ref()][axis] {
            Some(values) => values.iter().for_each(|&v| extent.add(v)),
            None => extent.add(0.0),
        }
        // A line goes from side to side, and its heights are best read from zero if that is near.
        let along = axis == 0 && scope.flat;
        extent.margin(if along { 0.02 } else { 0.05 });
        if !along {
            extent.to_zero();
        }
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let z = |i: usize| self.z.as_ref().map_or(0.0, |z| z[i]);
        let places: Vec<Option<Place>> = (0..self.x.len())
            .map(|i| chart.place([self.x[i], self.y[i], z(i)], self.common.zorder))
            .collect();
        if let Some(stroke) = self.stroke(chart) {
            if chart.space.is_flat() {
                // The corners of the steps, if it goes by steps.
                let corners = self.steps.map(|at| {
                    let (x, y) = at.corners(&self.x, &self.y);
                    let place = |(x, y)| chart.place([x, y, 0.0], self.common.zorder);
                    x.into_iter().zip(y).map(place).collect::<Vec<_>>()
                });
                let places = corners.as_ref().unwrap_or(&places);
                let mut path = Path::new();
                for run in places.split(Option::is_none).filter(|run| run.len() > 1) {
                    let points: Vec<Point> = run.iter().flatten().map(|p| p.0).collect();
                    // Half a pixel of a PNG of 200 pixels per inch.
                    path.line_through(&thin(&points, 0.18));
                }
                let points = self.x.iter().zip(&self.y).map(|(&x, &y)| [x, y]);
                marks.push(
                    self.common.zorder,
                    Shape {
                        clip: chart.clip(points),
                        ..Shape::stroked(path, stroke)
                    },
                );
            } else {
                let points: Vec<[f64; 3]> = (0..self.x.len())
                    .map(|i| [self.x[i], self.y[i], z(i)])
                    .collect();
                marks.line(chart, &points, &stroke);
            }
        }
        if let Some(look) = self.marker_look(chart, f64::INFINITY) {
            let shown = (0..self.x.len()).filter(|&i| {
                self.markers.every.has(i) && chart.holds([self.x[i], self.y[i], z(i)])
            });
            chart.markers(&look, shown.filter_map(|i| places[i]).collect(), marks);
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let y = area.y + area.h / 2.0;
        if let Some(stroke) = self.stroke(chart) {
            let inset = if stroke.round {
                stroke.width / 2.0
            } else {
                0.0
            };
            let path = Path::segment(
                Point::new(area.x + inset, y),
                Point::new(area.right() - inset, y),
            );
            out.push(Shape::stroked(path, stroke));
        }
        if let Some(look) = self.marker_look(chart, chart.style.text_size) {
            out.push(look.at(vec![Point::new(area.x + area.w / 2.0, y)]));
        }
    }

    fn between(
        &self,
        to: &(dyn Artist + 'static),
        t: f64,
        style: &Style,
    ) -> Option<Box<dyn Artist>> {
        Some(Box::new(tween::lines(self, to.get()?, t, style)))
    }

    fn obstacles(&self, chart: &Chart, out: &mut Vec<Rect>) {
        const STEP: f64 = 5.0;
        let Some(stroke) = self.stroke(chart) else {
            return;
        };
        let place = |i: usize| {
            let at = [self.x[i], self.y[i], self.z.as_ref().map_or(0.0, |z| z[i])];
            chart.place(at, 0.0).map(|p| p.0)
        };
        let points: Vec<Point> = (0..self.x.len()).filter_map(place).collect();
        let wide = stroke.width.max(STEP);
        for pair in thin(&points, STEP).windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let steps = ((b.x - a.x).hypot(b.y - a.y) / STEP)
                .ceil()
                .clamp(1.0, 500.0);
            for k in 0..steps as u32 {
                let t = (f64::from(k) + 0.5) / steps;
                let p = Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
                out.push(Rect::new(p.x - wide / 2.0, p.y - wide / 2.0, wide, wide));
            }
        }
    }

    fn sample_width(&self, text_size: f64) -> f64 {
        1.5 * text_size
    }
}
