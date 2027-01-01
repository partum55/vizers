"""Words, formulas, guides, labels and patterns: what is written, where it stands, and what is refused."""

import io
import itertools
import xml.etree.ElementTree as ET

import matplotlib
import numpy as np
import pytest
from PIL import Image

matplotlib.use("Agg")
import matplotlib.pyplot as theirs

import vizers.pyplot as plt
from vizers import animation

STYLES = ["simple", "dark", "mono", "minimal"]


@pytest.fixture(autouse=True)
def _clean():
    yield
    plt.close("all")
    theirs.close("all")


def words(fig, **kwargs):
    out = io.BytesIO()
    fig.savefig(out, format="svg", **kwargs)
    return [e.get("aria-label") for e in ET.fromstring(out.getvalue()).iter() if e.get("aria-label")]


def picture(fig, **kwargs):
    out = io.BytesIO()
    fig.savefig(out, format="png", dpi=100, **kwargs)
    return np.asarray(Image.open(out).convert("RGBA")).astype(int)


@pytest.mark.parametrize(
    "text",
    [
        "$x^2$",
        r"$\frac{a}{b}$",
        r"Час $t$, с",
        r"$\mathrm{NO}_2$",
        r"$\sqrt[3]{x}$",
        r"$\int_0^\infty e^{-x^2}dx$",
        r"5 \$",
    ],
)
def test_formulas_go_everywhere(text):
    fig, ax = plt.subplots()
    ax.plot([1, 2], [1, 2], label=text)
    ax.set_title(text)
    ax.set_xlabel(text)
    ax.set_xticks([1, 2], [text, text])
    ax.text(1.5, 1.5, text)
    ax.legend(title=text)
    plain = picture(fig)
    ax.set_title("")
    assert (picture(fig) != plain).any()


@pytest.mark.parametrize("text", [r"$\nope$", r"$\frac{1$", "$x^$", r"$\left( x$"])
def test_mistakes_in_formulas_are_named(text):
    _, ax = plt.subplots()
    for write in (ax.set_title, ax.set_xlabel, lambda s: ax.text(0, 0, s), lambda s: ax.plot([1], [1], label=s)):
        with pytest.raises(ValueError):
            write(text)


def test_a_price_is_no_formula():
    fig, ax = plt.subplots()
    ax.set_title("$5")
    assert "$5" in words(fig)


@pytest.mark.parametrize("fmt", ["%g", "%.2f", "%d%%", "{:.1f}", "{:,.0f} грн", "{:.2e}", lambda v: f"<{v}>"])
@pytest.mark.parametrize("label_type", ["edge", "center"])
def test_labels_of_bars_say_what_matplotlibs_do(fmt, label_type):
    heights, bottom = [1234.5, 0.25, -7.125, 30], [1, 2, 0, 10]
    said = []
    for module in (plt, theirs):
        _, ax = module.subplots()
        bars = ax.bar(range(4), heights, bottom=bottom)
        said.append([t.get_text().replace("−", "-") for t in ax.bar_label(bars, fmt=fmt, label_type=label_type)])
    assert said[0] == said[1]


def test_a_label_says_the_height_of_its_own_bar():
    _, ax = plt.subplots()
    ax.bar(["a"], [5])
    assert ax.bar_label(ax.bar(["a"], [2], bottom=[5]))[0].get_text() == "2"


def test_bars_that_are_labelled_are_not_labelled_twice():
    fig, ax = plt.subplots(style="minimal")
    ax.bar_label(ax.bar(["a", "b"], [1, 2]))
    assert sorted(words(fig)) == ["1", "2", "a", "b"]


def test_narrow_bars_get_their_labels_too():
    fig, ax = plt.subplots(figsize=(3, 3))
    ax.bar_label(ax.bar(range(30), range(1000, 1030)))
    assert {str(v) for v in range(1000, 1030)} <= set(words(fig))


def test_guides_take_no_colour_from_the_cycle():
    _, ax = plt.subplots()
    ax.axhline(1)
    ax.axvspan(0, 1)
    ax.text(0, 0, "a")
    ax.hlines([1], 0, 1)
    (line,) = ax.plot([1, 2], [1, 2])
    assert line.get_color() == "C0"
    assert ax.plot([1, 2], [1, 2], color="red")[0].get_color() == "#ff0000"
    assert ax.plot([1, 2], [1, 2])[0].get_color() == "C1"


