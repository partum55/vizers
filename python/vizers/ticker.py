"""Where marks go and what is written at them, by the names of `matplotlib.ticker`.

What finds and writes them is in Rust. A class of your own works too: one with `tick_values(vmin, vmax)`, or one that is called
with a number and its position.
"""

import math

from . import _vizers
from ._data import numbers


def _spec(thing, base):
    """What the core takes for a locator or a formatter: a tuple, or a function."""
    method = "tick_values" if base is Locator else "__call__"
    owner = next((cls for cls in type(thing).__mro__ if method in vars(cls)), None)
    if isinstance(thing, base) and owner.__module__.startswith("vizers."):  # and not a method of the person's own
        return thing._spec()
    if base is Locator:
        if not hasattr(thing, "tick_values"):
            raise TypeError("a locator has tick_values(vmin, vmax)")
        return lambda lo, hi: numbers(thing.tick_values(lo, hi))
    if not callable(thing):
        raise TypeError("a formatter is a format such as '{x:.1f}', a function, or something with its methods")
    # Those of matplotlib that need to know all numbers are told one at a time.
    if hasattr(thing, "set_locs") and not isinstance(thing, Formatter):
        return lambda v, i: str(thing.format_ticks([v])[0])
    return lambda v, i: str(thing(v, i))


class _Helper:
    axis = None

    def set_axis(self, axis):
        self.axis = axis

    def create_dummy_axis(self, **kwargs):
        """Does nothing: what is here needs no axis to find or to write numbers."""

    def __repr__(self):
        return f"{type(self).__name__}()"


class Locator(_Helper):
    """Finds the marks of an axis."""

    def _spec(self):
        return ("auto",)

    def tick_values(self, vmin, vmax):
        """The marks between two numbers."""
        return numbers(_vizers.tick_values(self._spec(), float(vmin), float(vmax)))

    def __call__(self):
        if self.axis is None:
            raise ValueError("this locator belongs to no axis yet: take tick_values(vmin, vmax)")
        return self.axis.get_majorticklocs()

    def set_params(self, **given):
        for key, value in given.items():
            if not hasattr(self, f"_{key}"):
                raise TypeError(f"{type(self).__name__} has no {key!r}")
            setattr(self, f"_{key}", value)
        if self.axis is not None:
            self.axis._again(self)


class NullLocator(Locator):
    def _spec(self):
        return ("none",)


class FixedLocator(Locator):
    def __init__(self, locs, nbins=None):
        self.locs, self.nbins = numbers(locs), nbins

    def _spec(self):
        if self.nbins is None or len(self.locs) <= self.nbins + 1:
            return ("at", self.locs)
        every = max(math.ceil(len(self.locs) / self.nbins), 1)
        rows = [self.locs[i::every] for i in range(every)]
        # The row with the number nearest to zero.
        return ("at", min(rows, key=lambda row: min(abs(v) for v in row.tolist())))


class MultipleLocator(Locator):
    """At whole steps of `base`."""

    def __init__(self, base=1.0, offset=0.0):
        self._base, self._offset = float(base), float(offset)

    def _spec(self):
        return ("every", self._base, self._offset)


class IndexLocator(MultipleLocator):
    pass


class LinearLocator(Locator):
    """So many marks, evenly from end to end."""

    def __init__(self, numticks=None, presets=None):
        self._numticks, self.presets = numticks, presets or {}

    def _spec(self):
        return ("even", 11 if self._numticks is None else int(self._numticks))


class MaxNLocator(Locator):
    """At most `nbins` steps between round numbers."""

    _STEPS = (1, 1.5, 2, 2.5, 3, 4, 5, 6, 8, 10)

    def __init__(self, nbins=10, steps=None, integer=False, symmetric=False, prune=None, min_n_ticks=2):
        if prune not in (None, "lower", "upper", "both"):
            raise ValueError("prune is 'lower', 'upper', 'both' or None")
        if symmetric:
            raise NotImplementedError("vizers has no MaxNLocator(symmetric=True)")
        self._nbins, self._steps, self._integer, self._prune = nbins, steps, integer, prune
        self._min_n_ticks = min_n_ticks

    def _spec(self):
        count = 0 if self._nbins in (None, "auto") else int(self._nbins)
        prune = self._prune in ("lower", "both"), self._prune in ("upper", "both")
        steps = self._STEPS if self._steps is None else self._steps
        steps = sorted({float(v) for v in steps} | {1.0, 10.0})
        return ("round", count, steps, bool(self._integer), prune, int(self._min_n_ticks))


class AutoLocator(MaxNLocator):
    """Round numbers, as many as have room. Once it is told something with `set_params` it is a `MaxNLocator`."""

    _told = False

    def __init__(self):
        super().__init__("auto", steps=[1, 2, 2.5, 5, 10])

    def set_params(self, **given):
        self._told = True
        super().set_params(**given)

    def _spec(self):
        return super()._spec() if self._told else Locator._spec(self)

    def tick_values(self, vmin, vmax):
        nbins = self._nbins if self._told else 9
        return MaxNLocator(nbins, self._steps, self._integer, prune=self._prune).tick_values(vmin, vmax)


class LogLocator(Locator):
    """Powers of `base` times each of `subs`."""

    def __init__(self, base=10.0, subs=(1.0,), *, numticks=None):
        self._base, self._subs, self._numticks = float(base), subs, numticks

    def _spec(self):
        subs = self._subs
        if subs is None or isinstance(subs, str):
            every = [float(k) for k in range(1, max(math.ceil(self._base), 2))]
            subs = every[1:] if subs == "auto" else every if subs == "all" else [1.0]
        return ("powers", self._base, numbers(subs), 9 if self._numticks in (None, "auto") else int(self._numticks))


