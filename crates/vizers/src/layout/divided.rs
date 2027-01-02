//! Where the rows and columns of a [`Divider`] are, and charts that are anchored to others.

use super::draw::seat;
use super::limits::Limits;
use super::measure::{Measure, Page, page_rect, shape};
use crate::axes::{Axes, Site};
use crate::divider::{Anchored, Divided, Divider, Reach, Scaling, Track, TrackUnit, part};
use crate::figure::Figure;
use crate::geom::Rect;
use crate::space::View;
use crate::transform::Stage;

/// A length as it is added up: so many shares, and so many points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Amount {
    shares: f64,
    points: f64,
}

impl Amount {
    fn at(self, share: f64) -> f64 {
        (self.shares * share + self.points).max(0.0)
    }

    fn plus(self, other: Self) -> Self {
        Self {
            shares: self.shares + other.shares,
            points: self.points + other.points,
        }
    }
}

/// How long an axis of a chart is, in units of its scale.
fn long(limits: &Limits, axis: usize) -> f64 {
    let (lo, hi) = limits.ends[axis];
    let scale = limits.scale(axis);
    (scale.forward(hi) - scale.forward(lo)).abs()
}

/// The lines between the columns, from the left, and between the rows, from below, on the page.
#[derive(Clone, Debug, PartialEq)]
pub struct Lines {
    x: Vec<f64>,
    y: Vec<f64>,
}

impl Lines {
    fn rect(&self, (a, b): (usize, usize), (c, d): (usize, usize)) -> Rect {
        let (left, right) = (self.x[a], self.x[b]);
        let (bottom, top) = (self.y[c], self.y[d]);
        Rect::new(left, top, (right - left).max(1.0), (bottom - top).max(1.0))
    }
}

/// A divider of a figure, for the time that its lines are looked for.
pub struct Solver<'a> {
    pub figure: &'a Figure,
    pub limits: &'a [Limits],
    /// What is written around the charts, once that is known.
    pub measures: &'a [Measure],
    pub number: usize,
}

/// The charts of a figure that are in a divider, without those that lie over them.
pub fn members(figure: &Figure, divider: usize) -> impl Iterator<Item = (usize, &Axes, Divided)> {
    let charts = figure.axes.iter().enumerate();
    charts.filter_map(move |(i, ax)| match ax.place {
        Site::Divided(at) if at.divider == divider && ax.over.is_none() => Some((i, ax, at)),
        _ => None,
    })
}

