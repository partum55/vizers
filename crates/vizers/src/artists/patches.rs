//! Areas by their corners, and arrows that are as large as the data says.

use super::{Artist, Common, Scope, common_setters, one_or_each, pick};
use crate::arrow::{Arrow, Body, Dart};
use crate::axes::Axes;
use crate::color::{Color, Paint};
use crate::data::Data;
use crate::error::Result;
use crate::geom::{Path, Point, Rect};
use crate::hatch::Hatch;
use crate::layout::{Chart, Extent, Marks};
use crate::scene::{Shape, Stroke};
use crate::style::{Dash, Style};
use crate::tween::mix;

/// Areas with straight sides, in one look or each in its own colour.
#[derive(Clone, Debug, PartialEq)]
pub struct Patches {
    /// The corners of each.
    pub parts: Vec<Vec<[f64; 2]>>,
    /// One for all areas or one for each.
    pub colors: Vec<Paint>,
    /// The colour of a line around each, and its width in points.
    pub edge: Option<(Color, f64)>,
    pub dash: Dash,
    pub hatch: Option<Hatch>,
    /// Whether they are only a line.
    pub hollow: bool,
    pub common: Common,
}

common_setters!(Patches);

impl Patches {
    pub fn color(&mut self, color: impl Into<Paint>) -> &mut Self {
        self.colors = vec![color.into()];
        self
    }

    /// A colour for each area.
    pub fn colors(&mut self, colors: Vec<Paint>) -> Result<&mut Self> {
        one_or_each("colours", colors.len(), self.parts.len())?;
        self.colors = colors;
        Ok(self)
    }

    pub fn hatch(&mut self, hatch: Hatch) -> &mut Self {
        self.hatch = Some(hatch);
        self
    }

    fn look(&self, i: usize, chart: &Chart) -> (Color, Option<Stroke>) {
        let color = chart.area_color(pick(&self.colors, i), &self.common);
        let edge = match self.edge {
            // A width without a colour.
            Some((edge, width)) if self.hollow && edge.a == 0 => Some((color, width)),
            None if self.hollow => Some((color, 1.2)),
            edge => edge,
        };
        let edge = edge
            .filter(|e| e.1 > 0.0 && e.0.a > 0 && self.dash != Dash::None)
            .map(|(color, width)| Stroke {
                round: self.dash == Dash::Solid,
                dash: self.dash.lengths(width),
                ..Stroke::solid(color.fade(self.common.alpha), width)
            });
        (color.fade(if self.hollow { 0.0 } else { 1.0 }), edge)
    }
}

impl Axes {
    /// The area inside these corners.
    pub fn fill(&mut self, x: impl Into<Data>, y: impl Into<Data>) -> Result<&mut Patches> {
        let (x, y) = self.numbers(x.into(), y.into())?;
        let corners = x.into_iter().zip(y).map(|(x, y)| [x, y]).collect();
        let common = self.common(1.0);
        Ok(self.add_patches(vec![corners], common))
    }

    /// Pieces of a bar that lies between two values of `y`: each begins at a value of `x` and has a width.
    pub fn broken_barh(
        &mut self,
        pieces: impl IntoIterator<Item = (f64, f64)>,
        low: f64,
        high: f64,
    ) -> &mut Patches {
        let corners = |(x, w): (f64, f64)| vec![[x, low], [x + w, low], [x + w, high], [x, high]];
        let parts = pieces.into_iter().map(corners).collect();
        let common = self.common(1.0);
        self.add_patches(parts, common)
    }

    fn add_patches(&mut self, parts: Vec<Vec<[f64; 2]>>, common: Common) -> &mut Patches {
        let (colors, edge, dash, hatch, hollow) = Default::default();
        self.add(Patches {
            parts,
            colors,
            edge,
            dash,
            hatch,
            hollow,
            common,
        })
    }

    /// An arrow from a point of the data, so far across and up. Without sizes of its own it is a line with a head.
    pub fn arrow(&mut self, x: f64, y: f64, dx: f64, dy: f64) -> &mut Pointer {
        self.add(Pointer {
            from: [x, y],
            by: [dx, dy],
            arrow: Arrow {
                gaps: [0.0; 2],
                ..Arrow::default()
            },
            sizes: None,
            half: None,
            head_inside: false,
            common: Common::plain(2.1),
        })
    }
}

impl Artist for Patches {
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
        for corner in self.parts.iter().flatten() {
            extent.add(corner.get(axis).copied().unwrap_or(0.0));
        }
        extent.margin(0.05);
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        for (i, part) in self.parts.iter().enumerate() {
            let place = |p: &[f64; 2]| chart.place([p[0], p[1], 0.0], self.common.zorder);
            let places: Vec<_> = part.iter().filter_map(place).collect();
            if places.len() < 3 {
                continue;
            }
            let points: Vec<Point> = places.iter().map(|p| p.0).collect();
            let key = places.iter().map(|p| p.1).sum::<f64>() / places.len() as f64;
            let clip = chart.clip(part.iter().copied());
            let (fill, edge) = self.look(i, chart);
            let path = Path::polygon(&points);
            marks.area(key, &path, fill, edge, self.hatch.as_ref(), clip, chart);
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let (fill, edge) = self.look(0, chart);
        chart.sample_area(area, fill, edge, self.hatch.as_ref(), out);
    }
}

