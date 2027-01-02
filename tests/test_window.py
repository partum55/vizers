"""Showing figures. What the mouse does is tested in Rust, where a viewer needs no screen; here is how Python gets to it.

`VIZERS_TEST_WINDOW=1` opens real windows for a moment too.
"""

import os
import sys
import time
import types

import numpy as np
import pytest

import vizers
import vizers.pyplot as plt
from vizers import _show, _vizers
from vizers.animation import FuncAnimation, Transition

SCREEN = pytest.mark.skipif(not os.environ.get("VIZERS_TEST_WINDOW"), reason="VIZERS_TEST_WINDOW opens windows")


@pytest.fixture(autouse=True)
def fresh(monkeypatch):
    monkeypatch.delenv("MPLBACKEND", raising=False)
    yield
    plt.close("all")
    plt.rcdefaults()
    plt.ioff()


@pytest.fixture
def no_screen(monkeypatch):
    opened = []
    monkeypatch.setattr(_show, "has_screen", lambda: False)
    monkeypatch.setattr(_show.webbrowser, "open", lambda path: opened.append(path) or True)
    return opened


def test_without_a_screen_there_is_still_a_picture(no_screen):
    plt.plot([1, 2])
    plt.show()
    assert len(no_screen) == 1 and no_screen[0].endswith(".png") and plt.get_fignums() == []
    (line,) = plt.plot([1, 2])
    FuncAnimation(plt.gcf(), lambda i: line.set_ydata([i, 2]), 2)
    plt.show()
    assert no_screen[1].endswith(".html")
    begun = time.monotonic()
    plt.plot([1])
    plt.pause(0.05)
    assert time.monotonic() - begun >= 0.05 and plt.get_fignums() == [1]


def test_a_backend_that_only_writes_files(no_screen, monkeypatch):
    plt.plot([1])
    vizers.use("Agg")
    with pytest.warns(UserWarning, match="only writes files"):
        plt.show()
    assert vizers.get_backend() == "agg" and not no_screen and plt.get_fignums() == [1]
    plt.switch_backend("qtagg")
    assert vizers.get_backend() == "vizers"
    plt.rcdefaults()
    monkeypatch.setenv("MPLBACKEND", "svg")
    assert vizers.get_backend() == "svg"


def test_a_notebook(monkeypatch):
    shown = []
    shell = types.SimpleNamespace(kernel=1)
    display = types.SimpleNamespace(display=shown.append)
    monkeypatch.setitem(sys.modules, "IPython", types.SimpleNamespace(get_ipython=lambda: shell, display=display))
    monkeypatch.setitem(sys.modules, "IPython.display", display)
    fig, other = plt.figure(), plt.figure()
    (line,) = other.subplots().plot([1, 2])
    animation = FuncAnimation(other, lambda i: line.set_ydata([i, 2]), 2)
    plt.show()
    assert shown == [fig, animation] and plt.get_fignums() == []


def test_interactive_mode():
    assert not plt.isinteractive()
    plt.ion()
    assert plt.isinteractive()
    plt.ioff()
    assert not plt.isinteractive()


def test_the_canvas():
    fig, ax = plt.subplots(figsize=(3, 2), dpi=50)
    ax.bar([1], [1], color="red")
    fig.canvas.draw()
    fig.canvas.manager.set_window_title("My window")
    assert fig.canvas.get_width_height() == (150, 100) and plt.get_figlabels() == ["My window"]
    pixels = np.asarray(fig.canvas.buffer_rgba())
    assert pixels.shape == (100, 150, 4) and (pixels == (255, 0, 0, 255)).all(2).any()
    with pytest.raises(NotImplementedError, match="button_press_event"):
        fig.canvas.mpl_connect("button_press_event", print)


def test_frames_of_a_transition_are_figures():
    fig, ax = plt.subplots()
    bars = ax.bar([1, 2], [1, 2])
    frames = Transition(fig, lambda: bars.set_heights([3, 1]), seconds=0.5, hold=1, fps=10)._timed()
    assert len(frames) == 6 and frames[0][1] == frames[-1][1] == 1 and frames[1][1] == pytest.approx(0.1)
    first, middle, last = (frames[i][0].data(0, 0)[1][0] for i in (0, 2, -1))
    assert first == 1 and last == 3 and first < middle < last


@SCREEN
def test_real_windows():
    (line,) = plt.plot([1, 2, 3])
    for i in range(3):
        line.set_ydata([i, 2, 3])
        plt.pause(0.05)
    assert _vizers.run_windows(0.05) and plt.get_fignums() == [1]
    plt.close()
    assert not _vizers.run_windows(0.05)
    (line,) = plt.plot([1, 2])
    FuncAnimation(plt.gcf(), lambda i: line.set_ydata([i, 2]), 5, interval=20)
    plt.show(block=False)
    plt.figure().add_subplot(projection="3d").plot([0, 1], [0, 1], [0, 1])
    plt.ion()
    plt.show()
    plt.pause(0.2)
    assert _vizers.run_windows(0.0)
    plt.close("all")
    assert not _vizers.run_windows(0.0)
