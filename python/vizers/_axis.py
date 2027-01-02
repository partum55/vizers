"""Axes of a chart: their scales, marks and words, second axes, the lines around a chart, and polar charts."""

import math

import numers as nm

from . import _moments, _vizers, ticker
from ._artist import only, take
from ._data import many, number, numbers, values
from ._state import Moved
from ._text import Words
from .cbook import CallbackRegistry
from .transforms import Transform

# What can be asked of the lines behind a chart.
_LINES = {"color": "color", "alpha": "alpha", "linewidth": "width", "linestyle": "dash", "path_effects": "effects"}
_SIDES = ("left", "right", "bottom", "top")
_NEAR, _FAR, _BOTH = (True, False), (False, True), (True, True)


def _function(f):
    """A function that the core can call with one number. Some are written for arrays only."""
    if not callable(f):
        raise TypeError("a scale needs two functions: there and back")

    def call(v):
        try:
            found = f(v)
        except (TypeError, IndexError, AttributeError):
            found = f(nm.asarray([v]))
        return float(found if not getattr(found, "shape", ()) else found.reshape(-1)[0])

    return call


# Turned numbers always end at their mark, which is what the last three ask for.
_TURNS = ("default", "anchor", "xtick", "ytick")


class ScaleTransform(Transform):
    """Numbers to their places on a scale: `transform(values)`, and back with `inverted()`."""

    input_dims = output_dims = 1
    is_separable = has_inverse = True
    _NAMES = {"log": ("base",), "symlog": ("base", "linthresh", "linscale"), "asinh": ("linear_width",)}

    def __init__(self, scale, back=False):
        super().__init__()
        self._scale, self._back = scale, back
        for name, value in zip(self._NAMES.get(scale[0], ()), scale[1:]):
            setattr(self, name, value)

    def transform_non_affine(self, values):
        row = numbers(values)
        found = numbers(_vizers.scaled(self._scale, row.reshape(-1), self._back))
        return found.reshape(getattr(values, "shape", row.shape))

    transform = transform_non_affine

    def inverted(self):
        return ScaleTransform(self._scale, not self._back)


def _scale(value, given):
    """A scale by the name and the arguments of matplotlib as the core takes it, and the small marks asked for with it."""
    if value is None:
        value = "linear"
    if not isinstance(value, str):
        raise TypeError("a scale is a name: 'linear', 'log', 'symlog', 'logit', 'asinh', 'function' or 'functionlog'")
    given = dict(given)
    take = lambda key, usual: usual if given.get(key) is None else given[key]
    known = {
        "linear": (),
        "log": ("base", "subs", "nonpositive"),
        "symlog": ("base", "linthresh", "subs", "linscale"),
        "asinh": ("linear_width", "base", "subs"),
        "logit": ("nonpositive", "one_half", "use_overline"),
        "function": ("functions",),
        "functionlog": ("functions", "base"),
    }
    if value not in known:
        raise ValueError(f"no scale {value!r}: there are {', '.join(map(repr, known))}")
    only(f"the scale {value!r}", [k for k in given if k not in known[value]])
    subs = given.get("subs")
    minor = None
    if subs is not None and value == "log":
        minor = ticker.LogLocator(take("base", 10), list(subs), numticks=1000)
    elif subs is not None:
        near = take("linthresh", 2) if value == "symlog" else take("linear_width", 1)
        minor = ticker.SymmetricalLogLocator(None, list(subs), near, take("base", 10))
    if value == "log":
        return ("log", float(take("base", 10)), take("nonpositive", "clip")), minor
    if value == "symlog":
        return ("symlog", float(take("base", 10)), float(take("linthresh", 2)), float(take("linscale", 1))), minor
    if value == "asinh":
        return ("asinh", float(take("linear_width", 1))), minor
    if value == "logit":
        return ("logit", take("nonpositive", "mask")), None
    if value == "linear":
        return ("linear",), None
    there, back = map(_function, given["functions"])
    if value == "function":
        return ("function", there, back), None
    base = float(take("base", 10))
    return ("function", lambda v: _log(there(v), base), lambda v: back(base**v)), None


def _log(v, base):
    return math.log(v, base) if v > 0 else -math.inf


class _Label:
    """One number of an axis. What is set holds for all of them: they look alike."""

    def __init__(self, axis, at, words):
        self._axis, self._at, self._words = axis, at, words

    def get_text(self):
        return self._words

    def get_position(self):
        return (self._at, 0) if self._axis._i == 0 else (0, self._at)

    def get_window_extent(self, renderer=None):
        """The box around it, in pixels from the left lower corner of the page."""
        axes = self._axis.axes
        return Moved._box(axes.figure._core.box_of_number(axes._index, self._axis._i, float(self._at)))

    get_tightbbox = get_window_extent

    def set_rotation(self, rotation):
        self._axis.axes._rotate(self._axis._i, rotation)

    def set_color(self, color):
        self._axis._put("numbers.color", color)

    def set_fontsize(self, size):
        self._axis._put("numbers.size", size)

    set_size = set_fontsize

    def set_visible(self, visible):
        self._axis._put("hide_labels", not visible)

    def set_horizontalalignment(self, align):
        """Does nothing: turned words always end at their mark."""

    set_ha = set_horizontalalignment

    def set(self, **given):
        for key, value in given.items():
            setter = getattr(self, f"set_{key}", None)
            only("the numbers of an axis", [] if setter else [key])
            setter(value)

    def __repr__(self):
        return f"Text({self._at:g}, {self._words!r})"


