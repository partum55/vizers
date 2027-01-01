use super::group::{self, Row, edge, on};
use super::{Artist, Common, Scope, common_setters, one_or_each, pick, same_length};
use crate::axes::Axes;
use crate::color::{Color, Paint};
use crate::error::Result;
use crate::geom::{Path, Point, Rect};
use crate::layout::{Chart, Extent, Marks};
use crate::scene::{Shape, Stroke};
use crate::stat::{BoxStats, Whiskers, box_stats};
use crate::style::Marker;

/// Box plots, one for each group of values: a box over the middle half with a line at the median, whiskers, and points for
/// what is beyond them.
#[derive(Clone, Debug, PartialEq)]
pub struct Boxes {
    groups: Vec<Vec<f64>>,
    whiskers: Whiskers,
    /// What is drawn for each group; `None` for one without values.
    stats: Vec<Option<BoxStats>>,
    /// Where the boxes stand: 1, 2, ... at first.
    pub at: Vec<f64>,
    /// Their names at the axis, in place of the numbers of their places.
    pub names: Vec<String>,
    /// Whether the axis has a mark for each of them.
    pub ticks: bool,
    /// One for all or one for each, in units of the axis; empty for the width of the style.
    pub width: Vec<f64>,
    /// One for all or one for each.
    pub colors: Vec<Paint>,
    /// The colours of a line around the body, one for all or one for each; empty for none.
    pub edges: Vec<Option<Color>>,
    pub edge_width: Option<f64>,
    /// Whether the boxes lie.
    pub sideways: bool,
    /// Whether the boxes are full, and not outlines.
    pub filled: bool,
    /// Whether the boxes are narrower about the median, as far as it is uncertain.
    pub notch: bool,
    /// Whether the whiskers end in a short line.
    pub caps: bool,
    /// Whether the points beyond the whiskers are drawn.
    pub outliers: bool,
    /// Whether the mean is marked too.
    pub mean: bool,
    /// Of the whiskers and outlines, in points.
    pub line_width: Option<f64>,
    pub median_color: Option<Paint>,
    pub median_width: Option<f64>,
    pub outlier_color: Option<Paint>,
    /// Of the outliers.
    pub marker: Option<Marker>,
    pub marker_size: Option<f64>,
    pub common: Common,
}

common_setters!(Boxes);

impl Boxes {
    /// What was found in each group.
    pub fn stats(&self) -> &[Option<BoxStats>] {
        &self.stats
    }

    pub fn whiskers(&mut self, whiskers: Whiskers) -> Result<&mut Self> {
        let stats = self.groups.iter().map(|g| box_stats(g, whiskers));
        self.stats = stats.collect::<Result<_>>()?;
        self.whiskers = whiskers;
        Ok(self)
    }

    pub fn at(&mut self, at: Vec<f64>) -> Result<&mut Self> {
        same_length(("positions", at.len()), ("boxplot", self.groups.len()))?;
        self.at = at;
        Ok(self)
    }

    /// A name for each group, written at the axis.
    pub fn names<S: Into<String>>(
        &mut self,
        names: impl IntoIterator<Item = S>,
    ) -> Result<&mut Self> {
        let names: Vec<String> = names.into_iter().map(Into::into).collect();
        group::one_for_each_group(names.len(), self.groups.len())?;
        self.names = names;
        Ok(self)
    }

    pub fn widths(&mut self, widths: Vec<f64>) -> Result<&mut Self> {
        one_or_each("widths", widths.len(), self.groups.len())?;
        self.width = widths;
        Ok(self)
    }

    pub fn color(&mut self, color: impl Into<Paint>) -> &mut Self {
        self.colors = vec![color.into()];
        self
    }

    /// A colour for each box.
    pub fn colors(&mut self, colors: Vec<Paint>) -> Result<&mut Self> {
        one_or_each("colours", colors.len(), self.groups.len())?;
        self.colors = colors;
        Ok(self)
    }

    /// Lays the boxes down.
    pub fn sideways(&mut self) -> &mut Self {
        self.sideways = true;
        self
    }

    fn row(&self) -> Row<'_> {
        Row {
            at: &self.at,
            sideways: self.sideways,
        }
    }
}

impl Axes {
    /// A box plot of each group. What is not finite is left out.
    pub fn boxplot(&mut self, groups: Vec<Vec<f64>>) -> Result<&mut Boxes> {
        let whiskers = Whiskers::default();
        let stats = groups.iter().map(|g| box_stats(g, whiskers));
        let stats = stats.collect::<Result<_>>()?;
        let common = self.common(2.0);
        let (width, colors, line_width, median_color, median_width) = Default::default();
        Ok(self.add(Boxes {
            at: (1..=groups.len()).map(|i| i as f64).collect(),
            names: Vec::new(),
            ticks: true,
            groups,
            whiskers,
            stats,
            width,
            colors,
            edges: Vec::new(),
            edge_width: None,
            sideways: false,
            filled: true,
            notch: false,
            caps: false,
            outliers: true,
            mean: false,
            line_width,
            median_color,
            median_width,
            outlier_color: None,
            marker: None,
            marker_size: None,
            common,
        }))
    }
}

impl Artist for Boxes {
    fn common(&self) -> &Common {
        &self.common
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.common
    }

    fn has_own_color(&self) -> bool {
        !self.colors.is_empty()
    }

