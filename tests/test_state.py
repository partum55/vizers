"""What charts say when they are asked, and shapes, colours and norms: the same code on matplotlib and on vizers."""

import importlib
import io

import matplotlib
import numpy as np
import pytest

matplotlib.use("Agg")

# Each ends with `found`, which both libraries have to agree on.
SAME = {
    "a line": """
line, = ax.plot(x, x**2, color="#ff8800", lw=3, ls="--", marker="s", ms=5, label="one", alpha=0.5, zorder=7)
found = [line.get_color(), line.get_linewidth(), line.get_linestyle(), line.get_marker(), line.get_markersize(), line.get_label(),
         line.get_alpha(), line.get_zorder(), line.zorder, line.get_visible(), line.is_dashed(), line.get_drawstyle(),
         line.get_xydata().tolist(), line.get_markevery()]
""",
    "short names": """
line, = ax.plot(x, x)
line.set_c("#112233"); line.set_lw(4); line.set_ls(":"); line.set_ms(9); line.set_mfc("#ff0000"); line.set_mec("#00ff00")
line.set_mew(2); line.set_ds("steps-mid"); line.set_markevery((1, 3))
found = [line.get_c(), line.get_lw(), line.get_ls(), line.get_ms(), line.get_mfc(), line.get_mec(), line.get_mew(), line.get_ds(),
         line.get_markevery()]
line.set_dashes([4, 1])
found += [line.get_linestyle(), line.is_dashed()]
""",
    "steps and markers of plot": """
line, = ax.plot(x, x, "o", mfc="#ff0000", mec="#000000", mew=1, markevery=2, ds="steps-post")
found = [line.get_linestyle(), line.get_marker(), line.get_mfc(), line.get_markevery(), line.get_drawstyle()]
""",
    "a line that changes": """
line, = ax.plot(x, x)
line.update({"linewidth": 5, "alpha": 0.25}); line.zorder = 9; line.set_visible(False)
found = [line.get_linewidth(), line.get_alpha(), line.get_zorder(), line.get_visible()]
""",
    "points": """
points = ax.scatter(x, 2 * x, s=[10, 20, 30, 40, 50], c="#ff0000", edgecolors="#0000ff", linewidths=2, alpha=0.6)
found = [np.asarray(points.get_offsets()).tolist(), np.asarray(points.get_sizes()).round(9).tolist(),
         np.asarray(points.get_facecolor()).round(9).tolist(), np.asarray(points.get_edgecolors()).round(9).tolist(),
         list(points.get_linewidths()), points.get_alpha()]
points.set_fc("#00ff00"); points.set_ec("#000000"); points.set_lw(1)
found += [np.asarray(points.get_fc()).round(9).tolist(), np.asarray(points.get_ec()).round(9).tolist(), list(points.get_lw())]
""",
    "bars one by one": """
bars = ax.bar(x, x + 1, width=0.5, bottom=2, color="#102030")
bars[1].set_color("#ff0000")
found = [(b.get_x(), b.get_y(), round(b.get_width(), 9), b.get_height(), b.get_xy(), tuple(b.get_center())) for b in bars]
found += [b.get_facecolor() for b in bars] + [len(ax.patches)]
""",
    "what is in a chart": """
before = ax.has_data()
line, = ax.plot(x, x); points = ax.scatter(x, x); picture = ax.imshow([[1, 2], [3, 4]])
found = [before, ax.has_data(), len(ax.lines), ax.get_lines()[0] is line, ax.collections[0] is points, ax.images[0] is picture,
         len(ax.get_images())]
line.remove()
found += [len(ax.lines), ax.has_data()]
""",
    "words": """
ax.set_title("T"); ax.set_xlabel("across"); ax.set_ylabel("up")
found = [ax.get_title(), ax.get_xlabel(), ax.get_ylabel(), plt.getp(ax, "xlabel"), plt.get(ax, "title")]
""",
    "bounds": """
ax.plot(x, x); ax.set_xlim(8, 2); ax.set_ylim(0, 4)
found = [ax.get_xbound(), ax.get_xinverted(), ax.xaxis_inverted(), ax.yaxis_inverted(), ax.get_data_ratio()]
ax.set_xbound(1, 5)
found += [ax.get_xlim(), ax.get_xbound()]
ax.set_xinverted(False); ax.set_yinverted(True); ax.set_ybound((1, 3))
found += [ax.get_xlim(), ax.get_ylim(), ax.get_yinverted(), ax.get_ybound()]
found = [tuple(map(float, v)) if isinstance(v, tuple) else v for v in found]
""",
    "aspect and axes": """
found = [ax.get_aspect()]
ax.set_aspect("equal"); found.append(ax.get_aspect()); ax.set_aspect(2); found.append(ax.get_aspect())
ax.set_axis_off(); ax.set_axis_on(); ax.set_axisbelow(False); found.append(ax.get_axisbelow())
ax.set_axisbelow(True); found.append(ax.get_axisbelow())
""",
    "shared axes": """
fig, (a, b) = plt.subplots(1, 2)
b.sharex(a); a.plot(x, x); a.set_xlim(-3, 12)
found = [tuple(map(float, b.get_xlim()))]
""",
    "a cycle": """
ax.set_prop_cycle(color=["#ff0000", "#00ff00"], linestyle=["-", "--"])
found = [(line.get_color(), line.get_linestyle()) for line in (ax.plot(x, i * x)[0] for i in range(3))]
ax.set_prop_cycle("color", ["#0000ff"])
found += [ax.plot(x, x)[0].get_color(), ax.lines[0].get_color()]
from cycler import cycler
ax.set_prop_cycle(cycler(color=["#123456", "#654321"]))
found += [ax.plot(x, x)[0].get_color(), ax.plot(x, x)[0].get_color()]
""",
    "setp": """
lines = ax.plot(x, x, x, 2 * x)
plt.setp(lines, color="#ff0000", linewidth=2.5); plt.setp(lines[0], "linestyle", "--", "alpha", 0.5)
plt.setp(ax, xlabel="x", xlim=(0, 2))
found = [[v.get_color(), v.get_linewidth(), v.get_linestyle()] for v in lines] + [ax.get_xlabel(), lines[0].get_alpha()]
""",
    "findobj": """
line, = ax.plot(x, x, label="this")
found = [line in fig.findobj(lines.Line2D) if hasattr(fig, "findobj") else line in plt.findobj(fig, lines.Line2D),
         line in plt.findobj(match=lambda a: getattr(a, "get_label", lambda: "")() == "this"), plt.findobj(line) == [line],
         line.findobj(lines.Line2D) == [line], line.properties()["label"]]
""",
    "a line of one's own": """
line = lines.Line2D([0, 1, 2], [3, 4, 5], color="#ff0000", lw=2)
line.set_marker("o")
ax.add_line(line)
found = [line.axes is ax, line.get_color(), line.get_marker(), np.asarray(line.get_xydata()).tolist(), ax.lines[0] is line]
""",
    "shapes": """
made = [patches.Rectangle((1, 2), 3, 1, fc="#ff0000", ec="#000000", lw=2), patches.Circle((5, 5), 2, color="#00ff00"),
        patches.Ellipse((0, 0), 4, 2, angle=30, alpha=0.6, fc="#0000ff"), patches.Polygon([(0, 0), (1, 1), (1, 0)], closed=True),
        patches.Wedge((0, 0), 3, 30, 120, width=1), patches.RegularPolygon((3, 3), 6, radius=2), patches.Arc((0, 0), 2, 2, theta2=90)]
for shape in made:
    ax.add_patch(shape)
found = [made[0].get_facecolor(), made[0].get_edgecolor(), made[0].get_linewidth(), made[1].get_facecolor(), made[2].get_fc(),
         len(ax.patches), ax.patches[0] is made[0]]
made[0].set_fc("#ffffff"); made[1].remove()
found += [made[0].get_facecolor(), len(ax.patches)]
""",
    "colours": """
found = [colors.to_rgb("#336699"), colors.to_rgba("red", 0.5), colors.to_rgba(("red", 0.25)), colors.to_rgba((0.2, 0.4, 0.6)), colors.to_rgba("none"),
         colors.to_hex((0.2, 0.4, 0.6)), colors.to_hex("#33669980", keep_alpha=True), colors.to_hex("#33669980"),
         colors.to_rgba_array(["r", "#00ff00"]).tolist(), colors.to_rgba_array("none").shape, colors.to_rgba_array([(1, 0, 0)], 0.5).tolist(),
         [colors.is_color_like(c) for c in ("red", "reddish", "#12", "C3", (0, 0, 1), (0, 2, 1), "0.5", 0.5, None)],
         colors.same_color("red", "#ff0000"), colors.same_color("red", "blue")]
""",
    "hues": """
rgb = np.random.default_rng(1).random((4, 5, 3))
hsv = np.asarray(colors.rgb_to_hsv(rgb))
found = [hsv.round(9).tolist(), np.asarray(colors.hsv_to_rgb(hsv)).round(9).tolist(), list(colors.hsv_to_rgb((0.25, 1, 1)))]
""",
    "norms": """
v = np.linspace(-20, 20, 9)
asinh = colors.AsinhNorm(2.0, vmin=-20, vmax=20)
found = [np.asarray(asinh(v)).round(9).tolist(), np.asarray(asinh.inverse(np.linspace(0, 1, 5))).round(6).tolist()]
squares = colors.FuncNorm((np.sqrt, np.square), vmin=0, vmax=100)
found += [np.asarray(squares(np.array([0, 1, 25, 64, 100.0]))).round(3).tolist(), np.round(float(squares.inverse(0.5)), 3)]
cmap, norm = colors.from_levels_and_colors([0, 1, 5], ["#ff0000", "#00ff00"])
found += [[tuple(map(float, cmap(float(norm(v)) if isinstance(norm(v), float) else norm(v)))) for v in (0.5, 3)]]
""",
}  # fmt: skip