class Axis:
    """One axis of a chart: `ax.xaxis`."""

    def __init__(self, axes, i):
        self.axes, self._i = axes, i
        self._locators = [ticker.AutoLocator(), ticker.NullLocator()]
        self._formatters = [ticker.ScalarFormatter(), ticker.NullFormatter()]

    axis_name = property(lambda self: "xyz"[self._i])

    def _put(self, key, value):
        self.axes._axis(self._i, key, value)

    def _again(self, locator):
        for i, own in enumerate(self._locators):
            if own is locator:
                self._find(i, locator)

    def _find(self, minor, locator):
        self._put("find_minor" if minor else "find", ticker._spec(locator, ticker.Locator))
        self._locators[minor] = locator
        self._tell(locator)

    def _tell(self, helper):
        """Lets a locator or a formatter know its axis, and the axis the time zone of it."""
        if hasattr(helper, "set_axis"):
            helper.set_axis(self)
        if getattr(helper, "tz", None) is not None:
            self._put("zone", list(_moments.shifts(helper.tz)))

    def set_major_locator(self, locator):
        self._find(0, locator)

    def set_minor_locator(self, locator):
        self._find(1, locator)

    def _write(self, minor, formatter):
        if isinstance(formatter, str):
            formatter = ticker.StrMethodFormatter(formatter)
        elif not hasattr(formatter, "format_ticks") and callable(formatter):
            formatter = ticker.FuncFormatter(formatter)
        self._put("write_minor" if minor else "write", ticker._spec(formatter, ticker.Formatter))
        self._formatters[minor] = formatter
        self._tell(formatter)

    def set_major_formatter(self, formatter):
        self._write(0, formatter)

    def set_minor_formatter(self, formatter):
        self._write(1, formatter)

    def get_major_locator(self):
        return self._locators[0]

    def get_minor_locator(self):
        return self._locators[1]

    def get_major_formatter(self):
        return self._formatters[0]

    def get_minor_formatter(self):
        return self._formatters[1]

    # ------------------------------------------------------------------------------------------------------- marks

    def _marks(self, minor=False):
        found = self.axes.figure._core.marks(self.axes._index, self._i)
        return [(at, words) for at, words, small in found if small == bool(minor)]

    def get_majorticklocs(self):
        """Where the marks are, as the chart is now."""
        return numbers([at for at, _ in self._marks()])

    def get_minorticklocs(self):
        return numbers([at for at, _ in self._marks(True)])

    def get_ticklocs(self, *, minor=False):
        return self.get_minorticklocs() if minor else self.get_majorticklocs()

    def get_ticklabels(self, minor=False, which=None):
        """What is written at the marks. A new look for one of them is the look of all."""
        rows = self._marks(minor or which == "minor") + (self._marks(True) if which == "both" else [])
        return [_Label(self, at, words) for at, words in rows]

    def get_majorticklabels(self):
        return self.get_ticklabels()

    def get_minorticklabels(self):
        return self.get_ticklabels(True)

    def set_ticks(self, ticks, labels=None, *, minor=False, **rest):
        self.axes._set_ticks(self._i, ticks, labels, minor=minor, **rest)

    def set_ticklabels(self, labels, *, minor=False, **rest):
        self.axes._set_ticks(
            self._i, None, [getattr(v, "get_text", lambda v=v: v)() for v in labels], minor=minor, **rest
        )

    def minorticks_on(self):
        self._find(1, ticker.AutoMinorLocator())

    def minorticks_off(self):
        self._find(1, ticker.NullLocator())

    def grid(self, visible=None, which="major", **rest):
        self.axes.grid(visible, which, self.axis_name, **rest)

    def set_tick_params(self, which="major", reset=False, **given):
        self.axes.tick_params(self.axis_name, which, **given)

    # ------------------------------------------------------------------------------------------------------- where

    def _stand(self, names, place):
        if place not in (*names, "both", "default", "none"):
            raise ValueError(f"a place is one of {', '.join(map(repr, names))}, 'both', 'default' or 'none'")
        sides = {names[0]: _NEAR, names[1]: _FAR, "both": _BOTH, "default": _NEAR, "none": (False, False)}[place]
        self._put("marks.side", sides)
        self.axes.__dict__.setdefault("_shown", [[True, False, True, False] for _ in range(3)])[self._i][:2] = sides
        if place not in ("both", "none"):  # numbers stay where they are
            self._put("side", sides)

    def get_ticks_position(self):
        """On which sides the marks are."""
        near, far = self.axes.__dict__.get("_shown", [[True, False]] * 3)[self._i][:2]
        names = self._names()
        return {(True, False): names[0], (False, True): names[1], (True, True): "both"}.get((near, far), "none")

    def get_label_position(self):
        return self._label_at if hasattr(self, "_label_at") else self._names()[0]

    def set_label_position(self, position):
        names = self._names()
        if position not in names:
            raise ValueError(f"a place is {names[0]!r} or {names[1]!r}")
        self._put("label_side", _NEAR if position == names[0] else _FAR)
        self._label_at = position

    def _names(self):
        return _SIDES[2 - 2 * self._i :][:2]

    def set_ticks_position(self, position):
        self._stand(self._names(), position)

    def tick_bottom(self):
        self._stand(("bottom", "top"), "bottom")

    def tick_top(self):
        self._stand(("bottom", "top"), "top")

    def tick_left(self):
        self._stand(("left", "right"), "left")

    def tick_right(self):
        self._stand(("left", "right"), "right")

    def set(self, **given):
        for key, value in given.items():
            setter = getattr(self, f"set_{key}", None)
            only("an axis", [] if setter else [key])
            setter(value)

    def set_visible(self, visible):
        """Shows or hides the numbers, the marks and the name."""
        self._put("side", _NEAR if visible else (False, False))
        self._put("marks.side", _NEAR if visible else (False, False))
        self._put("label_side", _NEAR if visible else (False, False))

    @property
    def label(self):
        """The name of the axis, with the methods of a text."""
        return Words(self.axes.figure, f"{self.axis_name}label", self.axes._index)

    def set_label_coords(self, x, y, transform=None):
        """Where the name stands, in parts of the chart: its middle along the axis, and its side that is nearer to the chart."""
        if transform not in (None, ("axes fraction", "axes fraction")):
            raise NotImplementedError("the place of the name of an axis is in parts of the chart")
        self.label._put("at", (float(x), float(y)))

    def get_label(self):
        return self.label

    def set_label_text(self, label, **rest):
        getattr(self.axes, f"set_{self.axis_name}label")(label, **rest)

    # ------------------------------------------------------------------------------------------------------- scale

    def get_scale(self):
        return self.axes._kind_of(self._i)[0]

    _scale = ("linear",)

    def get_transform(self):
        """What its scale does to numbers, with what the scale was given: `base`, `linthresh`, `linscale`, `linear_width`."""
        return ScaleTransform(self._scale)

    def set_inverted(self, inverted):
        self.axes.figure._core.set_inverted(self.axes._index, self._i, bool(inverted))

    def get_inverted(self):
        first, last = self.get_view_interval()
        return first > last

    def get_view_interval(self):
        return self.axes.figure._core.limits(self.axes._index, self._i)

    def axis_date(self, tz=None):
        """Shows the numbers of this axis as dates."""
        self._put("dates", (list(_moments.shifts(_moments.zone(tz))), _moments.get_language()))


