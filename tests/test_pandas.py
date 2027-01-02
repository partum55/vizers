"""`pandas.options.plotting.backend = "vizers"`: the same calls as with matplotlib, and the same numbers."""

import io
import warnings

import matplotlib as mpl
import matplotlib.pyplot as mplt
import numpy as np
import pandas as pd
import pytest

import vizers.pyplot as plt

r = np.random.default_rng(5)
WIDE = pd.DataFrame(
    {"a": [1.0, 3, 2, 5], "b": [2.0, 1, 4, 3], "c": [3, 3, 1, 2]}, index=["Київ", "Львів", "Одеса", "Луцьк"]
)
NUMBERED = pd.DataFrame({"x": [3, 1, 2], "y": [1.0, np.nan, 4], "z": [2, 5, 6]}).set_index("x")
DAYS = pd.DataFrame(
    {"a": [1.0, 2, 4, 3], "b": [4, 3, 2, 1]},
    index=pd.DatetimeIndex(["2026-01-01", "2026-01-05", "2026-02-01", "2026-04-09"], name="день"),
)
SIGNS = pd.DataFrame({"up": [1.0, 2, 3], "down": [-1.0, -2, -1], "more": [2.0, 1, 2]})
MANY = pd.DataFrame(
    {
        "u": r.normal(size=90),
        "v": r.normal(1, 2, 90),
        "w": r.integers(0, 9, 90),
        "g": ["p", "q", "r"] * 30,
        "h": ["s", "t"] * 45,
    }
)
MANY.loc[4, "u"] = np.nan


@pytest.fixture(autouse=True)
def fresh():
    mpl.use("agg")
    mpl.rcdefaults()
    yield
    pd.reset_option("plotting.backend")
    plt.close("all")
    mplt.close("all")


def both(draw):
    """What a call gives with matplotlib and with vizers."""
    answers = []
    for backend in ("matplotlib", "vizers"):
        pd.options.plotting.backend = backend
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            answers.append(draw())
    return answers


def charts(answer):
    """The axes in an answer, in their order."""
    if isinstance(answer, pd.Series):
        answer = answer.to_numpy()
    return [
        ax
        for ax in np.ravel(np.asarray(answer, dtype=object))
        if ax in ax.get_figure().axes and ("vizers" in str(type(ax)) or ax.get_visible())
    ]


def days(values):
    values = np.ma.asarray(values)
    if values.dtype.kind == "M":
        return values.astype("datetime64[us]").astype(float) / 86400e6
    if values.dtype.kind == "O":
        return np.array([pd.Timestamp(getattr(v, "start_time", v)).timestamp() / 86400 for v in values])
    return np.ma.filled(values.astype(float), np.nan)


def lines(ax):
    return [(days(line.get_xdata()), days(line.get_ydata()), line.get_label()) for line in ax.get_lines()]


def bars(ax):
    """Heights, where they begin, and names, of all bars that are there."""
    found = []
    for c in ax.containers if hasattr(ax, "containers") else [a for a in ax._artists if hasattr(a, "patches")]:
        if not hasattr(c, "patches"):
            continue
        sizes = sorted(
            (round(b.get_height() * b.get_width(), 9) and (round(b.get_y(), 9), round(b.get_height(), 9))) or ()
            for b in c.patches
        )
        found.append((c.get_label(), [s for s in sizes if s]))
    return found


def legend(ax):
    found = ax.get_legend()
    return None if found is None else ax.get_legend_handles_labels()[1]


def words(ax):
    return ax.get_xlabel(), ax.get_ylabel(), ax.get_title()


