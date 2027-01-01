"""What all kinds of artists share."""

from ._data import colors, many, numbers
from ._state import ArtistState, CollectionState, LineState, PointsState


def only(name, rest):
    """Says what is not there, instead of drawing something else than was asked for."""
    if rest:
        raise TypeError(f"vizers does not have {', '.join(map(repr, rest))} of {name} yet")


_ALIASES = {
    "c": "color",
    "lw": "linewidth",
    "ls": "linestyle",
    "ms": "markersize",
    "fc": "facecolor",
    "ec": "edgecolor",
    "edgecolors": "edgecolor",
    "facecolors": "facecolor",
    "linewidths": "linewidth",
    "ds": "drawstyle",
    "mfc": "markerfacecolor",
    "mec": "markeredgecolor",
    "mew": "markeredgewidth",
    "aa": "antialiased",
}


def take(name, given, keys):
    """The arguments of an artist by the names of the core, with matplotlib's short names resolved."""
    given = {_ALIASES.get(k, k): v for k, v in given.items()}
    # An animation finds out by itself what moves, and in files of lines a matrix is one picture already.
    given = {k: v for k, v in given.items() if k not in ("animated", "rasterized")}
    only(name, [k for k in given if k not in keys])
    return {keys[k]: v for k, v in given.items() if v is not None}


def _setter(name):
    def setter(self, value):
        self.set(**{name: value})

    setter.__name__ = f"set_{name}"
    return setter


class Artist(ArtistState):
    """Something in a chart. Its setters change it where it is. One that is made by itself waits to be added to a chart."""

    _keys = {"label": "label", "alpha": "alpha", "zorder": "zorder", "visible": "visible"}

    def __init_subclass__(cls):
        """A setter for everything that can be given when it is made, by its short name too: `set_linewidth`, `set_lw`."""
        super().__init_subclass__()
        for name in [*cls._keys, *(short for short, name in _ALIASES.items() if name in cls._keys)]:
            if name != "antialiased" and _ALIASES.get(name) != "antialiased" and not hasattr(cls, f"set_{name}"):
                setattr(cls, f"set_{name}", _setter(name))

    def __init__(self, axes, index, label):
        self.axes, self.figure, self._index, self._label = axes, axes.figure, index, label

    def _wait(self, made, given):
        """Keeps what it was made of, and its look, until it is in a chart."""
        self.axes = self.figure = self._index = None
        self._label = str(given.get("label", ""))
        self._made, self._waiting = made, given

    def _put(self, key, value):
        if self.axes is None:
            if getattr(self, "_made", None) is None:
                raise ValueError("this was taken out of its chart")
            self._waiting[key] = value
            return
        self.figure._core.set_artist(self.axes._index, self._index, key, value)

    def _put_all(self, given):
        for key, value in given.items():
            if key == "color":
                one, each = colors(value)
                self._put("color", one) if each is None else self._put("colors", each)
            else:
                self._put(key, value)

    def set(self, **given):
        given = take(f"{type(self).__name__}.set", given, self._keys)
        if "label" in given:
            self._label = str(given["label"])
            given["label"] = self._label
        self._put_all(given)

    def get_color(self):
        """The colour that it was given, or its place in the style's cycle, such as "C0"."""
        return self.figure._core.color_of(self.axes._index, self._index)

    def get_label(self):
        return self._label

    def set_label(self, label):
        self.set(label=label)

    def set_color(self, color):
        self.set(color=color)

    def set_alpha(self, alpha):
        self.set(alpha=1.0 if alpha is None else alpha)

    def set_zorder(self, zorder):
        self.set(zorder=zorder)

    def set_visible(self, visible):
        self.set(visible=bool(visible))


