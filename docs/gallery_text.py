"""Draws the picture of words, formulas and marks for the README: `python docs/gallery_text.py [folder]`.

`four_charts` is ordinary code for matplotlib too. Pass `--compare` to draw it with both.
"""

import math
import pathlib
import random
import sys

import vizers.pyplot as plt


def four_charts(plt, **figure):
    fig, axs = plt.subplots(2, 2, figsize=(13, 8.4), **figure)
    growth, stock, bell, cities = axs.flat

    weeks = list(range(1, 13))
    sales = [12, 13, 12.5, 14, 13.6, 19, 24, 26.5, 25.8, 27.4, 28, 28.6]
    growth.axvspan(5, 7, color="C1", alpha=0.15)
    growth.axhline(20, linestyle="--", color="gray")
    growth.text(1, 20.5, "План: 20 тис.", va="bottom")
    growth.plot(weeks, sales, marker="o", markevery=[5, 7])
    growth.annotate(
        "Запустили рекламу",
        xy=(6, 19),
        xytext=(1.6, 25),
        arrowprops={"arrowstyle": "->", "connectionstyle": "arc3,rad=-0.25"},
    )
    growth.annotate(
        "+95 % за три тижні",
        xy=(8, 26.5),
        xytext=(8.2, 17),
        weight="bold",
        bbox={"boxstyle": "round,pad=0.5", "facecolor": "white", "edgecolor": "C0"},
        arrowprops={"arrowstyle": "-|>"},
    )
    growth.set_ylim(0, 31)
    growth.set_title("Продажі за тиждень, тис. грн")

    shops = ["Київ", "Львів", "Одеса", "Дніпро"]
    ours, theirs = [42, 35, 28, 19], [18, 22, 9, 14]
    low = stock.bar(shops, ours, width=0.6, label="Своє")
    high = stock.bar(shops, theirs, width=0.6, bottom=ours, hatch="//", label="Під замовлення")
    stock.bar_label(low, label_type="center")
    stock.bar_label(high, label_type="center")
    stock.bar_label(high, [f"{a + b} шт" for a, b in zip(ours, theirs)], weight="bold")
    stock.legend()
    stock.set_title("Товари на складах")

    x = [i / 50 - 3.5 for i in range(351)]
    y = [math.exp(-v * v / 2) / math.sqrt(2 * math.pi) for v in x]
    bell.plot(x, y)
    bell.fill_between(x, y, where=[abs(v) <= 1 for v in x], alpha=0.3)
    bell.vlines([-1, 1], 0, y[x.index(1.0)], linestyles="dotted")
    bell.text(0, 0.16, r"$\int_{-\sigma}^{\sigma} f(x)\,dx \approx 0.68$", ha="center", fontsize=12)
    bell.text(
        0.98,
        0.9,
        r"$f(x) = \frac{1}{\sigma\sqrt{2\pi}}\, e^{-x^2 / 2\sigma^2}$",
        transform=bell.transAxes,
        ha="right",
        fontsize=16,
    )
    bell.set_xticks([-2, -1, 0, 1, 2], [r"$-2\sigma$", r"$-\sigma$", "0", r"$\sigma$", r"$2\sigma$"])
    bell.set_title(r"Нормальний розподіл з $\mu = 0$")

    names = [
        "Львів",
        "Київ",
        "Одеса",
        "Харків",
        "Дніпро",
        "Луцьк",
        "Рівне",
        "Ужгород",
        "Чернівці",
        "Полтава",
        "Суми",
        "Херсон",
    ]
    chance = random.Random(4)
    places = [(chance.uniform(0, 10), chance.uniform(0, 10)) for _ in names]
    cities.scatter([p[0] for p in places], [p[1] for p in places], s=60)
    for name, place in zip(names, places):
        cities.annotate(name, place)
    cities.set_xlabel("Ціна, $")
    cities.set_ylabel(r"Оцінка $\bar{x}_i$")
    cities.set_title("Підписи самі стають поруч")
    return fig


if __name__ == "__main__":
    folder = [a for a in sys.argv[1:] if not a.startswith("-")]
    out = pathlib.Path(folder[0] if folder else pathlib.Path(__file__).parent / "assets")
    out.mkdir(parents=True, exist_ok=True)
    styles = plt.style.available if "--all" in sys.argv else ["simple"]
    for style in styles:
        four_charts(plt, style=style).savefig(out / f"text-{style}.png", dpi=110, transparent=False)
    if "--compare" in sys.argv:
        import matplotlib

        matplotlib.use("Agg")
        import matplotlib.pyplot

        matplotlib.rcdefaults()
        fig = four_charts(matplotlib.pyplot)
        fig.tight_layout()
        fig.savefig(out / "text-matplotlib.png", dpi=110)