LINES = {
    "plain": lambda: WIDE.plot(),
    "numbers": lambda: NUMBERED.plot(),
    "x and y": lambda: NUMBERED.reset_index().plot(x="x", y="z"),
    "by their places": lambda: NUMBERED.reset_index().plot(x=0, y=[1, 2]),
    "labels": lambda: WIDE.plot(y=["a", "b"], label=["перша", "друга"]),
    "series": lambda: WIDE["a"].plot(),
    "series with a legend": lambda: WIDE["a"].plot(legend=True, label="назва"),
    "stacked": lambda: WIDE.plot(stacked=True),
    "stacked down": lambda: SIGNS.plot(stacked=True),
    "no index": lambda: NUMBERED.plot(use_index=False),
    "names of axes": lambda: NUMBERED.plot(xlabel="ікс", ylabel="ігрек", title="Назва"),
    "formats": lambda: WIDE.plot(style=["r--", "g:", "b-o"]),
    "formats by name": lambda: WIDE.plot(style={"a": "--"}, color=["red", "green", "blue"]),
    "colours": lambda: WIDE.plot(color={"a": "red", "b": "green", "c": "blue"}),
    "logarithmic": lambda: WIDE.plot(logy=True),
    "dates": lambda: DAYS.plot(x_compat=True),
    "subplots": lambda: WIDE.plot(subplots=True),
    "groups of subplots": lambda: WIDE.plot(subplots=[("a", "c")]),
    "layout": lambda: WIDE.plot(subplots=True, layout=(2, 2), title=["1", "2", "3"]),
    "a layout that is open": lambda: WIDE.plot(subplots=True, layout=(-1, 2), sharey=True),
    "no legend": lambda: WIDE.plot(legend=False),
    "integers with gaps": lambda: pd.DataFrame({"n": pd.array([1, None, 3], dtype="Int64")}).plot(),
    "yes and no": lambda: pd.DataFrame({"n": [True, False, True], "m": [1, 2, 3]}).plot(include_bool=True),
    "density": lambda: MANY[["u", "v"]].plot.kde(ind=50),
    "narrow density": lambda: MANY["u"].plot.density(bw_method=0.3, ind=[-1, 0, 1]),
}


@pytest.mark.parametrize("name", LINES)
def test_lines(name):
    if "density" in name:
        pytest.importorskip("scipy")
    theirs, ours = map(charts, both(LINES[name]))
    assert len(ours) == len(theirs)
    for a, b in zip(theirs, ours):
        for (x, y, label), (x2, y2, label2) in zip(lines(a), lines(b), strict=True):
            np.testing.assert_allclose(x, x2)
            np.testing.assert_allclose(y, y2, rtol=1e-9)
            assert label == label2
        assert legend(a) == legend(b)
        assert words(a) == words(b)
        assert a.get_yscale() == b.get_yscale()


BARS = {
    "bar": lambda: WIDE.plot.bar(),
    "barh": lambda: WIDE.plot.barh(),
    "stacked": lambda: WIDE.plot.bar(stacked=True),
    "stacked down": lambda: SIGNS.plot.bar(stacked=True),
    "lying and stacked": lambda: SIGNS.plot.barh(stacked=True),
    "one column": lambda: WIDE.plot.bar(y="b"),
    "series": lambda: WIDE["a"].plot.bar(color=["red", "green", "blue", "black"]),
    "gaps": lambda: NUMBERED.plot.bar(),
    "width": lambda: WIDE.plot.bar(width=0.9),
    "errors": lambda: WIDE.plot.bar(yerr=0.3, capsize=3),
    "names that come twice": lambda: pd.Series([1, 2, 3], index=["a", "b", "a"]).plot.bar(),
    "subplots": lambda: WIDE.plot.bar(subplots=True),
    "histogram": lambda: MANY[["u", "v"]].plot.hist(bins=7, alpha=0.5),
    "histograms in front of each other": lambda: MANY[["u", "v"]].plot.hist(bins=7),
    "stacked histogram": lambda: MANY[["u", "v"]].plot.hist(stacked=True, bins=[-5, 0, 1, 5]),
    "histogram of a series": lambda: MANY["u"].plot.hist(density=True, range=(-1, 1)),
    "Series.hist": lambda: MANY["u"].hist(bins=5, legend=True),
    "Series.hist by": lambda: MANY["u"].hist(by=MANY["g"], bins=4),
    "DataFrame.hist": lambda: MANY.hist(bins=6),
    "DataFrame.hist of some": lambda: MANY.hist(column=["v", "u"], layout=(1, 2), sharey=True),
    "DataFrame.hist by": lambda: MANY.hist(column="v", by="g"),
}


