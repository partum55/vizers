use std::borrow::Cow;

use super::scale::{Shaded, Shades};
use super::{Artist, Colors, Common, Scope, common_setters};
use crate::axes::Axes;
use crate::color::{Color, Paint};
use crate::colormap::Colormap;
use crate::data::Data;
use crate::error::{Error, Result};
use crate::geom::{Path, Point, Rect};
use crate::layout::{Chart, Extent, FaceLook, Light, Marks};
use crate::norm::Norm;
use crate::scene::{Shape, Stroke};
use crate::style::{Look, Style};

/// Points of a sheet in space, row by row.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub z: Vec<f64>,
    /// How many points each row has.
    pub columns: usize,
}

impl Sheet {
    fn new(x: Vec<f64>, y: Vec<f64>, z: Vec<f64>, columns: usize) -> Result<Self> {
        let n = z.len();
        let rows = n.checked_div(columns).unwrap_or(0);
        if rows < 2 || columns < 2 || rows * columns != n {
            return Err(Error::value(
                "a surface needs a grid of at least two rows and two columns",
            ));
        }
        // One value for each column and for each row will do where the grid is a straight one.
        let x = match x.len() {
            l if l == n => x,
            l if l == columns => (0..n).map(|i| x[i % columns]).collect(),
            l => {
                return Err(Error::value(format!(
                    "x has {l} values for a grid of {rows} by {columns}"
                )));
            }
        };
        let y = match y.len() {
            l if l == n => y,
            l if l == rows => (0..n).map(|i| y[i / columns]).collect(),
            l => {
                return Err(Error::value(format!(
                    "y has {l} values for a grid of {rows} by {columns}"
                )));
            }
        };
        Ok(Self { x, y, z, columns })
    }

    /// Steps over rows and columns that leave at most so many parts; 0 for none at all.
    pub fn steps(&self, rows: usize, columns: usize) -> [Option<usize>; 2] {
        let step = |n, most| if most == 0 { 0 } else { step_for(n, most) };
        [
            Some(step(self.rows(), rows)),
            Some(step(self.columns, columns)),
        ]
    }

    pub fn rows(&self) -> usize {
        self.z.len() / self.columns
    }

    fn at(&self, row: usize, column: usize) -> [f64; 3] {
        let i = row * self.columns + column;
        [self.x[i], self.y[i], self.z[i]]
    }

    fn extent(&self, axis: usize, extent: &mut Extent) {
        let values = [&self.x, &self.y, &self.z][axis];
        values.iter().for_each(|&v| extent.add(v));
        if axis == 2 {
            extent.margin(0.05);
            extent.to_zero();
        }
    }
}

/// Every `step`th of `n`, and the last.
fn every(n: usize, step: usize) -> Vec<usize> {
    let mut all: Vec<usize> = (0..n).step_by(step.max(1)).collect();
    if all.last() != Some(&(n - 1)) {
        all.push(n - 1);
    }
    all
}

/// A step that leaves at most `most` parts of `n` points.
fn step_for(n: usize, most: usize) -> usize {
    (n - 1).div_ceil(most.max(1)).max(1)
}

/// A sheet of small faces, with light on it.
#[derive(Clone, Debug, PartialEq)]
pub struct Surface {
    pub sheet: Sheet,
    /// One colour for all of it, in place of colours for the heights.
    pub color: Option<Paint>,
    /// How many there are in a row, and a colour for each face, in place of those.
    cells: Option<(usize, Vec<Color>)>,
    /// How heights become colours. Without a map of their own, they are light and dark shades of the colour of the series.
    shades: Shades,
    pub edge: Option<Color>,
    pub edge_width: f64,
    pub light: Light,
    /// Faces are made of every so many rows and columns. `None` takes all of them, up to 200 faces each way.
    pub steps: [Option<usize>; 2],
    pub common: Common,
}

common_setters!(Surface);

impl Surface {
    /// The most faces in one direction that are drawn unless asked for.
    const MOST: usize = 200;

    /// Takes so many rows and columns that there are at most this many faces each way.
    pub fn at_most(&mut self, rows: usize, columns: usize) -> &mut Self {
        self.steps = self.sheet.steps(rows, columns);
        self
    }

    pub fn color(&mut self, color: impl Into<Paint>) -> &mut Self {
        self.color = Some(color.into());
        self
    }

    /// A colour for each face: that of the corner with the smallest numbers of its row and its column. There may be as many as
    /// points, or one less each way.
    pub fn set_cells(&mut self, columns: usize, colors: Vec<Color>) -> Result<&mut Self> {
        let rows = colors.len().checked_div(columns).unwrap_or(0);
        if rows * columns != colors.len()
            || rows + 1 < self.sheet.rows()
            || columns + 1 < self.sheet.columns
        {
            return Err(Error::value(format!(
                "{rows} by {columns} colours for a surface of {} by {} points",
                self.sheet.rows(),
                self.sheet.columns
            )));
        }
        self.cells = Some((columns, colors));
        Ok(self)
    }

