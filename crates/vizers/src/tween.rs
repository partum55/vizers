//! What is between two states of a figure.

use crate::artists::{Artist, Bars, Line, Scatter, pick};
use crate::axes::Axes;
use crate::color::{Color, Paint};
use crate::figure::Figure;
use crate::scale::Scale;
use crate::space::{Camera, View};
use crate::style::Style;

/// From `a` at 0 to `b` at 1.
pub(crate) fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// Numbers that go over into as many others. One that is missing on one side is there at once.
pub(crate) fn mix_all(a: &[f64], b: &[f64], t: f64) -> Vec<f64> {
    let one = |(&a, &b): (&f64, &f64)| match (a.is_finite(), b.is_finite()) {
        (true, true) => mix(a, b, t),
        (false, _) => b,
        (true, false) => a,
    };
    a.iter().zip(b).map(one).collect()
}

/// Two rows of points made equally long: the shorter one gets its last point again, so that new points come out of the end.
fn level(a: &[f64], b: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let n = a.len().max(b.len());
    let longer = |v: &[f64], other: &[f64]| {
        let last = v.last().or(other.first()).copied().unwrap_or(0.0);
        let mut v = v.to_vec();
        v.resize(n, last);
        v
    };
    (longer(a, b), longer(b, a))
}

fn mix_color(a: Color, b: Color, t: f64) -> Color {
    let part = |a: u8, b: u8| mix(f64::from(a), f64::from(b), t).round() as u8;
    Color {
        r: part(a.r, b.r),
        g: part(a.g, b.g),
        b: part(a.b, b.b),
        a: part(a.a, b.a),
    }
}

/// A colour on its way. What is the same on both sides stays what it is, such as a place in the style's cycle.
fn mix_paint(
    a: Option<Paint>,
    b: Option<Paint>,
    t: f64,
    real: impl Fn(Option<Paint>) -> Color,
) -> Option<Paint> {
    if a == b {
        return a;
    }
    Some(Paint::Fixed(mix_color(real(a), real(b), t)))
}

/// One colour for each of `n` marks, or what they have if that does not change.
fn mix_paints(
    a: &[Paint],
    b: &[Paint],
    n: usize,
    t: f64,
    real: impl Fn(Option<Paint>) -> Color,
) -> Vec<Paint> {
    if a == b {
        return a.to_vec();
    }
    let at = |v: &[Paint], i: usize| pick(v, i).or(v.last().copied());
    (0..n)
        .filter_map(|i| mix_paint(at(a, i), at(b, i), t, &real))
        .collect()
}

fn mix_size(a: Option<f64>, b: Option<f64>, t: f64, default: f64) -> Option<f64> {
    (a != b)
        .then(|| mix(a.unwrap_or(default), b.unwrap_or(default), t))
        .or(a)
}

fn mix_heights(a: Option<&Vec<f64>>, b: Option<&Vec<f64>>, t: f64) -> Option<Vec<f64>> {
    match (a, b) {
        (Some(a), Some(b)) => {
            let (a, b) = level(a, b);
            Some(mix_all(&a, &b, t))
        }
        _ => b.cloned(),
    }
}

/// What can't be half of each is that of the nearer side.
fn near<'a, T>(a: &'a T, b: &'a T, t: f64) -> &'a T {
    if t < 0.5 { a } else { b }
}

pub(crate) fn lines(a: &Line, b: &Line, t: f64, style: &Style) -> Line {
    let real = |p: Option<Paint>| match p {
        Some(Paint::Fixed(c)) => c,
        Some(Paint::Cycle(i)) => style.look(i).color,
        None => style.look(a.common.series).color,
    };
    let ((ax, bx), (ay, by)) = (level(&a.x, &b.x), level(&a.y, &b.y));
    let mut line = near(a, b, t).clone();
    line.x = mix_all(&ax, &bx, t);
    line.y = mix_all(&ay, &by, t);
    line.z = mix_heights(a.z.as_ref(), b.z.as_ref(), t).filter(|z| z.len() == line.x.len());
    line.color = mix_paint(a.color, b.color, t, real);
    line.width = mix_size(a.width, b.width, t, style.line_width);
    line.marker_size = mix_size(a.marker_size, b.marker_size, t, style.marker_size);
    line.common.alpha = mix(a.common.alpha, b.common.alpha, t);
    line
}

