"""Draws the pictures of the README with vizers itself: `python docs/gallery.py [directory]`. The data is invented."""

import pathlib
import sys

import numers as nm

import vizers.pyplot as plt
from vizers.colors import CenteredNorm

SERIES = {
    "A": [12, 14, 13, 18, 22, 27, 31, 30, 38, 46, 53, 64],
    "B": [20, 22, 25, 24, 27, 29, 28, 33, 35, 34, 38, 41],
    "C": [30, 28, 29, 26, 27, 24, 22, 23, 20, 19, 18, 16],
}


def three_charts(style):
    """A line, a bar and a scatter chart."""
    rng = nm.random.default_rng(4)
    fig, (lines, bars, points) = plt.subplots(1, 3, figsize=(13, 3.3), style=style)
    for name, values in SERIES.items():
        lines.plot(range(1, 13), values, label=name)
    bars.bar(list("KLMNO"), [21, 29, 37, 52, 64])
    for name, middle in zip("ABC", [(20, 20), (42, 45), (64, 26)]):
        x, y = rng.normal(middle, 7, (26, 2)).T
        points.scatter(x, y, label=name)
    lines.legend()
    points.legend()
    return fig


def histogram(style):
    rng = nm.random.default_rng(1)
    fig, ax = plt.subplots(figsize=(6.4, 3.6), style=style)
    ax.hist(rng.normal(62, 9, 400), bins=16, label="Група 1", alpha=0.75)
    ax.hist(rng.normal(78, 7, 400), bins=16, label="Група 2", alpha=0.75)
    ax.set_title("Друга група здала краще")
    ax.set_xlabel("Бали за іспит")
    ax.set_ylabel("Студентів")
    ax.legend()
    return fig


def fields(style):
    """A matrix, a surface from above and a whirl."""
    rng = nm.random.default_rng(3)
    fig, (matrix, surface, whirl) = plt.subplots(1, 3, figsize=(13, 3.9), style=style)
    names = ["Вік", "Стаж", "Дохід", "Сон", "Спорт", "Кава"]
    people = rng.normal(size=(6, 60)) + nm.outer(nm.asarray([1, 1.2, 1, -0.7, 0, 0.5]), rng.normal(size=60))
    image = matrix.imshow(nm.corrcoef(people), norm=CenteredNorm(halfrange=1), values=True)
    matrix.set_xticks(range(6), names)
    matrix.set_yticks(range(6), names)
    matrix.set_title("Кореляції")
    fig.colorbar(image)

    x, y = nm.meshgrid(nm.linspace(-3, 3, 120), nm.linspace(-2.4, 2.4, 100))
    height = 3 * (1 - x) ** 2 * nm.exp(-(x**2) - (y + 1) ** 2)
    height -= (2 * x - 10 * x**3 - 10 * y**5) * nm.exp(-(x**2) - y**2)
    fig.colorbar(surface.contourf(x, y, height, levels=10), label="Висота, м")
    surface.set_title("Рельєф")

    x, y = nm.meshgrid(nm.linspace(-3, 3, 15), nm.linspace(-2, 2, 11))
    u, v = -y - 0.2 * x, x - 0.2 * y
    fig.colorbar(whirl.quiver(x, y, u, v, nm.hypot(u, v)), label="Швидкість, м/с")
    whirl.set_title("Вихор")
    return fig


if __name__ == "__main__":
    out = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else pathlib.Path(__file__).parent / "assets")
    out.mkdir(parents=True, exist_ok=True)
    for style in plt.style.available:
        # Transparent is the default; here the pictures bring their slide, to be seen on any page.
        three_charts(style).savefig(out / f"{style}.png", dpi=130, transparent=False)
    fields("simple").savefig(out / "fields.png", dpi=130, transparent=False)
    histogram("simple").savefig(out / "hist.png", dpi=130, transparent=False)