class XAxis(Axis):
    def __init__(self, axes):
        super().__init__(axes, 0)


class YAxis(Axis):
    def __init__(self, axes):
        super().__init__(axes, 1)


# ----------------------------------------------------------------------------------------------------------- the lines around


class Spine:
    """One line around a chart, or several at once."""

    def __init__(self, axes, names):
        self._axes, self._names = axes, names

    def _put(self, key, value):
        for name in self._names:
            side = _POLAR_SPINES.get(name, _SIDES.index(name) if name in _SIDES else None)
            if side is not None:
                self._axes.figure._core.set_edge(self._axes._index, side, key, value)

    def set_visible(self, visible):
        self._put("shown", bool(visible))

    def get_visible(self):
        name = self._names[0]
        side = _POLAR_SPINES.get(name, _SIDES.index(name) if name in _SIDES else None)
        return side is not None and self._axes.figure._core.edge_shown(self._axes._index, side)

    def set_color(self, color):
        self._put("color", color)
        self._put("shown", True)

    set_edgecolor = set_color

    def set_linewidth(self, width):
        self._put("width", width)

    set_lw = set_linewidth

    def set_position(self, position):
        """`("outward", points)`, `("axes", part)`, `("data", value)`, `"center"` or `"zero"`."""
        position = {"center": ("axes", 0.5), "zero": ("data", 0.0)}.get(position, position)
        kind, at = position
        self._put("at", (kind, number(at)))
        self._put("shown", True)

    @classmethod
    def linear_spine(cls, axes, spine_type, **_):
        """The straight one at a side of a chart."""
        if spine_type not in _SIDES:
            raise ValueError(f"a side is one of {', '.join(map(repr, _SIDES))}, and not {spine_type!r}")
        return cls(axes, [spine_type])

    @classmethod
    def circular_spine(cls, axes, center, radius, **_):
        """The one around a round chart. It follows the edge of the chart, which `_gen_axes_patch` says."""
        return cls(axes, ["polar"])

    def register_axis(self, axis):
        """Says which axis this line belongs to, which vizers knows by its side."""

    def set_bounds(self, low=None, high=None):
        """Where the line begins and ends, as values of its axis. Without a number an end is where the axis ends."""
        if high is None and low is not None and many(low):
            low, high = low
        for name in self._names:
            axis = 1 if name in ("left", "right") else 0
            if name not in _SIDES:
                raise NotImplementedError("the line around a polar chart has no ends")
            ends = self._axes.get_ylim() if axis else self._axes.get_xlim()
            (low_, high_), one = ends, Spine(self._axes, [name])
            one._put(
                "bounds", (float(low_ if low is None else number(low)), float(high_ if high is None else number(high)))
            )
            one._put("shown", True)
            self._axes.__dict__.setdefault("_bounds", {})[name] = (low, high)

    def get_bounds(self):
        """The ends that were asked for, or `None`."""
        return self._axes.__dict__.get("_bounds", {}).get(self._names[0])

    def set(self, **given):
        for key, value in given.items():
            setter = getattr(self, f"set_{key}", None)
            only("a spine", [] if setter else [key])
            setter(value)


_POLAR_SPINES = {"polar": 3, "geo": 3}


class Spines:
    """The lines around a chart: `ax.spines["top"]`, `ax.spines[["top", "right"]]`, `ax.spines.right`."""

    def __init__(self, axes, names=_SIDES):
        self.__dict__.update(_axes=axes, _known=names)

    def __getitem__(self, key):
        names = [key] if isinstance(key, str) else list(self._known) if key == slice(None) else list(key)
        for name in names:
            if name not in self._known:
                raise KeyError(name)
        return Spine(self._axes, names)

    def __getattr__(self, name):
        try:
            return self[name]
        except KeyError:
            raise AttributeError(name) from None

    def __iter__(self):
        return iter(self._known)

    def __len__(self):
        return len(self._known)

    def keys(self):
        return list(self._known)

    def values(self):
        return [self[name] for name in self._known]

    def items(self):
        return [(name, self[name]) for name in self._known]


# ----------------------------------------------------------------------------------------------------------- methods of a chart


