"""Charts beside charts and over charts: the names of `mpl_toolkits.axes_grid1`."""

import io

import numpy as np
import pytest

import vizers.pyplot as plt
from vizers.axes_grid1 import (
    AxesGrid,
    Divider,
    Grid,
    ImageGrid,
    Size,
    host_subplot,
    make_axes_locatable,
)
from vizers.axes_grid1.anchored_artists import (
    AnchoredAuxTransformBox,
    AnchoredDirectionArrows,
    AnchoredDrawingArea,
    AnchoredSizeBar,
)
from vizers.axes_grid1.axes_rgb import RGBAxes
from vizers.axes_grid1.inset_locator import inset_axes, mark_inset, zoomed_inset_axes
from vizers.patches import Circle
from vizers.text import TextPath
from vizers.transforms import Affine2D


@pytest.fixture(autouse=True)
def close():
    yield
    plt.close("all")


def box(ax):
    """Left, bottom, width and height in inches."""
    w, h = ax.figure.get_size_inches()
    return np.array(ax.get_position().bounds) * [w, h, w, h]


def svg(fig):
    out = io.BytesIO()
    fig.savefig(out, format="svg")
    return out.getvalue()


def test_charts_beside_one_follow_its_size():
    _fig, ax = plt.subplots()
    ax.imshow(np.eye(4))
    divider = make_axes_locatable(ax)
    right = divider.append_axes("right", size="25%", pad=0.1)
    top = divider.append_axes("top", 0.5, pad=0, sharex=ax)
    for one in (right, top):
        one.tick_params(labelleft=False, labelbottom=False, left=False, bottom=False)
    main, r, t = box(ax), box(right), box(top)
    assert main[2] == pytest.approx(main[3])
    assert r[1:] == pytest.approx([main[1], main[2] / 4, main[3]], abs=1e-3)
    assert t[[0, 2, 3]] == pytest.approx([main[0], main[2], 0.5], abs=1e-3)
    assert top.get_xlim() == ax.get_xlim()
    with pytest.raises(ValueError):
        divider.append_axes("middle", 1)


def test_sizes_of_a_divider():
    fig = plt.figure(figsize=(6, 4))
    divider = Divider(
        fig, (0, 0, 1, 1), [Size.Fixed(1), Size.Fixed(2)], [Size.Fixed(0.5), Size.Scaled(1)], aspect=False
    )
    ax = fig.add_axes(divider.get_position(), axes_locator=divider.new_locator(nx=1, ny=1))
    assert box(ax)[[0, 1, 2]] == pytest.approx([1, 0.5, 2], abs=0.02)
    assert ax.get_axes_locator() is not None


@pytest.mark.parametrize("share", [False, True])
def test_a_grid_of_pictures(share):
    fig = plt.figure()
    grid = ImageGrid(fig, 111, nrows_ncols=(2, 3), axes_pad=0.1, share_all=share, cbar_mode="single")
    for ax in grid:
        picture = ax.imshow(np.arange(6).reshape(2, 3))
    grid.cbar_axes[0].colorbar(picture)
    assert len(grid) == 6 and grid.get_geometry() == (2, 3) and grid[4] is grid.axes_row[1][1] is grid.axes_column[1][1]
    a, b, d = box(grid[0]), box(grid[1]), box(grid[3])
    assert a[2:] == pytest.approx(b[2:]) and a[0] == pytest.approx(d[0]) and a[2] == pytest.approx(1.5 * a[3], rel=0.01)
    grid[0].set_xlim(0, 1)
    assert (grid[1].get_xlim() == (0, 1)) == share
    assert svg(fig)


def test_a_grid_of_any_charts():
    fig = plt.figure()
    grid = Grid(fig, 111, nrows_ncols=(1, 2), axes_pad=0.3, label_mode="L")
    grid[0].plot([0, 1], [0, 5])
    assert grid[1].get_ylim() == grid[0].get_ylim()
    assert AxesGrid is ImageGrid
    with pytest.raises(ValueError):
        Grid(fig, 111, nrows_ncols=(1, 2), n_axes=5)
    with pytest.raises(ValueError):
        grid.set_label_mode("some")


def test_red_green_and_blue():
    fig = plt.figure()
    ax = RGBAxes(fig, [0.1, 0.1, 0.8, 0.8], pad=0)
    ax.imshow_rgb(*np.random.default_rng(1).random((3, 5, 5)))
    all_of_them, red = box(ax.RGB), box(ax.R)
    assert red[3] == pytest.approx(all_of_them[3] / 3, rel=0.02)


