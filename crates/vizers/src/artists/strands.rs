use super::scale::{Shaded, Shades};
use super::{Artist, Colors, Common, Pivot, Scope, common_setters, one_or_each, pick, same_length};
use crate::axes::Axes;
use crate::color::{Color, Paint};
use crate::data::{Data, alike};
use crate::error::{Error, Result};
use crate::geom::{Path, Point, Rect};
use crate::layout::{Chart, Extent, Marks};
use crate::norm::Norm;
use crate::scene::{Shape, Stroke};
use crate::style::{Dash, Look, Style};

/// Many lines in space that are one thing: pieces of curves, arrows, or the bars of errors.
#[derive(Clone, Debug)]
pub struct Strands {
    lines: Vec<Vec<[f64; 3]>>,
    /// One for all lines, or one for each. They take the place of colours of numbers.
    pub colors: Vec<Paint>,
    /// A number for each line that gives its colour.
    numbers: Option<Vec<f64>>,
    shades: Shades,
    /// In points: one for all, or one for each; empty for that of the style.
    pub widths: Vec<f64>,
    /// One for all, or for one line after the other in turn. None is a whole line.
    pub dashes: Vec<Dash>,
    /// The share of its length that the head of an arrow takes, if these are arrows.
    pub head: Option<f64>,
    /// How long the lines across both ends are, in points.
    pub cap: f64,
    /// The ends, first and last, where a line has an arrow in place of a cap: an error that is only a limit. Empty for none, or
    /// one for each line.
    pub tips: Vec<[bool; 2]>,
    /// Of those lines; `None` is as wide as the others.
    pub cap_width: Option<f64>,
    /// What the axes go by in place of the lines, if it is not all of them.
    places: [Vec<f64>; 3],
    pub common: Common,
}

common_setters!(Strands);

impl Strands {
    fn new(lines: Vec<Vec<[f64; 3]>>, common: Common) -> Self {
        Self {
            lines,
            colors: Vec::new(),
            numbers: None,
            shades: Shades::plain(),
            widths: Vec::new(),
            dashes: Vec::new(),
            head: None,
            cap: 0.0,
            tips: Vec::new(),
            cap_width: None,
            places: Default::default(),
            common,
        }
    }

    pub fn color(&mut self, color: impl Into<Paint>) -> &mut Self {
        self.colors = vec![color.into()];
        self
    }

    /// A colour for each line, or one for all.
    pub fn set_colors(&mut self, colors: Vec<Paint>) -> Result<&mut Self> {
        one_or_each("colours", colors.len(), self.lines.len())?;
        self.colors = colors;
        Ok(self)
    }

    /// In points: one for all lines, or one for each.
    pub fn set_widths(&mut self, widths: Vec<f64>) -> Result<&mut Self> {
        one_or_each("widths", widths.len(), self.lines.len())?;
        self.widths = widths;
        Ok(self)
    }

    /// A number for each line, which a map turns into its colour.
    pub fn set_numbers(&mut self, numbers: Vec<f64>) -> Result<&mut Self> {
        same_length(
            ("the lines", self.lines.len()),
            ("the numbers", numbers.len()),
        )?;
        self.shades.fit(self.shades.norm().clone(), &numbers)?;
        self.numbers = Some(numbers);
        self.colors.clear();
        Ok(self)
    }

    /// Other lines in place of these.
    pub fn set_lines(&mut self, lines: Vec<Vec<[f64; 3]>>) -> Result<&mut Self> {
        let n = lines.len();
        one_or_each("colours", self.colors.len(), n)?;
        one_or_each("widths", self.widths.len(), n)?;
        if let Some(numbers) = &self.numbers {
            same_length(("the lines", n), ("the numbers", numbers.len()))?;
        }
        (self.lines, self.places) = (lines, Default::default());
        Ok(self)
    }

    pub fn lines(&self) -> &[Vec<[f64; 3]>] {
        &self.lines
    }

    /// Whether all have the same colour.
    pub fn is_one_color(&self) -> bool {
        self.colors.len() == 1 || self.colors.is_empty() && self.numbers.is_none()
    }

    /// The colour of a line in a style, where the series has this look.
    pub fn color_of(&self, i: usize, style: &Style, look: &Look) -> Color {
        let color = match (&self.numbers, pick(&self.colors, i)) {
            (Some(numbers), None) => {
                let t = self.shades.fitted().apply(numbers[i]);
                self.shades.map(style).at(t)
            }
            (_, color) => color.map_or(look.color, |c| style.color(c)),
        };
        color.fade(self.common.alpha)
    }

    fn stroke(&self, chart: &Chart, i: usize) -> Stroke {
        let color = self.color_of(i, chart.style, &chart.look(&self.common));
        self.stroke_in(chart, color, pick(&self.widths, i), self.dash_of(i))
    }

