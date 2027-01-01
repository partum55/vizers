"""Matrices, contours and arrows, against matplotlib and contourpy."""

import io
import itertools
import xml.etree.ElementTree as ET

import contourpy
import matplotlib as mpl
import matplotlib.colors as mcolors
import matplotlib.pyplot as mplt
import numpy as np
import pytest
from PIL import Image

import vizers
import vizers.pyplot as plt
from vizers import cm, colors

mpl.use("Agg")


@pytest.fixture(autouse=True)
def _clean():
    yield
    plt.close("all")
    mplt.close("all")


def bare(size=(4, 4), **kwargs):
    """A chart that is all data: 8 points are left around it."""
    fig, ax = plt.subplots(figsize=tuple((s * 100 + 16) / 72 for s in size), **kwargs)
    ax.axis("off")
    return fig, ax


def inside(fig, dpi=72, **kwargs):
    """The pixels of the data, as an array."""
    out = io.BytesIO()
    fig.savefig(out, dpi=dpi, **kwargs)
    edge = round(8 * dpi / 72)
    return np.asarray(Image.open(out))[edge:-edge, edge:-edge].astype(int)


def svg(fig):
    out = io.BytesIO()
    fig.savefig(out, format="svg")
    return ET.fromstring(out.getvalue())


def words(fig):
    return [e.get("aria-label") for e in svg(fig).iter() if e.get("aria-label")]


def middles(image, rows, cols):
    """The pixel in the middle of each cell."""
    h, w = image.shape[0] / rows, image.shape[1] / cols
    return image[np.ix_(((np.arange(rows) + 0.5) * h).astype(int), ((np.arange(cols) + 0.5) * w).astype(int))]


# ------------------------------------------------------------------------------------------------------------- colours


@pytest.mark.parametrize("name", [n for n in colors.colormaps if n in mpl.colormaps])
def test_maps_are_those_of_matplotlib(name):
    t = np.linspace(0, 1, 256)
    ours, theirs = np.array(colors.colormaps[name](t)), mpl.colormaps[name](t)
    assert abs(ours - theirs).max() <= 0.5 / 255 + 1e-9


def test_maps_of_ones_own():
    ours, theirs = (m.LinearSegmentedColormap.from_list("x", ["red", (1, 1, 1), "#0000ff"]) for m in (colors, mcolors))
    t = np.linspace(0, 1, 50)
    assert abs(np.array(ours(t)) - theirs(t)).max() < 0.006
    ours, theirs = (
        m.LinearSegmentedColormap.from_list("x", [(0, "k"), (0.2, "r"), (1, "w")]) for m in (colors, mcolors)
    )
    assert abs(np.array(ours(t)) - theirs(t)).max() < 0.006
    listed = colors.ListedColormap(["r", "g", "b"]).with_extremes(under="k", over="w", bad="0.5")
    assert [listed(v)[:3] for v in (-0.1, 0.3, 0.5, 1.0, 1.1)] == [
        (0, 0, 0),
        (1, 0, 0),
        (0, 128 / 255, 0),
        (0, 0, 1),
        (1, 1, 1),
    ]
    assert listed(float("nan"))[0] == 128 / 255 and listed.reversed()(-1)[0] == 1
    assert plt.cm.viridis == colors.colormaps["viridis"] == plt.get_cmap("viridis")
    assert plt.get_cmap("viridis", 5).N == 5
    with pytest.raises(KeyError, match="azure"):
        colors.colormaps["rainbows"]


def test_every_map_of_matplotlib_is_there():
    for name, theirs in mpl.colormaps.items():
        ours = colors.colormaps[name]
        assert ours.N == theirs.N, name
        off = np.array([ours(i) for i in range(ours.N)]) - [theirs(i) for i in range(theirs.N)]
        assert np.abs(off).max() * 255 < 1.01, name


