//! What is drawn of a shape besides or in place of itself: lines around letters, shadows, and short strokes along a line.

use crate::color::Color;
use crate::geom::{Path, Point};
use crate::hatch::Hatch;
use crate::scene::{Ends, Shape, Stroke};
use crate::style::Dash;

/// A line, as far as it is another one than that of the shape.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pen {
    pub color: Option<Color>,
    pub width: Option<f64>,
    /// In place of the alpha of the shape.
    pub alpha: Option<f64>,
    pub dash: Option<Dash>,
    pub ends: Ends,
}

/// One layer of a shape. Several of them are drawn one over the other, and without [`Normal`](Self::Normal) among them the shape
/// itself is not. All distances are in points, and `y` goes up.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// The shape as it is.
    Normal,
    /// It with another line, such as a wide pale one behind words.
    Stroke { by: [f64; 2], pen: Pen },
    /// Its area in one dark and pale colour.
    Shadow {
        by: [f64; 2],
        /// Without one it is the colour of the shape, this much darker.
        color: Option<Color>,
        dark: f64,
        pen: Pen,
    },
    /// The same for its line.
    LineShadow {
        by: [f64; 2],
        color: Option<Color>,
        dark: f64,
        pen: Pen,
    },
    /// Its outline with a look of its own.
    Area {
        by: [f64; 2],
        fill: Option<Color>,
        edge: Option<Stroke>,
        hatch: Option<Hatch>,
    },
    /// Short strokes that stand on its line and say on which side of it something is not allowed.
    Ticks {
        by: [f64; 2],
        /// From one to the next.
        apart: f64,
        /// Ahead along the line is 0 and to its left 90 degrees.
        degrees: f64,
        /// Their length in such distances.
        length: f64,
        pen: Pen,
    },
}

impl Effect {
    /// The short strokes that matplotlib has without other words.
    pub fn ticks() -> Self {
        Self::Ticks {
            by: [0.0; 2],
            apart: 10.0,
            degrees: 45.0,
            length: std::f64::consts::SQRT_2,
            pen: Pen::default(),
        }
    }

    /// A line of this width and colour around it, to be drawn before the shape.
    pub fn around(width: f64, color: Color) -> Self {
        let pen = Pen {
            width: Some(width),
            color: Some(color),
            ..Pen::default()
        };
        Self::Stroke { by: [0.0; 2], pen }
    }

    /// A shadow two points to the right and below, to be drawn before the shape.
    pub fn shadow() -> Self {
        let pen = Pen {
            alpha: Some(0.3),
            ..Pen::default()
        };
        Self::Shadow {
            by: [2.0, -2.0],
            color: None,
            dark: 0.3,
            pen,
        }
    }

