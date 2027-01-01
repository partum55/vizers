"""What data may be: values hidden by a mask, and the names of columns of a table."""

import datetime as dt
import io

import matplotlib as mpl
import matplotlib.pyplot as mplt
import numers as nm
import numpy as np
import pandas as pd
import pytest
from matplotlib.axes import Axes as TheirAxes
from mpl_toolkits.mplot3d import Axes3D as TheirAxes3D

import vizers.pyplot as plt
from vizers import _table

r = np.random.default_rng(1)
X, Y = np.arange(12.0), np.abs(r.normal(4, 1, 12)) + 0.5
CELLS = r.random((6, 7)) + 0.1
GX, GY = np.meshgrid(np.arange(7.0), np.arange(6.0))
HIDDEN = np.isin(np.arange(12), [3, 7])
HIDDEN_CELLS = np.zeros((6, 7), bool)
HIDDEN_CELLS[2, 3] = HIDDEN_CELLS[5, 0] = True


@pytest.fixture(autouse=True)
def fresh():
    mpl.rcdefaults()
    yield
    plt.close("all")
    mplt.close("all")


def drawn(draw, projection=None):
    fig = plt.figure(figsize=(3, 2))
    draw(fig.add_subplot(projection=projection))
    out = io.BytesIO()
    fig.savefig(out, format="png", dpi=80)
    plt.close(fig)
    return out.getvalue()


MASKED = {
    "plot": lambda ax, y, z: ax.plot(X, y),
    "plot of x": lambda ax, y, z: ax.plot(y, X),
    "step": lambda ax, y, z: ax.step(X, y),
    "scatter": lambda ax, y, z: ax.scatter(X, y),
    "scatter c": lambda ax, y, z: ax.scatter(X, X, c=y),
    "scatter s": lambda ax, y, z: ax.scatter(X, X, s=y * 9),
    "bar": lambda ax, y, z: ax.bar(X, y),
    "barh": lambda ax, y, z: ax.barh(X, y),
    "stem": lambda ax, y, z: ax.stem(X, y),
    "fill_between": lambda ax, y, z: ax.fill_between(X, y),
    "errorbar": lambda ax, y, z: ax.errorbar(X, y, yerr=0.3),
    "errorbar yerr": lambda ax, y, z: ax.errorbar(X, X, yerr=y),
    "hist": lambda ax, y, z: ax.hist(y),
    "hist of two": lambda ax, y, z: ax.hist([y, Y]),
    "hist2d": lambda ax, y, z: ax.hist2d(X, y),
    "hexbin": lambda ax, y, z: ax.hexbin(X, y, gridsize=6),
    "boxplot": lambda ax, y, z: ax.boxplot(z),
    "violinplot": lambda ax, y, z: ax.violinplot(z),
    "imshow": lambda ax, y, z: ax.imshow(z),
    "pcolormesh": lambda ax, y, z: ax.pcolormesh(z),
    "contour": lambda ax, y, z: ax.contour(z),
    "contourf": lambda ax, y, z: ax.contourf(z),
    "quiver": lambda ax, y, z: ax.quiver(GX, GY, z, CELLS),
    "barbs": lambda ax, y, z: ax.barbs(GX, GY, z * 40, CELLS),
    "streamplot": lambda ax, y, z: ax.streamplot(GX, GY, z + 1, CELLS),
    "hlines": lambda ax, y, z: ax.hlines(y, 0, 1),
    "eventplot": lambda ax, y, z: ax.eventplot(y),
    "tripcolor": lambda ax, y, z: ax.tripcolor(X, Y, y),
    "3d plot": lambda ax, y, z: ax.plot(X, X, y),
    "3d scatter": lambda ax, y, z: ax.scatter(X, Y, y),
    "3d plot_surface": lambda ax, y, z: ax.plot_surface(GX, GY, z),
    "3d plot_wireframe": lambda ax, y, z: ax.plot_wireframe(GX, GY, z),
    "3d contour": lambda ax, y, z: ax.contour(GX, GY, z),
}


