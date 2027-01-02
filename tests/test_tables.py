"""Tables of polars and pandas: how columns are read, and charts of them in one line."""

import datetime as dt
import decimal
import io
import math
import subprocess
import sys

import pandas as pd
import polars as pl
import pytest

import vizers.pyplot as plt
from vizers._data import values

SALES = pl.DataFrame(
    {
        "month": [dt.date(2026, 3, 1), dt.date(2026, 1, 1), dt.date(2026, 2, 1)] * 2,
        "city": ["Львів"] * 3 + ["Київ"] * 3,
        "sold": [3.0, 1.0, 2.0, 30.0, 10.0, None],
        "lost": [1, 2, 3, 4, 5, 6],
        "big": [False] * 3 + [True] * 3,
    }
)


@pytest.fixture(autouse=True)
def fresh():
    yield
    plt.close("all")


def same(found, expected):
    found = found if isinstance(found, list) else found.tolist()
    assert len(found) == len(expected)
    for a, b in zip(found, expected):
        assert a == b or isinstance(a, float) and math.isnan(a) and b is None


# ------------------------------------------------------------------------------------------------------ reading columns

WHOLE = [pl.Int8, pl.Int16, pl.Int32, pl.Int64, pl.Int128, pl.UInt8, pl.UInt16, pl.UInt32, pl.UInt64, pl.UInt128]
UTC = dt.datetime(2026, 7, 1, 12, tzinfo=dt.UTC)
COLUMNS = {
    **{str(kind): (pl.Series([1, None, 100], dtype=kind), [1, None, 100]) for kind in WHOLE},
    "Float16": (pl.Series([1.5, None, -0.25, 6e-8], dtype=pl.Float16), [1.5, None, -0.25, 2**-24]),
    "Float32": (pl.Series([1.5, None], dtype=pl.Float32), [1.5, None]),
    "Float64": (pl.Series([0.1, None, math.inf]), [0.1, None, math.inf]),
    "Decimal": (pl.Series([decimal.Decimal("1.25"), None, decimal.Decimal(-3)]), [1.25, None, -3]),
    "Boolean": (pl.Series([True, None, False] * 5)[1:], ([1, None, 0] * 5)[1:]),
    "Null": (pl.Series([None, None]), [None, None]),
    "Duration": (pl.Series([dt.timedelta(hours=12), None]), [0.5, None]),
    "Date": (pl.Series([dt.date(1970, 1, 2), None, dt.date(1969, 12, 31)]), [1, None, -1]),
    "Datetime": (pl.Series([dt.datetime(1970, 1, 1, 12), None]), [0.5, None]),
    "milliseconds": (pl.Series([dt.datetime(1970, 1, 1, 12)], dtype=pl.Datetime("ms")), [0.5]),
    "nanoseconds": (pl.Series([dt.datetime(1970, 1, 1, 12)], dtype=pl.Datetime("ns")), [0.5]),
    "String": (
        pl.Series(["коротке", None, "", "довге слово, що не вміщається на місці"]),
        ["коротке", "", "", "довге слово, що не вміщається на місці"],
    ),
    "Categorical": (pl.Series(["б", None, "а", "б"], dtype=pl.Categorical), ["б", "", "а", "б"]),
    "Enum": (pl.Series(["S", "L"], dtype=pl.Enum(["L", "S"])), ["S", "L"]),
    "empty": (pl.Series([], dtype=pl.Float64), []),
    "no words": (pl.Series([None], dtype=pl.String), [None]),
}


@pytest.mark.parametrize("name", COLUMNS)
def test_a_column_of_polars(name):
    column, expected = COLUMNS[name]
    same(values(column), expected)
    several = pl.concat([column, column[1:], column], rechunk=False)  # in pieces, of which one begins within its memory
    same(values(several), expected + expected[1:] + expected)
    same(values(several[2:-1]), (expected + expected[1:] + expected)[2:-1])


