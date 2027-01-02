"""Charts that have others over them: a second and a third axis at the right, or data in other coordinates."""

import functools
import operator

from ..transforms import IdentityTransform, as_transform
from .mpl_axes import Axes

__all__ = [
    "HostAxes", "HostAxesBase", "ParasiteAxes", "ParasiteAxesBase", "SubplotHost", "host_axes", "host_axes_class_factory",
    "host_subplot", "parasite_axes_class_factory",
]  # fmt: skip


class ParasiteAxesBase:
    """A chart over another one, in the same place."""

    _parent_axes = transAux = _viewlim_mode = None

    def get_viewlim_mode(self):
        return self._viewlim_mode

    def _only(self, *names):
        """Leaves it the axes at these sides."""
        sides = ("left", "right", "bottom", "top")
        if hasattr(self, "_grid_helper"):
            self._set("hide_axes", False)
            for name in sides:
                self.axis[name].set_visible(name in names)
                if name in names:
                    self.axis[name].toggle(ticklabels=True, label=True)
            return
        for i, axis in enumerate((self.xaxis, self.yaxis)):
            near, far = (side in names for side in (sides[2 - 2 * i], sides[3 - 2 * i]))
            shown = self.__dict__.setdefault("_shown", [[True, False, True, False] for _ in range(3)])
            shown[i] = [near, far, near, far]
            axis._put("marks.side", (near, far))
            axis._put("side", (near, far))
        self._set("hide_axes", not names)


class HostAxesBase:
    """A chart that others can lie over: `twinx`, `twiny`, `twin` and `get_aux_axes` make them."""

    _base_axes_class = Axes

    def _begin(self):
        self.parasites = []
        super()._begin()

    def get_legend_handles_labels(self):
        """What has a name here and in the charts over this one."""
        charts = [super(), *self.parasites]
        found = [chart.get_legend_handles_labels() for chart in charts]
        return functools.reduce(operator.iadd, (handles for handles, _ in found), []), functools.reduce(
            operator.iadd, (labels for _, labels in found), []
        )

    def legend(self, *args, **given):
        """Names the series of this chart and of those over it."""
        if not args and not {"handles", "labels"} & given.keys():
            args = self.get_legend_handles_labels()
        return super().legend(*args, **given)

    def _lay_over(self, own, transform, numbers, axes_class, given, sides):
        kind = parasite_axes_class_factory(axes_class or self._base_axes_class)
        node = None if transform is None else as_transform(transform, self)._core
        index = self.figure._core.lay_through(self._index, own, node, numbers)
        over = self.figure._new_axes(index, None, None, None, None, {}, axes_class=kind)
        over._parent_axes, over._of_chart, over.transAux = self, self, transform
        over._only(*sides)
        over.set(**given)
        self.parasites.append(over)
        return over

    def get_aux_axes(self, tr=None, viewlim_mode="equal", axes_class=None, *, sharex=None, sharey=None, **kwargs):
        """A chart over this one whose data goes through `tr` to the numbers of this one. Its axes are hidden.

        With `viewlim_mode=None` and no transform it has axes of its own, but for those that `sharex` and `sharey` say.
        """
        if viewlim_mode not in (None, "equal", "transform"):
            raise ValueError("viewlim_mode is None, 'equal' or 'transform'")
        for name, of in (("sharex", sharex), ("sharey", sharey)):
            if of not in (None, self):
                raise NotImplementedError(f"{name} is this chart or nothing: others have another place")
        own = (False, False)
        if tr is None and viewlim_mode is None:
            own = (sharex is None, sharey is None)
        over = self._lay_over(own, tr, viewlim_mode == "transform", axes_class, kwargs, ())
        over._viewlim_mode = viewlim_mode
        return over

    def twinx(self, axes_class=None):
        """Another chart over this one with the same `x`, and a `y` of its own at the right."""
        self.axis["right"].set_visible(False)
        return self._lay_over((False, True), None, False, axes_class, {}, ("right",))

    def twiny(self, axes_class=None):
        """Another chart over this one with the same `y`, and an `x` of its own above."""
        self.axis["top"].set_visible(False)
        return self._lay_over((True, False), None, False, axes_class, {}, ("top",))

    def twin(self, aux_trans=None, axes_class=None):
        """Another chart over this one with axes above and at the right that say where its data is in other units.

        `aux_trans` leads from these units to those of this chart.
        """
        self.axis["top"].set_visible(False)
        self.axis["right"].set_visible(False)
        return self._lay_over((False, False), aux_trans or IdentityTransform(), True, axes_class, {}, ("top", "right"))


@functools.cache
def parasite_axes_class_factory(axes_class=Axes):
    """A class of charts that lie over others."""
    if issubclass(axes_class, ParasiteAxesBase):
        return axes_class
    about = {"__doc__": ParasiteAxesBase.__doc__}
    return type(f"{axes_class.__name__}Parasite", (ParasiteAxesBase, axes_class), about)


@functools.cache
def host_axes_class_factory(axes_class=Axes):
    """A class of charts that others can lie over."""
    if issubclass(axes_class, HostAxesBase):
        return axes_class
    about = {"__doc__": HostAxesBase.__doc__, "_base_axes_class": axes_class}
    return type(f"{axes_class.__name__}HostAxes", (HostAxesBase, axes_class), about)


ParasiteAxes = parasite_axes_class_factory(Axes)
HostAxes = SubplotHost = host_axes_class_factory(Axes)


def host_axes(*args, axes_class=Axes, figure=None, **kwargs):
    """A chart that others can lie over, at a place of a grid as `add_subplot` takes it, or exactly at `[left, bottom, width,
    height]`."""
    from .. import pyplot as plt

    figure = plt.gcf() if figure is None else figure
    exact = len(args) == 1 and isinstance(args[0], (tuple, list)) and len(args[0]) == 4
    add = figure.add_axes if exact else figure.add_subplot
    ax = add(*args, axes_class=host_axes_class_factory(axes_class), **kwargs)
    plt.sca(ax)
    return ax


host_subplot = host_axes