NORMS = {
    "linear": ("Normalize", (), {"vmin": -3, "vmax": 30}),
    "follows the data": ("Normalize", (), {}),
    "clip": ("Normalize", (), {"vmin": 2, "vmax": 9, "clip": True}),
    "log": ("LogNorm", (), {"vmin": 0.5, "vmax": 40}),
    "log of the data": ("LogNorm", (), {}),
    "symlog": ("SymLogNorm", (2,), {"linscale": 0.5, "base": 10, "vmin": -40, "vmax": 40}),
    "power": ("PowerNorm", (0.5,), {"vmin": 0}),
    "two slopes": ("TwoSlopeNorm", (5,), {"vmin": -10, "vmax": 50}),
    "centered": ("CenteredNorm", (3,), {}),
    "halfrange": ("CenteredNorm", (3, 20), {}),
    "boundaries": ("BoundaryNorm", ([-10, 0, 1, 5, 20, 50], 256), {}),
}


@pytest.mark.parametrize("name", NORMS)
def test_norms_give_the_colours_of_matplotlib(name):
    kind, args, kwargs = NORMS[name]
    data = np.array([[-9, -2, -0.5, 0, 0.3, 1], [1.5, 2, 3, 4.9, 7, 9], [12, 19, 25, 33, 42, 49]])
    if name.startswith("power"):
        data = abs(data)
    fig, ax = bare((6, 3))
    ax.imshow(data, norm=getattr(colors, kind)(*args, **kwargs), cmap="viridis")
    theirs = mplt.imshow(data, norm=getattr(mcolors, kind)(*args, **kwargs), cmap="viridis")
    wanted = theirs.to_rgba(theirs.get_array()) * 255
    got = middles(inside(fig), 3, 6)
    shown = wanted[..., 3] > 0
    assert (got[..., 3] > 0).tolist() == shown.tolist()
    # A place right between two colours of the map may fall to either.
    assert abs(got - wanted)[shown].max() <= 4


def test_limits_follow_the_data():
    _, ax = plt.subplots()
    im = ax.imshow([[1, 2], [3, float("nan")]])
    assert im.get_clim() == (1, 3)
    im.set_data([[1, 2], [3, 7]])
    assert im.get_clim() == (1, 7)
    im.set_clim(vmax=5)
    im.set_data([[0, 2], [3, 70]])
    assert im.get_clim() == (1, 5)
    for wrong in (
        {"vmin": 2, "vmax": 1},
        {"norm": "log", "vmin": -1},
        {"norm": "sqrt"},
        {"norm": colors.LogNorm(), "vmin": 1},
    ):
        with pytest.raises(ValueError):
            ax.imshow([[1, 2]], **wrong)
    with pytest.raises(ValueError):
        ax.pcolormesh([[1, 2]], norm=colors.BoundaryNorm([3, 2, 1]))


# ------------------------------------------------------------------------------------------------------------ matrices


def test_each_cell_has_its_colour_on_its_place():
    data = np.arange(12.0).reshape(3, 4)
    grey = np.round(data / 11 * 255)
    for origin, wanted in (("upper", grey), ("lower", grey[::-1])):
        fig, ax = bare((4, 3))
        ax.imshow(data, cmap="gray", origin=origin)
        assert abs(middles(inside(fig), 3, 4)[..., 0] - wanted).max() <= 1
        assert plt.gca().get_ylim() == ((2.5, -0.5) if origin == "upper" else (-0.5, 2.5))
    # More cells than are parted from each other, so they are one picture.
    data = np.random.default_rng(0).random((40, 50))
    fig, ax = bare((5, 4))
    ax.imshow(data, cmap="gray", vmin=0, vmax=1)
    assert abs(middles(inside(fig, dpi=144), 40, 50)[..., 0] - data * 255).max() <= 1.5


def test_a_picture_keeps_its_colours():
    data = np.random.default_rng(0).integers(0, 256, (30, 40, 4), np.uint8)
    data[..., 3] = 255
    for given in (data, data / 255, data[..., :3], data[..., :3].astype(np.float32) / 255):
        fig, ax = bare((4, 3))
        ax.imshow(given)
        assert abs(middles(inside(fig, dpi=144), 30, 40) - data).max() <= 1


