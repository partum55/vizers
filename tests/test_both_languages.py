"""The same charts from Rust and from Python are the same files. `crates/vizers/examples/both.rs` is the Rust half."""

import datetime
import io
import math
import os
import pathlib
import shutil
import subprocess

import numpy as np
import pytest

import vizers.pyplot as plt
from vizers import axisartist, colors, patches, ticker
from vizers import dates as days
from vizers.animation import FuncAnimation, Transition
from vizers.axes_grid1 import make_axes_locatable
from vizers.axes_grid1.inset_locator import inset_axes
from vizers.axisartist import angle_helper, grid_finder
from vizers.collections import RegularPolyCollection
from vizers.projections import PolarAxes
from vizers.transforms import Affine2D

ROOT = pathlib.Path(__file__).parent.parent
CHARTS = {}


def chart(draw):
    CHARTS[draw.__name__.replace("_", " ")] = draw


def one(**options):
    return plt.subplots(**options)


def chance(n, seed):
    """Numbers that look like chance and are the same in every language."""
    return [((i * 12.0 + seed) * 7.0) % 31.0 / 31.0 for i in range(n)]


def spaced(start, end, n):
    return [start + (end - start) / (n - 1) * i for i in range(n)]


@chart
def scales():
    fig, ((a, b), (c, d)) = one(nrows=2, ncols=2)
    x = np.array(spaced(1, 1000, 40))
    a.loglog(x, x * x)
    b.plot(spaced(-500, 500, 40), x)
    b.set_xscale("symlog", linthresh=10)
    b.margins(y=0.1)
    c.bar(["a", "b", "c"], [0.02, 3, 400])
    c.set_yscale("log")
    d.plot(x, x)
    d.set_yscale("function", functions=(math.sqrt, lambda v: v * v))
    d.xaxis.set_major_locator(ticker.MultipleLocator(250))
    d.xaxis.set_minor_locator(ticker.AutoMinorLocator())
    d.xaxis.set_major_formatter(ticker.EngFormatter("Hz"))
    return fig


@chart
def dates():
    fig, (left, right) = one(ncols=2)
    left.plot(np.datetime64("2026-01-01") + np.arange(90), spaced(0, 1, 90))
    days.set_language("uk")
    try:
        right.bar([datetime.date(2026, m, 1) for m in range(1, 6)], [3, 5, 4, 6, 8])
    finally:
        days.set_language("en")
    right.xaxis.set_major_locator(days.MonthLocator())
    right.xaxis.set_major_formatter(days.DateFormatter("%b %y"))
    return fig


@chart
def second_axes():
    fig, (left, right) = one(ncols=2)
    left.bar([1, 2, 3], [4, 6, 5], label="сума")
    left.legend()
    twin = left.twinx()
    twin.plot([1, 2, 3], [100, 300, 200], label="штук")
    twin.set_ylabel("штук")
    twin.legend()
    right.plot([0, 10], [0, 30])
    right.secondary_yaxis("right", functions=(lambda c: c * 1.8 + 32, lambda f: (f - 32) / 1.8)).set_ylabel("°F")
    return fig


@chart
def around():
    fig, ax = one(subplot_kw={"projection": "polar"})
    ax.set_theta_zero_location("N")
    ax.set_theta_direction(-1)
    turn = np.array(spaced(0, 6, 30))
    ax.plot(turn, 1 + turn)
    ax.bar([0.5, 1.5, 2.5], [2, 4, 3])
    ax.set_rmax(8)
    return fig


@chart
def lines():
    fig, ax = one()
    ax.plot([1, 2, 3, 4], [12, 18, 27, 64], label="Дохід")
    ax.plot([1, 2, 3, 4], [20, 24, 29, 41], "s--", label="Витрати")
    ax.plot([1, 2, 3, 4], [5, 9, 7, 12], color="tab:green", ls=":", lw=3)
    ax.plot([1, 2, 3, 4], [50, 42, 31, 30], alpha=0.5)
    ax.set(title="Дохід обігнав витрати", xlabel="Квартал", ylabel="Тисяч гривень")
    ax.set_xticks([1, 2, 3, 4], ["I", "II", "III", "IV"])
    ax.legend()
    return fig


