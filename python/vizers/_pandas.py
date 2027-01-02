"""What `pandas.options.plotting.backend = "vizers"` draws with: `df.plot()`, `df.hist()` and `df.boxplot()`.

pandas finds it by the entry point in `pyproject.toml`. The arguments and the numbers are those of pandas with matplotlib, and the
look is that of vizers. Nothing here is imported before pandas is.
"""

import collections

import numpy as np
import pandas as pd
from pandas.api import types

from . import _vizers, pyplot, style
from ._data import numbers
from .colors import get_cmap, is_color_like

_KINDS = ("line", "bar", "barh", "hist", "box", "kde", "area", "pie", "scatter", "hexbin")
_BESIDE = 0.08  # between two bars of a group, and between two groups, in widths of a bar
_BETWEEN = 1.5

BP = collections.namedtuple("BP", ["ax", "lines"])


def plot(data, kind="line", x=None, y=None, **given):
    """`DataFrame.plot` and `Series.plot`. Gives the axes, or an array of them with `subplots=True`."""
    kind = {"density": "kde"}.get(kind, kind)
    if kind not in _KINDS:
        raise ValueError(f"{kind!r} is not one of {', '.join(map(repr, _KINDS))}")
    single = isinstance(data, pd.Series)
    if single and kind in ("scatter", "hexbin"):
        raise ValueError(f"plot kind {kind} can only be used for data frames")
    if single and given.get("ax") is None and pyplot.get_fignums():
        given["ax"] = pyplot.gca()  # a series goes on in the chart that is there
    if not single and kind not in ("scatter", "hexbin"):
        data = _chosen(data, kind, x, y, given)
    return _Plot(data, kind, x, y, given).draw()


def _named(data, key):
    """A column by its name, or by its place where names are no numbers."""
    return data.columns[key] if types.is_integer(key) and not types.is_integer_dtype(data.columns.dtype) else key


def _chosen(data, kind, x, y, given):
    """The columns `y` of a table over the column `x`."""
    if kind == "pie" and y is None and not given.get("subplots"):
        raise ValueError("pie requires either y column or 'subplots=True'")
    if y is not None:
        y = [_named(data, v) for v in y] if types.is_list_like(y) else _named(data, y)
    if x is not None:
        data = data.set_index(_named(data, x))
    if y is None:
        return data
    for name in ("xerr", "yerr"):  # may be a column that is not drawn
        if isinstance(given.get(name), str) and given[name] in data.columns:
            given[name] = data[given[name]]
    data, label = data[y], given.pop("label", None)
    if isinstance(data, pd.Series):
        return data.to_frame(name=y if label is None else label)
    if label is not None:
        if not types.is_list_like(label) or len(label) != len(y):
            raise ValueError("label should be list-like and same length as y")
        data = data.set_axis(list(label), axis=1)
    return data


def _words(value):
    """A name as it is written: dates without an hour that says nothing."""
    if isinstance(value, pd.Timestamp) and value == value.normalize():
        return value.strftime("%Y-%m-%d")
    if isinstance(value, tuple):
        return f"({', '.join(map(_words, value))})"
    return str(value)


def _all_words(index):
    """The names of the rows. Those of whole months and years are short."""
    if (
        isinstance(index, pd.DatetimeIndex)
        and len(index) > 1
        and not index.hasnans
        and (index == index.normalize()).all()
    ):
        if (index.is_year_start | index.is_year_end).all():
            return index.strftime("%Y").tolist()
        if (index.is_month_start | index.is_month_end).all():
            return index.strftime("%Y-%m").tolist()
    return [_words(v) for v in index]


def _clean(column):
    """The values of a column as an array of numbers or dates, where what is missing is NaN or NaT."""
    if types.is_datetime64_any_dtype(column.dtype) or isinstance(column.dtype, pd.PeriodDtype):
        return column
    if types.is_timedelta64_dtype(column.dtype):
        return np.asarray(numbers(column))
    return column.to_numpy("float64", na_value=np.nan)


def _numeric(data, dates=True, yes_or_no=False):
    data = data.infer_objects()
    kinds = [
        "number",
        *(["datetime", "datetimetz", "timedelta"] if dates else []),
        *(["bool", "boolean"] if yes_or_no else []),
    ]
    found = data.select_dtypes(include=kinds, exclude=None if dates else ["timedelta"])
    if not found.shape[1]:
        raise TypeError("no numeric data to plot")
    return found


def _errors(name, errors, data):
    """How uncertain each column is, by its place, and the table without the column of errors."""
    n, rows = data.shape[1], len(data)
    if errors is None:
        return [None] * n, data
    if isinstance(errors, str):
        found = data[errors].to_numpy("float64")
        data = data.drop(columns=errors)
        return [found] * data.shape[1], data
    if isinstance(errors, (pd.DataFrame, dict)):
        if isinstance(errors, pd.DataFrame):
            errors = errors.reindex(data.index)
        return [np.asarray(errors[c], dtype=float) if c in errors else None for c in data.columns], data
    if isinstance(errors, pd.Series):
        return [errors.reindex(data.index).to_numpy("float64")] * n, data
    if types.is_number(errors):
        return [np.full(rows, float(errors))] * n, data
    errors = np.asarray(list(errors) if not hasattr(errors, "shape") else errors, dtype=float)
    if errors.ndim == 3 or (errors.ndim == 2 and n == 1 and errors.shape[0] == 2):
        errors = errors if errors.ndim == 3 else errors[None]
        if errors.shape != (n, 2, rows):
            raise ValueError(f"Asymmetrical error bars should be provided with the shape ({n}, 2, {rows})")
        return list(errors), data
    errors = np.atleast_2d(errors)
    if len(errors) not in (1, n):
        raise ValueError(f"{name} has {len(errors)} rows for {n} columns")
    return list(errors) * (n if len(errors) == 1 else 1), data


