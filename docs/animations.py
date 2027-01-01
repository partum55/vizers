"""Makes the animations of the docs with vizers itself: `python docs/animations.py [directory]`. The data is invented.

Each is written as a transparent GIF and as an MP4, and the size and the time that it took are printed.
"""

import pathlib
import sys
import time

import numers as nm

import vizers.pyplot as plt
from vizers.animation import FuncAnimation, Transition


def growth():
    """Bars that go from year to year."""
    fig, ax = plt.subplots()
    bars = ax.bar(["Київ", "Львів", "Одеса", "Дніпро", "Харків"], [21, 29, 37, 30, 24])
    ax.set_title("Продажі, 2024")

    def year(number, sales):
        def change():
            bars.set_heights(sales)
            ax.set_title(f"Продажі, {number}")

        return change

    return Transition(fig, year(2025, [34, 41, 33, 44, 28]), year(2026, [64, 52, 45, 48, 39]))


def race():
    """Lines that are drawn month by month, with their values at the end."""
    series = {
        "A": [12, 14, 13, 18, 22, 27, 31, 30, 38, 46, 53, 64],
        "B": [20, 22, 25, 24, 27, 29, 28, 33, 35, 34, 38, 41],
        "C": [30, 28, 29, 26, 27, 24, 22, 23, 20, 19, 18, 16],
    }
    months = nm.arange(1, 13)
    fine = nm.linspace(1, 12, 76)
    fig, ax = plt.subplots(style="dark")
    lines = [ax.plot([], [], label=name)[0] for name in series]
    ax.set_title("A обігнав решту за пів року")
    ax.set_xlabel("Місяць")
    ax.legend()

    def draw(i):
        for line, values in zip(lines, series.values()):
            line.set_data(fine[: i + 1], nm.interp(fine[: i + 1], months, values))

    return FuncAnimation(fig, draw, len(fine), interval=40, repeat_delay=1500)


def groups():
    """Points that gather in three groups."""
    rng = nm.random.default_rng(4)
    fig, ax = plt.subplots()
    sets = []
    for name, middle in zip("ABC", [(20, 20), (42, 45), (64, 26)]):
        points = ax.scatter(*rng.uniform(5, 75, (2, 40)), label=name)
        sets.append((points, rng.normal(middle, 5, (40, 2))))
    ax.set_title("Три групи клієнтів")
    ax.legend()

    def gather():
        for points, places in sets:
            points.set_offsets(places)

    return Transition(fig, gather, seconds=1.2, hold=1.5)


if __name__ == "__main__":
    out = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else pathlib.Path(__file__).parent / "assets")
    out.mkdir(parents=True, exist_ok=True)
    for make in (growth, race, groups):
        for kind in ("gif", "mp4", "png"):
            path = out / f"{make.__name__}.{kind}"
            animation = make()
            start = time.perf_counter()
            animation.save(path)
            print(f"{path.name:12} {path.stat().st_size / 1000:7.0f} KB {time.perf_counter() - start:6.2f} s")
