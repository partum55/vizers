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

    def get_trifinder(self):
        """What finds the triangles of points."""
        return TrapezoidMapTriFinder(self)

    def calculate_plane_coefficients(self, z):
        """`a`, `b` and `c` of each triangle, where `a * x + b * y + c` is what is between the values of `z`."""
        rows, z = [], numbers(z)
        for corners in self.triangles.tolist():
            (x1, y1, z1), (x2, y2, z2), (x3, y3, z3) = ([float(d[i]) for d in (self.x, self.y, z)] for i in corners)
            area = (x2 - x1) * (y3 - y1) - (x3 - x1) * (y2 - y1)
            a = ((z2 - z1) * (y3 - y1) - (z3 - z1) * (y2 - y1)) / area if area else float("nan")
            b = ((x2 - x1) * (z3 - z1) - (x3 - x1) * (z2 - z1)) / area if area else float("nan")
            rows.append([a, b, z1 - a * x1 - b * y1])
        return nm.asarray(rows)


def _pairs(x, y):
    """Two arrays of one shape as flat ones, and the shape."""
    x, y = (nm.asarray(v, dtype=nm.float64) for v in (x, y))
    if x.shape != y.shape:
        raise ValueError(f"x and y have one shape, and not {x.shape} and {y.shape}")
    return x.reshape(-1), y.reshape(-1), x.shape


class TriFinder:
    """What finds the triangles of points. `Triangulation.get_trifinder` makes one."""

    def __init__(self, triangulation):
        self._triangulation = triangulation

    def __call__(self, x, y):
        raise NotImplementedError


class TrapezoidMapTriFinder(TriFinder):
    """The finder with matplotlib's name. Here it looks in the cells of a grid."""

    def __call__(self, x, y):
        """The number of the triangle that each point is in, or -1."""
        x, y, shape = _pairs(x, y)
        return nm.asarray(self._triangulation._core.find(x, y), dtype=nm.int64).reshape(shape)


class TriInterpolator:
    """What is between values at the points of triangles. Outside of them, and where the mask is, its answers are masked."""

    _kind = None

    def __init__(self, triangulation, z, trifinder=None, *, _kind=None, _slopes=None):
        self._triangulation, self._trifinder = triangulation, trifinder
        self._z = numbers(z)
        self._core = _vizers.Heights(triangulation._core, self._z, _kind, _slopes)

    def __call__(self, x, y):
        """The values at these places, in their shape."""
        x, y, shape = _pairs(x, y)
        if self._trifinder is None:
            return _masked(self._core.at(x, y), shape)
        found = self._trifinder(x, y).reshape(-1).tolist()
        return _masked(self._core.at(x, y, [len(self._triangulation._corners) if i < 0 else i for i in found]), shape)

    def gradient(self, x, y):
        """How steep they are along `x` and along `y`."""
        x, y, shape = _pairs(x, y)
        return [_masked(part, shape) for part in self._core.slopes(x, y)]


def _masked(data, shape):
    return nm.ma.masked_invalid(nm.asarray(data, dtype=nm.float64).reshape(shape))


class LinearTriInterpolator(TriInterpolator):
    """Each triangle is flat."""

    def __init__(self, triangulation, z, trifinder=None):
        super().__init__(triangulation, z, trifinder, _kind="flat")


class CubicTriInterpolator(TriInterpolator):
    """Smooth, without a fold at the sides of triangles.

    `kind` says how steep it is at the points: `"min_E"` bends the whole as little as it can, `"geom"` takes the mean of the
    triangles around and is faster, and with `"user"` `dz` has the slopes along `x` and along `y`.
    """

    def __init__(self, triangulation, z, kind="min_E", trifinder=None, dz=None):
        if kind not in ("min_E", "geom", "user"):
            raise ValueError(f"kind is 'min_E', 'geom' or 'user', and not {kind!r}")
        slopes = None if dz is None or kind != "user" else tuple(numbers(d) for d in dz)
        super().__init__(triangulation, z, trifinder, _kind=kind, _slopes=slopes)


class TriRefiner:
    """What makes more triangles of some."""

    def __init__(self, triangulation):
        self._triangulation = triangulation


class UniformTriRefiner(TriRefiner):
    """Parts every triangle into four, several times."""

    def refine_triangulation(self, return_tri_index=False, subdiv=3):
        """The finer triangles and, if asked for, the number of the old triangle in which each of their points is."""
        old = self._triangulation
        points, core, owners = old._core.finer(int(subdiv))
        places = nm.asarray(points, dtype=nm.float64)
        mask = None if old.mask is None else nm.repeat(old.mask, 4 ** int(subdiv))
        found = Triangulation(places[:, 0], places[:, 1], core.corners(), mask)
        return (found, nm.asarray(owners, dtype=nm.int64)) if return_tri_index else found

    def refine_field(self, z, triinterpolator=None, subdiv=3):
        """The finer triangles, and the values at their points: those of `CubicTriInterpolator`, or of `triinterpolator`."""
        found, owners = self.refine_triangulation(True, subdiv)
        if triinterpolator is None:
            triinterpolator = CubicTriInterpolator(self._triangulation, z)
        return found, _masked(triinterpolator._core.at(found.x, found.y, owners.tolist()), (len(owners),))


class TriAnalyzer:
    """Says how good triangles are."""

    def __init__(self, triangulation):
        self._triangulation = triangulation

    @property
    def scale_factors(self):
        """What `x` and `y` are multiplied with so that the triangles fill a square with sides of 1."""
        return tuple(self._triangulation._core.to_unit())

    def circle_ratios(self, rescale=True):
        """The radius of the circle in each triangle over that of the circle around it: 0.5 at best, and 0 on a line."""
        found = nm.asarray(self._triangulation._core.roundness(bool(rescale)))
        mask = self._triangulation.mask
        return found if mask is None else nm.ma.array(found, mask=mask)

    def get_flat_tri_mask(self, min_circle_ratio=0.01, rescale=True):
        """A mask for `set_mask` that leaves out the triangles at the border that are flatter than this."""
        return nm.asarray(self._triangulation._core.flat_at_border(float(min_circle_ratio), bool(rescale)))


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


__all__ = [
    "CubicTriInterpolator", "LinearTriInterpolator", "TrapezoidMapTriFinder", "TriAnalyzer", "TriFinder", "TriInterpolator",
    "TriRefiner", "Triangulation", "UniformTriRefiner",
]  # fmt: skip
