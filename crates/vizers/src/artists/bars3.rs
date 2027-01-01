use super::{Artist, Common, Scope, common_setters, one_or_each, pick, same_length};
use crate::axes::Axes;
use crate::color::{Color, Paint};
use crate::data::{Data, alike};
use crate::error::{Error, Result};
use crate::geom::{Path, Point, Rect};
use crate::layout::{Chart, Extent, FaceLook, Light, Marks};
use crate::scene::{Shape, Stroke};

/// Boxes that stand in space.
#[derive(Clone, Debug, PartialEq)]
pub struct Bars3 {
    /// The corner with the smallest values, as long as the sizes are not negative.
    pub corner: [Vec<f64>; 3],
    /// Along each axis: one for all, or one for each.
    pub sizes: [Vec<f64>; 3],
    /// One for all boxes, or one for each.
    pub colors: Vec<Paint>,
    /// The line around each face. `None` is a thin one in the colour of the slide, which parts a box from its neighbours.
    pub edge: Option<Color>,
    pub edge_width: Option<f64>,
    pub light: Light,
    pub common: Common,
}

common_setters!(Bars3);

impl Bars3 {
    pub fn color(&mut self, color: impl Into<Paint>) -> &mut Self {
        self.colors = vec![color.into()];
        self
    }

    /// A colour for each box.
    pub fn colors(&mut self, colors: Vec<Paint>) -> Result<&mut Self> {
        one_or_each("colours", colors.len(), self.corner[0].len())?;
        self.colors = colors;
        Ok(self)
    }

    /// The two ends of a box along each axis.
    fn ends(&self, i: usize) -> [[f64; 2]; 3] {
        [0, 1, 2].map(|axis| {
            let from = self.corner[axis][i];
            let to = from + pick(&self.sizes[axis], i).unwrap_or(0.0);
            [from.min(to), from.max(to)]
        })
    }

    fn look(&self, chart: &Chart, i: usize) -> FaceLook {
        let fill = chart.area_color(pick(&self.colors, i), &self.common);
        let edge = (self.edge)
            .unwrap_or(chart.style.paper)
            .fade(f64::from(fill.a) / 255.0);
        let width = self.edge_width.unwrap_or(0.75);
        FaceLook {
            fill,
            edge: (edge.a > 0 && width > 0.0).then(|| Stroke {
                round: true,
                ..Stroke::solid(edge, width)
            }),
            light: self.light,
        }
    }
}

impl Axes {
    /// Boxes with a corner at `x`, `y`, `z`, and sizes of which there is one for all or one for each, and so for the
    /// corners. The axes become a 3D
    /// chart if they were flat.
    pub fn bar3d(
        &mut self,
        x: impl Into<Data>,
        y: impl Into<Data>,
        z: impl Into<Data>,
        sizes: [Vec<f64>; 3],
    ) -> Result<&mut Bars3> {
        let mut corner = alike([x.into(), y.into(), z.into()]);
        if corner[0].len() == 1 {
            let most = sizes.iter().map(Vec::len).max().unwrap_or(1).max(1);
            corner = corner.map(|row| row.for_all(most));
        }
        let [x, y, z] = corner;
        same_length(("x", x.len()), ("y", y.len()))?;
        same_length(("x", x.len()), ("z", z.len()))?;
        for (name, size) in ["dx", "dy", "dz"].iter().zip(&sizes) {
            if size.is_empty() && !x.is_empty() {
                return Err(Error::value(format!("{name} is empty")));
            }
            one_or_each(name, size.len(), x.len())?;
        }
        let (x, y) = self.numbers(x, y)?;
        let z = self.heights(z, x.len())?;
        let common = self.common(1.0);
        Ok(self.add(Bars3 {
            corner: [x, y, z],
            sizes,
            colors: Vec::new(),
            edge: None,
            edge_width: None,
            light: Light::Viewer,
            common,
        }))
    }
}

/// Whether the outside of a face, around which the corners go against the clock, is seen.
pub(super) fn faces_viewer(chart: &Chart, corners: &[[f64; 3]]) -> bool {
    // An axis can be turned round, which turns the corners too.
    let turned = (chart.limits.ends.iter())
        .filter(|(lo, hi)| lo > hi)
        .count()
        % 2
        == 1;
    let Some([a, b, c, d]) = places(chart, corners) else {
        return false;
    };
    // On the page `y` goes down, so what goes against the clock has a negative area.
    let area = (c.x - a.x) * (d.y - b.y) - (d.x - b.x) * (c.y - a.y);
    (area < 0.0) != turned
}

