"""Faces and lines in space, drawn by a chart or made by themselves."""

import numers as nm

from ._artist import Line2D, PathCollection, ScalarMappable, take
from ._data import colors, many, numbers, values
from ._settings import rcParams
from ._state import CollectionState

AXES = {"x": 0, "y": 1, "z": 2}


def axis_of(zdir, name="zdir"):
    """The number of an axis by its name."""
    if zdir not in AXES:
        raise ValueError(f"{name} is 'x', 'y' or 'z'")
    return AXES[zdir]


def juggled(x, y, z, zdir):
    """What is along `x`, `y` and `z` when a flat chart of `x` and `y` stands across `zdir`, at `z` along it."""
    return {0: (z, x, y), 1: (x, z, y), 2: (x, y, z)}[axis_of(zdir)]


def points_of(rows, width=3):
    """The points of each face or line: all numbers in a row, and how many points each has."""
    if hasattr(rows, "ndim") and rows.ndim == 3 and rows.shape[2] == width:
        return numbers(rows), [int(rows.shape[1])] * int(rows.shape[0])
    flat, sizes = [], []
    for row in rows:
        row = values(row)
        if getattr(row, "ndim", 0) != 2 or row.shape[1] != width:
            raise ValueError(f"the points are rows of {width} numbers")
        flat.extend(row.reshape(-1).tolist())
        sizes.append(int(row.shape[0]))
    return numbers(flat), sizes


def light_of(shade, lightsource):
    """The light on faces as the core takes it."""
    if lightsource is None or not shade:
        return bool(shade)
    return float(lightsource.azdeg), float(lightsource.altdeg)


def lit(given):
    """Arguments with the light as the core takes it, in place of `shade` and `lightsource`."""
    shade, lamp = given.pop("shade", None), given.pop("lightsource", None)
    if shade is None and lamp is None:
        return given
    return given | {"light": light_of(shade is None or shade, lamp)}