@pytest.mark.parametrize("name", MASKED)
def test_what_a_mask_hides_is_a_gap(name):
    draw, space = MASKED[name], "3d" if name.startswith("3d") else None
    gaps = drawn(lambda ax: draw(ax, np.where(HIDDEN, np.nan, Y), np.where(HIDDEN_CELLS, np.nan, CELLS)), space)
    masked = drawn(lambda ax: draw(ax, np.ma.array(Y, mask=HIDDEN), np.ma.array(CELLS, mask=HIDDEN_CELLS)), space)
    ours = [nm.ma.array(nm.asarray(v), mask=nm.asarray(m)) for v, m in ((Y, HIDDEN), (CELLS, HIDDEN_CELLS))]
    assert drawn(lambda ax: draw(ax, Y, CELLS), space) != masked
    assert drawn(lambda ax: draw(ax, *ours), space) == masked
    if name != "eventplot":  # a gap among events is a row without one more event
        assert gaps == masked


def test_masks_of_whole_numbers_dates_and_names():
    assert np.isnan(plt.plot(np.ma.array([1, 4, 2, 5], mask=[0, 1, 0, 0]))[0].get_ydata()[1])
    assert plt.plot(np.ma.array([1, 4, 2, 5]))[0].get_ydata().tolist() == [1, 4, 2, 5]  # nothing is hidden
    days = np.arange("2026-01-01", "2026-01-05", dtype="datetime64[D]")
    plt.figure()
    plt.plot(np.ma.array(days, mask=[0, 0, 1, 0]), range(4))
    low, high = plt.xlim()
    assert low < 20454 and high > 20457
    plt.figure()
    plt.plot([0, 1, 2], np.ma.array([3.0, None, 5.0], mask=[0, 1, 0], dtype=object))
    plt.figure()
    bars = plt.bar(["a", "b", "c"], np.ma.masked_greater([1.0, 9.0, 3.0], 5))
    assert np.isnan(bars[1].get_height()) and bars[2].get_height() == 3


def test_statistics_leave_out_what_is_hidden():
    hidden = np.ma.array(np.r_[Y, 500.0], mask=np.r_[HIDDEN, True])
    counts, edges, _ = plt.hist(hidden, bins=5)
    wanted = np.histogram(Y[~HIDDEN], bins=5)
    assert np.allclose(counts, wanted[0]) and np.allclose(edges, wanted[1])
    found = plt.boxplot(hidden)["medians"][0].get_ydata()
    theirs = mplt.figure().add_subplot().boxplot(hidden)["medians"][0].get_ydata()
    assert np.allclose(found, theirs) and np.isclose(theirs[0], np.median(Y[~HIDDEN]))


# ------------------------------------------------------------------------------------------------------------ data=

TABLE = pd.DataFrame({"a": X, "b": Y, "c": Y[::-1].copy(), "size": Y * 9, "ink": ["red", "blue"] * 6, "on": ~HIDDEN})
GRID = {
    "gx": GX,
    "gy": GY,
    "u": CELLS,
    "v": CELLS[::-1].copy(),
    "spans": [(0, 2), (3, 1)],
    "rows": (1, 2),
    "b": Y,
    "c": Y[::-1].copy(),
}
DATA = {
    "acorr": ("b",),
    "angle_spectrum": ("b",),
    "bar": ("a", "b"),
    "barbs": ("gx", "gy", "u", "v"),
    "barh": ("a", "b"),
    "boxplot": ("b",),
    "broken_barh": ("spans", "rows"),
    "cohere": ("b", "c"),
    "contour": ("gx", "gy", "u"),
    "contourf": ("gx", "gy", "u"),
    "csd": ("b", "c"),
    "ecdf": ("b",),
    "errorbar": ("a", "b", "c"),
    "eventplot": ("b",),
    "fill_between": ("a", "b", "c", "on"),
    "fill_betweenx": ("a", "b", "c", "on"),
    "hexbin": ("a", "b", "c"),
    "hist": ("b",),
    "hist2d": ("a", "b"),
    "hlines": ("b", "a", "c"),
    "imshow": ("u",),
    "magnitude_spectrum": ("b",),
    "pcolor": ("u",),
    "pcolorfast": ("u",),
    "pcolormesh": ("gx", "gy", "u"),
    "phase_spectrum": ("b",),
    "pie": ("b",),
    "psd": ("b",),
    "quiver": ("gx", "gy", "u", "v"),
    "scatter": ("a", "b", "size", "ink"),
    "specgram": ("b",),
    "stackplot": ("a", "b", "c"),
    "stairs": ("b",),
    "stem": ("a", "b"),
    "streamplot": ("gx", "gy", "u", "v"),
    "violinplot": ("b",),
    "vlines": ("a", "b", "c"),
    "xcorr": ("b", "c"),
    "plot": ("a", "b", "r--"),
    "fill": ("a", "b", "g"),
    "step": ("a", "b"),
    "loglog": ("a", "b"),
    "semilogx": ("a", "b"),
    "semilogy": ("a", "b"),
}
MORE = {"psd": {"NFFT": 8}, "cohere": {"NFFT": 4}, "csd": {"NFFT": 8}, "specgram": {"NFFT": 8, "noverlap": 2}}


