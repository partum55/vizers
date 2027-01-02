"""Shapes, the styles of boxes and arrows, collections, and what is behind a chart."""

import io
import math
import xml.etree.ElementTree as ET

import numpy as np
import pytest

import vizers.pyplot as plt
from vizers import patches
from vizers.collections import (
    CircleCollection,
    EllipseCollection,
    EventCollection,
    PatchCollection,
    PathCollection,
    RegularPolyCollection,
)
from vizers.path import Path
from vizers.transforms import Affine2D


def drawn(fig, name="png", **given):
    out = io.BytesIO()
    fig.savefig(out, format=name, **given)
    return out.getvalue()


def chart(**limits):
    fig, ax = plt.subplots()
    ax.set(**({"xlim": (0, 10), "ylim": (0, 10)} | limits))
    return fig, ax


SHAPES = {
    "Rectangle": (((1, 2), 3, 4), {"angle": 30}),
    "Ellipse": (((1, 2), 3, 4), {"angle": 30}),
    "Circle": (((1, 2), 3), {}),
    "Arc": (((1, 2), 3, 1), {"theta1": 20, "theta2": 200}),
    "Wedge": (((1, 2), 3, 20, 200), {"width": 1}),
    "Annulus": (((1, 2), (3, 2), 0.5), {"angle": 30}),
    "Polygon": (([(0, 0), (1, 0), (1, 1)],), {}),
    "RegularPolygon": (((1, 2), 5), {"radius": 2, "orientation": 0.3}),
    "FancyArrow": ((1, 2, 3, 4), {"width": 0.2, "shape": "left"}),
    "FancyBboxPatch": (((1, 2), 3, 4), {"boxstyle": "round,pad=0.2"}),
}


@pytest.mark.parametrize("name", SHAPES)
def test_a_shape_has_the_outline_of_matplotlib(name):
    theirs = pytest.importorskip("matplotlib.patches")
    args, given = SHAPES[name]
    ours, theirs = (getattr(module, name)(*args, **given) for module in (patches, theirs))
    # The same box, and the same points inside.
    way = theirs.get_patch_transform()
    found, wanted = ours.get_path(), theirs.get_path().transformed(way)
    box = found.get_extents()
    if name != "Arc":  # matplotlib has all of the ellipse, and cuts it when it is drawn
        assert np.allclose(box.extents, wanted.get_extents().extents, atol=0.02), name
    grid = [(x, y) for x in np.linspace(-3, 6, 23) for y in np.linspace(-3, 8, 23)]
    if name not in ("Arc", "Annulus"):  # nor does it see the hole of its ring
        same = found.contains_points(grid) == wanted.contains_points(grid)
        assert np.mean(same) > 0.995, name


def test_the_parts_of_a_shape_can_be_changed():
    fig, ax = chart()
    box = ax.add_patch(patches.Rectangle((1, 1), 2, 3))
    before = drawn(fig)
    box.set_width(5)
    box.set_xy((2, 2))
    assert (box.get_x(), box.get_y(), box.get_width(), box.get_height()) == (2, 2, 5, 3)
    assert box.get_bbox().bounds == (2, 2, 5, 3) and box.get_center() == (4.5, 3.5)
    assert drawn(fig) != before
    disc = ax.add_patch(patches.Circle((5, 5), 1))
    disc.radius = 2
    disc.center = (4, 4)
    assert disc.get_radius() == 2 and np.allclose(disc.get_path().get_extents().extents, (2, 2, 6, 6), atol=1e-6)
    piece = ax.add_patch(patches.Wedge((5, 5), 1, 0, 90))
    piece.set_theta2(180)
    assert piece.theta2 == 180
    line = ax.add_patch(patches.Polygon([(0, 0), (1, 1), (2, 0)], closed=False))
    line.set_xy([(0, 0), (3, 3)])
    assert line.get_xy().tolist() == [[0, 0], [3, 3]]