class SymmetricalLogLocator(Locator):
    """Powers of `base` times each of `subs` on both sides of zero, from `linthresh` on. Without a base and a threshold it is what
    a symlog axis has by itself."""

    def __init__(self, transform=None, subs=None, linthresh=None, base=None):
        self._base = getattr(transform, "base", base)
        self._linthresh = getattr(transform, "linthresh", linthresh)
        if (self._base is None) != (self._linthresh is None):
            raise ValueError("a symlog locator needs a transform, or both `linthresh` and `base`")
        self._subs, self._numticks = subs, None

    def _spec(self):
        if self._base is None or self._subs is None and self._numticks is None:
            return ("auto",)
        subs = numbers(list(self._subs or [1.0]))
        return ("mirrored", float(self._base), subs, float(self._linthresh), int(self._numticks or 1000))


class AsinhLocator(Locator):
    """What an asinh axis has by itself."""

    def __init__(self, linear_width=1.0, numticks=11, symthresh=0.2, base=10, subs=None):
        pass


class LogitLocator(Locator):
    """What a logit axis has by itself."""

    def __init__(self, minor=False, *, nbins="auto"):
        pass


class AutoMinorLocator(Locator):
    """So many steps between two large marks; 4 or 5 by itself."""

    def __init__(self, n=None):
        self.ndivs = n

    def _spec(self):
        return ("parts", 0 if self.ndivs in (None, "auto") else int(self.ndivs))

    def tick_values(self, vmin, vmax):
        raise NotImplementedError("small marks depend on the large ones: put this locator on an axis")


# --------------------------------------------------------------------------------------------------------------------- words


class Formatter(_Helper):
    """Writes the numbers of an axis."""

    def _spec(self):
        return ("auto",)

    def format_ticks(self, values):
        """What is written at these numbers if they stand on one axis."""
        return _vizers.written(_spec(self, Formatter), numbers(values))

    def __call__(self, x, pos=None):
        spec = self._spec()
        return spec(x, 0 if pos is None else pos) if callable(spec) else _vizers.written(spec, numbers([x]))[0]


class NullFormatter(Formatter):
    def _spec(self):
        return ("none",)


class FixedFormatter(Formatter):
    """These words, one after the other."""

    def __init__(self, seq):
        self.seq = [str(v) for v in seq]

    def _spec(self):
        return lambda x, pos: self.seq[pos] if pos < len(self.seq) else ""


class FuncFormatter(Formatter):
    """What a function of the number and its position gives."""

    def __init__(self, func):
        self.func = func

    def _spec(self):
        return lambda x, pos: str(self.func(x, pos))


class FormatStrFormatter(Formatter):
    """An old format: `"%.1f"`."""

    def __init__(self, fmt):
        self.fmt = fmt

    def _spec(self):
        return lambda x, pos: self.fmt % x


class StrMethodFormatter(Formatter):
    """A format: `"{x:.1f} km"`."""

    def __init__(self, fmt):
        self.fmt = fmt

    def _spec(self):
        return lambda x, pos: self.fmt.format(x=x, pos=pos).replace("-", "\u2212", 1 if x < 0 else 0)


class ScalarFormatter(Formatter):
    """Numbers as the axis needs them. What is very large or small gets a power of ten, at each number."""

    def __init__(self, useOffset=None, useMathText=None, useLocale=None, **_):
        self._limits, self._scientific = (-5, 6), True
        self.set_useOffset(useOffset)

    def set_powerlimits(self, lims):
        """Numbers under `10**lims[0]` or from `10**lims[1]` on get a power of ten. With `(0, 0)` all do."""
        self._limits = tuple(int(v) for v in lims)

    def set_scientific(self, b):
        self._scientific = bool(b)

    def set_useOffset(self, val):
        """Numbers are always written whole, so only asking for an offset is refused."""
        if val not in (None, False, True):
            raise NotImplementedError("vizers writes whole numbers, without an offset at the end of the axis")

    def set_useMathText(self, val):
        """Does nothing: powers are always written as powers."""

    def _spec(self):
        if not self._scientific:
            return ("plain",)
        low, high = self._limits
        return ("auto",) if (low, high) == (-5, 6) else ("scientific", low + 1, high)


class LogFormatter(Formatter):
    """Powers of a base."""

    def __init__(self, base=10.0, labelOnlyBase=False, minor_thresholds=None, linthresh=None):
        self._base = float(base)

    def _spec(self):
        return ("powers", self._base)


class LogFormatterMathtext(LogFormatter):
    pass


class LogFormatterSciNotation(LogFormatter):
    pass


class LogFormatterExponent(LogFormatter):
    """Only the power: 3 for 1000."""

    def _spec(self):
        def write(x, pos):
            power = math.log(abs(x), self._base) if x else 0.0
            return f"{round(power, 9) + 0.0:g}".replace("-", "\u2212")

        return write


class LogitFormatter(Formatter):
    def __init__(self, **_):
        pass


class PercentFormatter(Formatter):
    """Parts of `xmax` in percent."""

    def __init__(self, xmax=100, decimals=None, symbol="%", is_latex=False):
        self.xmax, self.decimals, self.symbol = xmax, decimals, symbol

    def _spec(self):
        return ("percent", float(self.xmax), self.decimals, self.symbol or "")


class EngFormatter(Formatter):
    """The prefixes of units: 3 kHz."""

    def __init__(self, unit="", places=None, sep=" ", *, usetex=None, useMathText=None, useOffset=False):
        self.unit, self.places, self.sep = unit, places, sep

    def _spec(self):
        return ("engineering", self.unit, self.places, self.sep)

    def format_eng(self, num):
        return self(num).removesuffix(self.unit)


__all__ = [n for n, v in globals().items() if isinstance(v, type) and n[0] != "_"]
