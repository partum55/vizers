use super::scale::{Shaded, Shades};
use std::sync::Arc;

use super::{Artist, Colors, Common, Scope, common_setters, one_or_each, pick, same_length};
use crate::axes::Axes;
use crate::color::{Color, Paint};
use crate::data::{Data, alike};
use crate::error::{Error, Result};
use crate::geom::{Point, Rect};
use crate::hatch::Hatch;
use crate::layout::{Chart, Extent, MarkerLook, Marks, Place};
use crate::norm::Norm;
use crate::scene::{Shape, Stroke};
use crate::style::{Look, Marker, Style};
use crate::tween;

#[derive(Clone, Debug, PartialEq)]
pub struct Scatter {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub z: Option<Vec<f64>>,
    /// One for all points, or one for each.
    pub colors: Vec<Paint>,
    pub edge: Option<Color>,
    pub edge_width: Option<f64>,
    /// Lines around the points where each has its own: colour and width, one for all or one for each. They win over `edge`.
    pub edges: Vec<(Color, f64)>,
    /// Patterns on the points, taken in turn.
    pub hatches: Vec<Option<Hatch>>,
    /// The address that each point leads to, in an SVG or a PDF, taken in turn.
    pub links: Vec<Option<Arc<str>>>,
    /// Diameters in points: one for all, or one for each.
    pub sizes: Vec<f64>,
    pub marker: Option<Marker>,
    /// How solid each point is, in place of one for all.
    alphas: Vec<f64>,
    /// A number for each point that decides its colour, in place of `colors`.
    numbers: Option<Vec<f64>>,
    shades: Shades,
    /// In space, whether points fade the farther they are.
    pub fading: bool,
    pub common: Common,
}

common_setters!(Scatter);

impl Scatter {
    pub fn color(&mut self, color: impl Into<Paint>) -> &mut Self {
        self.colors = vec![color.into()];
        self
    }

    /// A colour for each point.
    pub fn colors(&mut self, colors: Vec<Paint>) -> Result<&mut Self> {
        one_or_each("colours", colors.len(), self.x.len())?;
        self.colors = colors;
        Ok(self)
    }

    /// How solid each point is, or nothing for one that is the same for all.
    pub fn set_alphas(&mut self, alphas: Vec<f64>) -> Result<&mut Self> {
        if !alphas.is_empty() {
            same_length(("x", self.x.len()), ("alpha", alphas.len()))?;
        }
        self.alphas = alphas;
        Ok(self)
    }

    /// Colours each point by a number of its own. One whose number is missing is not drawn.
    pub fn set_numbers(&mut self, numbers: Vec<f64>) -> Result<&mut Self> {
        same_length(("x", self.x.len()), ("the numbers", numbers.len()))?;
        self.shades.fit(self.shades.norm().clone(), &numbers)?;
        self.numbers = Some(numbers);
        Ok(self)
    }

    pub fn numbers(&self) -> Option<&[f64]> {
        self.numbers.as_deref()
    }

    /// A line around each point: its colour, and its width in points.
    pub fn edges(&mut self, edges: Vec<(Color, f64)>) -> Result<&mut Self> {
        one_or_each("edges", edges.len(), self.x.len())?;
        self.edges = edges;
        Ok(self)
    }

    /// The diameter in points.
    pub fn size(&mut self, size: f64) -> &mut Self {
        self.sizes = vec![size];
        self
    }

    /// A diameter for each point.
    pub fn sizes(&mut self, sizes: Vec<f64>) -> Result<&mut Self> {
        one_or_each("sizes", sizes.len(), self.x.len())?;
        self.sizes = sizes;
        Ok(self)
    }

    pub fn marker(&mut self, marker: Marker) -> &mut Self {
        self.marker = Some(marker);
        self
    }

    /// Other points in place of these. Colours and sizes that were given for each have to be as many.
    pub fn set_data(&mut self, x: Vec<f64>, y: Vec<f64>) -> Result<()> {
        same_length(("x", x.len()), ("y", y.len()))?;
        one_or_each("colours", self.colors.len(), x.len())?;
        one_or_each("sizes", self.sizes.len(), x.len())?;
        one_or_each("edges", self.edges.len(), x.len())?;
        if let Some(numbers) = &self.numbers {
            same_length(("x", x.len()), ("the numbers", numbers.len()))?;
        }
        if let Some(z) = &self.z {
            same_length(("x", x.len()), ("z", z.len()))?;
        }
        (self.x, self.y) = (x, y);
        Ok(())
    }
}

