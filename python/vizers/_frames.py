"""Charts of tables in one line: `df.vizers.line("month", "sales", by="city")`.

Every DataFrame of polars and pandas has this `.vizers` once both libraries are imported, in any order; vizers imports neither. Which
rows belong together, and what is written where, is in the core.
"""

import sys

from ._artist import Artist, BarContainer, Line2D, PathCollection, take
from ._data import colors, values
from ._moments import Dates
from ._stats import BoxPlot, PolyCollection, ViolinPlot, Wedge, _Bodies

_KINDS = {
    "line": Line2D,
    "points": PathCollection,
    "area": PolyCollection,
    "bars": BarContainer,
    "boxes": BoxPlot,
    "violins": ViolinPlot,
    "wedge": Wedge,
    "words": Artist,
}


class _Polars:
    """What a chart asks of a table of polars, lazy or not. Its columns may be expressions too."""

    def __init__(self, table):
        self._table = table

    def columns(self, x, y, by):
        """The columns of each role as a list of names and values, all from one query."""
        import polars as pl

        table, roles = self._table, {"x": x, "y": y, "by": by}
        roles = {k: v if isinstance(v, (list, tuple)) else [v] for k, v in roles.items() if v is not None}
        plain = all(isinstance(v, str) for role in roles.values() for v in role)
        if plain:
            if y is not None:  # only what the chart shows is read
                table = table.select(list(dict.fromkeys(v for role in roles.values() for v in role)))
            table = table.collect() if isinstance(table, pl.LazyFrame) else table
            found = {k: list(role) for k, role in roles.items()}
            return {name: table[name] for name in table.columns}, found
        query = table.select(**{k: pl.struct(role) for k, role in roles.items()})
        rest = [] if y is not None else [pl.struct(pl.all()).alias("y")]
        query = query if not rest else table.select(*(pl.struct(role).alias(k) for k, role in roles.items()), *rest)
        query = query.collect() if isinstance(query, pl.LazyFrame) else query
        columns, found = {}, {}
        for role in query.columns:
            part = query[role].struct.unnest()
            found[role] = part.columns
            for name in part.columns:
                if name in columns and not columns[name].equals(part[name]):
                    if role == "y" and y is None:  # all of the table: what is shown already is not shown again
                        continue
                    raise ValueError(f"two different columns are named {name!r}: give one another name with .alias()")
                columns[name] = part[name]
        if y is None:
            found.pop("y")
        return columns, found

    @staticmethod
    def about(column):
        """Whether it is yes and no, and the order of its names."""
        import polars as pl

        order = column.dtype.categories.to_list() if isinstance(column.dtype, pl.Enum) else None
        return column.dtype == pl.Boolean, order


class _Pandas:
    """The same of a table of pandas. Without `x` it is the index."""

    def __init__(self, table):
        self._table = table

    def columns(self, x, y, by):
        table, columns, found = self._table, {}, {}
        for role, given in (("x", x), ("y", y), ("by", by)):
            if given is None:
                continue
            given = given if isinstance(given, list) else [given]
            for name in given:
                if name not in table.columns:
                    raise ValueError(f"the table has no column {name!r}: it has {', '.join(map(repr, table.columns))}")
                columns[str(name)] = table[name]
            found[role] = [str(name) for name in given]
        if y is None:
            columns = {str(name): table[name] for name in table.columns} | columns
        return columns, found

    def index(self):
        """What stands along `x` by itself, if it says more than the number of the row."""
        index = self._table.index
        plain = index.name is None and type(index).__name__ == "RangeIndex" or index.nlevels > 1
        return None if plain else ("" if index.name is None else str(index.name), index.to_series())

    @staticmethod
    def about(column):
        order = None
        if getattr(column.dtype, "ordered", False):
            order = [str(name) for name in column.cat.categories]
        return getattr(column.dtype, "kind", "") == "b", order


def _one_row(name, column):
    found = values(column)
    if not isinstance(found, (list, Dates)):
        found = found.reshape(-1) if found.ndim == 1 else found
    if getattr(found, "ndim", 1) != 1:
        raise TypeError(f"{name!r} holds lists, which have no place in a chart: take them apart first")
    return found


