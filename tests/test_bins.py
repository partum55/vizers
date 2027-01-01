"""Histograms, hexagons, stairs, events, shares and barbs, against NumPy and matplotlib."""

import io
import warnings

import matplotlib as mpl
import matplotlib.pyplot as mplt
import numpy as np
import pytest
from PIL import Image

import vizers.pyplot as plt
from vizers import colors

mpl.use("Agg")

RNG = np.random.default_rng(5)
DATA = RNG.normal(3, 2, 400)
GROUPS = [RNG.normal(0, 1, 120), RNG.normal(1, 2, 300), RNG.normal(-1, 0.5, 50)]


@pytest.fixture(autouse=True)
def _clean():
    yield
    plt.close("all")
    mplt.close("all")


def both(draw):
    """What the same call gives in vizers and in matplotlib."""
    return draw(plt.figure().add_subplot()), draw(mplt.figure().add_subplot())


@pytest.mark.parametrize("rule", ["auto", "fd", "doane", "scott", "stone", "rice", "sturges", "sqrt"])
@pytest.mark.parametrize("data", [DATA, RNG.integers(0, 9, 200), np.ones(5), np.array([1.0, 2.5])], ids="abcd")
def test_rules_for_bins_are_those_of_numpy(rule, data):
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        counts, edges = np.histogram(data, rule)
    ours = plt.hist(data, rule)
    np.testing.assert_allclose(np.asarray(ours[1]), edges)
    np.testing.assert_allclose(np.asarray(ours[0]), counts)


HISTOGRAMS = [
    {},
    {"density": True},
    {"stacked": True},
    {"stacked": True, "density": True},
    {"cumulative": True},
    {"cumulative": -1, "density": True},
    {"cumulative": True, "density": True, "stacked": True},
    {"histtype": "barstacked", "range": (-2, 3), "bins": 7},
    {"histtype": "step", "bins": [-3, 0, 1, 5]},
    {"weights": [np.abs(g) for g in GROUPS], "bins": 9},
]


@pytest.mark.parametrize("given", HISTOGRAMS, ids=range(len(HISTOGRAMS)))
def test_histograms_of_several(given):
    ours, theirs = both(lambda ax: ax.hist(GROUPS, **given))
    np.testing.assert_allclose(np.asarray(ours[0]), theirs[0])
    np.testing.assert_allclose(np.asarray(ours[1]), theirs[1])
    assert len(ours[2]) == 3


@pytest.mark.parametrize(
    "given",
    [{"bins": 12}, {"bins": [4, 9], "density": True}, {"range": [[0, 5], [-1, 1]]}, {"cmin": 2, "cmax": 9}, {"w": 1}],
    ids=str,
)
def test_counts_of_pairs(given):
    given = dict(given)
    if given.pop("w", None):
        given["weights"] = np.abs(DATA)
    x, y = DATA, DATA[::-1] * 0.3
    ours, theirs = both(lambda ax: ax.hist2d(x, y, **given))
    for a, b in zip(ours[:3], theirs[:3]):
        np.testing.assert_allclose(np.asarray(a), b)


@pytest.mark.parametrize(
    "given",
    [
        {"gridsize": 20},
        {"gridsize": (9, 4)},
        {"gridsize": 12, "extent": (0, 5, 0, 2)},
        {"gridsize": 15, "mincnt": 3},
        {"gridsize": 8, "C": DATA},
        {"gridsize": 8, "C": DATA, "reduce_C_function": np.max},
        {"gridsize": 8, "C": DATA, "reduce_C_function": np.median, "mincnt": 2},
        {"gridsize": 8, "C": DATA, "reduce_C_function": lambda v: np.ptp(v)},
        {"gridsize": 10, "bins": 5},
    ],
    ids=range(9),
)
def test_hexagons_are_those_of_matplotlib(given):
    given = {"mincnt": 1} | given
    x, y = DATA, DATA[::-1] * 0.3
    ours, theirs = both(lambda ax: ax.hexbin(x, y, **given))
    np.testing.assert_allclose(np.asarray(ours.get_offsets()), theirs.get_offsets(), atol=1e-7)
    np.testing.assert_allclose(np.asarray(ours.get_array()), theirs.get_array())