@pytest.mark.parametrize("name", DATA)
def test_names_of_columns_stand_for_the_columns(name):
    args, more = DATA[name], MORE.get(name, {})
    table = (
        TABLE if all(a in TABLE or len(a) > 1 or a == "g" for a in args) and not {"u", "spans"} & set(args) else GRID
    )
    columns = [table[a] if a in table else a for a in args]  # noqa: SIM401  a DataFrame is not a dict
    handles = []

    def by_name(ax):
        getattr(ax, name)(*args, data=table, **more)
        handles.extend(ax.get_legend_handles_labels()[1])

    def by_column(ax):
        getattr(ax, name)(*[c if isinstance(c, (str, list, tuple)) else np.asarray(c) for c in columns], **more)

    assert drawn(by_name) == drawn(by_column)
    theirs = mplt.figure().add_subplot()
    getattr(theirs, name)(*args, data=table, **more)
    assert handles == theirs.get_legend_handles_labels()[1]


def _of_matplotlib(cls):
    """Names and the label of each chart as matplotlib's decorator has them."""
    found = {}
    for name in dir(cls):
        inner = getattr(cls, name)
        while hasattr(inner, "__wrapped__") and "replace_names" not in inner.__code__.co_freevars:
            inner = inner.__wrapped__
        code = getattr(inner, "__code__", None)
        if code is not None and "replace_names" in code.co_freevars:
            cells = dict(zip(code.co_freevars, (c.cell_contents for c in inner.__closure__), strict=True))
            names = cells["replace_names"]
            found[name] = (None if names is None else set(names), cells["label_namer"])
    return found


def test_the_same_arguments_may_be_names_as_in_matplotlib():
    ours = {k: (None if names is None else set(names), label) for k, (names, label) in _table.CHARTS.items()}
    theirs = _of_matplotlib(TheirAxes)
    assert ours.pop("barh") == theirs["bar"]  # matplotlib's `barh` hands all that it was given to `bar`
    assert ours == theirs
    ours = {k: (None if names is None else set(names), label) for k, (names, label) in _table.CHARTS_3D.items()}
    space = {k: v for k, v in _of_matplotlib(TheirAxes3D).items() if k in ours or v != theirs.get(k)}
    assert ours == space


def test_names_in_space_and_around_a_middle():
    cells = {"x": GX, "y": GY, "z": CELLS}
    for name in ("contour", "contourf"):
        named = drawn(lambda ax, name=name: getattr(ax, name)("x", "y", "z", data=cells), "3d")
        assert named == drawn(lambda ax, name=name: getattr(ax, name)(GX, GY, CELLS), "3d")
    for name in ("scatter", "stem", "errorbar"):
        named = drawn(lambda ax, name=name: getattr(ax, name)("a", "b", "c", data=TABLE), "3d")
        assert named == drawn(lambda ax, name=name: getattr(ax, name)(X, Y, Y[::-1]), "3d")
    assert drawn(lambda ax: ax.plot("a", "b", data=TABLE), "polar") == drawn(lambda ax: ax.plot(X, Y), "polar")
    assert drawn(lambda ax: ax.bar("a", "b", data=TABLE), "polar") == drawn(lambda ax: ax.bar(X, Y), "polar")