impl Solver<'_> {
    fn divider(&self) -> &Divider {
        &self.figure.dividers[self.number]
    }

    /// What is written beside a chart, and does not fit into the room that it has itself.
    fn words(&self, chart: usize) -> [f64; 4] {
        let hidden = self.figure.axes.get(chart).is_none_or(|ax| ax.hidden);
        match self.measures.get(chart).filter(|_| !hidden) {
            Some(m) => m.around(),
            None => [0.0; 4],
        }
    }

    fn amount(&self, track: &Track) -> Amount {
        let points = |points: f64| Amount {
            shares: 0.0,
            points,
        };
        match track {
            Track::Inches(inches) => points(72.0 * inches),
            Track::Share(shares) => Amount {
                shares: *shares,
                points: 0.0,
            },
            Track::Axis { of, axis, unit } => {
                let Some(limits) = self.limits.get(*of) else {
                    return Amount::default();
                };
                let aspect = |i: usize| {
                    let ax = self.figure.axes.get(i);
                    ax.and_then(|ax| ax.aspect).unwrap_or(1.0)
                };
                let unit = match (unit, axis) {
                    (TrackUnit::Times(times), _) => *times,
                    (TrackUnit::Aspect(beside), 0) => aspect(*beside) / aspect(*of),
                    (TrackUnit::Aspect(_), _) => aspect(*of),
                };
                Amount {
                    shares: long(limits, *axis) * unit,
                    points: 0.0,
                }
            }
            Track::Part(part, of) => {
                let whole = self.amount(of);
                Amount {
                    shares: part * whole.shares,
                    points: part * whole.points,
                }
            }
            Track::Sum(all) => {
                let all = all.iter().map(|t| self.amount(t));
                all.fold(Amount::default(), Amount::plus)
            }
            Track::Words { of, side } => {
                let all = of.iter().map(|i| self.words(*i)[side.index()]);
                points(all.fold(0.0, f64::max))
            }
        }
    }

    /// The lines within `room`. What is written between two charts has its place there, even if the distance that was asked for is
    /// less, and distances that were asked to be alike stay so.
    pub fn lines(&self, room: Rect) -> Lines {
        let own = self.divider();
        let of = |tracks: &[Track]| tracks.iter().map(|t| self.amount(t)).collect::<Vec<_>>();
        let (mut columns, mut rows) = (of(&own.columns), of(&own.rows));
        let lines = self.within(&columns, &rows, room);
        if self.measures.is_empty() {
            return lines;
        }
        let more = [
            self.missing(0, &own.columns, &lines.x),
            self.missing(1, &own.rows, &lines.y),
        ];
        if more.iter().flatten().all(|m| *m <= 0.0) {
            return lines;
        }
        for (tracks, more) in [&mut columns, &mut rows].into_iter().zip(more) {
            for (track, more) in tracks.iter_mut().zip(more) {
                track.points += more;
            }
        }
        self.within(&columns, &rows, room)
    }

    /// How much longer each empty row or column has to be for what is written in it.
    fn missing(&self, axis: usize, tracks: &[Track], lines: &[f64]) -> Vec<f64> {
        let own = self.divider();
        let mut more = vec![0.0_f64; tracks.len()];
        // Across, the words at the right of one chart meet those at the left of the next. Up, those above it the ones below.
        let sides = [[2, 0], [1, 3]][axis];
        let charts: Vec<_> = members(self.figure, self.number)
            .map(|(i, _, at)| {
                let spans = [own.span(0, at.columns), own.span(1, at.rows)];
                let mut words = self.words(i);
                // Numbers of a colour bar that go a little beyond its ends have room there.
                let bar = self.figure.bars.iter().find(|b| b.place.is_inside(i));
                if bar.is_some_and(|b| b.bar.side.is_upright() == (axis == 1)) {
                    sides.iter().for_each(|s| words[*s] = 0.0);
                }
                (spans, words)
            })
            .collect();
        let empty = |i: usize| !charts.iter().any(|(s, _)| s[axis].0 <= i && i < s[axis].1);
        for (a, words) in &charts {
            for (b, next) in &charts {
                let (from, to) = (a[axis].1, b[axis].0);
                let beside = a[1 - axis].0 < b[1 - axis].1 && b[1 - axis].0 < a[1 - axis].1;
                if from >= to || !beside || !(from..to).all(empty) {
                    continue;
                }
                let (one, other) = (words[sides[0]].max(0.0), next[sides[1]].max(0.0));
                // Words of both need some room between them too.
                let apart = if one > 0.0 && other > 0.0 { 4.0 } else { 0.0 };
                let needed = one + other + apart;
                let missing = needed - (lines[to] - lines[from]).abs();
                if missing > 0.0 {
                    // The nearest to the next chart is the one that they are apart by.
                    more[to - 1] = more[to - 1].max(missing);
                }
            }
        }
        for i in 0..tracks.len() {
            let alike = (0..tracks.len()).filter(|k| tracks[*k] == tracks[i] && empty(*k));
            if empty(i) {
                more[i] = alike.map(|k| more[k]).fold(more[i], f64::max);
            }
        }
        more
    }

    fn within(&self, columns: &[Amount], rows: &[Amount], room: Rect) -> Lines {
        let own = self.divider();
        let sum = |all: &[Amount]| all.iter().copied().fold(Amount::default(), Amount::plus);
        let share = |all: &[Amount], length: f64| {
            let all = sum(all);
            if all.shares > 0.0 {
                ((length - all.points) / all.shares).max(0.0)
            } else {
                0.0
            }
        };
        let along = |all: &[Amount], share: &dyn Fn(usize) -> f64| {
            let mut at = vec![0.0];
            for (i, amount) in all.iter().enumerate() {
                at.push(at[i] + amount.at(share(i)));
            }
            at
        };
        let even = match own.scaling {
            Scaling::Like(i) => {
                let ax = self.figure.axes.get(i);
                ax.is_some_and(|ax| ax.view != View::Flat || ax.aspect.is_some())
            }
            scaling => scaling == Scaling::Even,
        };
        let (x, y) = match own.scaling {
            Scaling::EqualHeights => {
                let (shares, high) = alike(columns, rows, room.w, room.h);
                (along(columns, &|i| shares[i]), vec![0.0, high])
            }
            Scaling::EqualWidths => {
                let (shares, wide) = alike(rows, columns, room.h, room.w);
                (vec![0.0, wide], along(rows, &|i| shares[i]))
            }
            _ => {
                let (mut across, mut up) = (share(columns, room.w), share(rows, room.h));
                if even {
                    (across, up) = (across.min(up), across.min(up));
                }
                (along(columns, &|_| across), along(rows, &|_| up))
            }
        };
        let (wide, high) = (x[x.len() - 1], y[y.len() - 1]);
        let left = room.x + own.anchor[0] * (room.w - wide);
        let bottom = room.y + high + own.anchor[1] * (room.h - high);
        Lines {
            x: x.into_iter().map(|x| left + x).collect(),
            y: y.into_iter().map(|y| bottom - y).collect(),
        }
    }

    /// The charts of this divider, each with its place.
    pub fn charts(&self, lines: &Lines) -> Vec<(usize, Rect)> {
        let own = self.divider();
        let (last_x, last_y) = (lines.x.len() - 1, lines.y.len() - 1);
        members(self.figure, self.number)
            .map(|(i, _, at)| {
                let (mut across, mut up) = (own.span(0, at.columns), own.span(1, at.rows));
                match own.scaling {
                    Scaling::EqualHeights => up = (0, last_y),
                    Scaling::EqualWidths => across = (0, last_x),
                    _ => {}
                }
                (i, lines.rect(across, up))
            })
            .collect()
    }

    /// The room that is needed left, above, right and below of `room` for what is written around the charts.
    pub fn margin(&self, room: Rect) -> [f64; 4] {
        let lines = self.lines(room);
        let mut margin = [0.0_f64; 4];
        for (i, rect) in self.charts(&lines) {
            let words = self.words(i);
            let free = [
                rect.x - room.x,
                rect.y - room.y,
                room.right() - rect.right(),
                room.bottom() - rect.bottom(),
            ];
            for side in 0..4 {
                margin[side] = margin[side].max(words[side] - free[side]);
            }
        }
        margin
    }
}

