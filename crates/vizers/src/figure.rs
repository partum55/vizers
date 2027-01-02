use std::path::Path as FilePath;
use std::sync::Arc;

use crate::artists::{SharedBar, Text};
use crate::axes::{Align, Axes, Cell, Inset, Over, Places, Site, Spine, Through};
use crate::axis::{Axis, AxisSide, Mark};
use crate::backend::{About, FileFormat, Image};
use crate::color::Color;
use crate::divider::Divider;
use crate::error::{Error, Result};
use crate::font::Font;
use crate::geom::Rect;
use crate::grid::{Gaps, GridSpec, Subfigure, tiles};
use crate::layout::{self, Limits};
use crate::legend::Legend;
use crate::scale::{Scale, Warp};
use crate::scene::Scene;
use crate::space::View;
use crate::style::Style;
use crate::transform::{Affine, Transform};

/// Which charts of a grid have an axis together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Share {
    #[default]
    None,
    All,
    Rows,
    Columns,
}

/// What a file has that the figure does not say itself. Made step by step:
/// `Output::new().style(Style::dark()).paper()`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Output {
    /// Pixels per inch, in place of those of the figure.
    pub dpi: Option<f64>,
    /// Another style for this file.
    pub style: Option<Style>,
    pub background: Background,
    /// Of a JPEG, from 1 to 100.
    pub quality: Option<u8>,
    /// What the file says of itself, such as its `Title`: PDF, PNG and SVG can.
    pub info: Vec<(String, String)>,
}

/// What is behind the charts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Background {
    /// What the figure has: nothing, unless its [`face`](Figure::face) was set.
    #[default]
    Own,
    /// Nothing: the slide shows through.
    Clear,
    /// The colour of a slide that the style is made for.
    Paper,
    Color(Color),
}

impl Output {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn dpi(mut self, dpi: f64) -> Self {
        self.dpi = Some(dpi);
        self
    }

    pub fn style(mut self, style: Style) -> Self {
        self.style = Some(style);
        self
    }

    /// Puts the colour of a slide behind the charts.
    pub fn paper(mut self) -> Self {
        self.background = Background::Paper;
        self
    }

    pub fn background(mut self, color: Color) -> Self {
        self.background = Background::Color(color);
        self
    }

    /// What the file says of itself: `Output::new().info("Title", "Sales")`.
    pub fn info(mut self, key: impl Into<String>, words: impl Into<String>) -> Self {
        self.info.push((key.into(), words.into()));
        self
    }
}

/// A picture on the page, behind the charts.
#[derive(Clone, Debug, PartialEq)]
pub struct Pasted {
    pub image: Arc<Image>,
    /// How many pixels it is from the left and from the bottom of the page. There are [`dpi`](Figure::dpi) of them in an inch.
    pub at: [f64; 2],
    /// How much of it is seen, from 0 to 1.
    pub alpha: f64,
    /// Whether it is over the charts, and not behind them.
    pub over: bool,
}

/// A page with one or more charts.
#[derive(Clone, Debug)]
pub struct Figure {
    /// Width and height in inches.
    pub size: (f64, f64),
    /// Pixels per inch in a PNG.
    pub dpi: f64,
    pub style: Style,
    /// The title over all charts.
    pub title: String,
    pub title_font: Font,
    pub title_align: Align,
    /// Under all charts, and left of them.
    pub labels: [String; 2],
    pub label_fonts: [Font; 2],
    /// The names in all charts, together over them or beside them.
    pub legend: Option<Legend>,
    /// How the charts stand beside each other.
    pub spacing: Gaps,
    /// Whether limits that follow the data go on to the next mark.
    pub round_limits: bool,
    /// The colour behind all charts; `None` is transparent.
    pub face: Option<Color>,
    /// What is written on it, over the charts.
    pub texts: Vec<Text>,
    /// Holds what is on the page and in no chart, in parts of the page: `figure.sheet.add_patch(..)`. What has a `zorder` under
    /// zero is behind the charts.
    pub sheet: Axes,
    pub axes: Vec<Axes>,
    /// Colour bars beside several charts, or in charts of their own.
    pub bars: Vec<SharedBar>,
    /// Pictures behind the charts.
    pub pictures: Vec<Pasted>,
    /// Parts of the page that divide their own room.
    pub panels: Vec<Subfigure>,
    /// Rows and columns with sizes of their own.
    pub dividers: Vec<Divider>,
    /// Charts whose labels stand on one line with those of the charts in their row (`x`, 0) or in their column (`y`, 1).
    pub aligned: Vec<(usize, Vec<usize>)>,
}

