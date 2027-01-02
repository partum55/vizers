"""Many shapes as one artist: outlines, and places that they are put at."""

from ._artist import PathCollection as Points
from ._artist import ScalarMappable, take
from ._bodies import LineCollection, PolyCollection
from ._data import colors, many, numbers, values
from ._state import CollectionState, _rows
from .path import Path
from .transforms import IdentityTransform, as_transform


def _pairs(offsets):
    """Rows of two numbers, also for one alone."""
    rows = numbers(offsets)
    if rows.size % 2 or rows.ndim > 2:
        raise ValueError("offsets are rows of two numbers")
    return rows.reshape(-1)


def _each(value):
    """One number for all, or one for each."""
    return [float(v) for v in values(value).reshape(-1).tolist()] if many(value) else [float(value)]


class Collection(CollectionState, ScalarMappable):
    """Shapes that are one artist. What there is less of than there are shapes is taken in turn: outlines, places, colours and
    lines alike. Made by itself, it waits for `add_collection`.

    `offsets` are places for the shapes, and `offset_transform` says what their numbers mean: pixels, unless it is given.
    """

    _keys = ScalarMappable._keys | {
        "color": "color",
        "facecolor": "color",
        "edgecolor": "edge",
        "linewidth": "edge_width",
        "linestyle": "dash",
        "hatch": "hatch",
        "numbers": "numbers",
        "offset_transform": "places_through",
    }
    _mapped, _filled = False, True
    _unit = None  # how long 1 is in the outlines, for shapes with a size of their own

    def _begin(self, outlines, given, *, offsets=None, offset_transform=None, array=None, turns=()):
        """Waits with the outlines, which are paths, and with what happens to each of them first."""
        self._outlines, self._turns = list(outlines), [tuple(t) for t in turns]
        self._offsets = None if offsets is None else _pairs(offsets)
        self._offset_transform = offset_transform
        look = take(type(self).__name__, given, self._keys)
        if array is not None:
            look["numbers"] = numbers(array).reshape(-1)
        self._wait(True, look)

    def _enter(self, chart):
        core = chart.figure._core
        index = core.shapes(chart._index, [p._core for p in self._outlines])
        put = lambda key, value: core.set_artist(chart._index, index, key, value)
        if self._turns:
            put("turns", self._turns)
        put("unit", self._unit)
        put("filled", self._filled)
        if self._offsets is not None:
            put("places", self._offsets)
            put("places_through", self.get_offset_transform()._core)
        return index

    def _put(self, key, value):
        if key == "numbers":
            value = numbers(value).reshape(-1)
        super()._put(key, value)

    def _put_all(self, given):
        if "edge" in given:
            one, each = colors(given.pop("edge"))
            given |= {"edges": each} if each is not None else {"edge": one} if one != "face" else {}
        if "edge_width" in given:
            given["edge_width"] = numbers(_each(given["edge_width"]))
        if isinstance(given.get("dash"), list):
            given["dashes"] = given.pop("dash")
        super()._put_all(given)

    def _replace(self, **parts):
        """Other outlines, or others sizes of them, now or for later."""
        for key, value in parts.items():
            setattr(self, f"_{key}", value)
            if self._index is not None:
                self._put(key, [p._core for p in value] if key == "outlines" else value)

    def set_array(self, A):
        """A number for each that gives its colour. `None` leaves the colours that were given."""
        if A is not None:
            self._put("numbers", A)

    def get_paths(self):
        """The outline of each, before it is put at its place."""
        return list(self._outlines)

    def set_paths(self, paths):
        self._replace(outlines=list(paths))

    def get_offsets(self):
        """Where each is put, as a row of two numbers."""
        found = [0.0, 0.0] if self._offsets is None else self._offsets.tolist()
        return _rows(zip(found[::2], found[1::2]), 2)

    def set_offsets(self, offsets):
        self._offsets = _pairs(offsets)
        if self._index is not None:
            self._put("places", self._offsets)
            self._put("places_through", self.get_offset_transform()._core)

    def get_offset_transform(self):
        """What the numbers of its places mean."""
        return as_transform(self._offset_transform, self.axes) or IdentityTransform()

    def set_offset_transform(self, offset_transform):
        self._offset_transform = offset_transform
        if self._index is not None:
            self._put("places_through", self.get_offset_transform()._core)


class PatchCollection(Collection):
    """Shapes of `vizers.patches`. With `match_original` each keeps its own look."""

    def __init__(self, patches, *, match_original=False, **given):
        patches = list(patches)
        if match_original:
            waiting = [p._waiting for p in patches]
            inside = lambda w: w.get("color", "C0") if w.get("filled", True) else "none"
            given["facecolor"] = [inside(w) for w in waiting]
            given["edgecolor"] = [
                w.get("edge", "none" if w.get("filled", True) else w.get("color", "C0")) for w in waiting
            ]
            given["linewidth"] = [w.get("edge_width", 1.0) for w in waiting]
            given["linestyle"] = [w.get("dash", "-") for w in waiting]
        outlines = [
            p.get_path().transformed(p.get_transform()) if p._index is None and p.is_transform_set() else p.get_path()
            for p in patches
        ]
        self._begin(outlines, given, **_places(given))