def test_a_shape_knows_what_is_in_it():
    _, ax = chart()
    disc = ax.add_patch(patches.Circle((5, 5), 2))
    middle, corner = ax.transData.transform([(5, 5), (9, 9)])
    assert disc.contains_point(middle) and not disc.contains_point(corner)
    low, high = ax.transData.transform([(3, 3), (7, 7)])
    assert np.allclose(disc.get_window_extent().extents, (*low, *high), atol=1)


def test_a_path_may_have_holes():
    fig, ax = chart()
    outer, inner = Path.circle((5, 5), 4), Path.circle((5, 5), 2)
    ring = Path.make_compound_path(outer, Path(inner.vertices[::-1], inner.codes))
    ax.add_patch(patches.PathPatch(ring, fc="red", lw=0))
    _, h = fig.canvas.get_width_height()
    pixels = np.asarray(fig.canvas.buffer_rgba())

    def at(x, y):
        px, py = ax.transData.transform((x, y))
        return tuple(pixels[int(h - py), int(px)])

    assert at(5, 8) == (255, 0, 0, 255) and at(5.3, 5.3)[3] == 0


# ------------------------------------------------------------------------------------------------------------- styles


@pytest.mark.parametrize("name", patches.BoxStyle.get_styles())
def test_boxes_have_the_outline_of_matplotlib(name):
    theirs = pytest.importorskip("matplotlib.patches")
    args = (0, 0, 4, 1, 1)
    found, wanted = patches.BoxStyle(name)(*args), theirs.BoxStyle(name)(*args)
    assert np.allclose(found.get_extents().extents, wanted.get_extents().extents, atol=0.03)


def test_a_style_has_its_options():
    style = patches.BoxStyle("round", pad=0.5)
    assert str(style) == "round,pad=0.5" and style.pad == 0.5 and isinstance(style, patches.BoxStyle.Round)
    assert patches.BoxStyle("Round, pad=0.5").pad == 0.5
    assert (
        str(patches.ArrowStyle("->")) == "->" and str(patches.ArrowStyle("->", head_width=0.2)) == "->,head_width=0.2"
    )
    assert patches.ArrowStyle.CurveB(0.7).head_length == 0.7
    assert patches.ConnectionStyle("angle3,angleA=30").angleA == 30
    assert "rounding_size=None" in patches.BoxStyle.pprint_styles()
    with pytest.raises(ValueError, match="Unknown style"):
        patches.BoxStyle("cloud")
    with pytest.raises(ValueError, match="Incorrect style argument"):
        patches.BoxStyle("round,pad")
    with pytest.raises(TypeError):
        patches.BoxStyle("round", colour=1)


def test_a_box_of_your_own():
    asked = []

    def slanted(x0, y0, width, height, mutation_size):
        asked.append((width, height, mutation_size))
        return Path([(x0, y0), (x0 + width, y0), (x0 + width + 5, y0 + height), (x0, y0 + height)], closed=True)

    fig, ax = chart()
    plain = ax.text(5, 5, "box")
    without = drawn(fig)
    plain.set_bbox({"boxstyle": slanted, "fc": "red"})
    assert drawn(fig) != without and asked and all(v > 0 for v in asked[0])


@pytest.mark.parametrize("style", patches.ArrowStyle.get_styles())
@pytest.mark.parametrize("way", patches.ConnectionStyle.get_styles())
def test_every_arrow_goes_every_way(style, way):
    fig, ax = chart()
    without = drawn(fig)
    arrow = ax.add_patch(
        patches.FancyArrowPatch((1, 1), (8, 6), arrowstyle=style, connectionstyle=way, mutation_scale=20)
    )
    first = drawn(fig)
    assert first != without
    arrow.set_positions(None, (8, 9))
    assert drawn(fig) != first


def test_an_arrow_ends_at_a_shape():
    fig, ax = chart()
    disc = ax.add_patch(patches.Circle((8, 5), 1.5, fc="none", ec="none"))
    arrow = ax.add_patch(patches.FancyArrowPatch((1, 5), (8, 5), arrowstyle="-", color="red", lw=4, shrinkB=0))
    reach = lambda: np.nonzero((np.asarray(fig.canvas.buffer_rgba()) == (255, 0, 0, 255)).all(2))[1].max()
    whole = reach()
    arrow.set_patchB(disc)
    cut = reach()
    left = ax.transData.transform((6.5, 5))[0]
    assert whole > cut and abs(cut - left) < 5


