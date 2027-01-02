//! Charts of tables: `table.vizers().line("month", "sales")?.by("city")?.save("chart.png")?`.
//!
//! A table is anything that gives its columns by name as [`Data`]: [`Columns`], or a `DataFrame` with the feature `polars`. The
//! chart says what goes along its axes and which color belongs to which group by the names of the columns.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::Path;

use crate::artists::{HistLook, Pie, Shaded};
use crate::axes::Axes;
use crate::axis::Axis;
use crate::calendar::Date;
use crate::color::Paint;
use crate::data::{Bins, Data};
use crate::error::{Error, Result};
use crate::figure::Figure;
use crate::stat::{Baseline, Counting, histograms};
use crate::style::Style;

/// Something with columns by name.
pub trait Tabular {
    /// The names of all columns, in their order.
    fn names(&self) -> Vec<String>;

    /// A column by its name.
    fn column(&self, name: &str) -> Result<Data>;

    /// Whether a column holds numbers.
    fn is_numeric(&self, name: &str) -> bool {
        matches!(self.column(name), Ok(Data::Numbers(_)))
    }

    /// Whether the 1 and 0 of a column stand for yes and no. They are words where they part a table into groups.
    fn is_yes_or_no(&self, _name: &str) -> bool {
        false
    }

    /// The order of the names in a column that has one, such as of sizes or months. Others stand as they come.
    fn order(&self, _name: &str) -> Option<&[String]> {
        None
    }

    /// Charts of this table.
    fn vizers(&self) -> Charts<'_>
    where
        Self: Sized,
    {
        Charts { table: self }
    }
}

/// A table of your own: names, and data of one length.
///
/// ```
/// use vizers::{Columns, Tabular};
///
/// let sales = Columns::new([
///     ("month", ["Jan", "Feb", "Jan", "Feb"].into()),
///     ("city", ["Kyiv", "Kyiv", "Lviv", "Lviv"].into()),
///     ("sold", [12, 18, 9, 21].into()),
/// ])?;
/// let figure = sales.vizers().bar("month", "sold")?.by("city")?.figure()?;
/// # Ok::<(), vizers::Error>(())
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Columns {
    columns: Vec<(String, Data)>,
    orders: Vec<(String, Vec<String>)>,
    yes_or_no: Vec<String>,
}

impl Columns {
    pub fn new<S: Into<String>>(columns: impl IntoIterator<Item = (S, Data)>) -> Result<Self> {
        let columns: Vec<(String, Data)> =
            columns.into_iter().map(|(n, d)| (n.into(), d)).collect();
        for (i, (name, data)) in columns.iter().enumerate() {
            let (first, longest) = (&columns[0].0, columns[0].1.len());
            if data.len() != longest {
                let n = data.len();
                return Err(Error::value(format!(
                    "{first:?} has {longest} values and {name:?} has {n}: the columns of a table are of one length"
                )));
            }
            if columns[..i].iter().any(|c| c.0 == *name) {
                return Err(Error::value(format!("the table has two columns {name:?}")));
            }
        }
        Ok(Self {
            columns,
            ..Self::default()
        })
    }

    /// Says in which order the names of a column stand.
    pub fn ordered<S: Into<String>>(
        mut self,
        column: &str,
        names: impl IntoIterator<Item = S>,
    ) -> Self {
        let names = names.into_iter().map(Into::into).collect();
        self.orders.push((column.into(), names));
        self
    }

    /// Says that the 1 and 0 of a column stand for yes and no.
    pub fn yes_or_no(mut self, column: &str) -> Self {
        self.yes_or_no.push(column.into());
        self
    }
}

impl Tabular for Columns {
    fn names(&self) -> Vec<String> {
        self.columns.iter().map(|c| c.0.clone()).collect()
    }

    fn column(&self, name: &str) -> Result<Data> {
        let found = self.columns.iter().find(|c| c.0 == name);
        found
            .map(|c| c.1.clone())
            .ok_or_else(|| missing(self, name))
    }

    fn is_yes_or_no(&self, name: &str) -> bool {
        self.yes_or_no.iter().any(|n| n == name)
    }

    fn order(&self, name: &str) -> Option<&[String]> {
        let found = self.orders.iter().find(|o| o.0 == name)?;
        Some(&found.1)
    }
}

/// What to say of a column that there is not.
pub(crate) fn missing(table: &dyn Tabular, name: &str) -> Error {
    let names: Vec<String> = (table.names().iter().map(|n| format!("{n:?}"))).collect();
    Error::value(format!(
        "the table has no column {name:?}: it has {}",
        names.join(", ")
    ))
}

/// The columns whose values a chart shows: one name, several, or [`Values::Numeric`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Values {
    Named(Vec<String>),
    /// All columns of numbers that are not something else in the chart.
    Numeric,
}

impl From<&str> for Values {
    fn from(name: &str) -> Self {
        Self::Named(vec![name.into()])
    }
}

impl From<String> for Values {
    fn from(name: String) -> Self {
        Self::Named(vec![name])
    }
}

impl From<Vec<String>> for Values {
    fn from(names: Vec<String>) -> Self {
        Self::Named(names)
    }
}

impl From<&[&str]> for Values {
    fn from(names: &[&str]) -> Self {
        Self::Named(names.iter().map(|n| (*n).into()).collect())
    }
}

impl<const N: usize> From<[&str; N]> for Values {
    fn from(names: [&str; N]) -> Self {
        names.as_slice().into()
    }
}

/// The kinds of charts that a table can be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableKind {
    Line,
    Scatter,
    Area,
    Bar,
    /// Bars that lie, the first one on top.
    Barh,
    Hist,
    Boxplot,
    Violinplot,
    Pie,
}

/// What [`Tabular::vizers`] gives: a function for each kind of chart.
#[derive(Clone, Copy)]
pub struct Charts<'a> {
    table: &'a dyn Tabular,
}

