//! Numbers and names around the box of a 3D chart.

use super::measure::Tick;
use crate::geom::{Point, Rect};
use crate::space::{Camera, Space, View};
use crate::text::{CAP, Line};

/// A line of text in its place.
pub struct Word<'a> {
    pub line: &'a Line,
    /// The middle of the word.
    pub middle: Point,
    /// Degrees against the clock.
    pub turn: f64,
}

impl Word<'_> {
    /// The box around it.
    fn bounds(&self, size: f64) -> Rect {
        let (sin, cos) = self.turn.to_radians().sin_cos();
        // Some letters go a little over and under the capitals.
        let (w, h) = (self.line.width, 1.5 * CAP * size);
        let (w, h) = (w * cos.abs() + h * sin.abs(), w * sin.abs() + h * cos.abs());
        Rect::new(self.middle.x - w / 2.0, self.middle.y - h / 2.0, w, h)
    }

    /// Whether two numbers are too near to be read apart. Those of one axis keep more room, to look like a row.
    fn touches(&self, other: &Self, size: f64, one_axis: bool) -> bool {
        let (beside, below) = if one_axis { (0.25, 0.95) } else { (0.1, 0.78) };
        let (dx, dy) = (
            (self.middle.x - other.middle.x).abs(),
            (self.middle.y - other.middle.y).abs(),
        );
        dx < (self.line.width + other.line.width) / 2.0 + beside * size && dy < below * size
    }
}

/// The numbers along the three edges that are free of the data, and the names of the axes beside them.
pub fn words<'a>(
    space: &Space,
    ticks: &'a [Vec<Tick>; 3],
    labels: &'a [Option<Line>; 3],
    size: f64,
) -> Vec<Word<'a>> {
    let mut out: Vec<Word> = Vec::new();
    let mut names = Vec::new();
    let back = space.back_walls();
    let at = |unit: [f64; 3]| space.place(unit).point;
    let middle = at([0.5; 3]);
    for i in 0..3 {
        // Along the edge that is in front on the floor, and for heights along the one on the left.
        let mut edge = [1.0 - back[0], 1.0 - back[1], back[2]];
        if i == 2 {
            let (a, b) = ([back[0], 1.0 - back[1], 0.5], [1.0 - back[0], back[1], 0.5]);
            edge = if at(a).x < at(b).x { a } else { b };
        }
        let on_edge = |u: f64| {
            let mut p = edge;
            p[i] = u;
            at(p)
        };
        let (a, b, center) = (on_edge(0.0), on_edge(1.0), on_edge(0.5));
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let long = dx.hypot(dy);
        // An edge that is seen from its end has no room for numbers.
        if long < 3.0 * size {
            continue;
        }
        // Away from the edge, on the side where the box is not.
        let (mut nx, mut ny) = (-dy / long, dx / long);
        if nx * (center.x - middle.x) + ny * (center.y - middle.y) < 0.0 {
            (nx, ny) = (-nx, -ny);
        }
        let out_by = |p: Point, d: f64| Point::new(p.x + nx * d, p.y + ny * d);
        // A word goes with its near side to the edge, so that at a corner the numbers of two edges part.
        let (across, down) = ((nx * 2.5).clamp(-1.0, 1.0), (ny * 2.5).clamp(-1.0, 1.0));
        let gap = 0.5 * size;
        let mut widest: f64 = 0.0;
        let first = out.len();
        for t in ticks[i].iter().filter(|t| t.line.width > 0.0) {
            let (width, height) = (t.line.width, CAP * size);
            let near = out_by(on_edge(t.unit), gap);
            let p = Point::new(near.x + across * width / 2.0, near.y + down * height / 2.0);
            let word = Word {
                line: &t.line,
                middle: p,
                turn: 0.0,
            };
            // Far ends of a perspective have room for fewer numbers, and two axes can want the same corner.
            let touches = |(k, w): (usize, &Word)| w.touches(&word, size, k >= first);
            if out.iter().enumerate().any(touches) {
                continue;
            }
            widest = widest.max(nx * across * width + ny * down * height);
            out.push(word);
        }
        if let Some(line) = &labels[i] {
            // Along the edge: that of the heights reads up, and the others from left to right.
            let turned = if i == 2 { dy > 0.0 } else { dx < 0.0 };
            let (rx, ry) = if turned { (-dx, -dy) } else { (dx, dy) };
            names.push(Word {
                line,
                middle: out_by(center, 2.0 * gap + widest + CAP * size / 2.0),
                turn: (-ry).atan2(rx).to_degrees(),
            });
        }
    }
    out.append(&mut names);
    out
}

/// How far the words go beyond the chart to the left, above, to the right and below, whichever way the camera turns. So a
/// chart keeps its size in an animation.
pub fn margin(
    camera: Camera,
    (w, h): (f64, f64),
    ticks: &[Vec<Tick>; 3],
    labels: &[Option<Line>; 3],
    size: f64,
) -> [f64; 4] {
    let mut most = [0.0_f64; 4];
    let space = Space::new(View::Orbit(camera), Rect::new(0.0, 0.0, w, h));
    for turn in 0..36 {
        let space = space.turned(camera.azimuth + f64::from(turn) * 10.0);
        for word in words(&space, ticks, labels, size) {
            let b = word.bounds(size);
            for (m, over) in most
                .iter_mut()
                .zip([-b.x, -b.y, b.right() - w, b.bottom() - h])
            {
                *m = m.max(over);
            }
        }
    }
    most
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::{self, Weight};

    #[test]
    fn numbers_never_touch_and_most_are_there() {
        let line = |words: &str| text::line(words, 13.0, Weight::Regular);
        let ticks = [0, 1, 2].map(|_| {
            (0..5)
                .map(|i| Tick {
                    value: f64::from(i),
                    unit: f64::from(i) / 4.0,
                    line: line(&format!("-{i}.25")),
                    under: Vec::new(),
                })
                .collect::<Vec<_>>()
        });
        let rect = Rect::new(0.0, 0.0, 400.0, 300.0);
        for azimuth in (0..360).step_by(5) {
            for elevation in [-45, 10, 30, 60] {
                let camera = Camera {
                    azimuth: azimuth.into(),
                    elevation: elevation.into(),
                    ..Camera::default()
                };
                let space = Space::new(View::Orbit(camera), rect);
                let words = words(&space, &ticks, &[None, None, None], 13.0);
                for (i, a) in words.iter().enumerate() {
                    for b in &words[..i] {
                        let (p, q) = (a.middle, b.middle);
                        let apart = (p.x - q.x).abs() > (a.line.width + b.line.width) / 2.0
                            || (p.y - q.y).abs() > CAP * 13.0;
                        assert!(
                            apart,
                            "{} on {} from {azimuth}, {elevation}",
                            a.line.text, b.line.text
                        );
                    }
                }
                assert!(
                    words.len() >= 6,
                    "{} from {azimuth}, {elevation}",
                    words.len()
                );
            }
        }
    }
}
