"""An axis of a chart that can be told where it runs, which way its words go, and how far from it they are.

The core lays them out. What is here keeps what was asked until the axis is put into a chart: `ax.axis["x"] = axis`.
"""

from .._artist import only
from .axisline_style import AxislineStyle

__all__ = ["AxisArtist", "AxisLabel", "TickLabels", "Ticks"]

_OPPOSITE = {"left": "right", "right": "left", "top": "bottom", "bottom": "top"}


class _Part:
    """The line, the marks, the numbers or the name of an axis."""

    def __init__(self, owner, key):
        self._owner, self._key, self._visible, self._look = owner, key, True, {}

    def _put(self, key, value):
        self._owner._put(f"{self._key}.{key}", value)

    def _keep(self, key, value):
        self._look[key] = value
        self._put(key, value)

    def set(self, **given):
        for name, value in given.items():
            setter = getattr(self, f"set_{name}", None)
            only("a part of an axis", [] if setter else [name])
            setter(value)

    def get_visible(self):
        return self._visible

    def set_color(self, color):
        self._keep("color", color)

    def get_color(self):
        return self._look.get("color", "auto")


class Line(_Part):
    """The line of an axis."""

    def set_visible(self, visible):
        self._visible = bool(visible)
        self._put("shown", self._visible)

    def set_linewidth(self, width):
        self._keep("width", float(width))

    set_lw, set_edgecolor = set_linewidth, _Part.set_color

    def get_linewidth(self):
        return self._look.get("width")

    def set_clip_on(self, b):
        """Does nothing: an axis across a chart ends where the chart does."""

    set_clip_box = set_clip_path = set_clip_on


class Ticks(_Part):
    """The short marks of an axis."""

    def set_visible(self, visible):
        self._visible = bool(visible)
        # What is not hidden is as the style has it, unless more was asked.
        self._put("shown", False if not visible else True if self._look else None)

    def _ask(self, key, value):
        self._look[key] = value
        self._put(key, value)
        if self._visible:
            self._put("shown", True)

    def set_ticksize(self, ticksize):
        """How long they are, in points."""
        self._ask("length", float(ticksize))

    def get_ticksize(self):
        return self._look.get("length")

    def set_tick_direction(self, direction):
        """`"out"` towards the numbers, `"in"`, or `"inout"`."""
        self._ask("way", direction)

    def get_tick_direction(self):
        return self._look.get("way", "out")

    def set_tick_out(self, b):
        self.set_tick_direction("out" if b else "in")

    def get_tick_out(self):
        return self.get_tick_direction() == "out"

    def set_markeredgewidth(self, width):
        self._ask("width", float(width))

    set_linewidth = set_markeredgewidth
    set_markeredgecolor = _Part.set_color


class AxisLabel(_Part):
    """The name of an axis. It is that of the `x` or the `y` of the chart until it gets words of its own."""

    _angles = {"left": 180, "right": 0, "bottom": 0, "top": 180}
    _across = {"left": 0.0, "center": 0.5, "right": 1.0}
    _up = {"bottom": 0.0, "center": 0.5, "center_baseline": 0.5, "top": 1.0, "baseline": None}
    _words = None

    def set_visible(self, visible):
        self._visible = bool(visible)
        self._put("hidden", not visible)

    def set_text(self, s):
        self._words = str(s)
        self._owner._put("label", self._words)

    set_label = set_text

    def get_text(self):
        return self._words or ""

    def set_pad(self, pad):
        """Points between it and what is nearer to the line."""
        self._keep("gap", float(pad))

    def get_pad(self):
        return self._look.get("gap")

    def set_axis_direction(self, d):
        """Turns and aligns it as at this side of a chart: `"left"`, `"right"`, `"bottom"` or `"top"`."""
        if d not in _OPPOSITE:
            raise ValueError(f"a direction is one of {', '.join(map(repr, _OPPOSITE))}, and not {d!r}")
        self._direction = d
        self._put("lead", d)
        for key, value in (("turn", 0.0), ("across", None), ("up", None)):
            self._put(key, value)

    set_default_alignment = set_default_angle = set_axis_direction

    def invert_axis_direction(self):
        self.set_axis_direction(_OPPOSITE[self._direction])

    def set_rotation(self, rotation):
        """Degrees from the way of the axis."""
        rotation = {"horizontal": 0.0, "vertical": 90.0}.get(rotation, rotation)
        self._look["rotation"] = float(rotation)
        self._put("turn", float(rotation) - self._angles[self._direction])

    def get_rotation(self):
        return self._look.get("rotation", self._angles[self._direction])

    def set_ha(self, align):
        self._put("across", self._across[align])

    def set_va(self, align):
        if align not in self._up:
            raise ValueError(f"va is one of {', '.join(map(repr, self._up))}")
        # The foot of letters is their baseline, but for what goes under it.
        self._put("up", self._up[align])

    set_horizontalalignment, set_verticalalignment = set_ha, set_va

    def set_fontsize(self, size):
        self._keep("size", size)

    set_size = set_fontsize

    def get_fontsize(self):
        return self._look.get("size")

    get_size = get_fontsize


class TickLabels(AxisLabel):
    """The numbers of an axis."""

    _angles = {"left": 90, "right": -90, "bottom": 0, "top": 180}

    def set_text(self, s):
        raise NotImplementedError("the numbers of an axis come from its ticks: use set_xticks or a formatter")