    fn of(&self, shape: &Shape) -> Vec<Shape> {
        match self {
            Self::Normal => vec![shape.clone()],
            Self::Stroke { by, pen } => vec![Shape {
                fill: shape.fill.map(|c| pen.alpha(c)),
                stroke: pen.over(shape),
                ..away(shape, *by)
            }],
            Self::Shadow {
                by,
                color,
                dark,
                pen,
            } => {
                let own = || darker(shape.fill.unwrap_or(Color::hex(0xffffff)), *dark);
                vec![Shape {
                    fill: Some(pen.alpha(color.unwrap_or_else(own))),
                    stroke: pen.width.and_then(|_| pen.over(shape)),
                    ..away(shape, *by)
                }]
            }
            Self::LineShadow {
                by,
                color,
                dark,
                pen,
            } => {
                let Some(mut line) = pen.over(shape) else {
                    return Vec::new();
                };
                let own = || darker(line.color, *dark);
                line.color = pen.alpha(pen.color.or(*color).unwrap_or_else(own));
                vec![Shape {
                    fill: None,
                    stroke: Some(line),
                    ..away(shape, *by)
                }]
            }
            Self::Area {
                by,
                fill,
                edge,
                hatch,
            } => {
                let base = Shape {
                    fill: *fill,
                    stroke: None,
                    ..away(shape, *by)
                };
                let ink = edge.as_ref().map_or(Color::hex(0), |e| e.color);
                let lines = hatch.iter().flat_map(|h| {
                    let of = |p: &Point| h.shapes(&base.path.translated(p.x, p.y), ink, None);
                    base.at.iter().flat_map(of).collect::<Vec<_>>()
                });
                let lines = lines.map(|s| Shape {
                    clip: shape.clip.clone(),
                    ..s
                });
                let mut out: Vec<Shape> = lines.collect();
                let edge = edge.clone().map(|edge| Shape {
                    fill: None,
                    stroke: Some(edge),
                    ..base.clone()
                });
                out.insert(0, base);
                out.extend(edge);
                out
            }
            Self::Ticks {
                by,
                apart,
                degrees,
                length,
                pen,
            } => {
                let stroke = pen.over(shape).or_else(|| {
                    // An area has no line, and the strokes would stand on its edge in its colour.
                    let color = pen.alpha(pen.color.or(shape.fill)?);
                    Some(Stroke::solid(color, pen.width.unwrap_or(1.0)))
                });
                let (path, Some(stroke)) =
                    (strokes(&shape.path, *apart, *degrees, *length), stroke)
                else {
                    return Vec::new();
                };
                let ticks = Shape {
                    path,
                    fill: None,
                    stroke: Some(stroke),
                    ..shape.clone()
                };
                vec![away(&ticks, *by)]
            }
        }
    }
}

impl Pen {
    /// Its colour and its alpha in place of these.
    pub(crate) fn paint(&self, usual: Color) -> Color {
        self.alpha(self.color.unwrap_or(usual))
    }

    fn alpha(&self, color: Color) -> Color {
        match self.alpha {
            Some(alpha) => Color { a: 255, ..color }.fade(alpha),
            None => color,
        }
    }

    /// This line in place of that of a shape. Letters have none, so that it is one of their colour there.
    fn over(&self, shape: &Shape) -> Option<Stroke> {
        let own = shape.stroke.clone();
        let usual = || Some(Stroke::solid(shape.fill?, 0.0));
        let mut line = own.or_else(usual)?;
        let old = line.width;
        if let Some(width) = self.width {
            line.width = width;
        }
        line.color = self.alpha(self.color.unwrap_or(line.color));
        match &self.dash {
            Some(dash) => line.dash = dash.lengths(line.width),
            // The dashes of a wider line lie under those of the line itself.
            None if old == 0.0 => line.dash.clear(),
            None => {}
        }
        line.ends = self.ends.or(line.ends);
        (line.width > 0.0).then_some(line)
    }
}

fn darker(c: Color, dark: f64) -> Color {
    let part = |v: u8| (f64::from(v) * dark).round().clamp(0.0, 255.0) as u8;
    Color {
        r: part(c.r),
        g: part(c.g),
        b: part(c.b),
        ..c
    }
}

/// A shape that stands a little aside. It is no longer the letters that a file could keep as text.
fn away(shape: &Shape, by: [f64; 2]) -> Shape {
    Shape {
        at: shape.at.iter().map(|p| p.moved(by[0], -by[1])).collect(),
        spelled: Default::default(),
        text: None,
        ..shape.clone()
    }
}