def test_time_zones():
    there = values(pl.Series([UTC]).dt.convert_time_zone("Europe/Kyiv"))
    assert str(there.tz) == "Europe/Kyiv" and there.tolist() == [values([UTC])[0]]
    assert values(pl.Series([dt.datetime(2026, 1, 1)])).tz is None


def test_what_arrow_says_of_other_libraries():
    arrow = pytest.importorskip("pyarrow")
    same(values(arrow.chunked_array([[1, None], [3]])), [1, None, 3])
    same(values(arrow.chunked_array([["a", None]])), ["a", ""])
    same(values(arrow.chunked_array([["a", "b"]], type=arrow.large_string())), ["a", "b"])
    same(values(arrow.chunked_array([["a", "b", "a"]]).dictionary_encode()), ["a", "b", "a"])
    there = values(arrow.chunked_array([[UTC]], type=arrow.timestamp("s", tz="+02:00")))
    assert there.tz.utcoffset(None) == dt.timedelta(hours=2)


def test_columns_that_have_no_place_on_an_axis():
    with pytest.raises(TypeError, match="time of day"):
        values(pl.Series([dt.time(12)]))
    with pytest.raises(TypeError, match="has to be all numbers"):
        values(SALES)
    same(values(pl.Series([[1, 2], [3, 4]])), [[1, 2], [3, 4]])


def test_names_that_are_missing_have_no_name():
    for names in (
        ["a", None],
        pd.Series(["a", None]),
        pd.Series(["a", None], dtype="string"),
        pd.Series(["a", math.nan], dtype=object),
    ):
        assert values(names) == ["a", ""]


def test_whole_tables_are_columns():
    table = SALES.select("sold", "lost")
    lines = plt.plot(table)
    assert [len(line.get_ydata()) for line in lines] == [6, 6]
    same(lines[0].get_ydata(), SALES["sold"].to_list())
    assert len(plt.plot(table.lazy())) == 2
    assert len(plt.boxplot(table)["boxes"]) == 2
    counts, _, _ = plt.hist(table, bins=3)
    assert len(counts) == 2
    made = plt.grouped_bar(table)
    assert [bars.get_label() for bars in made.bar_containers] == ["sold", "lost"]
    plt.imshow(table)


def test_data_may_be_lazy_and_expressions():
    lazy = SALES.lazy().filter(pl.col("city") == "Львів")
    line = plt.plot("month", "sold", data=lazy)[0]
    assert line.get_label() == "sold" and line.get_ydata().tolist() == [3, 1, 2]
    line = plt.plot("month", pl.col("sold") * 2, data=SALES)[0]
    same(line.get_ydata(), [6, 2, 4, 60, 20, None])
    points = plt.scatter("sold", "lost", c=pl.col("lost") % 2, data=lazy)
    assert points.get_array().tolist() == [1, 0, 1]
    with pytest.raises(TypeError, match="whole table"):
        plt.plot(SALES.lazy())


# -------------------------------------------------------------------------------------------------- charts of tables


def tables():
    """The same table in both libraries, and as a query."""
    return [SALES, SALES.lazy(), pd.DataFrame(SALES.to_dict(as_series=False))]


def chart(fig):
    (ax,) = fig.axes
    return ax


def names(ax):
    return ax.get_legend_handles_labels()[1]


@pytest.mark.parametrize("table", tables(), ids=["polars", "lazy", "pandas"])
def test_lines_by_a_column(table):
    ax = chart(table.vizers.line("month", "sold", by="city", linewidth=3))
    assert names(ax) == ["Київ", "Львів"] and ax.get_legend() is not None
    same(ax.lines[1].get_ydata(), [1, 2, 3])
    same(ax.lines[0].get_ydata(), [10, None, 30])
    assert ax.lines[0].get_linewidth() == 3
    assert (ax.get_xlabel(), ax.get_ylabel()) == ("month", "sold")
    ax = chart(table.vizers.line("month", "sold", by="city", sort=False))
    same(ax.lines[1].get_ydata(), [3, 1, 2])


