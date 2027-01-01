use super::scale::{Shaded, Shades};
use super::strands::flat;
use super::surface::ramp;
use super::{Artist, Colors, Common, Scope, common_setters, one_or_each, pick, same_length};
use crate::axes::Axes;
use crate::color::{Color, Paint};
use crate::data::{Data, alike};
use crate::error::{Error, Result};
use crate::geom::{Path, Point, Rect};
use crate::layout::{Chart, Extent, FaceLook, Light, Marks};
use crate::norm::Norm;
use crate::scene::{Shape, Stroke};
use crate::style::{Look, Style};
use crate::triangles::Triangles;

/// Faces in space, each with corners of its own. Several can make up one thing, such as a cube, which has one colour.
#[derive(Clone, Debug)]
pub struct Faces {
    faces: Vec<Vec<[f64; 3]>>,
    /// The number of the thing that each face is a part of; empty if each is one by itself.
    of: Vec<usize>,
    things: usize,
    /// One for all things, or one for each. They take the place of colours of numbers.
    pub colors: Vec<Paint>,
    /// A number for each thing that gives its colour.
    numbers: Option<Vec<f64>>,
    shades: Shades,
    /// Of the lines around the faces: one for all things or one for each, and empty for none.
    pub edges: Vec<Color>,
    pub edge_width: f64,
    /// Whether faces without an edge have a thin one in the colour of the slide, which parts a thing from its neighbours.
    pub parted: bool,
    pub light: Light,
    /// Whether they are all around what is inside, which then can't be seen: corners go against the clock from outside.
    closed: bool,
    /// Whether the axes end where they do, with no room around them.
    snug: bool,
    /// Whether they stand on the floor, and where along `x` and `y` if only some numbers should be there.
    places: [Vec<f64>; 3],
    pub common: Common,
}

common_setters!(Faces);

impl Faces {
    fn new(faces: Vec<Vec<[f64; 3]>>, common: Common) -> Self {
        Self {
            things: faces.len(),
            faces,
            of: Vec::new(),
            colors: Vec::new(),
            numbers: None,
            shades: Shades::plain(),
            edges: Vec::new(),
            edge_width: 1.0,
            parted: false,
            light: Light::Viewer,
            closed: false,
            snug: false,
            places: Default::default(),
            common,
        }
    }

    pub fn color(&mut self, color: impl Into<Paint>) -> &mut Self {
        self.colors = vec![color.into()];
        self
    }

    /// A colour for each thing, or one for all.
    pub fn set_colors(&mut self, colors: Vec<Paint>) -> Result<&mut Self> {
        one_or_each("colours", colors.len(), self.things)?;
        self.colors = colors;
        Ok(self)
    }

    /// Lines around the faces.
    pub fn set_edges(&mut self, edges: Vec<Color>) -> Result<&mut Self> {
        one_or_each("edges", edges.len(), self.things)?;
        self.edges = edges;
        Ok(self)
    }

    /// A number for each thing, which a map turns into its colour.
    pub fn set_numbers(&mut self, numbers: Vec<f64>) -> Result<&mut Self> {
        same_length(("the faces", self.things), ("the numbers", numbers.len()))?;
        self.shades.fit(self.shades.norm().clone(), &numbers)?;
        self.numbers = Some(numbers);
        self.colors.clear();
        Ok(self)
    }

    /// Other faces in place of these, each a thing by itself. Colours that were given for each have to be as many.
    pub fn set_faces(&mut self, faces: Vec<Vec<[f64; 3]>>) -> Result<&mut Self> {
        let n = faces.len();
        one_or_each("colours", self.colors.len(), n)?;
        one_or_each("edges", self.edges.len(), n)?;
        if let Some(numbers) = &self.numbers {
            same_length(("the faces", n), ("the numbers", numbers.len()))?;
        }
        (self.faces, self.of, self.things) = (faces, Vec::new(), n);
        (self.closed, self.places) = (false, Default::default());
        Ok(self)
    }

    /// How many things they make up, with the places where none is.
    pub fn things(&self) -> usize {
        self.things
    }

    pub fn faces(&self) -> &[Vec<[f64; 3]>] {
        &self.faces
    }

    /// Whether all have the same colour.
    pub fn is_one_color(&self) -> bool {
        self.colors.len() == 1 || self.colors.is_empty() && self.numbers.is_none()
    }