def test_a_line_from_one_chart_to_another():
    fig, (left, right) = plt.subplots(1, 2)
    before = drawn(fig)
    fig.add_artist(
        patches.ConnectionPatch((0.5, 0.5), (0.5, 0.5), "data", "data", axesA=left, axesB=right, color="red")
    )
    both = drawn(fig)
    assert both != before
    far = patches.ConnectionPatch((0.5, 0.5), (0.5, 0.5), left.transData, right.transData)
    far.set_color([0, 0, 0])
    far.set_linewidth(4)
    right.add_artist(far)
    assert drawn(fig) != both


def test_a_shadow_goes_with_its_shape():
    fig, ax = chart()
    disc = ax.add_patch(patches.Circle((5, 5), 2, fc="red"))
    dark = ax.add_patch(patches.Shadow(disc, 5, -5))
    assert dark.get_zorder() < disc.get_zorder() and dark.get_facecolor()[0] == pytest.approx(0.3, abs=0.01)
    a, b = disc.get_window_extent(), dark.get_window_extent()
    point = fig.dpi / 72
    assert (b.x0 - a.x0) == pytest.approx(5 * point, abs=1) and (b.y0 - a.y0) == pytest.approx(-5 * point, abs=1)


# -------------------------------------------------------------------------------------------------------- collections


def test_shapes_with_numbers_have_the_colours_of_a_map():
    fig, ax = chart()
    shapes = PatchCollection([patches.Circle((i, i), 1) for i in range(1, 5)], cmap="viridis", alpha=0.5)
    shapes.set_array([0, 1, 2, 3])
    ax.add_collection(shapes)
    assert len({tuple(c) for c in shapes.get_facecolor()}) == 4
    fig.colorbar(shapes)
    assert drawn(fig)


def test_each_shape_keeps_its_look():
    _, ax = chart()
    given = [
        patches.Circle((2, 2), 1, fc="red", ec="blue", lw=3),
        patches.Rectangle((5, 5), 2, 2, fill=False, ec="green"),
    ]
    shapes = ax.add_collection(PatchCollection(given, match_original=True))
    assert shapes.get_facecolor()[0].tolist() == [1, 0, 0, 1] and shapes.get_facecolor()[1][3] == 0
    assert shapes.get_edgecolor()[0].tolist() == [0, 0, 1, 1]


@pytest.mark.parametrize(
    "made",
    [
        lambda at: RegularPolyCollection(5, sizes=(300,), **at),
        lambda at: CircleCollection([100, 400], **at),
        lambda at: EllipseCollection([2, 1], [1, 2], [0, 45], units="x", **at),
        lambda at: PathCollection([Path.unit_regular_star(5)], sizes=[200], **at),
    ],
    ids=["polygons", "circles", "ellipses", "paths"],
)
def test_shapes_at_places(made):
    fig, ax = chart()
    empty = drawn(fig)
    shapes = ax.add_collection(
        made({"offsets": [(2, 2), (7, 7)], "offset_transform": ax.transData, "facecolor": "red"})
    )
    first = drawn(fig)
    assert first != empty and shapes.get_offsets().tolist() == [[2, 2], [7, 7]]
    shapes.set_offsets([(3, 5)])
    assert drawn(fig) != first


def test_ellipses_are_as_large_as_their_units_say():
    _, ax = chart()
    shape = ax.add_collection(
        EllipseCollection([2], [1], [0], units="xy", offsets=[(5, 5)], offset_transform=ax.transData)
    )
    low, high = ax.transData.transform([(4, 4.5), (6, 5.5)])
    assert np.allclose(shape.get_window_extent().extents, (*low, *high), atol=1)