/// An arrow between two points of the data.
#[derive(Clone, Debug, PartialEq)]
pub struct Pointer {
    pub from: [f64; 2],
    pub by: [f64; 2],
    pub arrow: Arrow,
    /// The widths of the shaft and of the head, and the length of the head, in units of the axes.
    pub sizes: Option<[f64; 3]>,
    /// Only one half of an arrow with sizes: that at its left or at its right, as matplotlib has them where up is up.
    pub half: Option<ArrowHalf>,
    /// Whether the head is a part of the length, and does not go on beyond it.
    pub head_inside: bool,
    pub common: Common,
}

common_setters!(Pointer);

/// A side of an arrow. The left one is under an arrow that goes to the right, as in matplotlib.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrowHalf {
    Left,
    Right,
}

impl Pointer {
    fn to(&self) -> [f64; 2] {
        [0, 1].map(|i| self.from[i] + self.by[i])
    }

    fn shapes(&self, a: Point, b: Point, sizes: Option<[f64; 3]>, chart: &Chart) -> Vec<Shape> {
        let mut arrow = self.arrow.clone();
        arrow.alpha *= self.common.alpha;
        if let Some([shaft, wide, long]) = sizes {
            arrow.body = Body::Dart(Dart {
                tail: [shaft; 3],
                head: [wide, long],
                ..Dart::default()
            });
        }
        let mut shapes = arrow.shapes(a, b, None, chart.style.ink, chart);
        if let (Some(half), Some([shaft, wide, head])) = (self.half, sizes) {
            let long = (b.x - a.x).hypot(b.y - a.y).max(1e-9);
            let (ux, uy) = ((b.x - a.x) / long, (b.y - a.y) / long);
            let side = if half == ArrowHalf::Left { 0.5 } else { -0.5 };
            let at = |back: f64, out: f64| {
                let out = out * side;
                Point::new(b.x - back * ux - out * uy, b.y - back * uy + out * ux)
            };
            let corners = [
                (0.0, 0.0),
                (head, wide),
                (head, shaft),
                (long, shaft),
                (long, 0.0),
            ];
            for shape in &mut shapes {
                shape.path = Path::polygon(&corners.map(|(back, out)| at(back, out)));
            }
        }
        shapes
    }
}

impl Artist for Pointer {
    fn common(&self) -> &Common {
        &self.common
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.common
    }

    fn extent(&self, axis: usize, _: Scope, extent: &mut Extent) {
        for p in [self.from, self.to()] {
            extent.add(p.get(axis).copied().unwrap_or(0.0));
        }
        extent.margin(0.05);
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let (from, to) = (self.from, self.to());
        let place = |p: [f64; 2]| chart.place([p[0], p[1], 0.0], self.common.zorder);
        let (Some((a, key)), Some((mut b, _))) = (place(from), place(to)) else {
            return;
        };
        let long = (b.x - a.x).hypot(b.y - a.y);
        if long < 1e-6 {
            return;
        }
        // matplotlib counts the sizes in units of the axes, which makes heads crooked where those of `x` and `y` differ. Here a
        // length is taken along the arrow and a width across it, and the head stays straight.
        let (ux, uy) = ((b.x - a.x) / long, (b.y - a.y) / long);
        let unit = [0, 1].map(|i| {
            let (lo, hi) = chart.limits.ends[i];
            [chart.rect.w, chart.rect.h][i] / (hi - lo).abs()
        });
        let along = 1.0 / (ux / unit[0]).hypot(uy / unit[1]);
        let across = 1.0 / (uy / unit[0]).hypot(ux / unit[1]);
        let sizes = self
            .sizes
            .map(|[shaft, wide, long]| [shaft * across, wide * across, long * along]);
        if let Some([_, _, head]) = sizes.filter(|_| !self.head_inside) {
            b = Point::new(b.x + ux * head, b.y + uy * head);
        }
        let clip = chart.clip([from, to].into_iter());
        for shape in self.shapes(a, b, sizes, chart) {
            marks.push(
                key,
                Shape {
                    clip: clip.clone(),
                    ..shape
                },
            );
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let y = area.y + area.h / 2.0;
        let (a, b) = (Point::new(area.x, y), Point::new(area.right(), y));
        let sizes = self.sizes.map(|_| [1.5, 7.0, 7.0]);
        out.extend(self.shapes(a, b, sizes, chart));
    }

    fn sample_width(&self, text_size: f64) -> f64 {
        1.5 * text_size
    }

    fn is_note(&self) -> bool {
        true
    }

    fn between(&self, to: &(dyn Artist + 'static), t: f64, _: &Style) -> Option<Box<dyn Artist>> {
        let to: &Self = to.get()?;
        let mut now = if t < 0.5 { self.clone() } else { to.clone() };
        now.from = [0, 1].map(|i| mix(self.from[i], to.from[i], t));
        now.by = [0, 1].map(|i| mix(self.by[i], to.by[i], t));
        Some(Box::new(now))
    }
}
