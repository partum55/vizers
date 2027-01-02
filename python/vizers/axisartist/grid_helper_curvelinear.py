"""Grids of curves under a chart, and axes along them."""

from .axis_artist import AxisArtist
from .axislines import GridHelperBase, _coordinate
from .grid_finder import GridFinder

__all__ = ["GridHelperCurveLinear"]


class GridHelperCurveLinear(GridHelperBase):
    """A grid whose lines are straight in coordinates that `aux_trans` leads from to those of the chart.

    `aux_trans` is a transform, or a pair of functions of `x` and `y`, there and back.
    """

    def __init__(self, aux_trans, extreme_finder=None, grid_locator1=None, grid_locator2=None, tick_formatter1=None,
                 tick_formatter2=None):  # fmt: skip
        self._charts = []
        self.grid_finder = GridFinder(
            aux_trans, extreme_finder, grid_locator1, grid_locator2, tick_formatter1, tick_formatter2
        )

    def _shown(self):
        return self.grid_finder.extreme_finder._spec()

    def _put(self, axes):
        if axes not in self._charts:
            axes.figure._core.set_rails(axes._index, False)
            self._charts.append(axes)
        finder = self.grid_finder
        axes.figure._core.set_curves(axes._index, finder.get_transform()._core, self._shown(), finder._steps())

    def update_grid_finder(self, aux_trans=None, **kwargs):
        """Another transform, or other places and words of the lines."""
        if aux_trans is not None:
            self.grid_finder.update_transform(aux_trans)
        self.grid_finder.update(**kwargs)
        for axes in self._charts:
            self._put(axes)

    def new_floating_axis(self, nth_coord, value, axes=None, axis_direction="bottom"):
        """An axis along the curve where the first coordinate (0) or the second (1) has this value."""
        course = ("curve", _coordinate(nth_coord), float(value), float("-inf"), float("inf"))
        # matplotlib takes no direction here either: `set_axis_direction` is the way.
        return AxisArtist(axes or self._charts[0], course, "bottom")
