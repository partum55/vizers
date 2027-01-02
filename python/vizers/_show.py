"""Figures on the screen: in a notebook, in windows of vizers, or as pictures in the viewer of the computer."""

import os
import pathlib
import sys
import tempfile
import time
import warnings
import webbrowser

from . import _vizers
from ._settings import rcParams

# Backends of matplotlib that only write files.
_FILES = ("agg", "cairo", "pdf", "pgf", "ps", "svg", "template")

# The numbers of the windows that are open.
_open = set()

# Why there are no windows, once that is known.
_said = []


def in_notebook():
    shell = sys.modules.get("IPython")
    shell = shell and shell.get_ipython()
    return shell is not None and hasattr(shell, "kernel")


def backend():
    """What shows figures: `"vizers"`, or the name of one that was asked for and only writes files."""
    asked = rcParams["backend"]
    asked = os.environ.get("MPLBACKEND", "auto") if asked == "auto" else asked
    return asked.lower() if asked.lower() in _FILES else "vizers"


def has_screen():
    if backend() != "vizers" or _said:
        return False
    try:
        _vizers.find_screen()
    except ValueError as e:
        _said.append(str(e))
        if os.environ.get("DISPLAY") or os.environ.get("WAYLAND_DISPLAY"):
            warnings.warn(str(e), stacklevel=4)
        return False
    return True


def _name(figure):
    return figure.get_label() or f"Figure {figure.number or 1}"


def _ids(figures):
    """The numbers of the windows of figures: those of matplotlib, and others for figures that have none."""
    return {
        figure.number if isinstance(figure.number, int) else id(figure) % 2**31 + 10**6: figure for figure in figures
    }


def open_windows(figures):
    """Opens a window for each figure, or shows what it is by now in the one that it has."""
    for number, figure in _ids(figures).items():
        figure._events.drawn()
        moves = figure._animation
        if moves is None:
            figure._ready()
            _vizers.show_figure(number, _name(figure), figure._core)
        elif number not in _open:
            _vizers.show_frames(number, _name(figure), moves._timed(), moves._repeat, moves._playing)
        _vizers.listen_to_window(number, figure._events.wants_window())
        _open.add(number)


def _tell(number, figure, event):
    """Calls the functions that want to know of something in a window, and shows what they changed."""
    moves = figure._animation
    played = moves is not None and moves._playing
    figure._events.done(*event)
    if moves is None:
        if figure._events.wants(event[0]):
            _vizers.show_figure(number, _name(figure), figure._core)
    elif moves._playing != played:
        _vizers.play_window(number, moves._playing)


def run(figures, seconds=None):
    """Lets the windows work for a time, or until all are closed. Returns the figures whose windows were closed."""
    ids, closed = _ids(figures), []
    end = None if seconds is None else time.monotonic() + seconds
    while True:
        left = 0.1 if end is None else min(0.1, max(end - time.monotonic(), 0))
        busy = _vizers.run_windows(left)  # in short turns, so that Ctrl+C is heard
        for number, *event in _vizers.window_events():
            if number in ids:
                _tell(number, ids[number], event)
        for number, seen in _vizers.closed_windows():
            _open.discard(number)
            if number in ids:
                closed.append(ids[number])
                if ids[number]._animation is None:
                    ids[number]._core.look_as(seen)
                ids[number]._events.tell("close_event")
        if end is not None and time.monotonic() >= end:
            return closed
        if not busy:
            if end is not None:
                time.sleep(max(end - time.monotonic(), 0))
            return closed


def close(figure):
    """Takes the window of a figure away, if it has one."""
    for number in _ids([figure]):
        if number in _open:
            _vizers.close_window(number)
            _open.discard(number)


def show(figures, block=True):
    """Shows figures. Returns those that are not open any more."""
    if not figures:
        return []
    if in_notebook():
        from IPython.display import display

        for figure in figures:
            display(figure if figure._animation is None else figure._animation)
        return figures
    if backend() != "vizers":
        warnings.warn(f"the backend {backend()!r} only writes files, so there is nothing to show", stacklevel=3)
        return []
    if has_screen():
        open_windows(figures)
        return run(figures) if block else run(figures, 0.05)
    for figure in figures:
        _as_picture(figure)
    return figures


def _as_picture(figure):
    """Without a screen of its own there may still be a program that shows pictures."""
    folder = pathlib.Path(tempfile.mkdtemp(prefix="vizers-"))
    if figure._animation is not None:
        path = folder / "figure.html"
        figure._animation.save(path, transparent=False)
    else:
        path = folder / "figure.png"
        figure.savefig(path, transparent=False)
    if not webbrowser.open(path.as_uri()):
        warnings.warn(f"there is nothing to show pictures with; the figure is in {path}", stacklevel=4)