@pytest.mark.parametrize("name", BARS)
def test_bars(name):
    theirs, ours = map(charts, both(BARS[name]))
    assert len(ours) == len(theirs)
    for a, b in zip(theirs, ours):
        lying = name in ("barh", "lying and stacked")
        if not lying:
            assert [s for _, s in bars(a)] == [s for _, s in bars(b)]
        else:
            ends = lambda ax: [
                sorted((p.get_x(), p.get_width()) for p in c.patches if p.get_width()) for c in _containers(ax)
            ]
            assert ends(a) == ends(b)
        assert legend(a) == legend(b) or name == "subplots"
        if "ist" not in name:
            side = "y" if lying else "x"
            read = lambda ax, side=side: [t.get_text() for t in getattr(ax, f"get_{side}ticklabels")()]
            assert read(a) == read(b) or a is not theirs[-1]  # only the last one of a column has them
        assert a.get_title() == b.get_title()


def _containers(ax):
    return ax.containers if hasattr(ax, "containers") else [a for a in ax._artists if hasattr(a, "patches")]


def test_areas_stand_on_each_other():
    ax = WIDE.plot.area(backend="vizers")
    assert legend(ax) == ["a", "b", "c"]
    assert ax.get_ylim()[0] == 0 and ax.get_ylim()[1] >= 10
    assert len(ax.lines) == 0
    ax = WIDE.plot.area(backend="vizers", stacked=False)
    assert [line.get_color() for line in ax.lines] == ["C0", "C1", "C2"]
    assert len(SIGNS.plot.area(backend="vizers").collections) == 3
    with pytest.raises(ValueError, match="both positive and negative"):
        pd.DataFrame({"a": [1, -1]}).plot.area(backend="vizers")


def test_boxes():
    theirs, ours = both(lambda: MANY[["u", "v"]].plot.box(return_type="dict"))
    for a, b in zip(theirs["medians"], ours["medians"], strict=True):
        assert a.get_ydata()[0] == pytest.approx(b.get_ydata()[0])
    theirs, ours = both(lambda: MANY.boxplot(column=["u", "v"], by="g", return_type="both"))
    assert list(theirs.index) == list(ours.index) == ["u", "v"]
    for a, b in zip(theirs, ours):
        assert a.ax.get_title() == b.ax.get_title() and b.ax.get_xlabel() == "g"
        for one, other in zip(a.lines["medians"], b.lines["medians"], strict=True):
            assert one.get_ydata()[0] == pytest.approx(other.get_ydata()[0])
    pd.options.plotting.backend = "vizers"
    axes = MANY.plot.box(column=["u", "v"], by="g")
    assert list(axes.index) == ["u", "v"]
    found = MANY.groupby("g")[["u", "v"]].boxplot()
    assert [ax.get_title() for ax in found] == ["p", "q", "r"]
    ax = MANY.groupby("g")[["u", "v"]].boxplot(subplots=False, rot=45)
    assert ax.get_xticklabels()[0].get_text() == "(p, u)"
    MANY[["u"]].plot.box(color={"boxes": "red", "medians": "black"}, vert=False).get_figure().savefig(
        io.BytesIO(), format="png"
    )
    with pytest.raises(ValueError, match="invalid key"):
        MANY[["u"]].plot.box(color={"box": "red"})


def test_points():
    theirs, ours = both(lambda: MANY.dropna().plot.scatter("u", "v", c="w", s="w", colormap="viridis"))
    points = theirs.collections[0], ours.collections[0]
    np.testing.assert_allclose(*(np.ma.filled(p.get_offsets(), np.nan) for p in points))
    np.testing.assert_allclose(*(np.ma.filled(p.get_array(), np.nan) for p in points))
    assert words(theirs) == words(ours) == ("u", "v", "")
    assert ours.collections[0].colorbar is not None
    pd.options.plotting.backend = "vizers"
    ax = MANY.plot.scatter(0, 1, c="g", colormap=None)
    assert ax.get_legend_handles_labels()[1] == ["p", "q", "r"] and len(ax.collections) == 3
    sizes = MANY.assign(g=MANY["g"].astype(pd.CategoricalDtype(["r", "q", "p"], ordered=True)))
    assert sizes.plot.scatter("u", "v", c="g").get_legend_handles_labels()[1] == ["r", "q", "p"]
    assert MANY.assign(g="red").plot.scatter("u", "v", c="g").get_legend() is None  # colours are colours
    MANY.plot.scatter("u", "v", color="red", xerr=0.1, yerr="w").get_figure().savefig(io.BytesIO(), format="png")
    with pytest.raises(ValueError, match="requires an x and y column"):
        MANY.plot.scatter(None, "v")
    with pytest.raises(ValueError, match="only be used for data frames"):
        MANY["u"].plot(kind="scatter")


