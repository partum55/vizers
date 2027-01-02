use super::group::{self, Row, edge, on};
use super::{Artist, Common, Scope, common_setters, one_or_each, pick, pick_hatch, same_length};
use crate::axes::Axes;
use crate::color::{Color, Paint};
use crate::error::{Error, Result};
use crate::geom::{Path, Point, Rect};
use crate::hatch::Hatch;
use crate::layout::{Chart, Extent, MarkerStyle, Marks};
use crate::scene::{Shape, Stroke};
use crate::stat::{BoxRule, BoxStats, Whiskers};
use crate::style::{Dash, Marker, Style};

/// Box plots, one for each group of values: a box over the middle half with a line at the median, whiskers, and points for
/// what is beyond them.
#[derive(Clone, Debug, PartialEq)]
pub struct Boxes {
    /// Empty where the statistics were given.
    groups: Vec<Vec<f64>>,
    rule: BoxRule,
    medians: Vec<Option<f64>>,
    notches: Vec<Option<(f64, f64)>>,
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
    /// The same for each, where one differs.
    pub edge_widths: Vec<Option<f64>>,
    pub edge_dash: Dash,
    /// Whether the boxes lie.
    pub sideways: bool,
    /// Whether the boxes are full, and not outlines.
    pub filled: bool,
    /// The numbers of boxes that are outlines where the others are full.
    pub hollow: Vec<usize>,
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
    /// Of the whiskers, the lines at their ends and the medians, where that is not the look of the box.
    pub whisker_look: LineLook,
    pub cap_look: LineLook,
    pub median_dash: Dash,
    /// Lines that look different from the others of their kind.
    own: Vec<(BoxPart, usize, LineLook)>,
    /// How long the lines at the ends of the whiskers are, in units of the axis: one for all or one for each.
    pub cap_width: Vec<f64>,
    /// Whether the mean is a line across the box.
    pub mean_line: bool,
    pub mean_look: LineLook,
    pub mean_marker: Option<Marker>,
    pub mean_size: Option<f64>,
    pub mean_markers: MarkerStyle,
    /// Whether the boxes themselves are drawn.
    pub bodies: bool,
    /// One for all boxes, or one for each.
    pub hatches: Vec<Option<Hatch>>,
    /// Of the outliers.
    pub marker: Option<Marker>,
    pub marker_size: Option<f64>,
    pub markers: MarkerStyle,
    /// Of the outliers of single boxes.
    pub own_markers: Vec<(usize, Marker)>,
    pub common: Common,
}

common_setters!(Boxes);

/// The look of some lines of a box plot, where it is not that of its outline.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LineLook {
    pub color: Option<Paint>,
    pub width: Option<f64>,
    pub dash: Dash,
}

/// A kind of line in a box plot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxPart {
    /// Two for each box: the lower one and then the upper one.
    Whisker,
    /// The same.
    Cap,
    Median,
    Mean,
    /// Their width is the size of the markers.
    Outliers,
}

impl LineLook {
    pub(super) fn stroke(&self, usual: &Stroke, chart: &Chart, common: &Common) -> Option<Stroke> {
        let width = self.width.unwrap_or(usual.width);
        let color = self
            .color
            .map_or(usual.color, |c| chart.color(Some(c), common));
        (self.dash != Dash::None && width > 0.0).then(|| Stroke {
            dash: self.dash.lengths(width),
            ..Stroke::solid(color, width)
        })
    }
}

impl Boxes {
    /// What was found in each group.
    pub fn stats(&self) -> &[Option<BoxStats>] {
        &self.stats
    }

    pub fn whiskers(&mut self, whiskers: Whiskers) -> Result<&mut Self> {
        self.rule.whiskers = whiskers;
        self.count_again()
    }

    /// Lets whiskers go to the ends of a group whose quartiles are equal.
    pub fn whole_if_flat(&mut self) -> Result<&mut Self> {
        self.rule.whole_if_flat = true;
        self.count_again()
    }

    /// Finds the notches from the medians of samples that are drawn again so many times.
    pub fn draw_again(&mut self, times: usize) -> Result<&mut Self> {
        self.rule.drawn_again = times;
        self.count_again()
    }

    /// Medians of your own; those of the data where there is `None`.
    pub fn medians(&mut self, medians: Vec<Option<f64>>) -> Result<&mut Self> {
        same_length(("medians", medians.len()), ("boxplot", self.groups.len()))?;
        self.medians = medians;
        self.count_again()
    }

    /// Ends of the notches of your own.
    pub fn notches(&mut self, notches: Vec<Option<(f64, f64)>>) -> Result<&mut Self> {
        same_length(("intervals", notches.len()), ("boxplot", self.groups.len()))?;
        self.notches = notches;
        self.count_again()
    }

    fn count_again(&mut self) -> Result<&mut Self> {
        for (i, group) in self.groups.iter().enumerate() {
            if !group.is_empty() {
                self.stats[i] = self.rule.stats(group)?;
            }
            let Some(s) = &mut self.stats[i] else {
                continue;
            };
            if let Some(median) = self.medians.get(i).copied().flatten() {
                s.median = median;
            }
            if let Some(ends) = self.notches.get(i).copied().flatten() {
                (s.notch_low, s.notch_high) = ends;
            }
        }
        Ok(self)
    }

