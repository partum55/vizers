//! How a page is divided: grids with rows and columns of their own sizes, patterns of letters, and panels.

use std::ops::Range;

use crate::axes::{Align, Cell};
use crate::color::Color;
use crate::error::{Error, Result};
use crate::font::Font;
use crate::legend::Legend;

/// Rows and columns, each with its share of the page.
#[derive(Clone, Debug, PartialEq)]
pub struct GridSpec {
    /// How high the rows are beside each other.
    pub heights: Vec<f64>,
    /// How wide the columns are beside each other.
    pub widths: Vec<f64>,
}

impl GridSpec {
    /// Rows and columns of one size.
    pub fn new(rows: usize, columns: usize) -> Self {
        Self {
            heights: vec![1.0; rows],
            widths: vec![1.0; columns],
        }
    }

    /// The cells from these rows and columns, as one.
    pub fn cell(&self, rows: Range<usize>, columns: Range<usize>) -> Result<Cell> {
        let part = |sizes: &[f64], of: Range<usize>| {
            if of.is_empty() || of.end > sizes.len() {
                return Err(Error::value(format!(
                    "the grid of {} by {} has no such cell",
                    self.heights.len(),
                    self.widths.len()
                )));
            }
            let all: f64 = sizes.iter().sum();
            if !(all.is_finite() && sizes.iter().all(|s| *s > 0.0)) {
                return Err(Error::value("the sizes of rows and columns are over zero"));
            }
            let to = |i: usize| sizes[..i].iter().sum::<f64>() / all;
            Ok((to(of.start), to(of.end)))
        };
        Ok(Cell {
            rows: part(&self.heights, rows.clone())?,
            columns: part(&self.widths, columns.clone())?,
            grid: [self.heights.len(), self.widths.len()],
            at: [rows.start, columns.start],
            span: [rows.len(), columns.len()],
        })
    }
}

/// A rectangle of cells in a grid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tile {
    pub rows: Range<usize>,
    pub columns: Range<usize>,
}

/// The rectangle that each name fills in a pattern of names, in the order in which they come. `None` is left empty.
///
/// ```
/// let pattern = ["AAB", "CCB"].map(|row| row.chars().map(Some).collect::<Vec<_>>());
/// let tiles = vizers::tiles(&pattern).unwrap();
/// assert_eq!(tiles[1].0, 'B');
/// assert_eq!(tiles[1].1.rows, 0..2);
/// ```
pub fn tiles<T: PartialEq + Clone + std::fmt::Debug>(
    pattern: &[Vec<Option<T>>],
) -> Result<Vec<(T, Tile)>> {
    let wide = pattern.first().map_or(0, Vec::len);
    if wide == 0 || pattern.iter().any(|row| row.len() != wide) {
        return Err(Error::value("all rows of a pattern are equally long"));
    }
    let mut all: Vec<(T, Tile)> = Vec::new();
    for (r, row) in pattern.iter().enumerate() {
        for (c, name) in row.iter().enumerate() {
            let Some(name) = name else { continue };
            match all.iter_mut().find(|(known, _)| known == name) {
                Some((_, tile)) => {
                    tile.rows.end = tile.rows.end.max(r + 1);
                    tile.columns.start = tile.columns.start.min(c);
                    tile.columns.end = tile.columns.end.max(c + 1);
                }
                None => all.push((
                    name.clone(),
                    Tile {
                        rows: r..r + 1,
                        columns: c..c + 1,
                    },
                )),
            }
        }
    }
    for (name, tile) in &all {
        let full = pattern[tile.rows.clone()].iter().all(|row| {
            row[tile.columns.clone()]
                .iter()
                .all(|n| n.as_ref() == Some(name))
        });
        if !full {
            return Err(Error::value(format!(
                "{name:?} does not fill a rectangle in the pattern"
            )));
        }
    }
    Ok(all)
}

/// How charts stand beside each other in a figure or in a [`Subfigure`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gaps {
    /// Between two rows and between two columns, as a part of the height or width of a chart. `None` is the usual distance. What
    /// is written between two charts always has its room.
    pub between: [Option<f64>; 2],
    /// Left, above, right and below, as a part of the page: the least room from the edge to the charts.
    pub around: [Option<f64>; 4],
    /// The same, but to all that is written around the charts.
    pub outside: [f64; 4],
    /// In points, the least distance of what is written between two rows and between two columns. `None` is the usual one.
    pub apart: [Option<f64>; 2],
    /// The same as a part of the page, shared by all rows or columns.
    pub spread: [Option<f64>; 2],
    /// In points, the room between the edge of the page and all that is on it. `None` is the usual one.
    pub edge: Option<f64>,
}

/// A part of a figure that divides its own room: a grid within a cell, or a figure within a figure.
#[derive(Clone, Debug, Default)]
pub struct Subfigure {
    /// The panel that this one is in, or `None` for the figure itself.
    pub parent: Option<usize>,
    pub cell: Cell,
    /// The title over its charts.
    pub title: String,
    pub title_font: Font,
    pub title_align: Align,
    /// Under its charts, and left of them.
    pub labels: [String; 2],
    pub label_fonts: [Font; 2],
    /// The names in its charts, together over them or beside them.
    pub legend: Option<Legend>,
    pub spacing: Gaps,
    pub face: Option<Color>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grid_has_cells_of_its_sizes() {
        let grid = GridSpec {
            heights: vec![1.0, 3.0],
            widths: vec![2.0, 1.0, 1.0],
        };
        let cell = grid.cell(1..2, 0..2).unwrap();
        assert_eq!((cell.rows, cell.columns), ((0.25, 1.0), (0.0, 0.75)));
        assert!(grid.cell(0..1, 2..4).is_err() && grid.cell(1..1, 0..1).is_err());
        let wrong = GridSpec {
            heights: vec![0.0],
            widths: vec![1.0],
        };
        assert!(wrong.cell(0..1, 0..1).is_err());
    }

    #[test]
    fn patterns_are_rectangles() {
        let pattern = |rows: &[&str]| -> Vec<Vec<Option<char>>> {
            let name = |c| (c != '.').then_some(c);
            rows.iter().map(|r| r.chars().map(name).collect()).collect()
        };
        let all = tiles(&pattern(&["AB.", "CBD"])).unwrap();
        let names: String = all.iter().map(|t| t.0).collect();
        assert_eq!(names, "ABCD");
        assert_eq!(all[1].1.rows, 0..2);
        assert!(tiles(&pattern(&["AB", "BA"])).is_err());
        assert!(tiles(&pattern(&["AAB", "AB"])).is_err());
        assert!(tiles::<char>(&[]).is_err());
    }
}