def test_a_guide_is_inside_the_limits():
    _, ax = plt.subplots()
    ax.plot([1, 2], [1, 2])
    ax.axhline(7)
    ax.axvspan(-3, 0)
    assert ax.get_ylim()[1] >= 7 and ax.get_xlim()[0] <= -3


@pytest.mark.parametrize("style", STYLES)
def test_nothing_that_is_written_is_cut(style):
    """The outermost pixels of the picture are empty, however much is written."""
    fig, axs = plt.subplots(2, 2, figsize=(9, 7), style=style)
    a, b, c, d = axs.flat
    a.bar_label(a.barh(["довга назва", "б"], [3, 50000], xerr=[1, 900]), fmt="%.3f")
    a.set_title(r"Дуже довга назва з формулою $\sum_{i=0}^{n}\frac{1}{i!}$ і ще багато слів після неї", size=16)
    b.pie([5, 1, 1, 1], labels=["один", "дуже довга назва", "три", "чотири"], rotatelabels=True, autopct="%d%%")
    c.plot([1, 2, 3], [1, 2, 3], label="a")
    c.legend(loc="center left", bbox_to_anchor=(1, 0.5), title="Довга назва")
    c.table([["1", "2"]], rowLabels=["рядок"], colLabels=["а", "б"])
    c.annotate("край", (3, 3), xytext=(1.02, 1.1), textcoords="axes fraction", arrowprops={"arrowstyle": "->"})
    d.set_xlim(-1, 8)
    d.quiverkey(d.quiver(range(6), range(6), [1, 2] * 3, [1, 0] * 3), 0.9, 1.08, 2, r"$2\ \frac{м}{с}$", labelpos="E")
    alpha = picture(fig)[..., 3]
    for edge in (alpha[0], alpha[-1], alpha[:, 0], alpha[:, -1]):
        assert not edge.any()


@pytest.mark.parametrize("style", STYLES)
@pytest.mark.parametrize("hatch", ["/", "\\", "|", "-", "+", "x", "o", "O", ".", "*", "//.."])
def test_hatches_are_seen(hatch, style):
    fig, ax = plt.subplots(figsize=(3, 2), style=style)
    bars = ax.bar(["a"], [1])
    plain = picture(fig)
    bars.set_hatch(hatch)
    changed = (picture(fig) != plain).any(axis=2).mean()
    assert 0.005 < changed < 0.3


