"""The rest of the charts in space, and collections, beside matplotlib's."""

import io

import numers as nm
import numpy as np
import pytest

import vizers.pyplot as plt
from vizers import tri
from vizers.art3d import Line3DCollection, Poly3DCollection
from vizers.collections import LineCollection, PolyCollection
from vizers.colors import LightSource, Normalize

STYLES = ["simple", "dark", "mono", "minimal"]


@pytest.fixture
def ax():
    yield plt.figure(figsize=(4, 3)).add_subplot(projection="3d")
    plt.close("all")


@pytest.fixture
def theirs():
    """A chart in space of matplotlib."""
    matplotlib = pytest.importorskip("matplotlib")
    matplotlib.use("agg")
    import matplotlib.pyplot as real

    yield real.figure().add_subplot(projection="3d")
    real.close("all")


def same(ours, others):
    """The same faces or lines, in the same order."""
    assert len(ours) == len(others)
    for a, b in zip(ours, others):
        np.testing.assert_allclose(np.asarray(a.tolist()), np.asarray(b, float), atol=1e-12)


def drawn(ax):
    ax.figure.savefig(io.BytesIO(), format="png")
    return True


HILLS = np.meshgrid(np.linspace(-3, 3, 30), np.linspace(-2, 2, 24))
HEIGHT = np.exp(-(HILLS[0] ** 2) - HILLS[1] ** 2) - 0.5 * np.exp(-((HILLS[0] - 1) ** 2) - (HILLS[1] - 1) ** 2)


@pytest.mark.parametrize("style", STYLES)
def test_every_kind_is_drawn_in_every_style(ax, style):
    ax.figure.set_style(style)
    (x, y), z = HILLS, HEIGHT
    at = np.linspace(0, 5, 20)
    for make in (
        lambda: ax.plot_trisurf(x[::4, ::4].ravel(), y[::4, ::4].ravel(), z[::4, ::4].ravel(), label="трикутники"),
        lambda: ax.contour(x, y, z),
        lambda: ax.contour(x, y, z, extend3d=True, cmap="viridis"),
        lambda: ax.contourf(x, y, z, zdir="x", offset=-4),
        lambda: ax.tricontour(x.ravel(), y.ravel(), z.ravel()),
        lambda: ax.tricontourf(x.ravel(), y.ravel(), z.ravel(), levels=4, offset=-1),
        lambda: ax.clabel(ax.contour(x, y, z)),
        lambda: ax.quiver([0, 1], [0, 1], [0, 1], 1, 2, 1, label="стрілки"),
        lambda: ax.voxels(np.ones((2, 2, 2))),
        lambda: ax.stem(at, np.sin(at), np.cos(at), label="стебла"),
        lambda: ax.bar(["a", "b"], [1, 2], zs=3, zdir="y", label="стовпці"),
        lambda: ax.fill_between(at, 0, np.sin(at), at, 1, 0, label="між"),
        lambda: ax.errorbar(at, at, at, 0.2, 0.1, fmt="o", capsize=3, label="похибки"),
        lambda: ax.plot_surface(x, y, z, lightsource=LightSource(90, 20)),
    ):
        make()
        ax.legend()
        assert drawn(ax)
        ax.clear()


# ----------------------------------------------------------------------------------------------------- beside matplotlib


def test_triangles_have_the_mean_heights_of_matplotlib(ax, theirs):
    rng = np.random.default_rng(1)
    x, y = rng.random((2, 40))
    z = np.sin(5 * x) * y
    real = theirs.plot_trisurf(x, y, z, cmap="viridis")
    triangles = real.axes and tri.Triangulation(x, y).triangles
    ours = ax.plot_trisurf(x, y, z, cmap="viridis")
    assert len(ours._points()) == len(triangles) == len(real.get_array())
    np.testing.assert_allclose(ours.get_clim(), real.get_clim(), rtol=1e-12)
    np.testing.assert_allclose(
        sorted(float(f[:, 2].mean()) for f in ours._points()), np.sort(real.get_array()), rtol=1e-12
    )
    own = ax.plot_trisurf(x, y, [[0, 1, 2]], Z=z, color="red")
    assert len(own._points()) == 1