    pub fn map(&mut self, map: Colormap) -> &mut Self {
        self.shades.map = Some(map);
        self
    }

    /// Lines around the faces.
    pub fn edge(&mut self, color: Color, width: f64) -> &mut Self {
        (self.edge, self.edge_width) = (Some(color), width);
        self
    }
}

/// The map of heights, or light and dark shades of the colour of the series without one.
pub(super) fn ramp<'a>(own: &'a Shades, style: &Style, look: &Look) -> Cow<'a, Colormap> {
    match &own.map {
        Some(map) => Cow::Borrowed(map),
        None => Cow::Owned(shades(look.area, style.paper)),
    }
}

fn blend(a: Color, b: Color, t: f64) -> Color {
    let mix = |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * t).round() as u8;
    Color {
        r: mix(a.r, b.r),
        g: mix(a.g, b.g),
        b: mix(a.b, b.b),
        a: mix(a.a, b.a),
    }
}

/// A colour from near the paper, through itself, to a darker one on a light slide and a lighter one on a dark slide: what is
/// higher stands out more on any.
fn shades(color: Color, paper: Color) -> Colormap {
    let sum = |c: Color| u32::from(c.r) + u32::from(c.g) + u32::from(c.b);
    let white = Color::hex(0xffffff);
    let end = if sum(paper) > 382 {
        blend(color, Color::hex(0), 0.38)
    } else {
        blend(color, white, 0.5)
    };
    let low = blend(paper, color, 0.25);
    let stops = [low, blend(low, color, 0.6), color, end];
    Colormap::blended("shades", &stops).unwrap_or_else(|_| unreachable!("it has colours"))
}

impl Axes {
    /// A surface through a grid of heights, given row by row. `x` is one value for each column or for each point, and `y` one
    /// for each row or for each point. The axes become a 3D chart if they were flat.
    pub fn plot_surface(
        &mut self,
        x: impl Into<Data>,
        y: impl Into<Data>,
        z: impl Into<Data>,
        columns: usize,
    ) -> Result<&mut Surface> {
        let sheet = self.sheet(x.into(), y.into(), z.into(), columns)?;
        let common = self.common(1.0);
        Ok(self.add(Surface {
            shades: Shades::new(&sheet.z)?,
            sheet,
            color: None,
            cells: None,
            edge: None,
            edge_width: 0.5,
            light: Light::Viewer,
            steps: [None, None],
            common,
        }))
    }

    /// The same as a net of lines.
    pub fn plot_wireframe(
        &mut self,
        x: impl Into<Data>,
        y: impl Into<Data>,
        z: impl Into<Data>,
        columns: usize,
    ) -> Result<&mut Wires> {
        let sheet = self.sheet(x.into(), y.into(), z.into(), columns)?;
        let common = self.common(2.0);
        Ok(self.add(Wires {
            sheet,
            color: None,
            width: None,
            steps: [None, None],
            common,
        }))
    }

    fn sheet(&mut self, x: Data, y: Data, z: Data, columns: usize) -> Result<Sheet> {
        // Only numbers: names have no grid.
        let numbers = |data: Data, what: &str| match data {
            Data::Numbers(v) | Data::Dates(v, _) => Ok(v),
            Data::Names(_) => Err(Error::value(format!("{what} of a surface is numbers"))),
        };
        let sheet = Sheet::new(
            numbers(x, "x")?,
            numbers(y, "y")?,
            numbers(z, "z")?,
            columns,
        )?;
        // It is the one that makes a chart 3D.
        self.heights(Data::Numbers(Vec::new()), 0)?;
        Ok(sheet)
    }
}

impl Shaded for Surface {
    fn shades(&self) -> &Shades {
        &self.shades
    }

    fn shades_mut(&mut self) -> &mut Shades {
        &mut self.shades
    }

    fn numbers(&self) -> Option<&[f64]> {
        Some(&self.sheet.z)
    }

    fn set_norm(&mut self, norm: Norm) -> Result<()> {
        self.shades.fit(norm, &self.sheet.z)
    }
}

impl Artist for Surface {
    fn common(&self) -> &Common {
        &self.common
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.common
    }

    fn shades_end(&self) -> Option<(f64, f64)> {
        self.shades.ends()
    }

    fn end_shades(&mut self, ends: (f64, f64)) {
        self.shades.end_at(ends);
    }