def test_points_keep_their_labels_apart():
    """Words beside points stand over no other words, where there is room."""
    rng = np.random.default_rng(3)
    x, y = rng.uniform(size=(2, 12))
    fig, ax = plt.subplots(figsize=(8, 6))
    ax.scatter(x, y)
    for i in range(12):
        ax.annotate(f"point{i}", (x[i], y[i]))
    out = io.BytesIO()
    fig.savefig(out, format="svg")
    boxes = []
    for e in ET.fromstring(out.getvalue()).iter():
        if (e.get("aria-label") or "").startswith("point"):
            d = "".join(v if v in "0123456789.-" else " " for v in e.get("d"))
            n = np.array([float(v) for v in d.split()][: len(d.split()) // 2 * 2])
            boxes.append((n[0::2].min(), n[0::2].max(), n[1::2].min(), n[1::2].max()))
    assert len(boxes) == 12
    for i, a in enumerate(boxes):
        for b in boxes[:i]:
            assert a[1] <= b[0] or b[1] <= a[0] or a[3] <= b[2] or b[3] <= a[2]


def test_titles_and_words_can_be_changed():
    fig, ax = plt.subplots()
    title, text = ax.set_title("a"), ax.text(0, 0, "b", ha="right")
    title.set_text("c")
    title.set(color="red", fontsize=20)
    text.set_text("d")
    text.set_position((1, 1))
    assert (title.get_text(), ax.get_title(), text.get_text()) == ("c", "c", "d")
    assert (title.get_fontsize(), text.get_ha(), text.get_position()) == (20, "right", (1, 1))
    assert {"c", "d"} <= set(words(fig)) and not {"a", "b"} & set(words(fig))


@pytest.mark.parametrize("style", STYLES)
def test_words_move_in_an_animation(style, tmp_path):
    fig, ax = plt.subplots(figsize=(3, 2), style=style)
    bars, title = ax.bar(["a", "b"], [1, 2], hatch="/"), ax.set_title("0")
    note = ax.annotate("x", (0, 1))
    ax.bar_label(bars, fmt="%.1f")
    line = ax.axhline(1, label="$m$")

    def frame(i):
        bars.set_heights([1 + i, 2 - i / 4])
        title.set_text(str(i))
        note.set_text("x" * (i + 1))
        line.set_ydata([i, i])

    path = tmp_path / "a.gif"
    animation.FuncAnimation(fig, frame, frames=4).save(path)
    with Image.open(path) as film:
        frames = []
        for i in range(film.n_frames):
            film.seek(i)
            frames.append(np.asarray(film.convert("RGBA")).astype(int))
    assert len(frames) >= 4 and all((a != b).any() for a, b in itertools.pairwise(frames))


@pytest.mark.parametrize(
    "code",
    [
        "ax.text(0, 0, 'a', family='Comic Sans')",
        "ax.text(0, 0, 'a', url='b')",
        "ax.annotate('a', (0, 0), xycoords='polar')",
        "ax.annotate('a', (0, 0), xytext=(1, 1), arrowprops={'arrowstyle': 'nope'})",
        "ax.bar([1], [1], hatch='q')",
        "ax.axhline(1, nope=2)",
        "ax.axline((0, 0))",
        "ax.axline((0, 0), (0, 0))",
        "ax.hlines([1, 2, 3], [0, 1], 1)",
        "ax.bar_label(ax.plot([1])[0])",
        "ax.bar_label(ax.bar([1], [1]), fmt='%q')",
        "ax.bar_label(ax.bar([1, 2], [1, 2]), padding=[1, 2, 3])",
        "ax.table([['a', 'b'], ['c']])",
        "ax.table([['a']], colLabels=['b', 'c'])",
        "ax.plot([1], markevery=.1)",
        "ax.legend(shadow=True)",
        "ax.pie([1, 2], shadow=True)",
        "ax.set_title('a', fontsize='huge')",
        "ax.set_title('a', fontsize=-1)",
    ],
)
def test_what_is_not_known_is_refused(code):
    _, ax = plt.subplots()
    with pytest.raises((AttributeError, TypeError, ValueError, NotImplementedError)):
        exec(code, {"ax": ax})


def test_what_is_written_is_found_again():
    _fig, ax = plt.subplots()
    guide, band = ax.axhline(1), ax.axvspan(0, 1, fc="#00ff00", ec="k")
    area, pieces = (
        ax.fill([0, 1, 1], [0, 0, 1], "r")[0],
        ax.broken_barh([(0, 1), (2, 1)], (0, 1), facecolors=["r", "b"]),
    )
    words, arrow, line = ax.text(0, 0, "a"), ax.arrow(0, 0, 1, 1), ax.plot([1, 2])[0]
    assert ax.lines == [guide, line] and ax.texts == [words] and ax.collections == [pieces]
    assert ax.patches == [band, area, arrow]
    assert band.get_facecolor() == (0, 1, 0, 1) and band.get_edgecolor() == (0, 0, 0, 1)
    assert area.get_facecolor() == (1, 0, 0, 1) and area.get_linewidth() == 0
    assert pieces.get_facecolor().tolist() == [[1, 0, 0, 1], [0, 0, 1, 1]]
    guide.remove()
    words.remove()
    assert ax.lines == [line] and ax.texts == []


def test_a_legend_takes_lines_and_patches_that_are_in_no_chart():
    from vizers.lines import Line2D
    from vizers.patches import Patch

    fig, ax = plt.subplots()
    handles = [Line2D([], [], color="#123456", marker="o", label="line"), Patch(fc="#654321", hatch="/", label="patch")]
    ax.legend(handles=handles, title="key")
    out = io.BytesIO()
    fig.savefig(out, format="svg")
    assert b"#123456" in out.getvalue() and b"#654321" in out.getvalue()
    assert ax.lines == [] and handles[0].axes is None