@pytest.mark.parametrize("corners", [False, True])
def test_voxels_have_the_faces_of_matplotlib(ax, theirs, corners):
    rng = np.random.default_rng(5)
    filled = rng.random((3, 4, 2)) > 0.4
    args = [filled]
    if corners:
        args = [*(np.indices((4, 5, 3)) * 0.5 + 1), filled]
    real, ours = theirs.voxels(*args), ax.voxels(*args)
    assert list(ours) == sorted(tuple(map(int, at)) for at in real)
    of = lambda faces: sorted(sorted(map(tuple, np.asarray(f, float).tolist())) for f in faces)
    everything = [f for cube in real.values() for f in np.asarray(cube._faces)]
    cubes = next(iter(ours.values())).cubes
    assert of([f.tolist() for f in cubes._points()]) == of(everything)
    for axis in "xyz":
        np.testing.assert_allclose(getattr(ax, f"get_{axis}lim")(), np.array([0, filled.shape["xyz".index(axis)]])
                                   * (0.5 if corners else 1) + corners)  # fmt: skip


def test_voxels_have_colours_of_their_own(ax):
    colors = np.empty((2, 1, 1), dtype=object)
    colors[0, 0, 0] = "red"
    cubes = ax.voxels([[[True]], [[False]]], facecolors=colors)
    assert list(cubes) == [(0, 0, 0)]
    both = ax.voxels(np.ones((2, 1, 1)), facecolors=np.ones((2, 1, 1, 3)) * 0.5)
    both[1, 0, 0].set_facecolor("lime")
    both[0, 0, 0].set_edgecolor("black")
    found = both[1, 0, 0].cubes.get_facecolor()
    assert found.tolist()[1] == [0, 1, 0, 1] and abs(found.tolist()[0][0] - 0.5) < 0.01
    with pytest.raises(ValueError, match="each place"):
        ax.voxels(np.ones((2, 1, 1)), facecolors=[[["red", "red"]]])
    with pytest.raises(ValueError, match="three directions"):
        ax.voxels(np.ones((2, 1)))


@pytest.mark.parametrize("pivot", ["tail", "middle", "tip"])
@pytest.mark.parametrize("even", [False, True])
def test_arrows_go_where_those_of_matplotlib_do(ax, theirs, pivot, even):
    rng = np.random.default_rng(2)
    places, ways = rng.random((3, 9)), rng.normal(size=(3, 9))
    given = {"length": 0.4, "pivot": pivot, "normalize": even}
    real, ours = theirs.quiver(*places, *ways, **given), ax.quiver(*places, *ways, **given)
    # matplotlib lists the shafts first, each from its tip.
    same(ours.get_segments(), [np.asarray(s)[::-1] for s in real._segments3d[:9]])


@pytest.mark.parametrize("zdir", ["x", "y", "z"])
def test_flat_bars_stand_where_those_of_matplotlib_do(ax, theirs, zdir):
    given = {"zs": [1, 2, 3], "zdir": zdir, "width": 0.6, "bottom": [0, 1, 0]}
    real = theirs.bar([1, 2, 4], [3, 1, 2], **given)
    ours = ax.bar([1, 2, 4], [3, 1, 2], **given)
    same(ours._points(), [np.asarray(p._segment3d)[:4] for p in real])


