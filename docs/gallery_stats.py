"""Draws statistical charts with vizers itself: `python docs/gallery_stats.py [directory]`. The data is invented."""

import pathlib
import sys

import numers as nm

import vizers.pyplot as plt


def statistics(style):
    """One of each kind."""
    rng = nm.random.default_rng(3)
    fig, axes = plt.subplots(3, 3, figsize=(15, 11), style=style)
    boxes, violins, errors, band, layers, pie, across, steps, stems = axes.flat
    groups = [rng.normal(middle, spread, 80) for middle, spread in ((52, 9), (61, 7), (58, 12), (73, 6))]
    names = ["КН", "ШІ", "Право", "Бізнес"]
    x = nm.arange(12)

    boxes.boxplot(groups, tick_labels=names)
    violins.violinplot(groups, tick_labels=names)
    for i, name in enumerate("AB"):
        y = 20 + 12 * i + x * (1 + i) + 2 * nm.sin(x + i)
        errors.errorbar(x, y, yerr=2 + 0.2 * x, fmt=("o-", "s-")[i], capsize=3, label=name)
        band.plot(x, y, label=name)
        band.fill_between(x, y - 3 - 0.3 * x, y + 3 + 0.3 * x)
    years = [3 + nm.abs(rng.normal(0.6, 0.5, 12)).cumsum() for _ in range(4)]
    layers.stackplot(x + 2015, years, labels=["Сонце", "Вітер", "Вода", "Газ"])
    browsers = ["Chrome", "Safari", "Edge", "Firefox", "Opera", "Інші"]
    pie.pie([38, 27, 19, 11, 3, 2], labels=browsers, autopct="%.0f%%", wedgeprops={"width": 0.6})
    across.barh(["Соціологія", "Право", "Комп'ютерні науки", "Штучний інтелект"], [34, 61, 96, 120])
    for i, name in enumerate("AB"):
        steps.step(x, 20 + 14 * i + rng.normal(0.4, 3, 12).cumsum().round(), where="post", label=name)
    stems.stem(nm.arange(20), nm.exp(-nm.arange(20) / 8) * nm.cos(nm.arange(20) * 0.7))

    for ax in (errors, band, layers, steps):
        ax.legend()
    kinds = ["boxplot", "violinplot", "errorbar", "fill_between", "stackplot", "pie", "barh", "step", "stem"]
    for ax, kind in zip(axes.flat, kinds):
        ax.set_title(kind)
    return fig


if __name__ == "__main__":
    out = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else pathlib.Path(__file__).parent / "assets")
    out.mkdir(parents=True, exist_ok=True)
    for style in plt.style.available if len(sys.argv) > 1 else ["simple"]:
        statistics(style).savefig(out / f"stats-{style}.png", dpi=100, transparent=False)
