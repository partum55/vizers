"""Draws scales, dates, second axes and polar charts with vizers itself: `python docs/gallery_axes.py [directory]`. The data is
invented."""

import datetime as dt
import math
import pathlib
import sys

import vizers.pyplot as plt
from vizers import dates


def axes(plt, **look):
    """Six charts. The code is matplotlib's too, so that `plt` can also be matplotlib's."""
    fig = plt.figure(figsize=(15, 8.4), **look)
    sorting, warm, money, rose, wind, sizes = (
        fig.add_subplot(2, 3, i, projection="polar" if i in (4, 5) else None) for i in range(1, 7)
    )

    n = [10 ** (i / 12) for i in range(60)]
    sorting.loglog(n, [v * math.log2(v) * 2e-3 + 0.01 for v in n], label="злиттям")
    sorting.loglog(n, [v * v * 1e-4 + 0.01 for v in n], label="вставкою")
    sorting.set_title("Час сортування, мс")
    sorting.legend()

    days = [dt.date(2025, 10, 1) + dt.timedelta(i) for i in range(400)]
    warm.plot(days, [9 - 13 * math.cos((i - 110) / 58) + i % 7 for i in range(400)])
    warm.set_title("Температура у Львові, °C")
    warm.secondary_yaxis("right", functions=(lambda c: c * 1.8 + 32, lambda f: (f - 32) / 1.8)).set_ylabel("°F")

    months = [dt.date(2026, m, 1) for m in range(1, 9)]
    # matplotlib needs to be told how wide a month is, and where a legend is not over another one.
    ours = "style" in look
    width, left, right = ({}, {}, {}) if ours else ({"width": 20}, {"loc": "upper left"}, {"loc": "lower right"})
    money.bar(months, [31, 42, 38, 51, 64, 58, 71, 83], label="дохід", **width)
    clients = money.twinx()
    clients.plot(months, [820, 940, 1010, 1230, 1180, 1420, 1610, 1740], color="C1", label="клієнти")
    money.set_title("Дохід і клієнти")
    money.legend(**left)
    clients.legend(**right)

    turn = [i * math.tau / 400 for i in range(401)]
    rose.plot(turn, [1 + 0.8 * math.cos(5 * t) for t in turn])
    rose.set_title("Троянда")

    wind.set_theta_zero_location("N")
    wind.set_theta_direction(-1)
    wind.set_thetagrids(range(0, 360, 45), ["Пн", "ПнС", "С", "ПдС", "Пд", "ПдЗ", "З", "ПнЗ"])
    wind.bar([i * math.tau / 16 for i in range(16)], [3, 4, 5, 4, 3, 2, 2, 3, 5, 6, 8, 11, 14, 12, 8, 4], width=0.3)
    wind.set_title("Звідки дме вітер, % днів")

    sizes.bar(["вірус", "клітина", "мураха", "людина", "кит"], [1e-7, 1e-5, 3e-3, 1.8, 30])
    sizes.set_yscale("log")
    sizes.set_title("Розмір, м")
    return fig


if __name__ == "__main__":
    out = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else pathlib.Path(__file__).parent / "assets")
    out.mkdir(parents=True, exist_ok=True)
    dates.set_language("uk")
    for style in plt.style.available if len(sys.argv) > 1 else ["simple"]:
        axes(plt, style=style).savefig(out / f"axes-{style}.png", dpi=100, transparent=False)