def test_gaps_and_masks_are_see_through():
    masked = np.ma.masked_greater(np.arange(4.0).reshape(2, 2), 2)
    for data in (masked, [[0, 1], [2, None]], masked.filled(np.nan)):
        fig, ax = bare((2, 2))
        ax.imshow(data)
        assert (middles(inside(fig), 2, 2)[..., 3] == [[255, 255], [255, 0]]).all()


def test_large_matrices_are_averaged_and_small_ones_blended():
    fine = np.indices((2000, 2000)).sum(0) % 2
    fig, ax = bare((3, 3))
    ax.imshow(fine, cmap="gray")
    assert abs(inside(fig)[5:-5, 5:-5, 0] - 127).max() <= 8
    for kind in ("bilinear", "bicubic"):
        fig, ax = bare((4, 1))
        ax.imshow([[0.0, 1.0, 2.0, 3.0]], cmap="gray", interpolation=kind)
        row = inside(fig, dpi=144)[50, :, 0]
        assert (np.diff(row) >= 0).all() and len(set(row.tolist())) > 100, kind


def test_cells_of_a_mesh_are_where_matplotlib_has_them():
    data = np.random.default_rng(1).random((4, 5))
    edges = ([0, 1, 3, 4, 8, 9], [0, 2, 3, 7, 8])
    cases = {
        "edges": edges,
        "middles": ([0, 1, 3, 4, 8], [0, 2, 3, 7]),
        "corners": np.meshgrid(*edges),
        "middles of all": np.meshgrid([0, 1, 3, 4, 8], [0, 2, 3, 7]),
        "bent": [a + 0.3 * b for a, b in zip(np.meshgrid(*edges), np.meshgrid(*edges)[::-1])],
        "down": (edges[0][::-1], edges[1]),
    }
    for name, (x, y) in cases.items():
        fig, ax = bare()
        ax.pcolormesh(x, y, data, cmap="gray", vmin=0, vmax=1)
        ours = inside(fig)
        theirs, their_ax = mplt.subplots(figsize=(4, 4), dpi=100)
        their_ax.set_position([0, 0, 1, 1])
        their_ax.axis("off")
        their_ax.pcolormesh(x, y, data, cmap="gray", vmin=0, vmax=1, shading="auto")
        theirs.canvas.draw()
        wanted = np.asarray(theirs.canvas.buffer_rgba()).astype(int)
        shown = ours[..., 3] > 250
        # At the edges of cells pixels are blends, and not the same ones.
        near = [np.roll(wanted, (dy, dx), (0, 1)) for dy in range(-2, 3) for dx in range(-2, 3)]
        flat = (np.ptp(near, axis=0) == 0).all(-1)
        assert (shown & flat).mean() > 0.3 and abs(ours[..., 0] - wanted[..., 0])[shown & flat].max() <= 1, name
        if name != "bent":
            assert shown.all(), name


def test_no_gap_shows_between_cells():
    for x in (np.linspace(0, 1, 40), np.linspace(0, 1, 14) ** 2):
        n = len(x) - 1
        fig, ax = bare((3, 3))
        ax.pcolormesh(x, x, np.ones((n, n)), vmin=0, vmax=1, cmap="gray_r")
        assert (inside(fig)[2:-2, 2:-2] == [0, 0, 0, 255]).all()


def test_numbers_in_cells():
    fig, ax = plt.subplots(figsize=(4, 4))
    im = ax.imshow([[1, 0.25], [-0.5, None]], values=True)
    assert {"1.00", "0.25", "−0.50"} <= set(words(fig))
    im.set(values=False)
    assert "1.00" not in words(fig)
    # The style that writes numbers at bars does so here, where they fit.
    fig, ax = plt.subplots(style="minimal")
    ax.imshow([[10, 20], [30, 40]])
    assert {"10", "20", "30", "40"} <= set(words(fig))
    fig, ax = plt.subplots(style="minimal")
    ax.imshow(np.arange(2500).reshape(50, 50))
    assert "1234" not in words(fig)