    fn colors(&self, style: &Style, look: &Look) -> Option<Colors<'_>> {
        if self.color.is_some() || self.cells.is_some() {
            return None;
        }
        let mut shades = self.shades.clone();
        shades.map = Some(ramp(&self.shades, style, look).into_owned());
        Some(shades.owned_colors(style, self.common.alpha))
    }

    fn has_own_color(&self) -> bool {
        self.color.is_some() || self.cells.is_some() || self.shades.map.is_some()
    }

    fn extent(&self, axis: usize, _: Scope, extent: &mut Extent) {
        self.sheet.extent(axis, extent);
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let (s, map) = (
            &self.sheet,
            ramp(&self.shades, chart.style, &chart.look(&self.common)),
        );
        // The faces are made transparent, whatever they are coloured by.
        let whole = Common {
            alpha: 1.0,
            ..self.common.clone()
        };
        let one = self.color.map(|c| chart.area_color(Some(c), &whole));
        let [rows, columns] = [(s.rows(), 0), (s.columns, 1)]
            .map(|(n, i)| every(n, self.steps[i].unwrap_or_else(|| step_for(n, Self::MOST))));
        let edge = self
            .edge
            .filter(|e| e.a > 0 && self.edge_width > 0.0)
            .map(|e| Stroke {
                round: true,
                ..Stroke::solid(e.fade(self.common.alpha), self.edge_width)
            });
        for r in rows.windows(2) {
            for c in columns.windows(2) {
                let corners = [
                    s.at(r[0], c[0]),
                    s.at(r[0], c[1]),
                    s.at(r[1], c[1]),
                    s.at(r[1], c[0]),
                ];
                let height = corners.iter().map(|p| p[2]).sum::<f64>() / 4.0;
                let color = match (&self.cells, one) {
                    (Some((n, colors)), _) => colors[r[0] * n + c[0]],
                    (None, Some(color)) => color,
                    (None, None) => map.at(self.shades.fitted().apply(height)),
                };
                marks.face(
                    chart,
                    &corners,
                    &FaceLook {
                        fill: color.fade(self.common.alpha),
                        edge: edge.clone(),
                        light: self.light,
                    },
                );
            }
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let map = ramp(&self.shades, chart.style, &chart.look(&self.common));
        let one = self.color.map(|c| chart.area_color(Some(c), &self.common));
        let side = area.h;
        let x = area.x + (area.w - side) / 2.0;
        // The colours of the heights, in four steps.
        for i in 0..4 {
            let part = f64::from(i) / 4.0;
            out.push(Shape::filled(
                Path::rect(Rect::new(x + part * side, area.y, side / 4.0, side)),
                one.unwrap_or_else(|| map.at(part + 0.125).fade(self.common.alpha)),
            ));
        }
    }
}

/// A net of lines over a sheet. What is behind shows through.
#[derive(Clone, Debug, PartialEq)]
pub struct Wires {
    pub sheet: Sheet,
    pub color: Option<Paint>,
    pub width: Option<f64>,
    /// Lines are drawn along every so many rows and columns, through all points on them. `None` draws at most 30 each way.
    pub steps: [Option<usize>; 2],
    pub common: Common,
}

common_setters!(Wires);

impl Wires {
    const MOST: usize = 30;

    /// Takes so many rows and columns that there are at most this many lines each way.
    pub fn at_most(&mut self, rows: usize, columns: usize) -> &mut Self {
        self.steps = self.sheet.steps(rows, columns);
        self
    }

    pub fn color(&mut self, color: impl Into<Paint>) -> &mut Self {
        self.color = Some(color.into());
        self
    }

    /// In points.
    pub fn width(&mut self, width: f64) -> &mut Self {
        self.width = Some(width);
        self
    }

    fn stroke(&self, chart: &Chart) -> Stroke {
        Stroke {
            round: true,
            // Many lines beside each other are as strong as one wide one.
            ..Stroke::solid(
                chart.color(self.color, &self.common),
                self.width.unwrap_or(chart.style.line_width * 0.4),
            )
        }
    }
}

impl Artist for Wires {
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
        self.sheet.extent(axis, extent);
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let (s, stroke) = (&self.sheet, self.stroke(chart));
        // A step of 0 draws no lines in that direction.
        let lines = |n: usize, i: usize| match self.steps[i] {
            Some(0) => Vec::new(),
            step => every(n, step.unwrap_or_else(|| step_for(n, Self::MOST))),
        };
        for r in lines(s.rows(), 0) {
            let row: Vec<_> = (0..s.columns).map(|c| s.at(r, c)).collect();
            marks.line(chart, &row, &stroke);
        }
        for c in lines(s.columns, 1) {
            let column: Vec<_> = (0..s.rows()).map(|r| s.at(r, c)).collect();
            marks.line(chart, &column, &stroke);
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let y = area.y + area.h / 2.0;
        let path = Path::segment(Point::new(area.x, y), Point::new(area.right(), y));
        out.push(Shape::stroked(path, self.stroke(chart)));
    }

