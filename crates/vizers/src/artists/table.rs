use super::text::Across;
use super::{Artist, Common, Scope};
use crate::axes::Axes;
use crate::color::Paint;
use crate::error::{Error, Result};
use crate::font::Font;
use crate::geom::{Path, Point, Rect};
use crate::layout::{Chart, Extent, Limits, Marks};
use crate::scene::{Shape, Stroke};
use crate::style::Style;
use crate::text::{CAP, LINE, Line, Weight};

/// Words in rows and columns, under a chart or in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    /// Rows of cells, all with as many. Names of rows and columns are cells too.
    pub rows: Vec<Vec<TableCell>>,
    /// Whether the first row is the names of the columns, and the first column those of the rows.
    pub names: [bool; 2],
    pub at: TablePlace,
    /// Parts of the width of the chart, without that of the names of the rows. Empty for columns that are alike.
    pub widths: Vec<f64>,
    /// Of all words, where a cell has none of its own.
    pub font: Font,
    /// How much wider and higher the cells are than by themselves.
    pub scale: [f64; 2],
    /// Whether there are lines between the rows.
    pub lines: bool,
    pub common: Common,
}

/// One cell of a table.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableCell {
    pub words: String,
    pub fill: Option<Paint>,
    pub font: Font,
    pub align: Option<Across>,
}

/// Where a table is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum TablePlace {
    /// Under the chart and everything that is written there. The chart makes room for it.
    #[default]
    Below,
    /// Over the chart, where its title is not.
    Above,
    /// In the chart: parts of the room that it leaves free, from the left and from the top.
    Inside(f64, f64),
    /// From the left bottom corner by a width and a height, in parts of the chart.
    Box([f64; 4]),
}

impl Table {
    /// One cell, by its row and column with those of the names.
    pub fn cell(&mut self, row: usize, column: usize) -> Option<&mut TableCell> {
        self.rows.get_mut(row)?.get_mut(column)
    }

    /// Other names for the columns, over the first row.
    pub fn column_names<S: Into<String>>(
        &mut self,
        names: impl IntoIterator<Item = S>,
    ) -> Result<&mut Self> {
        let mut row: Vec<TableCell> = names.into_iter().map(TableCell::new).collect();
        if self.names[1] {
            row.insert(0, TableCell::default());
        }
        if self.rows.first().is_some_and(|r| r.len() != row.len()) {
            return Err(Error::value("a table has as many names as columns"));
        }
        if self.names[0] {
            self.rows[0] = row;
        } else {
            self.rows.insert(0, row);
        }
        self.names[0] = true;
        Ok(self)
    }

    /// Other names for the rows, at their left.
    pub fn row_names<S: Into<String>>(
        &mut self,
        names: impl IntoIterator<Item = S>,
    ) -> Result<&mut Self> {
        let mut names: Vec<TableCell> = names.into_iter().map(TableCell::new).collect();
        if self.names[0] {
            names.insert(0, TableCell::default());
        }
        if self.rows.len() != names.len() {
            return Err(Error::value("a table has as many names as rows"));
        }
        for (row, name) in self.rows.iter_mut().zip(names) {
            if self.names[1] {
                row[0] = name;
            } else {
                row.insert(0, name);
            }
        }
        self.names[1] = true;
        Ok(self)
    }
}

impl TableCell {
    pub fn new(words: impl Into<String>) -> Self {
        Self {
            words: words.into(),
            ..Self::default()
        }
    }
}

impl Axes {
    /// A table of words under the chart.
    pub fn table(&mut self, cells: Vec<Vec<String>>) -> Result<&mut Table> {
        let columns = cells.first().map_or(0, Vec::len);
        if columns == 0 || cells.iter().any(|row| row.len() != columns) {
            return Err(Error::value("a table has rows that are equally long"));
        }
        let rows = cells
            .into_iter()
            .map(|row| row.into_iter().map(TableCell::new).collect());
        Ok(self.add(Table {
            rows: rows.collect(),
            names: [false; 2],
            at: TablePlace::default(),
            widths: Vec::new(),
            font: Font::default(),
            scale: [1.0; 2],
            lines: true,
            common: Common::plain(4.0),
        }))
    }
}

/// A table that has its size.
struct Set {
    words: Vec<Vec<Line>>,
    widths: Vec<f64>,
    /// Of each row.
    high: Vec<f64>,
}

