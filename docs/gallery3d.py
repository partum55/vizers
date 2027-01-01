"""Draws the pictures of charts in space with vizers itself: `python docs/gallery3d.py [directory]`. The data is invented."""

import pathlib
import sys

import numers as nm

import vizers.pyplot as plt


def space(rows, columns, size, style):
    fig, axes = plt.subplots(rows, columns, figsize=size, style=style, subplot_kw={"projection": "3d"})
    return fig, list(getattr(axes, "flat", [axes]))


def grid(n, reach):
    at = nm.linspace(-reach, reach, n)
    return nm.meshgrid(at, at)


def kinds(style):
    """Every kind of chart in space."""
    fig, (surface, wires, line, points, boxes, crossing) = space(2, 3, (15, 9), style)

    x, y = grid(60, 3)
    surface.plot_surface(x, y, nm.exp(-(x**2 + y**2) / 3) * nm.cos(2 * x))
    surface.set(title="plot_surface", zlabel="відгук")

    x, y = grid(60, 5)
    wires.plot_wireframe(x, y, nm.sin(nm.sqrt(x**2 + y**2)))
    wires.set_title("plot_wireframe")

    t = nm.linspace(0, 1, 300)
    line.plot(nm.cos(18 * t), nm.sin(18 * t), t, label="шлях")
    line.scatter(nm.cos(18 * t)[::20], nm.sin(18 * t)[::20], t[::20], label="виміри")
    line.set(title="plot", zlabel="час")
    line.legend()

    rng = nm.random.default_rng(3)
    for name, middle in zip("ABC", [(2, 2, 2), (5, 6, 6), (8, 3, 5)]):
        points.scatter(*rng.normal(middle, 0.8, (40, 3)).T, label=name)
    points.set_title("scatter")
    points.legend()

    cities, years = ["Львів", "Київ", "Одеса"], ["2024", "2025", "2026"]
    for i, year in enumerate(years):
        boxes.bar3d(cities, [i] * 3, 0, 0.55, 0.55, [[3, 5, 2], [4, 7, 3], [6, 9, 5]][i], label=year)
    boxes.set_yticks([0.275, 1.275, 2.275], years)
    boxes.set_title("bar3d")
    boxes.legend()

    x, y = grid(40, 5)
    crossing.plot_surface(x, y, nm.sin(0.7 * x) + nm.cos(0.5 * y))
    crossing.plot_surface(x, y, 0.3 - 0.8 * nm.sin(0.6 * x) - 0.5 * nm.cos(0.7 * y))
    crossing.set_title("Дві поверхні крізь одна одну")
    return fig


def hard(style):
    """Where sorting by the middle of each face goes wrong."""
    fig, (planes, ring, rope, ball) = space(1, 4, (18, 4.8), style)

    ends = nm.array([-1.0, 1.0])
    a, b = nm.meshgrid(ends, ends)
    for i, sheet in enumerate([(a, b, 0 * a), (a, 0 * a, b), (0 * a, a, b)]):
        planes.plot_surface(*sheet, color=f"C{i}")
    planes.set_title("Три площини навхрест")

    for i in range(3):
        a, b = 2.094 * i, 2.094 * (i + 1)
        start, end = nm.array([nm.cos(a), nm.sin(a)]), nm.array([nm.cos(b), nm.sin(b)])
        along = end - start
        aside = nm.array([-along[1], along[0]]) * 0.09
        corners = nm.stack([start - 0.3 * along, end + 0.3 * along])
        rows = [corners - aside, corners + aside]
        x, y = nm.stack([r[:, 0] for r in rows]), nm.stack([r[:, 1] for r in rows])
        ring.plot_surface(x, y, nm.array([[0.0, 0.6], [0.0, 0.6]]), color=f"C{i}")
    ring.view_init(75, -60)
    ring.set_title("Кожна над наступною, по колу")

    t = nm.linspace(-1, 1, 200)
    x, y = grid(30, 1)
    rope.plot_surface(x, y, 0.3 * nm.sin(3 * x))
    rope.plot(t * 0.9, 0.5 * nm.sin(9 * t), 0.6 * nm.cos(9 * t))
    rope.set_title("Лінія крізь поверхню")

    u, v = nm.meshgrid(nm.linspace(0, 2 * nm.pi, 49), nm.linspace(0, nm.pi, 25))
    ball.plot_surface(nm.cos(u) * nm.sin(v), nm.sin(u) * nm.sin(v), nm.cos(v), cmap="viridis")
    x, y = grid(2, 1.4)
    ball.plot_surface(x, y, 0.3 * x, color="C1", alpha=0.55)
    ball.set_aspect("equal")
    ball.set_title("Куля і прозора площина")
    return fig


if __name__ == "__main__":
    out = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else pathlib.Path(__file__).parent / "assets")
    out.mkdir(parents=True, exist_ok=True)
    # All styles and an SVG only where they were asked for: the README shows two pictures.
    everything = len(sys.argv) > 1
    for style in plt.style.available if everything else ["simple"]:
        kinds(style).savefig(out / f"3d-{style}.png", dpi=110, transparent=False)
    for kind in ("png", "svg") if everything else ("png",):
        hard("simple").savefig(out / f"3d-crossing.{kind}", dpi=110, transparent=False)