LOGS = 10 ** np.random.default_rng(1).normal(1, 0.6, (2, 900))


@pytest.mark.parametrize(
    "given",
    [
        {"xscale": "log", "yscale": "log"},
        {"xscale": "log", "gridsize": (12, 5), "extent": (0, 2, 1, 50), "mincnt": 2},
        {"yscale": "log", "C": LOGS[0], "reduce_C_function": np.max},
        {"yscale": "log", "C": LOGS[0], "reduce_C_function": np.std, "gridsize": 9},
    ],
    ids=["both", "ends", "greatest", "own"],
)
def test_hexagons_on_logarithmic_axes(given):
    """The same counts as in matplotlib, and hexagons that are even on the page."""
    ours, theirs = both(lambda ax: ax.hexbin(*LOGS, **{"mincnt": 1, "gridsize": 30} | given))
    np.testing.assert_allclose(np.asarray(ours.get_array()), theirs.get_array())
    places = np.array(theirs.get_offsets())
    for axis, name in enumerate(("xscale", "yscale")):
        if name in given:  # matplotlib has the powers there
            places[:, axis] = 10 ** places[:, axis]
    np.testing.assert_allclose(np.asarray(ours.get_offsets()), places, rtol=1e-6)
    assert ours.axes.get_xscale() == given.get("xscale", "linear")
    assert ours.axes.get_yscale() == given.get("yscale", "linear")


def test_hexagons_go_by_the_axes_that_there_are():
    a, b = plt.figure().subplots(1, 2)
    a.loglog()
    first, second = a.hexbin(*LOGS), b.hexbin(*LOGS, xscale="log", yscale="log")
    assert first.get_array().tolist() == second.get_array().tolist()
    with pytest.raises(ValueError, match="over zero"):
        plt.hexbin([0, 1], [1, 2], xscale="log")
    with pytest.raises(ValueError, match="'linear' or 'log'"):
        plt.hexbin([1, 2], [1, 2], yscale="symlog")


@pytest.mark.parametrize(
    "given", [{}, {"orientation": "horizontal"}, {"histtype": "step"}, {"bins": [1, 10, 100]}], ids="abcd"
)
def test_counts_on_a_logarithmic_axis(given):
    ours, theirs = both(lambda ax: (ax.hist(LOGS[0], log=True, **given), ax.get_xscale(), ax.get_yscale()))
    assert ours[1:] == theirs[1:]
    np.testing.assert_allclose(ours[0][0], theirs[0][0])
    np.testing.assert_allclose(ours[0][1], theirs[0][1])


@pytest.mark.parametrize("complementary", [False, True])
@pytest.mark.parametrize("orientation", ["vertical", "horizontal"])
@pytest.mark.parametrize("weights", [None, np.arange(1.0, 401)], ids=["plain", "weights"])
def test_shares(complementary, orientation, weights):
    ours, theirs = both(lambda ax: ax.ecdf(DATA, weights, complementary=complementary, orientation=orientation))
    for a, b in zip(ours.get_data(), theirs.get_data()):
        np.testing.assert_allclose(np.asarray(a), b, atol=1e-12)
    x, shares = plt.ecdf([2, 1, 2, 3], compress=True).get_data()
    assert (x.tolist(), shares.tolist()) == ([1, 1, 2, 3], [0, 0.25, 0.75, 1])


def pixels(fig):
    out = io.BytesIO()
    fig.savefig(out, dpi=72)
    return np.asarray(Image.open(out)).astype(int)


