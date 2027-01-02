"""Axes along lines of their own and grids of curves: the names of `mpl_toolkits.axisartist`."""

import io
import math

import numpy as np
import pytest

import vizers.pyplot as plt
from vizers import axisartist
from vizers.axisartist import angle_helper, floating_axes, grid_finder
from vizers.projections import PolarAxes
from vizers.transforms import Affine2D


@pytest.fixture(autouse=True)
def close():
    yield
    plt.close("all")


def svg(fig):
    out = io.BytesIO()
    fig.savefig(out, format="svg")
    return out.getvalue()


def chart(**given):
    return plt.figure().add_subplot(axes_class=axisartist.Axes, **given)


def polar():
    return Affine2D().scale(math.pi / 180, 1) + PolarAxes.PolarTransform()


def round_grid(**given):
    extremes = angle_helper.ExtremeFinderCycle(20, 20, lat_minmax=(0, math.inf))
    return axisartist.GridHelperCurveLinear(polar(), extreme_finder=extremes, **given)


def changes(ax, act):
    """Whether the picture is another one after this."""
    before = svg(ax.figure)
    act()
    return svg(ax.figure) != before


def test_axes_can_be_added_and_taken_out():
    ax = chart(ylim=(-2, 2))
    axis = ax.new_floating_axis(0, 0)
    assert changes(ax, lambda: ax.axis.__setitem__("y=0", axis))
    assert ax.axis["y=0"] is axis and set(ax.axis) == {"left", "right", "bottom", "top", "y=0"}
    plain = svg(ax.figure)
    assert changes(ax, lambda: axis.label.set_text("нуль"))
    axis.label.set_text("")
    assert svg(ax.figure) == plain
    assert changes(ax, lambda: ax.axis.pop("y=0"))
    assert "y=0" not in ax.axis


@pytest.mark.parametrize(
    "act",
    [
        lambda a: a.set_visible(False),
        lambda a: a.toggle(all=False),
        lambda a: a.toggle(ticklabels=False),
        lambda a: a.line.set_color("red"),
        lambda a: a.line.set_linewidth(4),
        lambda a: a.major_ticks.set_ticksize(12),
        lambda a: a.major_ticks.set_tick_direction("inout"),
        lambda a: a.major_ticks.set_color("red"),
        lambda a: a.major_ticklabels.set_pad(20),
        lambda a: a.major_ticklabels.set_color("red"),
        lambda a: a.major_ticklabels.set_rotation(30),
        lambda a: a.major_ticklabels.set(fontsize=20),
        lambda a: a.label.set_ha("left"),
        lambda a: a.label.set_va("bottom"),
        lambda a: a.label.set_rotation(45),
        lambda a: a.set_axis_direction("left"),
        lambda a: a.set_ticklabel_direction("-"),
        lambda a: a.set_axislabel_direction("-"),
        lambda a: a.invert_ticklabel_direction(),
        lambda a: a.set_axisline_style("->"),
        lambda a: a.set_axisline_style("-|>", size=2, facecolor="red"),
    ],
)
def test_all_that_an_axis_can_be_told_is_seen(act):
    ax = chart(ylim=(-2, 2), xlim=(0, 3))
    ax.axis["zero"] = axis = ax.new_floating_axis(0, 0)
    axis.label.set_text("x")
    axis.major_ticks.set_visible(True)
    assert changes(ax, lambda: act(axis))


def test_what_was_asked_before_an_axis_is_there_is_kept():
    def drawn(early):
        ax = chart(ylim=(-2, 2))
        axis = ax.new_floating_axis(1, 0.5, axis_direction="right")
        if early:
            axis.line.set_color("red")
        ax.axis["x"] = axis
        if not early:
            axis.line.set_color("red")
        return svg(ax.figure)

    assert drawn(True) == drawn(False)


def test_axes_through_zero():
    ax = plt.figure().add_subplot(axes_class=axisartist.AxesZero)
    ax.plot([-1, 1], [-1, 1])
    assert not ax.axis["xzero"].get_visible()
    assert changes(ax, lambda: ax.axis["xzero", "yzero"].set_visible(True))


def test_the_usual_axes_come_back():
    ax = chart()
    assert changes(ax, ax.toggle_axisline)
    ax.toggle_axisline(True)
    assert ax.axis["left"].get_visible()


def test_places_of_a_side():
    ax = chart()
    for wrong in (
        lambda: ax.new_fixed_axis("middle"),
        lambda: ax.new_floating_axis(2, 0),
        lambda: ax.axis["left"].set_ticklabel_direction("x"),
    ):
        with pytest.raises(ValueError):
            wrong()
    with pytest.raises(ValueError, match="style"):
        ax.axis["left"].set_axisline_style("=>")
    with pytest.raises(AttributeError):
        ax.axis["left"].get_helper().set_extremes(0, 1)
    assert "->" in ax.axis["left"].set_axisline_style()


def test_locators_and_formatters_of_angles_are_those_of_matplotlib():
    import mpl_toolkits.axisartist.angle_helper as theirs

    for name in ("LocatorDMS", "LocatorDM", "LocatorD", "LocatorHMS", "LocatorHM", "LocatorH"):
        for ends in ((0, 95), (10, 11), (120, 210), (-20, 340), (10, 10.01)):
            ours = getattr(angle_helper, name)(5)(*ends)
            marks, count, factor = getattr(theirs, name)(5)(*ends)
            assert np.asarray(ours[0]) == pytest.approx(np.asarray(marks)), (name, ends)
            assert ours[1:] == (count, pytest.approx(factor))
    assert angle_helper.FormatterDMS()("left", 1, [0, 30, -60]) == ["0°", "30°", "−60°"]
    assert angle_helper.FormatterDMS()("left", 60, [0, 90]) == ["0° 00′", "1° 30′"]
    assert angle_helper.FormatterHMS()("left", 1, [30])[0].startswith("2")


