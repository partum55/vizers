"""Shapes with the names of `matplotlib.patches`, in the numbers of the axes: `ax.add_patch(Rectangle((1, 2), 3, 1))`.

They are part of the data: the axes hold them, which matplotlib leaves to you.
"""

import math

from . import _vizers
from ._artist import Artist, take
from ._data import values
from ._state import PatchState
from .path import Path
from .transforms import IdentityTransform

__all__ = ["Arc", "Circle", "Ellipse", "Patch", "Polygon", "Rectangle", "RegularPolygon", "Wedge"]


class Patch(PatchState, Artist):
    """A shape without a place, such as for a name in a legend. Those with a place are the other classes here."""

    _keys = Artist._keys | {
        "color": "color",
        "facecolor": "color",
        "edgecolor": "edge",
        "linewidth": "edge_width",
        "linestyle": "dash",
        "fill": "filled",
        "hatch": "hatch",
        "hatchcolor": "hatch_color",
    }

    def __init__(self, **given):
        self._make("nothing", (), given)

    def _make(self, kind, place, given):
        # `color` is that of the inside, and of the line where there is one. A line on a see-through shape of its own colour would
        # only be seen as a darker rim.
        look = take(type(self).__name__, given, self._keys)
        self._shape = (kind, [float(v) for v in place])
        self._wait(self._shape, look)

    def get_path(self):
        """Its outline, in the numbers that it was made with."""
        return Path._of(_vizers.outline_of(self._shape))

    def get_patch_transform(self):
        """Changes nothing: the path of a shape has its size and its place already."""
        return IdentityTransform()

    def get_verts(self):
        """The points of its outline as straight lines, in pixels of the page."""
        lines = self.get_path().to_polygons(self.get_transform(), closed_only=False)
        return lines[0] if lines else []

    def get_extents(self):
        """The box around its outline, in pixels of the page."""
        return self.get_path().get_extents(self.get_transform())

    def contains_point(self, point, radius=None):
        """Whether a point of the page is in it, in pixels."""
        return self.get_path().contains_point(point, self.get_transform(), radius or 0.0)

    def contains_points(self, points, radius=None):
        return self.get_path().contains_points(points, self.get_transform(), radius or 0.0)

    def _put_outline(self, kind, place):
        made = self._shape = kind, [float(v) for v in place]
        if self.axes is None:
            self._made = made
        else:
            self._put("outline", made)

    def set_fill(self, b):
        self.set(fill=bool(b))


class Rectangle(Patch):
    """From its left lower corner `xy`, turned by `angle` degrees about `rotation_point`."""

    def __init__(self, xy, width, height, *, angle=0.0, rotation_point="xy", **given):
        (x, y), (w, h) = xy, (width, height)
        middle = (x + w / 2, y + h / 2)
        about = {"xy": (x, y), "center": middle}.get(rotation_point, rotation_point)
        self._make("rectangle", (x, y, w, h, angle, *about), given)


class Ellipse(Patch):
    """About `xy`, turned by `angle` degrees."""

    def __init__(self, xy, width, height, *, angle=0, **given):
        self._make("ellipse", (*xy, width, height, angle), given)


class Circle(Ellipse):
    """Round where a unit is as long both ways, as `ax.set_aspect("equal")` makes it."""

    def __init__(self, xy, radius=5, **given):
        super().__init__(xy, 2 * radius, 2 * radius, **given)


class Arc(Patch):
    """A part of an ellipse from `theta1` to `theta2` degrees, without an inside."""

    def __init__(self, xy, width, height, *, angle=0.0, theta1=0.0, theta2=360.0, **given):
        if given.pop("fill", False):
            raise ValueError("an arc has no inside: take a Wedge")
        self._make("arc", (*xy, width, height, angle, theta1, _after(theta1, theta2)), {"fill": False} | given)


class Wedge(Patch):
    """A part of a disc from `theta1` to `theta2` degrees. `width` is how far it goes in from the edge."""

    def __init__(self, center, r, theta1, theta2, *, width=None, **given):
        self.center, self.r, self.width = tuple(center), r, width
        self.theta1, self.theta2 = theta1, _after(theta1, theta2)
        place = (*center, r, theta1, self.theta2, r if width is None else width)
        self._make("wedge", place, given)


class Polygon(Patch):
    """Through the points of `xy`, which has a row for each."""

    def __init__(self, xy, *, closed=True, **given):
        self._closed = bool(closed)
        self._make(*self._through(xy), given)

    def _through(self, xy):
        rows = values(xy)
        if getattr(rows, "ndim", 0) != 2 or rows.shape[1] != 2:
            raise ValueError("the points are rows of two numbers")
        return "polygon" if self._closed else "line", rows.reshape(-1).tolist()

    def set_xy(self, xy):
        self._put_outline(*self._through(xy))


class RegularPolygon(Patch):
    """As many equal sides, with the corners `radius` from the middle. `orientation` turns it, in radians."""

    def __init__(self, xy, numVertices, *, radius=5, orientation=0, **given):
        self._make("regular", (*xy, numVertices, radius, math.degrees(orientation)), given)


def _after(first, last):
    """The angle where a bow ends that goes against the clock, and never further than once round."""
    return last if first <= last <= first + 360 else first + (last - first) % 360
