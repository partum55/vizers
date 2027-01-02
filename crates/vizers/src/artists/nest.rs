//! Boxes with other artists in them: in rows and columns, in a frame, at a corner of the chart or beside a point with an arrow.

use super::text::{self, Spot, Text};
use super::{Artist, Common, Panel, Scope, common_setters};
use crate::arrow::Arrow;
use crate::axes::{Align, Axes, Corner};
use crate::effects;
use crate::geom::{Point, Rect};
use crate::layout::{Chart, Extent, Limits, Marks};
use crate::scene::{Clip, Shape};
use crate::style::Style;
use crate::transform::Transform;

/// What is in a box. Artists are named by their numbers in the chart; they are [hosted](Common::hosted), so that only the box
/// draws them. All lengths are in points.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    /// An empty sheet of this size, on which artists are drawn from its left lower corner.
    Sheet {
        size: [f64; 2],
        /// How far it goes left of that corner and below it.
        before: [f64; 2],
        /// Whether what goes beyond it is cut off.
        cut: bool,
        artists: Vec<usize>,
    },
    /// Artists in the numbers of a transform. The box goes around them.
    Through { way: Transform, artists: Vec<usize> },
    /// Words.
    Words(usize),
    /// Things side by side, or one under the other.
    Pack(Pack),
    /// One thing with room around it, and a frame if there is one.
    Padded {
        item: Box<Item>,
        pad: f64,
        frame: Option<Panel>,
    },
}

/// A row or a column of things.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pack {
    pub items: Vec<Item>,
    /// A column in place of a row.
    pub down: bool,
    /// Around all of them, and between two.
    pub pad: f64,
    pub apart: f64,
    /// Where they stand across the row; `None` is the line that letters stand on, or their own zero in a column.
    pub align: Option<Align>,
    pub spread: Along,
    /// How wide and how high all of it is, where that is not as it comes.
    pub size: [Option<f64>; 2],
}

/// How things share the length of a row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Along {
    /// One after the other.
    #[default]
    Packed,
    /// The first and the last are at its ends.
    Spread,
    /// All get as much as the largest.
    Equal,
}

/// Where the box is.
#[derive(Clone, Debug, PartialEq)]
pub enum Seat {
    /// In a corner of the chart or of another box, this many points from its sides.
    Corner {
        corner: Corner,
        /// From parts of another box to where it is, in place of the chart.
        within: Option<Transform>,
        border: f64,
    },
    /// At a place, and with an arrow from there to what it is about.
    At {
        at: Box<Spot>,
        /// Which part of the box is at the place, from its left lower corner.
        part: [f64; 2],
        about: Option<Box<Spot>>,
        arrow: Option<Box<Arrow>>,
    },
}

/// A box with artists in it.
#[derive(Clone, Debug)]
pub struct Nest {
    pub content: Item,
    pub seat: Seat,
    /// Between the content and the frame, in points.
    pub pad: f64,
    pub frame: Option<Panel>,
    /// The size of letters that its frame and its arrow go by. `None` is that of the style.
    pub size: Option<f64>,
    /// Whether it is left out where what it is about is not in the chart.
    pub only_inside: bool,
    pub common: Common,
}

common_setters!(Nest);

/// How far something goes from its own zero: `x` to the right and `y` up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Reach {
    x: [f64; 2],
    y: [f64; 2],
}

impl Reach {
    fn padded(self, pad: f64) -> Self {
        Self {
            x: [self.x[0] - pad, self.x[1] + pad],
            y: [self.y[0] - pad, self.y[1] + pad],
        }
    }

    /// On a page whose `y` goes down.
    fn rect(self) -> Rect {
        Rect::new(
            self.x[0],
            -self.y[1],
            self.x[1] - self.x[0],
            self.y[1] - self.y[0],
        )
    }
}

/// How far a thing goes, and its shapes about its zero.
type Made = (Reach, Vec<Shape>);

