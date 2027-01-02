"""Colours by all their names, colour maps of one's own, and cycles, against matplotlib."""

import matplotlib as mpl
import matplotlib.colors as mcolors
import numpy as np
import pytest

import vizers
import vizers.pyplot as plt
from vizers import colorizer, colors

PARTS = {
    "red": [(0.0, 0.0, 0.0), (0.5, 1.0, 0.8), (1.0, 1.0, 1.0)],
    "green": [(0.0, 0.0, 0.0), (0.25, 0.3, 0.3), (1.0, 0.0, 0.0)],
    "blue": [(0.0, 0.0, 1.0), (0.5, 0.2, 0.1), (1.0, 0.0, 0.0)],
}
X = np.linspace(-0.2, 1.2, 57)


@pytest.fixture(autouse=True)
def _clean():
    yield
    plt.close("all")


def same(a, b, near=0.5 / 255 + 1e-6):
    """Colours are whole numbers of 255 in vizers."""
    np.testing.assert_allclose(np.asarray(a), np.asarray(b), atol=near)


def test_colours_of_the_xkcd_survey():
    assert len(colors.XKCD_COLORS) == len(mcolors.XKCD_COLORS)
    for name in ("xkcd:cloudy blue", "xkcd:sea green", "xkcd:Poo Brown"):
        same(colors.to_rgba(name), mcolors.to_rgba(name))


def test_a_colour_with_how_opaque_it_is():
    same(colors.to_rgba(("green", 0.3)), mcolors.to_rgba(("green", 0.3)))
    same(colors.to_rgba(("#ff000080", 0.3)), mcolors.to_rgba(("#ff000080", 0.3)))
    with pytest.raises(ValueError):
        colors.to_rgba(("green", 3))
    _, ax = plt.subplots()
    bars = ax.bar([1, 2], [1, 2], facecolor=("red", 0.25), edgecolor=("blue", 0.5))
    same(bars[0].get_facecolor(), (1, 0, 0, 0.25))


def test_cycles_by_name():
    assert set(mpl.color_sequences) <= set(vizers.color_sequences)
    for name in mpl.color_sequences:
        same([colors.to_rgb(c) for c in vizers.color_sequences[name]], mpl.color_sequences[name])
    vizers.color_sequences.register("mine", ["red", (0, 0, 1)])
    try:
        assert len(vizers.color_sequences["mine"]) == 2
        with pytest.raises(ValueError):
            vizers.color_sequences.register("tab10", ["red"])
    finally:
        vizers.color_sequences.unregister("mine")
    assert "mine" not in vizers.color_sequences


def test_a_map_of_parts():
    ours, theirs = (c.LinearSegmentedColormap("parts", PARTS, N=64) for c in (colors, mcolors))
    same(ours(X), theirs(X))
    ours, theirs = (c.LinearSegmentedColormap("g", PARTS, gamma=2.0) for c in (colors, mcolors))
    same(ours(X), theirs(X))


def test_a_map_of_colours():
    for given in (["red", "lime", "blue"], [(0, "red"), (0.2, "white"), (1, ("blue", 0.2))]):
        ours, theirs = (c.LinearSegmentedColormap.from_list("own", given, N=33) for c in (colors, mcolors))
        same(ours(X), theirs(X))


def test_what_is_below_above_and_missing():
    ours, theirs = (c.ListedColormap(["red", "lime", "blue"]) for c in (colors, mcolors))
    for cmap in (ours, theirs):
        cmap.set_under("black")
        cmap.set_over("white")
        cmap.set_bad("0.5", 0.5)
    values = np.ma.masked_invalid([-1, 0.1, 0.5, np.nan, 0.9, 2])
    same(ours(values), theirs(values))
    same(ours(values, bytes=True), theirs(values, bytes=True), 1)
    same(ours([0, 1, 2]), theirs([0, 1, 2]))  # whole numbers are places in the list


def test_maps_are_known_by_their_names():
    vizers.colormaps.register(colors.LinearSegmentedColormap("parts", PARTS))
    try:
        assert plt.get_cmap("parts") == vizers.colormaps["parts"]
        _, ax = plt.subplots()
        assert ax.imshow([[1, 2]], cmap="parts").get_cmap().name == "parts"
        with pytest.raises(ValueError):
            vizers.colormaps.register(colors.LinearSegmentedColormap("viridis", PARTS))
    finally:
        vizers.colormaps.unregister("parts")
    with pytest.raises((KeyError, ValueError)):
        vizers.colormaps["parts"]


def test_a_map_of_the_settings_counts_for_the_next_chart():
    fig, (a, b) = plt.subplots(1, 2)
    with vizers.rc_context({"image.cmap": "magma"}):
        first = a.imshow([[1, 2]])
    assert (first.get_cmap().name, b.imshow([[1, 2]]).get_cmap().name) == (
        "magma",
        fig.axes[1].images[0].get_cmap().name,
    )


def test_pictures_that_share_their_colours():
    _, axes = plt.subplots(1, 2)
    shared = colorizer.Colorizer(norm=colors.Normalize(0, 5), cmap="plasma")
    images = [ax.imshow(np.arange(4).reshape(2, 2) * k, colorizer=shared) for k, ax in enumerate(axes, 1)]
    assert {i.get_clim() for i in images} == {(0, 5)}
    shared.cmap = "viridis"
    shared.set_clim(1, 3)
    assert {i.get_clim() for i in images} == {(1, 3)}
    assert {i.get_cmap().name for i in images} == {"viridis"}


def test_one_violin_is_changed():
    _, ax = plt.subplots()
    parts = ax.violinplot([[1, 2, 3], [2, 3, 5]], facecolor=[("yellow", 0.3), ("blue", 0.3)])
    body = parts["bodies"][1]
    same(body.get_facecolor(), (0, 0, 1, 0.3))
    body.set_alpha(1)
    body.set_edgecolor("black")
    body.set_linewidth(1)
    same(body.get_facecolor(), (0, 0, 1, 1))
    assert parts.get_zorder() < ax.vlines([1], 1, 2).get_zorder()