/// One value for each of `n` marks. Those that are only on the other side have `missing`.
fn each(values: &[f64], count: usize, n: usize, default: f64, missing: f64) -> Vec<f64> {
    let one = |i: usize| match i < count {
        true => pick(values, i).unwrap_or(default),
        false => missing,
    };
    (0..n).map(one).collect()
}

/// Bars that are only on one side grow from nothing, or go down to it, where they stand.
pub(crate) fn bars(a: &Bars, b: &Bars, t: f64, style: &Style) -> Bars {
    let real = |p: Option<Paint>| match p {
        Some(Paint::Fixed(c)) => c,
        Some(Paint::Cycle(i)) => style.look(i).area,
        None => style.look(a.common.series).area,
    };
    let (na, nb) = (a.x.len(), b.x.len());
    let n = na.max(nb);
    let stays = |own: &[f64], other: &[f64]| -> Vec<f64> {
        (0..n)
            .filter_map(|i| own.get(i).or(other.get(i)).copied())
            .collect()
    };
    let mut bars = near(a, b, t).clone();
    bars.x = mix_all(&stays(&a.x, &b.x), &stays(&b.x, &a.x), t);
    let high = |v: &Bars| each(&v.height, v.x.len(), n, 0.0, 0.0);
    bars.height = mix_all(&high(a), &high(b), t);
    if a.bottom != b.bottom || na != nb && a.bottom.len() > 1 {
        let of = |v: &Bars, o: &Bars| -> Vec<f64> {
            let (v, o) = ((&v.bottom, v.x.len()), &o.bottom);
            (0..n)
                .map(|i| {
                    let own = if i < v.1 { pick(v.0, i) } else { pick(o, i) };
                    own.unwrap_or(0.0)
                })
                .collect()
        };
        bars.bottom = mix_all(&of(a, b), &of(b, a), t);
    }
    if a.width != b.width || na != nb && a.width.len() > 1 {
        let of = |v: &Bars, o: &Bars| -> Vec<f64> {
            (0..n)
                .map(|i| {
                    let own = if i < v.x.len() { &v.width } else { &o.width };
                    pick(own, i).unwrap_or(style.bar_width * v.step(&Scale::Linear))
                })
                .collect()
        };
        bars.width = mix_all(&of(a, b), &of(b, a), t);
    }
    bars.colors = mix_paints(&a.colors, &b.colors, n, t, real);
    bars.common.alpha = mix(a.common.alpha, b.common.alpha, t);
    bars
}

/// Points that are only on one side grow from nothing where they are, or shrink to it.
pub(crate) fn points(a: &Scatter, b: &Scatter, t: f64, style: &Style) -> Scatter {
    let real = |p: Option<Paint>| match p {
        Some(Paint::Fixed(c)) => c,
        Some(Paint::Cycle(i)) => style.look(i).color,
        None => style.look(a.common.series).color,
    };
    let (na, nb) = (a.x.len(), b.x.len());
    let n = na.max(nb);
    let stays = |own: &[f64], other: &[f64]| -> Vec<f64> {
        (0..n)
            .filter_map(|i| own.get(i).or(other.get(i)).copied())
            .collect()
    };
    let mixed = |a: &[f64], b: &[f64]| mix_all(&stays(a, b), &stays(b, a), t);
    let mut points = near(a, b, t).clone();
    points.x = mixed(&a.x, &b.x);
    points.y = mixed(&a.y, &b.y);
    points.z = match (&a.z, &b.z) {
        (Some(a), Some(b)) => Some(mixed(a, b)),
        _ => None,
    };
    if na != nb || a.sizes != b.sizes {
        let of = |v: &Scatter| each(&v.sizes, v.x.len(), n, style.marker_size, 0.0);
        points.sizes = mix_all(&of(a), &of(b), t);
    }
    points.colors = mix_paints(&a.colors, &b.colors, n, t, real);
    if let (Some(x), Some(y)) = (a.numbers(), b.numbers()) {
        // As many as there are points now, so that it can't fail.
        let _ = points.set_numbers(mixed(x, y));
    }
    points.edge = match (a.edge, b.edge) {
        (Some(a), Some(b)) => Some(mix_color(a, b, t)),
        _ => points.edge,
    };
    points.edge_width = mix_size(a.edge_width, b.edge_width, t, 1.2);
    points.common.alpha = mix(a.common.alpha, b.common.alpha, t);
    points
}