def test_a_picture_is_cut_at_the_limits():
    fig, ax = bare((2, 2))
    ax.imshow(np.arange(10000.0).reshape(100, 100), aspect="auto", cmap="gray")
    ax.set_xlim(20, 60)
    ax.set_ylim(60, 20)
    pixels = inside(fig)
    assert pixels[..., 0].min() >= 2000 / 9999 * 255 - 2 and pixels[..., 0].max() <= 6061 / 9999 * 255 + 2
    out = io.BytesIO()
    fig.savefig(out, dpi=72)
    assert np.asarray(Image.open(out))[2, 2, 3] == 0
    image = next(e for e in svg(fig).iter() if e.tag.endswith("image"))
    assert image.get("clip-path")


# ------------------------------------------------------------------------------------------------------------ contours


@pytest.mark.parametrize(
    "low, high", [(0, 1), (-3.2, 4.1), (0, 80), (1e-5, 3e-5), (-1e6, 2), (1000, 1001), (0.1, 0.77)]
)
@pytest.mark.parametrize("count", [None, 3, 12])
def test_levels_are_those_of_matplotlib(low, high, count):
    z = np.linspace(low, high, 30).reshape(5, 6)
    for name in ("contour", "contourf"):
        for extend in ("neither", "both", "min", "max"):
            ours = getattr(plt.gca(), name)(z, **{} if count is None else {"levels": count}, extend=extend).levels
            theirs = getattr(mplt.gca(), name)(z, **{} if count is None else {"levels": count}, extend=extend).levels
            assert np.allclose(np.asarray(ours), theirs, rtol=1e-9, atol=1e-12 * abs(high)), (name, extend)


def test_bands_are_as_large_as_those_of_contourpy():
    rng = np.random.default_rng(2)
    shades = ["#000000", "#330000", "#660000", "#990000", "#cc0000"]
    for k in range(12):
        z = rng.normal(size=(6, 7))
        if k % 2:
            z[rng.random(z.shape) < 0.1] = np.nan
        levels = [-2.5, -0.7, 0, 0.4, 1, 2.9]
        for alpha in (1, 0.5):
            fig, ax = bare((6, 5))
            ax.contourf(z, levels, colors=shades, alpha=alpha)
            pixels = inside(fig)
            lines = contourpy.contour_generator(z=np.ma.masked_invalid(z), corner_mask=True, fill_type="OuterOffset")
            for i, (low, high) in enumerate(itertools.pairwise(levels)):
                area = 0
                for points, offsets in zip(*lines.filled(low, high)):
                    for a, b in itertools.pairwise(offsets):
                        x, y = points[a:b].T
                        area += np.sum(x[:-1] * y[1:] - x[1:] * y[:-1]) / 2
                # Pixels at the edges are blends.
                near = (abs(pixels[..., 0] - 0x33 * i) < 8) & (abs(pixels[..., 3] - 255 * alpha) < 8)
                assert abs(near.mean() - area / 30) < 0.012, (k, i, alpha)


def test_bands_have_no_seam():
    fig, ax = bare()
    ax.contourf(np.add.outer(np.arange(20), np.arange(20)) / 3.0, levels=12, colors=["#ff0000"])
    assert (inside(fig)[2:-2, 2:-2] == [255, 0, 0, 255]).all()


def test_the_least_value_is_not_a_hole():
    z = np.zeros((4, 4))
    z[2, 2] = 1
    fig, ax = bare()
    ax.contourf(z, [0, 0.5, 1])
    assert (inside(fig)[2:-2, 2:-2, 3] == 255).all()


def test_labels_on_lines():
    y, x = np.mgrid[-2:2:60j, -2:2:60j]
    fig, ax = plt.subplots()
    lines = ax.contour(x, y, np.hypot(x, y), levels=[0.5, 1, 1.5])
    before = len(words(fig))
    ax.clabel(lines)
    assert {"0.5", "1", "1.5"} <= set(words(fig)) and len(words(fig)) > before
    ax.clabel(lines, [1], fmt="%.2f m")
    assert "1.00 m" in words(fig)
    ax.clabel(lines, fmt={1: "один"})
    assert "один" in words(fig)


