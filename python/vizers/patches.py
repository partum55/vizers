"""Shapes with the names of `matplotlib.patches`, in the numbers of the axes: `ax.add_patch(Rectangle((1, 2), 3, 1))`.

They are part of the data: the axes hold them, which matplotlib leaves to you.
"""

import math

from . import _vizers
from ._artist import Artist, take
from ._bins import StepPatch
from ._data import number, values
from ._state import PatchState
from ._styles import ArrowStyle, BoxStyle, ConnectionStyle, arrow_props, box_style
from ._text import _ground
from .colors import to_rgba
from .path import Path
from .transforms import Affine2D, Bbox, IdentityTransform, ScaledTranslation

__all__ = [
    "Annulus", "Arc", "Arrow", "ArrowStyle", "BoxStyle", "Circle", "CirclePolygon", "ConnectionPatch", "ConnectionStyle", "Ellipse",
    "FancyArrow", "FancyArrowPatch", "FancyBboxPatch", "Patch", "PathPatch", "Polygon", "Rectangle", "RegularPolygon", "Shadow",
    "StepPatch", "Wedge",
]  # fmt: skip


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
        self._begin((kind, [number(v) for v in place]), given)

    def _begin(self, shape, given):
        """Waits for a chart, as a shape by its name and its numbers, or as a path of the core."""
        self._shape = shape
        self._wait(shape, take(type(self).__name__, given, self._keys))

    def _enter(self, chart):
        return chart.figure._core.patch(chart._index, self._made)

    def _again(self, shape):
        """Another outline for the same artist."""
        self._shape = shape
        if self._index is None:
            self._made = shape
        else:
            self._put("outline", shape)

    def update_from(self, other):
        """Takes the look of another shape, and its name."""
        self._look_like(other)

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
        self._again((kind, [number(v) for v in place]))

    def set_fill(self, b):
        self.set(fill=bool(b))


def _part(name, doc=None):
    """A number of a shape: `circle.radius`, `circle.get_radius()`, `circle.set_radius(2)`."""

    def put(self, value):
        self._parts[name] = value
        self._put_outline(*self._numbers())

    return property(lambda self: self._parts[name], put, doc=doc)


class _Shaped(Patch):
    """A shape that is made of a few numbers, each of which can be changed later."""

    _named = ()

    def __init_subclass__(cls):
        super().__init_subclass__()
        for name in cls.__dict__.get("_named", ()):
            part = _part(name)
            setattr(cls, name, part)
            setattr(cls, f"get_{name}", part.fget)
            setattr(cls, f"set_{name}", part.fset)

    def _start(self, parts, given):
        self._parts = parts
        self._make(*self._numbers(), given)

    def draw(self, renderer=None):
        """Asks for its numbers again, which a class of your own may count anew each time."""
        self._put_outline(*self._numbers())
        super().draw(renderer)


class Rectangle(_Shaped):
    """From its left lower corner `xy`, turned by `angle` degrees about `rotation_point`."""

    _named = ("width", "height", "angle")

    def __init__(self, xy, width, height, *, angle=0.0, rotation_point="xy", **given):
        x, y = xy
        parts = {"x": x, "y": y, "width": width, "height": height, "angle": angle, "rotation_point": rotation_point}
        self._start(parts, given)

    def _numbers(self):
        x, y, w, h, angle, about = (self._parts[k] for k in ("x", "y", "width", "height", "angle", "rotation_point"))
        about = {"xy": (x, y)}.get(about, about) if isinstance(about, str) else about
        if about == "center":
            about = number(x) + number(w) / 2, number(y) + number(h) / 2
        return "rectangle", (x, y, w, h, angle, *about)

    def get_x(self):
        return self._parts["x"]

    def get_y(self):
        return self._parts["y"]

    def get_xy(self):
        return self.get_x(), self.get_y()

    def _set(self, **parts):
        self._parts |= parts
        self._put_outline(*self._numbers())

    def set_x(self, x):
        self._set(x=x)

    def set_y(self, y):
        self._set(y=y)

    def set_xy(self, xy):
        self._set(x=xy[0], y=xy[1])

    xy = property(get_xy, set_xy)

    def set_bounds(self, *args):
        """Its left lower corner, its width and its height."""
        x, y, width, height = args if len(args) == 4 else args[0]
        self._set(x=x, y=y, width=width, height=height)

    def get_bbox(self):
        return Bbox.from_bounds(self.get_x(), self.get_y(), self.get_width(), self.get_height())

    def get_center(self):
        """Its middle, also when it is turned."""
        x, y, w, h = (float(v) for v in (*self.get_xy(), self.get_width(), self.get_height()))
        about = self._numbers()[1][5:]
        turn = Affine2D().rotate_deg_around(*about, self.get_angle())
        return tuple(turn.transform((x + w / 2, y + h / 2)).tolist())

    def get_corners(self):
        """Its corners against the clock, from the left lower one."""
        return self.get_path().vertices[:4]