impl Default for Figure {
    fn default() -> Self {
        Self {
            size: (6.4, 4.0),
            dpi: 200.0,
            style: Style::default(),
            title: String::new(),
            title_font: Font::default(),
            title_align: Align::Left,
            labels: Default::default(),
            label_fonts: Default::default(),
            legend: None,
            spacing: Gaps::default(),
            round_limits: false,
            face: None,
            texts: Vec::new(),
            sheet: Axes::default(),
            axes: Vec::new(),
            bars: Vec::new(),
            pictures: Vec::new(),
            panels: Vec::new(),
            dividers: Vec::new(),
            aligned: Vec::new(),
        }
    }
}

impl Figure {
    /// An empty page of 6.4 by 4 inches.
    pub fn new() -> Self {
        Self::default()
    }

    /// A page with a grid of charts, which [`ax`](Self::ax) counts row by row.
    pub fn subplots(rows: usize, columns: usize) -> Self {
        Self::in_grid(&GridSpec::new(rows, columns)).unwrap_or_default()
    }

    /// The same with rows and columns of their own sizes.
    pub fn in_grid(grid: &GridSpec) -> Result<Self> {
        let mut figure = Self::new();
        for r in 0..grid.heights.len() {
            for c in 0..grid.widths.len() {
                figure.add_axes(grid.cell(r..r + 1, c..c + 1)?);
            }
        }
        Ok(figure)
    }

    /// A page with a chart for each letter of a pattern, whose rows are lines: `"AAB\nCCB"`. They are counted in the order in
    /// which their letters come, and a point is an empty place.
    pub fn mosaic(pattern: &str) -> Result<Self> {
        let rows: Vec<Vec<Option<char>>> = pattern
            .split(['\n', ';'])
            .map(str::trim)
            .filter(|row| !row.is_empty())
            .map(|row| row.chars().map(|c| (c != '.').then_some(c)).collect())
            .collect();
        let tiles = tiles(&rows)?;
        let grid = GridSpec::new(rows.len(), rows[0].len());
        let mut figure = Self::new();
        for (_, tile) in tiles {
            figure.add_axes(grid.cell(tile.rows, tile.columns)?);
        }
        Ok(figure)
    }

    /// Another chart, in a cell of a [`GridSpec`] or at a [`Site`] of its own.
    pub fn add_axes(&mut self, place: impl Into<Site>) -> &mut Axes {
        self.axes.push(Axes {
            place: place.into(),
            ..Axes::default()
        });
        let last = self.axes.len() - 1;
        &mut self.axes[last]
    }

    /// Puts a picture on the page, pixel by pixel, with its left bottom corner so many pixels from that of the page.
    pub fn figimage(&mut self, image: Image, x: f64, y: f64) -> &mut Pasted {
        self.pictures.push(Pasted {
            image: Arc::new(image),
            at: [x, y],
            alpha: 1.0,
            over: false,
        });
        let last = self.pictures.len() - 1;
        &mut self.pictures[last]
    }

    /// Makes the page as large as a picture is with its pixels.
    pub fn fit(&mut self, image: &Image) -> &mut Self {
        self.size = (
            f64::from(image.width) / self.dpi,
            f64::from(image.height) / self.dpi,
        );
        self
    }

    /// A chart over chart `of`, at a rectangle in parts of it from its left top corner.
    pub fn inset(&mut self, of: usize, rect: Rect) -> Result<&mut Axes> {
        if of >= self.axes.len() {
            return Err(Error::value("the figure has no such chart to lie over"));
        }
        let (view, panel) = (self.axes[of].view, self.axes[of].panel);
        if matches!(view, View::Orbit(_)) {
            return Err(Error::value("a chart can't lie over one in space"));
        }
        let ax = self.add_axes(Site::Inset(Inset {
            of,
            rect,
            marked: false,
            look: Spine::default(),
        }));
        ax.panel = panel;
        Ok(ax)
    }

    /// Another part of the page that divides its own room, and its number. Charts are put into it by [`Axes::panel`].
    pub fn add_panel(&mut self, panel: Subfigure) -> Result<usize> {
        if panel.parent.is_some_and(|p| p >= self.panels.len()) {
            return Err(Error::value("the figure has no such panel"));
        }
        self.panels.push(panel);
        Ok(self.panels.len() - 1)
    }