class Body(CollectionState, ScalarMappable):
    """Many faces or lines that are one artist. Made by itself, it waits for `add_collection`."""

    _mapped = False
    _width = 2  # how many numbers a point has
    _many = {"edge": "edges"}

    _closed = False

    def _enter(self, chart):
        core = chart.figure._core
        if self._width == 2:
            return core.flat_rows(chart._index, *with_zeros(self._made), self._closed)
        if not hasattr(chart, "get_zlim"):
            raise ValueError("this is in space: the chart needs projection='3d'")
        return (core.faces3 if self._closed else core.lines3)(chart._index, *self._made)

    def _begin(self, name, rows, array, given):
        if array is not None:
            given = given | {"numbers": numbers(array)}
        self._wait(points_of(rows, self._width), take(name, given, self._keys))

    def _put_all(self, given):
        for key, several in self._many.items():
            if key in given:
                one, each = colors(given.pop(key))
                given |= {several: each} if each is not None else {key: one} if one != "face" else {}
        super()._put_all(given)

    def set_array(self, A):
        """A number for each that gives its colour. `None` leaves the colours that were given."""
        if A is not None:
            self._put("numbers", numbers(A))

    _closed = False

    def _replace(self, rows):
        points = points_of(rows, self._width)
        if self._index is None:
            self._made = points
        else:
            self._put("points", points if self._width == 3 else with_zeros(points))

    def _points(self):
        if self._index is None:
            flat, sizes, width = *self._made, self._width
        else:
            (flat, sizes), width = self.figure._core.points3(self.axes._index, self._index), 3
        flat, at, rows = nm.asarray(flat).reshape(len(flat) // width, width), 0, []
        for n in sizes:
            rows.append(flat[at : at + n, : self._width])
            at += n
        return rows


def placed(collection, rows, given):
    from ._shapes import placed  # which are made of the classes here

    placed(collection, rows, given)


def with_zeros(points):
    """Points of a flat chart with a third number."""
    flat, sizes = points
    x, y = flat[0::2].tolist(), flat[1::2].tolist()
    return numbers([v for row in zip(x, y) for v in (*row, 0.0)]), sizes


class PolyCollection(Body):
    """Polygons by their corners: `ax.add_collection(PolyCollection([[(0, 0), (1, 0), (1, 1)], ...]))`."""

    _closed = True
    _keys = ScalarMappable._keys | {
        "color": "color",
        "facecolor": "color",
        "edgecolor": "edge",
        "linewidth": "edge_width",
        "light": "light",
        "numbers": "numbers",
    }
    _closed = True

    def __init__(self, verts, *, array=None, **given):
        if given.get("offsets") is not None:
            placed(self, verts, given | {"array": array})
        else:
            self._begin("PolyCollection", verts, array, given)

    def set_verts(self, verts, closed=True):
        """Other polygons. Colours that were given for each have to be as many."""
        self._replace(verts)


def _dashes(style):
    if isinstance(style, tuple):
        return style
    style = {"solid": "-", "dashed": "--", "dashdot": "-.", "dotted": ":"}.get(style, style)
    name = {"--": "dashed", "-.": "dashdot", ":": "dotted"}.get(style)
    return 0, None if name is None else [float(v) for v in rcParams[f"lines.{name}_pattern"]]


class LineCollection(Body):
    """Lines, each through its own points and with its own colour and width: `ax.add_collection(LineCollection(segments, array=z))`.

    `color` and `linewidth` are one for all, or one for each.
    """

    _keys = ScalarMappable._keys | {
        "color": "color",
        "linewidth": "width",
        "linestyle": "dash",
        "numbers": "numbers",
    }
    _many = {}

    def __init__(self, segments, *, array=None, **given):
        if "colors" in given:
            given["color"] = given.pop("colors")
        if given.get("offsets") is not None:
            placed(self, segments, given | {"array": array})
        else:
            self._begin("LineCollection", segments, array, given)

    def set_segments(self, segments):
        """Other lines. Colours that were given for each have to be as many."""
        self._replace(segments)

    set_verts = set_paths = set_segments

    def get_segments(self):
        """The points of each line."""
        return self._points()

    def get_color(self):
        return self.get_edgecolor()

    get_colors = get_color

    def get_linestyle(self):
        """Where the dashes of each line begin, and how long they and their gaps are: None for a whole line."""
        found = self._waiting.get("dash", "-") if self._index is None else self._get("dash")
        return [_dashes(one) for one in (found if isinstance(found, list) else [found])]

    get_linestyles = get_ls = get_dashes = get_linestyle


class Line3D(Line2D):
    """A line in space."""

    def set_data_3d(self, *data):
        x, y, z = data[0] if len(data) == 1 else data
        self._put("data3", (numbers(x), numbers(y), numbers(z)))

    def get_data_3d(self):
        return tuple(numbers(row) for row in self.figure._core.data3(self.axes._index, self._index))


class Path3DCollection(PathCollection):
    """The points of a scatter."""

    _keys = PathCollection._keys | {"depthshade": "fading"}


class Poly3DCollection(PolyCollection):
    """Faces in space by their corners: a surface, boxes, or those of `verts`."""

    _width = 3

    def __init__(self, verts, *, zsort="average", shade=False, lightsource=None, array=None, **given):
        # What is in front is found for each place, so that `zsort` changes nothing.
        given["light"] = light_of(shade, lightsource)
        self._begin("Poly3DCollection", verts, array, given)


class Line3DCollection(LineCollection):
    """Lines in space, each through its own points: those of a wireframe, arrows, or `lines`."""

    _width = 3


def stood(collection, zs, zdir):
    """Makes a flat collection one in space, across `zdir` and at `zs` along it, which is one for all or one for each."""
    flat, sizes = collection._made
    heights = flat_row(zs)
    if len(heights) == 1:
        heights = heights * len(sizes)
    if len(heights) != len(sizes):
        raise ValueError(f"{len(heights)} zs for {len(sizes)} things")
    at = [z for z, n in zip(heights, sizes) for _ in range(n)]
    rows = zip(*juggled(flat[0::2].tolist(), flat[1::2].tolist(), at, zdir))
    collection._made = numbers([v for row in rows for v in row]), sizes
    collection.__class__ = Poly3DCollection if isinstance(collection, PolyCollection) else Line3DCollection
    if isinstance(collection, PolyCollection):
        collection._waiting.setdefault("light", False)


def flat_row(zs):
    return numbers(zs if many(zs) else [zs]).tolist()


class Collections:
    """The methods of `Axes` for collections of your own."""

    def add_collection(self, collection, autolim=True):
        """Puts one of `vizers.collections` into the chart."""
        if not autolim:
            raise NotImplementedError("vizers always shows all of a collection: set the limits yourself")
        return self._adopt(collection)


MIXINS = [Collections]
PYPLOT = []


class Voxel:
    """One cube of `voxels`."""

    def __init__(self, cubes, index):
        self.cubes, self._index = cubes, index

    def set_facecolor(self, color):
        self.cubes._put("color_at", (self._index, colors(color)[0]))

    set_fc = set_color = set_facecolor

    def set_edgecolor(self, color):
        self.cubes._put("edge_at", (self._index, colors(color)[0]))

    set_ec = set_edgecolor


def each_color(given, shape, name):
    """Colours for a grid of things, one for all or one for each. Where nothing is there may be no colour."""
    if given is None or isinstance(given, str):
        return given
    rows = given.tolist() if hasattr(given, "tolist") else list(given)
    if rows and isinstance(rows[0], (int, float)):
        return colors(rows)[0]
    rows = [rows]
    for n in shape:
        if any(not many(row) or len(row) != n for row in rows):
            raise ValueError(f"{name} are one for all, or one for each place of the grid")
        rows = [item for row in rows for item in row]
    return ["none" if c is None or c == "" else c if isinstance(c, str) else tuple(map(float, c)) for c in rows]
