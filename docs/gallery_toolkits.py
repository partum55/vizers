"""Draws maps, axes along lines of their own and charts beside charts with vizers itself:
`python docs/gallery_toolkits.py [directory]`. The data is invented."""

import math
import pathlib
import sys

import numpy as np

import vizers.pyplot as plt
from vizers.axes_grid1 import make_axes_locatable
from vizers.axisartist import AxesZero, HostAxes, angle_helper, floating_axes, grid_finder
from vizers.projections import PolarAxes
from vizers.transforms import Affine2D


def degrees():
    """Angles in degrees and distances from the middle."""
    return Affine2D().scale(math.pi / 180, 1) + PolarAxes.PolarTransform()


def toolkits(**look):
    """Six charts."""
    fig = plt.figure(figsize=(15, 8.8), **look)
    chance = np.random.default_rng(4)

    flight = fig.add_subplot(2, 3, 1, projection="mollweide")
    cities = {"Львів": (24.0, 49.8), "Токіо": (139.7, 35.7), "Лима": (-77.0, -12.0)}
    places = np.radians([cities[name] for name in ("Лима", "Львів", "Токіо")])
    flight.plot(*places.T, "o-")
    flight.set_title("Мапа Мольвейде")

    host = fig.add_subplot(2, 3, 2, axes_class=HostAxes)
    warm, rain = host.twinx(), host.twinx()
    rain.axis["right"] = rain.new_fixed_axis("right", offset=(50, 0))
    day = np.arange(24)
    for ax, side, values, name in (
        (host, "left", 60 + 20 * np.cos(day / 24 * math.tau), "вологість, %"),
        (warm, "right", 12 - 6 * np.cos((day - 2) / 24 * math.tau), "тепло, °C"),
        (rain, "right", 1000 + 6 * np.sin(day / 9), "тиск, гПа"),
    ):
        line = ax.plot(day, values, label=name)[0]
        for part in (ax.axis[side].line, ax.axis[side].major_ticks, ax.axis[side].major_ticklabels):
            part.set_color(line.get_color())
    host.legend()
    host.set_title("Три шкали")

    grid = floating_axes.GridHelperCurveLinear(
        degrees(), extremes=(0, 120, 2, 10), grid_locator1=angle_helper.LocatorD(5),
        tick_formatter1=angle_helper.FormatterDMS(), grid_locator2=grid_finder.MaxNLocator(4),
    )  # fmt: skip
    radar = fig.add_subplot(2, 3, 3, axes_class=floating_axes.FloatingAxes, grid_helper=grid)
    radar.axis["bottom"].set_visible(False)
    radar.axis["top"].set_axis_direction("bottom")
    radar.axis["top"].toggle(ticklabels=True)
    radar.axis["left"].set_axis_direction("bottom")
    radar.get_aux_axes(degrees()).scatter(120 * chance.random(40), 2 + 8 * np.sqrt(chance.random(40)))
    radar.set_title("Сектор радара")

    cross = fig.add_subplot(2, 3, 4, axes_class=AxesZero)
    for name in ("left", "right", "bottom", "top"):
        cross.axis[name].set_visible(False)
    for name in ("xzero", "yzero"):
        cross.axis[name].set_visible(True)
        cross.axis[name].set_axisline_style("-|>")
    x = np.linspace(-3.2, 3.2, 200)
    cross.plot(x, np.sin(x) * np.exp(x / 4))
    cross.grid(False)
    cross.set_title("Осі через нуль")

    both = fig.add_subplot(2, 3, 5)
    x, y = chance.normal(size=(2, 400))
    both.scatter(x, y, alpha=0.5)
    both.set_aspect(1)
    beside = make_axes_locatable(both)
    top, right = (
        beside.append_axes("top", 0.6, pad=0.1, sharex=both),
        beside.append_axes("right", 0.6, pad=0.1, sharey=both),
    )
    top.hist(x, bins=20)
    right.hist(y, bins=20, orientation="horizontal")
    for ax in (top, right):
        ax.axis("off")
    both.set_xlabel("зріст"), both.set_ylabel("вага")
    top.set_title("Розподіли поруч")

    globe = fig.add_subplot(
        2, 3, 6, projection="lambert", center_longitude=math.radians(24), center_latitude=math.radians(50)
    )
    for name, (lon, lat) in cities.items():
        if name != "Лима":
            globe.plot([math.radians(lon)], [math.radians(lat)], "o", label=name)
    globe.legend()
    globe.set_title("Земля над Львовом")
    return fig


if __name__ == "__main__":
    out = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else pathlib.Path(__file__).parent / "assets")
    out.mkdir(parents=True, exist_ok=True)
    for style in plt.style.available if len(sys.argv) > 1 else ["simple"]:
        toolkits(style=style).savefig(out / f"toolkits-{style}.png", dpi=100, transparent=False)