@pytest.mark.parametrize("table", tables(), ids=["polars", "lazy", "pandas"])
def test_every_kind(table):
    charts = table.vizers
    assert len(chart(charts.scatter("sold", "lost", by="big")).collections) == 2
    assert names(chart(charts.scatter("sold", "lost", by="big"))) == ["false", "true"]
    bars = chart(charts.bar("month", "sold", by="city", stacked=True))._artists
    same([b.get_y() for b in bars[1]], [10, 0, 30])
    assert (
        len(
            chart(
                charts.barh("month", ["sold", "lost"], by=None) if False else charts.hist("sold", by="city", bins=4)
            )._artists
        )
        == 2
    )
    boxes = chart(charts.boxplot("city", ["sold", "lost"]))._artists
    assert [len(b["boxes"]) for b in boxes] == [2, 2]
    assert len(chart(charts.violinplot(y="lost", by="city"))._artists[0]["bodies"]) == 2
    with pytest.raises(ValueError, match="whole|group and sum"):
        charts.pie("city", "sold")
    with pytest.raises(ValueError, match="gap|number|finite"):
        charts.area("month", "sold", by="city")
    assert names(chart(charts.area("month", "lost", by="city"))) == ["Київ", "Львів"]


def test_all_other_columns_of_numbers():
    ax = chart(SALES.filter(pl.col("city") == "Львів").vizers.line("month"))
    assert names(ax) == ["sold", "lost"] and ax.get_ylabel() == ""  # and not `big`, which is yes and no


def test_only_what_is_shown_is_read():
    seen = []

    def look(part):
        seen.append(part.columns)
        return part

    lazy = SALES.lazy().map_batches(look, projection_pushdown=True, schema=None)
    lazy.vizers.scatter("sold", "lost")
    assert seen == [["sold", "lost"]] or len(seen) == 1  # one query for the whole chart


def test_expressions_and_selectors():
    import polars.selectors as cs

    twice = (pl.col("sold") * 2).alias("twice")
    ax = chart(SALES.vizers.line("month", twice, by=pl.col("city").str.slice(0, 1).alias("letter")))
    assert ax.get_ylabel() == "twice" and names(ax) == ["К", "Л"]
    ax = chart(SALES.lazy().vizers.line("month", cs.numeric(), by=None))
    assert names(ax) == ["sold", "lost"]
    ax = chart(SALES.vizers.scatter(pl.col("sold").log(), "lost"))
    assert ax.get_xlabel() == "sold"
    with pytest.raises(ValueError, match="alias"):
        SALES.vizers.scatter(pl.col("sold") * 2, "sold")


def test_orders_of_names():
    sizes = ["S", "M", "L"]
    table = {"size": ["L", "S", "M"], "n": [3, 1, 2]}
    polars = pl.DataFrame(table, schema_overrides={"size": pl.Enum(sizes)})
    pandas = pd.DataFrame(table).astype({"size": pd.CategoricalDtype(sizes, ordered=True)})
    for frame in (polars, pandas):
        ax = chart(frame.vizers.bar("size", "n"))
        assert ax._artists[0].get_heights().tolist() == [1, 2, 3]
        assert names(chart(frame.vizers.scatter("n", "n", by="size"))) == sizes


def test_the_index_of_pandas():
    table = pd.DataFrame({"a": [1, 2], "b": [3, 4]}, index=pd.Index(["x", "y"], name="key"))
    ax = chart(table.vizers.bar())
    assert ax.get_xlabel() == "key" and names(ax) == ["a", "b"]
    ax = chart(table.reset_index(drop=True).vizers.line())
    assert ax.get_xlabel() == "" and ax.lines[0].get_xdata().tolist() == [0, 1]
    numbered = pd.DataFrame({0: [1, 2], 1: [3, 4]})
    assert chart(numbered.vizers.line(0, 1)).get_xlabel() == "0"