def test_what_plot_says_of_a_table():
    (line,) = plt.plot("b", "r--", data=TABLE)
    assert line.get_label() == "b" and line.get_color() == "#ff0000"
    (line,) = plt.plot("a", "b", "", data=TABLE, label="mine")
    assert line.get_label() == "mine"
    with pytest.warns(RuntimeWarning, match="could be a format"):  # "b" is blue too
        (line,) = plt.plot("a", "b", data=TABLE)
    assert line.get_label() == "b" and line.get_ydata().tolist() == Y.tolist()
    with pytest.raises(ValueError, match="one line in a call"):
        plt.plot("a", "b", "a", "c", data=TABLE)
    (line,) = plt.plot([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12], "size", data=TABLE)  # a list beside a name
    assert line.get_label() == "size"


KINDS = [
    "bool",
    "int8",
    "int16",
    "int32",
    "int64",
    "uint8",
    "uint16",
    "uint32",
    "uint64",
    "float16",
    "float32",
    "float64",
]
KINDS += ["datetime64[D]", "datetime64[s]", "datetime64[ns]", "timedelta64[h]"]


@pytest.mark.parametrize("kind", KINDS)
def test_arrays_of_every_kind(kind):
    """Of numers as of NumPy, and as the same numbers in a list."""
    row = np.array([0, 1, 1, 0, 1, 0]).astype(kind)
    ours = nm.asarray(row)
    assert str(ours.dtype) == str(row.dtype)
    charts = [lambda ax, y: ax.plot(y), lambda ax, y: ax.scatter(range(6), y)]
    if row.dtype.kind not in "mM":
        charts.append(lambda ax, y: ax.imshow(y.reshape(2, 3)))
        assert plt.plot(ours)[0].get_ydata().tolist() == [0, 1, 1, 0, 1, 0]
    if row.dtype.kind == "M":
        charts.append(lambda ax, y: ax.bar(y[:2], [1, 2]))
    else:
        charts.append(lambda ax, y: ax.bar(range(6), y))
    for draw in charts:
        picture = drawn(lambda ax, draw=draw: draw(ax, ours))
        assert picture == drawn(lambda ax, draw=draw: draw(ax, row))
        masks = (nm.ma.array(ours, mask=False), np.ma.array(row, mask=False))
        for masked in masks:  # a mask that hides nothing changes nothing
            assert picture == drawn(lambda ax, draw=draw, masked=masked: draw(ax, masked))


@pytest.mark.parametrize("module", [np.ma, nm.ma])
def test_hidden_values_in_a_list(module):
    found = plt.plot([1, module.masked, 3])[0].get_ydata().tolist()
    assert found[0] == 1 and np.isnan(found[1]) and found[2] == 3


def test_columns_of_pandas_and_polars_with_gaps():
    columns = [pd.Series([1, None, 3], dtype=kind) for kind in ("Int64", "Float64", "float64", "category")]
    columns.append(pd.Series([True, None, True], dtype="boolean"))
    polars = pytest.importorskip("polars")
    columns += [polars.Series(v) for v in ([1, None, 3], [1.5, None, 3.0], [True, None, True])]
    for column in columns:
        found = plt.plot(column)[0].get_ydata().tolist()
        assert np.isnan(found[1]) and found[0] >= 1 and found[2] >= 1
    days = [dt.date(2026, 1, 1), None, dt.date(2026, 1, 3)]
    for column in (pd.Series(pd.to_datetime(days)), polars.Series(days)):
        plt.figure()
        plt.plot(column, [1, 2, 3])
        assert plt.xlim()[0] > 20000


def test_tables_of_other_kinds():
    polars = pytest.importorskip("polars")
    table = polars.DataFrame({"when": ["a", "b", "c"], "much": [1.0, 2.0, 4.0]})
    bars = plt.bar("when", "much", data=table)
    assert [b.get_height() for b in bars] == [1, 2, 4]
    fields = np.array([(1, 2.0), (2, 3.0)], dtype=[("x", "i8"), ("much", "f8")])
    assert plt.scatter("x", "much", data=fields).get_offsets().tolist() == [[1, 2], [2, 3]]