def test_places_and_words_of_a_grid():
    found, count, factor = grid_finder.FixedLocator([1, 2, 9])(0, 5)
    assert (found, count, factor) == ([1, 2], 2, 1)
    assert grid_finder.MaxNLocator(4)(0, 8)[2] == 1
    words = grid_finder.DictFormatter({1.0: "один"}, grid_finder.FormatterPrettyPrint())
    assert words("left", 1, [1.0, 2.0]) == ["один", "2"]


def test_a_grid_of_curves():
    grid = round_grid(grid_locator1=angle_helper.LocatorDMS(12), tick_formatter1=angle_helper.FormatterDMS())
    ax = chart(grid_helper=grid, aspect=1, xlim=(-5, 12), ylim=(-5, 10))
    assert changes(ax, lambda: ax.axis["right"].major_ticklabels.set_visible(True))
    assert changes(ax, lambda: setattr(ax.axis["right"].get_helper(), "nth_coord_ticks", 0))
    ax.axis["60"] = axis = ax.new_floating_axis(0, 60)
    assert changes(ax, lambda: axis.get_helper().set_extremes(2, 8))
    assert changes(ax, lambda: grid.update_grid_finder(grid_locator1=angle_helper.LocatorDMS(4)))
    assert changes(ax, lambda: ax.grid(False))
    with pytest.raises(ValueError):
        grid.update_grid_finder(some=1)


def test_functions_in_place_of_a_transform():
    grid = axisartist.GridHelperCurveLinear((lambda x, y: (x, y - x), lambda x, y: (x, y + x)))
    ax = chart(grid_helper=grid, xlim=(0, 10), ylim=(0, 10))
    assert svg(ax.figure)
    x, y = grid.grid_finder.transform_xy([1, 2], [5, 5])
    assert [*x] == [1, 2] and [*y] == [4, 3]
    assert [*grid.grid_finder.inv_transform_xy(x, y)[1]] == [5, 5]
    with pytest.raises(TypeError):
        axisartist.GridHelperCurveLinear("polar")


def test_functions_of_your_own_for_places_and_words():
    grid = round_grid(
        grid_locator1=lambda lo, hi: ([0, 90], 2, 1),
        tick_formatter1=lambda side, factor, marks: [f"<{m:g}>" for m in marks],
    )
    ax = chart(grid_helper=grid, xlim=(-5, 12), ylim=(-5, 10))
    assert svg(ax.figure)


def test_a_chart_with_the_shape_of_its_grid():
    grid = floating_axes.GridHelperCurveLinear(
        polar(), extremes=(0, 90, 2, 8), grid_locator2=grid_finder.MaxNLocator(3)
    )
    ax = plt.figure().add_subplot(axes_class=floating_axes.FloatingAxes, grid_helper=grid)
    assert ax.get_xlim()[1] == pytest.approx(8.08) and ax.get_aspect() == 1
    over = ax.get_aux_axes(polar())
    over.plot([45, 45], [2, 8])
    assert over.transData.transform((90, 8)) == pytest.approx(ax.transData.transform((0, 8)))
    assert changes(ax, lambda: ax.axis["left"].label.set_text("відстань"))
    assert changes(ax, lambda: ax.axis["top"].toggle(ticklabels=True))
    with pytest.raises(TypeError):
        plt.figure().add_subplot(axes_class=floating_axes.FloatingAxes, grid_helper=round_grid())


def test_a_third_axis_beside_the_second():
    host = plt.figure().add_subplot(axes_class=axisartist.HostAxes)
    second, third = host.twinx(), host.twinx()
    third.axis["right"] = third.new_fixed_axis("right", offset=(60, 0))
    near = host.get_position().bounds[2]
    for ax, top in ((host, 1), (second, 10), (third, 100)):
        ax.plot([0, 1], [0, top])
        ax.set_ylabel(str(top))
    assert svg(host.figure) and near < 0.95
    assert [ax.get_ylim()[1] for ax in (host, second, third)] == pytest.approx([1, 10, 100], rel=0.06)
    free = host.get_aux_axes(viewlim_mode=None, sharex=host)
    assert not any(free.axis[side].get_visible() for side in ("left", "right", "bottom", "top"))


def test_a_chart_over_a_sector_ends_with_it():
    helper = floating_axes.GridHelperCurveLinear(PolarAxes.PolarTransform(), extremes=(0, math.pi / 2, 1, 2))
    fig = plt.figure()
    ax = fig.add_subplot(axes_class=floating_axes.FloatingAxes, grid_helper=helper)
    over = ax.get_aux_axes(PolarAxes.PolarTransform())
    over.patch, ax.patch.zorder = ax.patch, 0.9
    assert over.patch is ax.patch and ax.patch.get_zorder() == 0.9
    inside, outside = (ax.transData.transform((r, r)) for r in (1.0, 0.5))
    assert ax.patch.contains_point(tuple(inside)) and not ax.patch.contains_point(tuple(outside))
    with pytest.raises(NotImplementedError, match="clip_path"):
        ax.patch = plt.Circle((0, 0), 1)