    /// The colour of a thing in a style, where the series has this look.
    pub fn color_of(&self, i: usize, style: &Style, look: &Look) -> Color {
        let color = match (&self.numbers, pick(&self.colors, i)) {
            (Some(numbers), None) => {
                let t = self.shades.fitted().apply(numbers[i]);
                ramp(&self.shades, style, look).at(t)
            }
            (_, color) => color.map_or(look.area, |c| style.area_color(c)),
        };
        color.fade(self.common.alpha)
    }

    fn edge(&self, chart: &Chart, i: usize, fill: Color) -> Option<Stroke> {
        let (color, width) = match pick(&self.edges, i) {
            Some(color) => (color.fade(self.common.alpha), self.edge_width),
            None if self.parted => (chart.style.paper.fade(f64::from(fill.a) / 255.0), 0.75),
            None => return None,
        };
        (color.a > 0 && width > 0.0).then(|| Stroke {
            round: true,
            ..Stroke::solid(color, width)
        })
    }
}

/// The corners of a bar that stands in a plane across an axis: `v` along the plane, `w` up, and `at` along the axis.
pub(super) fn standing(axis: usize, v: f64, w: f64, at: f64) -> [f64; 3] {
    match axis {
        0 => [at, v, w],
        1 => [v, at, w],
        _ => [v, w, at],
    }
}

/// How [`Axes::fill_between3`] joins two lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sides {
    /// One face if all is in one plane, and otherwise pieces.
    #[default]
    Auto,
    /// A face from each point to the next.
    Pieces,
    /// One face, which is flat.
    One,
}

impl Axes {
    /// Faces in space by their corners. Those with more than four are flat, and may bend inwards.
    pub fn add_faces(&mut self, faces: Vec<Vec<[f64; 3]>>) -> Result<&mut Faces> {
        if let Some(face) = faces.iter().find(|f| f.len() < 3) {
            return Err(Error::value(format!(
                "a face has at least three corners, not {}",
                face.len()
            )));
        }
        self.heights(Data::Numbers(Vec::new()), 0)?;
        let common = self.common(1.0);
        Ok(self.add(Faces::new(faces, common)))
    }

    /// Polygons on a flat chart by their corners.
    pub fn add_polygons(&mut self, faces: Vec<Vec<[f64; 2]>>) -> &mut Faces {
        let common = self.common(1.0);
        let faces = faces.into_iter().map(|f| f.into_iter().map(flat).collect());
        self.add(Faces::new(faces.collect(), common))
    }

    /// A surface over points that are not on a grid: triangles between them, coloured by their height.
    pub fn plot_trisurf(&mut self, triangles: &Triangles, z: &[f64]) -> Result<&mut Faces> {
        same_length(("the points", triangles.points()), ("z", z.len()))?;
        let corners = |[a, b, c]: [usize; 3]| {
            [a, b, c].map(|i| {
                let [x, y] = triangles.place(i);
                [x, y, z[i]]
            })
        };
        // A gap in the heights is one in the surface.
        let whole = |t: &[[f64; 3]; 3]| t.iter().all(|p| p[2].is_finite());
        let all: Vec<[[f64; 3]; 3]> = triangles.shown().map(|(_, t)| corners(t)).collect();
        let faces: Vec<Vec<[f64; 3]>> = all
            .iter()
            .filter(|t| whole(t))
            .map(|t| t.to_vec())
            .collect();
        let means = faces
            .iter()
            .map(|t| (t[0][2] + t[1][2] + t[2][2]) / 3.0)
            .collect();
        let surface = self.add_faces(faces)?;
        surface.set_numbers(means)
    }

