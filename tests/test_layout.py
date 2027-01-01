"""Where charts are on a page: grids, mosaics, figures in figures, insets, and places of their own."""

import numpy as np
import pytest

import vizers.pyplot as plt


@pytest.fixture(autouse=True)
def close():
    yield
    plt.close("all")


def box(ax):
    return ax.get_position().bounds


def test_ratios_of_a_grid():
    fig = plt.figure(figsize=(12, 9))
    grid = fig.add_gridspec(2, 3, width_ratios=[2, 1, 1], height_ratios=[1, 3])
    a, b, c = fig.add_subplot(grid[0, 0]), fig.add_subplot(grid[0, 1]), fig.add_subplot(grid[1, 1:])
    wide, tall = box(a), box(c)
    assert wide[2] / box(b)[2] == pytest.approx(2, rel=0.1)
    assert tall[3] / wide[3] == pytest.approx(3, rel=0.1)
    assert box(b)[0] == pytest.approx(tall[0]) and tall[2] > 1.9 * box(b)[2]
    assert grid.get_geometry() == (2, 3) and a.get_subplotspec().is_first_row()
    with pytest.raises(IndexError):
        grid[2, 0]
    with pytest.raises(ValueError):
        fig.add_gridspec(2, 2, width_ratios=[1])


def test_what_subplots_returns_behaves_like_an_array():
    fig, axes = plt.subplots(2, 3)
    assert axes.shape == (2, 3) and axes[1, 2] is axes[1][2] is axes.flat[5] is axes.ravel()[-1]
    assert [*axes[:, 0]] == [axes[0, 0], axes[1, 0]] and axes.T.shape == (3, 2) and len(axes.reshape(-1)) == 6
    assert np.asarray(axes).shape == (2, 3) and isinstance(axes, np.ndarray)
    assert plt.subplots(2, 1, squeeze=False)[1].shape == (2, 1) and len(plt.subplots(1, 3)[1]) == 3
    assert fig.axes == [*axes.flat]


def test_mosaics():
    fig, charts = plt.subplot_mosaic("AAB;CDB;C.B", sharex=True)
    assert list(charts) == ["A", "B", "C", "D"] and len(fig.axes) == 4
    a, b, c = (box(charts[name]) for name in "ABC")
    assert b[3] > 2 * a[3] and c[3] > a[3] and a[0] == pytest.approx(c[0])
    nested = plt.subplot_mosaic([["left", [["x"], ["y"]]], ["under", "under"]], per_subplot_kw={"x": {"title": "X"}})[1]
    assert set(nested) == {"left", "x", "y", "under"}
    assert box(nested["x"])[3] < box(nested["left"])[3] and box(nested["under"])[2] > 2 * box(nested["y"])[2]
    with pytest.raises(ValueError):
        plt.subplot_mosaic("AB;BA")


def test_figures_in_a_figure():
    fig = plt.figure(figsize=(10, 4))
    left, right = fig.subfigures(1, 2, width_ratios=[1, 3])
    a, b = left.subplots(), right.subplots(2, 2, sharey=True)[1, 1]
    right.suptitle("right")
    right.set_facecolor("0.9")
    assert fig.axes[0] is a and left.axes == [a] and len(right.axes) == 4 and a.figure is left
    assert box(b)[0] > box(a)[0] + box(a)[2]
    assert a.get_figure(root=True) is fig and plt.gcf() is fig


def test_places_of_ones_own():
    fig = plt.figure()
    ax = fig.add_axes([0.1, 0.2, 0.5, 0.6])
    assert box(ax) == pytest.approx((0.1, 0.2, 0.5, 0.6))
    ax.set_position([0.2, 0.2, 0.3, 0.3])
    assert box(ax) == pytest.approx((0.2, 0.2, 0.3, 0.3))
    assert plt.axes([0.6, 0.6, 0.2, 0.2]) is plt.gca() and len(fig.axes) == 2
    ax.remove()
    assert ax not in fig.axes
    plt.delaxes()
    assert fig.axes == []


def test_an_inset_lies_over_its_chart():
    fig, ax = plt.subplots()
    ax.plot([0, 10], [0, 10])
    small = ax.inset_axes([0.5, 0.25, 0.4, 0.5], xlim=(1, 2), ylim=(1, 2))
    (x, y, w, h), inner = box(ax), box(small)
    assert inner == pytest.approx((x + 0.5 * w, y + 0.25 * h, 0.4 * w, 0.5 * h), abs=1e-6)
    before = fig._core.file("svg")
    ax.indicate_inset_zoom(small)
    assert fig._core.file("svg") != before


def test_numbers_only_at_the_edges():
    axes = plt.subplots(2, 2)[1]
    for ax in axes.flat:
        ax.plot([0, 1000], [0, 1000])
        ax.set_xlabel("x")
        ax.label_outer()
    shared = plt.subplots(2, 2, sharex="col", sharey="row")[1]
    shared[0, 0].plot([0, 5], [0, 1])
    assert shared[1, 0].get_xlim() == shared[0, 0].get_xlim() != shared[0, 1].get_xlim()


def test_distances():
    fig, (a, b) = plt.subplots(1, 2)
    near = box(b)[0] - box(a)[0] - box(a)[2]
    fig.subplots_adjust(wspace=1, left=0.3)
    assert box(b)[0] - box(a)[0] - box(a)[2] > 2 * near and box(a)[0] >= 0.3 - 1e-6
    with pytest.raises(ValueError):
        fig.subplots_adjust(left=0.9, right=0.1)


def test_the_box_of_a_chart():
    ax = plt.subplots(figsize=(8, 4))[1]
    ax.plot([0, 100], [0, 1])
    ax.set_box_aspect(0.5)
    _, _, w, h = box(ax)
    assert h * 4 / (w * 8) == pytest.approx(0.5) and ax.get_box_aspect() == 0.5
    with pytest.raises(NotImplementedError):
        ax.set_adjustable("datalim")


def test_figures_by_name():
    a = plt.figure("one")
    b = plt.figure(7)
    assert plt.figure("one") is a and plt.fignum_exists(7) and plt.fignum_exists("one") and not plt.fignum_exists(8)
    assert plt.get_figlabels() == ["one", ""] and b.number == 7
    plt.close("one")
    assert plt.get_fignums() == [7]
    assert plt.figure(7, clear=True) is b
    first, second = b.subplots(1, 2)
    assert plt.gca() is second
    plt.sca(first)
    assert b.gca() is first
