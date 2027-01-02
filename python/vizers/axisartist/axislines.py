"""Charts whose axes are lines that can be moved, named and added: `ax.axis["y=0"] = ax.new_floating_axis(0, 0)`."""

from .._figure import Axes as _Chart
from ..axes_grid1.mpl_axes import AxisDict
from .axis_artist import AxisArtist

__all__ = ["Axes", "AxesZero", "GridHelperBase", "GridHelperRectlinear", "Subplot", "SubplotZero"]

_SIDES = ("left", "right", "bottom", "top")


def _side(loc):
    if loc not in _SIDES:
        raise ValueError(f"a side is one of {', '.join(map(repr, _SIDES))}, and not {loc!r}")
    return _SIDES.index(loc)


def _coordinate(nth_coord):
    if nth_coord not in (0, 1):
        raise ValueError("nth_coord is 0 or 1")
    return nth_coord


class _Lines(AxisDict):
    """The axes of a chart by their names. One that is put here is drawn, and one that is taken out is not."""

    def __setitem__(self, name, axis):
        known = self.get(name)
        if known is not None and known is not axis:
            known._leave()
        axis._enter()
        super().__setitem__(name, axis)

    def __delitem__(self, name):
        self[name]._leave()
        super().__delitem__(name)

    def pop(self, name, *usual):
        if name in self:
            self[name]._leave()
        return super().pop(name, *usual)


class GridHelperBase:
    """Knows the grid of a chart, and makes axes that go with it."""

    def _put(self, axes):
        """Gives a chart this grid."""
        axes.figure._core.set_rails(axes._index, True)

    def _course(self, loc):
        return "side", _side(loc), None

    def new_fixed_axis(self, loc, *, axis_direction=None, offset=None, axes=None, nth_coord=None):
        """An axis at a side of the chart, moved by `offset` points to the right and up."""
        kind, side, marks = self._course(loc)
        return AxisArtist(axes, (kind, side, marks if nth_coord is None else nth_coord), axis_direction or loc, offset)


class GridHelperRectlinear(GridHelperBase):
    """The grid of most charts: lines across and lines up."""

    def __init__(self, axes=None):
        self.axes = axes

    def new_floating_axis(self, nth_coord, value, axis_direction="bottom", axes=None):
        """An axis across the chart: along `x` (0) where `y` has this value, or along `y` (1) where `x` has it."""
        return AxisArtist(axes or self.axes, ("through", _coordinate(nth_coord), float(value)), axis_direction)


class Axes(_Chart):
    """A chart whose axes are in `ax.axis`: `"left"`, `"right"`, `"bottom"`, `"top"`, and those that you add."""

    _own = ("grid_helper",)
    _axisline_on = True

    def __init__(self, figure, index, grid_helper=None):
        self._grid_helper = GridHelperRectlinear(self) if grid_helper is None else grid_helper
        super().__init__(figure, index)

    def _start_axes(self):
        super()._start_axes()
        helper = self._grid_helper
        helper._put(self)
        self._axislines = _Lines(self)
        for i, loc in enumerate(_SIDES):
            axis = helper.new_fixed_axis(loc, axes=self)
            axis._index = i  # the core has them already
            if loc in ("right", "top"):
                axis.toggle(ticklabels=False, label=False)
            dict.__setitem__(self._axislines, loc, axis)

    @property
    def axis(self):
        return self._axislines

    def toggle_axisline(self, b=None):
        """Goes from these axes to the usual ones of a chart, or back."""
        self._axisline_on = not self._axisline_on if b is None else bool(b)
        if self._axisline_on:
            self._start_axes()
        else:
            self.figure._core.set_rails(self._index, False)

    def get_grid_helper(self):
        return self._grid_helper

    def new_fixed_axis(self, loc, offset=None):
        """Another axis at a side of the chart, `offset` points to the right and up of it. Put it into `ax.axis` to see it."""
        return self._grid_helper.new_fixed_axis(loc, offset=offset, axes=self)

    def new_floating_axis(self, nth_coord, value, axis_direction="bottom"):
        """An axis across the chart. Put it into `ax.axis` to see it."""
        return self._grid_helper.new_floating_axis(nth_coord, value, axis_direction=axis_direction, axes=self)


class AxesZero(Axes):
    """The same with two more axes that are hidden at first: `"xzero"` and `"yzero"`, which go through zero."""

    def _start_axes(self):
        super()._start_axes()
        for name, coordinate, way in (("xzero", 0, "bottom"), ("yzero", 1, "left")):
            axis = self.new_floating_axis(coordinate, 0.0, axis_direction=way)
            axis.set_visible(False)
            self._axislines[name] = axis


Subplot, SubplotZero = Axes, AxesZero