def _places(given):
    """What says where shapes are, out of the arguments of a collection."""
    return {k: given.pop(k) for k in ("offsets", "offset_transform", "array") if k in given}


class _Sized(Collection):
    """Shapes with a size on the page, wherever they stand."""

    _unit, _whole = "points", 1.0  # how large one is whose area is 1
    _turn = 0.0

    def _start(self, outlines, sizes, given):
        self._sizes = None if sizes is None else _each(sizes)
        self._begin(outlines, given, turns=self._grown(), **_places(given))

    def _grown(self):
        size = [1.0] if self._sizes is None else [v**0.5 * self._whole for v in self._sizes]
        return [_turned(v, v, self._turn) for v in size]

    def get_sizes(self):
        """Areas in points squared, one for all or one for each."""
        return numbers(self._sizes or [])

    def set_sizes(self, sizes, dpi=72.0):
        self._sizes = None if sizes is None else _each(sizes)
        self._replace(turns=self._grown())


def _turned(width, height, angle):
    from .transforms import Affine2D

    return tuple(Affine2D().scale(width, height).rotate(angle)._core.numbers)


class _Scattered(type(Collection)):
    """Lets the points of a scatter be of this class too, as they are in matplotlib."""

    def __instancecheck__(cls, thing):
        return super().__instancecheck__(thing) or cls is PathCollection and isinstance(thing, Points)


class PathCollection(_Sized, metaclass=_Scattered):
    """Paths at places, each as large as its area in `sizes` says, in points squared. What `scatter` gives is one too."""

    def __init__(self, paths, sizes=None, **given):
        self._start(paths, sizes, given)


class RegularPolyCollection(_Sized):
    """Polygons with as many equal sides, turned by `rotation` in radians, at places."""

    _whole = 3.141592653589793**-0.5
    _outline = staticmethod(Path.unit_regular_polygon)

    def __init__(self, numsides, *, rotation=0, sizes=(1,), **given):
        self._numsides, self._turn = numsides, rotation
        self._start([self._outline(numsides)], sizes, given)

    def get_numsides(self):
        return self._numsides

    def get_rotation(self):
        return self._turn


class StarPolygonCollection(RegularPolyCollection):
    """Stars with as many points, at places."""

    _outline = staticmethod(Path.unit_regular_star)


class AsteriskPolygonCollection(RegularPolyCollection):
    """Stars of lines, at places."""

    _outline = staticmethod(Path.unit_regular_asterisk)


class CircleCollection(_Sized):
    """Circles at places, by their areas in points squared."""

    _whole = 3.141592653589793**-0.5

    def __init__(self, sizes, **given):
        self._start([Path.unit_circle()], sizes, given)


class EllipseCollection(Collection):
    """Ellipses at places, by their widths, heights and angles in degrees. `units` says how long 1 is: "points", "dots", "inches",
    "width" and "height" of the chart, or as along its axes: "x", "y" or "xy"."""

    def __init__(self, widths, heights, angles, *, units="points", **given):
        self._unit = units
        self._parts = [_each(v) for v in (widths, heights, angles)]
        self._begin([Path.circle((0, 0), 0.5)], given, turns=self._grown(), **_places(given))

    def _grown(self):
        n = max(len(part) for part in self._parts)
        rows = ([part[i % len(part)] for part in self._parts] for i in range(n))
        return [_turned(w, h, a * 3.141592653589793 / 180) for w, h, a in rows]

    def _again(self, which, value):
        self._parts[which] = _each(value)
        self._replace(turns=self._grown())

    def set_widths(self, widths):
        self._again(0, widths)

    def set_heights(self, heights):
        self._again(1, heights)

    def set_angles(self, angles):
        self._again(2, angles)

    def get_widths(self):
        return numbers(self._parts[0])

    def get_heights(self):
        return numbers(self._parts[1])

    def get_angles(self):
        return numbers(self._parts[2])


class PlacedLines(Collection, LineCollection):
    """Lines that are put at places."""

    _keys = Collection._keys | {"color": "edge", "facecolor": "color", "linewidth": "edge_width"}
    _filled = False

    def get_segments(self):
        """The points of each line."""
        return [path.vertices for path in self._outlines]

    def set_segments(self, segments):
        self.set_paths([Path(s) for s in segments])

    set_verts = set_segments


class PlacedPolygons(Collection, PolyCollection):
    """Polygons that are put at places."""

    def set_verts(self, verts, closed=True):
        self.set_paths([Path(v, closed=closed) for v in verts])


def placed(collection, rows, given):
    """Makes lines or polygons shapes with places, if they were given some."""
    closed = isinstance(collection, PolyCollection)
    collection.__class__ = PlacedPolygons if closed else PlacedLines
    path = (lambda row: Path([*values(row).tolist(), [0, 0]], closed=True)) if closed else Path
    Collection._begin(collection, [path(row) for row in rows], given, **_places(given))


__all__ = [
    "AsteriskPolygonCollection", "CircleCollection", "Collection", "EllipseCollection", "PatchCollection", "PathCollection",
    "RegularPolyCollection", "StarPolygonCollection",
]  # fmt: skip