def test_events_can_be_moved():
    fig, ax = chart()
    events = ax.add_collection(EventCollection([1, 2, 3], linelength=0.5))
    before = drawn(fig)
    events.append_positions([8])
    events.set_lineoffset(5)
    assert list(events.get_positions()) == [1, 2, 3, 8] and drawn(fig) != before


# ------------------------------------------------------------------------------------------------- names, looks, ground


def test_things_have_their_names_in_an_svg():
    fig, ax = chart()
    (line,) = ax.plot([1, 2], [3, 4], "o-", gid="the <line>")
    disc = ax.add_patch(patches.Circle((5, 5), 1))
    disc.set_gid("disc")
    _, names = ET.XMLID(drawn(fig, "svg"))
    assert line.get_gid() == "the <line>" and {"the <line>", "disc"} <= names.keys()
    assert [e.tag.split("}")[1] for e in names["disc"]] == ["path"]
    disc.set_gid(None)
    assert disc.get_gid() is None and "disc" not in ET.XMLID(drawn(fig, "svg"))[1]
    (deep,) = plt.figure().add_subplot(projection="3d").plot([0, 1], [0, 1], [0, 1])
    with pytest.raises(NotImplementedError, match="in space"):
        deep.set_gid("deep")


def test_one_line_takes_the_look_of_another():
    _, ax = chart()
    (first,) = ax.plot([1, 2], [3, 4], "rs--", lw=5, label="first")
    (second,) = ax.plot([5, 6], [3, 4], zorder=7)
    second.update_from(first)
    assert (second.get_color(), second.get_linewidth(), second.get_linestyle(), second.get_marker()) == (
        first.get_color(),
        5,
        "--",
        "s",
    )
    assert second.get_xdata().tolist() == [5, 6] and second.get_zorder() == 7 and second.get_label() == "first"
    a, b = (ax.add_patch(patches.Circle((i, i), 1, **look)) for i, look in ((1, {"fc": "red", "lw": 3}), (5, {})))
    b.update_from(a)
    assert b.get_facecolor() == (1, 0, 0, 1) and b.center == (5, 5)


def test_an_axis_ends_at_a_sticky_edge():
    _, ax = plt.subplots()
    shape = ax.add_patch(patches.Rectangle((0, 1), 1, 2))
    assert ax.get_ylim()[0] < 1
    shape.sticky_edges.y[:] = [1]
    assert ax.get_ylim()[0] == 1 and ax.get_ylim()[1] > 3
    shape.sticky_edges.y.append(3)
    assert ax.get_ylim() == (1, 3)


def test_the_ground_of_a_chart():
    fig, ax = plt.subplots()
    ax.patch.set_facecolor("gold")
    assert ax.patch.get_facecolor() == ax.get_facecolor() == pytest.approx((1, 215 / 255, 0, 1), abs=0.01)
    ax.patch.set_alpha(0.5)
    assert ax.patch.get_alpha() == pytest.approx(0.5, abs=0.01)
    filled = drawn(fig)
    ax.patch.set_visible(False)
    assert not ax.patch.get_visible() and drawn(fig) != filled
    plt.setp(ax.patch, visible=True)
    assert drawn(fig) == filled
    with pytest.raises(NotImplementedError, match="spines"):
        ax.patch.set(edgecolor="k", linewidth=2)
    fig.patch.set_color("red")
    fig.patch.set_visible(False)
    assert fig.get_facecolor()[3] == 0
    fig.patch.set_visible(True)
    assert fig.get_facecolor() == (1, 0, 0, 1)


def test_data_can_be_cut_to_the_ground():
    fig, ax = plt.subplots(subplot_kw={"projection": "polar"})
    (line,) = ax.plot([0, 1], [0, 1])
    line.set_clip_path(ax.patch)
    assert line.get_clip_path() is ax.patch and drawn(fig)