def test_wrong_contours_are_refused():
    ax = plt.gca()
    z = np.eye(4)
    for args in ((z[0],), (z, [2, 1]), (range(3), range(4), z), (z[:1],), (z, [0, float("nan")])):
        with pytest.raises((ValueError, TypeError)):
            ax.contour(*args)
    with pytest.raises(ValueError, match="two levels"):
        ax.contourf(z, [0.5])
    with pytest.raises(ValueError, match="not both"):
        ax.contour(z, colors="k", cmap="viridis")
    assert ax.contour(np.zeros((3, 3))).levels.size  # flat data is drawn, as nothing
    plt.savefig(io.BytesIO())


# -------------------------------------------------------------------------------------------------------------- arrows


def arrow(fig):
    """From the tail to the tip of the one arrow, in points."""
    path = next(e for e in svg(fig).iter() if (e.get("d") or "").count("L") == 6)
    points = np.array([p.replace("M", "").split() for p in path.get("d").rstrip("Z").split("L")], float)
    return points[3] - (points[0] + points[6]) / 2, points[3]


def test_arrows_are_as_long_as_asked():
    for given, wanted in (
        ({"scale": 10}, (40 * 3, -40 * 4)),
        ({"scale": 10, "scale_units": "inches"}, (7.2 * 3, -7.2 * 4)),
        ({"scale": 10, "scale_units": "height"}, (20 * 3, -20 * 4)),
        ({"scale": 1, "scale_units": "xy", "angles": "xy"}, (40 * 3, -20 * 4)),
    ):
        fig, ax = bare((4, 2))
        ax.quiver([0], [0], [3], [4], **given)
        ax.set_xlim(-5, 5)
        ax.set_ylim(-5, 5)
        by, _tip = arrow(fig)
        assert np.allclose(by, wanted, atol=0.03), given
        fig, ax = bare((4, 2))
        ax.quiver([0], [0], [3], [4], pivot="tip", **given)
        ax.set_xlim(-5, 5)
        ax.set_ylim(-5, 5)
        assert np.allclose(arrow(fig)[1], (208, 108), atol=0.03)


def test_arrows_take_colours_from_numbers():
    fig, ax = bare()
    q = ax.quiver([0, 1], [0, 1], [1, 1], [0, 0], [5, 9], cmap="gray")
    assert q.get_clim() == (5, 9)
    fills = [e.get("fill") for e in svg(fig).iter() if (e.get("d") or "").count("L") == 6]
    assert fills == ["#000000", "#ffffff"]
    with pytest.raises(ValueError):
        ax.quiver([0, 1], [0, 1], [1, 1, 1], [0, 0, 0])
    q.set_UVC([1, float("nan")], [0, 1])
    assert sum((e.get("d") or "").count("L") == 6 for e in svg(fig).iter()) == 1


# --------------------------------------------------------------------------------------------------------- colour bars


def test_a_bar_says_which_colour_is_which_number():
    fig, ax = plt.subplots()
    im = ax.imshow([[0, 50], [75, 100]], aspect="auto")
    without = words(fig)
    bar = fig.colorbar(im, label="Бали")
    assert {"Бали", "100"} <= set(words(fig)) - set(without)
    bar.set_ticks([0, 100], labels=["мало", "багато"])
    assert {"мало", "багато"} <= set(words(fig))
    with pytest.raises(ValueError):
        bar.set_ticks([0, 1], labels=["один"])
    with pytest.raises(TypeError):
        fig.colorbar(im, orientation="horizontal", location="left")
    with pytest.raises(RuntimeError):
        plt.subplots()[1].colorbar()


def rows_of(image, pixel):
    """The box of all pixels of one colour: top, bottom, left and right."""
    found = np.argwhere(np.abs(image - pixel).max(axis=-1) <= 2)
    (top, left), (bottom, right) = found.min(axis=0), found.max(axis=0)
    return top, bottom, left, right