impl<'a> Charts<'a> {
    /// A chart of this kind. `x` is what the values are for, and `None` counts the rows.
    pub fn chart<'n>(
        self,
        kind: TableKind,
        x: impl Into<Option<&'n str>>,
        y: impl Into<Values>,
    ) -> Result<TableChart<'a>> {
        let x = x.into().map(String::from);
        let y = y.into();
        let chart = TableChart {
            table: self.table,
            kind,
            x,
            y,
            by: None,
            stacked: None,
            in_order: false,
            legend: None,
            bins: Bins::Count(10),
            density: false,
            colors: Vec::new(),
            style: None,
            title: String::new(),
        };
        // What is misspelled is told at once.
        for name in chart.x.iter().chain(chart.named()) {
            chart.check(name)?;
        }
        Ok(chart)
    }

    /// Lines, each from left to right.
    pub fn line<'n>(
        self,
        x: impl Into<Option<&'n str>>,
        y: impl Into<Values>,
    ) -> Result<TableChart<'a>> {
        self.chart(TableKind::Line, x, y)
    }

    /// Points. By a column of many different numbers they are shades, with a bar that says which is which.
    pub fn scatter<'n>(
        self,
        x: impl Into<Option<&'n str>>,
        y: impl Into<Values>,
    ) -> Result<TableChart<'a>> {
        self.chart(TableKind::Scatter, x, y)
    }

    /// Areas on each other, or with `stacked(false)` over each other.
    pub fn area<'n>(
        self,
        x: impl Into<Option<&'n str>>,
        y: impl Into<Values>,
    ) -> Result<TableChart<'a>> {
        self.chart(TableKind::Area, x, y)
    }

    /// Bars, those of several groups beside each other or `stacked(true)`.
    pub fn bar<'n>(
        self,
        x: impl Into<Option<&'n str>>,
        y: impl Into<Values>,
    ) -> Result<TableChart<'a>> {
        self.chart(TableKind::Bar, x, y)
    }

    /// Bars that lie: names at the left from the first one down, and values across.
    pub fn barh<'n>(
        self,
        names: impl Into<Option<&'n str>>,
        values: impl Into<Values>,
    ) -> Result<TableChart<'a>> {
        self.chart(TableKind::Barh, names, values)
    }

    /// How often values are in each of some bins. Names are counted one by one.
    pub fn hist(self, values: impl Into<Values>) -> Result<TableChart<'a>> {
        self.chart(TableKind::Hist, None, values)
    }

    /// A box for each name in `x`, or for each column of values.
    pub fn boxplot<'n>(
        self,
        x: impl Into<Option<&'n str>>,
        y: impl Into<Values>,
    ) -> Result<TableChart<'a>> {
        self.chart(TableKind::Boxplot, x, y)
    }

    /// The same with violins.
    pub fn violinplot<'n>(
        self,
        x: impl Into<Option<&'n str>>,
        y: impl Into<Values>,
    ) -> Result<TableChart<'a>> {
        self.chart(TableKind::Violinplot, x, y)
    }

    /// Shares of a whole, with their names and percents.
    pub fn pie(self, names: &str, values: &str) -> Result<TableChart<'a>> {
        self.chart(TableKind::Pie, names, values)
    }
}

/// A chart of a table that is not drawn yet.
#[derive(Clone)]
pub struct TableChart<'a> {
    table: &'a dyn Tabular,
    kind: TableKind,
    x: Option<String>,
    y: Values,
    by: Option<String>,
    stacked: Option<bool>,
    in_order: bool,
    legend: Option<bool>,
    bins: Bins,
    density: bool,
    colors: Vec<(Option<String>, Paint)>,
    style: Option<Style>,
    title: String,
}

/// More groups than this are not named, unless the legend is asked for.
const NAMED: usize = 20;
/// More different numbers than this are shades and not groups.
const GROUPS: usize = 12;
/// What a group is called that has no name.
const NAMELESS: &str = "—";

/// Rows of a table that belong together.
struct Group {
    name: String,
    rows: Vec<usize>,
}

/// One colour of the chart: a value for each of its rows.
struct Series {
    name: String,
    /// The rows that the values are of.
    rows: Vec<usize>,
    values: Data,
}