impl Axes {
    /// Points on their own.
    pub fn scatter(&mut self, x: impl Into<Data>, y: impl Into<Data>) -> Result<&mut Scatter> {
        let (x, y) = self.numbers(x.into(), y.into())?;
        Ok(self.add_scatter(x, y, None))
    }

    /// Points in space, where one number does for all of them. The axes become a 3D chart if they were flat.
    pub fn scatter3(
        &mut self,
        x: impl Into<Data>,
        y: impl Into<Data>,
        z: impl Into<Data>,
    ) -> Result<&mut Scatter> {
        let [x, y, z] = alike([x.into(), y.into(), z.into()]);
        let (x, y) = self.numbers(x, y)?;
        let z = self.heights(z, x.len())?;
        Ok(self.add_scatter(x, y, Some(z)))
    }

    fn add_scatter(&mut self, x: Vec<f64>, y: Vec<f64>, z: Option<Vec<f64>>) -> &mut Scatter {
        let common = self.common(3.0);
        let (colors, sizes, edge, edge_width, marker, numbers) = Default::default();
        self.add(Scatter {
            x,
            y,
            z,
            colors,
            edge,
            edge_width,
            edges: Vec::new(),
            hatches: Vec::new(),
            links: Vec::new(),
            sizes,
            marker,
            alphas: Vec::new(),
            numbers,
            shades: Shades::plain(),
            fading: false,
            common,
        })
    }
}

impl Scatter {
    fn look(
        &self,
        chart: &Chart,
        size: f64,
        color: Color,
        alpha: f64,
        edge: Option<(Color, f64)>,
    ) -> MarkerLook {
        let look = chart.look(&self.common);
        let own = self.marker.as_ref().unwrap_or(&look.marker);
        let mut marker = chart.marker(own, size, color);
        let width = self.edge_width.unwrap_or(1.2);
        if let Some((edge, width)) = edge.or(self.edge.map(|edge| (edge, width))) {
            marker.stroke = Some(own.stroke(edge.fade(alpha), width));
        } else if look.hollow && self.marker.is_none() {
            marker.fill = None;
            marker.stroke = Some(Stroke::solid(color, width));
        }
        marker
    }
}

impl Shaded for Scatter {
    fn shades(&self) -> &Shades {
        &self.shades
    }

    fn shades_mut(&mut self) -> &mut Shades {
        &mut self.shades
    }

    fn numbers(&self) -> Option<&[f64]> {
        self.numbers.as_deref()
    }

    fn set_norm(&mut self, norm: Norm) -> Result<()> {
        let Some(numbers) = &self.numbers else {
            return Err(Error::value(
                "these points have no numbers to colour them by",
            ));
        };
        self.shades.fit(norm, numbers)
    }
}

impl Artist for Scatter {
    fn common(&self) -> &Common {
        &self.common
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.common
    }

    fn shades_end(&self) -> Option<(f64, f64)> {
        self.numbers.as_ref().and(self.shades.ends())
    }

    fn end_shades(&mut self, ends: (f64, f64)) {
        self.shades.end_at(ends);
    }

