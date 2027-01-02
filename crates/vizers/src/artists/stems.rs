use super::{Artist, Common, Scope, common_setters};
use crate::axes::Axes;
use crate::color::Paint;
use crate::data::{Data, alike};
use crate::error::Result;
use crate::geom::{Path, Rect};
use crate::layout::{Chart, Extent, MarkerLook, Marks};
use crate::scene::{Shape, Stroke};
use crate::style::{Dash, Marker};

/// Points that stand on lines, for values that are only at some places, such as those of a signal.
#[derive(Clone, Debug, PartialEq)]
pub struct Stems {
    pub at: Vec<f64>,
    pub value: Vec<f64>,
    /// Where the lines start.
    pub bottom: f64,
    /// Whether the lines lie, and `at` is on `y`.
    pub sideways: bool,
    /// In space: the heads in place of `at` and `value`, and the axis that the lines go along.
    pub heads3: Option<(Vec<[f64; 3]>, usize)>,
    /// Of the lines.
    pub color: Option<Paint>,
    pub width: Option<f64>,
    pub dash: Dash,
    /// That of the style unless given.
    pub marker: Option<Marker>,
    pub marker_color: Option<Paint>,
    pub marker_size: Option<f64>,
    /// Whether there are points at the ends.
    pub heads: bool,
    /// Whether the line that they stand on is drawn, and in which colour if not in that of the axes.
    pub base: bool,
    pub base_color: Option<Paint>,
    pub base_dash: Dash,
    pub common: Common,
}

common_setters!(Stems);

impl Stems {
    pub fn color(&mut self, color: impl Into<Paint>) -> &mut Self {
        self.color = Some(color.into());
        self
    }

    pub fn marker(&mut self, marker: Marker) -> &mut Self {
        self.marker = Some(marker);
        self
    }

    pub fn bottom(&mut self, bottom: f64) -> &mut Self {
        self.bottom = bottom;
        self
    }

    fn point(&self, at: f64, value: f64) -> [f64; 2] {
        if self.sideways {
            [value, at]
        } else {
            [at, value]
        }
    }

    fn stroke(&self, chart: &Chart) -> Stroke {
        let width = self.width.unwrap_or(0.65 * chart.style.line_width);
        Stroke {
            dash: self.dash.lengths(width),
            ..Stroke::solid(chart.color(self.color, &self.common), width)
        }
    }

    fn head(&self, chart: &Chart) -> MarkerLook {
        let look = chart.look(&self.common);
        let color = chart.color(self.marker_color.or(self.color), &self.common);
        let size = self.marker_size.unwrap_or(chart.style.marker_size);
        let own = self.marker.as_ref().unwrap_or(&look.marker);
        let mut marker = chart.marker(own, size, color);
        if look.hollow && self.marker.is_none() {
            // The line must not be seen inside.
            marker.fill = Some(chart.style.paper);
            marker.stroke = Some(Stroke::solid(color, 1.2));
        }
        marker
    }
}

impl Axes {
    /// Points on lines from zero.
    pub fn stem(&mut self, x: impl Into<Data>, y: impl Into<Data>) -> Result<&mut Stems> {
        let (at, value) = self.numbers(x.into(), y.into())?;
        let common = self.common(2.0);
        let (color, width, dash, marker, marker_color, marker_size) = Default::default();
        Ok(self.add(Stems {
            at,
            value,
            bottom: 0.0,
            sideways: false,
            heads3: None,
            color,
            width,
            dash,
            marker,
            marker_color,
            marker_size,
            heads: true,
            base: true,
            base_color: None,
            base_dash: Dash::Solid,
            common,
        }))
    }
}

impl Axes {
    /// Points on lines in space that go along an axis from zero: 0 for `x`, 1 for `y`, 2 for `z`. The axes become a 3D chart if
    /// they were flat.
    pub fn stem3(
        &mut self,
        x: impl Into<Data>,
        y: impl Into<Data>,
        z: impl Into<Data>,
        axis: usize,
    ) -> Result<&mut Stems> {
        let [x, y, z] = alike([x.into(), y.into(), z.into()]);
        let (x, y) = self.numbers(x, y)?;
        let z = self.heights(z, x.len())?;
        let heads = (0..x.len()).map(|i| [x[i], y[i], z[i]]).collect();
        let stems = self.stem(Vec::<f64>::new(), Vec::<f64>::new())?;
        stems.heads3 = Some((heads, axis.min(2)));
        Ok(stems)
    }
}