@pytest.mark.parametrize("side", ["right", "left", "top", "bottom"])
def test_a_bar_stands_at_any_side_of_any_charts(side):
    upright = side in ("right", "left")
    fig, axes = plt.subplots(2, 2)
    two = colors.ListedColormap(["#ff0000", "#00ff00"])
    for ax in axes.flat:
        im = ax.imshow([[1, 1], [1, 1]], cmap=two, vmin=0, vmax=9, aspect="auto")
    bar = fig.colorbar(im, ax=axes, location=side)
    assert bar.orientation == ("vertical" if upright else "horizontal")
    image = inside(fig)[..., :3]
    # Only the upper half of the bar is green, and the charts are red.
    red, green = rows_of(image, [255, 0, 0]), rows_of(image, [0, 255, 0])
    high, wide = image.shape[:2]
    assert {
        "right": green[2] > 0.85 * wide,
        "left": green[3] < 0.15 * wide,
        "top": green[1] < 0.15 * high,
        "bottom": green[0] > 0.85 * high,
    }[side]
    first, last = (0, 1) if upright else (2, 3)
    assert green[last] - green[first] == pytest.approx((red[last] - red[first]) / 2, abs=3)
    bar.remove()
    assert not (np.abs(inside(fig)[..., :3] - [0, 255, 0]).max(axis=-1) < 3).any()


def test_a_bar_fills_a_chart_of_its_own():
    fig, axes = plt.subplots(1, 3, width_ratios=[4, 4, 1])
    im = axes[0].imshow([[1, 2], [3, 4]], aspect="auto")
    bar = fig.colorbar(im, cax=axes[2], ticks=[1, 2.5, 4], format="%.2f", label="here")
    assert bar.ax.get_position() == axes[2].get_position()
    assert {"1.00", "2.50", "4.00", "here"} <= set(words(fig))
    free = cm.ScalarMappable(colors.Normalize(0, 7), "jet")
    with pytest.raises(ValueError, match="ax="):
        fig.colorbar(free)
    fig.colorbar(free, ax=axes[1])
    assert "7" in words(fig)
    assert free.to_rgba(7) == pytest.approx(mpl.colormaps["jet"](1.0), abs=0.01)
    line = axes[1].plot([1, 2])[0]
    with pytest.raises(TypeError):
        fig.colorbar(line, ax=axes)


def test_numbers_at_steps_are_round():
    z = np.linspace(-7, 9, 30).reshape(5, 6)
    for step, high, wanted in ((1.5, 4, {"9", "6", "3", "0", "−3", "−6"}), (1, 2.2, {"−8", "−4", "0", "4", "8"})):
        fig, ax = plt.subplots(figsize=(4, high))
        ax.axis("off")
        fig.colorbar(ax.contourf(z, levels=np.arange(-7.5 if step == 1.5 else -8, 9.1, step)))
        assert set(words(fig)) == wanted


def test_bars_of_every_kind_are_drawn():
    for norm in (
        "linear",
        "log",
        colors.SymLogNorm(1),
        colors.PowerNorm(0.3),
        colors.TwoSlopeNorm(20),
        colors.CenteredNorm(3),
    ):
        for style in plt.style.available:
            fig, ax = plt.subplots(style=style)
            fig.colorbar(ax.imshow([[1, 50], [75, 1000]], norm=norm))
            assert len(words(fig)) >= 5, (norm, style)
    for norm in (colors.BoundaryNorm([1, 10, 100, 1000]), None):
        fig, ax = plt.subplots()
        fig.colorbar(ax.contourf([[1, 50], [75, 1000]], extend="both", norm=norm), extend="max", shrink=0.5)
        plt.savefig(io.BytesIO())


def test_the_styles_have_maps_of_their_own():
    seen = set()
    for style in plt.style.available:
        fig, ax = bare((1, 1), style=style)
        ax.imshow([[0.0, 1.0], [1.0, 0.0]])
        seen.add(tuple(inside(fig)[5, 60]))
    assert len(seen) == 3  # simple and minimal have the same
    fig, ax = bare((2, 2), style={"base": "dark", "colormap": "magma"})
    ax.imshow([[1.0, 0.0], [0.0, 0.0]])
    assert abs(inside(fig)[50, 50] / 255 - np.array(colors.colormaps["magma"](1.0))).max() < 0.01
    with pytest.raises(ValueError, match="no colour map"):
        plt.subplots(style={"colormap": "rainbows"})