@pytest.mark.parametrize("mode", ["auto", "quad", "polygon"])
@pytest.mark.parametrize("bent", [False, True])
def test_between_two_lines_are_the_faces_of_matplotlib(ax, theirs, mode, bent):
    if bent and mode == "polygon":
        pytest.skip("matplotlib draws one that is not flat, and says that it is wrong")
    at = np.linspace(0, 6, 15)
    lines = [at, np.sin(at) * bent, np.cos(at), at, 1 * bent, 2]
    where = np.cos(at) > -0.5
    real = theirs.fill_between(*lines, where=where, mode=mode)
    ours = ax.fill_between(*lines, where=where, mode=mode)
    faces = [f[~np.isnan(f).any(axis=1)] for f in np.ma.filled(np.ma.asarray(real._faces, float), np.nan)]
    if mode == "polygon" or not bent and mode == "auto":  # those of matplotlib are as long as the longest
        faces = [f[: len(o)] for f, o in zip(faces, ours._points())]
    same(ours._points(), faces)


def test_errors_reach_as_far_as_those_of_matplotlib(ax, theirs):
    rng = np.random.default_rng(3)
    x, y, z = rng.random((3, 8))
    given = {"xerr": 0.1, "yerr": rng.random((2, 8)), "zerr": rng.random(8), "errorevery": (1, 2)}
    real, ours = theirs.errorbar(x, y, z, fmt="o", **given)[0], ax.errorbar(x, y, z, fmt="o", **given)[0]
    for a, b in zip(ours, real, strict=True):
        shown = [s for s in np.asarray(b._segments3d) if np.abs(s[0] - s[1]).max() > 0]
        same(a.get_segments(), shown)


def test_contours_have_the_levels_of_matplotlib(ax, theirs):
    (x, y), z = HILLS, HEIGHT
    for name in ("contour", "contourf"):
        real, ours = getattr(theirs, name)(x, y, z), getattr(ax, name)(x, y, z)
        np.testing.assert_allclose(ours.levels.tolist(), real.levels)
    assert len(ax.tricontour(x.ravel(), y.ravel(), z.ravel(), 5).levels) > 3


def test_contours_stand_across_any_axis(ax):
    (x, y), z = HILLS, HEIGHT
    # Those of x are at numbers of x, over y and z.
    ax.contour(x, y, z, zdir="x", offset=-9)
    low, high = ax.get_xlim()
    assert low <= -9 and high >= 3
    assert drawn(ax)
    ax.clear()
    ax.contourf([0, 1, 2], [0, 5], [[0, 1, 2], [1, 2, 3]], zdir="y")
    assert ax.get_ylim() == (0, 5)
    with pytest.raises(ValueError, match="zdir"):
        ax.contour(x, y, z, zdir="w")


def light_case():
    rng = np.random.default_rng(4)
    heights = np.cumsum(rng.normal(size=(12, 15)), axis=1)
    return heights, rng.random((12, 15, 3))


@pytest.mark.parametrize("given", [{}, {"vert_exag": 3, "dx": 2, "dy": 0.5, "fraction": 1.4}])
def test_light_falls_as_that_of_matplotlib(given):
    colors = pytest.importorskip("matplotlib.colors")
    heights, rgb = light_case()
    real, ours = colors.LightSource(250, 30), LightSource(250, 30)
    near = lambda a, b, by=1e-9: np.testing.assert_allclose(np.asarray(a.tolist()), b, atol=by)
    near(ours.direction, real.direction)
    near(ours.hillshade(heights, **given), real.hillshade(heights, **given))
    for blend in ("hsv", "soft", "overlay"):
        near(
            ours.shade_rgb(rgb, heights, blend_mode=blend, **given),
            real.shade_rgb(rgb, heights, blend_mode=blend, **given),
        )
    dim = {"hsv_min_val": 0.2, "hsv_max_sat": 0.4}
    near(ours.shade_rgb(rgb, heights, **dim), real.shade_rgb(rgb, heights, **dim))
    import matplotlib

    cmap = matplotlib.colormaps["gist_earth"]
    near(ours.shade(heights, "gist_earth", **given), real.shade(heights, cmap, **given), 1 / 200)
    flat = np.ones((4, 4))
    near(ours.hillshade(flat), real.hillshade(flat))