    /// Cubes at the places of a grid that are `filled`, which are listed with `z` running fastest and then `y`.
    ///
    /// Without `corners` each is 1 by 1 by 1. They are three times as many numbers as the grid has corners, in the same order:
    /// where those are along `x`, `y` and `z`. Colours are one for all, or one for each place, filled or not.
    pub fn voxels(
        &mut self,
        filled: &[bool],
        shape: [usize; 3],
        corners: Option<[Vec<f64>; 3]>,
    ) -> Result<&mut Faces> {
        let [nx, ny, nz] = shape;
        same_length(("the grid", nx * ny * nz), ("filled", filled.len()))?;
        let points = (nx + 1) * (ny + 1) * (nz + 1);
        for c in corners.iter().flatten() {
            same_length(("the corners of the grid", points), ("x, y or z", c.len()))?;
        }
        let corner = |[i, j, k]: [usize; 3]| match &corners {
            Some(c) => {
                let at = (i * (ny + 1) + j) * (nz + 1) + k;
                [c[0][at], c[1][at], c[2][at]]
            }
            None => [i as f64, j as f64, k as f64],
        };
        let is_filled = |at: [usize; 3]| filled[(at[0] * ny + at[1]) * nz + at[2]];
        let (mut faces, mut of) = (Vec::new(), Vec::new());
        for (n, _) in filled.iter().enumerate().filter(|f| *f.1) {
            let at = [n / (ny * nz), n / nz % ny, n % nz];
            for axis in 0..3 {
                for end in 0..2 {
                    // Between two that are filled nobody can look.
                    let mut beside = at;
                    beside[axis] = beside[axis].wrapping_add(end).wrapping_sub(1 - end);
                    if beside[axis] < shape[axis] && is_filled(beside) {
                        continue;
                    }
                    let mut face = [[0, 0], [1, 0], [1, 1], [0, 1]].map(|[a, b]| {
                        let mut p = at;
                        p[axis] += end;
                        p[(axis + 1) % 3] += a;
                        p[(axis + 2) % 3] += b;
                        corner(p)
                    });
                    if end == 0 {
                        face.reverse();
                    }
                    faces.push(face.to_vec());
                    of.push(n);
                }
            }
        }
        let ends = [0, 1, 2].map(|axis| match &corners {
            Some(c) => c[axis].clone(),
            None => vec![0.0, shape[axis] as f64],
        });
        let made = self.add_faces(faces)?;
        (made.of, made.things) = (of, filled.len());
        (made.parted, made.snug) = (true, true);
        made.closed = corners.is_none();
        made.places = ends;
        Ok(made)
    }

    /// Flat bars that stand in planes across an axis, at `at` along it: 0 for `x`, 1 for `y`, 2 for `z`. With 2 they lie.
    ///
    /// `bottom` and `width` are one for all or one for each. The places may be names.
    pub fn bar_across(
        &mut self,
        places: impl Into<Data>,
        heights: impl Into<Data>,
        at: impl Into<Data>,
        axis: usize,
        width: &[f64],
        bottom: &[f64],
    ) -> Result<&mut Faces> {
        let [places, heights, at] = alike([places.into(), heights.into(), at.into()]);
        let n = places.len();
        same_length(("the places", n), ("the heights", heights.len()))?;
        same_length(("the places", n), ("the planes", at.len()))?;
        one_or_each("widths", width.len(), n)?;
        one_or_each("bottoms", bottom.len(), n)?;
        // Each goes to the axis that it is along, which gives names their places.
        let (v, w, at) = match axis {
            0 => {
                let (at, v) = self.numbers(at, places)?;
                (v, self.heights(heights, n)?, at)
            }
            1 => {
                let (v, at) = self.numbers(places, at)?;
                (v, self.heights(heights, n)?, at)
            }
            _ => {
                let (v, w) = self.numbers(places, heights)?;
                let at = self.heights(at, n)?;
                (v, w, at)
            }
        };
        let faces = (0..n)
            .map(|i| {
                let half = pick(width, i).unwrap_or(0.8) / 2.0;
                let low = pick(bottom, i).unwrap_or(0.0);
                [
                    (-half, low),
                    (half, low),
                    (half, low + w[i]),
                    (-half, low + w[i]),
                ]
                .map(|(dv, w)| standing(axis, v[i] + dv, w, at[i]))
                .to_vec()
            })
            .collect();
        let made = self.add_faces(faces)?;
        made.light = Light::Off;
        made.parted = true;
        // Where a bar stands says what numbers the axes have, and its width does not.
        made.places = match axis {
            0 => [at, v, Vec::new()],
            1 => [v, at, Vec::new()],
            _ => [v, Vec::new(), at],
        };
        Ok(made)
    }