class Scaled:
    """The methods of `Axes` for its axes."""

    def _start_axes(self):
        self._init_axis()

    def _init_axis(self):
        self.xaxis, self.yaxis = XAxis(self), YAxis(self)

    def _kind_of(self, i):
        return self.figure._core.axis_kind(self._index, i)

    def _of(self, i):
        return (self.xaxis, self.yaxis)[i] if i < 2 else self.zaxis

    def _which(self, axis):
        names = "xyz" if hasattr(self, "zaxis") else "xy"
        if axis not in (*names, "both"):
            raise ValueError("axis is 'x', 'y' or 'both'")
        return range(len(names)) if axis == "both" else (names.index(axis),)

    def _dated(self, i, data):
        """Makes an axis one of dates if these are dates. For what goes to the core as plain numbers."""
        data = None if data is None or isinstance(data, str) else values(data if many(data) else [data])
        if isinstance(data, _moments.Dates) and not self._kind_of(i)[1]:
            self._axis(i, "dates", data._calendar)

    def _point(self, *place):
        """A point of the data as the core takes it: numbers, and names as they are. Dates make an axis one of dates."""
        for i, v in enumerate(place):
            self._dated(i, v)
        return tuple(v if isinstance(v, str) else number(v) for v in place)

    # ------------------------------------------------------------------------------------------------------- scales

    def _set_scale(self, i, value, given):
        scale, minor = _scale(value, given)
        self.figure._core.set_scale(self._index, i, scale)
        axis = self._of(i)
        axis._scale = scale
        axis._locators[0] = {"log": ticker.LogLocator, "symlog": ticker.SymmetricalLogLocator}.get(
            scale[0], ticker.AutoLocator
        )()
        axis._put("find", ("auto",))
        if minor is None and scale[0] == "symlog":
            minor = ticker.SymmetricalLogLocator(None, None, scale[2], scale[1])
        if minor is None:
            axis._put("find_minor", ("auto",))
            axis._locators[1] = ticker.NullLocator()
        else:
            axis._find(1, minor)

    def set_xscale(self, value, **given):
        """`"linear"`, `"log"`, `"symlog"`, `"logit"`, `"asinh"`, or `"function"` with `functions=(there, back)`."""
        self._set_scale(0, value, given)

    def set_yscale(self, value, **given):
        """`"linear"`, `"log"`, `"symlog"`, `"logit"`, `"asinh"`, or `"function"` with `functions=(there, back)`."""
        self._set_scale(1, value, given)

    def get_xscale(self):
        return self._kind_of(0)[0]

    def get_yscale(self):
        return self._kind_of(1)[0]

    def loglog(self, *args, **given):
        """`plot` with both axes logarithmic."""
        scale = {k: given.pop(k) for k in ("base", "subs", "nonpositive") if k in given}
        self.set_xscale("log", **scale)
        self.set_yscale("log", **scale)
        return self.plot(*args, **given)

    def semilogx(self, *args, **given):
        """`plot` with a logarithmic `x`."""
        self.set_xscale("log", **{k: given.pop(k) for k in ("base", "subs", "nonpositive") if k in given})
        return self.plot(*args, **given)

    def semilogy(self, *args, **given):
        """`plot` with a logarithmic `y`."""
        self.set_yscale("log", **{k: given.pop(k) for k in ("base", "subs", "nonpositive") if k in given})
        return self.plot(*args, **given)

    def xaxis_date(self, tz=None):
        """Shows the numbers of `x` as dates: days since 1970."""
        self.xaxis.axis_date(tz)

    def yaxis_date(self, tz=None):
        """Shows the numbers of `y` as dates: days since 1970."""
        self.yaxis.axis_date(tz)

    # ------------------------------------------------------------------------------------------------------- ends

    def _set_limits(self, axis, low, high):
        if high is None and low is not None and many(low):
            low, high = low
        for v in (low, high):
            self._dated(axis, v)
        self._axis(axis, "limits", tuple(None if v is None else number(v) for v in (low, high)))
        self._tell_limits()
        return self.figure._core.limits(self._index, axis)

    def set_xlim(self, left=None, right=None, *, xmin=None, xmax=None, auto=False, emit=True):
        return self._set_limits(0, left if xmin is None else xmin, right if xmax is None else xmax)

    def set_ylim(self, bottom=None, top=None, *, ymin=None, ymax=None, auto=False, emit=True):
        return self._set_limits(1, bottom if ymin is None else ymin, top if ymax is None else ymax)

    def get_xlim(self):
        return self.figure._core.limits(self._index, 0)

    def get_ylim(self):
        return self.figure._core.limits(self._index, 1)

    @property
    def callbacks(self):
        """Functions for `"xlim_changed"` and `"ylim_changed"`: `ax.callbacks.connect("ylim_changed", f)`. Limits that follow the
        data are looked at when the figure is drawn."""
        if not hasattr(self, "_callbacks"):
            self._callbacks = CallbackRegistry([f"{name}lim_changed" for name in "xyz"] + ["units"])
            self._ends = [self.get_xlim(), self.get_ylim()]
        return self._callbacks

    def _tell_limits(self):
        """Calls those that want to know of other limits."""
        if not hasattr(self, "_callbacks"):
            return
        for i, now in enumerate((self.get_xlim(), self.get_ylim())):
            if now != self._ends[i]:
                self._ends[i] = now
                self._callbacks.process(f"{'xy'[i]}lim_changed", self)

    def _bound(self, i, lower, upper):
        if upper is None and lower is not None and many(lower):
            lower, upper = lower
        self._dated(i, [v for v in (lower, upper) if v is not None])
        ends = (None if v is None else number(v) for v in (lower, upper))
        self.figure._core.set_bounds(self._index, i, *ends)

    def set_xbound(self, lower=None, upper=None):
        """The least and the greatest end, whichever way the axis goes."""
        self._bound(0, lower, upper)

    def set_ybound(self, lower=None, upper=None):
        """The least and the greatest end, whichever way the axis goes."""
        self._bound(1, lower, upper)

    def get_xbound(self):
        return tuple(sorted(self.get_xlim()))

    def get_ybound(self):
        return tuple(sorted(self.get_ylim()))

    def _invert(self, axis):
        self.figure._core.set_inverted(self._index, axis, not self._of(axis).get_inverted())

    def invert_xaxis(self):
        self._invert(0)

    def invert_yaxis(self):
        self._invert(1)

    def set_xinverted(self, inverted):
        self.xaxis.set_inverted(inverted)

    def set_yinverted(self, inverted):
        self.yaxis.set_inverted(inverted)

    def get_xinverted(self):
        return self.xaxis.get_inverted()

    def get_yinverted(self):
        return self.yaxis.get_inverted()

    xaxis_inverted, yaxis_inverted = get_xinverted, get_yinverted

    def margins(self, *margins, x=None, y=None, tight=True):
        """The room beyond the data, as a part of how far it goes: `margins(0)`, `margins(0.1, 0.2)`, `margins(x=0)`.

        Without arguments gives those that there are. Where a margin is asked for, the axis no longer begins at zero by itself.
        """
        if margins and (x is not None or y is not None):
            raise TypeError("margins are given in their order or by name, not both")
        if len(margins) > 2:
            raise TypeError("there are two margins")
        if margins:
            x, y = margins[0], margins[-1]
        if x is None and y is None:
            return self.get_xmargin(), self.get_ymargin()
        for i, margin in enumerate((x, y)):
            if margin is not None:
                self._margin(i, margin)
        return None

    def _margin(self, i, margin):
        if not margin > -0.5:
            raise ValueError("a margin is greater than -0.5")
        self._axis(i, "margin", float(margin))

    def set_xmargin(self, m):
        self._margin(0, m)

    def set_ymargin(self, m):
        self._margin(1, m)

    def _get_margin(self, i):
        margin = self.figure._core.axis_margin(self._index, i)
        return 0.05 if margin is None else margin

    def get_xmargin(self):
        return self._get_margin(0)

    def get_ymargin(self):
        return self._get_margin(1)

    def autoscale(self, enable=True, axis="both", tight=None):
        """Lets the axes follow the data again, or with `False` keeps them as they are now."""
        for i in self._which(axis):
            if enable:
                self._axis(i, "follow", True)
                if tight:
                    self._axis(i, "margin", 0.0)
            elif enable is False:
                self._keep(i)

    def _keep(self, i):
        self._axis(i, "limits", self.figure._core.limits(self._index, i))

    def _follows(self, i):
        return None in self.figure._core.set_ends(self._index, i)

    def get_autoscalex_on(self):
        return self._follows(0)

    def get_autoscaley_on(self):
        return self._follows(1)

    def get_autoscale_on(self):
        return self._follows(0) and self._follows(1)

    def set_autoscalex_on(self, b):
        if not b or not self._follows(0):
            self.autoscale(bool(b), "x")

    def set_autoscaley_on(self, b):
        if not b or not self._follows(1):
            self.autoscale(bool(b), "y")

    def set_autoscale_on(self, b):
        self.set_autoscalex_on(b)
        self.set_autoscaley_on(b)

    def autoscale_view(self, tight=None, scalex=True, scaley=True):
        """Does nothing: axes that follow the data always do. `tight=True` takes the room beside it away."""
        for i, wanted in enumerate((scalex, scaley)):
            if tight and wanted:
                self._axis(i, "margin", 0.0)

    def relim(self, visible_only=False):
        """Does nothing: axes always know their data."""

    def axis(self, arg=None, **ends):
        """`"off"`, `"on"`, `"equal"`, `"scaled"`, `"image"`, `"square"`, `"tight"`, `"auto"`, or four ends."""
        if arg in ("off", False):
            self._set("hide_axes", True)
        elif arg in ("on", True):
            self._set("hide_axes", False)
        elif arg in ("equal", "scaled"):
            self.set_aspect("equal")
        elif arg == "auto":
            self.set_aspect("auto")
            self.autoscale()
        elif arg == "tight":
            self.autoscale(tight=True)
        elif arg == "image":
            self.autoscale(tight=True)
            self.set_aspect("equal")
        elif arg == "square":
            self.set_aspect("equal")
            (left, right), (bottom, top) = self.get_xlim(), self.get_ylim()
            side = max(abs(right - left), abs(top - bottom))
            self.set_xlim(left, left + side)
            self.set_ylim(bottom, bottom + side)
        elif isinstance(arg, str):
            raise ValueError(f"there is no axis({arg!r})")
        elif arg is not None:
            left, right, bottom, top = arg
            self.set_xlim(left, right)
            self.set_ylim(bottom, top)
        if ends:
            self.set_xlim(ends.pop("xmin", None), ends.pop("xmax", None))
            self.set_ylim(ends.pop("ymin", None), ends.pop("ymax", None))
            only("axis", ends)
        return (*self.get_xlim(), *self.get_ylim())

    # ------------------------------------------------------------------------------------------------------- marks

    def _set_ticks(self, axis, ticks, labels, rotation=None, minor=False, color=None, fontsize=None, size=None, **rest):
        if rest.pop("rotation_mode", "xtick") not in _TURNS:
            raise ValueError(f"rotation_mode is one of {', '.join(map(repr, _TURNS))}")
        only("set_ticks", [k for k in rest if k not in ("ha", "va", "horizontalalignment", "verticalalignment")])
        self._dated(axis, ticks)
        if minor:
            if ticks is not None:
                self._of(axis).set_minor_locator(ticker.FixedLocator(ticks))
            if labels is not None:
                self._of(axis).set_minor_formatter(ticker.FixedFormatter(labels))
            return
        if ticks is not None:
            self._axis(axis, "ticks", numbers(ticks))
            self._of(axis)._locators[0] = ticker.FixedLocator(ticks)
        if labels is not None:
            self._name_ticks(axis, [str(v) for v in labels])
        if rotation is not None:
            self._rotate(axis, rotation)
        if color is not None:
            self._axis(axis, "numbers.color", color)
        if (fontsize or size) is not None:
            self._axis(axis, "numbers.size", fontsize or size)

    def _name_ticks(self, axis, labels):
        if not labels:
            return self._axis(axis, "hide_labels", True)
        try:
            self.figure._core.set_tick_labels(self._index, axis, labels)
        except ValueError:
            # Words for the marks that the axis has by itself, which then stay where they are.
            at = [at for at, _ in self._of(axis)._marks()][: len(labels)]
            self._axis(axis, "ticks", numbers(at))
            self.figure._core.set_tick_labels(self._index, axis, labels[: len(at)])
        return self._axis(axis, "hide_labels", False)

    def _rotate(self, axis, rotation):
        if axis == 1:
            raise NotImplementedError("vizers does not turn the labels of the y axis")
        self._axis(0, "rotation", {"horizontal": 0.0, "vertical": 90.0}.get(rotation, rotation))

    def set_xticks(self, ticks, labels=None, **rest):
        self._set_ticks(0, ticks, labels, **rest)

    def set_yticks(self, ticks, labels=None, **rest):
        self._set_ticks(1, ticks, labels, **rest)

    def set_xticklabels(self, labels, **rest):
        self.xaxis.set_ticklabels(labels, **rest)

    def set_yticklabels(self, labels, **rest):
        self.yaxis.set_ticklabels(labels, **rest)

    def get_xticks(self, *, minor=False):
        return self.xaxis.get_ticklocs(minor=minor)

    def get_yticks(self, *, minor=False):
        return self.yaxis.get_ticklocs(minor=minor)

    def get_xticklabels(self, minor=False, which=None):
        return self.xaxis.get_ticklabels(minor, which)

    def get_yticklabels(self, minor=False, which=None):
        return self.yaxis.get_ticklabels(minor, which)

    def get_xmajorticklabels(self):
        return self.xaxis.get_majorticklabels()

    def get_ymajorticklabels(self):
        return self.yaxis.get_majorticklabels()

    def get_xminorticklabels(self):
        return self.xaxis.get_minorticklabels()

    def get_yminorticklabels(self):
        return self.yaxis.get_minorticklabels()

    def minorticks_on(self):
        """Small marks between the others."""
        self.xaxis.minorticks_on()
        self.yaxis.minorticks_on()

    def minorticks_off(self):
        self.xaxis.minorticks_off()
        self.yaxis.minorticks_off()

    def locator_params(self, axis="both", tight=None, **given):
        """How many round numbers there are: `locator_params(nbins=4)`, and what else `MaxNLocator` takes."""
        for i in self._which(axis):
            own = self._of(i)
            locator = own.get_major_locator()
            if type(locator) is ticker.AutoLocator:
                locator = ticker.MaxNLocator("auto", steps=[1, 2, 2.5, 5, 10])
                own.set_major_locator(locator)
            locator.set_params(**given)

    def ticklabel_format(
        self, *, axis="both", style=None, scilimits=None, useOffset=None, useLocale=None, useMathText=None
    ):
        """`style="plain"` writes numbers without powers of ten, and `style="sci"` with them where `scilimits` says."""
        if style not in (None, "", "sci", "scientific", "plain"):
            raise ValueError("style is 'sci' or 'plain'")
        for i in self._which(axis):
            own = self._of(i)
            formatter = own.get_major_formatter()
            if not isinstance(formatter, ticker.ScalarFormatter):
                raise AttributeError(  # noqa: TRY004 - as matplotlib does
                    "this is for axes with plain numbers, and this one has a formatter of its own"
                )
            if style:
                formatter.set_scientific(style != "plain")
            if scilimits is not None:
                formatter.set_powerlimits(scilimits)
            if useOffset is not None:
                formatter.set_useOffset(useOffset)
            own.set_major_formatter(formatter)

    def tick_params(self, axis="both", which="major", reset=False, **given):
        """The look of marks and numbers: `length`, `width`, `color`, `direction`, `labelsize`, `labelcolor`, `colors`, `pad`,
        `rotation`, and on which sides they are: `bottom`, `top`, `left`, `right` and the same with `label` before."""
        if which not in ("major", "minor", "both"):
            raise ValueError("which is 'major', 'minor' or 'both'")
        if "colors" in given:
            given["color"] = given["labelcolor"] = given.pop("colors")
        turn = given.pop("labelrotation", given.pop("rotation", None))
        marks = {"length": "length", "size": "length", "width": "width", "color": "color", "direction": "way"}
        words = {"labelsize": "numbers.size", "labelcolor": "numbers.color", "pad": "gap"}
        places = [name for side in _SIDES for name in (side, f"label{side}")]
        if given.pop("rotation_mode", "xtick") not in _TURNS:
            raise ValueError(f"rotation_mode is one of {', '.join(map(repr, _TURNS))}")
        lines = {k: given.pop(k) for k in [k for k in given if k.startswith("grid_")]}
        if lines:
            self._grid_look(axis, which, {k.removeprefix("grid_"): v for k, v in lines.items()})
        for old, far in (("1On", False), ("2On", True)):  # as matplotlib's Tick has them
            for kind, prefix in (("tick", ""), ("label", "label")):
                if f"{kind}{old}" in given:
                    shown = given.pop(f"{kind}{old}")
                    for i in self._which(axis):
                        given[f"{prefix}{_SIDES[2 - 2 * i :][:2][far]}"] = shown
        only("tick_params", [k for k in given if k not in (*marks, *words, *places)])
        for i in self._which(axis):
            rows = [f"{row}marks" for row, name in (("", "major"), ("minor_", "minor")) if which in (name, "both")]
            for key, value in given.items():
                if key in marks:
                    for row in rows:
                        self._axis(i, f"{row}.{marks[key]}", value)
                elif key in words and which != "minor":
                    self._axis(i, words[key], value)
            if i == 2:
                continue  # the numbers of `z` have one place
            near, far = self._of(i)._names()
            self._sides(i, rows, *(given.get(k) for k in (near, far, f"label{near}", f"label{far}")))
            if turn is not None and (i == 0 or axis == "y"):
                self._rotate(i, turn)

    def _sides(self, i, rows, near, far, label_near, label_far):
        """Puts marks and numbers on the sides that are asked for, and leaves the others as they were."""
        known = self.__dict__.setdefault("_shown", [[True, False, True, False] for _ in range(3)])[i]
        asked = (near, far, label_near, label_far)
        known[:] = [old if new is None else bool(new) for old, new in zip(known, asked)]
        if near is not None or far is not None:
            for row in rows:
                self._axis(i, f"{row}.side", tuple(known[:2]))
        if label_near is not None or label_far is not None:
            self._axis(i, "hide_labels", not any(known[2:]))
            if any(known[2:]):
                self._axis(i, "side", tuple(known[2:]))

    def grid(self, visible=None, which="major", axis="both", **rest):
        """Draws or hides the lines behind the marks, for small marks too with `which="both"`. What is not said of their look,
        the style says."""
        rest.pop("zorder", None)  # they are behind everything, or over it with `set_axisbelow(False)`
        rest = {name: value for name, value in rest.items() if value is not None}
        self._grid_look(axis, which, rest)
        if rest and visible is None:
            visible = True
        for i in self._which(axis):
            shown = visible is None or bool(visible)
            if which in ("major", "both"):
                self._axis(i, "grid", shown)
            if which in ("minor", "both"):
                self._axis(i, "minor_grid", shown)

    def _grid_look(self, axis, which, given):
        look = take("grid", given, _LINES)
        rows = [row for row, name in (("grid_look", "major"), ("minor_grid_look", "minor")) if which in (name, "both")]
        for i in self._which(axis):
            for row in rows:
                for key, value in look.items():
                    self._axis(i, f"{row}.{key}", value)

    # ------------------------------------------------------------------------------------------------------- second axes

    def set_zorder(self, level):
        """Charts with more are drawn over those with less, as the one of `twinx` is over its first one."""
        self._set("zorder", float(level))

    def get_zorder(self):
        return self.figure._core.get_axes(self._index, "zorder")

    def set_rasterization_zorder(self, z):
        """Changes nothing that is seen: in files of lines a matrix is one picture already, and all else stays sharp."""

    def get_xaxis(self):
        return self.xaxis

    def get_yaxis(self):
        return self.yaxis

    def _twin(self, own, delta_zorder=None):
        twin = self.figure._new_axes(self.figure._core.twin(self._index, own), None, None, None, None, {})
        twin._of_chart = self
        if delta_zorder is not None:
            twin.set_zorder(self.get_zorder() + delta_zorder)
        return twin

    def twinx(self, axes_class=None, *, delta_zorder=None, **given):
        """Another chart over this one with the same `x`, and a `y` of its own at the right. With `delta_zorder` below zero it
        is drawn under this one."""
        twin = self._twin(1, delta_zorder)
        twin.set(**given)
        return twin

    def twiny(self, axes_class=None, *, delta_zorder=None, **given):
        """Another chart over this one with the same `y`, and an `x` of its own above."""
        twin = self._twin(0, delta_zorder)
        twin.set(**given)
        return twin

    def _second(self, i, location, functions, transform, given):
        if transform is not None and (
            not isinstance(location, (int, float)) or transform not in (self.transAxes, self.transData)
        ):
            raise NotImplementedError(
                "the transform of a second axis says what a number for its place means: transData or transAxes"
            )
        near, far = ("bottom", "top") if i == 0 else ("left", "right")
        there, back = (float, float) if functions is None else functions
        index = self.figure._core.second(self._index, i, (_function(there), _function(back)))
        second = SecondaryAxis(self.figure, index)
        second._i = i
        side = 2 - 2 * i
        if location == near:
            second._axis(i, "side", _NEAR)
        elif isinstance(location, (int, float)):
            second._axis(i, "side", _NEAR)
            self.figure._core.set_edge(
                index, side, "at", ("data" if transform == self.transData else "axes", float(location))
            )
            self.figure._core.set_edge(index, side, "shown", True)
        elif location != far:
            raise ValueError(f"a place is {near!r}, {far!r} or a number")
        second.set(**given)
        return second

    def secondary_xaxis(self, location, functions=None, *, transform=None, **given):
        """The same `x` in other units, above or at `location`: `functions` are there and back. A number is a part of the chart,
        or a value of `y` with `transform=ax.transData`."""
        return self._second(0, location, functions, transform, given)

    def secondary_yaxis(self, location, functions=None, *, transform=None, **given):
        """The same `y` in other units, at the right or at `location`: `functions` are there and back. A number is a part of the
        chart, or a value of `x` with `transform=ax.transData`."""
        return self._second(1, location, functions, transform, given)


