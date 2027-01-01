use super::group::count;
use super::{Artist, Common, Scope, common_setters, same_length};
use crate::axes::Axes;
use crate::color::{Color, Paint};
use crate::data::Data;
use crate::error::Result;
use crate::geom::{Path, Point, Rect};
use crate::hatch::Hatch;
use crate::layout::{Chart, Extent, Marks};
use crate::scene::{Shape, Stroke};
use crate::stat::{Baseline, Steps, between, stack};
use crate::style::Dash;

/// How opaque a band is at first, so that the line in it is seen.
const BAND: f64 = 0.3;

/// The area between two curves: a band about a line, or a layer of a stack. What is not finite is a gap.
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    pub x: Vec<f64>,
    pub low: Vec<f64>,
    pub high: Vec<f64>,
    /// The points that it is drawn at; `None` for all.
    pub only: Option<Vec<bool>>,
    /// Whether it goes on to where the curves cross, where `only` would end it at a point before.
    pub to_crossings: bool,
    pub steps: Option<Steps>,
    /// Whether `x` is along the `y` axis.
    pub sideways: bool,
    pub color: Option<Paint>,
    /// The colour of a line around it, and its width in points.
    pub edge: Option<(Color, f64)>,
    /// Of that line.
    pub dash: Dash,
    pub hatch: Option<Hatch>,
    /// Whether a thin line in the colour of the slide parts it from the layer under it.
    pub parted: bool,
    /// Whether it is a layer of a stack, which has its colour from the same cycle as lines.
    layer: bool,
    pub common: Common,
}

common_setters!(Area);

impl Area {
    pub fn color(&mut self, color: impl Into<Paint>) -> &mut Self {
        self.color = Some(color.into());
        self
    }

    /// Draws it only where this holds, and with `to_crossings` from and to where the curves cross.
    pub fn only(&mut self, only: Vec<bool>, to_crossings: bool) -> Result<&mut Self> {
        same_length(("x", self.x.len()), ("where", only.len()))?;
        (self.only, self.to_crossings) = (Some(only), to_crossings);
        Ok(self)
    }

    pub fn hatch(&mut self, hatch: Hatch) -> &mut Self {
        self.hatch = Some(hatch);
        self
    }

    pub fn steps(&mut self, at: Steps) -> &mut Self {
        self.steps = Some(at);
        self
    }

    fn look(&self, chart: &Chart) -> (Color, Option<Stroke>) {
        let edge = self
            .edge
            .filter(|e| e.1 > 0.0 && e.0.a > 0 && self.dash != Dash::None);
        let edge = edge.map(|(color, width)| Stroke {
            round: self.dash == Dash::Solid,
            dash: self.dash.lengths(width),
            ..Stroke::solid(color.fade(self.common.alpha), width)
        });
        (chart.area_color(self.color, &self.common), edge)
    }

    fn turn(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        if self.sideways { [y, x] } else { [x, y] }
    }
}

impl Axes {
    /// The area between two curves, of which one may be a number. The first takes the colour of the first line, the second that of the second, ..., so that
    /// a band goes with its line. It is see-through unless told otherwise.
    pub fn fill_between(
        &mut self,
        x: impl Into<Data>,
        low: impl Into<Data>,
        high: impl Into<Data>,
    ) -> Result<&mut Area> {
        let x = x.into();
        let low = low.into().for_all(x.len());
        let (x, low) = self.numbers(x, low)?;
        let high = high.into().for_all(x.len());
        let (_, high) = self.numbers(Data::Numbers(x.clone()), high)?;
        Ok(self.band(x, low, high, false))
    }

    /// The same between two curves that go up: `x` from `left` to `right` at each `y`.
    pub fn fill_betweenx(
        &mut self,
        y: impl Into<Data>,
        left: impl Into<Data>,
        right: impl Into<Data>,
    ) -> Result<&mut Area> {
        let y = y.into();
        let left = left.into().for_all(y.len());
        let (left, y) = self.numbers(left, y)?;
        let right = right.into().for_all(y.len());
        let (right, _) = self.numbers(right, Data::Numbers(y.clone()))?;
        Ok(self.band(y, left, right, true))
    }