def test_hexagons():
    theirs, ours = both(lambda: MANY.dropna().plot.hexbin("u", "v", gridsize=8, C="w", reduce_C_function=np.sum))
    numbers = [sorted(np.ma.compressed(ax.collections[0].get_array())) for ax in (theirs, ours)]
    np.testing.assert_allclose(numbers[0], numbers[1])
    assert words(ours) == ("u", "v", "")


def test_pies():
    shares = pd.DataFrame({"a": [1, 0, 3], "b": [2, 2, 1]}, index=["x", "y", "z"])
    pd.options.plotting.backend = "vizers"
    ax = shares.plot.pie(y="a", autopct="%.0f%%")
    assert [w.get_label() for w in ax.patches] == ["x", "", "z"] and ax.get_legend() is None
    axes = shares.plot.pie(subplots=True, labels=None)
    assert len(axes) == 2 and axes[0].get_legend() is not None
    with pytest.raises(ValueError, match="requires either y column"):
        shares.plot.pie()
    with pytest.raises(ValueError, match="negative"):
        (-shares).plot.pie(y="a")


def test_an_axis_at_the_right():
    theirs, ours = both(lambda: WIDE.plot(secondary_y=["b"]))
    assert legend(ours) == ["a", "c"] and ours._right.get_legend_handles_labels()[1] == ["b (right)"]
    assert len(ours._right.lines) == len(theirs.right_ax.lines) == 1
    _, ours = both(lambda: WIDE["a"].plot(secondary_y=True))
    assert ours is ours.get_figure().axes[1]


def test_where_it_draws():
    pd.options.plotting.backend = "vizers"
    _, (left, right) = plt.subplots(1, 2)
    assert WIDE.plot(ax=right) is right and not left.has_data()
    assert WIDE["a"].plot() is right  # a series goes on in the chart in use
    assert WIDE["a"].plot(ax=left) is left
    new = WIDE.plot(figsize=(3, 2), style="dark")
    assert new.get_figure().get_size_inches() == (3, 2) and new.get_figure()._core.style == "dark"
    axes = plt.subplots(3, 1)[1]
    assert list(WIDE.plot(subplots=True, ax=axes)) == list(axes.flat)
    with pytest.raises(ValueError, match="number of passed axes"):
        WIDE.plot(subplots=True, ax=axes.flat[:2])
    assert len(MANY.groupby("g")["u"].plot()) == 3


def test_what_is_written():
    pd.options.plotting.backend = "vizers"
    months = pd.Series([1, 2, 3], index=pd.date_range("2026-01-01", periods=3, freq="MS"))
    assert [t.get_text() for t in months.plot.bar().get_xticklabels()] == ["2026-01", "2026-02", "2026-03"]
    table = WIDE.plot(table=True, legend="reverse", grid=True, rot=30, fontsize=9, ylim=(0, 9), xticks=[0, 2])
    assert table.get_ylim() == (0, 9) and list(table.get_xticks()) == [0, 2] and len(table.tables) == 1
    periods = pd.Series([1, 2], index=pd.period_range("2026-01", periods=2, freq="M")).plot()
    assert periods.get_lines()[-1].get_xdata().tolist() == [20454, 20485]
    named = WIDE.rename_axis(columns="місто").plot()
    assert named.get_legend() is not None
    wide = pd.DataFrame(np.eye(2), columns=pd.MultiIndex.from_tuples([("a", 1), ("a", 2)]))
    assert legend(wide.plot()) == ["(a, 1)", "(a, 2)"]


def test_what_makes_no_sense():
    pd.options.plotting.backend = "vizers"
    for call, error, text in (
        (lambda: WIDE.plot(kind="bubble"), ValueError, "bubble"),
        (lambda: pd.DataFrame({"a": ["x"]}).plot(), TypeError, "no numeric data to plot"),
        (lambda: WIDE.plot(subplots=True, layout=(1, 2)), ValueError, "must be larger"),
        (lambda: WIDE.plot(title=["a", "b"]), ValueError, "subplots=True"),
        (lambda: WIDE.plot(subplots=[("a", "z")]), ValueError, "not found"),
        (lambda: WIDE.plot(wrong=1), TypeError, "wrong"),
        (lambda: WIDE.plot(yerr=np.ones((2, 4))), ValueError, "rows"),
    ):
        with pytest.raises(error, match=text):
            call()