    fn colors(&self, style: &Style, _: &Look) -> Option<Colors<'_>> {
        self.numbers.as_ref()?;
        Some(self.shades.colors(style, self.common.alpha))
    }

    fn has_own_color(&self) -> bool {
        !self.colors.is_empty() || self.numbers.is_some()
    }

    fn extent(&self, axis: usize, _: Scope, extent: &mut Extent) {
        match [Some(&self.x), Some(&self.y), self.z.as_ref()][axis] {
            Some(values) => values.iter().for_each(|&v| extent.add(v)),
            None => extent.add(0.0),
        }
        extent.margin(0.05);
        extent.to_zero();
        extent.room_for_names();
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let map = self.shades.map(chart.style);
        // The nearest and the farthest that the box of the chart goes.
        let corner = |i: u8| [0, 1, 2].map(|k| f64::from(i >> k & 1));
        let ends = (0..8).map(|i| -chart.space.place(corner(i)).depth);
        let (far, near) = ends.fold((f64::INFINITY, f64::NEG_INFINITY), |e, v| {
            (e.0.min(v), e.1.max(v))
        });
        // All points of one look are one shape.
        type One<'a> = (
            f64,
            Color,
            f64,
            Option<(Color, f64)>,
            Option<&'a Hatch>,
            Option<Arc<str>>,
        );
        fn turn<T>(all: &[Option<T>], i: usize) -> Option<&T> {
            all.get(i % all.len().max(1))?.as_ref()
        }
        let mut groups: Vec<(One, Vec<Place>)> = Vec::new();
        for i in 0..self.x.len() {
            let at = [self.x[i], self.y[i], self.z.as_ref().map_or(0.0, |z| z[i])];
            let Some(place) = chart
                .place(at, self.common.zorder)
                .filter(|_| chart.holds(at))
            else {
                continue;
            };
            let size = pick(&self.sizes, i).unwrap_or(chart.style.marker_size);
            let alpha = self.alphas.get(i).copied().unwrap_or(self.common.alpha);
            let color = match self.numbers.as_ref().and_then(|n| n.get(i)) {
                Some(&v) => map.at(self.shades.fitted().apply(v)).fade(alpha),
                None => match pick(&self.colors, i) {
                    Some(paint) => chart.style.color(paint).fade(alpha),
                    None => chart.look(&self.common).color.fade(alpha),
                },
            };
            let color = if self.fading && near > far {
                color.fade(1.0 - 0.7 * (near - place.1) / (near - far))
            } else {
                color
            };
            let edge = pick(&self.edges, i);
            let hatch = turn(&self.hatches, i);
            let link = turn(&self.links, i).cloned();
            if color.a == 0 && self.edge.is_none() && edge.is_none() && hatch.is_none() {
                continue;
            }
            match groups.last_mut() {
                Some(g) if g.0 == (size, color, alpha, edge, hatch, link.clone()) => {
                    g.1.push(place)
                }
                _ => groups.push(((size, color, alpha, edge, hatch, link), vec![place])),
            }
        }
        for ((size, color, alpha, edge, hatch, link), places) in groups {
            let look = self.look(chart, size, color, alpha, edge);
            let Some(hatch) = hatch.filter(|_| chart.space.is_flat()) else {
                chart.markers(&look, places, marks);
                marks.link_last(link);
                continue;
            };
            let line = look.stroke.as_ref().map_or(color, |s| s.color);
            let line = if color.a > 0 && edge.is_none() && self.edge.is_none() {
                super::on(chart, color)
            } else {
                line
            };
            for place in places {
                chart.markers(&look, vec![place], marks);
                marks.link_last(link.clone());
                let area = look.path.clone().translated(place.0.x, place.0.y);
                for shape in hatch.shapes(&area, line, None) {
                    marks.push(place.1, shape);
                }
            }
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let size = pick(&self.sizes, 0)
            .unwrap_or(chart.style.marker_size)
            .clamp(4.0, chart.style.text_size);
        let color = match &self.numbers {
            Some(_) => self.shades.map(chart.style).at(0.5).fade(self.common.alpha),
            None => chart.color(self.colors.first().copied(), &self.common),
        };
        let middle = Point::new(area.x + area.w / 2.0, area.y + area.h / 2.0);
        out.extend(
            self.look(chart, size, color, self.common.alpha, pick(&self.edges, 0))
                .at(vec![middle]),
        );
    }

    fn between(
        &self,
        to: &(dyn Artist + 'static),
        t: f64,
        style: &Style,
    ) -> Option<Box<dyn Artist>> {
        Some(Box::new(tween::points(self, to.get()?, t, style)))
    }

    fn obstacles(&self, chart: &Chart, out: &mut Vec<Rect>) {
        let size = |i| pick(&self.sizes, i).unwrap_or(chart.style.marker_size);
        for i in 0..self.x.len().min(5000) {
            let at = [self.x[i], self.y[i], self.z.as_ref().map_or(0.0, |z| z[i])];
            if let Some((p, _)) = chart.place(at, 0.0) {
                let s = size(i);
                out.push(Rect::new(p.x - s / 2.0, p.y - s / 2.0, s, s));
            }
        }
    }

    fn points(&self, chart: &Chart, out: &mut Vec<Point>) {
        let at = |i: usize| [self.x[i], self.y[i], self.z.as_ref().map_or(0.0, |z| z[i])];
        let shown = (0..self.x.len().min(5000)).filter(|&i| chart.holds(at(i)));
        out.extend(shown.filter_map(|i| chart.place(at(i), 0.0)).map(|p| p.0));
    }

    fn wants_full_grid(&self) -> bool {
        true
    }
}