impl Set {
    fn size(&self) -> (f64, f64) {
        (self.widths.iter().sum(), self.high.iter().sum())
    }
}

/// Between words and the sides of their cell, in sizes of the letters.
const PAD: f64 = 0.55;
/// Between a table and the chart.
const GAP: f64 = 0.9;

impl Table {
    /// The cells for a chart that is this wide.
    fn lay_out(&self, style: &Style, w: f64) -> Set {
        let usual = self.font.points(style.text_size, style);
        let line = |cell: &TableCell, name: bool, scale: f64| {
            let weight = if name {
                Weight::SemiBold
            } else {
                Weight::Regular
            };
            let weight = cell.font.weight.or(self.font.weight).unwrap_or(weight);
            let mut line = cell.font.line(&cell.words, usual, weight, style);
            line.shrink(scale);
            line
        };
        let first = usize::from(self.names[1]);
        let columns = self.rows.first().map_or(0, Vec::len);
        let words = |scale: f64| -> Vec<Vec<Line>> {
            let row = |(i, row): (usize, &Vec<TableCell>)| {
                let name = |k: usize| self.names[0] && i == 0 || k < first;
                let cells = row.iter().enumerate();
                cells.map(|(k, cell)| line(cell, name(k), scale)).collect()
            };
            self.rows.iter().enumerate().map(row).collect()
        };
        let mut set = words(1.0);
        let wide = |set: &[Vec<Line>], k: usize| {
            set.iter().map(|row| row[k].width).fold(0.0, f64::max) + 2.0 * PAD * usual
        };
        let needed: Vec<f64> = (0..columns).map(|k| wide(&set, k)).collect();
        // All columns of values are as wide, so that they can stand under bars.
        let n = (columns - first) as f64;
        let asked = |k: usize| match self.widths.as_slice() {
            [] => 1.0 / n,
            [one] => *one,
            each => each.get(k - first).copied().unwrap_or(1.0 / n),
        };
        let mut widths: Vec<f64> = (0..columns)
            .map(|k| {
                if k < first {
                    needed[k]
                } else {
                    asked(k) * w * self.scale[0]
                }
            })
            .collect();
        let sum: f64 = needed[first..].iter().sum();
        if self.widths.is_empty() && (first..columns).any(|k| widths[k] < needed[k]) {
            // Words that do not fit get more room from columns that have some, and then all get smaller.
            let whole = w * self.scale[0];
            let scale = (whole / sum).min(1.0);
            let rest = (whole - sum * scale) / n;
            (first..columns).for_each(|k| widths[k] = needed[k] * scale + rest);
            if scale < 1.0 {
                set = words(scale);
            }
        }
        let rows = set.iter().map(|row| {
            let high = row.iter().map(Line::high).fold(CAP * usual, f64::max);
            (high + (LINE + 0.35 - CAP) * usual) * self.scale[1]
        });
        let high = rows.collect();
        Set {
            words: set,
            widths,
            high,
        }
    }

    /// Where its cells begin in a chart, and how large they are as a whole.
    fn place(&self, set: &mut Set, chart: &Chart) -> Point {
        let r = chart.rect;
        let (w, h) = set.size();
        let names = if self.names[1] { set.widths[0] } else { 0.0 };
        match self.at {
            TablePlace::Below => {
                let free = (r.w - (w - names)).max(0.0) / 2.0;
                Point::new(r.x + free - names, chart.bottom() - h)
            }
            TablePlace::Above => {
                let free = (r.w - (w - names)).max(0.0) / 2.0;
                Point::new(
                    r.x + free - names,
                    r.y - h - 0.5 * GAP * chart.style.text_size,
                )
            }
            TablePlace::Inside(x, y) => Point::new(r.x + x * (r.w - w), r.y + y * (r.h - h)),
            TablePlace::Box([x, y, bw, bh]) => {
                set.widths.iter_mut().for_each(|v| *v *= bw * r.w / w);
                set.high.iter_mut().for_each(|v| *v *= bh * r.h / h);
                Point::new(r.x + x * r.w, r.bottom() - (y + bh) * r.h)
            }
        }
    }

