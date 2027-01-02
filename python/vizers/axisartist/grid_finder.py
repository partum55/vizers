"""Where the lines of a grid of curves are, what is written at them, and how far the grid goes."""

from .. import ticker
from .._data import numbers, values
from ..transforms import Transform

__all__ = ["DictFormatter", "ExtremeFinderSimple", "FixedLocator", "FormatterPrettyPrint", "GridFinder", "MaxNLocator"]

_ALL = (float("-inf"), float("inf"))


class _User2DTransform(Transform):
    """Two functions of `x` and `y`, there and back, as a transform."""

    def __init__(self, forward, backward):
        super().__init__()
        self._forward, self._backward = forward, backward

    def transform_non_affine(self, values):
        import numers as nm

        rows = nm.asarray(values)
        x, y = self._forward(rows[:, 0], rows[:, 1])
        return nm.column_stack([nm.asarray(x), nm.asarray(y)])

    def inverted(self):
        return _User2DTransform(self._backward, self._forward)


class ExtremeFinderSimple:
    """Looks at `nx` by `ny` places of the chart to see how far the grid goes."""

    _cycles, _bounds = (None, None), (_ALL, _ALL)

    def __init__(self, nx, ny):
        self.nx, self.ny = int(nx), int(ny)

    def _spec(self):
        return (self.nx, self.ny), self._cycles, self._bounds


class FixedLocator:
    """Lines at these places."""

    def __init__(self, locs):
        self._locs = numbers(locs)

    def __call__(self, v1, v2):
        v1, v2 = sorted([v1, v2])
        locs = [v for v in self._locs.tolist() if v1 <= v <= v2]
        return locs, len(locs), 1

    def _find(self):
        return "at", self._locs


class MaxNLocator(ticker.MaxNLocator):
    """Lines at round numbers, at most `nbins` steps of them."""

    def __init__(self, nbins=10, steps=None, trim=True, integer=False, symmetric=False, prune=None):
        given = {"steps": steps, "integer": integer, "symmetric": symmetric, "prune": prune}
        self._round = not any(given.values())
        super().__init__(nbins, **{k: v for k, v in given.items() if v})
        self._most = nbins

    def set_params(self, **given):
        super().set_params(**given)
        self._most = given.pop("nbins", self._most)
        self._round = self._round and not given

    def __call__(self, v1, v2):
        locs = numbers(self.tick_values(v1, v2)).tolist()
        return locs, len(locs), 1

    def _find(self):
        return ("round", int(self._most)) if self._round and self._most != "auto" else self.__call__


class FormatterPrettyPrint:
    """Round numbers with as many digits as they need."""

    _write = None

    def __call__(self, direction, factor, values):
        return [f"{v / factor:g}" for v in numbers(values).tolist()]


class DictFormatter:
    """Words for known values, and `formatter` or nothing for others."""

    def __init__(self, format_dict, formatter=None):
        self._format_dict, self._fallback_formatter = dict(format_dict), formatter

    def __call__(self, direction, factor, values):
        """The words for each value."""
        marks = numbers(values).tolist()
        usual = self._fallback_formatter(direction, factor, marks) if self._fallback_formatter else [""] * len(marks)
        near = lambda v: next((k for k in self._format_dict if abs(k - v) <= 1e-9 * max(1.0, abs(v))), None)
        return [str(self._format_dict[near(v)]) if near(v) is not None else w for v, w in zip(marks, usual)]


def _find(locator):
    if locator is None:
        return "round", 10
    if hasattr(locator, "_find"):
        return locator._find()
    if not callable(locator):
        raise TypeError("a locator of a grid takes the two ends, and gives the places, their number and a factor")

    def find(lo, hi):
        places, count, factor = locator(lo, hi)
        return numbers(places), int(count), float(factor)

    return find


def _write(formatter):
    if formatter is None:
        return None
    if hasattr(formatter, "_write"):
        return formatter._write
    if hasattr(formatter, "format_ticks"):
        return lambda factor, marks: list(formatter.format_ticks([m / factor for m in marks]))
    if not callable(formatter):
        raise TypeError("a formatter of a grid takes a side, a factor and the places, and gives their words")
    return lambda factor, marks: [str(w) for w in formatter("bottom", factor, values(marks))]


class GridFinder:
    """All that makes a grid of curves: a transform, how far it goes, and where the lines are for each coordinate."""

    _keys = ("extreme_finder", "grid_locator1", "grid_locator2", "tick_formatter1", "tick_formatter2")

    def __init__(self, transform, extreme_finder=None, grid_locator1=None, grid_locator2=None, tick_formatter1=None,
                 tick_formatter2=None):  # fmt: skip
        self.extreme_finder = extreme_finder or ExtremeFinderSimple(20, 20)
        self.grid_locator1, self.grid_locator2 = grid_locator1 or MaxNLocator(), grid_locator2 or MaxNLocator()
        self.tick_formatter1 = tick_formatter1 or FormatterPrettyPrint()
        self.tick_formatter2 = tick_formatter2 or FormatterPrettyPrint()
        self.set_transform(transform)

    def set_transform(self, aux_trans):
        if isinstance(aux_trans, Transform):
            self._aux_transform = aux_trans
        elif len(aux_trans) == 2 and all(map(callable, aux_trans)):
            self._aux_transform = _User2DTransform(*aux_trans)
        else:
            raise TypeError("'aux_trans' must be either a Transform instance or a pair of callables")

    def get_transform(self):
        return self._aux_transform

    update_transform = set_transform

    def transform_xy(self, x, y):
        import numers as nm

        return self._aux_transform.transform(nm.column_stack([nm.asarray(x), nm.asarray(y)])).T

    def inv_transform_xy(self, x, y):
        import numers as nm

        return self._aux_transform.inverted().transform(nm.column_stack([nm.asarray(x), nm.asarray(y)])).T

    def update(self, **kwargs):
        for key, value in kwargs.items():
            if key not in self._keys:
                raise ValueError(f"Unknown update property {key!r}")
            setattr(self, key, value)

    def _steps(self):
        return [
            (_find(self.grid_locator1), _write(self.tick_formatter1)),
            (_find(self.grid_locator2), _write(self.tick_formatter2)),
        ]