def _secondary():
    """A chart with one axis and nothing in it. It is made when it is needed first, for `Axes` is made from what is here."""
    from ._figure import Axes

    class SecondaryAxis(Axes):
        """A second axis of a chart, in other units."""

        def set_color(self, color):
            for key in ("numbers.color", "label.color", "marks.color"):
                self._axis(self._i, key, color)
            for side in (2 - 2 * self._i, 3 - 2 * self._i):
                self.figure._core.set_edge(self._index, side, "color", color)

        def set_functions(self, functions, transform=None):
            raise NotImplementedError("make another second axis for other functions")

    return SecondaryAxis


def SecondaryAxis(figure, index):
    kind = globals().get("_made")
    if kind is None:
        kind = globals()["_made"] = _secondary()
    return kind(figure, index)


# ----------------------------------------------------------------------------------------------------------- figures


class DatedFigure:
    """The methods of `Figure` for its axes."""

    def autofmt_xdate(self, bottom=None, rotation=30, ha="right", which="major"):
        """Turns the words under the lowest charts, and leaves them out at the others. Dates of vizers are short, so that they
        fit without this too."""
        for ax in self.axes:
            spec = ax.get_subplotspec()
            if spec is None or spec.is_last_row():
                ax._rotate(0, rotation)
            else:
                ax._axis(0, "hide_labels", True)


