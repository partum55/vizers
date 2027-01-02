"""What is behind a chart or a whole figure, and how charts on top of each other share the pointer."""

from ._state import Moved, properties
from .colors import to_rgba
from .path import Path
from .transforms import Bbox

_CLEAR = (0.0, 0.0, 0.0, 0.0)


class Ground(Moved):
    """The area behind a chart, `ax.patch`, or behind a figure, `fig.patch`. It may be what something else is cut off at."""

    _edge, _edge_width = _CLEAR, 0.0

    def __init__(self, of):
        self._of, self.axes = of, None

    def _line(self):
        if self._edge_width > 0 and self._edge[3] > 0:
            raise NotImplementedError("vizers has no line around this: that around a chart is ax.spines")

    def set_facecolor(self, color):
        self._of.set_facecolor(color)

    def get_facecolor(self):
        return tuple(self._of.get_facecolor())

    def set_edgecolor(self, color):
        self._edge = _CLEAR if color is None else to_rgba(color)
        self._line()

    def get_edgecolor(self):
        return self._edge

    def set_linewidth(self, w):
        self._edge_width = float(w or 0.0)
        self._line()

    def get_linewidth(self):
        return self._edge_width

    def set_color(self, c):
        self.set_facecolor(c)

    def set_alpha(self, alpha):
        """How dense the colour is, from 0 to 1."""
        self.set_facecolor((*self.get_facecolor()[:3], 1.0 if alpha is None else float(alpha)))

    def get_alpha(self):
        return self.get_facecolor()[3]

    def set_visible(self, b):
        """Without it what is under a chart shows through."""
        self._of._show_ground(bool(b))

    def get_visible(self):
        return self._of._shows_ground()

    def get_path(self):
        """A square, or the shape of a chart that has another one, in the coordinates of `get_transform`."""
        return self._of._ground_path()

    def get_transform(self):
        return self._of._ground_transform()

    def get_window_extent(self, renderer=None):
        return Bbox.from_extents(*self.get_path().get_extents(self.get_transform()).extents)

    get_tightbbox = get_window_extent
    get_fc, set_fc, get_ec, set_ec = get_facecolor, set_facecolor, get_edgecolor, set_edgecolor
    get_lw, set_lw = get_linewidth, set_linewidth

    def contains_point(self, point, radius=None):
        """Whether a point of the page is in it, in pixels."""
        return self.get_path().contains_point(point, self.get_transform(), radius or 0.0)

    def set(self, **given):
        for name, value in given.items():
            setter = getattr(self, f"set_{name}", None)
            if setter is None:
                raise TypeError(f"vizers does not have {name!r} of the area behind a chart yet")
            setter(value)

    def properties(self):
        return properties(self)

    def _stays(self, *_):
        raise NotImplementedError("the area behind a chart is where the chart is, and ends with it")

    def get_zorder(self):
        """A number that changes nothing: this is under all that the chart has, in matplotlib as well."""
        return self.__dict__.get("_level", 1.0)

    def set_zorder(self, level):
        self._level = float(level)

    zorder = property(get_zorder, set_zorder)

    set_transform = set_clip_on = set_clip_box = set_clip_path = _stays


class Grounded:
    """Methods of a chart."""

    @property
    def patch(self):
        """What is behind the data: `ax.patch.set_facecolor("0.95")`."""
        return self.__dict__.setdefault("_ground", Ground(self))

    @patch.setter
    def patch(self, patch):
        """A chart over another one can have the ground of that, which is where both of them end."""
        under = getattr(self, "_parent_axes", None)
        if not isinstance(patch, Ground) or patch._of not in (self, under):
            raise NotImplementedError("the shape of a chart is that of its projection: give what you draw a clip_path")
        self.__dict__["_ground"] = patch

    def _ground_path(self):
        return Path.circle((0.5, 0.5), 0.5) if getattr(self, "name", "") == "polar" else Path.unit_rectangle()

    def _show_ground(self, shown):
        self._set("see_through", not shown)

    def _shows_ground(self):
        return not self.figure._core.get_axes(self._index, "see_through")

    def _ground_transform(self):
        return self.transAxes

    def set_navigate(self, b):
        """Whether the pointer moves this chart in a window."""
        self._set("still", not b)

    def get_navigate(self):
        return not self.figure._core.get_axes(self._index, "still")

    def set_forward_navigation_events(self, forward):
        """Whether what the pointer does to this chart in a window goes on to those under it. With `"auto"` it does where
        `ax.patch` is not visible."""
        if not isinstance(forward, (bool, str)) or isinstance(forward, str) and forward != "auto":
            raise ValueError("this is True, False or 'auto'")
        self._set("forwards", None if forward == "auto" else forward)

    def get_forward_navigation_events(self):
        found = self.figure._core.get_axes(self._index, "forwards")
        return "auto" if found is None else found


class FigureGround:
    """Methods of a figure, or of a part of one."""

    _hidden_face = None

    @property
    def patch(self):
        """What is behind all charts: `fig.patch.set_facecolor("white")`."""
        return self.__dict__.setdefault("_ground", Ground(self))

    def _show_ground(self, shown):
        if shown and self._hidden_face is not None:
            self.set_facecolor(self._hidden_face)
            self._hidden_face = None
        elif not shown and self._hidden_face is None:
            face = self.get_facecolor()
            self.set_facecolor("none")
            self._hidden_face = face

    def _shows_ground(self):
        return self._hidden_face is None

    def _ground_path(self):
        return Path.unit_rectangle()

    def _ground_transform(self):
        return self.transSubfigure


MIXINS = [Grounded]
FIGURE_MIXINS = [FigureGround]
PYPLOT = []
