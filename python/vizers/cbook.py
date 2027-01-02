"""Helpers with the names of `matplotlib.cbook`: statistics for box plots and violins, sample data, and some for lists."""

import gzip
import importlib.util
import itertools
import math
import os
import pathlib

import numers as nm

from . import _vizers
from ._data import many, numbers
from ._stats import _groups

__all__ = [
    "CallbackRegistry", "boxplot_stats", "contiguous_regions", "flatten", "get_sample_data", "index_of", "is_math_text",
    "is_scalar_or_string", "pts_to_midstep", "pts_to_poststep", "pts_to_prestep", "silent_list", "simple_linear_interpolation",
    "strip_math", "violin_stats",
]  # fmt: skip


# -------------------------------------------------------------------------------------------------------------- statistics


def boxplot_stats(X, whis=1.5, bootstrap=None, labels=None, autorange=False):
    """What a box plot would draw for each group, as a dict that `bxp` takes: "med", "q1", "q3", "whislo", "fliers" and so on.

    Values that are not finite are left out. `bootstrap` draws the same samples each time.
    """
    groups = _groups(X)
    if labels is not None and len(labels) != len(groups):
        raise ValueError(f"there are {len(groups)} groups and {len(labels)} labels")
    whis = tuple(float(v) for v in whis) if many(whis) else float(whis)
    found = _vizers.box_stats(groups, whis, None if bootstrap is None else int(bootstrap), bool(autorange))
    empty = dict.fromkeys(("mean", "med", "q1", "q3", "whislo", "whishi", "cilo", "cihi"), math.nan) | {"fliers": []}
    stats = []
    for one, label in zip(found, itertools.repeat(None) if labels is None else labels):
        one = one or dict(empty)
        one |= {"iqr": one["q3"] - one["q1"], "fliers": numbers(one["fliers"])}
        stats.append(one if label is None else {"label": label, **one})
    return stats


def violin_stats(X, method=("GaussianKDE", "scott"), points=100, quantiles=None):
    """What a violin would draw for each group, as a dict that `violin` takes: "coords", the density there as "vals", and
    "mean", "median", "min", "max" and "quantiles".

    `method` is `("GaussianKDE", how wide)`, or a function of the values and the places that gives the density.
    """
    groups = _groups(X)
    quantiles = [[]] * len(groups) if quantiles is None or len(quantiles) == 0 else _groups(quantiles)
    if len(quantiles) != len(groups):
        raise ValueError(f"there are {len(groups)} groups and quantiles for {len(quantiles)}")
    if not callable(method) and method[0] != "GaussianKDE":
        raise ValueError(f"the method is ('GaussianKDE', how wide) or a function, not {method[0]!r}")
    width = "scott" if callable(method) or method[1] is None else method[1]
    stats = []
    for group, asked in zip(groups, quantiles):
        one = _vizers.violin_stats(group, width, int(points), numbers(asked))
        if one is None:
            one = dict.fromkeys(("mean", "median", "min", "max"), math.nan) | {
                "vals": [],
                "coords": [],
                "quantiles": [],
            }
        one |= {key: numbers(one[key]) for key in ("vals", "coords", "quantiles")}
        if callable(method) and len(one["coords"]):
            one["vals"] = method(group[nm.isfinite(group)], one["coords"])
        stats.append(one)
    return stats


# ------------------------------------------------------------------------------------------------------------- sample data


def _data_path():
    """The folder with matplotlib's sample data: that of `VIZERS_DATA_PATH`, or that of matplotlib if it is installed."""
    own = os.environ.get("VIZERS_DATA_PATH")
    if own:
        return pathlib.Path(own)
    found = importlib.util.find_spec("matplotlib")  # where it is, without running it
    if found is not None and found.origin:
        return pathlib.Path(found.origin).parent / "mpl-data"
    return None


def get_data_path():
    """The folder with matplotlib's data files, for programs that look for one there. vizers has none of its own."""
    folder = _data_path()
    if folder is None:
        raise FileNotFoundError(
            "vizers has no folder of data files: install matplotlib beside it, or set VIZERS_DATA_PATH"
        )
    return str(folder)


def _two_hills():
    """The numbers of matplotlib's `bivariate_normal.npy`: the difference of two normal distributions."""
    x, y = nm.meshgrid(nm.linspace(-3, 4, 15), nm.linspace(-4, 3, 15))
    hill = lambda sx, sy, at: nm.exp(-(((x - at) / sx) ** 2 + ((y - at) / sy) ** 2) / 2) / (2 * math.pi * sx * sy)
    return 10 * (hill(1.0, 1.0, 0) - hill(1.5, 0.5, 1))


