"""Charts over charts whose axes are lines that can be moved."""

from ..axes_grid1.parasite_axes import host_axes_class_factory, parasite_axes_class_factory
from .axislines import Axes

__all__ = ["HostAxes", "ParasiteAxes", "SubplotHost"]

ParasiteAxes = parasite_axes_class_factory(Axes)
HostAxes = SubplotHost = host_axes_class_factory(Axes)
