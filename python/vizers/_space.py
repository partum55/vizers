"""Charts in space: what `projection="3d"` gives."""

import math

import numers as nm

from . import _vizers
from ._artist import Artist, Line2D, PathCollection, only, take
from ._axis import Axis
from ._data import flat, many, numbers, parse_format, values
from .colors import colormap_parts


class Line3D(Line2D):
    def set_data_3d(self, *data):
        x, y, z = data[0] if len(data) == 1 else data
        self._put("data3", (numbers(x), numbers(y), numbers(z)))


class Path3DCollection(PathCollection):
    """The points of a scatter."""


class Poly3DCollection(Artist):
    """The faces of a surface, or boxes."""

    _keys = Artist._keys | {"color": "color", "edgecolor": "edge", "linewidth": "edge_width", "shade": "shade"}


class Line3DCollection(Artist):
    """The lines of a wireframe."""

    _keys = Artist._keys | {"color": "color", "linewidth": "width"}


class Axes3D:
    """A chart in space.

    What is in front hides what is behind, also where surfaces cross, and everything is cut at the limits. `zorder` only
    decides between things at one place.
    """

    def __init__(self, figure, index):
        super().__init__(figure, index)
        self.zaxis = Axis(self, 2)
        self.view_init()

    def __init_subclass__(cls, **rest):
        """Refuses the charts that lie on a page: in space they would be drawn as something else than was asked for."""
        super().__init_subclass__(**rest)
        from . import _axis, _charts

        for name in ("bar", "hist", *_charts.PYPLOT):
            if name not in _axis.PYPLOT and name not in Axes3D.__dict__ and callable(getattr(cls, name, None)):
                setattr(cls, name, _flat_only(name))

    # ----------------------------------------------------------------------------------------------------- camera

    @property
    def elev(self):
        return self.figure._core.angles(self._index)[0]

    @property
    def azim(self):
        return self.figure._core.angles(self._index)[1]

    def view_init(self, elev=None, azim=None, roll=None, **rest):
        """Puts the camera `elev` degrees over the floor and `azim` degrees around it. Without a number, back to where it was
        at first."""
        only("view_init", ["roll"] * bool(roll) + list(rest))
        self.figure._core.view(
            self._index, 30.0 if elev is None else float(elev), -60.0 if azim is None else float(azim)
        )

    def set_proj_type(self, proj_type, focal_length=None):
        """`"persp"` makes what is near larger, and `"ortho"` does not."""
        if proj_type not in ("persp", "ortho"):
            raise ValueError("proj_type is 'persp' or 'ortho'")
        distance = math.inf if proj_type == "ortho" else 5.0 * (1.0 if focal_length is None else focal_length)
        self.figure._core.view_from(self._index, distance)

    def set_box_aspect(self, aspect, *, zoom=1):
        """How long the sides of the box are beside each other: (1, 1, 1) is a cube. `None` is (4, 4, 3)."""
        only("set_box_aspect", ["zoom"] * (zoom != 1))
        self.figure._core.box_sides(self._index, None if aspect is None else [float(v) for v in aspect])

    def set_aspect(self, aspect):
        """`"equal"` gives a unit the same length along all three axes as they are now; `"auto"` is the box of before."""
        if aspect not in ("equal", "auto"):
            raise NotImplementedError(
                "in space the aspect is 'equal' or 'auto': for a box of your own take set_box_aspect"
            )
        self.figure._core.equal_box(self._index) if aspect == "equal" else self.set_box_aspect(None)

    # ----------------------------------------------------------------------------------------------------- charts

    def plot(self, xs, ys, *args, zdir="z", **given):
        """A line through points: `plot(x, y, z)`, `plot(x, y, z, "r--o")`. One number for `z` is a line at that height."""
        _only_up("plot", zdir)
        args = list(args)
        zs = given.pop("zs", 0.0) if not args or isinstance(args[0], str) else args.pop(0)
        text = args.pop(0) if args else ""
        if args:
            raise TypeError("plot takes x, y, z and a format")
        look = take("plot", parse_format(text), Line2D._keys) | take("plot", given, Line2D._keys)
        return [self._add(Line3D, self.figure._core.line3(self._index, flat(xs), flat(ys), flat(zs)), look)]

    def scatter(self, xs, ys, zs=0, zdir="z", s=None, c=None, depthshade=False, marker=None, **given):
        """Points. `c` is a colour, one for each point, or numbers that `cmap` turns into colours."""
        _only_up("scatter", zdir)
        only("scatter", ["depthshade"] * bool(depthshade))
        cmap, vmin, vmax = given.pop("cmap", None), given.pop("vmin", None), given.pop("vmax", None)
        x, y, z = flat(xs), flat(ys), flat(zs)
        if _are_numbers(c, max(map(len, (x, y, z)))):
            c = _vizers.mapped(numbers(c), colormap_parts(cmap or "viridis"), vmin, vmax)
        else:
            only("scatter with colours that are not numbers", _named(cmap=cmap, vmin=vmin, vmax=vmax))
        look = take("scatter", {"color": c, "marker": marker} | given, PathCollection._keys)
        if look.get("edge") == "face":
            del look["edge"]
        if s is not None:
            look["sizes"] = numbers(s) ** 0.5
        return self._add(Path3DCollection, self.figure._core.scatter3(self._index, x, y, z), look)

    def plot_surface(self, X, Y, Z, *, cmap=None, vmin=None, vmax=None, antialiased=None, **given):
        """A surface over a grid, as `meshgrid` gives it; `X` may be one value a column and `Y` one a row.

        Without `cmap` or `color`, low parts are close to the slide's colour and high ones stand out. All rows and columns are
        drawn, up to 200 each way; `rcount` and `ccount`, or `rstride` and `cstride`, take fewer or more. `antialiased`
        changes nothing: edges are always smooth.
        """
        steps, given = _steps("plot_surface", given)
        look = take("plot_surface", given, Poly3DCollection._keys)
        if cmap is not None:
            if "color" in look:
                raise ValueError("a surface has a color or a cmap, not both")
            look["map"] = colormap_parts(cmap)
        if vmin is not None or vmax is not None:
            look["range"] = (vmin, vmax)
        if look.get("edge") is None and "edge_width" in look:
            del look["edge_width"]  # with no colour for them there are no edges, as in matplotlib
        return self._sheet(Poly3DCollection, X, Y, Z, look | steps)

    def plot_wireframe(self, X, Y, Z, **given):
        """The same as a net of lines: at most 30 each way unless `rcount`, `ccount`, `rstride` or `cstride` say more."""
        steps, given = _steps("plot_wireframe", given)
        return self._sheet(Line3DCollection, X, Y, Z, take("plot_wireframe", given, Line3DCollection._keys) | steps)

    def _sheet(self, kind, X, Y, Z, look):
        rows, columns = _shape(Z)
        for name, data in (("X", X), ("Y", Y)):
            shape = getattr(values(data), "shape", ())
            if len(shape) > 1 and tuple(shape) != (rows, columns):
                raise ValueError(f"{name} is {tuple(shape)} and Z is {(rows, columns)}")
        index = self.figure._core.surface(
            self._index, numbers(X), numbers(Y), numbers(Z), columns, kind is Line3DCollection
        )
        return self._add(kind, index, look)

    def bar3d(self, x, y, z, dx, dy, dz, color=None, *, shade=True, **given):
        """Boxes with a corner at `x`, `y`, `z` and the sizes `dx`, `dy`, `dz`. `x` and `y` may be names."""
        look = take("bar3d", {"color": color, "shade": bool(shade)} | given, Poly3DCollection._keys)
        corner, sizes = tuple(flat(v) for v in (x, y, z)), [numbers(v) for v in (dx, dy, dz)]
        return self._add(Poly3DCollection, self.figure._core.bars3(self._index, corner, sizes), look)

    plot3D, scatter3D = plot, scatter

    # ------------------------------------------------------------------------------------------------------- axes

    def text(self, x, y, z, s, zdir=None, **given):
        """Words at a point in space. They always face the reader."""
        if zdir is not None:
            raise NotImplementedError("words in space face the reader: vizers has no zdir of text")
        return self._text_at((x, y, float(z), "data", "data"), s, given)

    text3D = text

    def text2D(self, x, y, s, **given):
        """Words on the page, at parts of the chart: `transform=ax.transAxes` is what they have by themselves."""
        given.pop("transform", None)
        return self._text_at((x, y, 0.0, "axes fraction", "axes fraction"), s, given)

    def set_zlabel(self, label, **rest):
        only("set_zlabel", rest)
        self._axis(2, "label", str(label))

    def set_zlim(self, bottom=None, top=None):
        return self._set_limits(2, bottom, top)

    def get_zlim(self):
        return self.figure._core.limits(self._index, 2)

    def set_xlim3d(self, *args, **given):
        return self.set_xlim(*args, **given)

    def set_ylim3d(self, *args, **given):
        return self.set_ylim(*args, **given)

    set_zlim3d, get_zlim3d = set_zlim, get_zlim

    def get_xlim3d(self):
        return self.get_xlim()

    def get_ylim3d(self):
        return self.get_ylim()

    def get_zaxis(self):
        return self.zaxis

    def set_axis_on(self):
        self.axis("on")

    def invert_zaxis(self):
        self._invert(2)

    def set_zinverted(self, inverted):
        self.zaxis.set_inverted(inverted)

    def get_zinverted(self):
        return self.zaxis.get_inverted()

    zaxis_inverted = get_zinverted

    def set_zscale(self, value, **given):
        self._set_scale(2, value, given)

    def get_zscale(self):
        return self._kind_of(2)[0]

    def semilogz(self, *args, **given):
        """`plot` with a logarithmic `z`."""
        self.set_zscale("log", **{k: given.pop(k) for k in ("base", "subs", "nonpositive") if k in given})
        return self.plot(*args, **given)

    def set_zbound(self, lower=None, upper=None):
        self._bound(2, lower, upper)

    def get_zbound(self):
        return tuple(sorted(self.get_zlim()))

    def set_zmargin(self, m):
        self._margin(2, m)

    def get_zmargin(self):
        return self._get_margin(2)

    def get_autoscalez_on(self):
        return self._follows(2)

    def set_autoscalez_on(self, b):
        if not b or not self._follows(2):
            self.autoscale(bool(b), "z")

    def get_zticks(self, *, minor=False):
        return self.zaxis.get_ticklocs(minor=minor)

    def get_zticklabels(self, minor=False, which=None):
        return self.zaxis.get_ticklabels(minor, which)

    def get_zmajorticklabels(self):
        return self.zaxis.get_majorticklabels()

    def get_zminorticklabels(self):
        return self.zaxis.get_minorticklabels()

    def zaxis_date(self, tz=None):
        """Shows the numbers of `z` as dates: days since 1970."""
        self.zaxis.axis_date(tz)

    def sharez(self, other):
        """Gives this chart the limits of `z` of another one."""
        self.figure._core.share(self._index, other._index, 2)

    def shareview(self, other):
        """Puts the camera where that of another chart is now."""
        self.view_init(other.elev, other.azim)

    def set_zticks(self, ticks, labels=None, **rest):
        self._set_ticks(2, ticks, labels, **rest)

    def set_zticklabels(self, labels, **rest):
        self._set_ticks(2, None, labels, **rest)

    def _rotate(self, axis, rotation):
        raise NotImplementedError("vizers does not turn the numbers of a chart in space")

    def grid(self, visible=True, **rest):
        """Draws or hides the lines on the walls."""
        only("grid", rest)
        for i in range(3):
            self._axis(i, "grid", bool(visible))

    def set(self, **given):
        limits = given.pop("zlim", None)
        super().set(**given)
        if limits is not None:
            self.set_zlim(*limits)