class Ellipse(_Shaped):
    """About `xy`, turned by `angle` degrees."""

    _named = ("center", "width", "height", "angle")

    def __init__(self, xy, width, height, *, angle=0, **given):
        self._start({"center": tuple(xy), "width": width, "height": height, "angle": angle}, given)

    def _numbers(self):
        return "ellipse", (*self._center, self.width, self.height, self.angle)

    xy = _center = property(lambda self: self.center, lambda self, xy: self.set_center(xy))

    def get_corners(self):
        """The corners of the rectangle around it, against the clock from the left lower one."""
        return _around(self, 1.0)

    def get_vertices(self):
        """The two ends of its longer axis."""
        wide = self.width >= self.height
        ends = [(0.5, 0), (-0.5, 0)] if wide else [(0, 0.5), (0, -0.5)]
        return [tuple(p) for p in _around(self, 1.0, ends).tolist()]

    def get_co_vertices(self):
        """The two ends of its shorter axis."""
        wide = self.width < self.height
        ends = [(0.5, 0), (-0.5, 0)] if wide else [(0, 0.5), (0, -0.5)]
        return [tuple(p) for p in _around(self, 1.0, ends).tolist()]


def _around(shape, size, corners=((-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5))):
    way = Affine2D().scale(size * shape.width, size * shape.height).rotate_deg(shape.angle).translate(*shape.center)
    return way.transform(corners)


class Circle(Ellipse):
    """Round where a unit is as long both ways, as `ax.set_aspect("equal")` makes it."""

    def __init__(self, xy, radius=5, **given):
        super().__init__(xy, 2 * radius, 2 * radius, **given)

    def get_radius(self):
        return self.width / 2

    def set_radius(self, radius):
        self._parts["width"] = 2 * radius
        self.set_height(2 * radius)

    radius = property(get_radius, set_radius)


class Arc(Ellipse):
    """A part of an ellipse from `theta1` to `theta2` degrees, without an inside."""

    _named = ("theta1", "theta2")

    def __init__(self, xy, width, height, *, angle=0.0, theta1=0.0, theta2=360.0, **given):
        if given.pop("fill", False):
            raise ValueError("an arc has no inside: take a Wedge")
        parts = {
            "center": tuple(xy),
            "width": width,
            "height": height,
            "angle": angle,
            "theta1": theta1,
            "theta2": theta2,
        }
        self._start(parts, {"fill": False} | given)

    def _numbers(self):
        return "arc", (*super()._numbers()[1], self.theta1, self.theta2)


class Wedge(_Shaped):
    """A part of a disc from `theta1` to `theta2` degrees. `width` is how far it goes in from the edge."""

    _named = ("center", "r", "theta1", "theta2", "width")

    def __init__(self, center, r, theta1, theta2, *, width=None, **given):
        self._start({"center": tuple(center), "r": r, "theta1": theta1, "theta2": theta2, "width": width}, given)

    def _numbers(self):
        center, r, first, last, width = self._parts.values()
        return "wedge", (*center, r, first, _after(first, last), r if width is None else width)

    get_radius = lambda self: self.r
    set_radius = lambda self, radius: self.set_r(radius)