@chart
def points():
    fig, ax = one()
    x, y = np.array(chance(30, 1)), chance(30, 5)
    ax.scatter(x, y, s=20 + 100 * x, marker="s", label="a")
    ax.scatter([0.1, 0.5], [0.9, 0.5], c=["r", "C4"])
    ax.set_xlim(0, 1)
    ax.set_ylim(top=1.2)
    ax.invert_yaxis()
    ax.grid(True)
    ax.legend(loc="lower left")
    return fig


@chart
def shapes():
    fig, ax = one()
    ax.set_aspect("equal")
    ax.add_patch(patches.Rectangle((0, 0), 3, 1.5, angle=20, label="a"))
    ax.add_patch(patches.Circle((5, 1), 1, fc="gold", ec="k", lw=2))
    ax.add_patch(patches.Wedge((2, 4), 1.2, 30, 300, width=0.5, color="crimson", alpha=0.8))
    ax.add_patch(patches.Arc((6, 4), 2, 1, theta1=0, theta2=200, ec="crimson", lw=2, ls="--"))
    ax.add_patch(patches.Polygon([(6, 2), (9, 2.5), (8, 3)], alpha=0.5))
    ax.set_xbound(-1, 8)
    ax.legend()
    return fig


@chart
def outlines():
    fig, (left, right) = one(ncols=2)
    left.set(xlim=(0, 1), ylim=(0, 1))
    left.add_patch(patches.Annulus((0.25, 0.75), (0.2, 0.1), 0.05, 30))
    arrow = {"width": 0.05, "head_width": 0.15, "head_length": 0.1, "length_includes_head": True}
    left.add_patch(patches.FancyArrow(0.1, 0.2, 0.5, 0.2, color="gold", **arrow))
    way = {"connectionstyle": "arc3,rad=0.3", "shrinkA": 0, "shrinkB": 0, "mutation_scale": 20}
    left.add_patch(patches.FancyArrowPatch((0.1, 0.9), (0.9, 0.5), arrowstyle="-|>", color="crimson", **way))
    left.add_patch(patches.FancyBboxPatch((0.6, 0.7), 0.2, 0.1, "round4,pad=0.1", color="crimson", gid="box"))
    right.patch.set_visible(False)
    places = {"offsets": [(1, 1), (2, 3), (3, 2)], "offset_transform": right.transData}
    look = {"facecolor": "crimson", "edgecolor": "k", "linewidth": 1}
    right.add_collection(RegularPolyCollection(3, sizes=(400, 900), **look, **places))
    right.set(xlim=(0, 4), ylim=(0, 4))
    return fig


@chart
def markers():
    fig, ax = one()
    x = spaced(0, 10, 41)
    ax.set_prop_cycle(color=["#264653", "#e76f51"])
    ax.plot(x, [v * 0.5 % 3 for v in x], marker="o", markevery=5, mfc="white", mec="#264653", mew=1.5)
    ax.plot(x, [v * 0.25 % 3 for v in x], "s--", markevery=[0, 7, 30])
    ax.plot([0, 10], [0, 100])[0].remove()
    ax.set_axisbelow(False)
    ax.grid(True)
    return fig


@chart
def bars():
    fig, (left, right) = one(ncols=2)
    cities = ["Київ", "Львів", "Одеса"]
    left.bar(cities, [21, 29, 37], label="2025")
    left.bar(cities, [5, 4, 8], bottom=[21, 29, 37], label="2026")
    left.legend()
    right.barh(["a", "b", "c"], [3, 1, 2], height=0.8, edgecolor="k", linewidth=1)
    right.tick_params(axis="x", rotation=45)
    fig.suptitle("Міста")
    return fig


@chart
def histograms():
    fig, ax = one()
    data = np.array(chance(200, 3)) ** 2
    ax.hist(data, bins=12, label="усі", alpha=0.7)
    ax.hist(data, bins=5, range=(0.2, 0.8))
    return fig