fn shifted(shapes: Vec<Shape>, x: f64, y: f64) -> impl Iterator<Item = Shape> {
    shapes.into_iter().map(move |s| s.shifted(x, y))
}

/// Where spans of `y` stand so that they line up, and the span of all of them.
fn lined_up(spans: &[[f64; 2]], size: Option<f64>, align: Option<Align>) -> ([f64; 2], Vec<f64>) {
    let long = |s: &[f64; 2]| s[1] - s[0];
    let least = spans.iter().map(|s| s[0]).fold(f64::INFINITY, f64::min);
    let most = spans.iter().map(|s| s[1]).fold(f64::NEG_INFINITY, f64::max);
    let size = size.unwrap_or_else(|| spans.iter().map(long).fold(0.0, f64::max));
    let to = |s: &[f64; 2]| match align {
        None => 0.0,
        Some(Align::Left) => -s[0],
        Some(Align::Center) => (size - long(s)) / 2.0 - s[0],
        Some(Align::Right) => size - s[1],
    };
    let whole = if align.is_none() {
        [least, most]
    } else {
        [0.0, size]
    };
    (whole, spans.iter().map(to).collect())
}

/// Where things of these lengths begin, and how long all of it is.
fn in_a_row(long: &[f64], size: Option<f64>, apart: f64, share: Along) -> (f64, Vec<f64>) {
    let n = long.len() as f64;
    let one_by_one = |apart: f64| -> (f64, Vec<f64>) {
        let mut at = 0.0;
        let begins = long.iter().map(|l| {
            let here = at;
            at += l + apart;
            here
        });
        let begins = begins.collect();
        (at - apart, begins)
    };
    match share {
        Along::Packed => {
            let (whole, begins) = one_by_one(apart);
            (size.unwrap_or(whole), begins)
        }
        Along::Spread => {
            let whole = size.unwrap_or_else(|| long.iter().sum::<f64>() + apart * (n - 1.0));
            let free = whole - long.iter().sum::<f64>();
            let apart = if n > 1.0 { free / (n - 1.0) } else { 0.0 };
            (whole, one_by_one(apart).1)
        }
        Along::Equal => {
            let most = long.iter().copied().fold(0.0, f64::max);
            let step = size.map_or(most + apart, |size| size / n);
            (
                size.unwrap_or(step * n),
                (0..long.len()).map(|i| step * i as f64).collect(),
            )
        }
    }
}

impl Item {
    fn make(&self, chart: &Chart) -> Made {
        match self {
            Self::Sheet {
                size,
                before,
                cut,
                artists,
            } => {
                let reach = Reach {
                    x: [-before[0], size[0] - before[0]],
                    y: [-before[1], size[1] - before[1]],
                };
                let mut shapes = chart.on_sheet(artists);
                if *cut {
                    let edge = Clip::Rect(reach.rect());
                    for shape in &mut shapes {
                        shape.clip = Some(match shape.clip.take() {
                            Some(own) => Clip::Both(Box::new(own), Box::new(edge.clone())),
                            None => edge.clone(),
                        });
                    }
                }
                (reach, shapes)
            }
            Self::Through { way, artists } => {
                let shapes = chart.on_sheet_through(way, artists);
                let all = shapes.iter().filter_map(Shape::bounds);
                let Some(r) = all.reduce(|a, b| a.union(&b)) else {
                    return Made::default();
                };
                let reach = Reach {
                    x: [0.0, r.w],
                    y: [0.0, r.h],
                };
                (reach, shifted(shapes, -r.x, -r.bottom()).collect())
            }
            Self::Words(i) => {
                let text = chart.ax.artists.get(*i).and_then(|a| a.get::<Text>());
                let Some(text) = text.filter(|t| t.common.visible) else {
                    return Made::default();
                };
                let set = text.set_alone(chart.style);
                let [wide, rise, fall] = set.reach(text, chart.style);
                let reach = Reach {
                    x: [0.0, wide],
                    y: [-fall, rise],
                };
                (reach, text.shapes(&set, chart.style))
            }
            Self::Pack(pack) => pack.make(chart),
            Self::Padded { item, pad, frame } => {
                let (reach, shapes) = item.make(chart);
                let reach = reach.padded(*pad);
                let mut out = Vec::new();
                if let Some(frame) = frame {
                    out.extend(framed(frame, reach, chart.style, 1.0, 1.0));
                }
                out.extend(shapes);
                (reach, out)
            }
        }
    }
}

