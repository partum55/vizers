"""Draws the page of charts in the README: `python docs/gallery_page.py`. With a folder or a file it writes there: `... page.pdf`."""

import pathlib
import random
import sys
from itertools import accumulate

import vizers.pyplot as plt

ASSETS = pathlib.Path(__file__).parent / "assets"


def walk(chance, start, slope, n=90):
    """A line that goes up, more or less."""
    return [start + slope * i + step for i, step in enumerate(accumulate(chance.gauss(0, 1.7) for _ in range(n)))]


def page():
    chance = random.Random(7)
    fig, ax = plt.subplot_mosaic("AAB;CDB", width_ratios=[1, 1, 1.3], height_ratios=[1.35, 1], figsize=(11, 6.2))
    days = list(range(1, 91))
    site, app = walk(chance, 40, 0.5), walk(chance, 46, 0.2)

    sales = ax["A"]
    sales.plot(days, site, label="Сайт")
    sales.plot(days, app, label="Застосунок")
    sales.set(title="Продажі за 90 днів", xlabel="День")
    sales.legend()
    near = sales.inset_axes([0.04, 0.58, 0.36, 0.38])
    near.plot(days[-15:], site[-15:])
    near.plot(days[-15:], app[-15:])
    near.set(xticks=[], yticks=[])
    sales.indicate_inset_zoom(near)

    rows = [list(accumulate(chance.gauss(0, 1) for _ in range(8))) for _ in range(12)]
    shops = ax["B"].imshow(rows, aspect="auto")
    ax["B"].set(title="Відхилення від плану", xlabel="Тиждень", ylabel="Магазин")
    fig.colorbar(shops, ax=ax["B"], label="тис. грн")

    ax["C"].bar(["Київ", "Львів", "Одеса"], [64, 52, 45])
    ax["C"].set_title("За містами")
    ax["D"].scatter([chance.gauss(50, 12) for _ in range(60)], [chance.gauss(30, 7) for _ in range(60)])
    ax["D"].set(title="Чеки", xlabel="Сума, грн", ylabel="Товарів")
    fig.suptitle("Весна на одній сторінці")
    return fig


if __name__ == "__main__":
    out = pathlib.Path(sys.argv[1]) if sys.argv[1:] else ASSETS
    page().savefig(out / "page.png" if out.is_dir() else out, dpi=150, facecolor="white")