class Charts:
    """Charts of a table: `df.vizers.line("month", "sales", by="city")`.

    `x` and `y` are names of columns, and with polars expressions too; several `y` are several series. `by` parts the rows into
    groups, each with its colour and its name in the legend. Each function gives the figure, which a notebook shows and
    `savefig` writes.

    All of them take `ax=` to draw into a chart that there is, and `style`, `figsize`, `title`, `xlabel`, `ylabel`, `legend`, and
    `color`: one, one for each group, or a dict of them by the names of the groups. Anything else is for what is drawn, such as
    `linewidth=3` or `alpha=0.5`.
    """

    def __init__(self, table):
        self._table = table

    def _source(self):
        return (_Pandas if type(self._table).__module__.startswith("pandas") else _Polars)(self._table)

    def _draw(self, kind, x, y, by, options, given):
        from . import pyplot

        new = {k: given.pop(k) for k in ("style", "figsize") if k in given}
        words = {k: given.pop(k) for k in ("title", "xlabel", "ylabel") if given.get(k) is not None}
        ax, color = given.pop("ax", None), given.pop("color", None)
        if ax is not None and new:
            raise ValueError(f"{' and '.join(new)} belong to the figure, and this one is there already")
        if given.get("legend") is not None:
            options["legend"] = bool(given["legend"])
        given.pop("legend", None)
        if isinstance(color, dict):
            options["colors_of"] = [(str(group), colors(one)[0]) for group, one in color.items()]
        elif color is not None:
            one, each = colors(color)
            options["colors"] = [one] if each is None else each
        source = self._source()
        columns, roles = source.columns(x, y, by)
        table = [(name, _one_row(name, column), *source.about(column)) for name, column in columns.items()]
        (x,), (by,) = (roles.get(role, [None]) for role in ("x", "by"))
        if x is None and kind in ("line", "scatter", "area", "bar", "barh") and isinstance(source, _Pandas):
            index = source.index()
            if index is not None:
                x, column = index
                x = x if x not in columns else f"{x} "
                table.append((x, _one_row("the index", column), *source.about(column)))
        fig = None
        if ax is None:
            fig, ax = pyplot.subplots(**new)
        try:
            self._put(ax, kind, table, x, roles.get("y"), by, options, given)
            for name, text in words.items():
                getattr(ax, f"set_{name}")(text)
        except BaseException:
            if fig is not None:
                pyplot.close(fig)
            raise
        return ax.figure

    @staticmethod
    def _put(ax, kind, table, x, y, by, options, given):
        made, legend = ax.figure._core.chart_of_table(ax._index, table, kind, x, y, by, options)
        artists, both = [], {what for _, what, _, _ in made}
        for index, what, label, count in made:
            cls = _KINDS[what]
            artist = cls.__new__(cls)
            artist.axes, artist.figure, artist._index = ax, ax.figure, index
            artist._label = label
            if isinstance(artist, _Bodies):
                artist._count, artist._lying = count, False
            # An area with a line over it takes only what both can have.
            look = {} if what == "words" or what == "area" and "line" in both else given
            artists.append((artist, take(kind, look, cls._keys)))
        for artist, look in artists:
            ax._dress(artist, look)
        ax.figure._core.settle(ax._index)
        if legend is not None and ax._legend is None:
            ax.legend(title=legend or None)

    def line(self, x=None, y=None, by=None, *, sort=True, **given):
        """Lines from left to right; `sort=False` joins the points as the rows follow."""
        return self._draw("line", x, y, by, {"in_order": not sort}, given)

    def scatter(self, x=None, y=None, by=None, **given):
        """Points. By a column with many different numbers they are shades, with a bar that says which is which."""
        return self._draw("scatter", x, y, by, {}, given)

    def area(self, x=None, y=None, by=None, *, stacked=True, **given):
        """Areas on each other, or with `stacked=False` over each other."""
        return self._draw("area", x, y, by, {"stacked": bool(stacked)}, given)

    def bar(self, x=None, y=None, by=None, *, stacked=False, **given):
        """Bars, those of several groups beside each other or `stacked`."""
        return self._draw("bar", x, y, by, {"stacked": bool(stacked)}, given)

    def barh(self, y=None, x=None, by=None, *, stacked=False, **given):
        """Bars that lie: the names `y` at the left, from the first one down, and the values `x` across."""
        return self._draw("barh", y, x, by, {"stacked": bool(stacked)}, given)

    def hist(self, x=None, by=None, *, bins=10, density=False, stacked=False, **given):
        """How often values are in each of some bins. Names are counted one by one."""
        options = {"bins": bins, "density": bool(density), "stacked": bool(stacked)}
        return self._draw("hist", None, x, by, options, given)

    def boxplot(self, x=None, y=None, by=None, **given):
        """A box for each name in `x`, or for each column of values."""
        return self._draw("boxplot", x, y, by, {}, given)

    def violinplot(self, x=None, y=None, by=None, **given):
        """A violin for each name in `x`, or for each column of values."""
        return self._draw("violinplot", x, y, by, {}, given)

    def pie(self, names, values, **given):
        """Shares of a whole, with their names and percents."""
        return self._draw("pie", names, values, None, {}, given)


def to_polars(polars):
    """Gives the tables of polars `.vizers`, by its own way for that."""
    for cls, register in (
        (polars.DataFrame, polars.api.register_dataframe_namespace),
        (polars.LazyFrame, polars.api.register_lazyframe_namespace),
    ):
        if not hasattr(cls, "vizers"):
            register("vizers")(Charts)


def to_pandas(pandas):
    """The same for pandas."""
    if not hasattr(pandas.DataFrame, "vizers"):
        pandas.api.extensions.register_dataframe_accessor("vizers")(Charts)


_WAITING = {"polars": to_polars, "pandas": to_pandas}


class _Watch:
    """Sees the first import of a library that is not there yet, and gives its tables `.vizers` when it is done."""

    @staticmethod
    def find_spec(name, path=None, target=None):
        if name not in _WAITING:
            return None
        others = (getattr(finder, "find_spec", None) for finder in sys.meta_path if finder is not _Watch)
        spec = next((found for find in others if find and (found := find(name, path, target))), None)
        if spec is not None and spec.loader is not None:
            run = spec.loader.exec_module

            def exec_module(module):  # who only asks where the library is never comes here, and goes on waiting for it
                run(module)
                if module.__name__ == name and (give := _WAITING.pop(name, None)):
                    give(module)

            spec.loader.exec_module = exec_module
        return spec


def to_all():
    """Gives it to the tables of the libraries that are there already, and to those that come later. None is imported for it."""
    for name in list(_WAITING):
        library = sys.modules.get(name)
        if hasattr(library, "DataFrame"):  # and not in the middle of its own import
            _WAITING.pop(name)(library)
    if _WAITING:
        sys.meta_path.insert(0, _Watch)
