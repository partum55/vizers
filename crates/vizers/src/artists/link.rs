use super::{Artist, Common, Scope, Spot, common_setters, find};
use crate::arrow::{Arrow, Body};
use crate::axes::Axes;
use crate::color::Color;
use crate::geom::{Path, Point, Rect};
use crate::layout::{Chart, Extent, Marks};
use crate::scene::Shape;
use crate::transform::Transform;

/// An arrow or a line between two places, each in coordinates of its own: also from one chart to another, if it is on the page.
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub way: LinkWay,
    pub arrow: Arrow,
    /// Whether the chart is made so large that it can be seen.
    pub counts: bool,
    /// Whether it is left out when one of its ends is not inside the chart.
    pub only_inside: bool,
    pub common: Common,
}

common_setters!(Link);

/// Where a [`Link`] goes.
#[derive(Clone, Debug, PartialEq)]
pub enum LinkWay {
    Between(Spot, Spot),
    /// Along a line, in the numbers of the data.
    Along(Path),
}

impl Link {
    pub fn between(from: impl Into<Spot>, to: impl Into<Spot>) -> Self {
        Self::new(LinkWay::Between(from.into(), to.into()))
    }

    pub fn along(line: Path) -> Self {
        Self::new(LinkWay::Along(line))
    }

    fn new(way: LinkWay) -> Self {
        Self {
            way,
            arrow: Arrow::default(),
            counts: true,
            only_inside: false,
            common: Common::plain(1.0),
        }
    }

    pub fn arrow(&mut self, arrow: Arrow) -> &mut Self {
        self.arrow = arrow;
        self
    }

    /// Its colour unless it was asked for one: an area looks like other shapes, and a line like words.
    fn usual(&self, chart: &Chart) -> Color {
        match self.arrow.body {
            Body::Dart(_) => chart.look(&self.common).color,
            Body::Line(..) => chart.style.ink,
        }
    }

    /// Its ends, in the numbers that its transform takes, as far as they are such numbers.
    fn ends(&self) -> Vec<[f64; 2]> {
        match &self.way {
            LinkWay::Between(from, to) => [from, to]
                .into_iter()
                .filter(|spot| spot.is_of_data())
                .map(|spot| [spot.at[0], spot.at[1]])
                .collect(),
            LinkWay::Along(line) => line.flat(16).points(),
        }
    }
}

impl Axes {
    /// Puts an arrow over the chart: `ax.add_link(Link::between([0.0, 0.0], [1.0, 2.0])).arrow(Arrow::parse("-|>", "arc3", 12.0)?)`.
    pub fn add_link(&mut self, link: Link) -> &mut Link {
        self.add(link)
    }
}

impl Artist for Link {
    fn common(&self) -> &Common {
        &self.common
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.common
    }

    fn places_itself(&self) -> bool {
        true
    }

    fn extent(&self, axis: usize, scope: Scope, extent: &mut Extent) {
        if axis == 2 {
            extent.add(0.0);
        } else if self.counts {
            let data = Transform::data();
            let way = self.common.transform.as_ref().unwrap_or(&data);
            extent.add_through(self.ends(), way, axis, scope);
            // It is wider than the line between its ends.
            extent.margin(0.12);
        }
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let mut arrow = self.arrow.clone();
        arrow.alpha *= self.common.alpha;
        let ink = self.usual(chart);
        let shapes = match &self.way {
            LinkWay::Between(from, to) => {
                let way = self.common.transform.as_ref();
                let [Some(a), Some(b)] =
                    [from, to].map(|spot| find(chart, way, spot, None, chart.style.text_size))
                else {
                    return;
                };
                if self.only_inside && !(chart.is_inside(a) && chart.is_inside(b)) {
                    return;
                }
                arrow.shapes(a, b, None, ink, chart)
            }
            LinkWay::Along(line) => {
                let way = self.common.transform.clone().unwrap_or(Transform::data());
                let boxes = |of, i| chart.box_of(of, i);
                let line = chart.route(&way, &boxes).path(line);
                let Some((points, _)) = line.lines().into_iter().next() else {
                    return;
                };
                arrow.along(points, ink, chart.style)
            }
        };
        let cut = self.common.clipping.on != Some(false);
        let key = if chart.space.is_flat() {
            self.common.zorder
        } else {
            f64::MAX / 4.0
        };
        for shape in shapes {
            let clip = cut.then(|| chart.clip_page(&shape.path)).flatten();
            marks.push(key, Shape { clip, ..shape });
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let middle = area.y + area.h / 2.0;
        let ends = [area.x, area.right()].map(|x| Point::new(x, middle));
        let arrow = Arrow {
            gaps: [0.0; 2],
            size: Some(1.2 * area.h),
            ..self.arrow.clone()
        };
        out.extend(arrow.along(ends.to_vec(), self.usual(chart), chart.style));
    }

    fn sample_width(&self, text_size: f64) -> f64 {
        2.0 * text_size
    }

    fn is_note(&self) -> bool {
        true
    }
}
