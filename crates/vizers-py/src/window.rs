//! Figures in windows. All of it happens in the thread that Python shows them from.

use std::time::Duration;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use vizers::{Easing, Screen, Transition, Viewer};

use crate::Figure;
use crate::convert::wrong;

/// The pixels per inch of a figure on a screen of the usual kind.
const DPI: f64 = 100.0;

/// Raises if there is no screen.
#[pyfunction]
pub fn find_screen() -> PyResult<()> {
    Screen::with(|_| Ok(())).map_err(wrong)
}

/// Opens a window with a figure, or gives the open one its figure as it is now.
#[pyfunction]
pub fn show_figure(number: usize, title: &str, figure: PyRef<'_, Figure>) -> PyResult<()> {
    Screen::with(|screen| {
        screen.show(number, title, &figure.0);
        Ok(())
    })
    .map_err(wrong)
}

/// Opens a window that plays figures, each for its seconds.
#[pyfunction]
pub fn show_frames(
    number: usize,
    title: &str,
    frames: Vec<(PyRef<'_, Figure>, f64)>,
    repeat: bool,
    play: bool,
) -> PyResult<()> {
    let frames = frames.iter().map(|(f, s)| (f.0.clone(), *s)).collect();
    let mut viewer = Viewer::film(frames, repeat, DPI).map_err(wrong)?;
    viewer.play(play);
    Screen::with(|screen| {
        screen.open(number, title, viewer);
        Ok(())
    })
    .map_err(wrong)
}

/// Lets the windows work for so many seconds, or until the last is closed. Returns whether any is open still.
#[pyfunction]
pub fn run_windows(py: Python<'_>, seconds: f64) -> PyResult<bool> {
    let time = Duration::try_from_secs_f64(seconds)
        .map_err(|_| PyValueError::new_err("the seconds are a number that is not negative"))?;
    py.detach(|| Screen::with(|screen| screen.run_for(time)))
        .map_err(wrong)
}

/// The windows that were closed since this was asked last, with what they showed in the end.
#[pyfunction]
pub fn closed_windows() -> PyResult<Vec<(usize, Figure)>> {
    let closed = Screen::with(|screen| Ok(screen.take_closed())).map_err(wrong)?;
    Ok(closed.into_iter().map(|(n, f)| (n, Figure(f))).collect())
}

#[pyfunction]
pub fn close_window(number: usize) -> PyResult<()> {
    Screen::with(|screen| {
        screen.close(number);
        Ok(())
    })
    .map_err(wrong)
}

/// The frames of a transition, each with its seconds.
#[pyfunction]
pub fn transition_frames(
    py: Python<'_>,
    states: Vec<PyRef<'_, Figure>>,
    seconds: f64,
    hold: f64,
    easing: &str,
    fps: f64,
) -> PyResult<Vec<(Figure, f64)>> {
    let transition = Transition {
        states: states.iter().map(|s| s.0.clone()).collect(),
        seconds,
        hold,
        easing: Easing::named(easing).map_err(wrong)?,
        fps,
    };
    let frames = py.detach(|| transition.timed()).map_err(wrong)?;
    Ok(frames.into_iter().map(|(f, s)| (Figure(f), s)).collect())
}

#[pymethods]
impl Figure {
    /// Takes the limits, the cameras and the grids of the same figure after it was looked at in a window.
    fn look_as(&mut self, other: &Self) {
        for (ax, seen) in self.0.axes.iter_mut().zip(&other.0.axes) {
            ax.view = seen.view;
            for (axis, seen) in [
                (&mut ax.x, &seen.x),
                (&mut ax.y, &seen.y),
                (&mut ax.z, &seen.z),
            ] {
                axis.limits = seen.limits;
                axis.inverted = seen.inverted;
                axis.grid = seen.grid;
            }
        }
    }
}
