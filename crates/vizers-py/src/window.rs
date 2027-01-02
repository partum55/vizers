//! Figures in windows. All of it happens in the thread that Python shows them from.

use std::time::Duration;

use pyo3::IntoPyObjectExt;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use vizers::{Did, Easing, Event, Screen, Transition, Viewer};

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

/// Keeps what is done in a window for `window_events`, or no longer.
#[pyfunction]
pub fn listen_to_window(number: usize, on: bool) -> PyResult<()> {
    Screen::with(|screen| {
        screen.listen(number, on);
        Ok(())
    })
    .map_err(wrong)
}

/// Stops what plays in a window, or lets it go on.
#[pyfunction]
pub fn play_window(number: usize, on: bool) -> PyResult<()> {
    Screen::with(|screen| {
        screen.play(number, on);
        Ok(())
    })
    .map_err(wrong)
}

type Done = (
    usize,
    &'static str,
    Py<PyAny>,
    Option<(f64, f64)>,
    Option<(usize, f64, f64)>,
);

/// What was done in the windows since this was asked last: the number of the window, what it was by matplotlib's name, the
/// button, the steps or the key, the place on the page in points, and the chart there with the values of its axes.
#[pyfunction]
pub fn window_events(py: Python<'_>) -> PyResult<Vec<Done>> {
    let events = Screen::with(|screen| Ok(screen.take_events())).map_err(wrong)?;
    let told = |(number, event): (usize, Event)| {
        let (what, how) = match event.what {
            Did::Press(button) => ("button_press_event", button.into_py_any(py)?),
            Did::Release(button) => ("button_release_event", button.into_py_any(py)?),
            Did::Move => ("motion_notify_event", py.None()),
            Did::Scroll(steps) => ("scroll_event", steps.into_py_any(py)?),
            Did::KeyDown(key) => ("key_press_event", key.into_py_any(py)?),
            Did::KeyUp(key) => ("key_release_event", key.into_py_any(py)?),
        };
        Ok((number, what, how, event.at, event.on))
    };
    events.into_iter().map(told).collect()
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