    /// What is between two lines in space, where `shown` is true; empty for everywhere.
    pub fn fill_between3(
        &mut self,
        first: [Vec<f64>; 3],
        second: [Vec<f64>; 3],
        shown: &[bool],
        sides: Sides,
    ) -> Result<&mut Faces> {
        let n = first[0].len();
        for row in first.iter().chain(&second) {
            same_length(("x1", n), ("another line", row.len()))?;
        }
        if !shown.is_empty() {
            same_length(("x1", n), ("where", shown.len()))?;
        }
        let point = |line: &[Vec<f64>; 3], i: usize| [line[0][i], line[1][i], line[2][i]];
        let is_shown = |i: usize| {
            shown.get(i).copied().unwrap_or(true)
                && (point(&first, i).iter().chain(&point(&second, i))).all(|v| v.is_finite())
        };
        let mut runs: Vec<Vec<usize>> = vec![Vec::new()];
        for i in 0..n {
            if is_shown(i) {
                runs.last_mut().expect("it is never empty").push(i);
            } else {
                runs.push(Vec::new());
            }
        }
        runs.retain(|r| r.len() > 1);
        let all = runs.iter().flatten();
        let all: Vec<[f64; 3]> = all
            .flat_map(|&i| [point(&first, i), point(&second, i)])
            .collect();
        let whole = match sides {
            Sides::Auto => in_one_plane(&all),
            Sides::Pieces => false,
            Sides::One => true,
        };
        let faces = runs.iter().flat_map(|run| {
            if whole {
                let there = run.iter().map(|&i| point(&first, i));
                let back = run.iter().rev().map(|&i| point(&second, i));
                return vec![there.chain(back).collect()];
            }
            run.windows(2)
                .map(|r| {
                    vec![
                        point(&first, r[0]),
                        point(&first, r[1]),
                        point(&second, r[1]),
                        point(&second, r[0]),
                    ]
                })
                .collect::<Vec<_>>()
        });
        let made = self.add_faces(faces.collect())?;
        made.light = Light::from(!whole);
        Ok(made)
    }
}

/// Whether all points are in one plane, but for the last digits.
fn in_one_plane(points: &[[f64; 3]]) -> bool {
    let minus = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let Some(&first) = points.first() else {
        return true;
    };
    let size = |v: [f64; 3]| dot(v, v).sqrt();
    let most = |f: &dyn Fn([f64; 3]) -> [f64; 3]| {
        let all = points.iter().map(|&p| f(minus(p, first)));
        all.max_by(|a, b| size(*a).total_cmp(&size(*b)))
            .unwrap_or_default()
    };
    let along = most(&|p| p);
    let normal = most(&|p| cross(along, p));
    let room = 1e-9 * size(normal) * size(along);
    points
        .iter()
        .all(|&p| dot(normal, minus(p, first)).abs() <= room)
}

impl Shaded for Faces {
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
                "these faces have no numbers to colour them by",
            ));
        };
        self.shades.fit(norm, numbers)
    }
}

impl Artist for Faces {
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