def _flat_only(name):
    def refuse(self, *args, **given):
        instead = ": take bar3d" if name == "bar" else ""
        raise NotImplementedError(f"{name} is a chart on a page, and these axes are in space{instead}")

    refuse.__name__, refuse._refuses = name, True
    return refuse


def _only_up(name, zdir):
    if zdir != "z":
        raise NotImplementedError(f"vizers has no zdir={zdir!r} of {name}: give x, y and z in their own order")


def _shape(Z):
    shape = tuple(getattr(nm.asarray(Z), "shape", ()))
    if len(shape) != 2:
        raise ValueError("Z is a grid of heights, with rows and columns")
    return shape


def _steps(name, given):
    """Every which row and column is drawn, or how many there are at most."""
    strides, counts = ([given.pop(k, None) for k in keys] for keys in (("rstride", "cstride"), ("rcount", "ccount")))
    for stride, count, axis in zip(strides, counts, "rc"):
        if stride is not None and count is not None:
            raise ValueError(f"{name} takes {axis}count or {axis}stride, not both")
    found = {"steps": strides, "most": counts}
    return {k: [None if n is None else int(n) for n in v] for k, v in found.items() if v != [None, None]}, given


def _named(**given):
    return [k for k, v in given.items() if v is not None]


def _are_numbers(c, n):
    if c is None or isinstance(c, str) or not many(c):
        return False
    c = values(c)
    return not isinstance(c, list) and c.ndim == 1 and len(c) == n


MIXINS = []
PYPLOT = []
PROJECTIONS = {"3d": Axes3D}
