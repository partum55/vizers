"""matplotlib.pyplot's functions: `import vizers.pyplot as plt`."""

import functools

from . import _charts, style
from ._figure import Axes, Figure
from ._state import findobj as _findobj
from ._state import getp, setp
from .colors import colormaps as cm
from .colors import get_cmap

__all__ = [
    "axes", "axis", "bar", "cla", "clf", "close", "cm", "figlegend", "figtext", "figure", "findobj", "gca", "gcf", "get",
    "get_cmap", "get_fignums", "getp", "grid", "hist", "legend",
    "plot",
    "savefig", "scatter", "setp", "show", "style", "subplot", "subplots", "subplots_adjust", "suptitle", "tick_params",
    "tight_layout", "title", "xlabel", "xlim", "xticks", "ylabel", "ylim", "yticks",
]  # fmt: skip

# The open figures by number, in the order they were last used, and the axes that functions without one go to.
_figures = {}
_axes = {}


def figure(num=None, figsize=None, dpi=None, style=None):
    """Makes a figure, or goes back to the open one with this number."""
    if num in _figures:
        fig = _figures.pop(num)
        if style is not None:
            fig.set_style(style)
    else:
        fig = Figure(figsize, dpi, style)
        num = num if num is not None else max((n for n in _figures if isinstance(n, int)), default=0) + 1
        fig.number = num
    _figures[num] = fig
    return fig


def gcf():
    return next(reversed(_figures.values())) if _figures else figure()


def gca():
    fig = gcf()
    axes = _axes.get(id(fig))
    if axes is None or axes not in fig.axes:
        axes = fig.axes[-1] if fig.axes else fig.add_subplot()
        _axes[id(fig)] = axes
    return axes


def sca(ax):
    """Makes this the axes that functions without one go to."""
    fig = ax.figure
    if getattr(fig, "number", None) in _figures:
        _figures[fig.number] = _figures.pop(fig.number)
    _axes[id(fig)] = ax


def subplots(nrows=1, ncols=1, *, sharex=False, sharey=False, squeeze=True, subplot_kw=None, **fig_kw):
    """A figure with a grid of charts. `style` is the one argument that matplotlib lacks."""
    fig = figure(**fig_kw)
    return fig, fig.subplots(nrows, ncols, sharex=sharex, sharey=sharey, squeeze=squeeze, subplot_kw=subplot_kw)


def subplot(*args, **kwargs):
    fig = gcf()
    key = args or (1, 1, 1)
    key = tuple(int(d) for d in str(key[0])) if len(key) == 1 else key
    places = fig.__dict__.setdefault("_places", {})
    if places.get(key) not in fig.axes:
        places[key] = fig.add_subplot(*args, **kwargs)
    sca(places[key])
    return places[key]


def axes(projection=None):
    """New axes over the whole figure: `axes(projection="3d")`."""
    ax = gcf().add_subplot(projection=projection)
    sca(ax)
    return ax


def close(fig=None):
    """Forgets the figure in use, one by its number, or with "all" every one."""
    if fig == "all":
        _figures.clear()
        _axes.clear()
    elif _figures:
        number = gcf().number if fig is None else getattr(fig, "number", fig)
        gone = _figures.pop(number, None)
        _axes.pop(id(gone), None)


def get_fignums():
    return sorted(n for n in _figures if isinstance(n, int))


get = getp


def findobj(o=None, match=None, include_self=True):
    """What is in a figure, the one in use if none is given: all, those of a class, or those that a function says yes to."""
    return _findobj(gcf() if o is None else o, match, include_self)


def show(block=None):
    """Shows all open figures, and forgets them."""
    for fig in list(_figures.values()):
        fig.show()
    close("all")


def clf():
    gcf().clear()


def cla():
    gca().clear()


def savefig(fname, **kwargs):
    gcf().savefig(fname, **kwargs)


def suptitle(t, **kwargs):
    return gcf().suptitle(t, **kwargs)


def figtext(x, y, s, fontdict=None, **kwargs):
    return gcf().text(x, y, s, fontdict, **kwargs)


def figlegend(*args, **kwargs):
    return gcf().legend(*args, **kwargs)


def tight_layout(**_):
    """Does nothing: charts always make room for what is written."""


def subplots_adjust(**_):
    """Does nothing: charts always make room for what is written."""


def plot(*args, **kwargs):
    return gca().plot(*args, **kwargs)


def scatter(x, y, s=None, c=None, marker=None, **kwargs):
    return gca().scatter(x, y, s, c, marker, **kwargs)


def bar(x, height, width=None, bottom=None, **kwargs):
    return gca().bar(x, height, width, bottom, **kwargs)


def hist(x, bins=None, range=None, density=False, **kwargs):
    return gca().hist(x, bins, range, density, **kwargs)


def title(label, *args, **kwargs):
    return gca().set_title(label, *args, **kwargs)


def xlabel(label, *args, **kwargs):
    return gca().set_xlabel(label, *args, **kwargs)


def ylabel(label, *args, **kwargs):
    return gca().set_ylabel(label, *args, **kwargs)


def legend(*args, **kwargs):
    return gca().legend(*args, **kwargs)


def grid(visible=None, which="major", axis="both", **kwargs):
    gca().grid(visible, which, axis, **kwargs)


def axis(arg=None):
    return gca().axis(arg)


def tick_params(axis="both", **kwargs):
    gca().tick_params(axis, **kwargs)


def xlim(*args, **kwargs):
    return gca().set_xlim(*args, **kwargs) if args or kwargs else gca().get_xlim()


def ylim(*args, **kwargs):
    return gca().set_ylim(*args, **kwargs) if args or kwargs else gca().get_ylim()


def xticks(ticks=None, labels=None, **kwargs):
    gca().set_xticks(ticks, labels, **kwargs)


def yticks(ticks=None, labels=None, **kwargs):
    gca().set_yticks(ticks, labels, **kwargs)


def _of_axes(name):
    method = getattr(Axes, name)

    @functools.wraps(method)
    def function(*args, **kwargs):
        return getattr(gca(), name)(*args, **kwargs)

    return function


for _name in _charts.PYPLOT:
    globals()[_name] = _of_axes(_name)
__all__ += [*_charts.PYPLOT]  # noqa: PLE0604
