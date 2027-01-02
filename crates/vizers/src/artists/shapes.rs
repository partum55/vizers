use super::scale::{Shaded, Shades};
use super::{Artist, Colors, Common, Scope, common_setters, same_length};
use crate::axes::Axes;
use crate::color::{Color, Paint};
use crate::error::{Error, Result};
use crate::geom::{Path, Point, Rect};
use crate::hatch::Hatch;
use crate::layout::{Chart, Extent, Marks};
use crate::norm::Norm;
use crate::scene::{Shape, Stroke};
use crate::style::{Dash, Look, Style};
use crate::transform::{Affine, Transform};

/// Many shapes that are one artist. Whatever there is less of than there are shapes is taken in turn: outlines, places, colours
/// and lines alike.
#[derive(Clone, Debug, PartialEq)]
pub struct Shapes {
    pub outlines: Vec<Path>,
    /// What happens to each outline before anything else, such as its size and how it is turned.
    pub turns: Vec<Affine>,
    /// How long 1 is in the outlines. `None` is the data, or what the transform of the artist makes of them.
    pub unit: Option<ShapeUnit>,
    /// Where the origin of each is put. Without them the shapes are where their own numbers say.
    pub places: Vec<[f64; 2]>,
    /// What the numbers of the places mean, if not the data.
    pub places_through: Option<Transform>,
    /// Of what is inside.
    pub colors: Vec<Paint>,
    /// Of the lines around them, which are there if these or their widths were given, or if there is no inside.
    pub edges: Vec<Paint>,
    pub edge_widths: Vec<f64>,
    pub dashes: Vec<Dash>,
    pub filled: bool,
    pub hatch: Option<Hatch>,
    /// How solid each is, in place of one for all.
    alphas: Vec<f64>,
    numbers: Option<Vec<f64>>,
    shades: Shades,
    pub common: Common,
}

common_setters!(Shapes);

/// How long 1 is in the outlines of [`Shapes`] that are as large wherever they stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeUnit {
    Points,
    Pixels,
    Inches,
    /// As 1 along the `x` axis of the data.
    X,
    Y,
    /// As 1 along both, each on its own side.
    Both,
    /// As wide as the chart.
    Width,
    /// As high as the chart.
    Height,
}

impl ShapeUnit {
    /// matplotlib's name for it.
    pub fn parse(name: &str) -> Result<Self> {
        Ok(match name {
            "points" => Self::Points,
            "dots" | "pixels" => Self::Pixels,
            "inches" => Self::Inches,
            "x" => Self::X,
            "y" => Self::Y,
            "xy" => Self::Both,
            "width" => Self::Width,
            "height" => Self::Height,
            _ => {
                return Err(Error::value(format!(
                    "{name:?} is not a unit of vizers: take 'points', 'dots', 'inches', 'x', 'y', 'xy', 'width' or 'height'"
                )));
            }
        })
    }

    /// In pixels, across and up.
    fn pixels(self, chart: &Chart) -> [f64; 2] {
        let point = chart.dpi() / 72.0;
        let (w, h) = (chart.rect.w * point, chart.rect.h * point);
        let per = |axis: usize, side: f64| {
            let (from, to) = chart.limits.ends[axis];
            side / (to - from).abs()
        };
        match self {
            Self::Points => [point; 2],
            Self::Pixels => [1.0; 2],
            Self::Inches => [chart.dpi(); 2],
            Self::X => [per(0, w); 2],
            Self::Y => [per(1, h); 2],
            Self::Both => [per(0, w), per(1, h)],
            Self::Width => [w; 2],
            Self::Height => [h; 2],
        }
    }
}

/// The one for a shape, where they start again after the last.
fn in_turn<T: Clone>(values: &[T], i: usize) -> Option<T> {
    values.get(i % values.len().max(1)).cloned()
}

impl Shapes {
    pub fn new(outlines: Vec<Path>) -> Self {
        Self {
            outlines,
            turns: Vec::new(),
            unit: None,
            places: Vec::new(),
            places_through: None,
            colors: Vec::new(),
            edges: Vec::new(),
            edge_widths: Vec::new(),
            dashes: Vec::new(),
            filled: true,
            hatch: None,
            alphas: Vec::new(),
            numbers: None,
            shades: Shades::plain(),
            common: Common::plain(1.0),
        }
    }