    fn group_ticks(&self, axis: usize) -> Vec<(f64, Option<String>)> {
        if self.ticks {
            self.row().ticks(axis, &self.names)
        } else {
            Vec::new()
        }
    }

    fn extent(&self, axis: usize, _: Scope, extent: &mut Extent) {
        if axis == self.row().axis() {
            return self.row().extent(extent);
        }
        if axis == 2 {
            return extent.add(0.0);
        }
        for (s, group) in self.stats.iter().zip(&self.groups) {
            let Some(s) = s else { continue };
            group.iter().for_each(|v| extent.add_whole(*v));
            [s.whisker_low, s.whisker_high]
                .into_iter()
                .chain(s.outliers.iter().copied().filter(|_| self.outliers))
                .chain(
                    [s.notch_low, s.notch_high]
                        .into_iter()
                        .filter(|_| self.notch),
                )
                .chain([s.mean].into_iter().filter(|_| self.mean))
                .for_each(|v| extent.reach(v));
        }
        extent.margin(0.05);
        extent.to_zero();
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let (row, key) = (self.row(), self.common.zorder);
        let width = self.line_width.unwrap_or(0.75 * chart.style.line_width);
        for (i, s) in self.stats.iter().enumerate() {
            let Some(s) = s else { continue };
            let paint = pick(&self.colors, i);
            let area = chart.area_color(paint, &self.common);
            let line = Stroke::solid(chart.color(paint, &self.common), width);
            let half = pick(&self.width, i).unwrap_or(chart.style.bar_width * row.step()) / 2.0;
            let at = self.at[i];
            let clip = chart.clip(
                [(-half, s.whisker_low), (half, s.whisker_high)]
                    .into_iter()
                    .map(|(d, v)| row.turn(at + d, v)),
            );
            let mut push = |path: Path, fill: Option<Color>, stroke: Option<Stroke>| {
                marks.push(
                    key,
                    Shape {
                        at: vec![Point::default()],
                        fill,
                        stroke,
                        clip: clip.clone(),
                        ..Shape {
                            path,
                            ..Shape::default()
                        }
                    },
                );
            };
            let through = |line: &[[f64; 2]]| {
                let mut path = Path::new();
                path.line_through(&row.points(chart, line));
                path
            };

            let mut whiskers = Path::new();
            for (from, to) in [(s.q1, s.whisker_low), (s.q3, s.whisker_high)] {
                whiskers.extend(through(&[[at, from], [at, to]]));
                if self.caps {
                    whiskers.extend(through(&[[at - half / 2.0, to], [at + half / 2.0, to]]));
                }
            }
            push(whiskers, None, Some(line.clone()));

            let waist = if self.notch { half / 2.0 } else { half };
            let mut side = vec![[half, s.q1], [half, s.q3]];
            if self.notch {
                let notch = [[half, s.notch_low], [waist, s.median], [half, s.notch_high]];
                side.splice(1..1, notch);
            }
            let right = side.iter().map(|[d, v]| [at + d, *v]);
            let left = side.iter().rev().map(|[d, v]| [at - d, *v]);
            let body = Path::polygon(&row.points(chart, &right.chain(left).collect::<Vec<_>>()));
            let (fill, line_around) = if self.filled {
                (
                    Some(area),
                    edge(&self.edges, i, self.edge_width, self.common.alpha),
                )
            } else {
                (None, Some(line.clone()))
            };
            push(body, fill, line_around);

            // On a full box the median is cut out; where the box has no height there is nothing to cut it from.
            let solid = self.filled && s.q3 > s.q1;
            let median = self
                .median_color
                .map_or(if solid { on(chart, area) } else { line.color }, |c| {
                    chart.color(Some(c), &self.common)
                });
            let median = Stroke::solid(median, self.median_width.unwrap_or(chart.style.line_width));
            push(
                through(&[[at - waist, s.median], [at + waist, s.median]]),
                None,
                Some(median),
            );

            if self.outliers {
                let size = self.marker_size.unwrap_or(0.75 * chart.style.marker_size);
                let color = self
                    .outlier_color
                    .map_or(line.color, |c| chart.color(Some(c), &self.common));
                let look = chart.marker(self.marker.unwrap_or_default(), size, color);
                let shown = s.outliers.iter().filter(|&&v| {
                    let [x, y] = row.turn(at, v);
                    chart.shown(x, y)
                });
                let places = shown.filter_map(|&v| row.place(chart, at, v, key));
                chart.markers(&look, places.collect(), marks);
            }
            if self.mean {
                // White with an edge, so that it is seen on the box and beside it.
                let mut look = chart.marker(Marker::Diamond, 0.9 * chart.style.marker_size, area);
                look.fill = Some(chart.style.paper);
                look.stroke = Some(Stroke::solid(line.color, 1.2));
                let place = row.place(chart, at, s.mean, key);
                chart.markers(&look, place.into_iter().collect(), marks);
            }
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let paint = self.colors.first().copied();
        let square = Rect::new(area.x + (area.w - area.h) / 2.0, area.y, area.h, area.h);
        let (path, line) = (Path::rect(square), chart.color(paint, &self.common));
        out.push(if self.filled {
            Shape::filled(path, chart.area_color(paint, &self.common))
        } else {
            Shape::stroked(path, Stroke::solid(line, 1.5))
        });
    }

    fn is_sideways(&self) -> bool {
        self.sideways
    }
}
