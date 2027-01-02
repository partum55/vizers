"""What charts and the things in them say of themselves when they are asked, with matplotlib's names."""

from collections import namedtuple

import numers as nm

from . import _vizers
from ._data import many, numbers
from .path import Path
from .transforms import (
    Bbox,
    BboxBase,
    IdentityTransform,
    Transform,
    TransformedBbox,
    TransformedPath,
    as_transform,
    blended_transform_factory,
)

_core = lambda thing: thing.figure._core


def _alias(**names):
    """Gives a class other names for what it has: `_alias(get_lw="get_linewidth")`."""

    def add(cls):
        for name, of in names.items():
            setattr(cls, name, getattr(cls, of))
        return cls

    return add


def _rows(tuples, width):
    """Rows of equally many numbers as an array."""
    rows = [v for row in tuples for v in row]
    return numbers(rows).reshape(len(rows) // width, width) if rows else nm.zeros((0, width))


# What says where an artist is, and what it is cut off at.
PLACING = ("transform", "clip_on", "clip_box", "clip_path")


def _area(value):
    """An area to cut something off at, as the core takes it: its outline, and what the numbers of that mean."""
    if value is None:
        return None
    if isinstance(value, BboxBase):
        return Path.unit_rectangle()._core, value._node
    if isinstance(value, TransformedPath):
        return value._path._core, value._transform._core
    if isinstance(value, tuple):
        path, transform = value
        return path._core, as_transform(transform)._core
    if hasattr(value, "get_xydata"):
        # A line: the box around it, and that around one point is as round as its marker.
        points = Path.circle((0.5, 0.5), 0.5) if len(value.get_xdata()) == 1 else Path.unit_rectangle()
        return points._core, _vizers.Transform.artist(value.axes._index, value._index)
    if hasattr(value, "_shape"):
        return value._shape, value.get_transform()._core
    if hasattr(value, "get_path"):
        return value.get_path()._core, value.get_transform()._core
    raise TypeError("a clip is a box, a shape of vizers.patches, or a path with its transform")


class Moved:
    """What everything with a place has: its transform, and what it is cut off at."""

    _transform = None

    def _placed(self, key, value):
        """A transform or a clip as the core takes it."""
        if key == "transform":
            self._transform = as_transform(value, self.axes)
            return None if value is None else self._transform._core
        return bool(value) if key == "clip_on" else _area(value)

    def get_transform(self):
        """What its numbers mean: those of the data, unless another one was set."""
        if self.axes is None:
            return as_transform(self._waiting.get("transform")) or IdentityTransform()
        return self._transform or self.axes.transData

    def set_transform(self, t):
        """What its numbers mean: `ax.transAxes` for parts of the chart, or any other of `vizers.transforms`."""
        self._put("transform", t)

    def is_transform_set(self):
        return self._transform is not None or self.axes is None and self._waiting.get("transform") is not None

    def set_clip_on(self, b):
        """Whether it ends where the chart does."""
        self._put("clip_on", bool(b))
        self._clipped = bool(b)

    def get_clip_on(self):
        return getattr(self, "_clipped", True)

    def set_clip_box(self, clipbox):
        """Another box to end at, in place of that of the chart."""
        self._put("clip_box", clipbox)
        self._clip_box = clipbox

    def get_clip_box(self):
        return getattr(self, "_clip_box", None)

    def set_clip_path(self, path, transform=None):
        """What it has to be inside of: a shape of a chart, or a path and its transform."""
        if transform is not None:
            path = TransformedPath(path, transform)
        elif isinstance(path, Path):
            raise TypeError("a path needs the transform that says where it is")
        self._put("clip_path", path)
        self._clip_path = path

    def get_clip_path(self):
        return getattr(self, "_clip_path", None)

    def get_window_extent(self, renderer=None):
        """The box around it, in pixels from the left lower corner of the page."""
        if self.axes is None:
            raise RuntimeError("this is in no chart yet: add it to one before you ask")
        chart = self.axes._index
        return self._box(_core(self).box_of(None if chart == _vizers.PAGE else chart, self._index))

    @staticmethod
    def _box(found):
        return Bbox.null() if found is None else Bbox.from_extents(*found)

    get_tightbbox = get_window_extent


class _Numbers(list):
    """Numbers that tell when they are changed in place."""

    def __init__(self, numbers, tell):
        super().__init__(numbers)
        self._tell = tell


def _telling(name):
    def change(self, *args):
        found = getattr(list, name)(self, *args)
        self._tell()
        return found

    return change


for _name in ("append", "clear", "extend", "insert", "pop", "remove", "__delitem__", "__iadd__", "__setitem__"):
    setattr(_Numbers, _name, _telling(_name))

StickyEdges = namedtuple("StickyEdges", "x y")


class ArtistState(Moved):
    """What everything in a chart can be asked."""

    def get_gid(self):
        """Its name in an SVG, or `None`."""
        return (self._waiting.get("id") if self.axes is None else self._get("id")) or None

    def set_gid(self, gid):
        """The `id` that it has in an SVG, for a script or a filter that looks for it there."""
        self._put("id", "" if gid is None else str(gid))

    @property
    def sticky_edges(self):
        """Numbers that no room is left beyond where the data ends there: `bar.sticky_edges.y.append(0)`."""
        if "_sticky" not in self.__dict__:
            self._sticky = StickyEdges(_Numbers([], self._stick), _Numbers([], self._stick))
        return self._sticky

    def _stick(self):
        x, y = self._sticky
        self._put("sticky", (numbers(x), numbers(y)))

    def _look_like(self, other):
        """Takes the look of another one of its kind, and all else but its data and its place in the order."""
        if (self.axes is None) != (other.axes is None):
            raise NotImplementedError("vizers copies the look where both are in a chart, or neither")
        if self.axes is None:
            own = {k: v for k, v in self._waiting.items() if k == "zorder"}
            self._waiting = {k: v for k, v in other._waiting.items() if k != "zorder"} | own
        else:
            _core(self).look_like(self.axes._index, self._index, other.axes._index, other._index)
        self._label = other._label
        for name in ("_transform", "_clipped", "_clip_box", "_clip_path"):
            self.__dict__.pop(name, None)
            if name in other.__dict__:
                setattr(self, name, other.__dict__[name])

    def _get(self, key):
        if self.axes is None:
            raise RuntimeError("this is in no chart yet: add it to one before you ask")
        return _core(self).get_artist(self.axes._index, self._index, key)

    def get_alpha(self):
        return self._get("alpha")

    def get_visible(self):
        return self._get("visible")

    def get_zorder(self):
        return self._get("zorder")

    zorder = property(get_zorder, lambda self, zorder: self.set_zorder(zorder))

    def get_url(self):
        return self._get("link")

    def set_url(self, url):
        """The address that it leads to where a file can have one: in an SVG and a PDF."""
        self._put("link", None if url is None else str(url))

    def _patterns(self):
        return [found if found and found[0] else ("", None) for found in self._get("hatches")] or [("", None)]

    def get_hatch(self):
        return self._patterns()[0][0] or None

    def get_hatchcolor(self):
        """The colour of its pattern, or `None` where that goes by the edge or by what is under it."""
        return self._patterns()[0][1]

    def get_sketch_params(self):
        return self._get("sketch")

    def set_sketch_params(self, scale=None, length=None, randomness=None):
        """Draws its lines as if by hand: how far they sway and how long a wave is, both in points, and how uneven they are.
        Without a `scale` they are straight again."""
        self._put(
            "sketch", None if scale is None else (float(scale), float(length or 128.0), float(randomness or 16.0))
        )

    def remove(self):
        """Takes it out of its chart, for good."""
        self._get("visible")  # says so if it is in none
        _core(self).remove(self.axes._index, self._index)
        self.axes._artists = [a for a in self.axes._artists if a is not self]
        self.axes = None

    def draw(self, renderer=None):
        """Comes before a picture is made, for a class of your own that wants to change something then. Nothing is drawn here."""

    def update(self, props):
        """`set`, with a dict."""
        self.set(**props)

    def properties(self):
        """All that it says of itself, by name."""
        return properties(self)

    def findobj(self, match=None, include_self=True):
        return findobj(self, match, include_self)


def _round(end):
    """Whether lines end and turn round."""
    if end not in ("round", "butt", "miter"):
        raise NotImplementedError(f"vizers has lines that end 'round' or 'butt', not {end!r}")
    return end == "round"


@_alias(
    get_c="get_color", get_ds="get_drawstyle", get_ls="get_linestyle", get_lw="get_linewidth", get_ms="get_markersize",
    get_mec="get_markeredgecolor", get_mew="get_markeredgewidth", get_mfc="get_markerfacecolor",
    set_ds="set_drawstyle", set_mec="set_markeredgecolor", set_mew="set_markeredgewidth", set_mfc="set_markerfacecolor",
    set_ms="set_markersize",
)  # fmt: skip
class LineState:
    """What a line can be asked, and the setters of its markers."""

    def get_gapcolor(self):
        """Of what is between its dashes."""
        return self._get("gap")

    def set_gapcolor(self, gapcolor):
        self._put("gap_color", gapcolor)

    lineStyles = {"-": "solid", "--": "dashed", "-.": "dashdot", ":": "dotted", "None": "nothing"}
    drawStyles = {
        "default": "straight",
        "steps": "like steps-pre",
        "steps-pre": "jumps at the earlier point",
        "steps-mid": "jumps half way",
        "steps-post": "jumps at the later point",
    }
    drawStyleKeys = [*drawStyles]
    markers = {
        "o": "circle", ".": "point", ",": "point", "s": "square", "D": "diamond", "d": "thin diamond", "^": "triangle up",
        "v": "triangle down", "<": "triangle left", ">": "triangle right", "p": "pentagon", "h": "hexagon", "H": "flat hexagon",
        "8": "octagon", "*": "star", "P": "wide plus", "X": "wide x", "+": "plus", "x": "x", "|": "upright line", "_": "line",
        "1": "tri down", "2": "tri up", "3": "tri left", "4": "tri right", "None": "nothing",
    }  # fmt: skip
    filled_markers = (".", "o", "v", "^", "<", ">", "8", "s", "p", "*", "h", "H", "D", "d", "P", "X")

    def update_from(self, other):
        """Takes the look of another line, and its name."""
        self._look_like(other)

    def get_color(self):
        """The colour as `plot` takes it. `"C1"` is the second of whatever style the figure is drawn in."""
        return self._get("color")

    def get_linewidth(self):
        return self._get("width")

    def get_linestyle(self):
        return self._get("dash")

    def is_dashed(self):
        return self.get_linestyle() in ("--", "-.", ":")

    def get_drawstyle(self):
        return self._get("steps")

    def set_drawstyle(self, drawstyle):
        self.set(drawstyle=drawstyle or "default")

    def set_dashes(self, seq):
        """Lengths of dashes and gaps in turn, per width of the line. None is a whole line."""
        self.set(dashes=seq)

    def set_dash_capstyle(self, s):
        """How dashes end. It counts for a line that has some, as `set_solid_capstyle` does for one that has none."""
        self._end("dashed", s)

    def set_solid_capstyle(self, s):
        self._end("solid", s)

    set_dash_joinstyle, set_solid_joinstyle = set_dash_capstyle, set_solid_capstyle

    def _end(self, kind, end):
        if (self._get("dash") in ("-", "solid")) == (kind == "solid"):
            self._put("round", _round(end))

    def get_marker(self):
        return self._get("marker")

    def get_markersize(self):
        return self._get("size")

    def set_markersize(self, sz):
        self.set(markersize=sz)

    def get_markerfacecolor(self):
        return self._get("face")

    def set_markerfacecolor(self, fc):
        self.set(markerfacecolor=fc)

    def get_markeredgecolor(self):
        return self._get("edge")

    def set_markeredgecolor(self, ec):
        self.set(markeredgecolor=ec)

    def get_markeredgewidth(self):
        return self._get("edge_width")

    def set_markeredgewidth(self, ew):
        self.set(markeredgewidth=ew)

    def get_markevery(self):
        return self._get("every")

    def set_markevery(self, every):
        """Markers at every so many points, at `(first, every)`, at a slice of them, or at the points with these numbers.

        `0.1` and `(0.05, 0.1)` put them as far from each other on the page, in parts of the diagonal of the chart.
        """
        if isinstance(every, slice):
            every = (every.start, every.stop, every.step or 1)
        elif isinstance(every, float):
            every = (0.0, every)
        elif isinstance(every, tuple) and len(every) == 2 and isinstance(every[1], float):
            every = (float(every[0]), every[1])
        elif many(every):
            pair = isinstance(every, tuple) and len(every) == 2
            marked = [type(v).__name__ in ("bool", "bool_") for v in every]
            every = [i for i, v in enumerate(every) if v] if marked and all(marked) else [int(v) for v in every]
            every = tuple(every) if pair else every
        self._put("every", every)

    def get_xydata(self):
        x, y = self.get_data()
        return _rows(zip(x.tolist(), y.tolist()), 2)


class FillingState:
    """What is inside something, and around it."""

    def _colors(self, key):
        return _rows(self._get(key), 4)

    def _edge_width(self):
        found = self._get("edge_widths")
        return found[0] if found else 0.0


@_alias(
    get_ec="get_edgecolor", get_edgecolors="get_edgecolor", get_facecolors="get_facecolor", get_fc="get_facecolor",
    get_linewidths="get_linewidth", get_lw="get_linewidth", set_ec="set_edgecolor", set_edgecolors="set_edgecolor",
    set_facecolors="set_facecolor", set_fc="set_facecolor", set_linewidths="set_linewidth", set_lw="set_linewidth",
)  # fmt: skip
class CollectionState(FillingState):
    """What points and areas can be asked. Colours are rows of red, green, blue and alpha."""

    def get_facecolor(self):
        return self._colors("faces")

    def set_facecolor(self, c):
        self.set(color=c)

    def get_edgecolor(self):
        return self._colors("edges")

    def set_edgecolor(self, c):
        self.set(edgecolor=c)

    def get_linewidth(self):
        return numbers(self._get("edge_widths"))

    def set_linewidth(self, lw):
        self.set(linewidth=lw)


class PointsState(CollectionState):
    """What the points of a scatter can be asked."""

    def get_offsets(self):
        """A row of `x` and `y` for each point."""
        x, y = _core(self).data(self.axes._index, self._index)
        return _rows(zip(x, y), 2)

    def get_urls(self):
        return self._get("links") or [None]

    def get_sizes(self):
        """Areas in points squared, one for all or one for each."""
        return numbers(self._get("sizes")) ** 2


@_alias(get_ec="get_edgecolor", get_fc="get_facecolor", get_lw="get_linewidth", set_ec="set_edgecolor",
        set_fc="set_facecolor", set_lw="set_linewidth")  # fmt: skip
class PatchState(FillingState):
    """What one shape can be asked. A colour is red, green, blue and alpha."""

    def _one(self, key):
        return tuple(next(iter(self._get(key)), (0.0, 0.0, 0.0, 0.0)))

    def get_facecolor(self):
        return self._one("faces")

    def set_facecolor(self, color):
        self.set(facecolor=color)

    def get_edgecolor(self):
        return self._one("edges")

    def set_edgecolor(self, color):
        self.set(edgecolor=color)

    def get_linewidth(self):
        return self._edge_width()

    def set_linewidth(self, w):
        self.set(linewidth=w)


_CYCLE = {"color": 0, "c": 0, "linestyle": 1, "ls": 1, "marker": 2}


def _cycle(args, given):
    """Steps of a cycle from a cycler, from a name and its values, or from names with values."""
    if len(args) == 1 and not given:
        if args[0] is None:
            return []
        steps = [dict(step) for step in args[0]]
    elif len(args) == 2 and not given:
        steps = [{args[0]: v} for v in args[1]]
    elif given and not args:
        columns = [list(v) for v in given.values()]
        if len({len(c) for c in columns}) != 1:
            raise ValueError("what goes together in a cycle is equally long")
        steps = [dict(zip(given, row)) for row in zip(*columns)]
    else:
        raise TypeError("a cycle is a cycler, a name with its values, or names with their values")
    for name in {name for step in steps for name in step}:
        if name not in _CYCLE:
            raise NotImplementedError(f"vizers has cycles of color, linestyle and marker, not of {name}")
    if not steps:
        raise ValueError("a cycle has at least one step")
    rows = []
    for step in steps:
        row = [None] * 3
        for name, value in step.items():
            row[_CYCLE[name]] = tuple(value) if isinstance(value, list) else value
        rows.append(tuple(row))
    return rows


def _shapes():
    """The kinds of artists that matplotlib has among the patches, other than bars."""
    from ._marks import FancyArrow, Polygon, Span
    from ._stats import Wedge
    from .patches import Patch

    return FancyArrow, Patch, Polygon, Span, Wedge


def _own(name, doc):
    """A transform that belongs to a chart."""

    def get(self):
        own = self.__dict__.get("_ways", {}).get(name)
        return Transform._of(getattr(_vizers.Transform, name)(self._index), self.figure._root) if own is None else own

    def put(self, transform):
        # For the class of a projection, which makes them in `_set_lim_and_transforms`.
        self.__dict__.setdefault("_ways", {})[name] = transform

    return property(get, put, doc=doc)


class AxesState:
    """What a chart can be asked, and the setters that go with it."""

    transData = _own("data", "The numbers of the data.")
    transAxes = _own("axes", "Parts of the chart: 0 is its left or lower edge, and 1 the other.")
    transScale = _own("scale", "From the data to numbers that are spread evenly, such as powers of ten.")
    transLimits = _own("limits", "From these to parts of the chart.")

    def get_xaxis_transform(self, which="grid"):
        """`x` in the data, and `y` in parts of the chart."""
        return blended_transform_factory(self.transData, self.transAxes)

    def get_yaxis_transform(self, which="grid"):
        """`y` in the data, and `x` in parts of the chart."""
        return blended_transform_factory(self.transAxes, self.transData)

    @property
    def bbox(self):
        """Where the chart is, in pixels from the left lower corner of the page."""
        return TransformedBbox(Bbox.unit(), self.transAxes)

    @property
    def viewLim(self):
        """Its limits, as a box among the data."""
        return TransformedBbox(Bbox.unit(), self.transAxes + self.transData.inverted())

    def get_window_extent(self, renderer=None):
        return self.bbox.frozen()

    def _kinds(self, *kinds):
        return [a for a in self._artists if isinstance(a, kinds)]

    lines = property(lambda self: self.get_lines())
    images = property(lambda self: self.get_images())

    @property
    def patches(self):
        """Bars, wedges and shapes, one by one."""
        from ._artist import BarContainer

        found = self._kinds(BarContainer, *_shapes())
        return [p for a in found for p in (a.patches if isinstance(a, BarContainer) else [a])]

    @property
    def collections(self):
        from ._artist import BarContainer, Line2D
        from ._fields import AxesImage
        from ._marks import Guide, Table
        from ._text import Text

        others = BarContainer, Line2D, Guide, AxesImage, Text, Table, *_shapes()
        return [a for a in self._artists if not isinstance(a, others)]

    def get_lines(self):
        from ._artist import Line2D
        from ._marks import Guide

        return self._kinds(Line2D, Guide)

    def get_images(self):
        from ._fields import AxesImage

        return self._kinds(AxesImage)

    def has_data(self):
        return _core(self).get_axes(self._index, "has_data")

    # ------------------------------------------------------------------------------------------------------ adding

    def add_line(self, line):
        """Puts a `Line2D` of your own into the chart."""
        return self._adopt(line)

    def add_patch(self, p):
        """Puts a shape of `vizers.patches` into the chart."""
        return self._adopt(p)

    def add_artist(self, a):
        """Puts a line, a shape or a collection of your own into the chart."""
        return self._adopt(a)

    def _adopt(self, artist):
        if not hasattr(artist, "_enter"):
            raise TypeError(
                "vizers adds a Line2D, a shape of vizers.patches or one of vizers.collections; its functions, such as scatter, "
                "add the rest"
            )
        if artist.axes is not None:
            raise ValueError("this is in a chart already")
        if getattr(artist, "_made", None) is None:
            raise ValueError("this was taken out of its chart for good: make another one")
        index, given = artist._enter(self), artist._waiting
        artist.axes, artist.figure, artist._index, artist._made = self, self.figure, index, None
        return self._dress(artist, given)

    # ------------------------------------------------------------------------------------------------------- words

    def get_title(self, loc="center"):
        return self._title(loc).get_text()

    def get_xlabel(self):
        return _core(self).axis_label(self._index, 0)

    def get_ylabel(self):
        return _core(self).axis_label(self._index, 1)

    # -------------------------------------------------------------------------------------------------------- axes

    def _share(self, other, axis):
        if other.figure._root is not self.figure._root:
            raise ValueError("charts of one figure can have an axis together, not those of two")
        _core(self).share_axis(self._index, other._index, axis)

    def sharex(self, other):
        """Takes the limits of the `x` axis of another chart of this figure, now and later."""
        self._share(other, 0)

    def sharey(self, other):
        """Takes the limits of the `y` axis of another chart of this figure, now and later."""
        self._share(other, 1)

    def get_aspect(self):
        aspect = _core(self).get_axes(self._index, "aspect")
        return "auto" if aspect is None else aspect

    def get_data_ratio(self):
        """How high the chart is in its own numbers, beside how wide."""
        (left, right), (low, high) = self.get_xbound(), self.get_ybound()
        return (high - low) / (right - left)

    def set_axis_on(self):
        self.axis("on")

    def get_axisbelow(self):
        """Whether the grid is behind the data."""
        return not _core(self).get_axes(self._index, "grid_over")

    def set_axisbelow(self, b):
        """Puts the grid behind the data, where it is at first, or over them."""
        if b not in (True, False):
            raise NotImplementedError("vizers has the grid behind everything (True) or over everything (False)")
        self._set("grid_over", not b)

    def set_prop_cycle(self, *args, **kwargs):
        """The colours, line styles and markers that the next artists take in turn: `set_prop_cycle(color=["r", "g"])`. `None`
        goes back to those of the style. What is in the chart keeps its look."""
        _core(self).set_cycle(self._index, _cycle(args, kwargs))


# --------------------------------------------------------------------------------------------------- functions of pyplot


def properties(thing):
    """All that something says of itself, by name."""
    found = {}
    for name in dir(type(thing)):
        if name.startswith("get_") and callable(getattr(type(thing), name)):
            try:
                found[name[4:]] = getattr(thing, name)()
            except (TypeError, ValueError, AttributeError, NotImplementedError):
                pass  # this kind has no such thing
    return found


def getp(obj, property=None):
    """One property of something, or all of them printed."""
    if property is not None:
        return getattr(obj, f"get_{property}")()
    for name, value in sorted(properties(obj).items()):
        print(f"    {name} = {value!r}")


def setp(obj, *args, **kwargs):
    """Sets properties of one thing or of several: `setp(lines, color="r", linewidth=2)`, `setp(line, "color", "r")`. With none
    given, prints what can be set."""
    from .cbook import flatten  # which needs the charts

    several = not hasattr(obj, "set") and hasattr(obj, "__iter__")
    things = list(flatten(obj)) if several else [obj]
    if len(args) % 2 and (len(args) > 1 or kwargs):
        raise ValueError("after the thing come pairs of a name and a value")
    given = dict(zip(args[::2], args[1::2])) | kwargs
    if not given:
        names = sorted({n[4:] for t in things for n in dir(type(t)) if n.startswith("set_")})
        print("\n".join(f"    {n}" for n in names if not args or n == args[0]))
        return
    for thing in things:
        setters = {name: getattr(thing, f"set_{name}", None) for name in given}
        if hasattr(thing, "_keys"):
            thing.set(**given)
            continue
        for name, value in given.items():
            if setters[name] is None:
                raise AttributeError(f"{type(thing).__name__} has nothing called {name!r} to set")
            setters[name](value)


def findobj(o, match=None, include_self=True):
    """What is in a figure or a chart: all, those of a class, or those that a function says yes to."""
    inside = [*getattr(o, "axes", ())] if hasattr(o, "add_subplot") else getattr(o, "_artists", [])
    found = [f for thing in inside for f in findobj(thing, match)]
    fits = (
        match is None
        or (isinstance(o, match) if isinstance(match, type) else bool(match(o)))
    )  # fmt: skip
    return found + [o] if include_self and fits else found


MIXINS = [AxesState]
PYPLOT = []