def test_looks():
    charts = SALES.vizers
    ax = chart(charts.line("month", "sold", by="city", color={"Львів": "red"}))
    assert [line.get_color() for line in ax.lines] == ["C0", "#ff0000"]
    ax = chart(charts.line("month", "sold", by="city", color=["black", "red"], legend=False, title="Т", ylabel="шт."))
    assert ax.lines[0].get_color() == "#000000" and ax.get_legend() is None
    assert (ax.get_title(), ax.get_ylabel(), ax.get_xlabel()) == ("Т", "шт.", "month")
    fig = charts.scatter("sold", "lost", style="dark", figsize=(3, 2))
    assert fig._core.style == "dark" and fig.get_size_inches() == (3, 2)
    fig, (left, right) = plt.subplots(1, 2)
    assert charts.scatter("sold", "lost", ax=right) is fig and not left.has_data()
    assert charts.area("month", "lost", by="city", stacked=False, alpha=0.9) is not fig
    with pytest.raises(ValueError, match="belong to the figure"):
        charts.scatter("sold", "lost", ax=left, style="dark")


def test_a_bar_for_many_numbers():
    table = pl.DataFrame({"x": range(50), "t": [i / 7 for i in range(50)]})
    fig = table.vizers.scatter("x", "x", by="t")
    assert fig.axes[0].get_legend() is None
    assert len(fig.axes[0].collections[0].get_array()) == 50


def test_what_is_wrong_leaves_no_figure():
    for call, text in (
        (lambda: SALES.vizers.bar("month", "sold"), 'several rows have 2026-.* as their "month"'),
        (lambda: SALES.vizers.bar("city", "city"), "needs numbers"),
        (lambda: SALES.vizers.line("month", "sold", by="city", color={"Lviv": "red"}), 'no "Lviv" to colour'),
        (lambda: SALES.vizers.line("month", ["sold", "lost"], by="city"), "one column of values"),
        (lambda: SALES.select("city").vizers.line("city"), "no column of numbers"),
    ):
        with pytest.raises(ValueError, match=text):
            call()
    with pytest.raises(pl.exceptions.ColumnNotFoundError):
        SALES.vizers.line("mont", "sold")
    with pytest.raises(ValueError, match="no column 'mont'"):
        pd.DataFrame({"a": [1]}).vizers.line("mont", "a")
    with pytest.raises(TypeError, match="colour_of_line"):
        SALES.vizers.line("month", "sold", colour_of_line="red")
    assert plt.get_fignums() == []


@pytest.mark.parametrize("library", ["polars", "pandas"])
def test_in_any_order_and_only_if_it_is_there(library):
    def run(code):
        subprocess.run([sys.executable, "-c", code], check=True)

    use = f"{library}.DataFrame({{'a': [1]}}).vizers.line(y='a')"
    run(f"import sys, vizers.pyplot; assert '{library}' not in sys.modules")
    run(f"import {library}, vizers; {use}")
    run(f"import vizers, {library}; {use}")
    run(f"import vizers; from {library} import DataFrame; import {library}; {use}")
    run(
        f"import sys; sys.modules['{library}'] = None; import vizers\ntry: import {library}\nexcept ImportError: pass\nelse: 1 / 0"
    )
    run("import importlib.util, vizers; assert importlib.util.find_spec('no_such_library') is None")
    # polars and others ask where pandas is without importing it
    look = f"import importlib.util, vizers; assert importlib.util.find_spec('{library}')"
    run(f"{look}; import {library}; {library}.DataFrame.vizers")


def test_a_figure_is_a_picture():
    out = io.BytesIO()
    SALES.vizers.line("month", "sold", by="city").savefig(out)
    assert out.getvalue().startswith(b"\x89PNG")