def test_maps_of_matplotlib_are_taken():
    fig, ax = bare((1, 1))
    ax.imshow(np.ones((1, 1)), cmap=mpl.colormaps["jet"], vmin=0, vmax=2)
    wanted = np.array(mpl.colormaps["jet"](0.5)) * 255
    assert abs(inside(fig)[50, 50] - wanted).max() <= 1
    assert vizers.colormaps["azure"].N == 256


# ---------------------------------------------------------------------------------------- what is drawn as colours, asked


def test_numbers_and_norms_can_be_asked_for():
    _, ax = plt.subplots()
    image = ax.imshow([[0, 1, 2], [3, 4, 5]], cmap="magma")
    assert image.get_array().tolist() == [[0, 1, 2], [3, 4, 5]]
    assert image.get_cmap().name == image.cmap.name == "magma"
    assert image.get_clim() == (0, 5) and (image.norm.vmin, image.norm.vmax) == (0, 5)
    image.norm.vmax = 10
    assert image.get_clim() == (0, 10)
    image.set_clim(2)
    assert image.get_clim() == (2, 10)
    image.autoscale()
    assert image.get_clim() == (0, 5)
    assert image.to_rgba(0) == image.cmap(0.0)
    bar = ax.figure.colorbar(image)
    assert image.colorbar is bar
    mesh = ax.pcolormesh([[1, 2], [3, 4]])
    mesh.set_array([[5, 6], [7, 8]])
    assert mesh.get_clim() == (5, 8)
    points = ax.scatter([1, 2], [1, 2], c="red")
    assert points.get_array() is None
    plt.close("all")


def test_one_norm_is_the_same_for_all_that_have_it():
    """As in matplotlib, the first image gives the limits, and a change is one of all."""
    _, axs = plt.subplots(1, 2)
    norm = colors.Normalize()
    first, second = axs[0].imshow([[0, 1]], norm=norm), axs[1].imshow([[0, 9]], norm=norm)
    assert first.get_clim() == second.get_clim() == (0, 1)
    assert first.norm is norm
    norm.vmax = 4
    assert first.get_clim() == second.get_clim() == (0, 4)
    second.set_norm(colors.LogNorm(1, 9))
    norm.vmax = 5
    assert first.get_clim() == (0, 5) and second.get_clim() == (1, 9)
    plt.close("all")


def test_points_make_a_legend_of_their_numbers():
    real = pytest.importorskip("matplotlib")
    real.use("agg")
    import matplotlib.pyplot as theirs

    rng = np.random.default_rng(6)
    few, many_ = np.array([1, 2, 3, 2, 1]), rng.random(50) * 90
    for c, given in ((few, {}), (many_, {"num": 5}), (few, {"num": [1, 2.5]})):
        x = np.arange(len(c))
        ours, other = plt.subplots()[1].scatter(x, x, c=c, cmap="viridis"), theirs.subplots()[1].scatter(x, x, c=c)
        handles, words = ours.legend_elements(**given)
        found, names = other.legend_elements(**given)
        assert [float(w) for w in words] == [float(n.replace("$\\mathdefault{", "").replace("}$", "")) for n in names]
        for a, b in zip(handles, found, strict=True):
            np.testing.assert_allclose(a._waiting["color"][:3], b.get_color()[:3], atol=1 / 150)
    sized = plt.subplots()[1].scatter(x, x, s=few * 30)
    handles, words = sized.legend_elements("sizes", num=None, func=lambda s: s / 30, fmt="{x:.0f} кг")
    assert words == ["1 кг", "2 кг", "3 кг"]
    with pytest.raises(ValueError, match="no numbers"):
        sized.legend_elements()
    plt.close("all")
    theirs.close("all")