    fn colors(&self, style: &Style, look: &Look) -> Option<Colors<'_>> {
        if self.numbers.is_none() || !self.colors.is_empty() {
            return None;
        }
        let mut shades = self.shades.clone();
        shades.map = Some(ramp(&self.shades, style, look).into_owned());
        Some(shades.owned_colors(style, self.common.alpha))
    }

    fn has_own_color(&self) -> bool {
        !self.colors.is_empty() || self.numbers.is_some() && self.shades.map.is_some()
    }

    fn extent(&self, axis: usize, _: Scope, extent: &mut Extent) {
        let named = &self.places[axis];
        let all = self.faces.iter().flatten().map(|p| p[axis]);
        if self.snug {
            return named.iter().for_each(|&v| extent.add(v));
        }
        if named.is_empty() {
            all.for_each(|v| extent.add(v));
        } else {
            named.iter().for_each(|&v| extent.add_whole(v));
            all.for_each(|v| extent.reach(v));
        }
        if axis == 2 {
            extent.margin(0.05);
            extent.to_zero();
        }
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let look = chart.look(&self.common);
        for (i, corners) in self.faces.iter().enumerate() {
            let i = self.of.get(i).copied().unwrap_or(i);
            let fill = self.color_of(i, chart.style, &look);
            if chart.space.is_flat() {
                let key = self.common.zorder;
                let places = corners.iter().map(|&v| chart.place(v, key));
                let Some(places) = places.collect::<Option<Vec<_>>>() else {
                    continue;
                };
                let corners: Vec<Point> = places.iter().map(|p| p.0).collect();
                let shape = Shape {
                    stroke: self.edge(chart, i, fill),
                    clip: chart.clip(self.faces[i].iter().map(|p| [p[0], p[1]])),
                    ..Shape::filled(Path::polygon(&corners), fill)
                };
                marks.push(key, shape);
                continue;
            }
            if self.closed && fill.a == 255 && !super::bars3::faces_viewer(chart, corners) {
                continue;
            }
            let look = FaceLook {
                fill,
                edge: self.edge(chart, i, fill),
                light: self.light,
            };
            marks.face(chart, corners, &look);
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let side = area.h;
        let x = area.x + (area.w - side) / 2.0;
        if self.numbers.is_none() || !self.colors.is_empty() {
            let square = Path::rect(Rect::new(x, area.y, side, side));
            // The first that is there: of cubes, a place can be empty.
            let first = self.of.first().copied().unwrap_or(0);
            let color = chart.area_color(pick(&self.colors, first), &self.common);
            return out.push(Shape::filled(square, color));
        }
        let map = ramp(&self.shades, chart.style, &chart.look(&self.common));
        for i in 0..4 {
            let part = f64::from(i) / 4.0;
            let strip = Rect::new(x + part * side, area.y, side / 4.0, side);
            let color = map.at(part + 0.125).fade(self.common.alpha);
            out.push(Shape::filled(Path::rect(strip), color));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::Figure;

    fn filled(figure: &Figure) -> usize {
        let shapes = figure.scene().shapes;
        shapes
            .iter()
            .filter(|s| s.fill.is_some() && s.text.is_none())
            .count()
    }

    #[test]
    fn a_cube_shows_three_sides_and_two_share_none() {
        let mut f = Figure::subplots(1, 1);
        f.ax(0).voxels(&[true], [1, 1, 1], None).unwrap();
        assert_eq!(filled(&f), 3);
        assert_eq!(f.ends()[0], [(0.0, 1.0); 3]);
        let mut f = Figure::subplots(1, 1);
        // One behind the other along x, which the camera looks at from a corner.
        let row = f.ax(0).voxels(&[true, true, false], [3, 1, 1], None);
        assert_eq!(row.unwrap().faces().len(), 10);
        assert_eq!(filled(&f), 5);
        assert!(f.ax(0).voxels(&[true], [1, 1, 2], None).is_err());
    }

    #[test]
    fn triangles_have_the_colours_of_their_heights() {
        let (x, y) = (vec![0.0, 1.0, 1.0, 0.0], vec![0.0, 0.0, 1.0, 1.0]);
        let t = Triangles::new(x, y, vec![[0, 1, 2], [0, 2, 3]]).unwrap();
        let mut f = Figure::subplots(1, 1);
        let made = f.ax(0).plot_trisurf(&t, &[0.0, 0.0, 3.0, 0.0]).unwrap();
        assert_eq!(made.faces().len(), 2);
        assert_eq!(made.numbers.as_ref().unwrap().as_slice(), [1.0, 1.0]);
        let made = f
            .ax(0)
            .plot_trisurf(&t, &[0.0, f64::NAN, 3.0, 0.0])
            .unwrap();
        assert_eq!(made.faces().len(), 1);
        assert!(f.ax(0).plot_trisurf(&t, &[0.0; 3]).is_err());
    }

    #[test]
    fn what_is_flat_between_two_lines_is_one_face() {
        let line = |z: [f64; 4]| [vec![0.0, 1.0, 2.0, 3.0], vec![0.0; 4], z.to_vec()];
        let mut f = Figure::subplots(1, 1);
        let ax = f.ax(0);
        let (low, high) = (line([0.0; 4]), line([1.0, 2.0, 1.0, 2.0]));
        let made = ax.fill_between3(low.clone(), high.clone(), &[], Sides::Auto);
        assert_eq!(made.unwrap().faces().len(), 1);
        let gap = [true, true, false, true];
        let made = ax.fill_between3(low.clone(), high.clone(), &gap, Sides::Pieces);
        assert_eq!(made.unwrap().faces().len(), 1);
        let mut bent = high;
        bent[1] = vec![0.0, 1.0, 0.0, 1.0];
        let made = ax.fill_between3(low, bent, &[], Sides::Auto).unwrap();
        assert_eq!(made.faces().len(), 3);
    }

    #[test]
    fn bars_stand_in_planes() {
        let mut f = Figure::subplots(1, 1);
        let ax = f.ax(0);
        ax.bar_across(["a", "b"], [2.0, 3.0], [7.0], 1, &[0.8], &[])
            .unwrap();
        assert_eq!(ax.x.names, ["a", "b"]);
        let made: &mut Faces = ax.artist(0).unwrap();
        assert!(made.faces()[1].iter().all(|p| p[1] == 7.0));
        assert!(made.set_colors(vec![Color::hex(0).into(); 3]).is_err());
        assert_eq!(f.ends()[0][2].0, 0.0);
    }
}