    fn band(&mut self, x: Vec<f64>, low: Vec<f64>, high: Vec<f64>, sideways: bool) -> &mut Area {
        let common = Common {
            alpha: BAND,
            series: count(&self.artists, |a: &Area| !a.layer && a.color.is_none()),
            ..self.common_of_more(1.0)
        };
        self.next_series -= 1;
        let (only, steps, color, edge, dash, hatch) = Default::default();
        self.add(Area {
            x,
            low,
            high,
            only,
            to_crossings: false,
            steps,
            sideways,
            color,
            edge,
            dash,
            hatch,
            parted: false,
            layer: false,
            common,
        })
    }

    /// Layers on each other, each as high as its values.
    pub fn stackplot(
        &mut self,
        x: impl Into<Data>,
        layers: &[Vec<f64>],
        baseline: Baseline,
    ) -> Result<Vec<&mut Area>> {
        let x = x.into();
        for layer in layers {
            same_length(("x", x.len()), ("a layer", layer.len()))?;
        }
        let edges = stack(layers, baseline)?;
        let blank = Data::Numbers(vec![0.0; x.len()]);
        let (x, _) = self.numbers(x, blank)?;
        let first = self.artists.len();
        self.settle();
        for (i, pair) in edges.windows(2).enumerate() {
            let common = self.common_of_more(1.0);
            let layer = self.band(x.clone(), pair[0].clone(), pair[1].clone(), false);
            (layer.common, layer.layer, layer.parted) = (common, true, i > 0);
        }
        let new = self.artists[first..].iter_mut();
        Ok(new.filter_map(|a| a.get_mut()).collect())
    }
}

impl Artist for Area {
    fn common(&self) -> &Common {
        &self.common
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.common
    }

    fn has_own_color(&self) -> bool {
        self.layer && self.color.is_some()
    }

    fn extent(&self, axis: usize, _: Scope, extent: &mut Extent) {
        if axis == 2 {
            return extent.add(0.0);
        }
        if axis == usize::from(self.sideways) {
            self.x.iter().for_each(|&v| extent.add(v));
            return extent.margin(0.02);
        }
        let values = self.low.iter().chain(&self.high);
        values.for_each(|&v| extent.add(v));
        extent.margin(0.05);
        extent.to_zero();
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let key = self.common.zorder;
        let place = |p: &[f64; 2]| {
            let [x, y] = self.turn(*p);
            chart.place([x, y, 0.0], key).map(|p| p.0)
        };
        let only = self.only.as_deref();
        // Lengths were checked when it was made.
        let Ok(outlines) = between(
            &self.x,
            &self.low,
            &self.high,
            only,
            self.to_crossings,
            self.steps,
        ) else {
            return;
        };
        let clip = chart.clip(outlines.iter().flatten().map(|p| self.turn(*p)));
        let (mut path, mut bottom) = (Path::new(), Path::new());
        for outline in &outlines {
            let points: Vec<Point> = outline.iter().filter_map(place).collect();
            path.extend(Path::polygon(&points));
            bottom.line_through(&points[points.len() / 2..]);
        }
        let (color, edge) = self.look(chart);
        marks.area(
            key,
            &path,
            color,
            edge,
            self.hatch.as_ref(),
            clip.clone(),
            chart,
        );
        if self.parted {
            let line = Stroke {
                round: true,
                ..Stroke::solid(chart.style.paper, 1.2 * chart.style.halo)
            };
            marks.push(
                key,
                Shape {
                    clip: clip.clone(),
                    ..Shape::stroked(bottom, line)
                },
            );
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let (color, edge) = self.look(chart);
        chart.sample_area(area, color, edge, self.hatch.as_ref(), out);
    }
}