/// Whether a point is in a chart, or on its edge.
fn is_inside(p: Point, r: Rect) -> bool {
    let near = 0.5;
    (r.x - near..=r.right() + near).contains(&p.x)
        && (r.y - near..=r.bottom() + near).contains(&p.y)
}

/// A frame around something, with its effects.
fn framed(frame: &Panel, reach: Reach, style: &Style, size: f64, alpha: f64) -> Vec<Shape> {
    let mut out = vec![frame.around(reach.rect(), size, alpha, style)];
    effects::over(&mut out, 0, &frame.effects);
    out
}

impl Pack {
    fn make(&self, chart: &Chart) -> Made {
        if self.items.is_empty() {
            return (Reach::default().padded(self.pad), Vec::new());
        }
        let made: Vec<Made> = self.items.iter().map(|item| item.make(chart)).collect();
        let spans = |f: fn(&Reach) -> [f64; 2]| made.iter().map(|m| f(&m.0)).collect::<Vec<_>>();
        let (across, along) = if self.down {
            (spans(|r| r.x), spans(|r| r.y))
        } else {
            (spans(|r| r.y), spans(|r| r.x))
        };
        let own = [usize::from(!self.down), usize::from(self.down)];
        let (wide, aside) = lined_up(&across, self.size[own[0]], self.align);
        let long: Vec<f64> = along.iter().map(|s| s[1] - s[0]).collect();
        let (whole, begins) = in_a_row(&long, self.size[own[1]], self.apart, self.spread);
        let mut out = Vec::new();
        let reach = if self.down {
            // The first is at the top, and its zero is that of the column.
            let first = along[0][1];
            for (i, (_, shapes)) in made.into_iter().enumerate() {
                let up = first - begins[i] - along[i][1];
                out.extend(shifted(shapes, aside[i], -up));
            }
            Reach {
                x: wide,
                y: [first - whole, first],
            }
        } else {
            let first = along[0][0];
            for (i, (_, shapes)) in made.into_iter().enumerate() {
                out.extend(shifted(shapes, first + begins[i] - along[i][0], -aside[i]));
            }
            Reach {
                x: [first, first + whole],
                y: wide,
            }
        };
        (reach.padded(self.pad), out)
    }
}

impl Nest {
    pub fn new(content: Item, seat: Seat) -> Self {
        Self {
            content,
            seat,
            pad: 4.0,
            frame: Some(Panel::default()),
            size: None,
            only_inside: false,
            common: Common::plain(5.0),
        }
    }

    /// How it looks about its zero, and where that is on the page.
    fn set(&self, chart: &Chart) -> Option<(Reach, Vec<Shape>, Point, Option<Point>)> {
        let (reach, shapes) = self.content.make(chart);
        let reach = reach.padded(self.pad);
        let r = reach.rect();
        let (at, about) = match &self.seat {
            Seat::Corner {
                corner,
                within,
                border,
            } => {
                let outer = match within {
                    Some(of) => chart.rect_of(of)?,
                    None => chart.rect,
                };
                let part = |a: Align| match a {
                    Align::Left => 0.0,
                    Align::Center => 0.5,
                    Align::Right => 1.0,
                };
                let (across, down) = (part(corner.0), part(corner.1));
                let free = (outer.w - r.w - 2.0 * border, outer.h - r.h - 2.0 * border);
                let left = outer.x + border + across * free.0;
                let top = outer.y + border + down * free.1;
                (Point::new(left - r.x, top - r.y), None)
            }
            Seat::At {
                at, part, about, ..
            } => {
                let size = chart.style.text_size;
                let about = match about {
                    Some(spot) => Some(text::find(chart, spot, None, size)?),
                    None => None,
                };
                let at = text::find(chart, at, about, size)?;
                let x = r.x + part[0] * r.w;
                let y = r.bottom() - part[1] * r.h;
                (Point::new(at.x - x, at.y - y), about)
            }
        };
        Some((reach, shapes, at, about))
    }