/// How long the shares of things are that stand beside each other and are equally high, and how high that is. `along` is how long
/// each of them is and `across` how high, in shares of its own.
fn alike(along: &[Amount], across: &[Amount], length: f64, most: f64) -> (Vec<f64>, f64) {
    let pairs = || along.iter().zip(across).filter(|(_, c)| c.shares > 0.0);
    // At the height h a share is (h - points) / shares long.
    let grows: f64 = pairs().map(|(a, c)| a.shares / c.shares).sum();
    let fixed: f64 = pairs().map(|(a, c)| -c.points * a.shares / c.shares).sum();
    let points: f64 = along.iter().map(|a| a.points).sum();
    let high = if grows > 0.0 {
        ((length - points - fixed) / grows).clamp(1.0, most.max(1.0))
    } else {
        most
    };
    let share = |i: usize| match across.get(i) {
        Some(c) if c.shares > 0.0 => ((high - c.points) / c.shares).max(0.0),
        _ => 0.0,
    };
    ((0..along.len()).map(share).collect(), high)
}

/// Where a chart is that is anchored to another one, where the charts before it have their places.
pub fn anchored(at: &Anchored, i: usize, (figure, limits): Page, rects: &[Rect]) -> Rect {
    let over = rects.get(at.of).copied().unwrap_or_default();
    let seats = limits.iter().enumerate().map(|(k, limits)| {
        // Those that have no place yet are as good as the page.
        let rect = rects.get(k).copied().unwrap_or(page_rect(figure));
        seat(&figure.axes[k], limits, rect)
    });
    let stage = Stage {
        page: page_rect(figure),
        dpi: figure.dpi,
        charts: seats.collect(),
        bends: figure.axes.iter().map(Axes::bend).collect(),
        panels: Vec::new(),
        only: None,
    };
    let route = stage.route_to_page(&at.by, Some(at.of), &|_, _| None);
    let [(left, right), (low, high)] = at.within;
    let corners = [[left, low], [right, high]].map(|p| route.apply(p));
    let boxed = [0, 1].map(|axis| {
        let (a, b) = (corners[0][axis], corners[1][axis]);
        (a.min(b), (b - a).abs())
    });
    let size = [0, 1].map(|axis| match at.size[axis] {
        Reach::Inches(inches) => 72.0 * inches,
        Reach::Part(part) => part * boxed[axis].1,
        Reach::Zoom(times) => {
            let whole = [over.w, over.h][axis];
            times * whole * long(&limits[i], axis) / long(&limits[at.of], axis)
        }
    });
    let corner = [part(at.corner.0), part(at.corner.1)];
    let begin = [0, 1].map(|axis| {
        let (from, room) = boxed[axis];
        // The distance to the edge at both ends, and none in the middle.
        from + at.pad * (1.0 - 2.0 * corner[axis]) + corner[axis] * (room - size[axis])
    });
    Rect::new(begin[0], begin[1], size[0].max(1.0), size[1].max(1.0))
}

/// Makes room around charts for those that stand beside them and are anchored there.
pub fn make_room(pages: &[Page], rects: &[Vec<Rect>], measures: &mut [Vec<Measure>]) {
    let most = pages.iter().map(|p| p.0.axes.len()).max().unwrap_or(0);
    let mut needed = vec![[0.0_f64; 4]; most];
    for (&(figure, limits), (rects, measures)) in pages.iter().zip(rects.iter().zip(&*measures)) {
        for (i, ax) in figure.axes.iter().enumerate() {
            // Only what goes with the chart stands beside it wherever it is.
            let (at, of) = match &ax.place {
                Site::Anchored(at) if at.by.is_at_chart(at.of) => (at, at.of),
                _ => continue,
            };
            if ax.hidden || ax.over.is_some() || of >= i {
                continue;
            }
            let (w, h) = shape(&rects[of], &figure.axes[of], &limits[of]);
            let over = Rect::new(0.0, 0.0, w, h);
            let rect = anchored(at, i, (figure, limits), &vec![over; of + 1]);
            let words = measures[i].margin;
            let beyond = [-rect.x, -rect.y, rect.right() - w, rect.bottom() - h];
            for side in 0..4 {
                if beyond[side] > 0.5 {
                    needed[of][side] = needed[of][side].max(beyond[side] + words[side]);
                }
            }
        }
    }
    for measures in measures {
        for (m, needed) in measures.iter_mut().zip(&needed) {
            m.beside = *needed;
        }
    }
}