class _Helper:
    """Where an axis runs."""

    def __init__(self, axis):
        self._axis = axis

    @property
    def nth_coord_ticks(self):
        """The coordinate whose numbers a side of a chart has, 0 or 1."""
        _, side, marks = self._axis._course
        return marks if marks is not None else int(side < 2)

    @nth_coord_ticks.setter
    def nth_coord_ticks(self, value):
        kind, side, _ = self._axis._course
        if kind != "side":
            raise AttributeError("only an axis at a side of a chart can have the numbers of the other coordinate")
        self._axis._run((kind, side, int(value)))

    def set_extremes(self, e1, e2):
        """From where to where it goes along the curve. `None` is as far as it can be seen."""
        kind, *rest = self._axis._course
        if kind != "curve":
            raise AttributeError("only an axis along a curve has ends of its own")
        ends = (float("-inf") if e1 is None else float(e1), float("inf") if e2 is None else float(e2))
        self._axis._run((kind, *rest[:2], *ends))


class AxisArtist:
    """An axis: `line`, `major_ticks`, `major_ticklabels`, `minor_ticks`, `minor_ticklabels` and `label`."""

    zorder = 2.5

    def __init__(self, axes, course, direction, offset=None):
        self.axes, self._course, self._direction = axes, course, direction
        self._index, self._kept, self._visible, self._style = None, {}, True, None
        self.line = Line(self, "line")
        self.major_ticks, self.minor_ticks = Ticks(self, "marks"), Ticks(self, "small_marks")
        self.major_ticklabels = TickLabels(self, "numbers")
        self.minor_ticklabels = self.major_ticklabels
        self.label = AxisLabel(self, "name")
        for part in (self.major_ticklabels, self.label):
            part._direction = direction
        self._helper = _Helper(self)
        if offset is not None:
            self._put("offset", tuple(float(v) for v in offset))

    # ------------------------------------------------------------------------------------------------ in the core

    def _put(self, key, value):
        self._kept[key] = value
        if self._index is not None:
            self.axes.figure._core.set_rail(self.axes._index, self._index, key, value)

    def _run(self, course):
        self._course = course
        self._put("course", course)

    def _enter(self):
        """Puts it into its chart, with all that was asked of it."""
        if self._index is None:
            self._index = self.axes.figure._core.add_rail(self.axes._index, self._course, self._direction)
            for key, value in self._kept.items():
                self._put(key, value)
        self._put("hidden", not self._visible)

    def _leave(self):
        if self._index is not None:
            self.axes.figure._core.set_rail(self.axes._index, self._index, "hidden", True)

    # ---------------------------------------------------------------------------------------------------- what it is

    def get_helper(self):
        return self._helper

    def set_visible(self, visible):
        self._visible = bool(visible)
        if self._index is not None:
            self._put("hidden", not visible)

    def get_visible(self):
        return self._visible

    def set_zorder(self, level):
        self.zorder = level
        self._put("zorder", float(level))

    def get_zorder(self):
        return self.zorder

    def set_label(self, s):
        """Its name."""
        self.label.set_text(s)

    @property
    def LABELPAD(self):
        return self.label.get_pad()

    @LABELPAD.setter
    def LABELPAD(self, v):
        self.label.set_pad(v)

    def set_axis_direction(self, axis_direction):
        """Lays all of its words out as at this side of a chart."""
        for part in (self.major_ticklabels, self.label):
            part.set_axis_direction(axis_direction)
        self._direction = axis_direction
        way = "-" if axis_direction in ("left", "top") else "+"
        self.set_ticklabel_direction(way)
        self.set_axislabel_direction(way)

    @staticmethod
    def _way(direction):
        if direction not in ("+", "-"):
            raise ValueError("a direction is '+', at the right of whoever goes along the axis, or '-'")
        return direction == "-"

    def set_ticklabel_direction(self, tick_direction):
        """The side of its numbers: `"+"` is at the right of whoever goes along it, and `"-"` at the left."""
        self._put("numbers.at_left", self._way(tick_direction))

    def set_axislabel_direction(self, label_direction):
        """The same for its name."""
        self._put("name.at_left", self._way(label_direction))

    def invert_ticklabel_direction(self):
        """Puts its numbers at the other side."""
        usual = self._direction in ("left", "top")
        self._put("numbers.at_left", not self._kept.get("numbers.at_left", usual))
        self.major_ticklabels.invert_axis_direction()

    def set_axisline_style(self, axisline_style=None, **kwargs):
        """`"->"` or `"-|>"` for an arrow at its end. Without a style, says which there are."""
        if axisline_style is None:
            return ", ".join(AxislineStyle.get_styles())
        if not isinstance(axisline_style, AxislineStyle):
            axisline_style = AxislineStyle(axisline_style, **kwargs)
        self._style = axisline_style
        self._put("line.tip", axisline_style._spec)
        return None

    def get_axisline_style(self):
        return self._style

    def toggle(self, all=None, ticks=None, ticklabels=None, label=None):
        """Shows or hides everything here, or the marks, the numbers and the name each by itself."""
        for part, own in ((self.major_ticks, ticks), (self.major_ticklabels, ticklabels), (self.label, label)):
            wanted = all if own is None else own
            if wanted is not None:
                part.set_visible(wanted)
        if (all if ticks is None else ticks) is not None:
            self.minor_ticks.set_visible(all if ticks is None else ticks)

    def set(self, **given):
        for name, value in given.items():
            setter = getattr(self, f"set_{name}", None)
            only("an axis", [] if setter else [name])
            setter(value)