fn views(a: View, b: View, t: f64) -> View {
    match (a, b) {
        (View::Orbit(a), View::Orbit(b)) => View::Orbit(Camera {
            azimuth: mix(a.azimuth, b.azimuth, t),
            elevation: mix(a.elevation, b.elevation, t),
            sides: [0, 1, 2].map(|i| mix(a.sides[i], b.sides[i], t)),
            distance: if a.distance == b.distance {
                a.distance
            } else {
                mix(a.distance, b.distance, t)
            },
            roll: mix(a.roll, b.roll, t),
            zoom: mix(a.zoom, b.zoom, t),
        }),
        _ => *near(&a, &b, t),
    }
}

/// The way from one figure to another: what is the same artist in both moves, and what is not fades.
pub(crate) struct Passage<'a> {
    from: &'a Figure,
    to: &'a Figure,
    /// For each chart, the artists by their number that do not change at all.
    same: Vec<Vec<bool>>,
}

impl<'a> Passage<'a> {
    pub fn new(from: &'a Figure, to: &'a Figure) -> Self {
        // Every artist can be written out, and numbers are written exactly. That is slower than comparing them, but it asks
        // nothing of those who write artists, and it is done once for a whole passage.
        let same = |(a, b): (&Axes, &Axes)| {
            let pairs = a.artists.iter().zip(&b.artists);
            pairs
                .map(|(a, b)| format!("{a:?}") == format!("{b:?}"))
                .collect()
        };
        let charts = from.axes.iter().zip(&to.axes);
        Self {
            from,
            to,
            same: charts.map(same).collect(),
        }
    }

    /// The figure at `t`, from 0 to 1.
    pub fn at(&self, t: f64, style: &Style) -> Figure {
        if t <= 0.0 || t >= 1.0 {
            return if t <= 0.0 { self.from } else { self.to }.clone();
        }
        let mut figure = near(self.from, self.to, t).clone();
        for (i, ax) in figure.axes.iter_mut().enumerate() {
            let (Some(a), Some(b)) = (self.from.axes.get(i), self.to.axes.get(i)) else {
                continue;
            };
            ax.view = views(a.view, b.view, t);
            for (own, a, b) in [
                (&mut ax.x, &a.x, &b.x),
                (&mut ax.y, &a.y, &b.y),
                (&mut ax.z, &a.z, &b.z),
            ] {
                // While there are more names on one side, the axis has room for all.
                let more = if a.names.len() > b.names.len() { a } else { b };
                own.names.clone_from(&more.names);
            }
            ax.artists = self.artists(i, a, b, t, style);
        }
        figure
    }