impl TableChart<'_> {
    /// Parts the table by this column: a colour for each of its values, and their names in the legend.
    pub fn by(mut self, column: &str) -> Result<Self> {
        self.check(column)?;
        self.by = Some(column.into());
        Ok(self)
    }

    /// Whether bars, areas and histograms of several groups stand on each other. Areas do by themselves.
    pub fn stacked(mut self, stacked: bool) -> Self {
        self.stacked = Some(stacked);
        self
    }

    /// Joins the points of a line as the rows follow, and not from left to right.
    pub fn in_order(mut self) -> Self {
        self.in_order = true;
        self
    }

    /// Whether there is a legend. By itself there is one for 2 to 20 groups.
    pub fn legend(mut self, legend: bool) -> Self {
        self.legend = Some(legend);
        self
    }

    /// The bins of a histogram: 10 at first.
    pub fn bins(mut self, bins: Bins) -> Self {
        self.bins = bins;
        self
    }

    /// Makes the area of each histogram 1.
    pub fn density(mut self) -> Self {
        self.density = true;
        self
    }

    /// Colours for the groups, in their order and from the start again if there are fewer.
    pub fn colors<P: Into<Paint>>(mut self, colors: impl IntoIterator<Item = P>) -> Self {
        self.colors.retain(|c| c.0.is_some());
        let colors = colors.into_iter().map(|c| (None, c.into()));
        self.colors.extend(colors);
        self
    }

    /// The colour of the group with this name.
    pub fn color_of(mut self, group: impl Into<String>, color: impl Into<Paint>) -> Self {
        self.colors.push((Some(group.into()), color.into()));
        self
    }

    /// The style of the figure that [`figure`](Self::figure) makes.
    pub fn style(mut self, style: Style) -> Self {
        self.style = Some(style);
        self
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// A figure with this chart.
    pub fn figure(&self) -> Result<Figure> {
        let mut figure = Figure::subplots(1, 1);
        if let Some(style) = &self.style {
            figure.style = style.clone();
        }
        self.draw(figure.ax(0))?;
        Ok(figure)
    }

    /// Writes this chart into a file of the kind that its name ends in.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<()> {
        self.figure()?.save(path)
    }

    /// Draws it into a chart that there is, and gives the numbers of its artists.
    pub fn draw(&self, ax: &mut Axes) -> Result<Range<usize>> {
        ax.settle();
        let (first, axes) = (ax.artists.len(), (ax.x.clone(), ax.y.clone()));
        let named = self.draw_kind(ax).inspect_err(|_| {
            // Half a chart is worse than none.
            ax.artists.truncate(first);
            (ax.x, ax.y) = axes;
        })?;
        ax.settle();
        if !self.title.is_empty() {
            ax.title.clone_from(&self.title);
        }
        if self.legend.unwrap_or((1..=NAMED).contains(&named)) && named > 0 {
            let title = self.title_of_groups();
            ax.legend().title = title;
        }
        Ok(first..ax.artists.len())
    }

    /// Gives how many groups have a name.
    fn draw_kind(&self, ax: &mut Axes) -> Result<usize> {
        match self.kind {
            TableKind::Line => self.draw_lines(ax),
            TableKind::Scatter => self.draw_points(ax),
            TableKind::Area => self.draw_areas(ax),
            TableKind::Bar | TableKind::Barh => self.draw_bars(ax),
            TableKind::Hist => self.draw_hist(ax),
            TableKind::Boxplot | TableKind::Violinplot => self.draw_bodies(ax),
            TableKind::Pie => self.draw_pie(ax),
        }
    }

    // ------------------------------------------------------------------------------------------------ reading

    fn check(&self, name: &str) -> Result<()> {
        if self.table.names().iter().any(|n| n == name) {
            return Ok(());
        }
        Err(missing(self.table, name))
    }

    /// The columns of values that were named.
    fn named(&self) -> &[String] {
        match &self.y {
            Values::Named(names) => names,
            Values::Numeric => &[],
        }
    }

    fn values(&self) -> Result<Vec<String>> {
        let names = match &self.y {
            Values::Named(names) => names.clone(),
            Values::Numeric => {
                let other = |n: &String| self.x.as_ref() != Some(n) && self.by.as_ref() != Some(n);
                let names = self.table.names().into_iter().filter(other);
                names
                    .filter(|n| self.table.is_numeric(n) && !self.table.is_yes_or_no(n))
                    .collect()
            }
        };
        if names.is_empty() {
            return Err(Error::value("the table has no column of numbers to show"));
        }
        Ok(names)
    }

    fn rows(&self) -> Result<usize> {
        Ok(match self.values()?.first() {
            Some(name) => self.table.column(name)?.len(),
            None => 0,
        })
    }

    /// Numbers, or an error that says what the column has in their place.
    fn numbers(&self, name: &str, data: Data) -> Result<Vec<f64>> {
        let found = match data {
            Data::Numbers(v) => return Ok(v),
            Data::Names(_) => "names",
            Data::Dates(..) => "dates",
        };
        Err(Error::value(format!(
            "{name:?} holds {found}, and this chart needs numbers there"
        )))
    }

    /// A column whose values part a table: 1 and 0 for yes and no are words.
    fn parting(&self, name: &str) -> Result<Data> {
        let data = self.table.column(name)?;
        let Data::Numbers(v) = &data else {
            return Ok(data);
        };
        if !self.table.is_yes_or_no(name) {
            return Ok(data);
        }
        let word = |v: &f64| match *v {
            0.0 => "false",
            1.0 => "true",
            _ => "",
        };
        Ok(Data::Names(v.iter().map(|v| word(v).into()).collect()))
    }

    /// What goes along `x`, or the numbers of the rows.
    fn along(&self) -> Result<Data> {
        match &self.x {
            Some(x) if self.stands_on_names() => self.parting(x),
            Some(x) => self.table.column(x),
            None => Ok(Data::Numbers((0..self.rows()?).map(|i| i as f64).collect())),
        }
    }

    fn stands_on_names(&self) -> bool {
        use TableKind::{Bar, Barh, Boxplot, Pie, Violinplot};
        matches!(self.kind, Bar | Barh | Boxplot | Violinplot | Pie)
    }

    /// The groups of a column: names as they come, numbers and dates from the least on.
    fn groups(&self, name: &str) -> Result<Vec<Group>> {
        Ok(match self.parting(name)? {
            Data::Names(names) => {
                let mut known: HashMap<&str, usize> = HashMap::new();
                let mut groups: Vec<Group> = Vec::new();
                for (row, name) in names.iter().enumerate() {
                    let i = *known.entry(name).or_insert_with(|| {
                        let name = if name.is_empty() { NAMELESS } else { name };
                        let (name, rows) = (name.into(), Vec::new());
                        groups.push(Group { name, rows });
                        groups.len() - 1
                    });
                    groups[i].rows.push(row);
                }
                if let Some(order) = self.table.order(name) {
                    let place = |g: &Group| order.iter().position(|n| *n == g.name);
                    groups.sort_by_key(|g| place(g).unwrap_or(order.len()));
                }
                groups
            }
            Data::Numbers(v) => numbered(&v, |v| format!("{v}")),
            Data::Dates(days, _) => {
                let whole = days.iter().all(|d| !d.is_finite() || d.fract() == 0.0);
                let pattern = if whole { "%Y-%m-%d" } else { "%Y-%m-%d %H:%M" };
                numbered(&days, |d| Date::from_days(d).format(pattern))
            }
        })
    }

    /// The name over the legend: that of the column, where the groups are numbers that say nothing alone.
    fn title_of_groups(&self) -> String {
        let by = self.by.as_ref().filter(|by| {
            self.table.is_yes_or_no(by) || !matches!(self.table.column(by), Ok(Data::Names(_)))
        });
        by.cloned().unwrap_or_default()
    }

    /// What has a colour of its own: the groups of one column of values, or the columns.
    fn series(&self) -> Result<Vec<Series>> {
        let names = self.values()?;
        let Some(by) = &self.by else {
            let one = names.len() == 1;
            let series = names.into_iter().map(|name| {
                let values = self.table.column(&name)?;
                Ok(Series {
                    name: if one { String::new() } else { name },
                    rows: (0..values.len()).collect(),
                    values,
                })
            });
            return series.collect();
        };
        let [name] = names.as_slice() else {
            return Err(Error::value(format!(
                "by {by:?} there is one column of values, and not {}",
                names.len()
            )));
        };
        let values = self.table.column(name)?;
        let mut groups = self.groups(by)?;
        // The rows of a table that was grouped may come in any order, and a colour must not change with it.
        if self.table.order(by).is_none() && matches!(self.parting(by)?, Data::Names(_)) {
            groups.sort_by_cached_key(|g| (g.name == NAMELESS, alphabet(&g.name)));
        }
        let groups = groups.into_iter().map(|group| Series {
            name: group.name,
            values: some(&values, &group.rows),
            rows: group.rows,
        });
        Ok(groups.collect())
    }

    /// The colour that was asked for a group.
    fn color(&self, i: usize, name: &str) -> Option<Paint> {
        let of = |c: &&(Option<String>, Paint)| c.0.as_deref() == Some(name);
        if let Some(own) = self.colors.iter().rev().find(of) {
            return Some(own.1);
        }
        let turns: Vec<Paint> = (self.colors.iter().filter(|c| c.0.is_none()))
            .map(|c| c.1)
            .collect();
        (!turns.is_empty()).then(|| turns[i % turns.len()])
    }

    /// Checks that who has a colour is there.
    fn check_colors<'n>(&self, names: impl Iterator<Item = &'n str> + Clone) -> Result<()> {
        for group in self.colors.iter().filter_map(|c| c.0.as_deref()) {
            if !names.clone().any(|n| n == group) {
                let names: Vec<String> = names.map(|n| format!("{n:?}")).collect();
                return Err(Error::value(format!(
                    "there is no {group:?} to colour: there are {}",
                    names.join(", ")
                )));
            }
        }
        Ok(())
    }

    /// Writes the names of the columns at axes that have none.
    fn name_axes(&self, ax: &mut Axes, x: Option<&str>, y: &[String]) {
        let one = match y {
            [one] => Some(one.as_str()),
            _ => None,
        };
        for (axis, name) in [(&mut ax.x, x), (&mut ax.y, one)] {
            if axis.label.is_empty() {
                axis.label = name.unwrap_or_default().into();
            }
        }
    }

    // ------------------------------------------------------------------------------------------------ drawing

    /// Places along `x` for all rows, and the series.
    fn placed(&self, axis: &mut Axis) -> Result<(Vec<f64>, Vec<Series>)> {
        let series = self.series()?;
        self.check_colors(series.iter().map(|s| s.name.as_str()))?;
        self.put_in_order(axis, self.x.as_deref())?;
        Ok((axis.place(self.along()?), series))
    }

    /// Puts the names of a column that has an order on their axis in that order.
    fn put_in_order(&self, axis: &mut Axis, name: Option<&str>) -> Result<()> {
        let Some(name) = name.filter(|name| self.table.order(name).is_some()) else {
            return Ok(());
        };
        if let Data::Names(names) = self.parting(name)? {
            let there: HashSet<String> = names.into_iter().collect();
            let order = self.table.order(name).unwrap_or_default().iter();
            let order = order.filter(|n| there.contains(*n)).cloned().collect();
            axis.place(Data::Names(order));
        }
        Ok(())
    }

    fn draw_lines(&self, ax: &mut Axes) -> Result<usize> {
        let (at, series) = self.placed(&mut ax.x)?;
        for (i, one) in series.iter().enumerate() {
            let y = ax.y.place(one.values.clone());
            let mut points: Vec<(f64, f64)> = one.rows.iter().map(|&r| at[r]).zip(y).collect();
            if !self.in_order && !points.is_sorted_by(|a, b| a.0 <= b.0) {
                points.sort_by(|a, b| a.0.total_cmp(&b.0));
            }
            let (x, y): (Vec<f64>, Vec<f64>) = points.into_iter().unzip();
            let line = ax.plot(x, y)?.label(&one.name);
            if let Some(color) = self.color(i, &one.name) {
                line.color(color);
            }
        }
        self.name_axes(ax, self.x.as_deref(), &self.values()?);
        Ok(named(&series))
    }

    fn draw_points(&self, ax: &mut Axes) -> Result<usize> {
        let values = self.values()?;
        let shades = match (&self.by, values.as_slice()) {
            (Some(by), [value]) if !self.table.is_yes_or_no(by) => {
                let column = self.table.column(by)?;
                match column {
                    Data::Numbers(v) if are_many(&v) => Some((by, v, value)),
                    _ => None,
                }
            }
            _ => None,
        };
        let named = if let Some((by, shades, value)) = shades {
            let at = ax.x.place(self.along()?);
            let y = ax.y.place(self.table.column(value)?);
            let points = ax.scatter(at, y)?;
            points.set_numbers(shades)?;
            points.colorbar().label = by.clone();
            0
        } else {
            let (at, series) = self.placed(&mut ax.x)?;
            for (i, one) in series.iter().enumerate() {
                let y = ax.y.place(one.values.clone());
                let x: Vec<f64> = one.rows.iter().map(|&r| at[r]).collect();
                let points = ax.scatter(x, y)?.label(&one.name);
                if let Some(color) = self.color(i, &one.name) {
                    points.color(color);
                }
            }
            named(&series)
        };
        self.name_axes(ax, self.x.as_deref(), &values);
        Ok(named)
    }

    /// The places that there are from the least on, and the values of each series there: NaN where it has none.
    fn on_places(&self, at: &[f64], series: &[Series]) -> Result<(Vec<f64>, Vec<Vec<f64>>)> {
        // There is no minus before a zero, so that it is one place.
        let finite = at.iter().filter(|v| v.is_finite()).map(|v| v + 0.0);
        let mut places: Vec<f64> = finite.collect();
        places.sort_by(f64::total_cmp);
        places.dedup();
        let values = self.values()?;
        let rows = series.iter().enumerate().map(|(i, one)| {
            let name = values.get(i).unwrap_or(&values[0]);
            let found = self.numbers(name, one.values.clone())?;
            let (mut out, mut taken) = (vec![f64::NAN; places.len()], vec![false; places.len()]);
            for (&row, v) in one.rows.iter().zip(found) {
                let Ok(i) = places.binary_search_by(|p| p.total_cmp(&(at[row] + 0.0))) else {
                    continue; // it has no place
                };
                if std::mem::replace(&mut taken[i], true) {
                    return Err(self.twice(row, &one.name));
                }
                out[i] = v;
            }
            Ok(out)
        });
        let rows = rows.collect::<Result<_>>()?;
        Ok((places, rows))
    }

    /// What to say of two values for one bar.
    fn twice(&self, row: usize, group: &str) -> Error {
        let x = self.x.as_deref().unwrap_or_default();
        let place = match self.parting(x) {
            Ok(Data::Names(names)) => format!("{:?}", names[row]),
            Ok(Data::Numbers(v)) => format!("{}", v[row]),
            Ok(Data::Dates(days, _)) => Date::from_days(days[row]).format("%Y-%m-%d"),
            Err(_) => String::new(),
        };
        let of = match group {
            "" => String::new(),
            group => format!(" in {group:?}"),
        };
        let more = match (&self.by, self.kind) {
            (Some(_), _) | (_, TableKind::Pie) => "",
            _ => ", or part them with by",
        };
        Error::value(format!(
            "several rows have {place} as their {x:?}{of}, and there is room for one value: group and sum them first{more}"
        ))
    }

    fn draw_areas(&self, ax: &mut Axes) -> Result<usize> {
        let (at, series) = self.placed(&mut ax.x)?;
        let (places, mut layers) = self.on_places(&at, &series)?;
        let stacked = self.stacked.unwrap_or(true);
        if stacked {
            // A group without a row somewhere has nothing there. What is null is no zero, and stays an error.
            for (one, layer) in series.iter().zip(&mut layers) {
                let mut there = vec![false; places.len()];
                for &row in &one.rows {
                    if let Ok(i) = places.binary_search_by(|p| p.total_cmp(&(at[row] + 0.0))) {
                        there[i] = true;
                    }
                }
                for (v, _) in layer.iter_mut().zip(there).filter(|(_, there)| !there) {
                    *v = 0.0;
                }
            }
            let areas = ax.stackplot(places, &layers, Baseline::Zero)?;
            for (i, (area, one)) in areas.into_iter().zip(&series).enumerate() {
                area.label(&one.name);
                if let Some(color) = self.color(i, &one.name) {
                    area.color(color);
                }
            }
        } else {
            for (i, (one, layer)) in series.iter().zip(layers).enumerate() {
                let color = self.color(i, &one.name);
                let line = ax.plot(places.clone(), layer.clone())?.label(&one.name);
                if let Some(color) = color {
                    line.color(color);
                }
                let number = ax.artists.len() - 1;
                let series = ax.artists[number].common().series;
                let area = ax.fill_between(places.clone(), 0.0, layer)?;
                area.common.series = series;
                area.color = color;
            }
        }
        self.name_axes(ax, self.x.as_deref(), &self.values()?);
        Ok(named(&series))
    }

    fn draw_bars(&self, ax: &mut Axes) -> Result<usize> {
        let lie = self.kind == TableKind::Barh;
        let (at, series) = self.placed(if lie { &mut ax.y } else { &mut ax.x })?;
        let (places, heights) = self.on_places(&at, &series)?;
        let labels: Vec<&str> = series.iter().map(|s| s.name.as_str()).collect();
        self.put_bars(ax, places, heights, &labels, lie)?;
        let values = self.values()?;
        if lie {
            if !ax.y.names.is_empty() {
                ax.y.inverted = true;
            }
            self.name_across(ax, &values);
        } else {
            self.name_axes(ax, self.x.as_deref(), &values);
        }
        Ok(named(&series))
    }

    /// The same for charts that lie.
    fn name_across(&self, ax: &mut Axes, values: &[String]) {
        let along = self.x.clone().into_iter().collect::<Vec<_>>();
        let across = match values {
            [one] => Some(one.as_str()),
            _ => None,
        };
        self.name_axes(ax, across, &along);
    }

    /// Bars of each series at each place.
    fn put_bars(
        &self,
        ax: &mut Axes,
        places: Vec<f64>,
        heights: Vec<Vec<f64>>,
        names: &[&str],
        lie: bool,
    ) -> Result<()> {
        let first = ax.artists.len();
        if heights.len() > 1 && !self.stacked.unwrap_or(false) {
            ax.bars_beside(&places, &heights, 1.5, 0.08, lie)?;
        } else {
            // What is below zero goes down from there.
            let (mut up, mut down) = (vec![0.0; places.len()], vec![0.0; places.len()]);
            for row in heights {
                let mut bottom = vec![0.0; places.len()];
                for (i, v) in row.iter().enumerate().filter(|(_, v)| v.is_finite()) {
                    let base = if *v < 0.0 { &mut down } else { &mut up };
                    bottom[i] = base[i];
                    base[i] += v;
                }
                let bars = if lie {
                    ax.barh(places.clone(), row)?
                } else {
                    ax.bar(places.clone(), row)?
                };
                if bottom.iter().any(|b| *b != 0.0) {
                    bars.bottom(bottom)?;
                }
            }
        }
        let made = first..ax.artists.len();
        for (i, (bars, name)) in ax.bars_of(made).zip(names).enumerate() {
            bars.label(*name);
            if let Some(color) = self.color(i, name) {
                bars.color(color);
            }
        }
        Ok(())
    }

    fn draw_hist(&self, ax: &mut Axes) -> Result<usize> {
        let series = self.series()?;
        self.check_colors(series.iter().map(|s| s.name.as_str()))?;
        let labels: Vec<&str> = series.iter().map(|s| s.name.as_str()).collect();
        let values = self.values()?;
        let stacked = self.stacked.unwrap_or(false);
        if series.iter().all(|s| matches!(s.values, Data::Names(_))) {
            for name in &values {
                self.put_in_order(&mut ax.x, Some(name))?;
                ax.x.place(self.table.column(name)?); // as the rows follow
            }
            let mut counts = vec![vec![0.0; ax.x.names.len()]; series.len()];
            for (row, one) in counts.iter_mut().zip(&series) {
                for at in ax.x.place(one.values.clone()) {
                    row[at as usize] += 1.0;
                }
            }
            let places = (0..ax.x.names.len()).map(|i| i as f64).collect();
            self.put_bars(ax, places, counts, &labels, false)?;
        } else {
            let groups: Vec<Vec<f64>> = (series.iter())
                .map(|one| match one.values {
                    Data::Names(_) => self.numbers(&values[0], one.values.clone()),
                    _ => Ok(ax.x.place(one.values.clone())),
                })
                .collect::<Result<_>>()?;
            let (density, how) = (self.density, Counting::default());
            let how = Counting {
                density,
                stacked,
                ..how
            };
            let counted = histograms(&groups, &self.bins, &how)?;
            let look = HistLook {
                stacked,
                ..HistLook::default()
            };
            let made = ax.hist_groups(&counted, &look)?;
            for (i, (bars, name)) in ax.bars_of(made).zip(&labels).enumerate() {
                bars.label(*name);
                if let Some(color) = self.color(i, name) {
                    bars.color(color);
                }
            }
        }
        let one = match values.as_slice() {
            [one] => Some(one.as_str()),
            _ => None,
        };
        self.name_axes(ax, one, &[]);
        Ok(named(&series))
    }

    fn draw_bodies(&self, ax: &mut Axes) -> Result<usize> {
        let values = self.values()?;
        let column = |name: &String| self.numbers(name, self.table.column(name)?);
        let of = |numbers: &[f64], rows: &[usize]| rows.iter().map(|&r| numbers[r]).collect();
        // The groups along the axis, and in each the values for every colour.
        type Bodies = Vec<Vec<Vec<f64>>>;
        let (along, names, bodies): (Vec<String>, Vec<String>, Bodies) = match &self.x {
            Some(x) => {
                let groups = self.groups(x)?;
                let series = self.series()?;
                let mut bodies = Vec::new();
                for (i, one) in series.iter().enumerate() {
                    let name = values.get(i).unwrap_or(&values[0]);
                    let numbers = column(name)?;
                    let mut mine = vec![false; numbers.len()];
                    one.rows.iter().for_each(|&r| mine[r] = true);
                    let some = |g: &Group| {
                        let rows = g.rows.iter().copied().filter(|&r| mine[r]);
                        of(&numbers, &rows.collect::<Vec<_>>())
                    };
                    bodies.push(groups.iter().map(some).collect());
                }
                let along = groups.into_iter().map(|g| g.name).collect();
                (along, series.into_iter().map(|s| s.name).collect(), bodies)
            }
            None => {
                let series = self.series()?;
                let rows = series.iter().enumerate().map(|(i, one)| {
                    let name = values.get(i).unwrap_or(&values[0]);
                    self.numbers(name, one.values.clone())
                });
                let rows = rows.collect::<Result<_>>()?;
                let names = series.into_iter().map(|s| s.name).collect();
                (names, vec![String::new()], vec![rows])
            }
        };
        let alone = bodies.len() == 1;
        let to_color = if alone { &along } else { &names };
        self.check_colors(to_color.iter().map(String::as_str))?;
        // By a column that stands along the axis itself every group has its colour.
        let each = alone && (self.by.is_some() || !self.colors.is_empty());
        let colors: Vec<Paint> = (along.iter().enumerate())
            .map(|(i, name)| self.color(i, name).unwrap_or(Paint::Cycle(i)))
            .collect();
        let at = if alone && along == [""] {
            vec![0.0]
        } else {
            ax.x.place(Data::Names(along))
        };
        let n = bodies.len() as f64;
        let width = 1.0 / (n + (n - 1.0) * 0.15 + 0.8);
        for (i, (groups, name)) in bodies.into_iter().zip(&names).enumerate() {
            let off = (i as f64 - (n - 1.0) / 2.0) * width * 1.15;
            let at: Vec<f64> = at.iter().map(|p| p + off).collect();
            let color = self.color(i, name).filter(|_| !alone);
            macro_rules! put {
                ($bodies:expr) => {{
                    let bodies = $bodies;
                    bodies.ticks = false;
                    bodies.label(name).at(at)?;
                    if !alone {
                        bodies.widths(vec![width])?;
                    }
                    if let Some(color) = color {
                        bodies.color(color);
                    }
                    if each {
                        bodies.colors(colors.clone())?;
                    }
                }};
            }
            if self.kind == TableKind::Boxplot {
                put!(ax.boxplot(groups)?);
            } else {
                put!(ax.violinplot(groups)?);
            }
        }
        if ax.x.names.is_empty() {
            ax.x.set_ticks(Vec::<f64>::new()); // one body has nothing to say where it is
        }
        let along = self.x.as_deref().or(self.by.as_deref());
        self.name_axes(ax, along, &values);
        Ok(names.iter().filter(|n| !n.is_empty()).count())
    }

    fn draw_pie(&self, ax: &mut Axes) -> Result<usize> {
        if let Some(by) = &self.by {
            let words =
                format!("a pie is one whole, and {by:?} would part it: take its rows alone");
            return Err(Error::value(words));
        }
        let x = self.x.as_deref().unwrap_or_default();
        let [value] = &self.values()?[..] else {
            return Err(Error::value("a pie shows one column of values"));
        };
        let numbers = self.numbers(value, self.table.column(value)?)?;
        let groups = self.groups(x)?;
        let mut shares = Vec::new();
        for group in &groups {
            if let [_, again, ..] = group.rows[..] {
                return Err(self.twice(again, ""));
            }
            shares.push(numbers[group.rows[0]]);
        }
        self.check_colors(groups.iter().map(|g| g.name.as_str()))?;
        let names = groups.iter().map(|g| g.name.clone());
        let mut pie = Pie::new(shares).names(names).percents(0);
        if !self.colors.is_empty() {
            let color = |(i, g): (usize, &Group)| self.color(i, &g.name).unwrap_or(Paint::Cycle(i));
            pie.colors = groups.iter().enumerate().map(color).collect();
        }
        ax.pie(pie)?;
        Ok(0)
    }
}