class Annulus(_Shaped):
    """A ring: an ellipse about `xy` with a hole, `width` thick. `r` is its radius, or one across and one up."""

    _named = ("center", "radii", "width", "angle")

    def __init__(self, xy, r, width, angle=0.0, **given):
        self._start({"center": tuple(xy), "radii": r, "width": width, "angle": angle}, given)

    def _numbers(self):
        center, r, width, angle = self._parts.values()
        a, b = r if isinstance(r, (tuple, list)) or hasattr(r, "shape") and r.shape else (r, r)
        if width >= min(a, b):
            raise ValueError("a ring is not as thick as its radius")
        return "ring", (*center, a, b, width, angle)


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

    def get_xy(self):
        """Its points. Those of a closed one end where they began."""
        vertices = self.get_path().vertices
        if self._closed:
            vertices[-1] = vertices[0]
        return vertices

    xy = property(get_xy, set_xy)

    def get_closed(self):
        return self._closed

    def set_closed(self, closed):
        points = self._shape[1]
        self._closed = bool(closed)
        self._put_outline("polygon" if closed else "line", points)


class RegularPolygon(_Shaped):
    """As many equal sides, with the corners `radius` from the middle. `orientation` turns it, in radians."""

    def __init__(self, xy, numVertices, *, radius=5, orientation=0, **given):
        self._start({"xy": tuple(xy), "n": numVertices, "radius": radius, "orientation": orientation}, given)

    _named = ("xy", "radius", "orientation")

    def _numbers(self):
        (x, y), n, radius, orientation = self._parts.values()
        return "regular", (x, y, n, radius, math.degrees(orientation))

    numvertices = property(lambda self: self._parts["n"])


class CirclePolygon(RegularPolygon):
    """A circle of so many straight sides."""

    def __init__(self, xy, radius=5, *, resolution=20, **given):
        super().__init__(xy, resolution, radius=radius, orientation=0, **given)


class PathPatch(Patch):
    """Whatever a `vizers.path.Path` goes around."""

    def __init__(self, path, **given):
        self._path = path
        self._begin(path._core, given)

    def get_path(self):
        return self._path

    def set_path(self, path):
        self._path = path
        self._again(path._core)


class Arrow(Patch):
    """An arrow from a point, so far across and up, in the numbers of the axes. `width` is a size for its width as a whole."""

    _OUTLINE = [[0.0, 0.1], [0.0, -0.1], [0.8, -0.1], [0.8, -0.3], [1.0, 0.0], [0.8, 0.3], [0.8, 0.1]]

    def __init__(self, x, y, dx, dy, *, width=1.0, **given):
        self._made_of = {"x": x, "y": y, "dx": dx, "dy": dy, "width": width}
        self._make("polygon", self._points(), given)

    def _points(self):
        x, y, dx, dy, width = (number(v) for v in self._made_of.values())
        way = Affine2D().scale(math.hypot(dx, dy), width).rotate(math.atan2(dy, dx)).translate(x, y)
        return way.transform(self._OUTLINE).reshape(-1).tolist()

    def set_data(self, x=None, y=None, dx=None, dy=None, width=None):
        given = {"x": x, "y": y, "dx": dx, "dy": dy, "width": width}
        self._made_of |= {k: v for k, v in given.items() if v is not None}
        self._put_outline("polygon", self._points())


