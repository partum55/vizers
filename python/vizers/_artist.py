"""What all kinds of artists share."""

from ._data import colors, numbers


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
    "linewidths": "linewidth",
}


def take(name, given, keys):
    """The arguments of an artist by the names of the core, with matplotlib's short names resolved."""
    given = {_ALIASES.get(k, k): v for k, v in given.items()}
    only(name, [k for k in given if k not in keys])
    return {keys[k]: v for k, v in given.items() if v is not None}


class Artist:
    """Something in a chart. Its setters change it where it is."""

    _keys = {"label": "label", "alpha": "alpha", "zorder": "zorder", "visible": "visible"}

    def __init__(self, axes, index, label):
        self.axes, self.figure, self._index, self._label = axes, axes.figure, index, label

    def _put(self, key, value):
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


class Line2D(Artist):
    _keys = Artist._keys | {
        "color": "color",
        "linewidth": "width",
        "linestyle": "dash",
        "marker": "marker",
        "markersize": "size",
    }

    def _put_all(self, given):
        dash = given.get("dash")
        if isinstance(dash, tuple):  # (offset, (dash, gap, ...))
            given["dash"] = [float(v) for v in dash[1]]
        if given.get("marker") in ("", " ", "None", "none"):
            del given["marker"]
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

    def set_marker(self, marker):
        self.set(marker=marker)


class PathCollection(Artist):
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

    def set_facecolor(self, color):
        self.set(color=color)


class Rectangle:
    """One bar of several."""

    def __init__(self, bars, index):
        self._bars, self._index = bars, index

    def get_height(self):
        return float(self._bars.get_heights()[self._index])

    def set_height(self, height):
        heights = list(self._bars.get_heights())
        heights[self._index] = float(height)
        self._bars.set_heights(heights)


class BarContainer(Artist):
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