/// What puts words in the order of the alphabet, of the Ukrainian one too: its own letters are not in their places in Unicode.
fn alphabet(word: &str) -> Vec<(char, u8)> {
    let place = |c: char| match c {
        'ґ' => ('г', 1),
        'є' => ('е', 1),
        'і' => ('и', 1),
        'ї' => ('и', 2),
        c => (c, 0),
    };
    word.to_lowercase().chars().map(place).collect()
}

/// How many series have a name.
fn named(series: &[Series]) -> usize {
    series.iter().filter(|s| !s.name.is_empty()).count()
}

/// Some rows of a column.
fn some(data: &Data, rows: &[usize]) -> Data {
    match data {
        Data::Numbers(v) => Data::Numbers(rows.iter().map(|&r| v[r]).collect()),
        Data::Names(v) => Data::Names(rows.iter().map(|&r| v[r].clone()).collect()),
        Data::Dates(v, calendar) => {
            Data::Dates(rows.iter().map(|&r| v[r]).collect(), calendar.clone())
        }
    }
}

/// Whether there are so many different numbers that each is not a group.
fn are_many(numbers: &[f64]) -> bool {
    let mut known: Vec<f64> = Vec::new();
    for v in numbers.iter().filter(|v| v.is_finite()) {
        if !known.contains(v) {
            known.push(*v);
        }
        if known.len() > GROUPS {
            return true;
        }
    }
    false
}