    /// Whether a panel is another one or somewhere in it.
    pub(crate) fn is_within(&self, mut panel: Option<usize>, other: Option<usize>) -> bool {
        // No more steps than there are panels, since nothing stops one from being in itself.
        for _ in 0..=self.panels.len() {
            if panel == other {
                return true;
            }
            match panel.and_then(|i| self.panels.get(i)) {
                Some(p) => panel = p.parent,
                None => return false,
            }
        }
        false
    }

    /// Another place for a panel, with all that is in it.
    pub fn move_panel(&mut self, panel: usize, parent: Option<usize>, cell: Cell) -> Result<()> {
        let count = self.panels.len();
        if panel >= count || parent.is_some_and(|p| p >= count) {
            return Err(Error::value("the figure has no such panel"));
        }
        if self.is_within(parent, Some(panel)) {
            return Err(Error::value("a panel can't be in itself"));
        }
        self.panels[panel].parent = parent;
        self.panels[panel].cell = cell;
        Ok(())
    }

    /// The figure itself and its panels, in the order in which the layout comes to them.
    pub(crate) fn panels_in_order(&self) -> Vec<Option<usize>> {
        fn down(figure: &Figure, panel: Option<usize>, out: &mut Vec<Option<usize>>) {
            out.push(panel);
            for (i, p) in figure.panels.iter().enumerate() {
                if p.parent == panel {
                    down(figure, Some(i), out);
                }
            }
        }
        let mut out = Vec::new();
        down(self, None, &mut out);
        out
    }

    /// About how much of the page a chart has, across and down.
    pub(crate) fn part_of(&self, ax: &Axes) -> (f64, f64) {
        self.part_at(&ax.place, ax.panel)
    }

    /// The same for a place.
    pub(crate) fn part_at(&self, place: &Site, mut panel: Option<usize>) -> (f64, f64) {
        let size = |cell: Cell| (cell.columns.1 - cell.columns.0, cell.rows.1 - cell.rows.0);
        let (mut w, mut h) = match place {
            Site::Cell(cell) => size(*cell),
            Site::At(rect) => (rect.w, rect.h),
            Site::Inset(inset) => (0.5 * inset.rect.w, 0.5 * inset.rect.h),
            // The layout finds these from their lengths.
            Site::Anchored(_) | Site::Divided(_) => (0.3, 0.3),
        };
        for _ in 0..self.panels.len() {
            let Some(p) = panel.and_then(|i| self.panels.get(i)) else {
                break;
            };
            (w, h) = (w * size(p.cell).0, h * size(p.cell).1);
            panel = p.parent;
        }
        (w, h)
    }

    /// Another chart at a place of a grid, counted from 1 row by row, as in matplotlib's `add_subplot(2, 3, 1)`. A chart from one
    /// place to another is `add_subplot(2, 3, 1..=2)`.
    pub fn add_subplot(
        &mut self,
        rows: usize,
        columns: usize,
        place: impl Into<Places>,
    ) -> Result<&mut Axes> {
        Ok(self.add_axes(Cell::numbered(rows, columns, place)?))
    }

    /// Gives charts of the grid of [`subplots`](Self::subplots) their `x` axes together, and the numbers only to the lowest.
    pub fn sharex(&mut self, share: Share) -> &mut Self {
        self.share_grid(0, 0, share)
    }

    /// The same for `y`, where the numbers are only at the left.
    pub fn sharey(&mut self, share: Share) -> &mut Self {
        self.share_grid(0, 1, share)
    }

    /// The same for the grid that begins with chart `first`, along `x` (0) or `y` (1).
    pub fn share_grid(&mut self, first: usize, axis: usize, share: Share) -> &mut Self {
        let Some([rows, columns]) = self
            .axes
            .get(first)
            .and_then(|ax| ax.cell())
            .map(|c| c.grid)
        else {
            return self;
        };
        if share == Share::None || axis > 1 {
            return self;
        }
        for i in first..self.axes.len().min(first + rows * columns) {
            let Some(cell) = self.axes[i].cell() else {
                continue;
            };
            let of = match share {
                Share::Rows => cell.at[0] * columns,
                Share::Columns => cell.at[1],
                _ => 0,
            };
            self.share(i, first + of, axis);
            // The numbers once for each column or row that they hold for.
            let along = [Share::Columns, Share::Rows][axis];
            if !cell.is_outer(axis) && (share == Share::All || share == along) {
                self.axes[i].axis_mut(axis).hide_labels = true;
            }
        }
        self
    }

