//! Charts of tables.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use vizers::{
    Area, Artist, Bars, Boxes, Columns, Line, Scatter, TableKind, Tabular, Values as Names,
    Violins, Wedge,
};

use crate::Figure;
use crate::bins::AnyBins;
use crate::convert::{Painted, Values, wrong};

/// A column: its name, its values, whether these are yes and no, and the order of its names if they have one.
type Column = (String, Values, bool, Option<Vec<String>>);

/// An artist that was made: its number, what it is, its name in the legend, and how many marks it has.
type Made = (usize, &'static str, String, usize);

fn kind(name: &str) -> PyResult<TableKind> {
    Ok(match name {
        "line" => TableKind::Line,
        "scatter" => TableKind::Scatter,
        "area" => TableKind::Area,
        "bar" => TableKind::Bar,
        "barh" => TableKind::Barh,
        "hist" => TableKind::Hist,
        "boxplot" => TableKind::Boxplot,
        "violinplot" => TableKind::Violinplot,
        "pie" => TableKind::Pie,
        _ => {
            return Err(PyValueError::new_err(format!(
                "no chart of a table is {name:?}"
            )));
        }
    })
}

fn made(number: usize, artist: &(dyn Artist + 'static)) -> Made {
    let (what, count) = if artist.get::<Line>().is_some() {
        ("line", 1)
    } else if artist.get::<Scatter>().is_some() {
        ("points", 1)
    } else if artist.get::<Area>().is_some() {
        ("area", 1)
    } else if let Some(bars) = artist.get::<Bars>() {
        ("bars", bars.x.len())
    } else if let Some(boxes) = artist.get::<Boxes>() {
        ("boxes", boxes.at.len())
    } else if let Some(violins) = artist.get::<Violins>() {
        ("violins", violins.at.len())
    } else if artist.get::<Wedge>().is_some() {
        ("wedge", 1)
    } else {
        ("words", 1)
    };
    (number, what, artist.common().label.clone(), count)
}

#[pymethods]
impl Figure {
    /// Draws a table into an axes, and gives its artists and the title of the legend if there is one. `y` is `None` for all columns of numbers that are nothing else.
    #[allow(clippy::too_many_arguments)] // they are the roles of the columns
    fn chart_of_table(
        &mut self,
        ax: usize,
        columns: Vec<Column>,
        kind_of: &str,
        x: Option<String>,
        y: Option<Vec<String>>,
        by: Option<&str>,
        options: &Bound<'_, PyDict>,
    ) -> PyResult<(Vec<Made>, Option<String>)> {
        let yes_or_no: Vec<String> = (columns.iter().filter(|c| c.2))
            .map(|c| c.0.clone())
            .collect();
        let (mut data, mut orders) = (Vec::new(), Vec::new());
        for (name, values, _, order) in columns {
            orders.extend(order.map(|order| (name.clone(), order)));
            data.push((name, values.0));
        }
        let mut table = Columns::new(data).map_err(wrong)?;
        for name in yes_or_no {
            table = table.yes_or_no(&name);
        }
        for (name, order) in orders {
            table = table.ordered(&name, order);
        }
        let y = y.map_or(Names::Numeric, Names::Named);
        let chart = table.vizers().chart(kind(kind_of)?, x.as_deref(), y);
        let mut chart = chart.map_err(wrong)?;
        if let Some(by) = by {
            chart = chart.by(by).map_err(wrong)?;
        }
        for (key, value) in options {
            chart = match key.extract::<String>()?.as_str() {
                "stacked" => chart.stacked(value.extract()?),
                "in_order" if value.extract()? => chart.in_order(),
                "in_order" => chart,
                "legend" => chart.legend(value.extract()?),
                "bins" => chart.bins(value.extract::<AnyBins>()?.0),
                "density" if value.extract()? => chart.density(),
                "density" => chart,
                "colors" => chart.colors(value.extract::<Vec<Painted>>()?.into_iter().map(|c| c.0)),
                "colors_of" => value
                    .extract::<Vec<(String, Painted)>>()?
                    .into_iter()
                    .fold(chart, |chart, (group, color)| {
                        chart.color_of(group, color.0)
                    }),
                key => {
                    return Err(PyValueError::new_err(format!(
                        "a chart of a table has no {key:?}"
                    )));
                }
            };
        }
        let axes = self.axes(ax)?;
        let new = chart.draw(axes).map_err(wrong)?;
        let all = new.map(|i| made(i, &*axes.artists[i])).collect();
        Ok((all, axes.legend.as_ref().map(|legend| legend.title.clone())))
    }
}