    /// Those that are drawn, with their numbers.
    fn seen(&self) -> impl Iterator<Item = (usize, &Vec<[f64; 3]>)> {
        let all = self.lines.iter().enumerate();
        all.filter(|(i, _)| *self.dash_of(*i) != Dash::None)
    }

    /// The dashes of a line.
    pub fn dash_of(&self, i: usize) -> &Dash {
        match self.dashes.len() {
            0 => &Dash::Solid,
            n => &self.dashes[i % n],
        }
    }

    fn stroke_in(&self, chart: &Chart, color: Color, width: Option<f64>, dash: &Dash) -> Stroke {
        let width = width.unwrap_or(0.65 * chart.style.line_width);
        Stroke {
            dash: dash.lengths(width),
            round: *dash == Dash::Solid && self.cap == 0.0,
            ..Stroke::solid(color, width)
        }
    }
}

/// A point of a flat chart as one in space.
pub(super) fn flat([x, y]: [f64; 2]) -> [f64; 3] {
    [x, y, 0.0]
}

impl Axes {
    /// Lines in space, each through its own points.
    pub fn add_lines(&mut self, lines: Vec<Vec<[f64; 3]>>) -> Result<&mut Strands> {
        self.heights(Data::Numbers(Vec::new()), 0)?;
        let common = self.common(2.0);
        Ok(self.add(Strands::new(lines, common)))
    }

    /// Lines on a flat chart, each through its own points.
    pub fn add_flat_lines(&mut self, lines: Vec<Vec<[f64; 2]>>) -> &mut Strands {
        let common = self.common(2.0);
        let lines = lines.into_iter().map(|l| l.into_iter().map(flat).collect());
        self.add(Strands::new(lines.collect(), common))
    }

    /// Arrows in space that go `length` times `along`, each from, through or to its place of `at`. With `even` all are
    /// `length` long.
    pub fn quiver3(
        &mut self,
        at: [impl Into<Data>; 3],
        along: [Vec<f64>; 3],
        length: f64,
        pivot: Pivot,
        even: bool,
    ) -> Result<&mut Strands> {
        let at = at.map(|row| match row.into() {
            Data::Numbers(v) | Data::Dates(v, _) => Ok(v),
            Data::Names(_) => Err(Error::value("the places of arrows in space are numbers")),
        });
        let [x, y, z] = at;
        let [u, v, w] = along;
        let all = alike([x?, y?, z?, u, v, w].map(Data::Numbers)).map(|row| match row {
            Data::Numbers(v) => v,
            _ => unreachable!("they are numbers"),
        });
        let n = all[0].len();
        for (name, row) in ["y", "z", "u", "v", "w"].iter().zip(&all[1..]) {
            same_length(("x", n), (name, row.len()))?;
        }
        let back = match pivot {
            Pivot::Tail => 0.0,
            Pivot::Middle => 0.5,
            Pivot::Tip => 1.0,
        };
        let mut lines = Vec::new();
        let mut places = [const { Vec::new() }; 3];
        let rows = (0..n).map(|i| [0, 1, 2, 3, 4, 5].map(|k| all[k][i]));
        for [x, y, z, u, v, w] in rows.filter(|r| r.iter().all(|v| v.is_finite())) {
            let size = (u * u + v * v + w * w).sqrt();
            let scale = if even && size > 0.0 {
                length / size
            } else {
                length
            };
            let (at, along) = ([x, y, z], [u, v, w]);
            let point = |t: f64| [0, 1, 2].map(|k| at[k] + along[k] * scale * t);
            lines.push(vec![point(-back), point(1.0 - back)]);
            for (places, at) in places.iter_mut().zip(at) {
                places.push(at);
            }
        }
        let arrows = self.add_lines(lines)?;
        (arrows.head, arrows.places) = (Some(0.3), places);
        Ok(arrows)
    }

    /// The bars of errors at points in space along one axis: how far each goes down and up from its point.
    pub fn errors3(
        &mut self,
        points: &[[f64; 3]],
        axis: usize,
        down: &[f64],
        up: &[f64],
    ) -> Result<&mut Strands> {
        same_length(("the points", points.len()), ("the errors", down.len()))?;
        same_length(("the points", points.len()), ("the errors", up.len()))?;
        if down.iter().chain(up).any(|v| *v < 0.0) {
            return Err(Error::value("errors are not below zero"));
        }
        let lines = points.iter().enumerate().map(|(i, &p)| {
            let end = |by: f64| {
                let mut p = p;
                p[axis] += by;
                p
            };
            vec![end(-down[i]), end(up[i])]
        });
        self.add_lines(lines.collect())
    }
}

impl Shaded for Strands {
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
                "these lines have no numbers to colour them by",
            ));
        };
        self.shades.fit(norm, numbers)
    }
}

