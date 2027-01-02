"""A picture with its red, its green and its blue beside it."""

from .._data import values
from . import axes_size as Size
from .axes_divider import make_axes_locatable
from .mpl_axes import Axes

__all__ = ["RGBAxes", "make_rgb_axes"]


def make_rgb_axes(ax, pad=0.01, axes_class=None, **kwargs):
    """Three charts at the right of `ax`, which together are as high as it is. `pad` is a part of its height."""
    divider = make_axes_locatable(ax)
    part = (1 - 2 * pad) / 3
    gap, high = pad * Size.AxesY(ax), part * Size.AxesY(ax)
    divider.set_horizontal([Size.AxesX(ax), gap, part * Size.AxesX(ax)])
    divider.set_vertical([high, gap, high, gap, high])
    ax.set_axes_locator(divider.new_locator(0, 0, ny1=-1))
    charts = []
    for row in (4, 2, 0):
        one = ax.figure.add_axes((0, 0, 1, 1), axes_class=axes_class or type(ax), sharex=ax, sharey=ax, **kwargs)
        one.set_axes_locator(divider.new_locator(nx=2, ny=row))
        one.tick_params(labelbottom=False, labelleft=False)
        charts.append(one)
    return charts


class RGBAxes:
    """Four charts for a picture and its three colours: `RGB`, and at its right `R`, `G` and `B`."""

    _defaultAxesClass = Axes

    def __init__(self, fig, rect, *, pad=0, axes_class=None, **kwargs):
        kind = axes_class or self._defaultAxesClass
        four = isinstance(rect, (list, tuple)) and len(rect) == 4
        self.RGB = (fig.add_axes if four else fig.add_subplot)(rect, axes_class=kind, **kwargs)
        self.R, self.G, self.B = make_rgb_axes(self.RGB, pad=pad, axes_class=kind, **kwargs)
        for ax in (self.RGB, self.R, self.G, self.B):
            # White can be seen on any of them, and parts pictures that have no distance.
            ax.spines[:].set_color("w")
            ax.tick_params(color="w")

    def imshow_rgb(self, r, g, b, **kwargs):
        """Shows three matrices as one picture, and each in its colour. Gives the four pictures."""
        import numers as nm

        r, g, b = (values(c) for c in (r, g, b))
        if not r.shape == g.shape == b.shape:
            raise ValueError(f"the three matrices have different shapes: {r.shape}, {g.shape} and {b.shape}")
        none = nm.zeros(r.shape)
        rows = ((r, g, b), (r, none, none), (none, g, none), (none, none, b))
        charts = (self.RGB, self.R, self.G, self.B)
        return tuple(ax.imshow(nm.stack(row, -1), **kwargs) for ax, row in zip(charts, rows))