def test_light_takes_functions_and_says_what_is_wrong():
    heights, rgb = light_case()
    lamp = LightSource()
    shown = lamp.shade_rgb(rgb, heights, blend_mode=lambda rgb, light: rgb * 0)
    assert float(nm.asarray(shown).max()) == 0
    for wrong in (
        lambda: lamp.hillshade([1, 2, 3]),
        lambda: lamp.shade_rgb(rgb, heights[:5]),
        lambda: lamp.shade_rgb(rgb, heights, blend_mode="bright"),
        lambda: lamp.hillshade([[1, 2, 3]]),
    ):
        with pytest.raises(ValueError):
            wrong()


# ------------------------------------------------------------------------------------------------------- planes, cameras


def test_lines_and_points_stand_across_any_axis(ax, theirs):
    x, y = [0, 1, 2], [5, 7, 6]
    for zdir in "xyz":
        for chart in (ax, theirs):
            chart.clear()
            chart.plot(x, y, 9, zdir=zdir)
        real = theirs.lines[0].get_data_3d()
        line = ax.plot(x, y, 9, zdir=zdir)[0]
        assert [list(map(float, row)) for row in real] == [row.tolist() for row in line.get_data_3d()]
        found = [getattr(ax, f"get_{axis}lim")() for axis in "xyz"]
        for (low, high), row in zip(found, real):
            assert low <= min(row) and high >= max(row)
        ax.scatter(x, y, 9, zdir=zdir, depthshade=True)
        assert drawn(ax)


def test_far_points_are_paler(ax):
    def red(image):
        return sum(n for n, c in image.getcolors(1 << 20) if c[0] > 200 and c[1] < 60)

    from PIL import Image

    found = []
    for fades in (False, True):
        ax.clear()
        ax.view_init(0, 0)
        ax.scatter([0, 1], [0, 1], [0, 1], c="red", s=90, depthshade=fades)
        out = io.BytesIO()
        ax.figure.savefig(out, format="png", transparent=False)
        found.append(red(Image.open(out).convert("RGB")))
    # The one that is near stays as it was.
    assert 0.4 * found[0] < found[1] < 0.6 * found[0]


def test_a_tilted_camera_and_a_large_box(ax):
    ax.plot([0, 1], [0, 1], [0, 1])
    ax.view_init(20, 30, 40)
    assert (ax.elev, ax.azim, ax.roll) == (20, 30, 40)
    assert drawn(ax)
    ax.view_init()
    assert ax.roll == 0
    ax.set_box_aspect(None, zoom=1.3)
    assert drawn(ax)
    with pytest.raises(ValueError, match="zoom"):
        ax.set_box_aspect(None, zoom=0)


def test_a_surface_has_a_colour_for_each_face(ax):
    (x, y), z = HILLS, HEIGHT
    ax.plot_surface(x, y, z, facecolors=np.full(z.shape, "red"), shade=False)
    assert drawn(ax)
    ax.plot_surface(x, y, z, facecolors=np.ones((z.shape[0] - 1, z.shape[1] - 1, 4)))
    with pytest.raises(ValueError, match="colours for a surface"):
        ax.plot_surface(x, y, z, facecolors=[["red", "blue"]])


def test_stems_stand_on_any_wall(ax):
    at = np.linspace(0, 6, 9)
    ax.stem(at, np.sin(at), np.cos(at), orientation="x", bottom=-3, linefmt="r--", markerfmt="D", basefmt=" ")
    assert ax.get_xlim()[0] <= -3
    assert drawn(ax)
    with pytest.raises(ValueError, match="orientation"):
        ax.stem(at, at, at, orientation="up")


# ------------------------------------------------------------------------------------------------------------ collections