impl Artist for Strands {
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
        if self.numbers.is_none() || !self.colors.is_empty() {
            return None;
        }
        Some(self.shades.colors(style, self.common.alpha))
    }

    fn has_own_color(&self) -> bool {
        !self.colors.is_empty() || self.numbers.is_some()
    }

    fn extent(&self, axis: usize, _: Scope, extent: &mut Extent) {
        let all = self.lines.iter().flatten().map(|p| p[axis]);
        if self.places[axis].is_empty() {
            all.for_each(|v| extent.add(v));
        } else {
            self.places[axis].iter().for_each(|&v| extent.add_whole(v));
            all.for_each(|v| extent.reach(v));
        }
        extent.margin(0.02);
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        if chart.space.is_flat() {
            let key = self.common.zorder;
            for (i, line) in self.seen() {
                let mut path = Path::new();
                let places: Vec<_> = line.iter().map(|&v| chart.place(v, key)).collect();
                for run in places.split(Option::is_none) {
                    let points: Vec<Point> = run.iter().flatten().map(|p| p.0).collect();
                    path.line_through(&points);
                }
                let shape = Shape {
                    clip: chart.clip(line.iter().map(|p| [p[0], p[1]])),
                    ..Shape::stroked(path, self.stroke(chart, i))
                };
                marks.push(key, shape);
            }
            return;
        }
        for (i, line) in self.seen() {
            let stroke = self.stroke(chart, i);
            if let (Some(head), [from, to]) = (self.head, line.as_slice()) {
                marks.arrow(chart, *from, *to, head, &stroke);
                continue;
            }
            let tips = self.tips.get(i).copied().unwrap_or_default();
            if let (true, [from, to]) = (tips != [false; 2], line.as_slice()) {
                if tips[0] {
                    marks.arrow(chart, *to, *from, 0.6, &stroke);
                }
                if tips[1] {
                    marks.arrow(chart, *from, *to, 0.6, &stroke);
                }
                continue;
            }
            marks.line(chart, line, &stroke);
            if let (true, [from, to]) = (self.cap > 0.0, line.as_slice()) {
                let width = self.cap_width.unwrap_or(stroke.width);
                let look = Stroke::solid(stroke.color, width);
                marks.cap(chart, *from, *to, self.cap, &look);
                marks.cap(chart, *to, *from, self.cap, &look);
            }
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let color = match (&self.numbers, self.colors.first()) {
            (Some(_), None) => self.shades.map(chart.style).at(0.5).fade(self.common.alpha),
            (_, color) => chart.color(color.copied(), &self.common),
        };
        let y = area.y + area.h / 2.0;
        let path = Path::segment(Point::new(area.x, y), Point::new(area.right(), y));
        let stroke = self.stroke_in(chart, color, self.widths.first().copied(), self.dash_of(0));
        out.push(Shape::stroked(path, stroke));
    }

    fn sample_width(&self, text_size: f64) -> f64 {
        1.5 * text_size
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::Figure;

    #[test]
    fn arrows_go_from_through_or_to_their_places() {
        let at = || [vec![1.0], vec![0.0], vec![0.0]];
        let along = || [vec![0.0], vec![3.0], vec![4.0]];
        let mut f = Figure::subplots(1, 1);
        let ax = f.ax(0);
        let ends = |s: &mut Strands| (s.lines()[0][0], s.lines()[0][1]);
        let made = ax.quiver3(at(), along(), 2.0, Pivot::Tail, false).unwrap();
        assert_eq!(ends(made), ([1.0, 0.0, 0.0], [1.0, 6.0, 8.0]));
        let made = ax.quiver3(at(), along(), 5.0, Pivot::Tip, true).unwrap();
        assert_eq!(ends(made), ([1.0, -3.0, -4.0], [1.0, 0.0, 0.0]));
        let made = ax
            .quiver3(at(), along(), 1.0, Pivot::Middle, false)
            .unwrap();
        assert_eq!(ends(made), ([1.0, -1.5, -2.0], [1.0, 1.5, 2.0]));
        let short = [vec![0.0; 2], vec![1.0; 3], vec![1.0; 3]];
        assert!(ax.quiver3(at(), short, 1.0, Pivot::Tail, false).is_err());
    }

    #[test]
    fn lines_have_the_colours_of_numbers() {
        let mut f = Figure::subplots(1, 1);
        let lines = vec![vec![[0.0; 3], [1.0; 3]], vec![[0.0; 3], [1.0, 0.0, 1.0]]];
        let made = f.ax(0).add_lines(lines).unwrap();
        assert!(made.set_numbers(vec![1.0]).is_err());
        made.set_numbers(vec![1.0, 2.0]).unwrap();
        assert!(f.ax(0).colors_of(0, &Style::simple()).is_some());
        assert!(f.ax(0).errors3(&[[0.0; 3]], 2, &[-1.0], &[1.0]).is_err());
    }
}
