"""Charts with the shape of a part of a grid of curves: a sector, a slanted box."""

import functools

from .._data import numbers
from ..axes_grid1.parasite_axes import host_axes_class_factory
from ..path import Path
from . import axislines, grid_helper_curvelinear
from .grid_finder import ExtremeFinderSimple

__all__ = ["ExtremeFinderFixed", "FloatingAxes", "FloatingAxesBase", "FloatingSubplot", "GridHelperCurveLinear",
           "floatingaxes_class_factory"]  # fmt: skip


class ExtremeFinderFixed(ExtremeFinderSimple):
    """A grid that goes from `x0` to `x1` and from `y0` to `y1`."""

    def __init__(self, extremes):
        x0, x1, y0, y1 = (float(v) for v in numbers(extremes))
        self._ends = (x0, x1), (y0, y1)

    def _spec(self):
        return self._ends


class GridHelperCurveLinear(grid_helper_curvelinear.GridHelperCurveLinear):
    """A grid of curves with ends: `extremes` are `(x0, x1, y0, y1)` in its own coordinates."""

    def __init__(self, aux_trans, extremes, grid_locator1=None, grid_locator2=None, tick_formatter1=None,
                 tick_formatter2=None):  # fmt: skip
        finder = ExtremeFinderFixed(extremes)
        super().__init__(aux_trans, finder, grid_locator1, grid_locator2, tick_formatter1, tick_formatter2)

    def _course(self, loc):
        (x0, x1), (y0, y1) = self._shown()
        fixed, value = {"left": (0, x0), "right": (0, x1), "bottom": (1, y0), "top": (1, y1)}[loc]
        return "curve", fixed, value, float("-inf"), float("inf")

    def new_fixed_axis(self, loc, nth_coord=None, axis_direction=None, offset=None, axes=None):
        """An axis along one side of the part that is shown."""
        if nth_coord is not None:
            raise NotImplementedError(
                "the axes along the sides of such a chart have the numbers of the other coordinate"
            )
        axislines._side(loc)
        return axislines.AxisArtist(axes, self._course(loc), axis_direction or loc, offset)


class FloatingAxesBase:
    """A chart with the shape of its grid."""

    def __init__(self, figure, index, *, grid_helper):
        if not isinstance(grid_helper, GridHelperCurveLinear):
            raise TypeError("grid_helper is a GridHelperCurveLinear of vizers.axisartist.floating_axes")
        super().__init__(figure, index, grid_helper=grid_helper)

    def _start_axes(self):
        super()._start_axes()
        self.set_aspect("equal")

    def _ground_path(self):
        (x0, x1), (y0, y1) = self.get_grid_helper()._shown()
        corners = Path([(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)], closed=True)
        return corners.interpolated(100).transformed(self.get_grid_helper().grid_finder.get_transform())

    def _ground_transform(self):
        return self.transData

    def adjust_axes_lim(self):
        """Does nothing: the limits of the chart are those of its shape."""


@functools.cache
def floatingaxes_class_factory(axes_class):
    """A class of charts with the shape of their grid."""
    about = {"__doc__": FloatingAxesBase.__doc__}
    return type(f"Floating{axes_class.__name__}", (FloatingAxesBase, axes_class), about)


FloatingAxes = FloatingSubplot = floatingaxes_class_factory(host_axes_class_factory(axislines.Axes))
