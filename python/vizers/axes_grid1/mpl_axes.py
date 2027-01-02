"""Axes whose sides can be asked for by name: `ax.axis["bottom"].toggle(ticklabels=False)`."""

from .._artist import only
from .._figure import Axes as _Axes

__all__ = ["Axes", "SimpleAxisArtist", "SimpleChainedObjects"]


class SimpleChainedObjects:
    """Several objects that are told the same thing."""

    def __init__(self, objects):
        self._objects = list(objects)

    def __getattr__(self, name):
        if name.startswith("__"):
            raise AttributeError(name)
        return SimpleChainedObjects([getattr(one, name) for one in self._objects])

    def __call__(self, *args, **given):
        for one in self._objects:
            one(*args, **given)


class _Part:
    """The marks, the numbers or the name of one side of a chart."""

    def __init__(self, side):
        self._side = side

    def set(self, **given):
        for name, value in given.items():
            setter = getattr(self, f"set_{name}", None)
            only("a side of a chart", [] if setter else [name])
            setter(value)


class _Marks(_Part):
    def set_visible(self, visible):
        self._side._show(0, visible)

    def get_visible(self):
        return self._side._shown()[self._side._far]

    def set_color(self, color):
        self._side._axis._put("marks.color", color)

    set_markeredgecolor = set_color

    def set_markersize(self, size):
        self._side._axis._put("marks.length", float(size))

    def set_markeredgewidth(self, width):
        self._side._axis._put("marks.width", float(width))

    def set_tick_out(self, b):
        self._side._axis._put("marks.way", "out" if b else "in")


class _Numbers(_Part):
    def set_visible(self, visible):
        self._side._show(2, visible)

    def get_visible(self):
        return self._side._shown()[2 + self._side._far]

    def set_color(self, color):
        self._side._axis._put("numbers.color", color)

    def set_fontsize(self, size):
        self._side._axis._put("numbers.size", size)

    set_size = set_fontsize

    def set_rotation(self, rotation):
        self._side._axis.axes._rotate(self._side._axis._i, rotation)


class _Name(_Part):
    def set_visible(self, visible):
        self._side._name(visible)

    def get_visible(self):
        sides = self._side._axis.axes.__dict__.setdefault("_named", {})
        return sides.get(self._side._axis._i, 0) == self._side._far

    def set_text(self, text):
        self._side.set_label(text)

    def set_color(self, color):
        self._side._axis._put("label.color", color)

    def set_fontsize(self, size):
        self._side._axis._put("label.size", size)

    set_size = set_fontsize


class SimpleAxisArtist:
    """One side of a chart: its line, its marks, its numbers and its name. `axisnum` is 1 at the left and below, and 2 at the
    right and above."""

    def __init__(self, axis, axisnum, spine):
        self._axis, self._far, self.line = axis, axisnum - 1, spine
        self.major_ticks, self.major_ticklabels, self.label = _Marks(self), _Numbers(self), _Name(self)

    def _shown(self):
        shown = self._axis.axes.__dict__.setdefault("_shown", [[True, False, True, False] for _ in range(3)])
        return shown[self._axis._i]

    def _show(self, what, visible):
        """Shows or hides the marks (0) or the numbers (2) of this side, and leaves the other side as it is."""
        asked = [None] * 4
        asked[what + self._far] = bool(visible)
        self._axis.axes._sides(self._axis._i, ["marks"], *asked)

    def _name(self, visible):
        known = self._axis.axes.__dict__.setdefault("_named", {})
        i = self._axis._i
        if visible:
            known[i] = self._far
        elif known.get(i, 0) == self._far:
            known[i] = None
        at = known.get(i, 0)
        self._axis._put("label_side", (at == 0, at == 1))

    def toggle(self, all=None, ticks=None, ticklabels=None, label=None):
        """Shows or hides everything here, or the marks, the numbers and the name each by itself."""
        pick = lambda own: all if own is None else own
        if pick(ticks) is not None:
            self._show(0, pick(ticks))
        if pick(ticklabels) is not None:
            self._show(2, pick(ticklabels))
        if pick(label) is not None:
            self._name(pick(label))

    def set_visible(self, visible):
        self.toggle(all=visible)
        self.line.set_visible(visible)

    def set_label(self, text):
        """Gives this side a name, which is that of the axis."""
        getattr(self._axis.axes, f"set_{self._axis.axis_name}label")(text)


class AxisDict(dict):
    """The sides of a chart by their names, one, several or all. Called, it is matplotlib's `ax.axis("off")`."""

    def __init__(self, axes):
        super().__init__()
        self.axes = axes

    def __getitem__(self, key):
        if isinstance(key, tuple):
            return SimpleChainedObjects([dict.__getitem__(self, name) for name in key])
        if isinstance(key, slice):
            if key != slice(None):
                raise ValueError("take one side, several by their names, or [:] for all")
            return SimpleChainedObjects(self.values())
        return dict.__getitem__(self, key)

    def __call__(self, *args, **given):
        return _Axes.axis(self.axes, *args, **given)


class Axes(_Axes):
    """A chart whose `axis` has its sides: `ax.axis["left"]`, `ax.axis["top", "right"]`, `ax.axis[:]`."""

    AxisDict = AxisDict

    def _start_axes(self):
        super()._start_axes()
        self._axislines = AxisDict(self)
        for name, axis, number in (
            ("bottom", self.xaxis, 1),
            ("top", self.xaxis, 2),
            ("left", self.yaxis, 1),
            ("right", self.yaxis, 2),
        ):
            self._axislines[name] = SimpleAxisArtist(axis, number, self.spines[name])

    @property
    def axis(self):
        return self._axislines