    fn artists(&self, i: usize, a: &Axes, b: &Axes, t: f64, style: &Style) -> Vec<Box<dyn Artist>> {
        let faded = |artist: &dyn Artist, part: f64| {
            let mut artist = artist.boxed();
            artist.common_mut().alpha *= part;
            artist
        };
        let mut all = Vec::new();
        for k in 0..a.artists.len().max(b.artists.len()) {
            match (a.artists.get(k), b.artists.get(k)) {
                (Some(a), Some(b)) => {
                    let (sa, sb) = (a.common().visible, b.common().visible);
                    all.push(if self.same[i].get(k) == Some(&true) || !sa && !sb {
                        b.clone()
                    } else if !sa {
                        faded(&**b, t)
                    } else if !sb {
                        faded(&**a, 1.0 - t)
                    } else if let Some(between) = a.between(&**b, t, style) {
                        between
                    } else if t < 0.5 {
                        faded(&**a, 1.0 - 2.0 * t)
                    } else {
                        faded(&**b, 2.0 * t - 1.0)
                    });
                }
                (Some(a), None) => all.push(faded(&**a, 1.0 - t)),
                (None, Some(b)) => all.push(faded(&**b, t)),
                (None, None) => {}
            }
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chart(f: impl Fn(&mut Axes)) -> Figure {
        let mut figure = Figure::subplots(1, 1);
        f(figure.ax(0));
        figure
    }

    fn at(a: &Figure, b: &Figure, t: f64) -> Axes {
        Passage::new(a, b).at(t, &Style::simple()).axes.remove(0)
    }

    #[test]
    fn the_ends_are_the_states_themselves() {
        let a = chart(|ax| {
            ax.bar(["a", "b"], [1, 2]).unwrap();
        });
        let b = chart(|ax| {
            ax.bar(["a", "b", "c"], [3, 1, 5]).unwrap();
        });
        let way = Passage::new(&a, &b);
        let simple = Style::simple();
        assert_eq!(format!("{:?}", way.at(0.0, &simple)), format!("{a:?}"));
        assert_eq!(format!("{:?}", way.at(1.0, &simple)), format!("{b:?}"));
    }

    #[test]
    fn bars_go_to_their_new_heights_and_new_ones_grow() {
        let a = chart(|ax| {
            ax.bar(["a", "b"], [1, 2]).unwrap();
        });
        let b = chart(|ax| {
            ax.bar(["a", "b", "c"], [3, 1, 5]).unwrap();
        });
        let mut half = at(&a, &b, 0.5);
        assert_eq!(half.x.names, ["a", "b", "c"]);
        let bars: &mut Bars = half.artist(0).unwrap();
        assert_eq!(bars.x, [0.0, 1.0, 2.0]);
        assert_eq!(bars.height, [2.0, 1.5, 2.5]);
        let mut back = at(&b, &a, 0.75);
        assert_eq!(back.artist::<Bars>(0).unwrap().height[2], 1.25);
    }

    #[test]
    fn lines_grow_at_the_end_and_gaps_stay_gaps() {
        let a = chart(|ax| {
            ax.plot([0.0, 1.0], [0.0, f64::NAN]).unwrap();
        });
        let b = chart(|ax| {
            ax.plot([0.0, 1.0, 2.0], [4.0, f64::NAN, 8.0]).unwrap();
        });
        let mut half = at(&a, &b, 0.5);
        let line: &mut Line = half.artist(0).unwrap();
        assert_eq!(line.x, [0.0, 1.0, 1.5]);
        assert_eq!((line.y[0], line.y[2]), (2.0, 8.0));
        assert!(line.y[1].is_nan());
    }

    #[test]
    fn colours_mix_only_where_they_change() {
        let a = chart(|ax| {
            ax.bar([0, 1], [1, 1]).unwrap();
        });
        let b = chart(|ax| {
            ax.bar([0, 1], [1, 1])
                .unwrap()
                .colors(vec![Paint::Cycle(0), Paint::Fixed(Color::hex(0))])
                .unwrap();
        });
        let mut half = at(&a, &b, 0.5);
        let bars: &mut Bars = half.artist(0).unwrap();
        let blue = Style::simple().look(0).area;
        assert_eq!(bars.colors[0], Paint::Fixed(blue));
        assert_eq!(bars.colors[1], Paint::Fixed(Color::hex(0x153c6b)));
        assert!(at(&a, &a, 0.5).artist::<Bars>(0).unwrap().colors.is_empty());
    }

    #[test]
    fn what_has_no_way_fades() {
        let a = chart(|ax| {
            ax.plot([0, 1], [0, 1]).unwrap();
        });
        let b = chart(|ax| {
            ax.bar([0, 1], [0, 1]).unwrap();
            ax.scatter([0], [0]).unwrap();
        });
        let quarter = at(&a, &b, 0.25);
        assert!(quarter.artists[0].get::<Line>().is_some());
        assert_eq!(quarter.artists[0].common().alpha, 0.5);
        assert_eq!(quarter.artists[1].common().alpha, 0.25);
        assert!(at(&a, &b, 0.75).artists[0].get::<Bars>().is_some());
    }
}
