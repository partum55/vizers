//! Colour bars that do not stand at the right of their own chart: at another side, beside several charts, or in the place of
//! a chart.

use super::draw::Chart;
use super::measure::SIDE_GAP;
use crate::artists::{ColorBar, Edge};
use crate::axes::Site;
use crate::figure::Figure;
use crate::geom::Rect;
use crate::scene::Shape;
use crate::style::Style;

/// Such a bar, and the charts that it is for.
struct Apart<'a> {
    chart: usize,
    artist: usize,
    bar: &'a ColorBar,
    over: Vec<usize>,
    /// Those of them that it stands next to: the last ones on its side, if the charts are in a grid.
    next: Vec<usize>,
    /// How much it needs across.
    room: f64,
}

fn side(edge: Edge) -> usize {
    match edge {
        Edge::Left => 0,
        Edge::Top => 1,
        Edge::Right => 2,
        Edge::Bottom => 3,
    }
}

fn apart<'a>(figure: &'a Figure, style: &Style) -> Vec<Apart<'a>> {
    let there = |i: &usize| figure.axes.get(*i).is_some_and(|ax| !ax.hidden);
    let mut out = Vec::new();
    for (chart, ax) in figure.axes.iter().enumerate().filter(|(_, ax)| !ax.hidden) {
        for (artist, a) in ax.artists.iter().enumerate() {
            let Some(bar) = a.bar().filter(|b| b.is_apart() && a.common().visible) else {
                continue;
            };
            let mut over: Vec<usize> = match bar.within {
                Some(i) => vec![i],
                None if bar.over.is_empty() => vec![chart],
                None => bar.over.clone(),
            };
            over.retain(there);
            // How far along its side the cell of a chart ends.
            let end = |i: usize| {
                let Site::Cell(cell) = figure.axes[i].place else {
                    return None;
                };
                Some(match bar.side {
                    Edge::Left => -cell.columns.0,
                    Edge::Right => cell.columns.1,
                    Edge::Top => -cell.rows.0,
                    Edge::Bottom => cell.rows.1,
                })
            };
            let last = over.iter().filter_map(|i| end(*i));
            let last = last.fold(f64::NEG_INFINITY, f64::max);
            let mut next = over.clone();
            next.retain(|i| end(*i).is_none_or(|e| e >= last - 1e-9));
            out.push(Apart {
                chart,
                artist,
                bar,
                over,
                next,
                room: a.side(style),
            });
        }
    }
    out
}

/// The room that they need left, above, right and below of each chart, beyond what is written there.
pub fn room(figure: &Figure, style: &Style) -> Vec<[f64; 4]> {
    let mut room = vec![[0.0_f64; 4]; figure.axes.len()];
    for a in apart(figure, style) {
        let side = side(a.bar.side);
        let gap = if a.bar.within.is_some() {
            0.0
        } else {
            SIDE_GAP
        };
        let most = a.next.iter().map(|i| room[*i][side]).fold(0.0, f64::max);
        for i in &a.next {
            room[*i][side] = most + gap + a.room;
        }
    }
    room
}

pub fn draw(figure: &Figure, charts: &[Chart], style: &Style, out: &mut Vec<Shape>) {
    let mut used = vec![[0.0_f64; 4]; charts.len()];
    for a in apart(figure, style) {
        let Some(all) = a
            .over
            .iter()
            .map(|i| charts[*i].rect)
            .reduce(|a, b| a.union(&b))
        else {
            continue;
        };
        let side = side(a.bar.side);
        let area = if a.bar.within.is_some() {
            all
        } else {
            // What is written beside a chart comes first, and then the bars that were there before.
            let before = a.next.iter().map(|i| used[*i][side]).fold(0.0, f64::max);
            let ends = a.next.iter().map(|i| {
                let (r, margin) = (charts[*i].rect, charts[*i].margin()[side]);
                match a.bar.side {
                    Edge::Left => margin - r.x,
                    Edge::Top => margin - r.y,
                    Edge::Right => r.right() + margin,
                    Edge::Bottom => r.bottom() + margin,
                }
            });
            let from = ends.fold(f64::NEG_INFINITY, f64::max) + before + SIDE_GAP;
            for i in &a.next {
                used[*i][side] = before + SIDE_GAP + a.room;
            }
            match a.bar.side {
                Edge::Left => Rect::new(-from - a.room, all.y, a.room, all.h),
                Edge::Top => Rect::new(all.x, -from - a.room, all.w, a.room),
                Edge::Right => Rect::new(from, all.y, a.room, all.h),
                Edge::Bottom => Rect::new(all.x, from, all.w, a.room),
            }
        };
        let chart = &charts[a.chart];
        chart.ax.artists[a.artist].draw_side(chart, area, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artists::{ColorScale, Shaded};
    use crate::matrix::Matrix;

    fn four() -> Figure {
        let mut figure = Figure::subplots(2, 2);
        for i in 0..4 {
            let z = Matrix::new(2, 2, vec![1.0, 2.0, 3.0, 4.0]).unwrap();
            figure
                .ax(i)
                .pcolormesh(&[0.0, 1.0, 2.0], &[0.0, 1.0, 2.0], z)
                .unwrap();
        }
        figure
    }

    #[test]
    fn only_the_charts_beside_a_bar_make_room_for_it() {
        let mut figure = four();
        let mut scale = ColorScale::new(0.0, 1.0).unwrap();
        let bar = scale.colorbar();
        (bar.over, bar.side) = (vec![0, 1, 2, 3], Edge::Bottom);
        figure.ax(0).add(scale);
        let room = room(&figure, &Style::simple());
        assert_eq!((room[0], room[1]), ([0.0; 4], [0.0; 4]));
        assert!(room[2][3] > 20.0 && room[2] == room[3], "{room:?}");
    }

    #[test]
    fn two_bars_stand_beside_each_other() {
        let mut figure = four();
        for _ in 0..2 {
            let mut scale = ColorScale::new(0.0, 1.0).unwrap();
            scale.colorbar().side = Edge::Left;
            figure.ax(0).add(scale);
        }
        let both = room(&figure, &Style::simple())[0][0];
        figure.ax(0).artists.pop();
        let one = room(&figure, &Style::simple())[0][0];
        assert!((both - 2.0 * one).abs() < 1e-9 && one > 20.0);
    }

    #[test]
    fn a_bar_in_the_place_of_a_chart_needs_room_for_its_words_alone() {
        let mut figure = four();
        let mut scale = ColorScale::new(0.0, 1.0).unwrap();
        scale.colorbar().within = Some(3);
        figure.ax(0).add(scale);
        // That it is for a chart that is not there is no mistake to stop at.
        let mut lost = ColorScale::new(0.0, 1.0).unwrap();
        lost.colorbar().within = Some(9);
        figure.ax(0).add(lost);
        let room = room(&figure, &Style::simple());
        assert!(room[0] == [0.0; 4] && room[3][2] > 0.0 && room[3][2] < 40.0);
        assert!(figure.scene().to_svg().contains("<image"));
    }
}