    /// The box with its frame on the page.
    pub(crate) fn bounds(&self, chart: &Chart) -> Option<Rect> {
        let (reach, _, at, _) = self.set(chart)?;
        let frame = self.frame.as_ref().map_or(0.0, |f| f.pad);
        let more = frame * self.size.unwrap_or(chart.style.text_size);
        Some(reach.padded(more).rect().moved(at.x, at.y))
    }
}

impl Artist for Nest {
    fn common(&self) -> &Common {
        &self.common
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.common
    }

    fn is_free(&self) -> bool {
        false
    }

    fn extent(&self, _: usize, _: Scope, _: &mut Extent) {}

    fn is_note(&self) -> bool {
        true
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let Some((reach, shapes, at, about)) = self.set(chart) else {
            return;
        };
        if self.only_inside && about.is_some_and(|p| !is_inside(p, chart.rect)) {
            return;
        }
        let (style, alpha) = (chart.style, self.common.alpha);
        let mut out = Vec::new();
        if let (Seat::At { arrow, .. }, Some(about)) = (&self.seat, about)
            && let Some(arrow) = arrow
        {
            let r = reach.rect().moved(at.x, at.y);
            let arrow = Arrow {
                alpha: arrow.alpha * alpha,
                size: arrow.size.or(self.size).or(Some(style.text_size)),
                ..Arrow::clone(arrow)
            };
            let middle = Point::new(r.x + r.w / 2.0, r.y + r.h / 2.0);
            let hull = [
                Point::new(r.x, r.y),
                Point::new(r.right(), r.y),
                Point::new(r.right(), r.bottom()),
                Point::new(r.x, r.bottom()),
            ];
            out.extend(arrow.shapes(middle, about, Some(&hull), style.muted, style));
            effects::over(&mut out, 0, &arrow.effects);
        }
        if let Some(frame) = &self.frame {
            let size = self.size.unwrap_or(style.text_size);
            out.extend(shifted(
                framed(frame, reach, style, size, alpha),
                at.x,
                at.y,
            ));
        }
        out.extend(shifted(shapes, at.x, at.y));
        let key = if chart.space.is_flat() {
            self.common.zorder
        } else {
            f64::MAX / 4.0
        };
        out.into_iter().for_each(|shape| marks.push(key, shape));
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        if let Some(frame) = &self.frame {
            let side = Rect::new(area.x, area.y, area.h.min(area.w), area.h);
            out.push(frame.around(side, 0.0, self.common.alpha, chart.style));
        }
    }

    fn room(&self, _: &Limits, _: &Style, _: (f64, f64)) -> [f64; 4] {
        [0.0; 4]
    }
}

impl Axes {
    /// Puts a box into the chart. The artists in it are those that were added before; from now on only the box draws them.
    pub fn nest(&mut self, content: Item, seat: Seat) -> &mut Nest {
        self.host(&content);
        self.add(Nest::new(content, seat))
    }

    /// Leaves it to a box to draw what is in it.
    pub fn host(&mut self, content: &Item) {
        let mut inside = Vec::new();
        content.all(&mut inside);
        for i in inside {
            if let Some(artist) = self.artists.get_mut(i) {
                artist.common_mut().hosted = true;
            }
        }
    }
}

impl Item {
    /// The numbers of all artists in it.
    fn all(&self, out: &mut Vec<usize>) {
        match self {
            Self::Sheet { artists, .. } | Self::Through { artists, .. } => out.extend(artists),
            Self::Words(i) => out.push(*i),
            Self::Pack(pack) => pack.items.iter().for_each(|item| item.all(out)),
            Self::Padded { item, .. } => item.all(out),
        }
    }
}