class FancyArrow(Patch):
    """An arrow from a point, so far across and up, with sizes in the numbers of the axes. `shape` is "full", "left" or "right" for
    one half of it, and `overhang` how far its head is swept back."""

    def __init__(
        self, x, y, dx, dy, *, width=0.001, length_includes_head=False, head_width=None, head_length=None, shape="full",
        overhang=0, head_starts_at_zero=False, **given,
    ):  # fmt: skip
        self._made_of = {
            "x": x, "y": y, "dx": dx, "dy": dy, "width": width, "head_width": head_width, "head_length": head_length,
        }  # fmt: skip
        self._how = shape, overhang, bool(length_includes_head), bool(head_starts_at_zero)
        self._make("dart", self._sizes(), given)

    def _sizes(self):
        x, y, dx, dy, width, head, long = self._made_of.values()
        head = 3 * width if head is None else head
        long = 1.5 * head if long is None else long
        shape, overhang, inside, at_zero = self._how
        if shape not in ("full", "left", "right"):
            raise ValueError("an arrow is 'full', or its 'left' or 'right' half")
        half = {"full": 0, "left": 1, "right": -1}[shape]
        return x, y, dx, dy, width, head, long, half, overhang, inside, at_zero

    def set_data(self, *, x=None, y=None, dx=None, dy=None, width=None, head_width=None, head_length=None):
        given = {
            "x": x,
            "y": y,
            "dx": dx,
            "dy": dy,
            "width": width,
            "head_width": head_width,
            "head_length": head_length,
        }
        self._made_of |= {k: v for k, v in given.items() if v is not None}
        self._put_outline("dart", self._sizes())


class Shadow(Patch):
    """The shadow of another shape, `ox` points to the side and `oy` up. `shade` is how much darker than the shape it is."""

    def __init__(self, patch, ox, oy, *, shade=0.7, **given):
        if not 0 <= shade <= 1:
            raise ValueError("shade must be between 0 and 1.")
        self.patch, self._off = patch, (ox, oy)
        face = patch.get_facecolor() if patch._index is not None else to_rgba(patch._waiting.get("color", "C0"))
        color = tuple((1 - shade) * v for v in face[:3])
        behind = patch.get_zorder() if patch._index is not None else patch._waiting.get("zorder", 1.0)
        self._begin(
            patch.get_path()._core,
            {"facecolor": color, "edgecolor": color, "alpha": 0.5, "zorder": math.nextafter(behind, -1e9)} | given,
        )

    def _enter(self, chart):
        # Points, whatever the numbers of the shape mean.
        inch = self.figure_of(chart).dpi_scale_trans
        way = (
            self.patch.get_transform()
            if self.patch._index is not None or self.patch.is_transform_set()
            else chart.transData
        )
        ox, oy = self._off
        self._waiting.setdefault("transform", way + ScaledTranslation(ox / 72, oy / 72, inch))
        return super()._enter(chart)

    @staticmethod
    def figure_of(chart):
        return chart.figure._root


class FancyBboxPatch(_Shaped):
    """A box around a rectangle: one of `BoxStyle`, whose lengths are parts of `mutation_scale` in the numbers of the axes."""

    _named = ("width", "height", "mutation_scale", "mutation_aspect")

    def __init__(self, xy, width, height, boxstyle="round", *, mutation_scale=1, mutation_aspect=1, **given):
        self._style = BoxStyle(boxstyle) if isinstance(boxstyle, str) else boxstyle
        self._parts = {
            "x": xy[0], "y": xy[1], "width": width, "height": height, "mutation_scale": mutation_scale,
            "mutation_aspect": mutation_aspect,
        }  # fmt: skip
        self._begin(self._outline(), given)

    def _outline(self):
        x, y, w, h, size, aspect = (number(1 if v is None else v) for v in self._parts.values())
        style = box_style(self._style)
        around = _vizers.Surround.parse(style) if isinstance(style, str) else style
        path = Path._of(around.outline(x, y / aspect, w, h / aspect, size))
        return path.transformed(Affine2D().scale(1, aspect))._core if aspect != 1 else path._core

    def _put_outline(self, *_):
        self._again(self._outline())

    def _numbers(self):
        return ()

    get_x, get_y, get_xy = Rectangle.get_x, Rectangle.get_y, Rectangle.get_xy
    set_x, set_y, set_xy, set_bounds = Rectangle.set_x, Rectangle.set_y, Rectangle.set_xy, Rectangle.set_bounds
    _set, get_bbox = Rectangle._set, Rectangle.get_bbox

    def set_boxstyle(self, boxstyle=None, **kwargs):
        """Another style, by its name with its options, or as a `BoxStyle`. Without one it gives a table of all."""
        if boxstyle is None:
            return BoxStyle.pprint_styles()
        self._style = BoxStyle(boxstyle, **kwargs) if isinstance(boxstyle, str) else boxstyle
        self._put_outline()

    def get_boxstyle(self):
        return self._style


