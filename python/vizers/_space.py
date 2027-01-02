"""Charts in space: what `projection="3d"` gives."""

import functools
import math

import numers as nm

from . import _table
from ._artist import Line2D, only, scatter_look, take
from ._axis import Axis
from ._bodies import (
    Line3D,
    Line3DCollection,
    Path3DCollection,
    Poly3DCollection,
    Voxel,
    axis_of,
    each_color,
    juggled,
    light_of,
    lit,
    stood,
)  # fmt: skip
from ._data import flat, numbers, parse_format, values
from ._fields import matrix
from ._stats import StemContainer, error_rows, every_of, stem_look
from .tri import triangulation


def _ends_at_limits(draw):
    """Takes `axlim_clip`, which says what is always so here: nothing in space goes on beyond the limits."""

    @functools.wraps(draw)
    def method(self, *args, axlim_clip=True, **given):
        if not axlim_clip:
            raise NotImplementedError("what is in space always ends at the limits: leave axlim_clip out, or widen them")
        return draw(self, *args, **given)

    return method


@_table.takes_data_in_space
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

    @property
    def roll(self):
        return self.figure._core.tilt(self._index, None, None)[0]

    def view_init(self, elev=None, azim=None, roll=None, vertical_axis="z", share=False):
        """Puts the camera `elev` degrees over the floor and `azim` degrees around it, tilted by `roll`. Without a number, back
        to where it was at first."""
        if vertical_axis != "z":
            raise NotImplementedError("vizers has z going up")
        if share:
            raise NotImplementedError("vizers turns each chart by itself: call view_init of each")
        self.figure._core.tilt(self._index, 0.0 if roll is None else float(roll), None)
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
        """How long the sides of the box are beside each other: (1, 1, 1) is a cube. `None` is (4, 4, 3). `zoom` makes all of it
        larger, if need be than the room that it has."""
        if not zoom > 0:
            raise ValueError("zoom is a number over zero")
        self.figure._core.tilt(self._index, None, float(zoom))
        self.figure._core.box_sides(self._index, None if aspect is None else [float(v) for v in aspect])

    def set_aspect(self, aspect):
        """`"equal"` gives a unit the same length along all three axes as they are now, `"equalxy"`, `"equalxz"` and `"equalyz"`
        along two of them; `"auto"` is the box of before."""
        if aspect not in ("equal", "equalxy", "equalxz", "equalyz", "auto"):
            raise NotImplementedError(
                "in space the aspect is 'equal', 'equalxy', 'equalxz', 'equalyz' or 'auto': for a box of your own take set_box_aspect"
            )
        if aspect == "auto":
            self.set_box_aspect(None)
        else:
            self.figure._core.equal_box(self._index, [k in (aspect[5:] or "xyz") for k in "xyz"])

    # ----------------------------------------------------------------------------------------------------- charts

    @_ends_at_limits
    def plot(self, xs, ys, *args, zdir="z", **given):
        """A line through points: `plot(x, y, z)`, `plot(x, y, z, "r--o")`. One number for `z` is a line at that height. With
        `zdir` the line stands across another axis, and `z` goes along that one."""
        args = list(args)
        zs = given.pop("zs", 0.0) if not args or isinstance(args[0], str) else args.pop(0)
        text = args.pop(0) if args else ""
        if args:
            raise TypeError("plot takes x, y, z and a format")
        look = take("plot", parse_format(text), Line2D._keys) | take("plot", given, Line2D._keys)
        x, y, z = juggled(flat(xs), flat(ys), flat(zs), zdir)
        return [self._add(Line3D, self.figure._core.line3(self._index, x, y, z), look)]

    @_ends_at_limits
    def scatter(self, xs, ys, zs=0, zdir="z", s=None, c=None, depthshade=False, marker=None, **given):
        """Points. `c` is a colour, one for each point, or numbers that `cmap` turns into colours. With `depthshade` those that
        are far are paler."""
        x, y, z = juggled(flat(xs), flat(ys), flat(zs), zdir)
        look = scatter_look(max(map(len, (x, y, z))), s, c, marker, given) | {"fading": bool(depthshade)}
        return self._add(Path3DCollection, self.figure._core.scatter3(self._index, x, y, z), look)

    @_ends_at_limits
    def plot_surface(
        self, X, Y, Z, *, cmap=None, norm=None, vmin=None, vmax=None, antialiased=None, facecolors=None, **given
    ):
        """A surface over a grid, as `meshgrid` gives it; `X` may be one value a column and `Y` one a row.

        Without `cmap` or `color`, low parts are close to the slide's colour and high ones stand out. All rows and columns are
        drawn, up to 200 each way; `rcount` and `ccount`, or `rstride` and `cstride`, take fewer or more. `antialiased`
        changes nothing: edges are always smooth. `facecolors` has a colour for each point of the grid, and a face takes that of
        its first corner. `lightsource` says where the light comes from.
        """
        steps, given = _steps("plot_surface", lit(given))
        look = take("plot_surface", given, Poly3DCollection._keys)
        if cmap is not None:
            if "color" in look:
                raise ValueError("a surface has a color or a cmap, not both")
            look["map"] = cmap
        look |= {k: v for k, v in (("norm", norm), ("vmin", vmin), ("vmax", vmax)) if v is not None}
        if look.get("edge") is None and "edge_width" in look:
            del look["edge_width"]  # with no colour for them there are no edges, as in matplotlib
        if facecolors is not None:
            rows, columns = len(facecolors), len(facecolors[0])
            look["cells"] = columns, each_color(facecolors, (rows, columns), "facecolors")
        artist = self._sheet(Poly3DCollection, X, Y, Z, look | steps)
        artist._mapped = "color" not in look and facecolors is None
        return artist

    @_ends_at_limits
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

    @_ends_at_limits
    def plot_trisurf(self, *args, Z=None, color=None, norm=None, vmin=None, vmax=None, antialiased=None, **given):
        """A surface over points that are not on a grid: `plot_trisurf(x, y, z)`, `plot_trisurf(x, y, triangles, Z=z)`, or a
        `Triangulation` and `z`. Its colours are those of `plot_surface`, by the mean height of each triangle."""
        found, args = triangulation(args, given)
        z = args.pop(0) if Z is None and args else Z
        if z is None or args:
            raise TypeError("plot_trisurf takes triangles and heights")
        given = lit({"color": color, "norm": norm, "vmin": vmin, "vmax": vmax} | given)
        look = take("plot_trisurf", given, Poly3DCollection._keys)
        if "color" in look and "map" in look:
            raise ValueError("a surface has a color or a cmap, not both")
        artist = self._add(Poly3DCollection, self.figure._core.trisurf(self._index, found._core, numbers(z)), look)
        artist._mapped = "color" not in look
        return artist

    @_ends_at_limits
    def voxels(self, *args, facecolors=None, edgecolors=None, shade=True, lightsource=None, **given):
        """Cubes where `filled` is true: `voxels(filled)`, or `voxels(x, y, z, filled)` with the corners of the grid, which has
        one more each way. Colours are one for all, or one for each place.

        Gives the cubes by their places. All of them are one artist, `cubes` of each.
        """
        if len(args) not in (1, 4):
            raise TypeError("voxels takes filled, or x, y, z and filled")
        filled = nm.asarray(args[-1])
        if filled.ndim != 3:
            raise ValueError("filled has three directions")
        shape = tuple(int(n) for n in filled.shape)
        shown = [bool(v) for v in filled.reshape(-1).tolist()]
        corners = None
        if len(args) == 4:
            size = tuple(n + 1 for n in shape)
            corners = [numbers(nm.broadcast_to(nm.asarray(c), size)) for c in args[:3]]
        color = each_color(facecolors, shape, "facecolors")
        look = take("voxels", {"color": color, "light": light_of(shade, lightsource)} | given, Poly3DCollection._keys)
        edge = each_color(edgecolors, shape, "edgecolors")
        if edge is not None:
            look["edge"] = edge
        index = self.figure._core.voxels(self._index, shown, shape, corners)
        cubes = self._add(Poly3DCollection, index, look)
        place = lambda i: (i // (shape[1] * shape[2]), i // shape[2] % shape[1], i % shape[2])
        return {place(i): Voxel(cubes, i) for i, there in enumerate(shown) if there}

    @_ends_at_limits
    def bar(self, left, height, zs=0, zdir="z", width=0.8, bottom=0, *, align="center", **given):
        """Flat bars that stand in a plane across `zdir`, at `zs` along it, which is one for all or one for each."""
        if align not in ("center", "edge"):
            raise ValueError("align is 'center' or 'edge'")
        look = take("bar", given, Poly3DCollection._keys)
        left, width = flat(left), numbers(width)
        if align == "edge":
            left = numbers(left) + width / 2
        index = self.figure._core.bars_standing(
            self._index, left, flat(height), flat(zs), axis_of(zdir), width, numbers(bottom)
        )
        return self._add(Poly3DCollection, index, look)

    @_ends_at_limits
    def fill_between(self, x1, y1, z1, x2, y2, z2, *, where=None, mode="auto", facecolors=None, shade=None, **given):
        """What is between two lines in space. `mode` is "polygon" for one flat face, "quad" for one from each point to the next,
        and "auto" finds out which it can be."""
        rows = [numbers(v) for v in (x1, y1, z1, x2, y2, z2)]
        n = max(map(len, rows))
        rows = [numbers(nm.broadcast_to(row, (n,))) for row in rows]
        if facecolors is not None:
            given["color"] = facecolors
        look = take("fill_between", lit({"shade": shade} | given), Poly3DCollection._keys)
        where = [] if where is None else [bool(v) for v in where]
        index = self.figure._core.between3(self._index, rows[:3], rows[3:], where, mode)
        return self._add(Poly3DCollection, index, look)

    @_ends_at_limits
    def quiver(
        self, X, Y, Z, U, V, W, *, length=1, arrow_length_ratio=0.3, pivot="tail", normalize=False, **given
    ):  # fmt: skip
        """Arrows at `X`, `Y`, `Z` that go `length` times `U`, `V`, `W`, or are `length` long with `normalize`. Their heads face
        you, and are `arrow_length_ratio` of their length."""
        if "colors" in given:
            given["color"] = given.pop("colors")
        look = take("quiver", given, Line3DCollection._keys) | {"head": float(arrow_length_ratio)}
        places, ways = (tuple(flat(v) for v in row) for row in ((X, Y, Z), (U, V, W)))
        index = self.figure._core.arrows3(self._index, places, ways, float(length), pivot, bool(normalize))
        return self._add(Line3DCollection, index, look)

    @_ends_at_limits
    def stem(self, x, y, z, *, linefmt=None, markerfmt=None, basefmt=None, bottom=0, label=None, orientation="z"):
        """Points on lines from `bottom` along `orientation`."""
        look = stem_look(linefmt, markerfmt, basefmt, bottom, label)
        index = self.figure._core.stems3(self._index, flat(x), flat(y), flat(z), axis_of(orientation, "orientation"))
        return self._add(StemContainer, index, look)

    @_ends_at_limits
    def errorbar(
        self, x, y, z, zerr=None, yerr=None, xerr=None, fmt="", barsabove=False, errorevery=1, ecolor=None,
        elinewidth=None, capsize=None, capthick=None, xlolims=False, xuplims=False, ylolims=False, yuplims=False,
        zlolims=False, zuplims=False, **given,
    ):  # fmt: skip
        """A line, or points with `fmt="o"`, with the errors along each axis. `fmt="none"` is only the errors.

        Gives the lines of the errors, which have their caps with them, and two empty lists in place of matplotlib's caps and
        limits. `barsabove` changes nothing: in space what is nearer is above. Where a limit such as `zlolims` is true the value is
        at least that much, and with `zuplims` at most: then the error goes one way only, and ends in an arrow.
        """
        core, data = self.figure._core, [flat(v) for v in (x, y, z)]
        n, label = len(data[0]), given.pop("label", None)
        color = given.get("color", given.get("c"))
        alpha = given.get("alpha")
        line = None
        if str(fmt).lower() != "none":
            color = color or parse_format(fmt).get("color")
            line = self.plot(*data, fmt, label=label, **given)[0]
        points = [numbers(v) if not isinstance(v, list) else None for v in data]
        if None in [p if p is None else 0 for p in points]:
            raise NotImplementedError("vizers has errors in space only at numbers")
        shown = every_of(errorevery, n)
        flat_points = numbers([float(row[i]) for i in shown for row in points])
        made = []
        limits = ((xlolims, xuplims), (ylolims, yuplims), (zlolims, zuplims))
        for axis, (errors, of_axis) in enumerate(zip((xerr, yerr, zerr), limits)):
            if errors is None:
                continue
            down, up = (nm.broadcast_to(numbers(row), (n,)).tolist() for row in error_rows(errors))
            lower, upper = ([bool(v) for v in nm.broadcast_to(numbers(row), (n,)).tolist()] for row in of_axis)
            down = [0.0 if low and not high else v for v, low, high in zip(down, lower, upper)]
            up = [0.0 if high and not low else v for v, low, high in zip(up, lower, upper)]
            index = core.errors3(
                self._index, flat_points, axis, numbers([down[i] for i in shown]), numbers([up[i] for i in shown])
            )
            look = {"width": elinewidth, "cap": None if capsize is None else 2.0 * capsize, "cap_width": capthick}
            look |= {"color": ecolor if ecolor is not None else color, "alpha": alpha}
            if any(lower) or any(upper):
                look["tips"] = [(upper[i], lower[i]) for i in shown]
            if line is None and not made:
                look["label"] = label
            else:
                core.follow(self._index, (line or made[0])._index)
            made.append(self._add_one(Line3DCollection, index, {k: v for k, v in look.items() if v is not None}))
        core.settle(self._index)
        return made, [], []

    # -------------------------------------------------------------------------------------------------- contours

    @_ends_at_limits
    def contour(self, X, Y, Z, *args, extend3d=False, stride=None, zdir="z", offset=None, **given):
        """Lines where `Z` has the same value, each at its height, or all of them at `offset` like a shadow. `zdir` asks for those
        of `X` or `Y`. With `extend3d` they are ribbons. `stride` changes nothing."""
        return self._contours3("contour", X, Y, Z, args, zdir, offset, extend3d, given)

    @_ends_at_limits
    def contourf(self, X, Y, Z, *args, zdir="z", offset=None, **given):
        """The bands between the lines of `contour`, each in the middle of its heights."""
        return self._contours3("contourf", X, Y, Z, args, zdir, offset, False, given)

    def _contours3(self, name, X, Y, Z, args, zdir, offset, ribbons, given):
        if len(args) > 1:
            raise TypeError(f"{name} takes X, Y, Z and then the levels")
        given, filled = given | ({"levels": args[0]} if args else {}), name == "contourf"
        stand = axis_of(zdir), None if offset is None else float(offset), bool(ribbons)

        def make():
            rows, cols, z = matrix(Z, "Z")
            x, y = numbers(X), numbers(Y)
            if stand[0] != 2:  # then all three are fields
                x = x if len(x) == len(z) else numbers(nm.broadcast_to(x, (rows, cols)))
                y = y if len(y) == len(z) else numbers(nm.broadcast_to(y.reshape(-1, 1), (rows, cols)))
                x, y, z = (y, z, x) if stand[0] == 0 else (z, x, y)
            return self.figure._core.contours3(self._index, x, y, rows, cols, z, filled, stand)

        return self._contour_set(name, make, filled, given)

    @_ends_at_limits
    def tricontour(self, *args, extend3d=False, stride=None, zdir="z", offset=None, **given):
        """Contour lines of heights at points that are not on a grid, in space as those of `contour`."""
        return self._tricontours3("tricontour", args, zdir, offset, extend3d, given)

    @_ends_at_limits
    def tricontourf(self, *args, zdir="z", offset=None, **given):
        """The bands between the lines of `tricontour`."""
        return self._tricontours3("tricontourf", args, zdir, offset, False, given)

    def _tricontours3(self, name, args, zdir, offset, ribbons, given):
        if zdir != "z":
            raise NotImplementedError(f"vizers has {name} only of the heights: zdir='z'")
        found, args = triangulation(args, given)
        if len(args) not in (1, 2):
            raise TypeError(f"{name} takes triangles, heights, and then the levels")
        given, filled = given | ({"levels": args[1]} if len(args) == 2 else {}), name == "tricontourf"
        stand = 2, None if offset is None else float(offset), bool(ribbons)
        make = lambda: self.figure._core.tricontours3(self._index, found._core, numbers(args[0]), filled, stand)
        return self._contour_set(name, make, filled, given)

    def clabel(self, CS, *args, **given):
        """Writes the numbers on contour lines."""
        return super().clabel(CS, *args, **given)

    # ------------------------------------------------------------------------------------------------------- your own

    @_ends_at_limits
    def add_collection3d(self, col, zs=0, zdir="z", autolim=True):
        """Puts a `Poly3DCollection` or a `Line3DCollection` of your own into the chart, or a flat `PolyCollection` or
        `LineCollection` across `zdir`, at `zs` along it, which is one for all or one for each."""
        if not autolim:
            raise NotImplementedError("vizers always shows all of a collection: set the limits yourself")
        if getattr(col, "_width", 3) == 2 and col.axes is None:
            stood(col, zs, zdir)
        return super().add_collection(col)

    add_collection = add_collection3d

    @_ends_at_limits
    def bar3d(self, x, y, z, dx, dy, dz, color=None, *, zsort="average", shade=True, lightsource=None, **given):
        """Boxes with a corner at `x`, `y`, `z` and the sizes `dx`, `dy`, `dz`. `x` and `y` may be names. `zsort` changes
        nothing: what is in front is found for each piece of a face, and not for the whole of it."""
        if zsort not in ("average", "min", "max"):
            raise ValueError("zsort is 'average', 'min' or 'max'")
        light = light_of(shade, lightsource)
        look = take("bar3d", {"color": color, "light": light} | given, Poly3DCollection._keys)
        corner, sizes = tuple(flat(v) for v in (x, y, z)), [numbers(v) for v in (dx, dy, dz)]
        return self._add(Poly3DCollection, self.figure._core.bars3(self._index, corner, sizes), look)

    plot3D, scatter3D, quiver3D, stem3D = plot, scatter, quiver, stem
    contour3D, contourf3D = contour, contourf

    # ------------------------------------------------------------------------------------------------------- axes

    @_ends_at_limits
    def text(self, x, y, z, s, zdir=None, **given):
        """Words at a point in space. They face the reader, and with `zdir` they go along an axis, `"x"`, `"y"` or `"z"`, or along
        a way such as `(1, 1, 0)`, as it is on the page."""
        words = self._text_at((x, y, float(z), "data", "data"), s, given)
        if zdir is not None:
            way = [float(i == axis_of(zdir)) for i in range(3)] if isinstance(zdir, str) else [float(v) for v in zdir]
            words._put("along", way)
        return words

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
        self.figure._core.share_axis(self._index, other._index, 2)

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
        raise NotImplementedError(f"{name} is a chart on a page, and these axes are in space")

    refuse.__name__, refuse._refuses = name, True
    return refuse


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


MIXINS = []
PYPLOT = []
PROJECTIONS = {"3d": Axes3D}
