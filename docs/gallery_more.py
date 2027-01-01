"""Draws the other kinds of charts with vizers itself: `python docs/gallery_more.py [directory]`. The data is invented."""

import math
import pathlib
import sys

import numers as nm

import vizers.pyplot as plt


def counts(style):
    """Counting, and rows of marks."""
    rng = nm.random.default_rng(7)
    fig, axes = plt.subplots(4, 3, figsize=(15, 15), style=style)
    hexes, grid, points, several, stacked, outline, stairs, events, shares, groups, where, wind = axes.flat
    x = rng.normal(0, 1, 4000)
    y = 0.6 * x + rng.normal(0, 0.8, 4000)

    fig.colorbar(hexes.hexbin(x, y, gridsize=24), ax=hexes, label="точок")
    fig.colorbar(grid.hist2d(x, y, bins=24, cmin=1)[3], ax=grid)
    some = rng.normal(0, 1, (3, 90))
    shown = points.scatter(some[0], some[1], c=some[0] + some[2], s=45 + 30 * nm.abs(some[2]))
    fig.colorbar(shown, ax=points, label="бал")
    three = [rng.normal(m, s, 400) for m, s in ((60, 9), (68, 7), (75, 10))]
    names = ["2024", "2025", "2026"]
    several.hist(three, bins=8, label=names)
    stacked.hist(three, bins=16, stacked=True, label=names)
    outline.hist(three[0], bins=24, histtype="stepfilled", alpha=0.35, color="C0")
    outline.hist(three[2], bins=24, histtype="step", color="C1", label="2026")
    stairs.stairs([3, 5, 4, 7, 9, 8, 6, 4], nm.arange(9) * 3, fill=True)
    events.eventplot([rng.uniform(0, 10, 40).tolist() for _ in range(6)], linelengths=0.7)
    for data, name in zip(three, names):
        shares.ecdf(data, label=name)
    groups.grouped_bar({"Львів": [34, 41, 52], "Київ": [48, 50, 61], "Одеса": [21, 30, 33]}, tick_labels=names)
    near = nm.abs(nm.arange(30).reshape(-1, 1) - nm.arange(30)) < 3
    where.spy(near | (rng.uniform(0, 1, (30, 30)) > 0.93))
    u, v = nm.meshgrid(nm.linspace(-30, 45, 7), nm.linspace(-20, 40, 5))
    wind.barbs(u, v)

    for ax in (several, stacked, shares, groups):
        ax.legend()
    kinds = ["hexbin", "hist2d", "scatter(c=...)", "hist", "hist(stacked=True)", "hist(histtype=...)", "stairs"]
    kinds += ["eventplot", "ecdf", "grouped_bar", "spy", "barbs"]
    for ax, kind in zip(axes.flat, kinds):
        ax.set_title(kind)
    return fig


def flows(style):
    """Streams, triangles between points, and spectra."""
    rng = nm.random.default_rng(4)
    fig, axes = plt.subplots(3, 3, figsize=(15, 12), style=style)
    plain, speedy, net, smooth, bands, mesh, over_time, power, alike = axes.flat
    x, y = nm.linspace(-3, 3, 60), nm.linspace(-3, 3, 50)
    gx, gy = nm.meshgrid(x, y)
    u, v = -1 - gx**2 + gy, 1 + gx - gy**2
    speed = nm.sqrt(u**2 + v**2)
    plain.streamplot(x, y, u, v)
    fig.colorbar(speedy.streamplot(x, y, u, v, color=speed, linewidth=1 + speed / 6, density=0.8).lines, label="м/с")

    px, py = rng.uniform(0, 10, 150), rng.uniform(0, 7, 150)
    pz = nm.sin(px / 2) * nm.cos(py / 2)
    net.triplot(px, py, "o-", markersize=4)
    smooth.tripcolor(px, py, pz, shading="gouraud")
    fig.colorbar(bands.tricontourf(px, py, pz))
    mesh.pcolormesh(nm.sin(gx[::7, ::9] * gy[::7, ::9]), shading="gouraud")

    t = nm.arange(0, 20, 1 / 256)
    sound = nm.sin(2 * math.pi * (10 + 2.5 * t) * t) + rng.normal(0, 0.4, len(t))
    over_time.specgram(sound, Fs=256)
    noise = rng.normal(0, 1, 2048)
    slow = nm.asarray([float(nm.mean(noise[max(i - 9, 0) : i + 1])) for i in range(2048)])
    power.psd(noise, label="шум")
    power.psd(slow, label="згладжений")
    power.legend()
    alike.xcorr(slow, noise, maxlags=25)
    kinds = ["streamplot", "streamplot(color=...)", "triplot", "tripcolor", "tricontourf", "pcolormesh(gouraud)"]
    for ax, kind in zip(axes.flat, [*kinds, "specgram", "psd", "xcorr"]):
        ax.set_title(kind)
    return fig


GALLERIES = {"counts": counts, "flows": flows}

if __name__ == "__main__":
    out = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else pathlib.Path(__file__).parent / "assets")
    out.mkdir(parents=True, exist_ok=True)
    for style in plt.style.available if len(sys.argv) > 1 else ["simple"]:
        for name, draw in GALLERIES.items():
            draw(style).savefig(out / f"{name}-{style}.png", dpi=100, transparent=False)
