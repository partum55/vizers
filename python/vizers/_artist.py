"""What all kinds of artists share."""

from ._data import are_numbers, colors, many, numbers
from ._state import ArtistState, CollectionState, LineState, PointsState
from .colors import Normalize, colormap_parts, norm_parts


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
    "linestyles": "linestyle",
    "ds": "drawstyle",
    "mec": "markeredgecolor",
    "mew": "markeredgewidth",
    "mfc": "markerfacecolor",
}


def take(name, given, keys):
    """The arguments of an artist by the names of the core, with matplotlib's short names resolved."""
    given = {_ALIASES.get(k, k): v for k, v in given.items()}
    only(name, [k for k in given if k not in keys])
    return {keys[k]: v for k, v in given.items() if v is not None}


class Artist(ArtistState):
    """Something in a chart. Its setters change it where it is. One that is made by itself waits to be added to a chart."""

    _keys = {"label": "label", "alpha": "alpha", "zorder": "zorder", "visible": "visible"}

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
        "markevery": "every",
        "drawstyle": "steps",
    }

    def __init__(self, xdata, ydata, **given):
        self._wait((numbers(xdata), numbers(ydata)), take("Line2D", given, self._keys))

    def _put_all(self, given):
        dash = given.get("dash")
        if isinstance(dash, tuple):  # (offset, (dash, gap, ...))
            given["dash"] = [float(v) for v in dash[1]]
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


_SHADES = {"cmap": "map", "norm": "norm", "vmin": "vmin", "vmax": "vmax"}


def _shades(given):
    """Puts the map, the norm and its limits into the form of the core."""
    norm = norm_parts(given.pop("norm", None), given.pop("vmin", None), given.pop("vmax", None))
    if norm is not None:
        given["norm"] = norm
    if "map" in given:
        given["map"] = colormap_parts(given["map"])
    return given


class ScalarMappable(Artist):
    """An artist that draws numbers as colours."""

    _keys = Artist._keys | _SHADES
    _mapped = True  # whether it has numbers, and not colours alone

    def _put(self, key, value):
        super()._put(key, value)
        if key == "numbers":
            self._mapped = True

    def _put_all(self, given):
        super()._put_all(_shades(given))

    def set_cmap(self, cmap):
        self.set(cmap=cmap)

    def set_norm(self, norm):
        self.set(norm=Normalize() if norm is None else norm)

    def set_clim(self, vmin=None, vmax=None):
        if vmax is None and many(vmin):
            vmin, vmax = vmin
        low, high = self.get_clim()
        self.set(vmin=low if vmin is None else vmin, vmax=high if vmax is None else vmax)

    def get_clim(self):
        return self.figure._core.color_limits(self.axes._index, self._index)


class PathCollection(PointsState, ScalarMappable):
    """The points of a scatter."""

    _keys = ScalarMappable._keys | {
        "color": "color",
        "facecolor": "color",
        "edgecolor": "edge",
        "linewidth": "edge_width",
        "marker": "marker",
    }
    _mapped = False

    def set_array(self, data):
        """A number for each point that gives its colour."""
        self._put("numbers", numbers(data))

    def set_offsets(self, offsets):
        """Other points: a row of `x` and `y` for each."""
        flat = numbers([v for row in offsets for v in row] if not hasattr(offsets, "reshape") else offsets)
        if len(flat) % 2:
            raise ValueError("the offsets are two numbers for each point")
        self._put("data", (numbers(flat[0::2]), numbers(flat[1::2])))

    def set_sizes(self, sizes):
        """Areas in points squared, one for all or one for each."""
        self._put("sizes", numbers(sizes) ** 0.5)


def scatter_look(n, s, c, marker, given):
    """The look of `n` points for the core. Numbers as `c` are those that a map makes colours of."""
    first = {}
    if are_numbers(c, n):
        first = {"numbers": numbers(c)}
        given = {k: v for k, v in given.items() if k != "plotnonfinite" or v}
    else:
        only("scatter with colours that are not numbers", [k for k in given if k in _SHADES and given[k] is not None])
        given = {"color": c} | given
    look = first | take("scatter", {"marker": marker} | given, PathCollection._keys)
    if look.get("edge") == "face":
        del look["edge"]
    if s is not None:
        look["sizes"] = numbers(s) ** 0.5
    return look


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

    _keys = Artist._keys | {"color": "color", "edgecolor": "edge", "linewidth": "edge_width"}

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
