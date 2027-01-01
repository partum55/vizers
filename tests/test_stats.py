"""Statistical charts: the same code on matplotlib and on vizers, the same numbers, and what is refused."""

import io
import math

import numpy as np
import pytest
from matplotlib import cbook
from PIL import Image
from test_matplotlib_code import run

import vizers.pyplot as plt

BOTH = {
    "errors of bars across": "plt.barh(x, x, xerr=.1)",
    "a dashed base": "plt.stem(x, x, basefmt='r--')",
    "words in a pie": "plt.pie([1, 2], labels=['a', 'b'], textprops={'color': 'r'})",
    "hatches": "plt.fill_between(x, x, hatch='/')",
    "thick caps": "plt.errorbar(x, x, yerr=.1, capthick=2)",
    "limits": "plt.errorbar(x, x, yerr=.1, lolims=True)",
    "a mean line": "plt.boxplot(noise, showmeans=True, meanline=True)",
    "boxes": "plt.boxplot([noise, noise + 1], tick_labels=['a', 'b'], notch=True, showmeans=True, widths=0.4)",
    "boxes of columns": "plt.boxplot(noise.reshape(-1, 3), orientation='horizontal', whis=(5, 95), positions=[1, 3, 4])",
    "one box": "plt.boxplot(noise, sym='r+')",
    "no outliers": "plt.boxplot(noise, sym='', showcaps=False, label='noise'); plt.legend()",
    "coloured boxes": """
b = plt.boxplot([noise, noise * 2, noise - 1], patch_artist=True, medianprops={'color': 'black', 'linewidth': 2})
for patch, color in zip(b['boxes'], ['pink', 'lightblue', 'lightgreen']):
    patch.set_facecolor(color)
plt.xticks([1, 2, 3], ['x', 'y', 'z'])
""",
    "boxes side by side": """
fig, ax = plt.subplots()
ax.boxplot([noise, noise], positions=[1, 4], patch_artist=True, boxprops=dict(facecolor='C0'), flierprops=dict(marker='.'))
ax.boxplot([noise, noise], positions=[2, 5], patch_artist=True, boxprops=dict(facecolor='C1'), flierprops=dict(marker='.'))
ax.set_xticks([1.5, 4.5])
ax.set_xticklabels(['before', 'after'])
""",
    "violins": "plt.violinplot([noise, noise + 1], showmeans=True, showmedians=True, quantiles=[[.1], [.2, .8]], bw_method=.3)",
    "coloured violins": """
parts = plt.gca().violinplot([noise, noise], showmeans=False, showmedians=False, showextrema=False)
for body in parts['bodies']:
    body.set_facecolor('#D43F3A')
    body.set_edgecolor('black')
    body.set_alpha(1)
""",
    "half violins": "plt.violinplot(noise, side='low', orientation='horizontal', points=50, widths=.9)",
    "error bars": "plt.errorbar(x, x, yerr=.5, xerr=x / 10, fmt='o', capsize=3, ecolor='gray', elinewidth=1, label='a'); plt.legend()",
    "uneven errors": "plt.errorbar(x, x, yerr=[x / 10, x / 5], fmt='--s', errorevery=2, color='C3', barsabove=True)",
    "only errors": "plt.errorbar(x, x, .1, fmt='none')",
    "a band": "plt.plot(x, x); plt.fill_between(x, x - 1, x + 1, alpha=.2, color='C0', label='band', edgecolor='none')",
    "where": "plt.fill_between(x, x, 2, where=x > 2, interpolate=True, facecolor='green'); plt.fill_between(x, x, step='mid')",
    "a band up": "plt.fill_betweenx(x, x, 2 * x, where=(x > 1))",
    "a stack": "plt.stackplot(x, x, 2 * x, labels=['a', 'b'], colors=['r', 'g'], alpha=.8); plt.legend(loc='upper left')",
    "a stream": "plt.stackplot(x, np.ones((3, 5)), baseline='wiggle'); plt.stackplot(x, [[1, 2, 3, 4, 5]], baseline='sym')",
    "a pie": """
fig, ax = plt.subplots()
wedges, texts, autotexts = ax.pie([15, 30, 45, 10], explode=(0, .1, 0, 0), labels=list('abcd'), autopct='%1.1f%%', startangle=90)
ax.legend(wedges, ['A', 'B', 'C', 'D'], loc='center left')
ax.axis('equal')
""",
    "a ring": "plt.pie([1, 2], colors=['r', 'gold'], wedgeprops=dict(width=.4, edgecolor='w', linewidth=3), autopct=lambda p: f'{p:.0f}')",
    "part of a pie": "plt.pie([.2, .3], normalize=False, counterclock=False, radius=2, center=(1, 1), labeldistance=None)",
    "bars across": "plt.barh(['a', 'b'], [3, 1], color=['r', 'b'], height=.5, edgecolor='k'); plt.gca().invert_yaxis()",
    "stacked across": "plt.barh(x, x, .6, label='a'); plt.barh(x, 2 * x, .6, left=x, label='b'); plt.legend()",
    "steps": "line, = plt.step(x, x ** 2, 'r--', where='mid', label='s'); line.set_color('k'); plt.step(x, x, where='post')",
    "stems": "plt.stem(x, x - 2, linefmt='C1--', markerfmt='D', basefmt='k-', bottom=1, label='s'); plt.legend()",
    "tables": """
pd = __import__('pytest').importorskip('pandas')
t = pd.DataFrame({'a': [1., 2, 3], 'b': [2., 3, 5]})
plt.boxplot(t)
plt.violinplot(t)
plt.errorbar(t.index, t.a, yerr=t.b)
plt.fill_between(t.index, t.a, t.b, where=t.a > 1)
plt.stackplot(t.index, t.a, t.b)
plt.pie(t.a, labels=['x', 'y', 'z'])
""",
    "only heads": "plt.stem([1, 2, 3]); plt.stem(x, x, markerfmt=' ', basefmt=' ', orientation='horizontal')",
}  # fmt: skip

