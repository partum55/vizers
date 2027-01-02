"""The names of `matplotlib.axis`: what `ax.xaxis` and `ax.yaxis` are.

A class of charts of your own can make others in `_init_axis`. The core draws the marks and the numbers, where the transforms of
the chart say, so their `draw` is not asked.
"""

from ._axis import Axis, XAxis, YAxis

__all__ = ["Axis", "Tick", "XAxis", "XTick", "YAxis", "YTick"]


class Tick:
    """A mark of an axis with its number and its line across the chart. A chart has no such objects: this is a class to derive from
    for a projection that is written for matplotlib too."""

    def __init__(self, axes, loc, *, major=True, **_):
        self.axes, self._loc, self._major = axes, loc, major

    def get_loc(self):
        return self._loc


class XTick(Tick):
    """A mark of `x`."""


class YTick(Tick):
    """A mark of `y`."""