/// A group for each different number, from the least on, and one for what has none.
fn numbered(numbers: &[f64], name: impl Fn(f64) -> String) -> Vec<Group> {
    let mut rows: Vec<usize> = (0..numbers.len()).collect();
    rows.sort_by(|&a, &b| {
        let gaps = numbers[a].is_nan().cmp(&numbers[b].is_nan());
        gaps.then(numbers[a].total_cmp(&numbers[b]))
    });
    let same = |a: f64, b: f64| a == b || a.is_nan() && b.is_nan();
    let groups = rows.chunk_by(|&a, &b| same(numbers[a], numbers[b]));
    let group = |rows: &[usize]| Group {
        name: match numbers[rows[0]] {
            v if v.is_nan() => NAMELESS.into(),
            v => name(v + 0.0), // no minus before a zero
        },
        rows: {
            let mut rows = rows.to_vec();
            rows.sort_unstable();
            rows
        },
    };
    groups.map(group).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artists::{Area, Bars, Boxes, Line, Scatter, Violins};

    fn sales() -> Columns {
        Columns::new([
            ("month", vec!["Jan", "Feb", "Mar", "Jan", "Mar"].into()),
            ("city", vec!["Lviv", "Lviv", "Lviv", "Kyiv", "Kyiv"].into()),
            ("sold", vec![4, 5, 6, 10, 30].into()),
            ("lost", vec![1, 1, 1, -2, -3].into()),
            ("big", vec![0, 0, 0, 1, 1].into()),
        ])
        .unwrap()
        .yes_or_no("big")
    }

    fn drawn(chart: Result<TableChart<'_>>) -> Axes {
        chart.unwrap().figure().unwrap().ax(0).clone()
    }

    fn all<T: crate::Artist + 'static>(ax: &Axes) -> Vec<&T> {
        ax.artists.iter().filter_map(|a| a.get()).collect()
    }

    fn words(error: Result<Figure>) -> String {
        error.unwrap_err().to_string()
    }

    #[test]
    fn lines_go_from_left_to_right_by_group() {
        let table = Columns::new([
            ("x", vec![3.0, 1.0, 2.0, 1.0].into()),
            ("y", vec![30.0, 10.0, 20.0, 5.0].into()),
            ("g", vec!["b", "b", "b", "a"].into()),
        ])
        .unwrap();
        let ax = drawn(table.vizers().line("x", "y").unwrap().by("g"));
        let lines = all::<Line>(&ax);
        assert_eq!((lines[0].x.len(), lines[0].common.label.as_str()), (1, "a"));
        assert_eq!(lines[1].y, [10.0, 20.0, 30.0]);
        assert_eq!((ax.x.label.as_str(), ax.y.label.as_str()), ("x", "y"));
        assert!(ax.legend.is_some_and(|l| l.title.is_empty()));
        let ax = drawn(Ok(table.vizers().line("x", "y").unwrap().in_order()));
        assert_eq!(all::<Line>(&ax)[0].y, [30.0, 10.0, 20.0, 5.0]);
        assert!(ax.legend.is_none());
    }

    #[test]
    fn bars_have_gaps_where_a_group_has_no_row() {
        let table = sales();
        let chart = || table.vizers().bar("month", "sold").unwrap().by("city");
        let ax = drawn(chart());
        let bars = all::<Bars>(&ax);
        assert_eq!(ax.x.names, ["Jan", "Feb", "Mar"]);
        assert_eq!(bars[0].common.label, "Kyiv"); // by the alphabet, and not as the rows follow
        assert!(bars[0].height[1].is_nan() && bars[0].height[2] == 30.0);
        assert!(bars[0].x[0] < 0.0 && bars[1].x[0] > 0.0);
        let ax = drawn(chart().map(|c| c.stacked(true)));
        let bars = all::<Bars>(&ax);
        assert_eq!(bars[1].bottom, [10.0, 0.0, 30.0]);
    }

    #[test]
    fn what_is_below_zero_is_stacked_down() {
        let table = sales();
        let chart = table.vizers().bar("month", ["sold", "lost"]);
        let error = words(chart.unwrap().figure());
        assert!(error.contains("several rows have \"Jan\""), "{error}");
        let table = Columns::new([
            ("a", vec![2.0, -1.0].into()),
            ("b", vec![-3.0, -4.0].into()),
            ("c", vec![5.0, 6.0].into()),
        ]);
        let table = table.unwrap();
        let chart = table.vizers().bar(None, Values::Numeric).unwrap();
        let ax = drawn(Ok(chart.stacked(true)));
        let bars = all::<Bars>(&ax);
        assert_eq!(
            (&bars[1].bottom, &bars[2].bottom[..]),
            (&vec![0.0, -1.0], &[2.0, 0.0][..])
        );
        assert_eq!(bars[2].common.label, "c");
        assert!(ax.y.label.is_empty());
    }

    #[test]
    fn groups_of_numbers_have_a_title_and_those_of_yes_and_no_words() {
        let table = sales();
        let ax = drawn(table.vizers().scatter("sold", "lost").unwrap().by("big"));
        let names: Vec<_> = all::<Scatter>(&ax)
            .iter()
            .map(|s| s.common.label.clone())
            .collect();
        assert_eq!(names, ["false", "true"]);
        assert_eq!(ax.legend.unwrap().title, "big");
        let many: Vec<f64> = (0..40).map(f64::from).collect();
        let table = Columns::new([("x", many.clone().into()), ("z", many.into())]).unwrap();
        let ax = drawn(table.vizers().scatter("x", "x").unwrap().by("z"));
        assert_eq!(all::<Scatter>(&ax).len(), 1);
        assert!(all::<Scatter>(&ax)[0].numbers().is_some() && ax.legend.is_none());
    }

    #[test]
    fn areas_stand_on_each_other_also_where_one_has_no_row() {
        let table = sales();
        let chart = || table.vizers().area("month", "sold").unwrap().by("city");
        let ax = drawn(chart());
        let areas = all::<Area>(&ax);
        assert_eq!(areas[0].high, [10.0, 0.0, 30.0]);
        assert_eq!(areas[1].high, [14.0, 5.0, 36.0]);
        let ax = drawn(chart().map(|c| c.stacked(false)));
        let (lines, areas) = (all::<Line>(&ax), all::<Area>(&ax));
        assert_eq!((lines.len(), areas.len()), (2, 2));
        assert_eq!(lines[1].common.series, areas[1].common.series);
    }

    #[test]
    fn boxes_and_violins_stand_by_name_and_by_colour() {
        let table = sales();
        let ax = drawn(table.vizers().boxplot("month", "sold").unwrap().by("city"));
        let boxes = all::<Boxes>(&ax);
        assert_eq!((boxes.len(), boxes[0].at.len()), (2, 3));
        assert!(boxes[0].stats()[1].is_none() && boxes[1].stats()[1].is_some());
        assert_eq!(ax.x.names, ["Jan", "Feb", "Mar"]);
        let ax = drawn(table.vizers().violinplot(None, ["sold", "lost"]));
        assert_eq!(ax.x.names, ["sold", "lost"]);
        assert_eq!(all::<Violins>(&ax)[0].at, [0.0, 1.0]);
    }

    #[test]
    fn histograms_count_names_and_numbers() {
        let table = sales();
        let ax = drawn(table.vizers().hist("month"));
        assert_eq!(all::<Bars>(&ax)[0].height, [2.0, 1.0, 2.0]);
        let chart = table
            .vizers()
            .hist("sold")
            .unwrap()
            .bins(Bins::Edges(vec![0.0, 9.0, 40.0]));
        let ax = drawn(chart.by("city"));
        let heights: Vec<_> = all::<Bars>(&ax).iter().map(|b| b.height.clone()).collect();
        assert_eq!(heights, [[0.0, 2.0], [3.0, 0.0]]);
        assert_eq!(ax.x.label, "sold");
    }

    #[test]
    fn names_stand_in_their_order() {
        let sizes = Columns::new([
            ("size", vec!["L", "S", "M"].into()),
            ("n", vec![3, 1, 2].into()),
        ]);
        let sizes = sizes.unwrap().ordered("size", ["S", "M", "L", "XL"]);
        let ax = drawn(sizes.vizers().bar("size", "n"));
        assert_eq!(ax.x.names, ["S", "M", "L"]);
        assert_eq!(all::<Bars>(&ax)[0].height, [1.0, 2.0, 3.0]);
        let ax = drawn(sizes.vizers().scatter("n", "n").unwrap().by("size"));
        assert_eq!(all::<Scatter>(&ax)[2].common.label, "L");
        let mut words = ["їжак", "йод", "ґрунт", "Зима", "іній", "дах"];
        words.sort_by_cached_key(|w| alphabet(w));
        assert_eq!(words, ["ґрунт", "дах", "Зима", "іній", "їжак", "йод"]);
    }

    #[test]
    fn colours_are_by_turn_or_by_name() {
        let table = sales();
        let red = Paint::parse("red").unwrap();
        let chart = table
            .vizers()
            .scatter("sold", "lost")
            .unwrap()
            .by("city")
            .unwrap();
        let ax = drawn(Ok(chart.clone().color_of("Lviv", red)));
        let colors: Vec<_> = all::<Scatter>(&ax)
            .iter()
            .map(|s| s.colors.clone())
            .collect();
        assert_eq!(colors, [vec![], vec![red]]);
        let error = words(chart.color_of("Lwiw", red).figure());
        assert_eq!(
            error,
            "there is no \"Lwiw\" to colour: there are \"Kyiv\", \"Lviv\""
        );
    }

    #[test]
    fn what_makes_no_sense_is_said_at_once_and_leaves_nothing() {
        let table = sales();
        let error = table
            .vizers()
            .line("mont", "sold")
            .err()
            .unwrap()
            .to_string();
        assert!(error.starts_with("the table has no column \"mont\": it has \"month\", \"city\""));
        assert!(
            words(table.vizers().bar("month", "city").unwrap().figure()).contains("holds names")
        );
        assert!(
            words(table.vizers().pie("month", "sold").unwrap().figure()).contains("group and sum")
        );
        let mut figure = Figure::subplots(1, 1);
        let bad = table.vizers().bar("month", "sold").unwrap();
        assert!(bad.draw(figure.ax(0)).is_err());
        assert!(figure.ax(0).artists.is_empty() && figure.ax(0).x.names.is_empty());
        let short = Columns::new([("a", vec![1].into()), ("b", vec![1, 2].into())]);
        assert!(short.unwrap_err().to_string().contains("of one length"));
    }
}