def test_charts_in_corners():
    fig, ax = plt.subplots()
    ax.plot([0, 10], [0, 10])
    small = inset_axes(ax, width=1.0, height="50%", loc="upper right", borderpad=0)
    main, own = box(ax), box(small)
    assert own[2:] == pytest.approx([1, main[3] / 2], abs=1e-3)
    assert own[:2] + own[2:] == pytest.approx(main[:2] + main[2:], abs=1e-3)
    zoomed = zoomed_inset_axes(ax, 2, loc="lower left")
    zoomed.set(xlim=(1, 2), ylim=(1, 2))
    x, y = ax.get_xlim(), ax.get_ylim()
    assert box(zoomed)[2:] == pytest.approx([2 * main[2] / (x[1] - x[0]), 2 * main[3] / (y[1] - y[0])], rel=1e-3)
    mark_inset(ax, zoomed, loc1=2, loc2=4, fc="none", ec="0.5")
    assert svg(fig)


def test_charts_over_a_host():
    host = host_subplot(111)
    other = host.twinx()
    a = host.plot([0, 1], [0, 1], label="a")[0]
    b = other.plot([0, 1], [0, 100], label="b")[0]
    assert (
        host.parasites == [other]
        and other.get_xlim() == host.get_xlim()
        and other.get_ylim()[1] >= 100 > host.get_ylim()[1]
    )
    handles, labels = host.get_legend_handles_labels()
    assert (handles, labels) == ([a, b], ["a", "b"])
    host.legend(labelcolor="linecolor")
    assert svg(host.figure)


def test_another_unit_over_a_host():
    host = host_subplot(111)
    over = host.twin(Affine2D().scale(2, 1))
    host.set(xlim=(0, 10), ylim=(0, 1))
    assert over.get_xlim() == (0, 5)
    over.plot([1], [0.5], "o")
    there = over.transData.transform((1, 0.5))
    assert there == pytest.approx(host.transData.transform((2, 0.5)))
    # Its marks are its own.
    over.set_xticks([1, 2], ["один", "два"])
    assert len(host.get_xticks()) > 2
    with pytest.raises(ValueError):
        host.get_aux_axes(viewlim_mode="some")


def test_parts_of_an_axis():
    host = host_subplot(111)
    host.axis["bottom"].toggle(ticklabels=False)
    host.axis["left", "bottom"].major_ticks.set_visible(False)
    host.axis["left"].set_label("висота")
    assert host.get_ylabel() == "висота"
    host.axis[:].set_visible(False)
    host.axis("off")
    with pytest.raises(KeyError):
        host.axis["middle"]


def test_things_that_stand_in_a_corner():
    _fig, ax = plt.subplots()
    sheet = AnchoredDrawingArea(40, 20, 0, 0, loc="upper right", pad=0)
    sheet.drawing_area.add_artist(Circle((10, 10), 10))
    round_ = AnchoredAuxTransformBox(ax.transData, loc="upper left")
    round_.drawing_area.add_artist(Circle((0, 0), 0.1))
    bar = AnchoredSizeBar(ax.transData, 0.5, "0.5", loc="lower right", color="red")
    for one in (sheet, round_, bar):
        before = svg(ax.figure)
        ax.add_artist(one)
        assert svg(ax.figure) != before


def test_the_automatic_marks_can_be_told_how_many_they_are():
    _fig, ax = plt.subplots()
    ax.set_ylim(0, 100)
    ax.yaxis.get_major_locator().set_params(nbins=2)
    assert list(ax.get_yticks()) == [0, 50, 100]


def test_arrows_say_what_is_right_and_up():
    """What goes to the left of the zero or under it is as whole as the rest, and so are letters as small as a part of a chart."""
    _fig, ax = plt.subplots()
    arrows = ax.add_artist(
        AnchoredDirectionArrows(ax.transAxes, "right", "up", color="black", angle=130, aspect_ratio=-1)
    )
    picture = svg(ax.figure)
    assert b"clip-path" not in picture
    small, large = (np.array(path.vertices) for path in (arrows.text_path_x, TextPath((0, 0), "right", size=8)))
    assert len(small) == len(large)
    assert (small - small[0]) * 100 == pytest.approx(large - large[0], abs=0.05)