    /// Gives these charts one axis, along `x` (0) or `y` (1), with the numbers only at the edges of their grids.
    pub fn share_all(&mut self, charts: &[usize], axis: usize) -> &mut Self {
        for &i in charts {
            self.share(i, charts[0], axis);
            let ax = self.axes.get_mut(i);
            if let Some(ax) = ax.filter(|ax| ax.cell().is_some_and(|c| !c.is_outer(axis))) {
                ax.axis_mut(axis).hide_labels = true;
            }
        }
        self
    }

    /// The title over all charts.
    pub fn suptitle(&mut self, title: impl Into<String>) -> &mut Self {
        self.title = title.into();
        self
    }

    /// Gives a unit the same length along all three axes of a chart in space, as they are now.
    pub fn set_equal_box(&mut self, i: usize) -> Result<&mut Self> {
        self.set_equal_axes(i, [true; 3])
    }

    /// The same for some of the axes: the box is as long along the others as it is beside these when nothing was set.
    pub fn set_equal_axes(&mut self, i: usize, which: [bool; 3]) -> Result<&mut Self> {
        let ends = self.ends().get(i).copied().unwrap_or([(0.0, 1.0); 3]);
        let long = ends.map(|(a, b)| (b - a).abs());
        let usual = crate::space::Camera::default().sides;
        let across = |sides: [f64; 3]| {
            let all = (0..3).filter(|k| which[*k]).map(|k| sides[k] * sides[k]);
            all.sum::<f64>().sqrt()
        };
        let scale = across(long) / across(usual);
        let side = |k: usize| if which[k] { long[k] } else { usual[k] * scale };
        self.ax(i).set_box_aspect([0, 1, 2].map(side))?;
        Ok(self)
    }

    /// The chart with this number, from 0.
    ///
    /// # Panics
    ///
    /// If there are not so many; [`axes`](Self::axes) can be asked without.
    pub fn ax(&mut self, i: usize) -> &mut Axes {
        self.go_on(i);
        &mut self.axes[i]
    }

    /// Lets the colours of charts that lie over each other follow one another.
    pub fn go_on(&mut self, i: usize) {
        let under = |k: usize| {
            self.axes
                .get(k)
                .map(|ax| ax.over.as_ref().map_or(k, |o| o.of))
        };
        let Some(own) = under(i) else { return };
        let all = (0..self.axes.len()).filter(|k| *k != i && under(*k) == Some(own));
        for k in all.collect::<Vec<_>>() {
            self.axes[k].settle();
            let next = self.axes[k].next_series;
            let own = &mut self.axes[i].next_series;
            *own = next.max(*own);
        }
    }

    /// A chart over chart `of`, with the same `x` and a `y` of its own at the right. Gives its number.
    pub fn twin_x(&mut self, of: usize) -> Result<usize> {
        self.lay_over(of, 1, None)
    }

    /// The same with a `y` in common and an `x` of its own above.
    pub fn twin_y(&mut self, of: usize) -> Result<usize> {
        self.lay_over(of, 0, None)
    }

    /// The `x` axis of chart `of` in other units, above it: Fahrenheit beside Celsius. `warp` goes from the numbers of the chart
    /// to those of the new axis. Gives the number of an axes that has nothing but this axis.
    pub fn second_x(&mut self, of: usize, warp: Warp) -> Result<usize> {
        self.lay_over(of, 0, Some(warp))
    }

    /// The same for `y`, at the right.
    pub fn second_y(&mut self, of: usize, warp: Warp) -> Result<usize> {
        self.lay_over(of, 1, Some(warp))
    }

    /// A chart over chart `of`, in the same place. It has an axis for itself along `x` and along `y` where `own` says so, and else that
    /// of the other one. Its data goes through `by` to the numbers of the other chart; its axes then show where that is in its
    /// own numbers if `numbers` says so, which makes sense where each axis goes with one side. Gives its number.
    pub fn lay_through(
        &mut self,
        of: usize,
        own: [bool; 2],
        by: Option<Transform>,
        numbers: bool,
    ) -> Result<usize> {
        let under = (self.axes.get(of)).ok_or_else(|| Error::value("there is no such chart"))?;
        if under.view != View::Flat || under.projection.is_some() {
            return Err(Error::value(
                "only a flat chart can have another one in its numbers",
            ));
        }
        if under.over.is_some() {
            return Err(Error::value(
                "take the chart at the bottom, and not one that lies over it",
            ));
        }
        let mut ax = Axes {
            place: under.place.clone(),
            panel: under.panel,
            next_series: under.next_series,
            over: Some(Over {
                of,
                axis: match own {
                    [true, false] => 0,
                    [false, true] => 1,
                    [false, false] => 2,
                    [true, true] => 3,
                },
                warp: None,
            }),
            through: by.map(|by| Through {
                by,
                own_numbers: numbers,
            }),
            hide_axes: true,
            ..Axes::default()
        };
        if ax.through.is_none() {
            let [x, y] = own.map(|own| (!own).then_some(of));
            ax.share = [x, y, None];
        }
        self.axes.push(ax);
        Ok(self.axes.len() - 1)
    }