    /// How many shapes there are.
    pub fn len(&self) -> usize {
        match self.outlines.len() {
            0 => 0,
            n => n.max(self.places.len()),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Puts one at each of these places.
    pub fn places(&mut self, places: Vec<[f64; 2]>) -> &mut Self {
        self.places = places;
        self
    }

    pub fn color(&mut self, color: impl Into<Paint>) -> &mut Self {
        self.colors = vec![color.into()];
        self
    }

    /// A line around each, this wide in points.
    pub fn edge(&mut self, color: impl Into<Paint>, width: f64) -> &mut Self {
        (self.edges, self.edge_widths) = (vec![color.into()], vec![width]);
        self
    }

    /// Colours each by a number of its own. One whose number is missing is not drawn.
    pub fn set_numbers(&mut self, numbers: Vec<f64>) -> Result<&mut Self> {
        same_length(("the shapes", self.len()), ("the numbers", numbers.len()))?;
        self.shades.fit(self.shades.norm().clone(), &numbers)?;
        self.numbers = Some(numbers);
        Ok(self)
    }

    /// How solid each is, or nothing for one that is the same for all.
    pub fn set_alphas(&mut self, alphas: Vec<f64>) -> Result<&mut Self> {
        if !alphas.is_empty() {
            same_length(("the shapes", self.len()), ("alpha", alphas.len()))?;
        }
        self.alphas = alphas;
        Ok(self)
    }

    /// The colour of the inside of one, and the line around it.
    pub fn look(&self, i: usize, style: &Style, look: &Look) -> (Color, Option<(Color, f64)>) {
        let alpha = self.alphas.get(i).copied().unwrap_or(self.common.alpha);
        let shade = self.numbers.as_ref().map(|n| {
            let v = n.get(i).copied().unwrap_or(f64::NAN);
            self.shades.map(style).at(self.shades.fitted().apply(v))
        });
        let inside = match (shade, in_turn(&self.colors, i)) {
            (Some(shade), _) if self.filled => shade,
            (_, Some(paint)) => style.color(paint),
            _ => look.color,
        };
        let lined = !self.edges.is_empty() || !self.edge_widths.is_empty() || !self.filled;
        let edge = match (shade, in_turn(&self.edges, i)) {
            (Some(shade), _) if !self.filled => shade,
            (_, Some(paint)) => style.color(paint),
            _ => inside,
        };
        let usual = if self.filled {
            1.0
        } else {
            0.65 * style.line_width
        };
        let width = in_turn(&self.edge_widths, i).unwrap_or(usual);
        let edge = (edge.fade(alpha), width);
        let fill = inside.fade(if self.filled { alpha } else { 0.0 });
        (fill, Some(edge).filter(|e| lined && e.1 > 0.0 && e.0.a > 0))
    }

    fn stroke(&self, i: usize, edge: Option<(Color, f64)>) -> Option<Stroke> {
        let dash = in_turn(&self.dashes, i).unwrap_or(Dash::Solid);
        let (color, width) = edge.filter(|_| dash != Dash::None)?;
        Some(Stroke {
            dash: dash.lengths(width),
            ..Stroke::solid(color, width)
        })
    }

    fn outline(&self, i: usize) -> Path {
        let outline = &self.outlines[i % self.outlines.len()];
        match self.turns.len() {
            0 => outline.clone(),
            n => {
                let turn = self.turns[i % n];
                outline.map(|p| turn.apply([p.x, p.y]).into())
            }
        }
    }
}

impl Axes {
    /// Puts many shapes into the chart: `ax.add_shapes(Shapes::new(outlines)).places(places)`.
    pub fn add_shapes(&mut self, shapes: Shapes) -> &mut Shapes {
        let series = self.common(1.0).series;
        let shapes = self.add(shapes);
        shapes.common.series = series;
        shapes
    }
}

impl Shaded for Shapes {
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
                "these shapes have no numbers to colour them by",
            ));
        };
        self.shades.fit(norm, numbers)
    }
}

impl Artist for Shapes {
    fn common(&self) -> &Common {
        &self.common
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.common
    }

    fn places_itself(&self) -> bool {
        true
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
        !self.colors.is_empty() || !self.edges.is_empty() || self.numbers.is_some()
    }

