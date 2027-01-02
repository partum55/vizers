"""What new figures have, under matplotlib's names: `rcParams` and what changes it. What a setting does is in Rust."""

import re
from collections.abc import Mapping, MutableMapping
from contextlib import contextmanager

from . import _vizers


class Cycler:
    """What tells the first series from the second and so on: `cycler(color=["r", "g"], linestyle=["-", "--"])`."""

    def __init__(self, lists):
        self._lists = {str(name): list(values) for name, values in lists.items()}
        if len({len(values) for values in self._lists.values()}) > 1:
            raise ValueError("the lists of a cycle have one length")

    @property
    def keys(self):
        return set(self._lists)

    def by_key(self):
        return {name: list(values) for name, values in self._lists.items()}

    def __len__(self):
        return len(next(iter(self._lists.values()), []))

    def __iter__(self):
        return ({name: values[i] for name, values in self._lists.items()} for i in range(len(self)))

    def __call__(self):
        while len(self):
            yield from self

    def __getitem__(self, key):
        if not isinstance(key, slice):
            raise TypeError("a cycle is cut by a slice; to have one look of it, go through it")
        return Cycler({name: values[key] for name, values in self._lists.items()})

    def __add__(self, other):
        both = by_key(other)
        if self.keys & set(both):
            raise ValueError("the two cycles have a name together")
        return Cycler(self._lists | both)

    def __mul__(self, other):
        if isinstance(other, int):
            return Cycler({name: values * other for name, values in self._lists.items()})
        both = by_key(other)
        if self.keys & set(both):
            raise ValueError("the two cycles have a name together")
        times = len(next(iter(both.values()), []))
        each = {name: [v for v in values for _ in range(times)] for name, values in self._lists.items()}
        return Cycler(each | {name: values * len(self) for name, values in both.items()})

    __rmul__ = __mul__

    def concat(self, other):
        both = by_key(other)
        if self.keys != set(both):
            raise ValueError("the two cycles have other names")
        return Cycler({name: values + both[name] for name, values in self._lists.items()})

    def __eq__(self, other):
        return hasattr(other, "by_key") and self._lists == by_key(other)

    def __repr__(self):
        return " + ".join(f"cycler({name!r}, {values!r})" for name, values in self._lists.items())


def by_key(cycle):
    return {name: list(values) for name, values in cycle.by_key().items()}


def cycler(*args, **lists):
    """A cycle: `cycler("color", ["r", "g"])`, `cycler(color="rg", linestyle=["-", "--"])`, or another one."""
    if len(args) == 1 and not lists:
        return Cycler(by_key(args[0]))
    if len(args) == 2 and not lists:
        return Cycler({args[0]: args[1]})
    if args or not lists:
        raise TypeError("cycler takes a name and its values, or values by their names")
    return Cycler(lists)


class RcParams(MutableMapping):
    """The settings by their names. Its keys are those that change something; others of matplotlib can be read, and set to what
    they are."""

    def __init__(self, *args, **given):
        self._core = _vizers.Settings()
        self.update(*args, **given)

    def __getitem__(self, key):
        value = self._core.get(key)
        return Cycler(value) if isinstance(value, dict) else value

    def __setitem__(self, key, value):
        self._core.set([(key, value)])

    def __delitem__(self, key):
        raise TypeError("a setting can't be taken out: rcdefaults() takes back what was set")

    def __iter__(self):
        return iter(self._core.keys())

    def __len__(self):
        return len(self._core.keys())

    def __contains__(self, key):
        return isinstance(key, str) and self._core.knows(key)

    def update(self, *args, **given):
        """Sets several at once, or none if one of them is wrong."""
        (other,) = args or ((),)
        # Going through all of another `RcParams` says everything that it has; only what was changed is wanted.
        if isinstance(other, RcParams):
            self._core = other._core.copy()
        else:
            self._core.set([*(other.items() if isinstance(other, Mapping) else other)])
        self._core.set([*given.items()])

    def copy(self):
        new = RcParams()
        new._core = self._core.copy()
        return new

    def find_all(self, pattern):
        """The settings whose names a pattern fits."""
        return {key: self[key] for key in self if re.search(pattern, key)}

    def __eq__(self, other):
        return isinstance(other, Mapping) and dict(self) == dict(other)

    def __repr__(self):
        return f"RcParams({dict(self)!r})"

    def __str__(self):
        return "\n".join(f"{key}: {self[key]}" for key in self)


rcParams = RcParams()
rcParamsDefault = RcParams()

_SHORT = {
    "lw": "linewidth",
    "ls": "linestyle",
    "c": "color",
    "fc": "facecolor",
    "ec": "edgecolor",
    "mew": "markeredgewidth",
    "aa": "antialiased",
}


def rc(group, **kwargs):
    """Sets several settings of a group, or of several: `rc("lines", linewidth=3)`, `rc(("xtick", "ytick"), labelsize=10)`."""
    groups = (group,) if isinstance(group, str) else group
    rcParams.update({f"{g}.{_SHORT.get(name, name)}": value for g in groups for name, value in kwargs.items()})


def rcdefaults():
    """Takes back all that was set."""
    rcParams._core = _vizers.Settings()


def read(path):
    """The settings of a file, and a warning about those that vizers lacks."""
    from .style import _warn

    with open(path, encoding="utf-8") as file:
        text = file.read()
    params = RcParams()
    _warn(path, params._core.read(text))
    return params, text


def rc_params_from_file(fname, fail_on_error=False, use_default_template=True):
    return read(fname)[0]


def rc_file(fname, *, use_default_template=True):
    """Takes the settings of a file, such as matplotlib's `matplotlibrc`."""
    params, text = read(fname)
    if use_default_template:
        rcParams._core = params._core
    else:
        rcParams._core.read(text)


class xkcd:
    """Charts as if drawn by hand, from here on or within `with plt.xkcd():`. Lines sway `scale` points to each side in waves of
    about `length` points, which are up to `randomness` times longer or shorter. The letters stay those of vizers."""

    def __init__(self, scale=1, length=100, randomness=2):
        self._before = rcParams._core.copy()
        look = {"font.size": 14, "axes.linewidth": 1.5, "axes.grid": False, "lines.linewidth": 2.0}
        rcParams.update(look | {"path.sketch": (scale, length, randomness)})

    def __enter__(self):
        return self

    def __exit__(self, *_):
        rcParams._core = self._before


@contextmanager
def rc_context(rc=None, fname=None):
    """Takes settings for what is done inside a `with` block, or in a function under this as a decorator."""
    before = rcParams._core.copy()
    try:
        if fname is not None:
            rc_file(fname)
        if rc:
            rcParams.update(rc)
        yield
    finally:
        rcParams._core = before
