"""Colour maps by name, and colours for numbers that no chart has: matplotlib's `matplotlib.cm`."""

from . import _fields
from ._data import numbers
from .colors import Normalize, colormaps

__all__ = ["ScalarMappable", "get_cmap"]


def __getattr__(name):
    return getattr(colormaps, name)


def get_cmap(name=None, lut=None):
    from . import pyplot

    return pyplot.get_cmap(name, lut)


class ScalarMappable(_fields.ScalarMappable):
    """A norm and a colour map without a chart. `colorbar` takes it, and says which colour is which number."""

    def __init__(self, norm=None, cmap=None):
        self.axes = self.figure = self._index = self._made = None
        self._label, self._waiting = "", {}
        self.norm, self.cmap = Normalize() if norm is None else norm, cmap
        self._ends = None

    def set_array(self, A):
        """Numbers whose ends the norm takes if it has none."""
        flat = numbers(A)
        self._ends = (min(flat), max(flat)) if len(flat) else None

    def _put(self, key, value):
        if self.axes is None:
            self._waiting[key] = value
        else:
            super()._put(key, value)

    def _join(self, axes):
        """Gets what it needs to have a bar at this chart."""
        low, high = self._ends or (0.0, 1.0)
        self.axes, self.figure = axes, axes.figure
        self._index = self.figure._core.scale(axes._index, low, high)
        given = {} if self.cmap is None else {"map": self.cmap}
        self._put_all({"norm": self.norm} | given | self._waiting)