class Line2D(LineState, Artist):
    _keys = Artist._keys | {
        "color": "color",
        "linewidth": "width",
        "linestyle": "dash",
        "marker": "marker",
        "markersize": "size",
        "markerfacecolor": "face",
        "markeredgecolor": "edge",
        "markeredgewidth": "edge_width",
        "fillstyle": "hollow",
        "markevery": "every",
        "drawstyle": "steps",
        "solid_capstyle": "solid",
        "dash_capstyle": "dashed",
        "solid_joinstyle": "solid",
        "dash_joinstyle": "dashed",
        "antialiased": "antialiased",
    }

    def __init__(self, xdata, ydata, **given):
        self._wait((numbers(xdata), numbers(ydata)), take("Line2D", given, self._keys))

    def _put_all(self, given):
        if not given.pop("antialiased", True):
            raise NotImplementedError("vizers draws all edges smooth")
        solid = given.get("dash") in (None, "-", "solid")
        ends = {given.pop("solid", None) if solid else None, given.pop("dashed", None) if not solid else None} - {None}
        for other in ("solid", "dashed"):
            given.pop(other, None)
        if ends:
            (end,) = ends
            if end not in ("round", "butt", "miter"):
                raise NotImplementedError(f"vizers has lines that end 'round' or 'butt', not {end!r}")
            given["round"] = end == "round"
        if "hollow" in given:
            if given["hollow"] not in ("full", "none"):
                raise NotImplementedError("vizers has markers with fillstyle='full' or 'none'")
            given["hollow"] = given["hollow"] == "none"
        if given.get("marker") in ("", " ", "None", "none"):
            del given["marker"]
        if "every" in given:
            self.set_markevery(given.pop("every"))
        if str(given.get("steps", "")).startswith(("steps", "default")):
            given["steps"] = {"default": None, "steps": "pre"}.get(given["steps"], given["steps"][6:])
        super()._put_all(given)

    def set_data(self, x, y):
        self._put("data", (numbers(x), numbers(y)))

    def get_data(self):
        x, y = self.figure._core.data(self.axes._index, self._index)
        return numbers(x), numbers(y)

    def get_xdata(self):
        return self.get_data()[0]

    def get_ydata(self):
        return self.get_data()[1]

    def set_xdata(self, x):
        """Another `x` for the same points. To change how many there are, use `set_data`."""
        self.set_data(x, self.get_ydata())

    def set_ydata(self, y):
        """Another `y` for the same points. To change how many there are, use `set_data`."""
        self.set_data(self.get_xdata(), y)

    def set_linewidth(self, width):
        self.set(linewidth=width)

    def set_linestyle(self, style):
        self.set(linestyle=style)

    def set_c(self, color):
        self.set(color=color)

    set_lw, set_ls = set_linewidth, set_linestyle

    def set_marker(self, marker):
        self.set(marker=marker)


class PathCollection(PointsState, Artist):
    """The points of a scatter."""

    _keys = Artist._keys | {"color": "color", "edgecolor": "edge", "linewidth": "edge_width", "marker": "marker"}

    def set_offsets(self, offsets):
        """Other points: a row of `x` and `y` for each."""
        flat = numbers([v for row in offsets for v in row] if not hasattr(offsets, "reshape") else offsets)
        if len(flat) % 2:
            raise ValueError("the offsets are two numbers for each point")
        self._put("data", (numbers(flat[0::2]), numbers(flat[1::2])))

    def set_sizes(self, sizes):
        """Areas in points squared, one for all or one for each."""
        self._put("sizes", numbers(sizes) ** 0.5)


class Rectangle:
    """One bar of several."""

    def __init__(self, bars, index):
        self._bars, self._index = bars, index

    def _side(self, i):
        return self._bars._get("sides")[self._index][i]

    def get_x(self):
        return self._side(0)

    def get_y(self):
        return self._side(2)

    def get_xy(self):
        return self.get_x(), self.get_y()

    def get_width(self):
        return self._side(1) - self._side(0)

    def get_height(self):
        return self._side(3) - self._side(2)

    def get_center(self):
        left, right, bottom, top = self._bars._get("sides")[self._index]
        return (left + right) / 2, (bottom + top) / 2

    def get_facecolor(self):
        faces = self._bars._get("faces")
        return faces[self._index if len(faces) > 1 else 0]

    def set_facecolor(self, color):
        """Another colour for this one bar."""
        self._bars._put("one_color", (self._index, colors(color)[0]))

    set_color = set_facecolor

    def set_height(self, height):
        heights = list(self._bars.get_heights())
        heights[self._index] = float(height)
        self._bars.set_heights(heights)


class BarContainer(CollectionState, Artist):
    """The bars of one call. It can be gone through bar by bar; `set_heights` changes all at once, which matplotlib lacks."""

    _keys = Artist._keys | {
        "color": "color",
        "facecolor": "color",
        "edgecolor": "edge",
        "linewidth": "edge_width",
        "linestyle": "dash",
        "hatch": "hatch",
    }

    def _put_all(self, given):
        edge, width = given.get("edge"), given.get("edge_width")
        each = None if edge is None else colors(edge)[1]
        if each is not None or width is not None and many(width):
            if edge is None:
                raise NotImplementedError("widths for the edges of bars need edgecolor too")
            given["edges"] = (each or [given.pop("edge")], numbers(1.0 if width is None else width))
            given.pop("edge", None), given.pop("edge_width", None)
        super()._put_all(given)

    def get_heights(self):
        return numbers(self.figure._core.data(self.axes._index, self._index)[1])

    def set_heights(self, heights):
        self._put("heights", numbers(heights))

    @property
    def patches(self):
        return [Rectangle(self, i) for i in range(len(self))]

    def __len__(self):
        return len(self.get_heights())

    def __iter__(self):
        return iter(self.patches)

    def __getitem__(self, index):
        return self.patches[index]