NOT_YET = {
    "bootstrap": "plt.boxplot(noise, bootstrap=10)",
    "whiskers one by one": "plt.boxplot(noise)['whiskers'][0].set_color('r')",
    "a kernel of your own": "plt.violinplot(noise, bw_method=lambda k: .1)",
    "a shadow": "plt.pie([1, 2], shadow=True)",
}


@pytest.mark.parametrize("module", ["matplotlib.pyplot", "vizers.pyplot"])
@pytest.mark.parametrize("name", BOTH)
def test_runs_on_both(name, module):
    assert run(module, BOTH[name]).startswith(b"\x89PNG")


@pytest.mark.parametrize("name", NOT_YET)
def test_is_refused_and_not_drawn_wrong(name):
    run("matplotlib.pyplot", NOT_YET[name])
    with pytest.raises((AttributeError, TypeError, ValueError, NotImplementedError)):
        run("vizers.pyplot", NOT_YET[name])


@pytest.fixture(autouse=True)
def _clean():
    yield
    plt.close("all")


def words(fig, **kwargs):
    import xml.etree.ElementTree as ET

    out = io.BytesIO()
    fig.savefig(out, format="svg", **kwargs)
    return [e.get("aria-label") for e in ET.fromstring(out.getvalue()).iter() if e.get("aria-label")]


@pytest.mark.parametrize("whis", [1.5, 0.3, (10, 90)])
@pytest.mark.parametrize("seed", range(5))
def test_boxes_are_matplotlibs(seed, whis):
    rng = np.random.default_rng(seed)
    data = [rng.standard_t(2, size=n) for n in (1, 2, 3, 10, 201)] + [rng.integers(0, 4, 50)]
    _, ax = plt.subplots()
    for mine, theirs in zip(ax.boxplot(data, whis=whis).stats, cbook.boxplot_stats(data, whis=whis)):
        for key, value in mine.items():
            np.testing.assert_allclose(value, theirs[key], rtol=1e-12, atol=1e-12, err_msg=key)