impl Stems {
    fn draw3(&self, heads: &[[f64; 3]], axis: usize, chart: &Chart, marks: &mut Marks) {
        let foot = |head: &[f64; 3]| {
            let mut foot = *head;
            foot[axis] = self.bottom;
            foot
        };
        if self.base {
            let muted = chart.style.muted;
            let color = (self.base_color).map_or(muted, |c| chart.color(Some(c), &self.common));
            let feet: Vec<[f64; 3]> = heads.iter().map(foot).collect();
            marks.line(chart, &feet, &Stroke::solid(color, 1.0));
            marks.next_layer();
        }
        if self.dash != Dash::None {
            let stroke = self.stroke(chart);
            for head in heads {
                marks.line(chart, &[foot(head), *head], &stroke);
            }
            marks.next_layer();
        }
        if self.heads {
            let shown = heads.iter().filter(|v| chart.holds(**v));
            let places = shown.filter_map(|&v| chart.place(v, 0.0)).collect();
            chart.markers(&self.head(chart), places, marks);
        }
    }
}

impl Artist for Stems {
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
        if let Some((heads, along)) = &self.heads3 {
            heads.iter().for_each(|v| extent.add(v[axis]));
            extent.margin(0.05);
            if axis == *along {
                extent.reach(self.bottom);
                extent.to_zero();
            }
            return extent.room_for_names();
        }
        if axis == 2 {
            return extent.add(0.0);
        }
        if axis == usize::from(self.sideways) {
            self.at.iter().for_each(|&v| extent.add(v));
            extent.room_for_names();
            return extent.margin(0.04);
        }
        self.value.iter().for_each(|&v| extent.add(v));
        extent.reach(self.bottom);
        extent.margin(0.05);
        extent.to_zero();
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        if let Some((heads, axis)) = &self.heads3 {
            return self.draw3(heads, *axis, chart, marks);
        }
        let key = self.common.zorder;
        let place = |[x, y]: [f64; 2]| chart.place([x, y, 0.0], key);
        let points = self.at.iter().zip(&self.value);
        let (mut lines, mut heads, mut ends) = (Path::new(), Vec::new(), Vec::new());
        let (mut first, mut last) = (f64::INFINITY, f64::NEG_INFINITY);
        for (&at, &value) in points {
            let (foot, head) = (self.point(at, self.bottom), self.point(at, value));
            let (Some(a), Some(b)) = (place(foot), place(head)) else {
                continue;
            };
            (first, last) = (first.min(at), last.max(at));
            ends.extend([foot, head]);
            lines.extend(Path::segment(a.0, b.0));
            if chart.shown(head[0], head[1]) {
                heads.push(b);
            }
        }
        let clip = chart.clip(ends.into_iter());
        let base = [first, last].map(|v| self.point(v, self.bottom));
        if let (true, [Some(a), Some(b)]) = (self.base, base.map(place)) {
            let muted = chart.style.muted;
            let color = self
                .base_color
                .map_or(muted, |c| chart.color(Some(c), &self.common));
            let line = Shape::stroked(
                Path::segment(a.0, b.0),
                Stroke {
                    dash: self.base_dash.lengths(1.0),
                    ..Stroke::solid(color, 1.0)
                },
            );
            marks.push(
                key,
                Shape {
                    clip: clip.clone(),
                    ..line
                },
            );
        }
        if self.dash != Dash::None {
            let lines = Shape::stroked(lines, self.stroke(chart));
            marks.push(key, Shape { clip, ..lines });
        }
        if self.heads {
            chart.markers(&self.head(chart), heads, marks);
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let middle = crate::geom::Point::new(area.x + area.w / 2.0, area.y + area.h / 2.0);
        out.extend(self.head(chart).at(vec![middle]));
    }

    fn stands_on_zero(&self) -> bool {
        self.bottom == 0.0 && self.heads3.is_none()
    }

    fn is_sideways(&self) -> bool {
        self.sideways
    }
}