def test_points_have_the_colours_of_their_numbers():
    fig, ax = plt.subplots(figsize=((400 + 16) / 72, (100 + 16) / 72))
    ax.axis("off")
    values = [0, 1, 5, np.nan, 10]
    points = ax.scatter(range(5), [0] * 5, s=400, c=values, cmap="viridis", norm="log", vmin=0.5, vmax=10)
    ax.set_xlim(-0.5, 4.5)
    ax.set_ylim(-1, 1)
    norm = mpl.colors.LogNorm(0.5, 10)
    found = pixels(fig)[8 + 50, 8 + 40 :: 80][:5]
    assert found[0][3] == found[3][3] == 0  # zero has no logarithm, and NaN no colour
    for i in (1, 2, 4):
        np.testing.assert_allclose(found[i][:3], np.array(mpl.colormaps["viridis"](norm(values[i])))[:3] * 255, atol=1)
    points.set_array([1, 1, 1, 1, 1])
    with pytest.raises(ValueError, match="logarithmic"):
        points.set_clim(0, 1)
    points.set_norm(None)
    points.set_clim(0, 1)
    with pytest.raises(ValueError, match="no numbers"):
        fig.colorbar(ax.scatter([1], [1]))
    with pytest.raises(ValueError, match="not one number for each"):
        ax.scatter([1, 2, 3], [1, 2, 3], c=[1, 2])


def test_stairs_change_and_say_what_is_wrong():
    stairs = plt.stairs([1, 2, 3])
    stairs.set_data([4, 5], [0, 1, 7])
    values, edges, baseline = stairs.get_data()
    assert (values.tolist(), edges.tolist(), baseline) == ([4, 5], [0, 1, 7], 0)
    with pytest.raises(ValueError, match="one more edge"):
        plt.stairs([1, 2], [0, 1])


def test_barbs_have_the_marks_of_matplotlib():
    """The marks are counted in strokes: half barbs, barbs and flags of each speed."""
    from matplotlib.quiver import Barbs

    speeds = np.array([0, 2, 3, 7.4, 7.6, 12, 48, 52, 65, 104])
    flags, barbs, half, calm = Barbs._find_tails(None, speeds)
    for i, speed in enumerate(speeds):
        fig, ax = plt.subplots()
        ax.axis("off")
        ax.barbs([0], [0], [0], [-speed])
        out = io.BytesIO()
        fig.savefig(out, format="svg")
        paths = [p for p in out.getvalue().decode().split("<path")[1:]]
        strokes = sum(p.split('d="')[1].split('"')[0].count("M") for p in paths)
        assert strokes == (1 if calm[i] else 1 + flags[i] + barbs[i] + half[i]), speed


def test_what_goes_beyond_is_refused():
    for call in (
        lambda ax: ax.hist([1, 2], histtype="stars"),
        lambda ax: ax.hist([1, 2], weights=[1]),
        lambda ax: ax.hexbin([1, 2], [1, 2], gridsize=0),
        lambda ax: ax.eventplot([[1], [2]], lineoffsets=[1, 2, 3]),
        lambda ax: ax.grouped_bar([[1, 2], [1]]),
        lambda ax: ax.grouped_bar([[1, 2, 3]], positions=[0, 1, 5]),
        lambda ax: ax.ecdf([]),
        lambda ax: ax.spy(np.eye(3), interpolation="nearest"),
        lambda ax: ax.barbs([1], [1], [1], [1], sizes={"wings": 2}),
    ):
        with pytest.raises((ValueError, TypeError, NotImplementedError)):
            call(plt.figure().add_subplot())


def test_names_are_counted():
    counts, edges, bars = plt.hist(["a", "b", "a"])
    assert counts.tolist() == [2, 1] and len(bars) == 2 and len(edges) == 3


def test_maps_of_numbers_follow_the_style():
    assert colors.colormaps["azure"].N == 256
    fig, ax = plt.subplots(style="dark")
    fig.colorbar(ax.scatter([1, 2, 3], [1, 2, 3], c=[1, 2, 3]))
    assert pixels(fig).shape[2] == 4