    fn sample_width(&self, text_size: f64) -> f64 {
        1.5 * text_size
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::Figure;
    use crate::space::{Camera, View};
    use crate::style::Style;

    fn grid(n: usize, f: impl Fn(f64, f64) -> f64) -> (Vec<f64>, Vec<f64>) {
        let at: Vec<f64> = (0..n).map(|i| i as f64 / (n - 1) as f64).collect();
        let z = at
            .iter()
            .flat_map(|&y| at.iter().map(move |&x| (x, y)))
            .map(|(x, y)| f(x, y))
            .collect();
        (at, z)
    }

    fn filled(figure: &Figure) -> usize {
        let shapes = figure.scene().shapes;
        shapes
            .iter()
            .filter(|s| s.fill.is_some() && s.text.is_none())
            .count()
    }

    #[test]
    fn a_surface_has_a_face_for_every_cell_and_none_at_gaps() {
        let (at, mut z) = grid(6, |x, y| x * y);
        z[7] = f64::NAN;
        let mut f = Figure::subplots(1, 1);
        f.ax(0).plot_surface(&at, &at, &z, 6).unwrap();
        // The gap is a corner of four cells.
        assert_eq!(filled(&f), 25 - 4);
        assert!(f.ax(0).view != View::Flat);
        assert_eq!(f.ends()[0][0], (0.0, 1.0));
    }

    #[test]
    fn a_surface_is_cut_at_the_limits() {
        let (at, z) = grid(11, |x, _| x);
        let mut f = Figure::subplots(1, 1);
        f.ax(0).plot_surface(&at, &at, &z, 11).unwrap();
        f.ax(0).x.limits = (None, Some(0.5));
        assert_eq!(filled(&f), 50);
    }

    #[test]
    fn sizes_have_to_fit() {
        let mut f = Figure::subplots(1, 1);
        let z = vec![0.0; 6];
        let ax = f.ax(0);
        assert!(ax.plot_surface([0, 1, 2], [0, 1], z.clone(), 3).is_ok());
        assert!(ax.plot_surface([0, 1], [0, 1, 2], z.clone(), 3).is_err());
        assert!(ax.plot_surface([0, 1, 2], [0, 1], z.clone(), 4).is_err());
        assert!(ax.plot_surface([0, 1, 2], [0, 1], z, 0).is_err());
        assert!(ax.plot_surface([0, 1, 2], [0], vec![1.0; 3], 3).is_err());
    }

    #[test]
    fn steps_keep_the_last_row() {
        assert_eq!(every(10, 4), [0, 4, 8, 9]);
        assert_eq!(every(9, 4), [0, 4, 8]);
        assert_eq!(every(step_for(1001, 200) * 200 + 1, 5).len(), 201);
    }

    #[test]
    fn a_line_under_a_surface_is_hidden() {
        let mut f = Figure::subplots(1, 1);
        let ax = f.ax(0);
        ax.plot_surface([0, 1], [0, 1], [1, 1, 1, 1], 2).unwrap();
        // It goes up through one half of the sheet.
        ax.plot3([0.7, 0.7], [0.4, 0.4], [0.5, 1.5]).unwrap();
        ax.view = View::Orbit(Camera::default());
        let shapes = f.scene().shapes;
        let color = Style::simple().look(1).color;
        let is_line = |s: &Shape| s.stroke.as_ref().is_some_and(|s| s.color == color);
        let last_face = shapes
            .iter()
            .rposition(|s| s.fill.is_some() && s.text.is_none())
            .unwrap();
        let lines: Vec<usize> = (0..shapes.len()).filter(|&i| is_line(&shapes[i])).collect();
        assert!(
            matches!(lines[..], [a, b] if a < last_face && last_face < b),
            "{lines:?} {last_face}"
        );
    }

    #[test]
    fn shades_go_from_the_paper_to_what_stands_out() {
        for style in [Style::simple(), Style::dark(), Style::mono()] {
            let map = shades(style.look(0).area, style.paper);
            let light = |c: Color| i32::from(c.r) + i32::from(c.g) + i32::from(c.b);
            let paper = light(style.paper);
            let steps: Vec<i32> = (0..=10)
                .map(|i| (light(map.at(f64::from(i) / 10.0)) - paper).abs())
                .collect();
            assert!(
                steps.windows(2).all(|s| s[0] <= s[1]),
                "{}: {steps:?}",
                style.name
            );
        }
    }
}
