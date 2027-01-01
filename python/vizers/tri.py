"""Triangles between points that are not on a grid, with matplotlib's names."""

import numers as nm

from . import _vizers
from ._data import numbers


class Triangulation:
    """Points with triangles between them: those that `triangles` names by their corners, or the ones that are least thin.

    The triangles for which `mask` is true are left out of charts.
    """

    def __init__(self, x, y, triangles=None, mask=None):
        self.x, self.y = numbers(x), numbers(y)
        self.is_delaunay = triangles is None
        self._corners = None if triangles is None else [[int(i) for i in t] for t in triangles]
        if any(i < 0 for t in self._corners or () for i in t):
            raise ValueError("corners are numbers of points from zero")
        self.set_mask(mask)

    def set_mask(self, mask):
        """Which triangles are left out; `None` leaves out none."""
        mask = None if mask is None else [bool(v) for v in mask]
        self._core = _vizers.Triangles(self.x, self.y, self._corners, mask)
        self._corners = self._core.corners()
        self.mask = None if mask is None else nm.asarray(mask)

    @property
    def triangles(self):
        """The three points of each triangle."""
        return _whole(self._corners, 3)

    def get_masked_triangles(self):
        """Those that are not left out."""
        shown = [True] * len(self._corners) if self.mask is None else [not m for m in self.mask.tolist()]
        return _whole([t for t, s in zip(self._corners, shown) if s], 3)

    @property
    def edges(self):
        """The two points of each side, each side once."""
        return _whole(self._core.edges(), 2)

    @property
    def neighbors(self):
        """The triangle at each side of each triangle, or -1."""
        return _whole(self._core.neighbours(), 3)


def _whole(rows, columns):
    return nm.asarray(rows, dtype=nm.int64).reshape(len(rows), columns)


def triangulation(args, given):
    """The triangles that a call begins with, and what is left of it: `T, ...`, or `x, y, ...` with `triangles` and `mask`."""
    args = list(args)
    if args and all(hasattr(args[0], k) for k in ("x", "y", "triangles")):
        found = args.pop(0)
        if not isinstance(found, Triangulation):  # one of matplotlib
            found = Triangulation(found.x, found.y, found.triangles, found.mask)
        return found, args
    if len(args) < 2:
        raise TypeError("give a Triangulation, or x and y")
    x, y = args.pop(0), args.pop(0)
    triangles = given.pop("triangles", None)
    if triangles is None and args and _are_corners(args[0]):
        triangles = args.pop(0)
    return Triangulation(x, y, triangles, given.pop("mask", None)), args


def _are_corners(data):
    """Whether these are triangles, and not numbers for the points."""
    if isinstance(data, str) or not hasattr(data, "__len__") or not len(data):
        return False
    shape = getattr(data, "shape", None)
    if shape is not None:
        return len(shape) == 2 and shape[1] == 3
    return all(hasattr(t, "__len__") and not isinstance(t, str) and len(t) == 3 for t in data)


__all__ = ["Triangulation"]