# ----------------------------------------------------------------------------------------------------------- polar charts

_COMPASS = dict(zip(("E", "NE", "N", "NW", "W", "SW", "S", "SE"), (i * math.pi / 4 for i in range(8))))


class PolarAxes:
    """A polar chart: `x` is an angle in radians, and `y` how far it is from the middle."""

    name = "polar"

    def _begin(self):
        self.figure._core.polar(self._index)
        super()._begin()
        self.spines = Spines(self, ("polar", "start", "end", "inner"))

    def _polar(self, key, value):
        self.figure._core.polar(self._index, key, value)

    def set_theta_zero_location(self, loc, offset=0.0):
        """Where the angle 0 is: `"N"` is at the top. `offset` is in degrees."""
        if loc not in _COMPASS:
            raise ValueError(f"a place is one of {', '.join(map(repr, _COMPASS))}")
        self.set_theta_offset(_COMPASS[loc] + math.radians(offset))

    def set_theta_offset(self, offset):
        self._polar("zero", float(offset))

    def get_theta_offset(self):
        return self.figure._core.polar_look(self._index)[0]

    def set_theta_direction(self, direction):
        """`-1` or `"clockwise"`, and `1` or `"counterclockwise"`."""
        known = {"clockwise": True, -1: True, "counterclockwise": False, "anticlockwise": False, 1: False}
        if direction not in known:
            raise ValueError("a direction is 1, -1, 'clockwise' or 'counterclockwise'")
        self._polar("clockwise", known[direction])

    def get_theta_direction(self):
        return -1 if self.figure._core.polar_look(self._index)[1] else 1

    def set_thetamin(self, thetamin):
        """Where it begins, in degrees."""
        self._axis(0, "limits", (math.radians(thetamin), self.figure._core.limits(self._index, 0)[1]))

    def set_thetamax(self, thetamax):
        """Where it ends, in degrees."""
        self._axis(0, "limits", (self.figure._core.limits(self._index, 0)[0], math.radians(thetamax)))

    def get_thetamin(self):
        return math.degrees(min(self.get_xlim()))

    def get_thetamax(self):
        return math.degrees(max(self.get_xlim()))

    def set_thetalim(self, *args, **given):
        """The part of the circle: two angles in radians, or `thetamin` and `thetamax` in degrees."""
        if {"thetamin", "thetamax"} & given.keys():
            old = self.get_thetamin(), self.get_thetamax()
            given = [given.get(k, o) for k, o in zip(("thetamin", "thetamax"), old)]
            args = [math.radians(v) for v in given]
        elif given:
            args = [given.get(k) for k in ("xmin", "xmax")]
        return self.set_xlim(*args)

    def set_rmin(self, rmin):
        self.set_ylim(bottom=rmin, top=self.figure._core.set_ends(self._index, 1)[1])

    def set_rmax(self, rmax):
        self.set_ylim(bottom=self.figure._core.set_ends(self._index, 1)[0], top=rmax)

    def get_rmin(self):
        return self.get_ylim()[0]

    def get_rmax(self):
        return self.get_ylim()[1]

    def set_rlim(self, bottom=None, top=None, *, rmin=None, rmax=None, **_):
        return self.set_ylim(bottom if rmin is None else rmin, top if rmax is None else rmax)

    def set_rorigin(self, rorigin):
        """The value in the middle. What is less than the least that is shown makes a hole."""
        self._polar("origin", None if rorigin is None else float(rorigin))

    def get_rorigin(self):
        return self.figure._core.polar_look(self._index)[3]

    def set_rscale(self, *args, **given):
        self.set_yscale(*args, **given)

    def set_rticks(self, *args, **given):
        self.set_yticks(*args, **given)

    def set_rlabel_position(self, value):
        """The angle in degrees along which the numbers are written."""
        self._polar("numbers_at", float(value))

    def get_rlabel_position(self):
        at = self.figure._core.polar_look(self._index)[2]
        return 22.5 if at is None else at

    def set_thetagrids(self, angles, labels=None, fmt=None, **rest):
        """Spokes at these angles in degrees."""
        angles = numbers(angles).tolist()
        if fmt is not None and labels is None:
            labels = [fmt % v for v in angles]
        self.set_xticks([math.radians(v) for v in angles], labels, **rest)
        return self.get_xticks(), self.get_xticklabels()

    def set_rgrids(self, radii, labels=None, angle=None, fmt=None, **rest):
        """Circles at these values, which are over zero."""
        radii = numbers(radii)
        if min(radii.tolist(), default=1) <= 0:
            raise ValueError("circles are at values over zero")
        if fmt is not None and labels is None:
            labels = [fmt % v for v in radii.tolist()]
        self.set_yticks(radii, labels, **rest)
        if angle is not None:
            self.set_rlabel_position(angle)
        return self.get_yticks(), self.get_yticklabels()


MIXINS = [Scaled]
FIGURE_MIXINS = [DatedFigure]
PROJECTIONS = {"polar": PolarAxes}
PYPLOT = [
    "autoscale", "locator_params", "loglog", "margins", "minorticks_off", "minorticks_on", "semilogx", "semilogy",
    "ticklabel_format",
]  # fmt: skip
