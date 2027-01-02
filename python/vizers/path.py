"""Lines and curves with the names of `matplotlib.path`: `Path(vertices, codes)`."""

import numers as nm

from . import _vizers
from ._data import numbers, values

__all__ = ["Path", "get_path_collection_extents"]

_Core = _vizers.Path


def _rows(flat):
    return nm.asarray(flat, dtype=nm.float64).reshape(len(flat) // 2, 2)


class Path:
    """Points, and for each a code that says how the line comes to it. Without codes they are joined by straight lines."""

    STOP, MOVETO, LINETO, CURVE3, CURVE4, CLOSEPOLY = 0, 1, 2, 3, 4, 79
    NUM_VERTICES_FOR_CODE = {STOP: 1, MOVETO: 1, LINETO: 1, CURVE3: 2, CURVE4: 3, CLOSEPOLY: 1}

    def __init__(self, vertices, codes=None, _interpolation_steps=1, closed=False, readonly=False):
        self.vertices = nm.asarray(values(vertices))
        if self.vertices.ndim != 2 or self.vertices.shape[1] != 2:
            raise ValueError("the vertices of a path are rows of two numbers")
        if codes is not None:
            codes = [int(c) for c in codes]
            if len(codes) != len(self.vertices):
                raise ValueError(f"{len(self.vertices)} vertices need as many codes, not {len(codes)}")
        elif closed and len(self.vertices):
            codes = [self.MOVETO, *[self.LINETO] * (len(self.vertices) - 2), self.CLOSEPOLY]
        self.codes = None if codes is None else nm.asarray(codes)
        self._interpolation_steps, self.should_simplify, self.readonly = _interpolation_steps, False, readonly

    @property
    def _core(self):
        codes = None if self.codes is None else [int(c) for c in self.codes.tolist()]
        return _Core(numbers(self.vertices), codes)

    @classmethod
    def _of(cls, core):
        flat, codes = core.parts()
        return cls(_rows(flat), codes)

    def _with(self, vertices):
        """The same codes for other points."""
        return Path(vertices, None if self.codes is None else self.codes.tolist(), self._interpolation_steps)

    def __len__(self):
        return len(self.vertices)

    def __repr__(self):
        return f"Path({self.vertices!r}, {self.codes!r})"

    def __copy__(self):
        return self._with(self.vertices.copy())

    def copy(self):
        return self.__copy__()

    deepcopy = copy

    def __deepcopy__(self, memo):
        return self.__copy__()

    # ------------------------------------------------------------------------------------------------------ others

    @classmethod
    def make_compound_path(cls, *args):
        """All of these as one."""
        args = [p for p in args if len(p)]
        if not args:
            return cls(nm.zeros((0, 2)), [])
        codes = []
        for path in args:
            own = path.codes.tolist() if path.codes is not None else [cls.MOVETO] + [cls.LINETO] * (len(path) - 1)
            codes += own
        return cls(nm.concatenate([p.vertices for p in args]), codes)

    @classmethod
    def make_compound_path_from_polys(cls, XY):
        """Polygons with equally many corners as one path, from rows of their corners."""
        XY = nm.asarray(values(XY))
        count, sides, two = XY.shape
        if two != 2:
            raise ValueError("the corners are rows of two numbers")
        rows = [v for poly in XY.tolist() for v in (*poly, poly[0])]
        return cls(nm.asarray(rows), ([cls.MOVETO] + [cls.LINETO] * (sides - 1) + [cls.CLOSEPOLY]) * count)

    def transformed(self, transform):
        """Where a transform takes it."""
        return self._with(transform.transform(self.vertices))

    def interpolated(self, steps):
        """The same line with every straight part cut into so many."""
        return self if steps == 1 or not len(self) else Path._of(self._core.finer(int(steps)))

    def cleaned(self, transform=None, remove_nans=False, clip=None, *, simplify=False, curves=False, **_):
        """Straight lines in place of its curves, unless `curves` are wanted."""
        path = self if transform is None else self.transformed(transform)
        if curves:
            return path
        rows, codes = [], []
        for line in path.to_polygons(closed_only=False):
            rows += line.tolist()
            codes += [self.MOVETO] + [self.LINETO] * (len(line) - 1)
        return Path(nm.asarray(rows).reshape(len(rows), 2), codes)

    def clip_to_bbox(self, bbox, inside=True):
        """What of its area is in a box."""
        if not inside:
            raise NotImplementedError("vizers keeps what is in a box, and not what is around it")
        return Path._of(self._core.within([*bbox]))

    def to_polygons(self, transform=None, width=0, height=0, closed_only=True):
        """The points of each line in it, with curves as many straight parts."""
        path = self if transform is None else self.transformed(transform)
        out = []
        for flat, closed in path._core.lines():
            if (closed or closed_only) and flat[:2] != flat[-2:]:
                flat = flat + flat[:2]
            if len(flat) >= (6 if closed_only else 2):
                out.append(_rows(flat))
        return out

    def iter_segments(self, transform=None, **_):
        """Its steps one by one: the numbers of the points, and the code."""
        path = self if transform is None else self.transformed(transform)
        rows = path.vertices.tolist()
        codes = path.codes.tolist() if path.codes is not None else [self.MOVETO] + [self.LINETO] * (len(rows) - 1)
        i = 0
        while i < len(rows) and codes[i] != self.STOP:
            n = self.NUM_VERTICES_FOR_CODE[codes[i]]
            yield nm.asarray([v for row in rows[i : i + n] for v in row]), codes[i]
            i += n

    # --------------------------------------------------------------------------------------------- what can be asked

    def get_extents(self, transform=None, **_):
        """The box around it, as far as its curves really go."""
        from .transforms import Bbox

        found = (self if transform is None else transform.transform_path(self))._core.reach()
        return Bbox.null() if found is None else Bbox.from_extents(*found)

    def contains_point(self, point, transform=None, radius=0.0):
        """Whether a point is in its inside. With `radius` the line around it is so wide, and counts as well."""
        return bool(self.contains_points([point], transform, radius)[0])

    def contains_points(self, points, transform=None, radius=0.0):
        path = self if transform is None else self.transformed(transform)
        return nm.asarray(path._core.holds(numbers(points), abs(float(radius))))

    def contains_path(self, path, transform=None):
        """Whether all points of another one are in it."""
        other = path if transform is None else path.transformed(transform)
        return bool(self.contains_points(other.vertices).all())

    def intersects_path(self, other, filled=True):
        """Whether the two cross, or with `filled` one is inside of the other."""
        return self._core.crosses(other._core, bool(filled))

    def intersects_bbox(self, bbox, filled=True):
        return self._core.crosses_box([*bbox], bool(filled))

    # ------------------------------------------------------------------------------------------------- known shapes

    @classmethod
    def _named(cls, name, *given):
        return cls._of(_Core.named(name, [float(v) for v in given]))

    @classmethod
    def unit_rectangle(cls):
        return cls._named("rectangle")

    @classmethod
    def unit_regular_polygon(cls, numVertices):
        """As many equal sides, with a corner at the top, in a circle of radius 1."""
        return cls._named("polygon", numVertices)

    @classmethod
    def unit_regular_star(cls, numVertices, innerCircle=0.5):
        return cls._named("star", numVertices, innerCircle)

    @classmethod
    def unit_regular_asterisk(cls, numVertices):
        """Lines from the middle."""
        return cls.unit_regular_star(numVertices, 0.0)

    @classmethod
    def unit_circle(cls):
        return cls._named("circle", 0, 0, 1)

    @classmethod
    def circle(cls, center=(0.0, 0.0), radius=1.0, readonly=False):
        return cls._named("circle", *center, radius)

    @classmethod
    def unit_circle_righthalf(cls):
        return cls._named("half")

    @classmethod
    def arc(cls, theta1, theta2, n=None, is_wedge=False):
        """A part of the circle of radius 1 between two angles in degrees, against the clock."""
        turns = (theta2 - theta1) / 360
        full = round(turns) != 0 and abs(turns - round(turns)) <= 1e-12
        end = theta1 + 360 if full else theta2 - 360 * (turns // 1)
        if n is not None and n < 1:
            raise ValueError("n must be >= 1 or None")
        return cls._named("wedge" if is_wedge else "arc", theta1, end, n or 0)

    @classmethod
    def wedge(cls, theta1, theta2, n=None):
        return cls.arc(theta1, theta2, n, True)


def get_path_collection_extents(master_transform, paths, transforms, offsets, offset_transform):
    """The box around paths, each through the transform with its number and moved by an offset."""
    from .transforms import Affine2D, Bbox

    paths, offsets = list(paths), [tuple(o) for o in offsets] or [(0.0, 0.0)]
    boxes = []
    for i in range(max(len(paths), len(offsets))):
        way = Affine2D(transforms[i % len(transforms)]) if len(transforms) else Affine2D()
        x, y = offset_transform.transform(offsets[i % len(offsets)]).tolist()
        boxes.append(paths[i % len(paths)].get_extents(way + master_transform).translated(x, y))
    return Bbox.union(boxes)