def test_lines_of_one_collection_have_colours_of_numbers():
    _, ax = plt.subplots()
    t = np.linspace(0, 6, 50)
    points = np.stack([t, np.sin(t)], axis=1)
    pieces = np.stack([points[:-1], points[1:]], axis=1)
    lines = LineCollection(pieces, cmap="viridis", norm=Normalize(-1, 1), linewidths=np.linspace(1, 4, 49))
    lines.set_array(np.cos(t[:-1]))
    assert ax.add_collection(lines) is lines
    same(lines.get_segments(), pieces)
    assert lines.get_clim() == (-1, 1) and len(lines.get_linewidth()) == 49
    assert len(lines.get_color()) == 49
    ax.figure.colorbar(lines, ax=ax)
    low, high = ax.get_xlim()
    assert low <= 0 and high >= 6
    assert drawn(ax)
    lines.set_segments(pieces[:, :, ::-1])
    same(lines.get_segments(), pieces[:, :, ::-1])
    with pytest.raises(ValueError, match="49 widths for 3"):
        lines.set_segments(pieces[:3])
    with pytest.raises(ValueError, match="already"):
        ax.add_collection(lines)
    plt.close("all")


def test_polygons_of_one_collection():
    _, ax = plt.subplots()
    corners = [[(0, 0), (1, 0), (1, 1)], [(2, 0), (3, 0), (3, 1), (2, 2)]]
    made = ax.add_collection(PolyCollection(corners, facecolors=["red", "blue"], edgecolors="black", label="фігури"))
    assert made.get_facecolor().tolist() == [[1, 0, 0, 1], [0, 0, 1, 1]]
    assert made.get_edgecolor().tolist() == [[0, 0, 0, 1]]
    ax.legend()
    assert drawn(ax)
    with pytest.raises(TypeError, match="LineCollection or a PolyCollection"):
        ax.add_collection(object())
    with pytest.raises(ValueError, match="in space"):
        ax.add_collection(Poly3DCollection([[(0, 0, 0), (1, 0, 0), (0, 1, 1)]]))
    plt.close("all")


def test_collections_in_space(ax):
    flat = PolyCollection([[(0, 0), (1, 2), (2, 0)], [(0, 0), (1, 1), (2, 0)]], alpha=0.5)
    ax.add_collection3d(flat, zs=[3, 7], zdir="y")
    assert isinstance(flat, Poly3DCollection)
    assert [f[:, 1].tolist() for f in flat._points()] == [[3, 3, 3], [7, 7, 7]]
    lines = LineCollection([[(0, 0), (1, 2)]], colors="red")
    ax.add_collection3d(lines, zs=4, zdir="z")
    assert isinstance(lines, Line3DCollection) and lines.get_segments()[0].tolist() == [[0, 0, 4], [1, 2, 4]]
    own = Poly3DCollection([[(0, 0, 0), (1, 0, 0), (0, 1, 1)]], facecolor="lime", shade=True)
    ax.add_collection3d(own)
    assert drawn(ax)
    with pytest.raises(ValueError, match="zs"):
        ax.add_collection3d(LineCollection([[(0, 0), (1, 2)]]), zs=[1, 2])


def test_what_is_not_there_says_so(ax):
    at = [0, 1, 2]
    for wrong in (
        lambda: ax.view_init(vertical_axis="x"),
        lambda: ax.bar(at, at, align="left"),
        lambda: ax.quiver(at, at, at, at, at, [1, 2]),
        lambda: ax.quiver(at, at, at, 1, 1, 1, pivot="end"),
        lambda: ax.fill_between(at, at, at, at, at, at, mode="round"),
        lambda: ax.voxels(at, at),
        lambda: ax.errorbar(at, at, at, -1),
        lambda: ax.plot(at, at, at, axlim_clip=False),
        lambda: ax.bar3d(1, 1, 1, 1, 1, 1, zsort="first"),
        lambda: ax.hist(at),
        lambda: ax.plot_trisurf(at, [0, 1, 0]),
    ):
        with pytest.raises((TypeError, ValueError, NotImplementedError)):
            wrong()
    assert drawn(ax)