/// The strokes along a path. The first and the last are half the distance from its ends.
fn strokes(path: &Path, apart: f64, degrees: f64, length: f64) -> Path {
    let mut out = Path::new();
    if apart.is_nan() || apart <= 0.0 {
        return out;
    }
    let (sin, cos) = degrees.to_radians().sin_cos();
    for (points, closed) in path.lines() {
        let first = points.first().copied().filter(|_| closed);
        let points: Vec<Point> = points.into_iter().chain(first).collect();
        let long = |w: &[Point]| (w[1].x - w[0].x).hypot(w[1].y - w[0].y);
        let whole: f64 = points.windows(2).map(long).sum();
        let n = (whole / apart).ceil() as usize;
        if n < 2 || n > 1_000_000 {
            continue;
        }
        let n = n - 1;
        let step = if n > 1 {
            (whole - apart) / (n - 1) as f64
        } else {
            0.0
        };
        let (mut done, mut next) = (0.0, 0);
        for w in points.windows(2) {
            let own = long(w);
            while next < n && own > 0.0 {
                let along = apart / 2.0 + step * next as f64 - done;
                if along > own {
                    break;
                }
                let way = Point::new((w[1].x - w[0].x) / own, (w[1].y - w[0].y) / own);
                let from = w[0].moved(way.x * along, way.y * along);
                // The page has its y down, so to the left is a turn with the sign changed.
                let turned = Point::new(way.x * cos + way.y * sin, way.y * cos - way.x * sin);
                let far = length * apart;
                let to = from.moved(turned.x * far, turned.y * far);
                out.extend(Path::segment(from, to));
                next += 1;
            }
            done += own;
        }
    }
    out
}

/// The layers of a shape from the lowest to the highest: the shape alone if there are no effects.
pub(crate) fn layers(effects: &[Effect], shape: Shape) -> Vec<Shape> {
    if effects.is_empty() || shape.picture.is_some() {
        return vec![shape];
    }
    effects.iter().flat_map(|e| e.of(&shape)).collect()
}

/// Gives effects to all that was drawn since there were `from` shapes.
pub(crate) fn over(out: &mut Vec<Shape>, from: usize, effects: &[Effect]) {
    if !effects.is_empty() {
        let own = out.split_off(from);
        out.extend(own.into_iter().flat_map(|shape| layers(effects, shape)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INK: Color = Color::hex(0x224466);

    fn line() -> Shape {
        let path = Path::segment(Point::new(0.0, 0.0), Point::new(100.0, 0.0));
        Shape::stroked(path, Stroke::solid(INK, 2.0))
    }

    fn word() -> Shape {
        Shape {
            text: Some("o".into()),
            ..Shape::filled(Path::circle(5.0), INK)
        }
    }

    #[test]
    fn nothing_is_the_shape() {
        assert_eq!(layers(&[], line()), [line()]);
        assert_eq!(layers(&[Effect::Normal], line()), [line()]);
    }

    #[test]
    fn a_line_around_words_lies_under_them() {
        let white = Color::hex(0xffffff);
        let found = layers(&[Effect::around(3.0, white), Effect::Normal], word());
        let [under, over] = &found[..] else { panic!() };
        assert_eq!(under.stroke, Some(Stroke::solid(white, 3.0)));
        assert_eq!((under.fill, &under.text), (Some(INK), &None));
        assert_eq!(*over, word());
    }

    #[test]
    fn a_shadow_is_pale_and_beside() {
        let found = layers(&[Effect::shadow()], word());
        assert_eq!(found[0].at, [Point::new(2.0, 2.0)]);
        let fill = found[0].fill.unwrap();
        assert_eq!((fill.b, fill.a), (31, 77));
    }

    #[test]
    fn strokes_stand_on_the_left() {
        let found = layers(&[Effect::ticks()], line());
        let steps = &found[0].path.0;
        assert_eq!(steps.len(), 2 * 9);
        let ends = found[0].path.points();
        assert!((ends[0][0] - 5.0).abs() < 1e-9 && ends[0][1] == 0.0);
        // 45 degrees to the left of someone who goes right is up, and up is less `y`.
        assert!((ends[1][0] - 15.0).abs() < 1e-9 && (ends[1][1] + 10.0).abs() < 1e-9);
    }

    #[test]
    fn an_area_of_its_own_has_a_pattern() {
        let effect = Effect::Area {
            by: [4.0, -4.0],
            fill: Some(INK),
            edge: Some(Stroke::solid(INK, 1.0)),
            hatch: Some(Hatch::parse("xx").unwrap()),
        };
        let found = layers(&[effect], word());
        assert!(found.len() > 2 && found[0].fill == Some(INK));
        assert!(found.last().unwrap().stroke.is_some());
    }
}