class FancyArrowPatch(Patch):
    """An arrow from `posA` to `posB`, or along a `path`. Its style is one of `ArrowStyle`, and its way one of `ConnectionStyle`.
    It ends `shrinkA` and `shrinkB` points before these points, and outside of `patchA` and `patchB`."""

    # What the core takes in one go.
    _looks = {"color": "color", "facecolor": "facecolor", "edgecolor": "edgecolor", "linewidth": "linewidth"}
    _looks |= {"linestyle": "linestyle"}
    _keys = Artist._keys | _looks | {"capstyle": "capstyle", "joinstyle": "joinstyle"}

    def __init__(
        self, posA=None, posB=None, *, path=None, arrowstyle="simple", connectionstyle="arc3", patchA=None, patchB=None, shrinkA=2,
        shrinkB=2, mutation_scale=1, mutation_aspect=1, **given,
    ):  # fmt: skip
        if (posA is None or posB is None) == (path is None) or (posA is None) != (posB is None):
            raise ValueError("Either posA and posB, or path need to provided")
        if mutation_aspect not in (None, 1):
            raise NotImplementedError("vizers draws arrows with mutation_aspect=1")
        self._ends = None if path is not None else [(posA, "data"), (posB, "data")]
        self._path = path
        self._arrow = {
            "arrowstyle": _named(ArrowStyle, arrowstyle), "connectionstyle": _named(ConnectionStyle, connectionstyle or "arc3"),
            "patchA": patchA, "patchB": patchB, "shrinkA": shrinkA, "shrinkB": shrinkB, "mutation_scale": mutation_scale,
        }  # fmt: skip
        if path is not None:
            self._arrow |= {"patchA": None, "patchB": None, "shrinkA": 0, "shrinkB": 0}
        self._begin("arrow", given)

    def _spot(self, end, chart):
        xy, coordinates = end
        return (*chart._point(*xy), 0.0, *_ground(coordinates, chart))

    def _enter(self, chart):
        core = chart.figure._core
        if self._ends is None:
            return core.link_along(chart._index, self._path._core)
        return core.link(chart._index, *(self._spot(end, chart) for end in self._ends))

    def _put_all(self, given):
        looks = {k: given.pop(k) for k in (*self._looks, "capstyle", "joinstyle") if k in given}
        for key in ("capstyle", "joinstyle"):
            if str(looks.pop(key, "round")) != "round":
                raise NotImplementedError(f"vizers draws arrows with a round {key}")
        super()._put_all(given)
        self._arrow |= looks
        self._send()

    def _send(self):
        if self._index is not None:
            given = {k: v for k, v in self._arrow.items() if v is not None}
            self._put("arrow", arrow_props(given))

    def _change(self, **given):
        self._arrow |= given
        self._send()

    def set_positions(self, posA, posB):
        """Other ends. `None` leaves one where it is."""
        if self._ends is None:
            raise ValueError("this arrow goes along a path")
        self._ends = [end if xy is None else (xy, end[1]) for xy, end in zip((posA, posB), self._ends)]
        if self._index is not None:
            spots = (self._spot(end, self.axes) for end in self._ends)
            self.figure._core.move_link(self.axes._index, self._index, *spots)

    def set_patchA(self, patchA):
        self._change(patchA=patchA)

    def set_patchB(self, patchB):
        self._change(patchB=patchB)

    def set_arrowstyle(self, arrowstyle=None, **kwargs):
        """Another style, by its name with its options, or as an `ArrowStyle`. Without one it gives a table of all."""
        if arrowstyle is None:
            return ArrowStyle.pprint_styles()
        self._change(arrowstyle=_named(ArrowStyle, arrowstyle, kwargs))

    def get_arrowstyle(self):
        return self._arrow["arrowstyle"]

    def set_connectionstyle(self, connectionstyle=None, **kwargs):
        """Another way, by its name with its options, or as a `ConnectionStyle`. Without one it gives a table of all."""
        if connectionstyle is None:
            return ConnectionStyle.pprint_styles()
        self._change(connectionstyle=_named(ConnectionStyle, connectionstyle, kwargs))

    def get_connectionstyle(self):
        return self._arrow["connectionstyle"]

    def set_mutation_scale(self, scale):
        self._change(mutation_scale=scale)

    def get_mutation_scale(self):
        return self._arrow["mutation_scale"]

    def get_path(self):
        """The line that it goes along, before anything is left out at its ends: what its head adds is known to the core alone."""
        if self._path is not None:
            return self._path
        return Path([end[0] for end in self._ends])