    fn rule(&self, style: &Style) -> (Stroke, Stroke) {
        let thin = style.grid.unwrap_or(style.muted.fade(0.25));
        (
            Stroke::solid(style.muted.fade(self.common.alpha), 1.0),
            Stroke::solid(thin.fade(self.common.alpha), 1.0),
        )
    }
}

impl Artist for Table {
    fn is_free(&self) -> bool {
        false
    }

    fn common(&self) -> &Common {
        &self.common
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.common
    }

    fn extent(&self, _: usize, _: Scope, _: &mut Extent) {}

    fn is_note(&self) -> bool {
        true
    }

    fn draw(&self, chart: &Chart, marks: &mut Marks) {
        let style = chart.style;
        let mut set = self.lay_out(style, chart.rect.w);
        let corner = self.place(&mut set, chart);
        let (w, h) = set.size();
        let key = self.common.zorder;
        let inside = matches!(self.at, TablePlace::Inside(..) | TablePlace::Box(_));
        if inside && !chart.ax.hide_axes {
            // What is under it must not be read with its words.
            let ground = Path::rect(Rect::new(corner.x, corner.y, w, h));
            marks.push(key, Shape::filled(ground, style.paper.fade(0.9)));
        }
        let size = self.font.points(style.text_size, style);
        let (strong, thin) = self.rule(style);
        let mut y = corner.y;
        let last = set.words.len() - 1;
        for (i, (row, high)) in set.words.iter().zip(&set.high).enumerate() {
            let mut x = corner.x;
            for (k, (line, wide)) in row.iter().zip(&set.widths).enumerate() {
                let cell = &self.rows[i][k];
                let area = Rect::new(x, y, *wide, *high);
                let fill = cell.fill.map(|p| chart.area_color(Some(p), &self.common));
                if let Some(fill) = fill {
                    marks.push(key, Shape::filled(Path::rect(area), fill));
                }
                let name = (self.names[0] && i == 0, self.names[1] && k == 0);
                let align = cell.align.unwrap_or(match name {
                    (_, true) => Across::Left,
                    _ => Across::Center,
                });
                let pad = PAD * size;
                let x0 = match align {
                    Across::Left => x + pad,
                    Across::Center => x + (wide - line.width) / 2.0,
                    Across::Right => x + wide - pad - line.width,
                };
                let usual = match fill {
                    Some(fill) => super::on(chart, fill),
                    None => style.ink,
                };
                let font = Font {
                    color: cell.font.color.or(self.font.color),
                    alpha: cell.font.alpha.or(self.font.alpha),
                    ..Font::default()
                };
                let color = font.paint(usual, style).fade(self.common.alpha);
                let at = Point::new(x0, y + high / 2.0 + line.middle());
                let shape = line.shape(color);
                shape
                    .into_iter()
                    .for_each(|s| marks.push(key + 1e-3, s.moved(1.0, 0.0, at)));
                x += wide;
            }
            y += high;
            if self.lines && i < last {
                let line = Path::segment(Point::new(corner.x, y), Point::new(corner.x + w, y));
                let stroke = if self.names[0] && i == 0 {
                    &strong
                } else {
                    &thin
                };
                marks.push(key + 5e-4, Shape::stroked(line, stroke.clone()));
            }
        }
    }

    fn sample(&self, _: &Chart, _: Rect, _: &mut Vec<Shape>) {}

    fn room(&self, _: &Limits, style: &Style, (w, h): (f64, f64)) -> [f64; 4] {
        let set = self.lay_out(style, w);
        let names = if self.names[1] { set.widths[0] } else { 0.0 };
        let (wide, high) = set.size();
        let gap = 0.5 * GAP * style.text_size;
        match self.at {
            TablePlace::Below => [names, 0.0, 0.0, 0.0],
            TablePlace::Above => [names, high + gap, 0.0, 0.0],
            TablePlace::Inside(..) => [0.0; 4],
            TablePlace::Box([x, y, bw, bh]) => {
                [-x * w, (y + bh - 1.0) * h, (x + bw - 1.0) * w, -y * h].map(|v: f64| v.max(0.0))
            }
        }
        .map(|v| if wide > 0.0 { v } else { 0.0 })
    }

    fn below(&self, style: &Style, w: f64) -> f64 {
        match self.at {
            TablePlace::Below => self.lay_out(style, w).size().1 + GAP * style.text_size,
            _ => 0.0,
        }
    }
}