def run(library, code):
    get = lambda name: importlib.import_module(f"{library}.{name}")
    plt = get("pyplot")
    plt.close("all")
    fig, ax = plt.subplots()
    names = {"plt": plt, "np": np, "x": np.arange(5.0), "fig": fig, "ax": ax, "found": None}
    names |= {name: get(name) for name in ("colors", "lines", "patches", "animation")}
    exec(code, names)
    names["fig"].savefig(io.BytesIO())  # what was asked for can be drawn
    return names["found"]


def plain(value):
    """Numbers, words and lists, whichever library they are from."""
    if isinstance(value, (list, tuple)) or getattr(value, "ndim", 0):
        return [plain(v) for v in value]
    return round(float(value), 6) if isinstance(value, (int, float, np.number)) else value


@pytest.mark.parametrize("name", SAME)
def test_both_say_the_same(name):
    theirs, ours = (plain(run(library, SAME[name])) for library in ("matplotlib", "vizers"))
    assert ours == theirs


def test_a_colour_follows_the_style():
    from vizers import pyplot as plt

    fig, ax = plt.subplots()
    first, second = ax.plot([1, 2], [1, 2], [1, 2], [2, 3])
    assert (first.get_color(), second.get_color()) == ("C0", "C1")
    light = ax.scatter([1], [1]).get_facecolor().tolist()
    fig.set_style("dark")
    assert first.get_color() == "C0" and ax.scatter([1], [1], c="C2").get_facecolor().tolist() != light