def _named(group, style, options=None):
    return group(style, **(options or {})) if isinstance(style, str) else style


class ConnectionPatch(FancyArrowPatch):
    """A line or an arrow from `xyA` to `xyB`, each in coordinates of its own, and each in a chart of its own if it is added to the
    figure: `fig.add_artist(ConnectionPatch((1, 2), (3, 4), "data", "data", axesA=ax1, axesB=ax2))`."""

    def __init__(
        self, xyA, xyB, coordsA, coordsB=None, *, axesA=None, axesB=None, arrowstyle="-", connectionstyle="arc3", patchA=None,
        patchB=None, shrinkA=0.0, shrinkB=0.0, mutation_scale=10.0, mutation_aspect=None, clip_on=False, **given,
    ):  # fmt: skip
        super().__init__(
            xyA, xyB, arrowstyle=arrowstyle, connectionstyle=connectionstyle, patchA=patchA, patchB=patchB, shrinkA=shrinkA,
            shrinkB=shrinkB, mutation_scale=mutation_scale, mutation_aspect=mutation_aspect, clip_on=clip_on, **given,
        )  # fmt: skip
        self.axesA, self.axesB, self._annotation_clip = axesA, axesB, None
        self._ends = [(xyA, coordsA), (xyB, coordsA if coordsB is None else coordsB)]

    xy1 = property(lambda self: self._ends[0][0], lambda self, xy: self.set_positions(xy, None))
    xy2 = property(lambda self: self._ends[1][0], lambda self, xy: self.set_positions(None, xy))
    coords1 = property(lambda self: self._ends[0][1])
    coords2 = property(lambda self: self._ends[1][1])

    def _spot(self, end, chart):
        xy, coordinates = end
        own = self.axesA if end is self._ends[0] else self.axesB
        own = chart if own is None else own
        ways = {"data": "transData", "axes fraction": "transAxes"}
        place = own._point(*xy)
        if own is not chart:
            if coordinates not in ways:
                raise NotImplementedError("in another chart a place is counted in 'data' or 'axes fraction'")
            if any(isinstance(v, str) for v in place):
                raise NotImplementedError("in another chart a place is two numbers, and no name")
            coordinates = getattr(own, ways[coordinates])
        return (*place, 0.0, *_ground(coordinates, chart))

    def _enter(self, chart):
        index = super()._enter(chart)
        self._waiting["counts"] = False
        self._waiting["only_inside"] = self._inside()
        return index

    def _inside(self):
        """Whether it goes when one of its ends is beyond the chart."""
        return bool(self._annotation_clip) or self._annotation_clip is None and self.axesA is self.axesB is None and "data" in (
            self.coords1, self.coords2
        )  # fmt: skip

    def set_annotation_clip(self, b):
        """Whether it is left out when an end of it is beyond the chart."""
        self._annotation_clip = b
        if self._index is not None:
            self._put("only_inside", self._inside())

    def get_annotation_clip(self):
        return self._annotation_clip


def _after(first, last):
    """The angle where a bow ends that goes against the clock, and never further than once round."""
    return last if first <= last <= first + 360 else first + (last - first) % 360