fn places(chart: &Chart, corners: &[[f64; 3]]) -> Option<[Point; 4]> {
    let mut out = [Point::default(); 4];
    for (place, &corner) in out.iter_mut().zip(corners) {
        *place = chart.place(corner, 0.0)?.0;
    }
    Some(out)
}

/// The corners of a face, around it: at which end they are along the two axes in it.
const AROUND: [[usize; 2]; 4] = [[0, 0], [1, 0], [1, 1], [0, 1]];

impl Artist for Bars3 {
    fn common(&self) -> &Common {
        &self.common
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.common
    }

    fn has_own_color(&self) -> bool {
        !self.colors.is_empty()
    }

    fn extent(&self, axis: usize, _: Scope, extent: &mut Extent) {
        for i in 0..self.corner[0].len() {
            let [from, to] = self.ends(i)[axis];
            if axis == 2 {
                extent.add(from);
                extent.add(to);
            } else {
                // Where a box stands says what numbers the axis has, and its width does not.
                extent.add_whole(self.corner[axis][i]);
                extent.reach(from);
                extent.reach(to);
            }
        }
        extent.margin(0.05);
        if axis == 2 {
            extent.to_zero();
        }
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        for i in 0..self.corner[0].len() {
            let (ends, look) = (self.ends(i), self.look(chart, i));
            for axis in 0..3 {
                for end in 0..2 {
                    let mut corners = AROUND.map(|at| {
                        let mut p = [0.0; 3];
                        p[axis] = ends[axis][end];
                        p[(axis + 1) % 3] = ends[(axis + 1) % 3][at[0]];
                        p[(axis + 2) % 3] = ends[(axis + 2) % 3][at[1]];
                        p
                    });
                    if end == 0 {
                        corners.reverse();
                    }
                    // Nobody can look into a box that is not transparent, so its far sides are left out.
                    if look.fill.a < 255 || faces_viewer(chart, &corners) {
                        marks.face(chart, &corners, &look);
                    }
                }
            }
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let side = area.h;
        let square = Rect::new(area.x + (area.w - side) / 2.0, area.y, side, side);
        let color = chart.area_color(self.colors.first().copied(), &self.common);
        out.push(Shape::filled(Path::rect(square), color));
    }
}

#[cfg(test)]
mod tests {
    use crate::figure::Figure;
    use crate::space::{Camera, View};

    fn faces(figure: &Figure) -> usize {
        let shapes = figure.scene().shapes;
        shapes
            .iter()
            .filter(|s| s.fill.is_some() && s.text.is_none())
            .count()
    }

    #[test]
    fn three_sides_of_a_box_are_seen() {
        let one = || [vec![1.0], vec![1.0], vec![2.0]];
        let mut f = Figure::subplots(1, 1);
        f.ax(0).bar3d([0], [0], [0], one()).unwrap();
        for azimuth in [-60.0, 30.0, 120.0, 210.0] {
            f.ax(0).view = View::Orbit(Camera {
                azimuth,
                ..Camera::default()
            });
            assert_eq!(faces(&f), 3, "{azimuth}");
        }
        // The same through an axis that goes the other way.
        f.ax(0).x.limits = (Some(1.5), Some(-0.5));
        assert_eq!(faces(&f), 3);
        // Through glass all six are.
        f.ax(0).bar3d([0], [0], [0], one()).unwrap().alpha(0.5);
        f.ax(0).artists.remove(0);
        assert_eq!(faces(&f), 6);
        assert_eq!(f.ends()[0][2], (0.0, 2.1));
    }

    #[test]
    fn boxes_stand_on_names() {
        let mut f = Figure::subplots(1, 1);
        let size = [vec![0.5], vec![0.5], vec![3.0, 4.0]];
        f.ax(0).bar3d(["a", "b"], ["c", "c"], [0, 0], size).unwrap();
        assert_eq!(f.ax(0).x.names, ["a", "b"]);
        let odd = [vec![0.5], vec![0.5], vec![1.0; 3]];
        assert!(f.ax(0).bar3d([0, 1], [0, 1], [0, 0], odd).is_err());
    }
}