@chart
def shared_axes():
    fig, axes = one(nrows=2, ncols=2, figsize=(8, 6), sharex="col", sharey=True)
    for i, ax in enumerate(axes.flat):
        ax.plot([0, i + 1], [0, 2 * i + 1])
    return fig


@chart
def places():
    fig = plt.figure()
    fig.add_subplot(2, 2, (1, 2)).plot([0, 1], [0, 1])
    fig.add_subplot(223).plot([0, 1], [1, 0])
    ax = fig.add_subplot(2, 2, 4)
    ax.axis("off")
    ax.set_title("Порожньо")
    return fig


@chart
def groups():
    fig, (boxes, violins, halves) = one(ncols=3, figsize=(12, 4))
    data = [chance(40, i) for i in range(3)]
    boxes.boxplot(data, tick_labels=["a", "b", "c"], notch=True, showmeans=True)
    violins.violinplot(data)
    violins.set_xticklabels(["x", "y", "z"])
    halves.violinplot(data, positions=[2, 4, 6], orientation="horizontal", side="high")
    return fig


@chart
def bands():
    fig, axes = one(nrows=2, ncols=2)
    x = np.array(spaced(0, 6, 13))
    y = np.array([math.sin(v) for v in x])
    (band, stack), (errors, steps) = axes
    band.plot(x, y)
    band.fill_between(x, y + 0.3, y - 0.3)
    band.fill_between(x, y - 1, -2, color="grey")
    stack.stackplot(x, chance(13, 1), chance(13, 2), baseline="sym")
    errors.errorbar(x, y, yerr=[[0.2], [0.4]], capsize=3, fmt="o")
    steps.step(x, y, where="post")
    steps.stem(x, y, bottom=-1)
    return fig


@chart
def pie():
    fig, ax = one()
    names = ["Chrome", "Safari", "Edge", "Opera"]
    ax.pie([38, 27, 19, 3], labels=names, autopct="%.0f%%", wedgeprops={"width": 0.5})
    return fig


@chart
def matrix():
    fig, (heat, mesh, own) = one(ncols=3, figsize=(13, 4))
    m = np.array([[(r * 5 + c * 3) % 11 - 5 for c in range(6)] for r in range(5)], float)
    fig.colorbar(heat.imshow(m, norm=colors.CenteredNorm(0), values=True), label="Відхилення")
    edges = np.arange(7) ** 2
    mesh.pcolormesh(edges, edges[:6], m, cmap="magma_r", norm=colors.PowerNorm(0.5, vmin=-5))
    cmap = colors.LinearSegmentedColormap.from_list("own", [(0, "w"), (0.2, "red"), (1, "k")], 64)
    fig.colorbar(own.imshow(m, cmap=cmap))
    return fig


@chart
def fields():
    fig, (contour, filled, arrows) = one(ncols=3, figsize=(13, 4))
    x, y = np.array(spaced(-2, 2, 30)), np.array(spaced(-1, 1, 20))
    z = x[None, :] * x[None, :] - y[:, None] * y[:, None]
    contour.clabel(contour.contour(x, y, z, levels=[-0.5, 0.5, 1.5, 2.5]))
    fig.colorbar(filled.contourf(x, y, z))
    at = np.array(spaced(-1, 1, 5))
    arrows.quiver(at, at, np.repeat(-at[:, None], 5, 1), np.repeat(at[None, :], 5, 0), color="C2")
    return fig


@chart
def space():
    fig, ax = one(subplot_kw={"projection": "3d"})
    t = spaced(0, 4 * math.pi, 60)
    x, y = [math.cos(v) for v in t], [math.sin(v) for v in t]
    ax.plot(x, y, t, label="шлях")
    ax.scatter(x[:10], y[:10], 0, label="тінь")
    ax.bar3d(0, 0, 0, 0.5, 0.5, 6)
    ax.view_init(20, 45)
    ax.set_box_aspect((1, 1, 1))
    ax.set(zlabel="час", zlim=(0, 13))
    ax.legend()
    return fig