def get_sample_data(fname, asfileobj=True):
    """One of matplotlib's files of sample data, open for reading; `.npy` and `.npz` are read at once.

    vizers does not bring these files, since not all of them say who made them and what may be done with them. It takes those of
    matplotlib if that is installed, or of the folder that the environment variable `VIZERS_DATA_PATH` names. What is easily
    counted, as `axes_grid/bivariate_normal.npy`, is always there.
    """
    if asfileobj and str(fname) == "axes_grid/bivariate_normal.npy":
        return _two_hills()
    folder = _data_path()
    path = None if folder is None else folder / "sample_data" / fname
    if path is None or not path.exists():
        where = "matplotlib is not installed" if folder is None else f"there is no {path}"
        raise FileNotFoundError(
            f"vizers does not bring matplotlib's sample data, and {where}: install matplotlib beside it, or put the folder "
            "that holds 'sample_data' into the environment variable VIZERS_DATA_PATH"
        )
    if not asfileobj:
        return str(path)
    kind = path.suffix.lower()
    if kind == ".gz":
        return gzip.open(path)
    if kind in (".npy", ".npz"):
        return nm.load(path)
    return path.open("r" if kind in (".csv", ".xrc", ".txt") else "rb")


# ------------------------------------------------------------------------------------------------------------------- lists


def contiguous_regions(mask):
    """Where a mask is true without a break, as pairs of the first place and the one after the last."""
    found, at = [], 0
    for true, run in itertools.groupby(bool(v) for v in mask):
        first, at = at, at + len(list(run))
        if true:
            found.append((first, at))
    return found


def is_scalar_or_string(val):
    """Whether it is a word or one thing, and not several."""
    return isinstance(val, str) or not hasattr(val, "__iter__")


def flatten(seq, scalarp=is_scalar_or_string):
    """Goes through lists in lists, one thing after another."""
    for item in seq:
        if scalarp(item) or item is None:
            yield item
        else:
            yield from flatten(item, scalarp)


class silent_list(list):
    """A list that says of itself only how much is in it."""

    def __init__(self, type, seq=None):
        super().__init__(() if seq is None else seq)
        self.type = type

    def __repr__(self):
        return f"<a list of {len(self)} {self.type} objects>" if self else "<an empty list>"


def index_of(y):
    """Numbers from zero on for some values, and the values."""
    return getattr(y, "index", None) if hasattr(y, "iloc") else numbers(range(len(y))), y


def simple_linear_interpolation(a, steps):
    """`steps - 1` values more between each two that follow each other, on a straight line."""
    a = nm.asarray(a, dtype=nm.float64)
    places, rows = nm.arange((len(a) - 1) * steps + 1) / steps, a.reshape(len(a), -1)
    columns = [nm.interp(places, nm.arange(len(a)), rows[:, i]) for i in range(rows.shape[1])]
    return nm.column_stack(columns).reshape((len(places), *a.shape[1:]))


def _steps(rows, first, between):
    """Rows with the corners of steps: `between` is which two of each row stand there, and `first` which row leads."""
    rows = [nm.asarray(row, dtype=nm.float64) for row in rows]
    return nm.stack([between(row) if i == 0 else first(row) for i, row in enumerate(rows)])


def pts_to_prestep(x, *args):
    """Points of a line whose steps are at the earlier one: rows of `x` and of each of the others."""
    return _steps((x, *args), lambda y: nm.repeat(y, 2)[1:], lambda x: nm.repeat(x, 2)[:-1])


def pts_to_poststep(x, *args):
    """Points of a line whose steps are at the later one."""
    return _steps((x, *args), lambda y: nm.repeat(y, 2)[:-1], lambda x: nm.repeat(x, 2)[1:])


def pts_to_midstep(x, *args):
    """Points of a line whose steps are half way."""

    def middle(x):
        half = nm.repeat((x[:-1] + x[1:]) / 2, 2)
        return nm.concatenate([x[:1], half, x[-1:]])

    return _steps((x, *args), lambda y: nm.repeat(y, 2), middle)


def is_math_text(s):
    """Whether words have a formula in them: an even number of `$` that are not written as `\\$`."""
    dollars = str(s).replace("\\$", "").count("$")
    return dollars > 0 and dollars % 2 == 0


def strip_math(s):
    """A formula as plain words."""
    if len(s) < 2 or s[0] != "$" or s[-1] != "$":
        return s
    s = s[1:-1]
    for name, word in (
        ("\\times", "x"),
        ("\\mathdefault", ""),
        ("\\rm", ""),
        ("\\cal", ""),
        ("\\tt", ""),
        ("\\it", ""),
    ):
        s = s.replace(name, word)
    return s.replace("\\", "").replace("{", "").replace("}", "")


class CallbackRegistry:
    """Functions that are called when something happens, by the name of it."""

    def __init__(self, signals=None):
        self._signals, self.callbacks = signals, {}
        self._count = itertools.count()

    def connect(self, signal, func):
        """Calls `func` at each `signal` from now on. Gives a number for `disconnect`."""
        if self._signals is not None and signal not in self._signals:
            raise ValueError(f"there is no {signal!r}: there are {', '.join(map(repr, self._signals))}")
        number = next(self._count)
        self.callbacks.setdefault(signal, {})[number] = func
        return number

    def disconnect(self, cid):
        for functions in self.callbacks.values():
            functions.pop(cid, None)

    def process(self, s, *args, **kwargs):
        """Calls all functions of one signal."""
        for func in list(self.callbacks.get(s, {}).values()):
            func(*args, **kwargs)
