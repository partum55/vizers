//! Lines as if drawn by hand.

use crate::geom::{Path, Point, Step};
use crate::scene::Shape;

/// How much a line sways, as `path.sketch` of matplotlib says it. The same line always sways in the same way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sketch {
    /// How far to each side, in points.
    pub scale: f64,
    /// How long a wave is, in points.
    pub length: f64,
    /// By how much waves get shorter and longer: 1 for not at all, 2 for up to twice.
    pub randomness: f64,
}

impl Default for Sketch {
    fn default() -> Self {
        Self {
            scale: 1.0,
            length: 100.0,
            randomness: 2.0,
        }
    }
}

/// From one point of a wave to the next, in points.
const STEP: f64 = 1.5;
/// A path that gets more points than this stays as it is.
const MOST: f64 = 100_000.0;

struct Hand<'a> {
    sketch: &'a Sketch,
    seed: u32,
    along: f64,
    last: Point,
    out: Path,
}

impl Hand<'_> {
    /// From 0 to 1.
    fn chance(&mut self) -> f64 {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        f64::from(self.seed >> 8) / f64::from(1_u32 << 24)
    }

    fn begin(&mut self, at: Point) {
        (self.along, self.last) = (0.0, at);
        self.out.0.push(Step::Move(at));
    }

    fn line(&mut self, to: Point) {
        let from = self.last;
        let (dx, dy) = (to.x - from.x, to.y - from.y);
        let long = dx.hypot(dy);
        if long == 0.0 {
            return;
        }
        let Sketch {
            scale,
            length,
            randomness,
        } = *self.sketch;
        let n = (long / STEP).ceil().max(1.0) as usize;
        for i in 1..=n {
            let t = i as f64 / n as f64;
            self.along += long / n as f64 * randomness.powf(2.0 * self.chance() - 1.0);
            let aside = scale * (std::f64::consts::TAU * self.along / length).sin() / long;
            let at = Point::new(from.x + t * dx + aside * dy, from.y + t * dy - aside * dx);
            self.out.0.push(Step::Line(at));
        }
        self.last = to;
    }
}

impl Sketch {
    /// The path as a hand draws it.
    pub fn path(&self, path: &Path) -> Path {
        let good = |v: f64| v.is_finite() && v > 0.0;
        if !(good(self.scale) && good(self.length) && good(self.randomness)) {
            return path.clone();
        }
        let flat = path.flat(12);
        let (mut at, mut start, mut long) = (Point::default(), Point::default(), 0.0);
        for step in &flat.0 {
            let to = match *step {
                Step::Move(p) => {
                    (at, start) = (p, p);
                    continue;
                }
                Step::Line(p) => p,
                _ => start,
            };
            long += (to.x - at.x).hypot(to.y - at.y);
            at = to;
        }
        if !long.is_finite() || long / STEP >= MOST {
            return path.clone();
        }
        let mut hand = Hand {
            sketch: self,
            seed: 0,
            along: 0.0,
            last: Point::default(),
            out: Path::new(),
        };
        let mut start = Point::default();
        for step in &flat.0 {
            match *step {
                Step::Move(p) => {
                    start = p;
                    hand.begin(p);
                }
                Step::Line(p) => hand.line(p),
                Step::Close => {
                    hand.line(start);
                    hand.out.0.push(Step::Close);
                }
                _ => {}
            }
        }
        hand.out
    }

    /// Draws a shape again. Words, pictures and markers stay as they are.
    pub(crate) fn draw(&self, shape: &mut Shape) {
        if shape.text.is_none() && shape.picture.is_none() && shape.at == [Point::default()] {
            shape.path = self.path(&shape.path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_sways_no_farther_than_it_may() {
        let line = Path::segment(Point::new(0.0, 0.0), Point::new(600.0, 0.0));
        let sketch = Sketch::default();
        let drawn = sketch.path(&line);
        assert_eq!(drawn, sketch.path(&line));
        let heights: Vec<f64> = (drawn.0.iter())
            .filter_map(|s| match s {
                Step::Line(p) => Some(p.y),
                _ => None,
            })
            .collect();
        let most = heights.iter().copied().fold(0.0, f64::max);
        let least = heights.iter().copied().fold(0.0, f64::min);
        assert!((0.9..=1.0).contains(&most) && (-1.0..=-0.9).contains(&least));
    }

    #[test]
    fn without_a_wave_nothing_changes() {
        let line = Path::segment(Point::new(0.0, 0.0), Point::new(60.0, 0.0));
        let none = Sketch {
            scale: 0.0,
            ..Sketch::default()
        };
        assert_eq!(none.path(&line), line);
        let huge = Path::segment(Point::new(0.0, 0.0), Point::new(1e12, 0.0));
        assert_eq!(Sketch::default().path(&huge), huge);
    }
}
