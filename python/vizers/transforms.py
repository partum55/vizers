"""Ways from numbers to the page, with the names of `matplotlib.transforms`: `transform=ax.transAxes + offset`.

They are descriptions. Where a chart is and how far its data goes is asked when something is drawn, or when points are sent
through one. They end in pixels from the left lower corner of the page, of which the figure's `dpi` are in an inch.
"""

import itertools
import math

import numers as nm

from . import _vizers
from ._data import numbers, values

__all__ = [
    "Affine2D", "Affine2DBase", "AffineBase", "AffineDeltaTransform", "Bbox", "BboxBase", "BboxTransform", "BboxTransformFrom",
    "BboxTransformTo", "BlendedGenericTransform", "CompositeGenericTransform", "IdentityTransform", "ScaledTranslation",
    "Transform", "TransformedBbox", "TransformedPatchPath", "TransformedPath", "blended_transform_factory",
    "composite_transform_factory", "nonsingular", "offset_copy",
]  # fmt: skip

_Core = _vizers.Transform
_SAME = (1.0, 0.0, 0.0, 1.0, 0.0, 0.0)
_NOWHERE = _vizers.Figure()  # knows what needs no chart


def _rows(flat):
    return nm.asarray(flat, dtype=nm.float64).reshape(len(flat) // 2, 2)


def _matrix(numbers):
    a, b, c, d, e, f = numbers
    return nm.asarray([[a, c, e], [b, d, f], [0.0, 0.0, 1.0]])


def _six(matrix):
    (a, c, e), (b, d, f), *_ = values(matrix).tolist()
    return a, b, c, d, e, f


def _figure_of(*parts):
    """The figure that transforms are of. Those of two can't be one."""
    figure = None
    for part in parts:
        own = getattr(part, "_figure", None)
        if own is None or own is figure:
            continue
        if figure is not None:
            raise ValueError("these are of two figures: a place is on one")
        figure = own
    return figure


class Transform:
    """What the numbers of a place mean, and where they come to.

    `a + b` is `a` first and then `b`. One of your own has `transform_non_affine(values)`, which takes and gives a row of two
    numbers for each point, and `inverted()`.
    """

    input_dims = output_dims = 2
    is_separable = has_inverse = False
    _figure = None
    _node = None

    def __init__(self, shorthand_name=None):
        self._shorthand_name = shorthand_name or ""

    @classmethod
    def _of(cls, node, figure=None):
        """One that the core has already."""
        made = Transform.__new__(Chained if cls is Transform else cls)
        Transform.__init__(made)
        made._node, made._figure = node, figure
        return made

    @property
    def _core(self):
        if self._node is None:
            self._node = self._bent()
        return self._node

    def _bent(self):
        """A class of your own as functions for the core."""
        own = type(self)
        if own.transform_non_affine is Transform.transform_non_affine and own.transform is Transform.transform:
            raise TypeError(f"{own.__name__} has no transform_non_affine, and so no points come through it")
        through = self.transform_non_affine if own.transform is Transform.transform else self.transform

        def back(flat):
            return numbers(self.inverted().transform(_rows(flat)))

        there = own.inverted is not Transform.inverted
        return _Core.custom(lambda flat: numbers(through(_rows(flat))), back if there else None)

    def _home(self):
        return _NOWHERE if self._figure is None else self._figure._core

    # ------------------------------------------------------------------------------------------- one after another

    def __add__(self, other):
        if not isinstance(other, Transform):
            return NotImplemented
        return CompositeGenericTransform(self, other)

    def __sub__(self, other):
        """What is left of it without `other` at its end: `a + b - b` is `a`."""
        if not isinstance(other, Transform):
            return NotImplemented
        if self == other:
            return IdentityTransform()
        if isinstance(self, CompositeGenericTransform):
            if self._b == other:
                return self._a
            if isinstance(self._b, CompositeGenericTransform) and self._b._ends_with(other):
                return self._a + (self._b - other)
        return self + other.inverted()

    def __eq__(self, other):
        return isinstance(other, Transform) and (self is other or self._core == other._core)

    __hash__ = object.__hash__

    def inverted(self):
        """The way back."""
        return Transform._of(self._core.inverse(), self._figure)

    def contains_branch(self, other):
        """Whether it ends in `other`."""
        return self == other or self._ends_with(other)

    def _ends_with(self, other):
        return False

    def contains_branch_seperately(self, other_transform):
        """The same for `x` and for `y`."""
        found = self.contains_branch(other_transform)
        return found, found

    def frozen(self):
        """What it is now, whatever happens to its parts later."""
        return Transform._of(self._core.frozen(), self._figure)

    # ---------------------------------------------------------------------------------------------------- points

    def transform(self, values):
        """Where points come to: two numbers, or a row of two for each."""
        given = nm.asarray(globals()["values"](values))
        flat = given.reshape(-1)
        return nm.asarray(self._home().send_through(self._core, flat)).reshape(given.shape)

    def transform_non_affine(self, values):
        """All that it does where it is not the same everywhere, and nothing where it is."""
        return values if self.is_affine else self.transform(values)

    def transform_affine(self, values):
        """All that it does where it is the same everywhere, and nothing where it is not."""
        return self.transform(values) if self.is_affine else values

    def transform_point(self, point):
        return self.transform(point)

    def transform_path(self, path):
        """A path through it. Where it bends, straight parts become many."""
        path = path if self.is_affine else path.interpolated(24)
        return path._with(self.transform(path.vertices))

    transform_path_affine = transform_path_non_affine = transform_path

    def transform_bbox(self, bbox):
        """The box around where the corners of a box come to."""
        return TransformedBbox(bbox, self).frozen()

    def transform_angles(self, angles, pts, radians=False, pushoff=1e-5):
        """What becomes of angles at points."""
        angles, pts = numbers(angles), nm.asarray(values(pts))
        turn = (lambda v: v) if radians else nm.deg2rad
        ways = nm.column_stack([nm.cos(turn(angles)), nm.sin(turn(angles))])
        a, b = self.transform(pts), self.transform(pts + pushoff * ways)
        found = nm.arctan2(b[:, 1] - a[:, 1], b[:, 0] - a[:, 0])
        return found if radians else nm.rad2deg(found)

    # --------------------------------------------------------------------------------------------------- matrices

    def _numbers(self):
        """Its six numbers, or `None` where it is not the same everywhere."""
        return self._home().matrix(self._core)

    @property
    def is_affine(self):
        return self._numbers() is not None

    def get_affine(self):
        """What of it is the same everywhere."""
        six = self._numbers()
        return IdentityTransform() if six is None else Affine2D.from_values(*six)

    def get_matrix(self):
        """Three rows of three numbers, for one that is the same everywhere."""
        six = self._numbers()
        if six is None:
            raise ValueError("this transform is not the same everywhere, and so it is no matrix")
        return _matrix(six)

    def __array__(self, dtype=None, copy=None):
        import numpy as np

        return np.asarray(self.get_matrix().tolist(), dtype=dtype)

    def __repr__(self):
        return f"{type(self).__name__}({self._core!r})"

    def __copy__(self):
        return self.frozen()

    def __deepcopy__(self, memo):
        return self.frozen()


class Chained(Transform):
    """One that belongs to a chart or a figure, such as `ax.transData`."""


class AffineBase(Transform):
    """One that is the same everywhere."""

    is_affine = has_inverse = True


class Affine2DBase(AffineBase):
    """The same, in two dimensions."""

    def to_values(self):
        """Its numbers `a, b, c, d, e, f`: `x` becomes `a x + c y + e`, and `y` becomes `b x + d y + f`."""
        return tuple(self._numbers())

    matrix_from_values = staticmethod(lambda a, b, c, d, e, f: _matrix((a, b, c, d, e, f)))


class IdentityTransform(Affine2DBase):
    """Changes nothing: numbers are pixels of the page."""

    def __init__(self, **_):
        super().__init__()
        self._node = _Core.affine(_SAME)

    def inverted(self):
        return self

    frozen = inverted


def _step(what, doc, of=lambda *by: by):
    def step(self, *args, **named):
        by = [float(v) for v in of(*args, **named)]
        self._node.set_numbers(_vizers.affine_then(self._node.numbers, what, by))
        return self

    step.__doc__ = doc
    return step


class Affine2D(Affine2DBase):
    """Turns, sizes and moves, which are added to it: `Affine2D().rotate_deg(30).translate(1, 2)`. What holds it follows."""

    def __init__(self, matrix=None, **_):
        super().__init__()
        self._node = _Core.affine(_SAME if matrix is None else _six(matrix))

    @staticmethod
    def from_values(a, b, c, d, e, f):
        made = Affine2D()
        made._node.set_numbers([float(v) for v in (a, b, c, d, e, f)])
        return made

    def get_matrix(self):
        return _matrix(self._node.numbers)

    def _numbers(self):
        return self._node.numbers

    def set_matrix(self, mtx):
        self._node.set_numbers(_six(mtx))

    def set(self, other):
        """Makes it what another one is."""
        self._node.set_numbers(other._numbers())

    def clear(self):
        """Makes it one that changes nothing."""
        self._node.set_numbers(_SAME)
        return self

    def inverted(self):
        size = nm.linalg.det(self.get_matrix())
        if size == 0:
            raise ValueError("this transform has no way back")
        return Affine2D.from_values(*self._home().matrix(self._core.inverse()))

    def frozen(self):
        return Affine2D.from_values(*self._node.numbers)

    rotate = _step("rotate", "Then turned about the origin, in radians against the clock.")
    rotate_deg = _step("rotate", "The same in degrees.", lambda degrees: (math.radians(degrees),))
    rotate_around = _step("rotate_about", "Then turned about a point, in radians against the clock.")
    rotate_deg_around = _step(
        "rotate_about", "The same in degrees.", lambda x, y, degrees: (x, y, math.radians(degrees))
    )
    translate = _step("translate", "Then moved.")
    scale = _step("scale", "Then so many times larger.", lambda sx, sy=None: (sx, sx if sy is None else sy))
    skew = _step("skew", "Then slanted by two angles in radians.", lambda xShear, yShear: (xShear, yShear))
    skew_deg = _step(
        "skew", "The same in degrees.", lambda xShear, yShear: (math.radians(xShear), math.radians(yShear))
    )


class CompositeGenericTransform(Transform):
    """One transform after another."""

    def __init__(self, a, b, **_):
        super().__init__()
        self._a, self._b, self._figure = a, b, _figure_of(a, b)
        self._node = a._core.then(b._core)

    def _ends_with(self, other):
        return self._b.contains_branch(other)

    def contains_branch_seperately(self, other_transform):
        if self == other_transform:
            return True, True
        return self._b.contains_branch_seperately(other_transform)


class BlendedGenericTransform(Transform):
    """One transform for `x` and another for `y`."""

    is_separable = True

    def __init__(self, x_transform, y_transform, **_):
        super().__init__()
        self._x, self._y, self._figure = x_transform, y_transform, _figure_of(x_transform, y_transform)
        self._node = _Core.blend(x_transform._core, y_transform._core)

    def contains_branch_seperately(self, other_transform):
        return self._x.contains_branch(other_transform), self._y.contains_branch(other_transform)


CompositeAffine2D, BlendedAffine2D = CompositeGenericTransform, BlendedGenericTransform


def composite_transform_factory(a, b):
    """`a` first, and then `b`."""
    return CompositeGenericTransform(a, b)


def blended_transform_factory(x_transform, y_transform):
    """One transform for `x` and another for `y`: `blended_transform_factory(ax.transData, ax.transAxes)`."""
    return BlendedGenericTransform(x_transform, y_transform)


class ScaledTranslation(Transform):
    """Moves by what a point comes to: `ScaledTranslation(5 / 72, 0, fig.dpi_scale_trans)` is 5 points to the right."""

    def __init__(self, xt, yt, scale_trans, **_):
        super().__init__()
        self._figure = _figure_of(scale_trans)
        self._node = _Core.shift((float(xt), float(yt)), scale_trans._core)


class AffineDeltaTransform(Transform):
    """What another one does to distances, and not to places."""

    def __init__(self, transform, *, pass_through=False, **_):
        super().__init__()
        self._figure = _figure_of(transform)
        zero = _Core.shift((0.0, 0.0), transform._core)
        self._node = transform._core.then(zero.inverse())


def offset_copy(trans, fig=None, x=0.0, y=0.0, units="inches"):
    """The same place, a little further right and up: in `"inches"`, `"points"` or `"dots"`."""
    if units == "dots":
        return trans + Affine2D().translate(x, y)
    if fig is None:
        raise ValueError("for inches and points the figure is needed")
    if units not in ("inches", "points"):
        raise ValueError("units are 'inches', 'points' or 'dots'")
    part = 72 if units == "points" else 1
    return trans + ScaledTranslation(x / part, y / part, fig.dpi_scale_trans)


# ------------------------------------------------------------------------------------------------------------ boxes


class BboxBase:
    """What a box on a page or among the data can be asked. `x0` may be more than `x1`, as on an axis that goes down."""

    _figure = None
    _node = None  # from the square between 0 and 1 to the box

    def get_points(self):
        """Its corners: a row for the left lower one, and one for the right upper one."""
        raise NotImplementedError

    def _four(self):
        (x0, y0), (x1, y1) = self.get_points().tolist()
        return x0, y0, x1, y1

    x0, y0, x1, y1 = (property(lambda self, i=i: self._four()[i]) for i in range(4))
    p0 = property(lambda self: self.get_points()[0])
    p1 = property(lambda self: self.get_points()[1])
    xmin = property(lambda self: min(self.x0, self.x1))
    xmax = property(lambda self: max(self.x0, self.x1))
    ymin = property(lambda self: min(self.y0, self.y1))
    ymax = property(lambda self: max(self.y0, self.y1))
    min = property(lambda self: nm.asarray([self.xmin, self.ymin]))
    max = property(lambda self: nm.asarray([self.xmax, self.ymax]))
    intervalx = property(lambda self: nm.asarray([self.x0, self.x1]))
    intervaly = property(lambda self: nm.asarray([self.y0, self.y1]))
    width = property(lambda self: self.x1 - self.x0)
    height = property(lambda self: self.y1 - self.y0)
    size = property(lambda self: nm.asarray([self.width, self.height]))
    bounds = property(lambda self: (self.x0, self.y0, self.width, self.height))
    extents = property(lambda self: nm.asarray(self._four()))

    coefs = {"C": (0.5, 0.5), "SW": (0, 0), "S": (0.5, 0), "SE": (1.0, 0), "E": (1.0, 0.5), "NE": (1.0, 1.0), "N": (0.5, 1.0),
             "NW": (0, 1.0), "W": (0, 0.5)}  # fmt: skip

    def frozen(self):
        """What it is now."""
        return Bbox.from_extents(*self._four())

    def __array__(self, *args, **kwargs):
        import numpy as np

        return np.asarray(self.get_points().tolist(), *args, **kwargs)

    def __iter__(self):
        return iter(self._four())

    def __getitem__(self, i):
        return self._four()[i]

    def __len__(self):
        return 4

    def __eq__(self, other):
        return isinstance(other, BboxBase) and self._four() == other._four()

    __hash__ = object.__hash__

    def __repr__(self):
        x0, y0, x1, y1 = self._four()
        return f"{type(self).__name__}([[{x0}, {y0}], [{x1}, {y1}]])"

    # -------------------------------------------------------------------------------------------------- what is in it

    def containsx(self, x):
        return self.xmin <= x <= self.xmax

    def containsy(self, y):
        return self.ymin <= y <= self.ymax

    def contains(self, x, y):
        return self.containsx(x) and self.containsy(y)

    def fully_containsx(self, x):
        return self.xmin < x < self.xmax

    def fully_containsy(self, y):
        return self.ymin < y < self.ymax

    def fully_contains(self, x, y):
        return self.fully_containsx(x) and self.fully_containsy(y)

    def overlaps(self, other):
        return (
            self.xmin <= other.xmax and other.xmin <= self.xmax
            and self.ymin <= other.ymax and other.ymin <= self.ymax
        )  # fmt: skip

    def fully_overlaps(self, other):
        return (
            self.xmin < other.xmax and other.xmin < self.xmax
            and self.ymin < other.ymax and other.ymin < self.ymax
        )  # fmt: skip

    def count_contains(self, vertices):
        """How many points are in it."""
        return sum(self.fully_contains(x, y) for x, y in values(vertices).tolist()) if len(vertices) else 0

    def count_overlaps(self, bboxes):
        return sum(self.overlaps(b) for b in bboxes)

    # ------------------------------------------------------------------------------------------------------- others

    def transformed(self, transform):
        """The box around where its corners come to."""
        return TransformedBbox(self, transform).frozen()

    def anchored(self, c, container):
        """As large, at a side or a corner of another one: `"C"`, `"SW"`, ..., or parts of the free room."""
        left, bottom, w, h = container.bounds
        cx, cy = self.coefs[c] if isinstance(c, str) else c
        return Bbox.from_bounds(left + cx * (w - self.width), bottom + cy * (h - self.height), self.width, self.height)

    def shrunk(self, mx, my):
        """This part of its width and height, from the left lower corner."""
        return Bbox.from_bounds(self.x0, self.y0, mx * self.width, my * self.height)

    def shrunk_to_aspect(self, box_aspect, container=None, fig_aspect=1.0):
        """As large as fits into it, where a height is `box_aspect` of a width."""
        if box_aspect <= 0 or fig_aspect <= 0:
            raise ValueError("an aspect is a number over zero")
        w, h = (container or self).width, (container or self).height
        high = w * box_aspect / fig_aspect
        wide, high = (w, high) if high <= h else (h * fig_aspect / box_aspect, h)
        return Bbox.from_bounds(self.x0, self.y0, wide, high)

    def _split(self, parts, upright):
        ends = [0, *parts, 1]
        x0, y0, x1, y1 = self._four()
        w, h = x1 - x0, y1 - y0
        return [
            Bbox.from_extents(x0, y0 + a * h, x1, y0 + b * h) if upright else
            Bbox.from_extents(x0 + a * w, y0, x0 + b * w, y1)
            for a, b in itertools.pairwise(ends)
        ]  # fmt: skip

    def splitx(self, *args):
        """Boxes beside each other, which meet at these parts of its width."""
        return self._split(args, False)

    def splity(self, *args):
        return self._split(args, True)

    def expanded(self, sw, sh):
        """So many times as large, about its middle."""
        x, y = (sw - 1) * self.width / 2, (sh - 1) * self.height / 2
        return Bbox.from_extents(self.x0 - x, self.y0 - y, self.x1 + x, self.y1 + y)

    def padded(self, w_pad, h_pad=None):
        """With so much room on each side."""
        h_pad = w_pad if h_pad is None else h_pad
        return Bbox.from_extents(self.x0 - w_pad, self.y0 - h_pad, self.x1 + w_pad, self.y1 + h_pad)

    def translated(self, tx, ty):
        return Bbox.from_extents(self.x0 + tx, self.y0 + ty, self.x1 + tx, self.y1 + ty)

    def corners(self):
        x0, y0, x1, y1 = self._four()
        return nm.asarray([[x0, y0], [x0, y1], [x1, y0], [x1, y1]])

    def rotated(self, radians):
        """The box around it after a turn."""
        return self.transformed(Affine2D().rotate(radians))

    @staticmethod
    def union(bboxes):
        """The least box that all of them are in."""
        bboxes = list(bboxes)
        if not bboxes:
            raise ValueError("there is no box around nothing")
        x0, y0 = min(b.xmin for b in bboxes), min(b.ymin for b in bboxes)
        return Bbox.from_extents(x0, y0, max(b.xmax for b in bboxes), max(b.ymax for b in bboxes))

    @staticmethod
    def intersection(bbox1, bbox2):
        """What two boxes have in common, or `None`."""
        x0, x1 = max(bbox1.xmin, bbox2.xmin), min(bbox1.xmax, bbox2.xmax)
        y0, y1 = max(bbox1.ymin, bbox2.ymin), min(bbox1.ymax, bbox2.ymax)
        return Bbox.from_extents(x0, y0, x1, y1) if x0 <= x1 and y0 <= y1 else None


def _end(i):
    """One number of a box, which can be set."""

    def change(self, value):
        points = [list(row) for row in self._node.corners]
        points[i // 2][i % 2] = float(value)
        self._node.set_corners([tuple(row) for row in points])

    return property(lambda self: self._node.corners[i // 2][i % 2], change)


class Bbox(BboxBase):
    """A box by two of its corners: `Bbox([[x0, y0], [x1, y1]])`. What holds it follows."""

    def __init__(self, points, **_):
        (x0, y0), (x1, y1) = (row if isinstance(row, (list, tuple)) else row.tolist() for row in points)
        self._node = _Core.within(((float(x0), float(y0)), (float(x1), float(y1))), _Core.affine(_SAME))

    @staticmethod
    def unit():
        return Bbox([[0, 0], [1, 1]])

    @staticmethod
    def null():
        """One that is nowhere, to be made larger by what is put into it."""
        return Bbox([[math.inf, math.inf], [-math.inf, -math.inf]])

    @staticmethod
    def from_bounds(x0, y0, width, height):
        return Bbox([[x0, y0], [x0 + width, y0 + height]])

    @staticmethod
    def from_extents(*args, minpos=None):
        x0, y0, x1, y1 = args[0] if len(args) == 1 else args
        return Bbox([[x0, y0], [x1, y1]])

    def get_points(self):
        return nm.asarray(self._node.corners)

    def set_points(self, points):
        (x0, y0), (x1, y1) = points
        self._node.set_corners(((float(x0), float(y0)), (float(x1), float(y1))))

    x0, y0, x1, y1 = map(_end, range(4))

    def set(self, other):
        self.set_points(other.get_points().tolist())

    def _set_interval(self, axis, interval):
        points = [list(row) for row in self._node.corners]
        points[0][axis], points[1][axis] = (float(v) for v in interval)
        self._node.set_corners([tuple(row) for row in points])

    def update_from_data_xy(self, xy, ignore=True, updatex=True, updatey=True):
        """Makes it the box around points, or with `ignore=False` around these and what is in it."""
        rows = [row for row in values(xy).tolist() if all(math.isfinite(v) for v in row)]
        if not rows:
            return
        for axis, wanted in enumerate((updatex, updatey)):
            if wanted:
                found = [row[axis] for row in rows]
                if not ignore:
                    found += [v for v in (row[axis] for row in self._node.corners) if math.isfinite(v)]
                self._set_interval(axis, (min(found), max(found)))

    def update_from_path(self, path, ignore=True, updatex=True, updatey=True):
        box = path.get_extents()
        self.update_from_data_xy(box.get_points(), ignore, updatex, updatey)


class TransformedBbox(BboxBase):
    """The box around where the corners of another one come to, wherever that is when it is asked."""

    def __init__(self, bbox, transform, **_):
        self._bbox, self._transform = bbox, transform
        self._figure = _figure_of(bbox, transform)
        self._node = _Core.within(((0.0, 0.0), (1.0, 1.0)), bbox._node.then(transform._core))

    def get_points(self):
        home = _NOWHERE if self._figure is None else self._figure._core
        return nm.asarray(home.send_through(self._node, numbers([0.0, 0.0, 1.0, 1.0]))).reshape(2, 2)


class BboxTransformTo(Transform):
    """From parts of a box, where 0 and 1 are its edges, to where they are."""

    is_separable = True

    def __init__(self, boxout, **_):
        super().__init__()
        self._figure, self._node = _figure_of(boxout), boxout._node


class BboxTransformFrom(Transform):
    """From places to parts of a box, where 0 and 1 are its edges."""

    is_separable = True

    def __init__(self, boxin, **_):
        super().__init__()
        self._figure, self._node = _figure_of(boxin), boxin._node.inverse()


class BboxTransform(Transform):
    """From one box to another."""

    is_separable = True

    def __init__(self, boxin, boxout, **_):
        super().__init__()
        self._figure = _figure_of(boxin, boxout)
        self._node = boxin._node.inverse().then(boxout._node)


class TransformedPath:
    """A path, and the transform that it goes through."""

    def __init__(self, path, transform):
        self._path, self._transform = path, transform

    def get_fully_transformed_path(self):
        return self._transform.transform_path(self._path)

    def get_transformed_path_and_affine(self):
        return self.get_fully_transformed_path(), IdentityTransform()

    get_transformed_points_and_affine = get_transformed_path_and_affine

    def get_affine(self):
        return self._transform.get_affine()


class TransformedPatchPath(TransformedPath):
    """The same for the outline of a shape."""

    def __init__(self, patch):
        super().__init__(patch.get_path(), patch.get_transform())
        self._patch = patch


def nonsingular(vmin, vmax, expander=0.001, tiny=1e-15, increasing=True):
    """Two ends that are apart, in place of two that may be one."""
    if not (math.isfinite(vmin) and math.isfinite(vmax)):
        return -expander, expander
    turned = vmax < vmin
    vmin, vmax = sorted((float(vmin), float(vmax)))
    most = max(abs(vmin), abs(vmax))
    if most < 1e6 / tiny * 2.2250738585072014e-308:
        vmin, vmax = -expander, expander
    elif vmax - vmin <= most * tiny:
        if vmin == 0 == vmax:
            vmin, vmax = -expander, expander
        else:
            vmin, vmax = vmin - expander * abs(vmin), vmax + expander * abs(vmax)
    return (vmax, vmin) if turned and not increasing else (vmin, vmax)


def as_transform(value, axes=None):
    """What was given in place of a transform as one: some things make one for the chart that they are in."""
    if value is None or isinstance(value, Transform):
        return value
    if hasattr(value, "_as_mpl_transform"):
        return value._as_mpl_transform(axes)
    raise TypeError(f"a transform is one of vizers.transforms, such as ax.transAxes, and not {type(value).__name__}")