def test_a_legend_names_things_that_are_not_drawn():
    from vizers import lines, patches
    from vizers import pyplot as plt

    def draw(own):
        _, ax = plt.subplots()
        ax.plot([0, 10], [0, 10], label="left out")
        if own:
            handles = [
                patches.Patch(color="red", label="a patch"),
                lines.Line2D([0], [0], color="blue", lw=4, label="a line"),
            ]
            ax.legend(handles=handles)
        out = io.BytesIO()
        ax.figure.savefig(out, format="svg")
        return ax, out.getvalue().decode()

    (bare, before), (named, after) = draw(False), draw(True)
    assert named.get_xlim() == bare.get_xlim() and named.get_ylim() == bare.get_ylim()
    assert "a patch" in after and "a line" in after and "left out" not in after
    assert "#ff0000" in after and "#0000ff" in after and "#ff0000" not in before


def test_what_was_taken_out_is_gone():
    from vizers import pyplot as plt

    _, ax = plt.subplots()
    tall, low = ax.plot([1, 2], [1, 1000], label="tall")[0], ax.plot([1, 2], [1, 2], label="low")[0]
    tall.remove()
    assert ax.get_ylim()[1] < 3 and ax.get_legend_handles_labels()[1] == ["low"]
    low.set_color("red")  # the others keep their places
    assert low.get_color() == "#ff0000"
    for use in (tall.remove, tall.get_color):
        with pytest.raises(RuntimeError, match="in no chart"):
            use()
    with pytest.raises(ValueError, match="taken out"):
        tall.set_color("red")
    with pytest.raises(ValueError, match="for good"):
        ax.add_line(tall)


