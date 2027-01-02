"""The names of `matplotlib.projections`: the kinds of charts that `projection=` knows, and a way to add your own."""

from .._figure import _KINDS
from . import geo, polar
from .geo import AitoffAxes, HammerAxes, LambertAxes, MollweideAxes
from .polar import PolarAxes

__all__ = [
    "AitoffAxes", "HammerAxes", "LambertAxes", "MollweideAxes", "PolarAxes", "geo", "get_projection_class",
    "get_projection_names", "polar", "register_projection",
]  # fmt: skip


def register_projection(cls):
    """Lets `add_subplot(projection=cls.name)` make a chart of this class."""
    if not getattr(cls, "name", None):
        raise ValueError("a projection has a name: set `name` of the class")
    if not hasattr(cls, "_own"):
        raise TypeError(f"a projection is a class of vizers.axes.Axes, and not {cls!r}")
    _KINDS[cls.name] = cls


def get_projection_class(projection=None):
    """The class of charts with this name."""
    if projection not in _KINDS:
        raise ValueError(f"Unknown projection {projection!r}")
    return _KINDS[projection]


def get_projection_names():
    return sorted(name for name in _KINDS if name)