def test_who_gets_what_the_pointer_does():
    _, ax = plt.subplots()
    assert ax.get_navigate() and ax.get_forward_navigation_events() == "auto"
    ax.set_navigate(False)
    ax.set_forward_navigation_events(True)
    assert not ax.get_navigate() and ax.get_forward_navigation_events() is True
    with pytest.raises(ValueError, match="auto"):
        ax.set_forward_navigation_events("always")


def test_artists_of_your_own_are_asked_before_a_picture():
    class Growing(patches.Circle):
        asked = 0

        def draw(self, renderer):
            self.asked += 1
            self.set_radius(self.asked)
            super().draw(renderer)

    fig, ax = chart()
    disc = ax.add_patch(Growing((5, 5), 1))
    first, second = drawn(fig), drawn(fig)
    assert first != second and disc.asked == 2

    seen = []
    number = fig.canvas.mpl_connect("draw_event", lambda event: seen.append(event.canvas))
    fig.canvas.draw()
    drawn(fig)
    fig.canvas.mpl_disconnect(number)
    drawn(fig)
    assert seen == [fig.canvas, fig.canvas]


def test_an_image_says_where_it_is():
    _, ax = plt.subplots()
    image = ax.imshow([[1, 2], [3, 4]], origin="lower", extent=(-2, 4, -3, 2), clim=(0, 10))
    assert image.get_extent() == [-2, 4, -3, 2] and image.get_clim() == (0, 10)
    image.set_extent((0, 1, 0, 1))
    assert image.get_extent() == [0, 1, 0, 1]
    assert ax.imshow([[1, 2], [3, 4]]).get_extent() == [-0.5, 1.5, 1.5, -0.5]
    with pytest.raises(ValueError, match="clim"):
        ax.imshow([[1]], clim=(0, 1), vmin=0)


def test_a_wedge_of_a_pie_is_a_shape():
    _, ax = plt.subplots()
    first, second = ax.pie([1, 3], startangle=0, radius=2, center=(1, 1)).wedges
    assert (first.theta1, first.theta2, first.r, *first.center) == pytest.approx((0, 90, 2, 1, 1))
    assert second.theta2 == pytest.approx(360)
    box = first.get_path().get_extents()
    assert np.allclose(box.extents, (1, 1, 3, 3), atol=1e-3)
    assert ax.add_patch(patches.Shadow(first, -3, -3)).get_zorder() < first.get_zorder()


def test_a_second_axis_stands_at_a_value():
    fig, ax = chart(ylim=(-5, 5))
    at_part = ax.secondary_xaxis(0.2)
    first = drawn(fig)
    at_part.remove()
    ax.secondary_xaxis(0, transform=ax.transData).set_xlabel("zero")
    assert drawn(fig) != first
    with pytest.raises(NotImplementedError):
        ax.secondary_yaxis(0, transform=Affine2D().scale(2))


def test_two_axes_in_space_are_equal():
    fig, ax = plt.subplots(subplot_kw={"projection": "3d"})
    ax.plot([0, 4], [0, 1], [0, 100])
    ax.set_aspect("equalxy")
    fig2, whole = plt.subplots(subplot_kw={"projection": "3d"})
    whole.plot([0, 4], [0, 1], [0, 100])
    whole.set_aspect("equal")
    assert drawn(fig) != drawn(fig2)
    other = fig.add_subplot(122, projection="3d")
    other.sharez(ax)
    assert other.get_zlim() == ax.get_zlim()


def test_the_places_of_the_charts():
    fig, axs = plt.subplots(1, 2)
    pars = fig.subplotpars
    first, last = axs[0].get_position(), axs[1].get_position()
    assert pars.left == pytest.approx(first.x0) and pars.right == pytest.approx(last.x1)
    fig.subplots_adjust(left=0.4, wspace=0.5)
    assert fig.subplotpars.left == pytest.approx(0.4, abs=0.01) and fig.subplotpars.wspace == 0.5


def test_an_arc_is_that_of_the_angles_that_are_seen():
    found = patches.Arc((0, 0), 4, 1, theta1=0, theta2=45).get_path()
    x, y = found.vertices[-1]
    assert math.degrees(math.atan2(y, x)) == pytest.approx(45)