def test_what_vizers_does_not_take_is_said():
    from vizers import colors, lines, patches
    from vizers import pyplot as plt

    _, ax = plt.subplots()
    line = ax.plot([1, 2], [1, 2])[0]
    for wrong, kind in {
        lambda: line.set_markevery(0.1): NotImplementedError,
        lambda: line.set_markevery(0): ValueError,
        lambda: ax.set_prop_cycle(hatch=["/"]): NotImplementedError,
        lambda: ax.set_axisbelow("line"): NotImplementedError,
        lambda: ax.add_artist(object()): TypeError,
        lambda: ax.add_line(line): ValueError,
        lambda: ax.sharex(plt.figure().add_subplot()): ValueError,
        lambda: patches.Rectangle((0, 0), 1, 1, hatch="/"): TypeError,
        lambda: lines.Line2D([0, 1], [0]).get_color(): RuntimeError,
        lambda: ax.add_line(lines.Line2D([0, 1], [0])): ValueError,
        lambda: ax.imshow([[1, 9]], norm=colors.FuncNorm((lambda v: (v - 5) ** 2, None))): ValueError,
        lambda: colors.rgb_to_hsv([0, 128, 255]): ValueError,
    }.items():
        with pytest.raises(kind):
            wrong()


def test_a_function_of_a_norm_runs_in_animations_too():
    from vizers import animation, colors
    from vizers import pyplot as plt

    fig, ax = plt.subplots(figsize=(2, 2))
    picture = ax.imshow([[1, 4], [9, 16]], norm=colors.FuncNorm((lambda v: v**0.5, lambda v: v**2)))
    fig.colorbar(picture)
    moving = animation.FuncAnimation(fig, lambda i: picture.set_data([[1, 4], [9, 16 + 20 * i]]), frames=3)
    moving.save(io.BytesIO())


def test_artists_take_turns():
    from vizers import animation
    from vizers import pyplot as plt

    fig, ax = plt.subplots()
    always = ax.plot([0, 1], [0, 0])[0]
    frames = [ax.plot([0, 1], [0, i], "r") for i in range(1, 4)]
    bars = ax.bar([0, 1], [1, 2])
    moving = animation.ArtistAnimation(fig, [*frames, bars], interval=100)
    seen = []
    for frame in moving._draw():
        seen.append([frame.get_artist(0, i, "visible") for i in range(5)])
    assert seen == [[True, *(i == k for i in range(4))] for k in range(4)]
    assert always.get_visible()
    moving.save(io.BytesIO())