def _grid(count, layout, usual):
    """Rows and columns for so many charts."""
    if layout is not None:
        rows, columns = layout
        if rows == -1 or columns == -1:
            if rows == columns:
                raise ValueError("At least one dimension of layout must be positive")
            rows = -(-count // columns) if rows == -1 else rows
            columns = -(-count // rows) if columns == -1 else columns
        if rows * columns < count:
            raise ValueError(f"Layout of {rows}x{columns} must be larger than required size {count}")
        return rows, columns
    if usual == "box":
        columns = int(np.ceil(np.sqrt(count)))
        rows = -(-count // columns)
        return (rows, columns) if count != 2 else (1, 2)
    return (1, count) if usual == "across" else (count, 1)


def _row(axes):
    """Axes as an array of NumPy, which does not look into them."""
    found = np.empty(len(axes), dtype=object)
    found[:] = axes
    return found


def _charts(count, ax=None, layout=None, usual="box", sharex=False, sharey=False, figsize=None, style=None):
    """Axes for so many charts in an array with rows and columns, and the figure."""
    if ax is not None and types.is_list_like(ax):
        axes = list(np.asarray(ax, dtype=object).ravel())
        if len(axes) != count:
            raise ValueError(f"The number of passed axes must be {count}, the same as the output plot")
        return axes[0].get_figure(), _row(axes)
    if ax is not None and count == 1:
        return ax.get_figure(), _row([ax])
    rows, columns = _grid(count, layout, usual)
    if ax is None:
        fig = pyplot.figure(figsize=figsize, style=style)
    else:
        fig = ax.get_figure()
        fig.clear()
    grid = fig.subplots(rows, columns, squeeze=False, sharex=sharex, sharey=sharey)
    axes = [grid[i, j] for i in range(rows) for j in range(columns)]
    for extra in axes[count:]:
        extra.remove()
    return fig, _row(axes).reshape(rows, columns)


class _Plot:
    """One call of `.plot()`."""

    def __init__(self, data, kind, x, y, given):
        self.kind, self.x, self.y = kind, x, y
        take = given.pop
        self.single = isinstance(data, pd.Series)
        self.by = take("by", None)
        if self.by is not None and not types.is_list_like(self.by):
            self.by = [self.by]
        if self.by is not None and not len(self.by):
            raise ValueError("No group keys passed!")
        label = take("label", None)
        if self.single:
            name = label if label is not None else "" if data.name is None else data.name
            data = data.to_frame(name=name)
        self.label = label
        self.ax, self.subplots = take("ax", None), take("subplots", False)
        self.layout, self.figsize = take("layout", None), take("figsize", None)
        self.sharex, self.sharey = take("sharex", None), take("sharey", False)
        self.use_index, self.title, self.grid = take("use_index", True), take("title", None), take("grid", None)
        self.legend, self.formats = take("legend", not self.single), take("style", None)
        self.style = None
        if isinstance(self.formats, str) and self.formats in style.available:
            self.style, self.formats = self.formats, None
        self.log = [take("logx", False), take("logy", False)]
        both = take("loglog", False)
        self.log = [both or one for one in self.log]
        self.ends = {k: take(k, None) for k in ("xlim", "ylim", "xticks", "yticks")}
        self.xlabel, self.ylabel = take("xlabel", None), take("ylabel", None)
        self.rot, self.fontsize = take("rot", None), take("fontsize", None)
        self.table, self.right = take("table", False), take("secondary_y", False)
        self.mark_right = take("mark_right", True)
        self.stacked = take("stacked", kind == "area")
        yes_or_no = take("include_bool", False)
        take("x_compat", None)
        take("backend", None)
        cmap = take("cmap", None)
        self.colormap = take("colormap", cmap)
        self.color = take("color", None)
        self.errors = {}
        for name in ("xerr", "yerr"):
            self.errors[name] = take(name, None)
            if kind not in ("scatter", "hexbin"):
                self.errors[name], data = _errors(name, self.errors[name], data)
        self.all, self.given = data, given
        if kind not in ("scatter", "hexbin"):
            keep = [c for c in (self.by or []) if c in data.columns]
            column = take("column", None)
            if column is not None:
                data = data[list(column) if types.is_list_like(column) else [column]]
            shown = _numeric(data.drop(columns=keep, errors="ignore"), kind != "box", yes_or_no)
            places = [i for i, c in enumerate(data.columns) if c in set(shown.columns)]
            for name, errors in self.errors.items():
                self.errors[name] = [errors[i] for i in places] if len(errors) > len(places) else errors
            data = shown
        if kind in ("area", "pie") or self.stacked and kind == "line":
            data = data.fillna(0)
        self.data = data

    # ----------------------------------------------------------------------------------------------------- what is drawn

    @property
    def count(self):
        return self.data.shape[1]

    def name(self, i):
        """What a column is called in the legend."""
        name = _words(self.data.columns[i])
        mark = self.mark_right and not self._is_split() and self._on_right(i)
        return f"{name} (right)" if mark else name

    def column(self, i):
        return _clean(self.data.iloc[:, i])

    def _is_split(self):
        return self.subplots is not False

    def _on_right(self, i):
        if isinstance(self.right, (bool, np.bool_)):
            return bool(self.right)
        return self.data.columns[i] in (self.right if types.is_list_like(self.right) else [self.right])

    def colors(self, n):
        """A colour for each of `n` things, `None` for those of the style."""
        color = self.color
        if isinstance(color, dict):
            return [color.get(c) for c in self.data.columns]
        if color is not None:
            is_one = (
                isinstance(color, str)
                or isinstance(color, tuple)
                and len(color) in (3, 4)
                and not isinstance(color[0], str)
            )
            color = [color] if is_one else list(color)
            return [color[i % len(color)] for i in range(n)]
        if self.colormap is not None:
            cmap = get_cmap(self.colormap)
            return [tuple(cmap(float(t))) for t in np.linspace(0, 1, n)]
        return [f"C{i}" if self._is_split() else None for i in range(n)]

    def look(self, i, colors):
        """The name, the colour and the format of a column."""
        look = {"label": self.name(i)}
        if colors[i] is not None:
            look["color"] = colors[i]
        text = self.formats
        if isinstance(text, dict):
            text = text.get(self.data.columns[i])
        elif types.is_list_like(text):
            text = text[i] if i < len(text) else None
        if text and "color" in look and (self.color is None or _vizers.split_format(text)[0] is not None):
            if self.color is not None:
                raise ValueError("Cannot pass 'style' string with a color symbol and 'color' keyword argument")
            if _vizers.split_format(text)[0] is not None:
                look.pop("color")
        return look, text

    def places(self):
        """Where the rows stand along `x`, and their names if they stand for themselves."""
        index = self.data.index
        if (
            not self.use_index
            or type(index) is pd.RangeIndex
            and index.name is None
            and index.equals(pd.RangeIndex(len(index)))
        ):
            return np.arange(len(index), dtype=float), None
        if isinstance(index, (pd.DatetimeIndex, pd.PeriodIndex)):
            return index.to_series(), None
        if (
            isinstance(index, pd.TimedeltaIndex)
            or types.is_numeric_dtype(index.dtype)
            and not types.is_bool_dtype(index.dtype)
        ):
            return _clean(index.to_series()), None
        return np.arange(len(index), dtype=float), _all_words(index)

    def index_name(self):
        if not self.use_index:
            return None
        names = [n for n in self.data.index.names if n is not None]
        return ",".join(map(str, names)) or None

    # ------------------------------------------------------------------------------------------------------- the charts

    def draw(self):
        if self.by is not None:
            return self._draw_by()
        groups = self._groups()
        sharex = self.ax is None if self.sharex is None else bool(self.sharex)
        if self._is_split():
            usual = "across" if self.kind in ("pie", "box") else "down"
            sharex = sharex and self.kind not in ("box", "pie")
            fig, axes = _charts(len(groups), self.ax, self.layout, usual, sharex, self.sharey, self.figsize, self.style)
        else:
            if self.ax is None:
                fig = pyplot.figure(figsize=self.figsize, style=self.style)
                axes = _row([fig.add_subplot()])
            else:
                fig, axes = self.ax.get_figure(), _row([self.ax])
                if self.figsize is not None:
                    fig.set_size_inches(self.figsize)
                if self.style is not None:
                    fig.set_style(self.style)
        flat = list(axes.ravel()[: len(groups)])
        for i, log in enumerate(self.log):
            if log and self.kind != "pie":
                for ax in flat:
                    getattr(ax, f"set_{'xy'[i]}scale")("symlog" if log == "sym" else "log")
        colors = self.colors(len(self.data) if self.kind == "pie" else self.count)
        drawn = []
        for ax, group in zip(flat, groups):
            layers = {False: [i for i in group if not self._on_right(i)], True: [i for i in group if self._on_right(i)]}
            twin = ax
            for right, columns in layers.items():
                if columns:
                    if right:
                        twin = ax if hasattr(ax, "_left") else getattr(ax, "_right", None) or ax.twinx()
                        if twin is not ax:
                            ax._right, twin._left = twin, ax
                            if not layers[False] and not ax.has_data():
                                ax.yaxis.set_visible(False)
                    drawn.append(getattr(self, f"_{self.kind}")(twin if right else ax, columns, colors))
            self._finish(ax, twin, group)
        self._titles(fig, flat)
        if self.table is not False:
            self._table(flat[0])
        if self.kind == "box" and drawn[0] is not None:
            return pd.Series(drawn, index=self.data.columns, dtype=object) if self._is_split() else drawn[0]
        if self._is_split():
            return axes if self.layout is not None and not types.is_list_like(self.ax) else _row(list(axes.ravel()))
        all_right = all(self._on_right(i) for i in range(self.count)) and self.kind not in ("scatter", "hexbin")
        return getattr(flat[0], "_right", flat[0]) if all_right else flat[0]

    def _groups(self):
        """The columns of each chart, by their places."""
        if self.kind in ("scatter", "hexbin"):
            return [[0]]
        if self.subplots is False or self.subplots is None:
            return [list(range(self.count))]
        if self.subplots is True:
            return [[i] for i in range(self.count)]
        names, groups = list(self.data.columns), []
        for group in self.subplots:
            if not types.is_list_like(group):
                raise ValueError("When subplots is an iterable, each entry should be a list/tuple of column names.")
            lacking = [c for c in group if c not in names]
            if lacking:
                raise ValueError(f"Column label(s) {lacking} not found in the DataFrame.")
            groups.append([names.index(c) for c in group])
        known = [i for group in groups for i in group]
        if len(set(known)) != len(known):
            raise ValueError("Each column should be in only one subplot.")
        return groups + [[i] for i in range(len(names)) if i not in known]

    def _finish(self, ax, twin, group):
        """Names, limits and the legend."""
        across = self.kind == "barh" or self.kind in ("hist", "box") and self._lies()
        if self.kind in ("line", "area", "bar", "barh"):
            name = self.index_name()
            named = name if (self.ylabel if across else self.xlabel) is None else None
            if named is not None:
                (ax.set_ylabel if across else ax.set_xlabel)(named)
        for chart in {id(a): a for a in (ax, twin)}.values():
            for key, value in self.ends.items():
                if value is not None:
                    getattr(chart, f"set_{key}")(value)
        if self.xlabel is not None:
            ax.set_xlabel(str(self.xlabel))
        if self.ylabel is not None:
            twin.set_ylabel(str(self.ylabel))
        if self.grid is not None:
            ax.grid(bool(self.grid))
        turned = "y" if across else "x"
        if self.rot is not None and self.kind != "pie":
            ax.tick_params(axis=turned, labelrotation=self.rot)
        if self.fontsize is not None and self.kind != "pie":
            ax.tick_params(axis="both", labelsize=self.fontsize)
        if self.legend and self.kind not in ("box", "scatter", "hexbin", "pie"):
            names = [n for n in self.data.columns.names if n is not None]
            for chart in {id(a): a for a in (ax, twin)}.values():
                if chart.get_legend_handles_labels()[0]:
                    more = {"reverse": True} if self.legend == "reverse" else {}
                    chart.legend(title=",".join(map(str, names)) or None, **more)

    def _titles(self, fig, axes):
        if self.title is None:
            return
        if not types.is_list_like(self.title):
            if self._is_split():
                fig.suptitle(str(self.title))
            else:
                axes[0].set_title(str(self.title))
            return
        if not self._is_split():
            raise ValueError("Using `title` of type `list` is not supported unless `subplots=True` is passed")
        if len(self.title) != len(axes):
            raise ValueError(
                f"The number of titles ({len(self.title)}) must equal the number of subplots ({len(axes)})."
            )
        for ax, title in zip(axes, self.title):
            ax.set_title(str(title))

    def _table(self, ax):
        data = self.data.T if self.table is True else self.table
        data = data.to_frame() if isinstance(data, pd.Series) else data
        cells = [[str(v) for v in row] for row in data.to_numpy(object)]
        ax.table(cells, rowLabels=[_words(v) for v in data.index], colLabels=[_words(v) for v in data.columns])

    def _tell_names(self, ax, places, names, axis="x"):
        if names is not None:
            getattr(ax, f"set_{axis}ticks")(places, names)

    def _uncertain(self, i):
        found = {k: errors[i] for k, errors in self.errors.items() if errors[i] is not None}
        return found

    def _stack(self, columns):
        """Where each column begins and ends, with those under zero below it."""
        up = down = np.zeros(len(self.data))
        for i in columns:
            values = self.column(i)
            if (values >= 0).all():
                yield i, up, up + values
                up = up + values
            elif (values <= 0).all():
                yield i, down, down + values
                down = down + values
            else:
                raise ValueError(
                    "When stacked is True, each column must be either all positive or all negative. "
                    f"Column '{self.data.columns[i]}' contains both positive and negative values"
                )

    def _line(self, ax, columns, colors):
        x, names = self.places()
        ends = {i: end for i, _, end in self._stack(columns)} if self.stacked else {}
        for i in columns:
            look, text = self.look(i, colors)
            values, errors = ends.get(i) if self.stacked else self.column(i), self._uncertain(i)
            if errors:
                ax.errorbar(x, values, fmt=text or "", **errors, **look, **self.given)
            else:
                ax.plot(x, values, *([text] if text else []), **look, **self.given)
        self._tell_names(ax, x, names)

    def _area(self, ax, columns, colors):
        if any(self.log[1:]):
            raise ValueError("Log-y scales are not supported in area plot")
        x, names = self.places()
        if self.stacked:
            parts = list(self._stack(columns))
            for under in (False, True):
                mine = [(i, a, b) for i, a, b in parts if (b < a).any() == under]
                if not mine:
                    continue
                looks = [self.look(i, colors)[0] for i, _, _ in mine]
                paints = [look.get("color") or f"C{columns.index(i)}" for look, (i, _, _) in zip(looks, mine)]
                # Without one that is above and one that is below the style has its own turn.
                paints = paints if len(mine) < len(parts) or any("color" in look for look in looks) else None
                values = [b - a for _, a, b in mine]
                ax.stackplot(x, *values, labels=[look["label"] for look in looks], colors=paints, **self.given)
        else:
            given = dict(self.given)
            alpha = {"alpha": given.pop("alpha")} if "alpha" in given else {}
            for i in columns:
                look, text = self.look(i, colors)
                line = ax.plot(x, self.column(i), *([text] if text else []), **look, **given)[0]
                ax.fill_between(x, self.column(i), color=line.get_color(), **alpha)
        self._tell_names(ax, x, names)

    def _lies(self):
        return self.kind == "barh" or self.given.get("orientation") == "horizontal" or self.given.get("vert") is False

    def _bar(self, ax, columns, colors):
        given, lie, n = dict(self.given), self.kind == "barh", len(self.data)
        at, edge = np.arange(n, dtype=float), given.pop("align", "center") == "edge"
        width, position = given.pop("width", None), given.pop("position", 0.5)
        base = given.pop("left" if lie else "bottom", 0)
        given.pop("bottom" if lie else "left", None)
        draw, start = (ax.barh, "left") if lie else (ax.bar, "bottom")
        each = len(columns)
        up = down = np.zeros(n)
        plain = width is None and position == 0.5 and not edge and not np.any(base)
        if each > 1 and plain and not self.stacked and not any(self._uncertain(i) for i in columns):
            looks = [self.look(i, colors)[0] for i in columns]
            heights = [np.nan_to_num(self.column(i)) for i in columns]
            log = {"log": given.pop("log")} if "log" in given else {}
            made = ax.grouped_bar(
                heights,
                positions=at,
                group_spacing=_BETWEEN,
                bar_spacing=_BESIDE,
                labels=[look["label"] for look in looks],
                orientation="horizontal" if lie else "vertical",
                **given,
            )
            for bars, look in zip(made.bar_containers, looks):
                if "color" in look:
                    bars.set_color(look["color"])
            if log.get("log"):
                (ax.set_xscale if lie else ax.set_yscale)("log")
        else:
            if given.pop("log", False):
                (ax.set_xscale if lie else ax.set_yscale)("log")
            beside = each if not self.stacked else 1
            one = (
                (1 / (beside + (beside - 1) * _BESIDE + _BETWEEN) if beside > 1 else None)
                if width is None
                else width / beside
            )
            step = (one or 0) * (1 + _BESIDE if width is None else 1)
            shift = 0 if position == 0.5 else ((width or 0.5) * (0.5 - position))
            for k, i in enumerate(columns):
                look, _ = self.look(i, colors)
                if self.single and self.color is not None:  # of one series each bar has its colour
                    look["color"] = self.colors(n)
                values = np.nan_to_num(self.column(i))
                places = at + shift + (0 if beside == 1 else (k - (beside - 1) / 2) * step) + (one or 0.5) / 2 * edge
                begin = np.broadcast_to(np.asarray(base, dtype=float), n)
                if self.stacked:
                    begin = begin + np.where(values >= 0, up, down)
                    up, down = up + np.where(values >= 0, values, 0), down + np.where(values < 0, values, 0)
                more = {start: begin} if begin.any() else {}
                draw(places, values, one, **more, **self._uncertain(i), **look, **given)
        names = _all_words(self.data.index) if self.use_index else [str(i) for i in range(n)]
        self._tell_names(ax, at, names, "y" if lie else "x")
        if self._is_split() and len(columns) == 1 and self.title is None:
            ax.set_title(self.name(columns[0]))
            self.legend = False  # it would say the same again

    _barh = _bar

    def _edges(self, values, bins, ends):
        """Bins that all columns share."""
        if not types.is_integer(bins) and not isinstance(bins, str):
            return bins
        values = np.concatenate([np.asarray(numbers(v), dtype=float) for v in values])
        return np.histogram_bin_edges(values[~np.isnan(values)], bins=bins, range=ends)

    def _hist(self, ax, columns, colors, data=None):
        data = self.data if data is None else data
        given = dict(self.given)
        bins, ends, weights = given.pop("bins", 10), given.pop("range", None), given.pop("weights", None)
        every = [_clean(data.iloc[:, i]) for i in range(data.shape[1])]
        edges = self._edges(every, bins, ends)
        values = [every[i] for i in columns]
        looks = [self.look(i, colors)[0] for i in columns]
        if weights is not None:
            weights = np.asarray(weights, dtype=float)
            weights = [
                weights[:, i] if weights.ndim == 2 and weights.shape[1] > 1 else weights.ravel() for i in columns
            ]
        if self.stacked and len(values) > 1:
            paints = [look.get("color") for look in looks]
            if any(p is not None for p in paints):
                given["color"] = [f"C{i}" if p is None else p for i, p in zip(columns, paints)]
            if weights is not None:
                given["weights"] = weights
            ax.hist(values, bins=edges, label=[look["label"] for look in looks], stacked=True, **given)
        else:
            if len(values) > 1:  # they stand in front of each other, and none may hide another
                given.setdefault("alpha", 0.6)
            for k, (v, look) in enumerate(zip(values, looks)):
                more = {} if weights is None else {"weights": weights[k]}
                ax.hist(v, bins=edges, **look, **more, **given)
        if (self.xlabel if self._lies() else self.ylabel) is None:
            (ax.set_xlabel if self._lies() else ax.set_ylabel)("Frequency")

    def _kde(self, ax, columns, colors):
        given = dict(self.given)
        width, at = given.pop("bw_method", None), given.pop("ind", None)
        if given.pop("weights", None) is not None:
            raise NotImplementedError("vizers has no weights for a density")
        for i in columns:
            values = np.asarray(numbers(self.column(i)))
            values = values[~np.isnan(values)]
            places = at
            if at is None or types.is_integer(at):
                half = 0.5 * (values.max() - values.min())
                places = np.linspace(values.min() - half, values.max() + half, 1000 if at is None else at)
            places = np.asarray(places, dtype=float)
            look, text = self.look(i, colors)
            line = _vizers.density(values, places, "scott" if width is None else width)
            ax.plot(places, line, *([text] if text else []), **look, **given)
        if self.ylabel is None:
            ax.set_ylabel("Density")

    def _pie(self, ax, columns, colors):
        names = [_words(v) for v in self.data.index]
        given = {"labels": names} | self.given
        if self.colormap is not None or self.color is not None:
            given.setdefault("colors", colors)
        if self.fontsize is not None:
            given["textprops"] = {"size": self.fontsize} | (given.get("textprops") or {})
        for i in columns:
            values = self.column(i)
            if (values < 0).any():
                raise ValueError("pie plot doesn't allow negative values")
            labels = given["labels"]
            # What has no share has no name either, and would stand on that of its neighbour.
            shown = None if labels is None else ["" if v == 0 else name for name, v in zip(labels, values)]
            made = ax.pie(values, **(given | {"labels": shown}))
            if self.legend and labels is None:
                ax.legend(handles=made.wedges, labels=names)
            if self._is_split() and self.title is None:
                ax.set_title(self.name(i))

    def _box_look(self, given):
        """The colours of the parts of boxes."""
        color = self.color
        if color is None:
            return given
        parts = {"boxes": "boxprops", "whiskers": "whiskerprops", "medians": "medianprops", "caps": "capprops"}
        color = color if isinstance(color, dict) else {"boxes": color, "whiskers": color, "caps": color}
        for key, paint in color.items():
            if key not in parts:
                raise ValueError(f"color dict contains invalid key '{key}'. The key must be either {list(parts)}")
            if not given.get(parts[key]):
                given[parts[key]] = {"color": paint}
        return given

    def _box(self, ax, columns, colors):
        given = self._box_look(dict(self.given))
        kind = given.pop("return_type", "axes")
        if kind not in (None, "axes", "dict", "both"):
            raise ValueError("return_type must be {None, 'axes', 'dict', 'both'}")
        names = [_words(self.data.columns[i]) if self.use_index else str(i) for i in columns]
        made = ax.boxplot([self.column(i) for i in columns], tick_labels=given.pop("labels", names), **given)
        return {None: None, "axes": ax, "dict": made, "both": BP(ax, made)}[kind]

    def _draw_by(self):
        """Histograms and box plots with a chart for each group, or for each column."""
        if self.kind not in ("hist", "box"):
            raise ValueError(f"by is for hist and box, not for {self.kind}")
        keys = self.by if len(self.by) > 1 else self.by[0]
        groups = [(key, frame[self.data.columns]) for key, frame in self.all.groupby(keys)]
        self.subplots = True
        count = len(groups) if self.kind == "hist" else self.count
        usual = "down" if self.kind == "hist" else "across"
        share = bool(self.sharex)
        fig, axes = _charts(count, self.ax, self.layout, usual, share, self.sharey, self.figsize, self.style)
        flat = list(axes.ravel()[:count])
        drawn = []
        if self.kind == "hist":
            self.subplots = False  # colours are for columns
            colors = self.colors(self.count)
            for ax, (key, frame) in zip(flat, groups):
                self._hist(ax, list(range(self.count)), colors, frame)
                ax.set_title(_words(key))
                self._finish(ax, ax, [])
            self.subplots = True
        else:
            for i, ax in enumerate(flat):
                given = self._box_look(dict(self.given))
                kind = given.pop("return_type", "axes")
                values = [_clean(frame.iloc[:, i]) for _, frame in groups]
                made = ax.boxplot(values, tick_labels=[_words(key) for key, _ in groups], **given)
                drawn.append({"dict": made, "both": BP(ax, made)}.get(kind, ax))
                ax.set_title(_words(self.data.columns[i]))
                self._finish(ax, ax, [])
        self._titles(fig, flat)
        if self.kind == "box" and self.given.get("return_type", "axes") is not None:
            return pd.Series(drawn, index=self.data.columns, dtype=object)
        return axes if self.layout is not None else _row(list(axes.ravel()))

    # ------------------------------------------------------------------------------------------------------ on a plane

    def _plane(self):
        if self.x is None or self.y is None:
            raise ValueError(f"{self.kind} requires an x and y column")
        return _named(self.data, self.x), _named(self.data, self.y)

    def _name_plane(self, ax, x, y):
        ax.set_xlabel(str(x))
        ax.set_ylabel(str(y))

    def _values(self, name):
        column = self.data[name]
        numeric = types.is_numeric_dtype(column.dtype) or types.is_timedelta64_dtype(column.dtype)
        return _clean(column) if numeric else column

    def _scatter(self, ax, columns, _):
        x, y = self._plane()
        given, data = dict(self.given), self.data
        s, c, bar = given.pop("s", None), given.pop("c", None), given.pop("colorbar", None)
        norm = given.pop("norm", None)
        if c is not None and self.color is not None:
            raise TypeError("Specify exactly one of `c` and `color`")
        if isinstance(s, str) or types.is_hashable(s) and s is not None and s in data.columns:
            s = data[s].to_numpy("float64", na_value=np.nan)
        c = _named(data, c) if types.is_integer(c) else c
        is_column = types.is_hashable(c) and c in data.columns
        name = c if is_column else None
        if is_column:
            c = data[c]
            if not types.is_numeric_dtype(c.dtype) and not _are_colors(c):
                self._scatter_groups(ax, x, y, s, c, given)
                return self._name_plane(ax, x, y)
            c = _clean(c) if types.is_numeric_dtype(c.dtype) else c.tolist()
        look = {"label": self.label} if self.label is not None else {}
        if self.color is not None:
            look["color"] = self.color
        shades = c is not None and not isinstance(c, str) and np.asarray(c).dtype.kind in "iuf"
        if shades:
            look |= {"cmap": self.colormap, "norm": norm}
        made = ax.scatter(self._values(x), self._values(y), s=s, c=c, **look, **given)
        if bar or bar is None and shades and (self.colormap is not None or is_column):
            ax.get_figure().colorbar(made, ax=ax, label=str(name) if name is not None else "")
        errors = {k: self._plane_errors(v, name) for (k, v), name in zip(self.errors.items(), (x, y)) if v is not None}
        if errors:
            ax.errorbar(self._values(x), self._values(y), fmt="none", **errors)
        self._name_plane(ax, x, y)
        if self.label is not None and self.legend:
            ax.legend()

    def _plane_errors(self, errors, name):
        if isinstance(errors, str):
            return self.data[errors].to_numpy("float64")
        if isinstance(errors, (pd.DataFrame, dict)):
            return np.asarray(errors[name], dtype=float)
        return np.asarray(errors, dtype=float) if types.is_list_like(errors) else errors

    def _scatter_groups(self, ax, x, y, s, c, given):
        """Points of each name or category in their own colour."""
        names = (
            list(c.cat.categories) if isinstance(c.dtype, pd.CategoricalDtype) else sorted(c.dropna().unique(), key=str)
        )
        paints = [f"C{i}" for i in range(len(names))]
        if self.colormap is not None:
            paints = [tuple(get_cmap(self.colormap)(float(t))) for t in np.linspace(0, 1, len(names))]
        horizontal, vertical = self._values(x), self._values(y)
        for name, paint in zip(names, paints):
            mine = (c == name).fillna(False).to_numpy(bool)
            sizes = s[mine] if isinstance(s, np.ndarray) and s.ndim else s
            ax.scatter(horizontal[mine], vertical[mine], s=sizes, color=paint, label=str(name), **given)
        if self.legend:
            ax.legend(title=str(c.name))

    def _hexbin(self, ax, columns, _):
        x, y = self._plane()
        for name in (x, y):
            if not types.is_numeric_dtype(self.data[name].dtype):
                raise ValueError(f"hexbin requires {name} column to be numeric")
        given = dict(self.given)
        bar, c = given.pop("colorbar", True), given.pop("C", None)
        c = None if c is None else self.data[_named(self.data, c)].to_numpy("float64", na_value=np.nan)
        made = ax.hexbin(self._values(x), self._values(y), C=c, cmap=self.colormap, **given)
        if bar:
            ax.get_figure().colorbar(made, ax=ax)
        self._name_plane(ax, x, y)


def _are_colors(column):
    """Whether these words are colours."""
    return all(isinstance(word, str) and is_color_like(word) for word in column.dropna().unique())


# ----------------------------------------------------------------------------------------------- df.hist and df.boxplot


def _numbers_of(axes, grid, xlabelsize, xrot, ylabelsize, yrot):
    """The look of the numbers at the axes."""
    for ax in axes:
        if not grid:  # a grid is up to the style, and only taken away here
            ax.grid(False)
        for axis, size, turn in (("x", xlabelsize, xrot), ("y", ylabelsize, yrot)):
            given = {k: v for k, v in (("labelsize", size), ("labelrotation", turn)) if v is not None}
            if given:
                ax.tick_params(axis=axis, **given)


def _grouped_hist(data, by, column, ax, bins, legend, figsize, layout, sharex, sharey, given):
    if column is not None:
        column = list(column) if types.is_list_like(column) else [column]
    groups = list(data.groupby(by) if column is None else data.groupby(by)[column])
    _, axes = _charts(len(groups), ax, layout, "box", sharex, sharey, figsize)
    for one, (key, group) in zip(axes.ravel(), groups):
        group = group.to_frame() if isinstance(group, pd.Series) else _numeric(group.drop(columns=by, errors="ignore"))
        values = [_clean(group.iloc[:, i].dropna()) for i in range(group.shape[1])]
        names = {"label": [_words(c) for c in group.columns]} if legend else {}
        one.hist(values if len(values) > 1 else values[0], bins=bins, **_first(names, len(values)), **given)
        if legend:
            one.legend()
        one.set_title(_words(key))
    return axes


def _first(names, count):
    return {k: v[0] if count == 1 else v for k, v in names.items()}


def hist_series(
    self,
    by=None,
    ax=None,
    grid=True,
    xlabelsize=None,
    xrot=None,
    ylabelsize=None,
    yrot=None,
    figsize=None,
    bins=10,
    legend=False,
    **given,
):
    """`Series.hist`: one histogram, or one for each group."""
    if legend and "label" in given:
        raise ValueError("Cannot use both legend and label")
    look = (grid, xlabelsize, xrot, ylabelsize, yrot)
    if by is not None:
        layout = given.pop("layout", None)
        sharing = given.pop("sharex", False), given.pop("sharey", False)
        axes = _grouped_hist(self, by, None, ax, bins, legend, figsize, layout, *sharing, given)
        shown = [a for a in axes.ravel() if a in a.get_figure().axes]
        _numbers_of(shown, *look)
        return axes if axes.size > 1 else axes.ravel()[0]
    if given.pop("layout", None) is not None:
        raise ValueError("The 'layout' keyword is not supported when 'by' is None")
    if ax is None:
        fig = given.pop("figure", None) or (pyplot.gcf() if pyplot.get_fignums() else pyplot.figure())
        if figsize is not None:
            fig.set_size_inches(figsize)
        ax = fig.gca()
    if legend:
        given["label"] = str(self.name)
    ax.hist(_clean(self.dropna()), bins=bins, **given)
    if legend:
        ax.legend()
    _numbers_of([ax], *look)
    return ax


def hist_frame(
    data,
    column=None,
    by=None,
    grid=True,
    xlabelsize=None,
    xrot=None,
    ylabelsize=None,
    yrot=None,
    ax=None,
    sharex=False,
    sharey=False,
    figsize=None,
    layout=None,
    bins=10,
    legend=False,
    **given,
):
    """`DataFrame.hist`: a histogram for each column, or for each group."""
    if legend and "label" in given:
        raise ValueError("Cannot use both legend and label")
    look = (grid, xlabelsize, xrot, ylabelsize, yrot)
    if by is not None:
        axes = _grouped_hist(data, by, column, ax, bins, legend, figsize, layout, sharex, sharey, given)
    else:
        if column is not None:
            data = data[list(column) if types.is_list_like(column) else [column]]
        data = data.select_dtypes(include=["number", "datetime", "datetimetz"], exclude="timedelta")
        if not data.shape[1]:
            raise ValueError("hist method requires numerical or datetime columns, nothing to plot.")
        _, axes = _charts(data.shape[1], ax, layout, "box", sharex, sharey, figsize)
        for i, one in enumerate(axes.ravel()[: data.shape[1]]):
            name = _words(data.columns[i])
            one.hist(_clean(data.iloc[:, i].dropna()), bins=bins, **({"label": name} if legend else {}), **given)
            one.set_title(name)
            if legend:
                one.legend()
    _numbers_of([a for a in axes.ravel() if a in a.get_figure().axes], *look)
    return axes


def boxplot_frame(
    self,
    column=None,
    by=None,
    ax=None,
    fontsize=None,
    rot=0,
    grid=True,
    figsize=None,
    layout=None,
    return_type=None,
    **given,
):
    """`DataFrame.boxplot`: a box for each column, or with `by` a chart for each column and a box for each group."""
    if return_type not in (None, "axes", "dict", "both"):
        raise ValueError("return_type must be {'axes', 'dict', 'both'}")
    color = given.pop("color", None)
    given = _Plot(pd.DataFrame({"": [0.0]}), "box", None, None, {"color": color})._box_look(given)
    words = {k: given.pop(k) for k in ("xlabel", "ylabel") if k in given}
    if column is not None:
        column = list(column) if types.is_list_like(column) else [column]

    def draw(ax, values, names):
        made = ax.boxplot(values, tick_labels=names, **given)
        lies = given.get("vert") is False or given.get("orientation") == "horizontal"
        for key, text in words.items():
            getattr(ax, f"set_{key}")(str(text))
        if rot:
            ax.tick_params(axis="y" if lies else "x", labelrotation=rot)
        if fontsize is not None:
            ax.tick_params(axis="both", labelsize=fontsize)
        if not grid:
            ax.grid(False)
        return made

    def answer(ax, made):
        return {"dict": made, "both": BP(ax, made)}.get(return_type, ax)

    if by is None:
        if layout is not None:
            raise ValueError("The 'layout' keyword is not supported when 'by' is None")
        if ax is None:
            ax = pyplot.gca() if pyplot.get_fignums() else pyplot.subplots(figsize=figsize)[1]
        data = self.select_dtypes("number")
        data = data if column is None else data[column]
        if not data.shape[1]:
            raise ValueError("boxplot method requires numerical columns, nothing to plot.")
        made = draw(ax, [_clean(data.iloc[:, i]) for i in range(data.shape[1])], [_words(c) for c in data.columns])
        return answer(ax, made)

    by = list(by) if types.is_list_like(by) else [by]
    if column is None:
        column = sorted(c for c in self.select_dtypes("number").columns if c not in by)
    groups = list(self.groupby(by if len(by) > 1 else by[0], observed=False))
    sharing = given.pop("sharex", True), given.pop("sharey", True)
    _, axes = _charts(len(column), ax, layout, "box", *sharing, figsize)
    found = []
    lies = given.get("vert") is False or given.get("orientation") == "horizontal"
    for one, name in zip(axes.ravel(), column):
        made = draw(one, [_clean(group[name]) for _, group in groups], [_words(key) for key, _ in groups])
        if ("ylabel" if lies else "xlabel") not in words:
            (one.set_ylabel if lies else one.set_xlabel)(", ".join(map(str, by)))
        one.set_title(_words(name))
        found.append(answer(one, made))
    if return_type is not None:
        return pd.Series(found, index=column, dtype=object)
    return axes if axes.size > 1 else axes.ravel()[0]


def boxplot_frame_groupby(
    grouped,
    subplots=True,
    column=None,
    fontsize=None,
    rot=0,
    grid=True,
    ax=None,
    figsize=None,
    layout=None,
    sharex=False,
    sharey=True,
    **given,
):
    """`DataFrameGroupBy.boxplot`: a chart for each group, or all boxes in one."""
    look = {"fontsize": fontsize, "rot": rot, "grid": grid}
    groups = list(grouped)
    if subplots:
        _, axes = _charts(len(groups), ax, layout, "box", sharex, sharey, figsize)
        found = {}
        for one, (key, group) in zip(axes.ravel(), groups):
            found[key] = boxplot_frame(group, column=column, ax=one, **look, **given)
            one.set_title(_words(key))
        return pd.Series(found)
    data = pd.concat([group for _, group in groups], keys=[key for key, _ in groups], axis=1)
    if column is not None:
        names = list(column) if types.is_list_like(column) else [column]
        column = [(key, name) for key, _ in groups for name in names]
        data = data[column]
        column = None
    return boxplot_frame(data, column=column, ax=ax, figsize=figsize, layout=layout, **look, **given)