def test_what_is_not_finite_is_left_out():
    _, ax = plt.subplots()
    with_gaps, without, nothing = ax.boxplot([[1, math.nan, 2, None, 3], [1, 2, 3], [math.nan]]).stats
    assert with_gaps == without and nothing is None


def test_groups_are_named():
    fig, ax = plt.subplots()
    ax.boxplot([[1, 2], [3, 4]], tick_labels=["КН", "ШІ"])
    ax.boxplot([[1, 2]], positions=[3])
    assert [w for w in words(fig) if w in ("КН", "ШІ", "3")][:2] == ["КН", "ШІ"] and "3" in words(fig)
    with pytest.raises(ValueError, match="1 labels for 2 groups"):
        ax.boxplot([[1, 2], [3, 4]], tick_labels=["КН"])


def test_one_box_of_several_has_its_colour():
    def colors(chart):
        fig, ax = plt.subplots(figsize=(3, 2), dpi=72)
        chart(ax)
        out = io.BytesIO()
        fig.savefig(out)
        return {c for _, c in Image.open(out).getcolors(1 << 20)}

    plain = colors(lambda ax: ax.boxplot([[1, 2, 3], [2, 3, 4]]))
    one = colors(lambda ax: ax.boxplot([[1, 2, 3], [2, 3, 4]])["boxes"][1].set_facecolor("red"))
    blue, red = (0x2A, 0x78, 0xD6, 255), (255, 0, 0, 255)
    assert blue in plain and red not in plain and {blue, red} <= one


def test_shares_of_a_pie():
    fig, ax = plt.subplots()
    pie = ax.pie([70, 28, 2], labels=["a", "b", "c"], autopct="%d%%")
    assert words(fig) == ["70%", "28%", "a", "b", "c, 2%"]
    assert [w.get_label() for w in pie.wedges] == ["a", "b", "c"]
    with pytest.raises(ValueError, match="sum to at most 1"):
        ax.pie([1, 2], normalize=False)


def test_minimal_writes_what_bars_across_are_worth():
    fig, ax = plt.subplots(style="minimal")
    ax.barh(["Київ", "Львів"], [12.5, 30])
    assert sorted(words(fig)) == ["12.5", "30", "Київ", "Львів"]


def test_wrong_arguments():
    _, ax = plt.subplots()
    for wrong in (
        lambda: ax.errorbar([1, 2], [1, 2], yerr=-1),
        lambda: ax.errorbar([1, 2], [1, 2], yerr=[1, 2, 3]),
        lambda: ax.errorbar([1, 2], [1, 2], yerr=1, errorevery=0),
        lambda: ax.fill_between([1, 2], [1, 2, 3]),
        lambda: ax.fill_between([1, 2], [1, 2], where=[True]),
        lambda: ax.fill_between([1, 2], [1, 2], step="up"),
        lambda: ax.stackplot([1, 2], [1, 2], baseline="up"),
        lambda: ax.stackplot([1, 2], [1, 2, 3]),
        lambda: ax.pie([-1, 2]),
        lambda: ax.pie([1, 2], labels=["a"]),
        lambda: ax.step([1, 2], [1, 2], where="up"),
        lambda: ax.boxplot([[1, 2]], orientation="up"),
        lambda: ax.boxplot([[1, 2]], positions=[1, 2]),
        lambda: ax.violinplot([[1, 2]], side="up"),
        lambda: ax.violinplot([[1, 2]], bw_method="up"),
        lambda: ax.violinplot([[1, 2]], quantiles=[[2]]),
        lambda: ax.barh([1, 2], [1, 2, 3]),
    ):
        with pytest.raises(ValueError):
            wrong()