@chart
def surfaces():
    fig = plt.figure()
    at = spaced(-2, 2, 21)
    z = [[math.sin(x * y) for x in at] for y in at]
    ax = fig.add_subplot(1, 2, 1, projection="3d")
    ax.plot_surface(at, at, z, cmap="viridis")
    ax.set_proj_type("ortho")
    ax = fig.add_subplot(1, 2, 2, projection="3d")
    ax.plot_wireframe(at, at, z, rcount=10, ccount=5)
    ax.set_aspect("equal")
    return fig


@chart
def maps_and_curves():
    fig = plt.figure()
    ax = fig.add_subplot(1, 2, 1, projection="mollweide")
    ax.plot(spaced(-2, 2, 5), [0.2, 0.9, 0, -0.9, 0.4], label="шлях")
    grid = axisartist.GridHelperCurveLinear(
        Affine2D().scale(math.pi / 180, 1) + PolarAxes.PolarTransform(),
        extreme_finder=angle_helper.ExtremeFinderCycle(20, 20, lat_minmax=(0, math.inf)),
        grid_locator1=angle_helper.LocatorDMS(12),
        tick_formatter1=angle_helper.FormatterDMS(),
        grid_locator2=grid_finder.MaxNLocator(5),
    )
    ax = fig.add_subplot(1, 2, 2, axes_class=axisartist.Axes, grid_helper=grid, aspect=1, xlim=(-5, 12), ylim=(-5, 10))
    ax.axis["r = 6"] = axis = ax.new_floating_axis(1, 6)
    axis.label.set_text("r = 6")
    return fig


@chart
def charts_beside_charts():
    fig, ax = one()
    x, y = chance(30, 1), chance(30, 2)
    ax.scatter(x, y)
    ax.set_aspect(1)
    divider = make_axes_locatable(ax)
    divider.append_axes("top", 0.6, pad=0.1).hist(x)
    divider.append_axes("right", 0.6, pad=0.1).plot(y, x)
    inset_axes(ax, width="30%", height=0.5)
    return fig


@pytest.fixture(scope="module")
def rust(tmp_path_factory):
    """The files that Rust wrote."""
    cargo = shutil.which("cargo")
    if cargo is None and "CI" not in os.environ:
        pytest.skip("there is no Rust here")
    out = tmp_path_factory.mktemp("rust")
    command = [cargo, "run", "-q", "-p", "vizers", "--example", "both", "--", str(out)]
    subprocess.run(command, cwd=ROOT, check=True)
    yield out
    plt.close("all")


def test_both_have_the_same_charts(rust):
    assert {p.stem for p in rust.glob("*.svg")} == set(CHARTS)


@pytest.mark.parametrize("name", CHARTS)
def test_a_chart_is_the_same_from_both(rust, name):
    fig = CHARTS[name]()
    ours = io.BytesIO()
    fig.savefig(ours, format="svg")
    assert ours.getvalue() == (rust / f"{name}.svg").read_bytes(), "the shapes differ"
    for style in plt.style.available:
        ours = io.BytesIO()
        fig.savefig(ours, style=style, dpi=60, transparent=False)
        assert ours.getvalue() == (rust / f"{name}-{style}.png").read_bytes(), f"the pictures in {style} differ"


@pytest.mark.parametrize("kind", ["gif", "mp4"])
def test_a_transition_is_the_same_from_both(rust, kind, tmp_path):
    fig, ax = one(dpi=40)
    bars = ax.bar(["a", "b", "c"], [1, 2, 3])
    path = tmp_path / f"ours.{kind}"
    Transition(fig, lambda: bars.set_heights([3, 1, 2]), seconds=0.4, hold=0.2, easing="linear").save(path)
    assert path.read_bytes() == (rust / f"transition.{kind}").read_bytes()


def test_an_animation_is_the_same_from_both(rust, tmp_path):
    fig, ax = one(dpi=40, subplot_kw={"projection": "3d"})
    ax.plot([0, 1, 2], [0, 1, 0], [0, 1, 2])
    path = tmp_path / "ours.png"
    FuncAnimation(fig, lambda i: ax.view_init(azim=20 * i), 5, interval=100).save(path)
    assert path.read_bytes() == (rust / "turn.png").read_bytes()
