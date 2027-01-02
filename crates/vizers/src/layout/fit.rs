//! Limits that can only be known once the charts have their places: those that give way to an aspect, and those that end at
//! round numbers.

use super::Limits;
use super::draw::lay_out;
use super::limits::together;
use crate::figure::Figure;
use crate::scale::Scale;
use crate::space::View;
use crate::style::Style;

/// Limits with what the places of the charts ask of them.
pub fn fitted(figure: &Figure, mut limits: Vec<Limits>, style: &Style) -> Vec<Limits> {
    let flat = |i: &usize| figure.axes[*i].view == View::Flat;
    let charts: Vec<usize> = (0..figure.axes.len()).filter(flat).collect();
    let loose: Vec<(usize, f64)> = (charts.iter())
        .filter(|&&i| figure.axes[i].loose && figure.axes[i].box_aspect.is_none())
        .filter_map(|&i| Some((i, figure.axes[i].aspect.filter(|a| *a > 0.0)?)))
        .collect();
    if figure.round_limits {
        // The axes of charts that share one are looked at once.
        for axis in 0..2 {
            for &i in &charts {
                let all = together(figure, i, axis);
                if all[0] == i {
                    to_marks(figure, &mut limits, (i, axis), &all, style);
                }
            }
        }
    }
    // Other numbers may need other room, which changes the chart again.
    for _ in 0..if loose.is_empty() { 0 } else { 3 } {
        let Some(laid) = lay_out(&[(figure, &limits)], style).pop() else {
            break;
        };
        for &(i, aspect) in &loose {
            let rect = laid.charts[i].0;
            let long = |axis: usize| {
                let (lo, hi) = limits[i].places(axis);
                (hi - lo).abs()
            };
            // How high the chart would be for its width, beside how high it is.
            let more = rect.h / rect.w / (long(1) * aspect / long(0));
            let settled = (more - 1.0).abs() < 1e-9;
            if !more.is_finite() || more <= 0.0 || settled {
                continue;
            }
            let (axis, more) = if more > 1.0 {
                (1, more)
            } else {
                (0, 1.0 / more)
            };
            for k in together(figure, i, axis) {
                limits[k].widen(axis, more);
            }
        }
    }
    limits
}

/// Moves the ends that follow the data out to the next mark.
fn to_marks(
    figure: &Figure,
    limits: &mut [Limits],
    (i, axis): (usize, usize),
    all: &[usize],
    style: &Style,
) {
    let free = |end: usize| {
        !all.iter().any(|&k| {
            let asked = &figure.axes[k].axis(axis).limits;
            [asked.0, asked.1][end].is_some()
        })
    };
    let (lo, hi) = limits[i].places(axis);
    let turned = hi < lo;
    let mut step = 0.0_f64;
    // A longer axis may have its marks farther apart.
    for _ in 0..3 {
        let now = match limits[i].scale(axis) {
            Scale::Log { .. } => 1.0,
            Scale::Linear => {
                let Some(laid) = lay_out(&[(figure, limits)], style).pop() else {
                    return;
                };
                let marks = &laid.charts[i].1.ticks[axis];
                let apart = marks.windows(2).map(|m| (m[1].value - m[0].value).abs());
                apart.fold(f64::INFINITY, f64::min)
            }
            _ => return,
        };
        if !now.is_finite() || now <= step * (1.0 + 1e-9) {
            return;
        }
        step = now;
        let end = |v: f64, end: usize, up: bool| match free(end) {
            true => next_mark(v, step, up),
            false => v,
        };
        let ends = (
            end(lo, usize::from(turned), turned),
            end(hi, usize::from(!turned), !turned),
        );
        for &k in all {
            limits[k].set_places(axis, ends);
        }
    }
}

/// The first multiple of `step` from here on, which is this one where it is there already but for rounding.
fn next_mark(v: f64, step: f64, up: bool) -> f64 {
    let n = v / step;
    let near = n.round();
    let n = match up {
        _ if (n - near).abs() < 1e-9 * n.abs().max(1.0) => near,
        true => n.ceil(),
        false => n.floor(),
    };
    n * step
}