    fn lay_over(&mut self, of: usize, axis: usize, warp: Option<Warp>) -> Result<usize> {
        let under = (self.axes.get(of)).ok_or_else(|| Error::value("there is no such chart"))?;
        if under.view != crate::space::View::Flat {
            return Err(Error::value("only a flat chart can have a second axis"));
        }
        // Over the one at the bottom, whichever of them was asked.
        let base = match &under.over {
            Some(over) if over.warp.is_none() => over.of,
            Some(_) => return Err(Error::value("a second axis can't have one of its own")),
            None => of,
        };
        let shared = 1 - axis;
        let own = Axis {
            side: AxisSide::Far,
            ..Axis::default()
        };
        let other = Axis {
            side: AxisSide::None,
            names: under.axis(shared).names.clone(),
            ..Axis::default()
        };
        let (x, y) = if axis == 0 {
            (own, other)
        } else {
            (other, own)
        };
        let mut ax = Axes {
            x,
            y,
            place: under.place.clone(),
            panel: under.panel,
            next_series: under.next_series,
            over: Some(Over {
                of: base,
                axis,
                warp,
            }),
            ..Axes::default()
        };
        ax.share[shared] = Some(of);
        if ax.over.as_ref().is_some_and(|o| o.warp.is_some()) {
            // It belongs to the chart that was asked, and not to the one under that.
            ax.over = ax.over.map(|o| Over { of, ..o });
            ax.share[axis] = Some(of);
        }
        self.axes.push(ax);
        Ok(self.axes.len() - 1)
    }

    /// The charts that lie over this one.
    pub(crate) fn over(&self, base: usize) -> Vec<&Axes> {
        let over = (0..self.axes.len()).filter(|i| *i != base && self.base(*i) == base);
        over.map(|i| &self.axes[i]).collect()
    }

    /// The chart at the bottom of those that lie over each other.
    pub(crate) fn base(&self, mut i: usize) -> usize {
        for _ in 0..self.axes.len() {
            match &self.axes[i].over {
                Some(over) if over.of < self.axes.len() && over.of != i => i = over.of,
                _ => break,
            }
        }
        i
    }

    /// Whether chart `i` is chart `other`, or has its place from that.
    pub(crate) fn stands_in(&self, mut i: usize, other: usize) -> bool {
        for _ in 0..=self.axes.len() {
            i = self.base(i);
            match self.axes[i].place {
                _ if i == other => return true,
                Site::Inset(Inset { of, .. }) if of < self.axes.len() => i = of,
                _ => return false,
            }
        }
        false
    }

    /// The chart whose place on the page chart `i` has.
    pub(crate) fn under(&self, i: usize) -> &Axes {
        &self.axes[self.base(i)]
    }

    /// Gives chart `i` the limits of chart `of` too, along `x` (0), `y` (1) or `z` (2).
    pub fn share(&mut self, i: usize, of: usize, axis: usize) {
        if i >= self.axes.len() || of >= self.axes.len() {
            return;
        }
        // If that one has its limits from this one already, they have one axis.
        let mut leader = Some(of);
        while let Some(known) = leader {
            if known == i {
                return;
            }
            leader = self.axes[known].share[axis];
        }
        self.axes[i].share[axis] = Some(of);
    }

    /// The figure as shapes, in its own style.
    pub fn scene(&self) -> Scene {
        self.scene_in(&self.style)
    }

    /// The figure as shapes, in another style.
    pub fn scene_in(&self, style: &Style) -> Scene {
        let limits = self.limits(style);
        layout::scenes(&[(self, &limits)], style)
            .pop()
            .unwrap_or_default()
    }

    /// Gives an axis of chart `i`, 0 for `x`, a scale: in all charts that have it together.
    pub fn set_scale(&mut self, i: usize, axis: usize, scale: Scale) -> &mut Self {
        self.on_axis(i, axis, |axis| axis.scale = scale.clone())
    }