    fn extent(&self, axis: usize, scope: Scope, extent: &mut Extent) {
        if axis == 2 {
            return extent.add(0.0);
        }
        let data = Transform::data();
        let places = self.places_through.as_ref().unwrap_or(&data);
        let way = self.common.transform.as_ref().unwrap_or(&data);
        let of_data = self.unit.is_none() && way.before_data(scope.own, axis).is_some();
        if of_data {
            // A place of the data moves them among the data, and another one by next to nothing.
            let moved = places.before_data(scope.own, axis).is_some();
            let mut points = Vec::new();
            for i in 0..self.len() {
                let by = in_turn(&self.places, i)
                    .filter(|_| moved)
                    .unwrap_or([0.0; 2]);
                let outline = self.outline(i).flat(16).points().into_iter();
                points.extend(outline.map(|[x, y]| [x + by[0], y + by[1]]));
            }
            extent.add_through(points, way, axis, scope);
        } else {
            extent.add_through(self.places.clone(), places, axis, scope);
        }
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let boxes = |of, i| chart.box_of(of, i);
        let data = Transform::data();
        let route = |way: Option<&Transform>| chart.route(way.unwrap_or(&data), &boxes);
        // Shapes with a size of their own are in pixels, which may still go through something.
        let pixels = Transform::pixels();
        let way = match (&self.common.transform, self.unit) {
            (None, Some(_)) => route(Some(&pixels)),
            (way, _) => route(way.as_ref()),
        };
        let places = route(self.places_through.as_ref());
        let unit = self.unit.map(|unit| unit.pixels(chart));
        // Places are moves from the corner of the page.
        let corner = route(Some(&pixels)).apply([0.0, 0.0]);
        let cut = self.common.clipping.on != Some(false);
        let look = chart.look(&self.common);
        let key = if chart.space.is_flat() {
            self.common.zorder
        } else {
            f64::MAX / 4.0
        };
        for i in 0..self.len() {
            let outline = match (self.outline(i), unit) {
                (outline, Some([x, y])) => outline.map(|p| Point::new(p.x * x, p.y * y)),
                (outline, None) => outline,
            };
            let mut path = way.path(&outline);
            if let Some(place) = in_turn(&self.places, i) {
                let [x, y] = places.apply(place);
                path = path.translated(x - corner[0], y - corner[1]);
            }
            if !path.is_finite() {
                continue;
            }
            let (fill, edge) = self.look(i, chart.style, &look);
            let edge = self.stroke(i, edge);
            let clip = cut.then(|| chart.clip_page(&path)).flatten();
            marks.area(key, &path, fill, edge, self.hatch.as_ref(), clip, chart);
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let (fill, edge) = self.look(0, chart.style, &chart.look(&self.common));
        let edge = self.stroke(0, edge);
        chart.sample_area(area, fill, edge, self.hatch.as_ref(), out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Figure;

    fn square() -> Path {
        Path::rect(Rect::new(-0.5, -0.5, 1.0, 1.0))
    }

    #[test]
    fn places_move_shapes_that_keep_their_size() {
        let mut f = Figure::subplots(1, 1);
        let ax = f.ax(0);
        let shapes = ax.add_shapes(Shapes {
            unit: Some(ShapeUnit::Points),
            turns: vec![Affine::SAME.scale(10.0, 10.0)],
            ..Shapes::new(vec![square()])
        });
        shapes
            .places(vec![[1.0, 1.0], [3.0, 2.0]])
            .color(Color::hex(0xff0000));
        let scene = f.scene();
        let drawn: Vec<Rect> = (scene.shapes.iter())
            .filter(|s| s.fill == Some(Color::hex(0xff0000)))
            .map(|s| s.path.bounds().unwrap())
            .collect();
        assert_eq!(drawn.len(), 2);
        assert!(drawn.iter().all(|b| (b.w - 10.0).abs() < 1e-6));
        assert!(drawn[1].x > drawn[0].x && drawn[1].y < drawn[0].y);
        // The limits are those of the places.
        let ends = f.ends();
        assert!(ends[0][0].0 > 0.5 && ends[0][0].1 < 3.5);
    }

    #[test]
    fn what_is_missing_is_taken_in_turn() {
        let mut shapes = Shapes::new(vec![square(); 5]);
        shapes.colors = vec![Color::hex(1).into(), Color::hex(2).into()];
        let style = Style::simple();
        let fill = |i| shapes.look(i, &style, &style.look(0)).0;
        assert_eq!([fill(0), fill(1), fill(4)], [1, 2, 1].map(Color::hex));
        assert!(shapes.set_numbers(vec![1.0; 4]).is_err());
    }
}