    /// The look of one line alone.
    pub fn part(&mut self, part: BoxPart, i: usize) -> Result<&mut LineLook> {
        let two = matches!(part, BoxPart::Whisker | BoxPart::Cap);
        let count = self.stats.len() * if two { 2 } else { 1 };
        if i >= count {
            return Err(Error::value(format!("there are {count} of these lines")));
        }
        let at = self.own.iter().position(|o| (o.0, o.1) == (part, i));
        let at = at.unwrap_or_else(|| {
            self.own.push((part, i, self.look_of(part, i)));
            self.own.len() - 1
        });
        Ok(&mut self.own[at].2)
    }

    fn look_of(&self, part: BoxPart, i: usize) -> LineLook {
        if let Some(own) = self.own.iter().find(|o| (o.0, o.1) == (part, i)) {
            return own.2.clone();
        }
        match part {
            BoxPart::Whisker => self.whisker_look.clone(),
            BoxPart::Cap => self.cap_look.clone(),
            BoxPart::Mean => self.mean_look.clone(),
            BoxPart::Median => LineLook {
                color: self.median_color,
                width: self.median_width,
                dash: self.median_dash.clone(),
            },
            BoxPart::Outliers => LineLook {
                color: self.outlier_color,
                width: self.marker_size,
                dash: Dash::Solid,
            },
        }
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

    /// Half of the width of box `i`, of its median and of the lines at the ends of its whiskers, in units of the axis.
    pub fn spans(&self, i: usize, style: &Style) -> [f64; 3] {
        let half = pick(&self.width, i).unwrap_or(style.bar_width * self.row().step()) / 2.0;
        let waist = if self.notch { half / 2.0 } else { half };
        let cap = pick(&self.cap_width, i).map_or(half / 2.0, |w| w / 2.0);
        [half, waist, cap]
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
        let stats = groups.iter().map(|g| BoxRule::default().stats(g));
        let stats = stats.collect::<Result<_>>()?;
        Ok(self.add_boxes(groups, stats))
    }

    /// A box plot of statistics that were found before.
    pub fn bxp(&mut self, stats: Vec<BoxStats>) -> &mut Boxes {
        let groups = vec![Vec::new(); stats.len()];
        self.add_boxes(groups, stats.into_iter().map(Some).collect())
    }

    fn add_boxes(&mut self, groups: Vec<Vec<f64>>, stats: Vec<Option<BoxStats>>) -> &mut Boxes {
        let common = self.common(2.0);
        let (width, colors, line_width, median_color, median_width) = Default::default();
        let (whisker_look, cap_look, mean_look, mean_markers) = Default::default();
        self.add(Boxes {
            rule: BoxRule::default(),
            medians: Vec::new(),
            notches: Vec::new(),
            own: Vec::new(),
            edge_dash: Dash::Solid,
            hollow: Vec::new(),
            markers: MarkerStyle::default(),
            own_markers: Vec::new(),
            at: (1..=groups.len()).map(|i| i as f64).collect(),
            names: Vec::new(),
            ticks: true,
            groups,
            stats,
            width,
            colors,
            edges: Vec::new(),
            edge_width: None,
            edge_widths: Vec::new(),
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
            whisker_look,
            cap_look,
            median_dash: Dash::Solid,
            cap_width: Vec::new(),
            mean_line: false,
            mean_look,
            mean_marker: None,
            mean_size: None,
            mean_markers,
            bodies: true,
            hatches: Vec::new(),
            marker: None,
            marker_size: None,
            common,
        })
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
            let (at, [half, waist, cap]) = (self.at[i], self.spans(i, chart.style));
            let filled = self.filled && !self.hollow.contains(&i);
            let clip = chart.clip(
                [(-half, s.whisker_low), (half, s.whisker_high)]
                    .into_iter()
                    .map(|(d, v)| row.turn(at + d, v)),
            );
            let push =
                |marks: &mut Marks, path: Path, fill: Option<Color>, stroke: Option<Stroke>| {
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

            let stroke =
                |part: BoxPart, k: usize| self.look_of(part, k).stroke(&line, chart, &self.common);
            let ends = [(s.q1, s.whisker_low), (s.q3, s.whisker_high)];
            let whiskers = ends.map(|(from, to)| through(&[[at, from], [at, to]]));
            let caps = ends.map(|(_, to)| through(&[[at - cap, to], [at + cap, to]]));
            for (part, paths) in [(BoxPart::Whisker, whiskers), (BoxPart::Cap, caps)] {
                if part == BoxPart::Cap && !self.caps {
                    continue;
                }
                let strokes = [0, 1].map(|k| stroke(part, 2 * i + k));
                let [mut low, high] = paths;
                if strokes[0] == strokes[1] {
                    // One shape, so that nothing see-through is darker where the two meet.
                    low.extend(high);
                    push(marks, low, None, strokes[0].clone());
                } else {
                    push(marks, low, None, strokes[0].clone());
                    push(marks, high, None, strokes[1].clone());
                }
            }

            let mut side = vec![[half, s.q1], [half, s.q3]];
            if self.notch {
                let notch = [[half, s.notch_low], [waist, s.median], [half, s.notch_high]];
                side.splice(1..1, notch);
            }
            let right = side.iter().map(|[d, v]| [at + d, *v]);
            let left = side.iter().rev().map(|[d, v]| [at - d, *v]);
            let body = Path::polygon(&row.points(chart, &right.chain(left).collect::<Vec<_>>()));
            let (fill, line_around) = if filled {
                let width = pick(&self.edge_widths, i).flatten().or(self.edge_width);
                (Some(area), edge(&self.edges, i, width, self.common.alpha))
            } else {
                let width = self.edge_width.unwrap_or(line.width);
                (None, Some(Stroke::solid(line.color, width)))
            };
            let line_around = line_around.map(|edge| Stroke {
                dash: self.edge_dash.lengths(edge.width),
                ..edge
            });
            let hatch = pick_hatch(&self.hatches, i);
            if self.bodies && hatch.is_some() {
                let fill = fill.unwrap_or(area.fade(0.0));
                marks.area(key, &body, fill, line_around, hatch, clip.clone(), chart);
            } else if self.bodies {
                push(marks, body, fill, line_around);
            }

            // On a full box the median is cut out; where the box has no height there is nothing to cut it from.
            let solid = filled && self.bodies && s.q3 > s.q1;
            let cut = if solid { on(chart, area) } else { line.color };
            let usual = Stroke::solid(cut, chart.style.line_width);
            let median = (self.look_of(BoxPart::Median, i)).stroke(&usual, chart, &self.common);
            push(
                marks,
                through(&[[at - waist, s.median], [at + waist, s.median]]),
                None,
                median,
            );

            let out = self.look_of(BoxPart::Outliers, i);
            if self.outliers && out.dash != Dash::None {
                let size = out.width.unwrap_or(0.75 * chart.style.marker_size);
                let color = out
                    .color
                    .map_or(line.color, |c| chart.color(Some(c), &self.common));
                let own = self.own_markers.iter().rev().find(|o| o.0 == i);
                let marker = own.map(|o| &o.1).or(self.marker.as_ref());
                let marker = marker.cloned().unwrap_or_default();
                let look = if self.markers == MarkerStyle::default() {
                    chart.marker(&marker, size, color)
                } else {
                    chart.marker_as(&self.markers, &marker, size, color)
                };
                let shown = s.outliers.iter().filter(|&&v| {
                    let [x, y] = row.turn(at, v);
                    chart.shown(x, y)
                });
                let places = shown.filter_map(|&v| row.place(chart, at, v, key));
                chart.markers(&look, places.collect(), marks);
            }
            let mut mean = self.look_of(BoxPart::Mean, i);
            let alone = (self.own.iter()).any(|o| (o.0, o.1) == (BoxPart::Mean, i));
            if !self.mean || mean.dash == Dash::None && (self.mean_line || alone) {
                continue;
            }
            if self.mean_line {
                let color = if solid { on(chart, area) } else { line.color };
                let usual = Stroke::solid(color, line.width);
                if mean == LineLook::default() {
                    mean.dash = Dash::Dashed;
                }
                let stroke = mean.stroke(&usual, chart, &self.common);
                push(
                    marks,
                    through(&[[at - half, s.mean], [at + half, s.mean]]),
                    None,
                    stroke,
                );
            } else if self.mean_marker.is_some()
                || mean.color.is_some()
                || self.mean_markers != MarkerStyle::default()
            {
                let size = self.mean_size.unwrap_or(0.9 * chart.style.marker_size);
                let color = mean
                    .color
                    .map_or(line.color, |c| chart.color(Some(c), &self.common));
                let marker = self.mean_marker.clone().unwrap_or(Marker::Diamond);
                let look = chart.marker_as(&self.mean_markers, &marker, size, color);
                let place = row.place(chart, at, s.mean, key);
                chart.markers(&look, place.into_iter().collect(), marks);
            } else {
                // White with an edge, so that it is seen on the box and beside it.
                let mut look = chart.marker(
                    &Marker::Diamond,
                    self.mean_size.unwrap_or(0.9 * chart.style.marker_size),
                    area,
                );
                look.fill = Some(chart.style.paper);
                look.stroke = Some(Stroke::solid(line.color, 1.2));
                let place = row.place(chart, at, s.mean, key);
                chart.markers(&look, place.into_iter().collect(), marks);
            }
        }
    }

    fn sample(&self, chart: &Chart, area: Rect, out: &mut Vec<Shape>) {
        let paint = self.colors.first().copied();
        let hatch = pick_hatch(&self.hatches, 0);
        if let (true, Some(_)) = (self.filled, hatch) {
            let fill = chart.area_color(paint, &self.common);
            return chart.sample_area(area, fill, None, hatch, out);
        }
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
