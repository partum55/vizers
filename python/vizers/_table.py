"""`data=`: charts that take the names of the columns of a table in place of the columns.

A table is anything with columns by name: a DataFrame of pandas or polars, a dict, an array with named fields.
"""

import functools
import inspect
import warnings

from . import _vizers

_ALL = None  # whatever is a name of a column is that column

# Of each chart, the arguments that may be names of columns, and the one whose name the legend shows, as in matplotlib.
CHARTS = {
    "acorr": (("x",), "x"),
    "angle_spectrum": (("x",), None),
    "bar": (_ALL, None),
    "barbs": (_ALL, None),
    "barh": (_ALL, None),
    "boxplot": (_ALL, None),
    "broken_barh": (_ALL, None),
    "cohere": (("x", "y"), None),
    "contour": (_ALL, None),
    "contourf": (_ALL, None),
    "csd": (("x", "y"), "y"),
    "ecdf": (("x", "weights"), "x"),
    "errorbar": (("x", "y", "xerr", "yerr"), "y"),
    "eventplot": (("positions", "lineoffsets", "linelengths", "linewidths", "colors", "linestyles"), None),
    "fill_between": (("x", "y1", "y2", "where"), None),
    "fill_betweenx": (("y", "x1", "x2", "where"), None),
    "hexbin": (("x", "y", "C"), "y"),
    "hist": (("x", "weights"), "x"),
    "hist2d": (("x", "y", "weights"), None),
    "hlines": (("y", "xmin", "xmax", "colors"), "y"),
    "imshow": (_ALL, None),
    "magnitude_spectrum": (("x",), None),
    "pcolor": (_ALL, None),
    "pcolorfast": (_ALL, None),
    "pcolormesh": (_ALL, None),
    "phase_spectrum": (("x",), None),
    "pie": (("x", "explode", "labels", "colors"), None),
    "psd": (("x",), None),
    "quiver": (_ALL, None),
    "scatter": (("x", "y", "s", "linewidths", "edgecolors", "c", "facecolor", "facecolors", "color"), "y"),
    "specgram": (("x",), None),
    "stackplot": (_ALL, None),
    "stairs": (_ALL, None),
    "stem": (_ALL, None),
    "streamplot": (("x", "y", "u", "v", "start_points"), None),
    "violinplot": (("dataset",), None),
    "vlines": (("x", "ymin", "ymax", "colors"), "x"),
    "xcorr": (("x", "y"), "y"),
}

# The same in space.
CHARTS_3D = {
    "bar": (_ALL, None),
    "bar3d": (_ALL, None),
    "contour": (_ALL, None),
    "contour3D": (_ALL, None),
    "contourf": (_ALL, None),
    "contourf3D": (_ALL, None),
    "errorbar": (("x", "y", "z", "xerr", "yerr", "zerr"), None),
    "quiver": (_ALL, None),
    "quiver3D": (_ALL, None),
    "scatter": (("xs", "ys", "zs", "s", "edgecolors", "c", "facecolor", "facecolors", "color"), None),
    "scatter3D": (("xs", "ys", "zs", "s", "edgecolors", "c", "facecolor", "facecolors", "color"), None),
    "stem": (_ALL, None),
    "stem3D": (_ALL, None),
    "tricontour": (_ALL, None),
    "tricontourf": (_ALL, None),
}


def column(data, value):
    """The column with this name, or the value itself if the table has none."""
    if not isinstance(value, str):
        return value
    try:
        return data[value]
    except Exception:  # noqa: BLE001  each kind of table has an error of its own for a name that it does not have
        return value


def _label(values, name):
    """What the legend says of a column: its own name, or the one that was asked for."""
    found = getattr(values, "name", None)
    return found if found is not None else name if isinstance(name, str) else None


def of_lines(data, args, given):
    """The arguments of `plot` and `fill`, which are columns and formats in one row."""
    found = [column(data, v) for v in args]
    if len(args) > 3:
        raise ValueError("with data= there is one line in a call: x, y and a format")
    named = 1 if len(args) == 3 else 0
    if len(args) == 2:
        named = 1
        if isinstance(args[1], str):
            try:
                _vizers.split_format(args[1])
            except ValueError:
                pass
            else:
                if found[1] is args[1]:
                    named = 0
                else:
                    warnings.warn(
                        f"{args[1]!r} is a column of data and could be a format too: it is taken as the column. "
                        "An empty format after it says so without this warning",
                        RuntimeWarning,
                        stacklevel=4,
                    )
    if args and given.get("label") is None:
        given["label"] = _label(found[named], args[named])
    return found


def _lines(function):
    @functools.wraps(function)
    def inner(self, *args, data=None, **given):
        if data is not None:
            args = of_lines(data, args, given)
        return function(self, *args, **given)

    return inner


def _named(function, names, labelled):
    signature = inspect.signature(function)
    rows = {p.name for p in signature.parameters.values() if p.kind is p.VAR_POSITIONAL}
    rest = {p.name for p in signature.parameters.values() if p.kind is p.VAR_KEYWORD}

    @functools.wraps(function)
    def inner(self, *args, data=None, **given):
        if data is None:
            return function(self, *args, **given)
        bound = signature.bind(self, *args, **given)
        all_given = bound.arguments
        asked = all_given.get(labelled)
        for key, value in all_given.items():
            if key in rows:
                if names is _ALL:
                    all_given[key] = tuple(column(data, v) for v in value)
            elif key in rest:
                all_given[key] = {k: column(data, v) if names is _ALL or k in names else v for k, v in value.items()}
            elif names is _ALL or key in names:
                all_given[key] = column(data, value)
        label = _label(all_given.get(labelled), asked) if labelled else None
        given = bound.kwargs
        if label is not None and given.get("label") is None and "label" not in all_given:
            given["label"] = label
        return function(*bound.args, **given)

    return inner


def takes_data(cls, charts=CHARTS):
    """Gives the charts that the class has `data=`. What it has from `Axes` has it there."""
    for name, (names, labelled) in charts.items():
        if hasattr(cls, name):
            setattr(cls, name, _named(getattr(cls, name), names, labelled))
    return cls


def lines_take_data(cls):
    """The same for charts of several lines in one call."""
    for name in ("plot", "fill"):
        if hasattr(cls, name):
            setattr(cls, name, _lines(getattr(cls, name)))
    return cls


def takes_data_in_space(cls):
    return takes_data(cls, CHARTS_3D)