    /// Changes an axis of chart `i`, 0 for `x`, in all charts that have it together: `figure.on_axis(0, 0, |x| x.ticks = ...)`.
    pub fn on_axis(&mut self, i: usize, axis: usize, change: impl Fn(&mut Axis)) -> &mut Self {
        if i < self.axes.len() {
            for k in layout::together(self, i, axis) {
                change(self.axes[k].axis_mut(axis));
            }
        }
        self
    }

    /// The marks along an axis of chart `i`, 0 for `x`, as they are drawn.
    pub fn marks(&self, i: usize, axis: usize) -> Vec<Mark> {
        layout::marks(self, &self.limits(&self.style), &self.style, i, axis)
    }

    /// Where the data of each chart is on the page, in points.
    pub fn places(&self) -> Vec<Rect> {
        layout::places(self, &self.limits(&self.style), &self.style)
    }

    /// Where the colour bar beside chart `chart` is that belongs to its artist `i`, in points.
    pub fn bar_place(&self, chart: usize, i: usize) -> Option<Rect> {
        layout::bar_place(self, &self.limits(&self.style), &self.style, chart, i)
    }

    /// Where points come to on their way through a transform, in pixels from the left lower corner of the page. What has no
    /// place there is not a number.
    pub fn follow(&self, transform: &Transform, mut points: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
        self.ask(|whole| {
            whole.follow(transform, &mut points);
            points
        })
        .unwrap_or_default()
    }

    /// What a transform does here, if that is the same everywhere.
    pub fn matrix(&self, transform: &Transform) -> Option<Affine> {
        self.ask(|whole| whole.matrix(transform)).flatten()
    }

    /// The box around an artist of a chart, or around one on the [`sheet`](Self::sheet), in points from the left top corner.
    pub fn box_of(&self, chart: Option<usize>, artist: usize) -> Option<Rect> {
        self.ask(|whole| whole.box_of(chart, artist)).flatten()
    }

    /// The same for words that are written on the figure itself.
    pub fn box_of_text(&self, text: usize) -> Option<Rect> {
        self.ask(|whole| whole.box_of_text(text)).flatten()
    }

    /// The box around the number that an axis of a flat chart has at a value: 0 is `x` and 1 is `y`.
    pub fn box_of_number(&self, chart: usize, axis: usize, value: f64) -> Option<Rect> {
        let number = |whole: &layout::Whole| whole.box_of_number(chart, axis, value);
        self.ask(number).flatten()
    }

    fn ask<T>(&self, question: impl FnOnce(&layout::Whole) -> T) -> Option<T> {
        layout::ask(self, &self.limits(&self.style), &self.style, question)
    }

    /// The figure as shapes, as a file with this has it.
    pub fn render(&self, output: &Output) -> Scene {
        let style = output.style.as_ref().unwrap_or(&self.style);
        let mut scene = self.scene_in(style);
        scene.background = match output.background {
            Background::Own => scene.background,
            Background::Clear => None,
            Background::Paper => scene.background.or(Some(style.paper)),
            Background::Color(color) => Some(color).filter(|c| c.a > 0),
        };
        scene
    }

    /// The bytes of a file.
    pub fn to_bytes(&self, format: FileFormat, output: &Output) -> Result<Vec<u8>> {
        let about = About {
            quality: output.quality,
            info: output.info.clone(),
        };
        self.render(output)
            .to_bytes(format, output.dpi.unwrap_or(self.dpi), &about)
    }

    /// Writes a file like [`save`](Self::save), in another style, on a background or with other pixels:
    /// `figure.save_as("slide.png", &Output::new().style(Style::dark()).paper())`.
    pub fn save_as(&self, path: impl AsRef<FilePath>, output: &Output) -> Result<()> {
        let path = path.as_ref();
        let bytes = self.to_bytes(FileFormat::of(path)?, output)?;
        Ok(std::fs::write(path, bytes)?)
    }

    /// Where the `x`, `y` and `z` axes of each chart end.
    pub fn ends(&self) -> Vec<[(f64, f64); 3]> {
        self.limits(&self.style).iter().map(|l| l.ends).collect()
    }

    pub(crate) fn limits(&self, style: &Style) -> Vec<Limits> {
        layout::limits(self, style)
    }

    /// Writes a file of the kind that its name ends in: see [`FileFormat`]. The background is transparent where the format can
    /// be; for another, see [`save_as`](Self::save_as).
    pub fn save(&self, path: impl AsRef<FilePath>) -> Result<()> {
        self.save_as(path, &Output::new())
    }
}
