"""matplotlib.pyplot's functions: `import vizers.pyplot as plt`."""

import functools

from . import _charts, style
from ._figure import Axes, Figure
from ._state import findobj as _findobj
from ._state import getp, setp
from .colors import colormaps as cm
from .colors import get_cmap

__all__ = [
    "axes", "axis", "bar", "cla", "clf", "close", "cm", "figure", "findobj", "gca", "gcf", "get", "get_cmap", "get_fignums",
    "getp", "grid", "hist", "legend",
    "plot", "polar", "rgrids",
    "savefig", "scatter", "setp", "show", "style", "subplot", "subplots", "subplots_adjust", "suptitle", "thetagrids", "tick_params",
    "tight_layout", "title", "twinx", "twiny", "xlabel", "xlim", "xscale", "xticks", "ylabel", "ylim", "yscale", "yticks",
]  # fmt: skip

# The open figures by number, in the order they were last used, and the axes that functions without one go to.
_figures = {}
_axes = {}


def figure(num=None, figsize=None, dpi=None, style=None, clear=False, **rest):
    """Makes a figure, or goes back to the open one with this number or name."""
    if isinstance(num, Figure):
        num = getattr(num, "number", None)
    name = num if isinstance(num, str) else ""
    if name:
        num = next((n for n, fig in _figures.items() if fig.get_label() == name), None)
    if num in _figures:
        fig = _figures.pop(num)
        if style is not None:
            fig.set_style(style)
        if clear:
            fig.clear()
    else:
        fig = Figure(figsize, dpi, style, **rest)
        num = num if num is not None else max((n for n in _figures if isinstance(n, int)), default=0) + 1
        fig.number = num
        fig.set_label(name)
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
    fig = ax.figure._root
    if getattr(fig, "number", None) in _figures:
        _figures[fig.number] = _figures.pop(fig.number)
    _axes[id(fig)] = ax


def subplots(
    nrows=1,
    ncols=1,
    *,
    sharex=False,
    sharey=False,
    squeeze=True,
    width_ratios=None,
    height_ratios=None,
    subplot_kw=None,
    gridspec_kw=None,
    **fig_kw,
):
    """A figure with a grid of charts. `style` is the one argument that matplotlib lacks."""
    fig = figure(**fig_kw)
    return fig, fig.subplots(
        nrows,
        ncols,
        sharex=sharex,
        sharey=sharey,
        squeeze=squeeze,
        width_ratios=width_ratios,
        height_ratios=height_ratios,
        subplot_kw=subplot_kw,
        gridspec_kw=gridspec_kw,
    )


_MOSAIC = (
    "sharex", "sharey", "width_ratios", "height_ratios", "empty_sentinel", "subplot_kw", "per_subplot_kw", "gridspec_kw"
)  # fmt: skip


def subplot_mosaic(mosaic, **rest):
    """A figure with charts by a pattern of their names, and a dict of them: `subplot_mosaic("AAB;CCB")`."""
    grid = {k: rest.pop(k) for k in _MOSAIC if k in rest}
    fig = figure(**rest)
    return fig, fig.subplot_mosaic(mosaic, **grid)


def subplot2grid(shape, loc, rowspan=1, colspan=1, fig=None, **rest):
    """A chart in a grid of this shape, from a row and a column on."""
    fig = gcf() if fig is None else fig
    (row, column), grid = loc, fig.add_gridspec(*shape)
    ax = fig.add_subplot(grid[row : row + rowspan, column : column + colspan], **rest)
    sca(ax)
    return ax


def subplot(*args, **kwargs):
    fig = gcf()
    key = args or (1, 1, 1)
    key = tuple(int(d) for d in str(key[0])) if len(key) == 1 and isinstance(key[0], int) else key
    if all(isinstance(k, (int, tuple)) for k in key):
        places = fig.__dict__.setdefault("_places", {})
        if places.get(key) not in fig.axes:
            places[key] = fig.add_subplot(*args, **kwargs)
        ax = places[key]
    else:
        ax = fig.add_subplot(*args, **kwargs)
    sca(ax)
    return ax


def axes(arg=None, **kwargs):
    """New axes over the whole figure, or at `[left, bottom, width, height]` in parts of it."""
    ax = gcf().add_subplot(**kwargs) if arg is None else gcf().add_axes(arg, **kwargs)
    sca(ax)
    return ax


def delaxes(ax=None):
    """Takes a chart off its figure."""
    (gca() if ax is None else ax).remove()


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


def get_figlabels():
    return [_figures[n].get_label() for n in get_fignums()]


def fignum_exists(num):
    """Whether a figure with this number or name is open."""
    return num in _figures or isinstance(num, str) and num in get_figlabels()


def figaspect(arg):
    """A size in inches for this height by width, or for the shape of a matrix."""
    if hasattr(arg, "shape") and arg.shape:
        arg = arg.shape[0] / arg.shape[1]
    height = 4.0
    return min(max(height / float(arg), 4.0), 56.0), height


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
    gcf().suptitle(t, **kwargs)


def tight_layout(**_):
    """Does nothing: charts always make room for what is written."""


def subplots_adjust(left=None, bottom=None, right=None, top=None, wspace=None, hspace=None):
    """Other distances between charts. What is written always has its room."""
    gcf().subplots_adjust(left, bottom, right, top, wspace, hspace)


def figlegend(*args, **kwargs):
    gcf().legend(*args, **kwargs)


def plot(*args, **kwargs):
    return gca().plot(*args, **kwargs)


def scatter(x, y, s=None, c=None, marker=None, **kwargs):
    return gca().scatter(x, y, s, c, marker, **kwargs)


def bar(x, height, width=None, bottom=None, **kwargs):
    return gca().bar(x, height, width, bottom, **kwargs)


def hist(x, bins=None, range=None, density=False, **kwargs):
    return gca().hist(x, bins, range, density, **kwargs)


def title(label, **kwargs):
    gca().set_title(label, **kwargs)


def xlabel(label, **kwargs):
    gca().set_xlabel(label, **kwargs)


def ylabel(label, **kwargs):
    gca().set_ylabel(label, **kwargs)


def legend(*args, **kwargs):
    gca().legend(*args, **kwargs)


def grid(visible=None, which="major", axis="both", **kwargs):
    gca().grid(visible, which, axis, **kwargs)


def axis(arg=None, **kwargs):
    return gca().axis(arg, **kwargs)


def tick_params(axis="both", **kwargs):
    gca().tick_params(axis, **kwargs)


def xlim(*args, **kwargs):
    return gca().set_xlim(*args, **kwargs) if args or kwargs else gca().get_xlim()


def ylim(*args, **kwargs):
    return gca().set_ylim(*args, **kwargs) if args or kwargs else gca().get_ylim()


def xticks(ticks=None, labels=None, *, minor=False, **kwargs):
    """Puts marks along `x`, and gives where they are and what is written there."""
    if ticks is not None or labels is not None or kwargs:
        gca().set_xticks(ticks, labels, minor=minor, **kwargs)
    return gca().get_xticks(minor=minor), gca().get_xticklabels(minor)


def yticks(ticks=None, labels=None, *, minor=False, **kwargs):
    """Puts marks along `y`, and gives where they are and what is written there."""
    if ticks is not None or labels is not None or kwargs:
        gca().set_yticks(ticks, labels, minor=minor, **kwargs)
    return gca().get_yticks(minor=minor), gca().get_yticklabels(minor)


def xscale(value, **kwargs):
    gca().set_xscale(value, **kwargs)


def yscale(value, **kwargs):
    gca().set_yscale(value, **kwargs)


def twinx(ax=None):
    """Another chart over this one with the same `x`, which functions without one go to from now on."""
    twin = (gca() if ax is None else ax).twinx()
    sca(twin)
    return twin


def twiny(ax=None):
    """Another chart over this one with the same `y`, which functions without one go to from now on."""
    twin = (gca() if ax is None else ax).twiny()
    sca(twin)
    return twin


def polar(*args, **kwargs):
    """Lines around a middle: `polar(theta, r)`, with the angles in radians."""
    ax = gca() if gcf().axes else axes(projection="polar")
    if not hasattr(ax, "set_rgrids"):
        raise ValueError("this chart is not polar: make another with subplot(projection='polar')")
    return ax.plot(*args, **kwargs)


def _polar_only(name):
    ax = gca()
    if not hasattr(ax, "set_rgrids"):
        raise RuntimeError(f"{name} is for polar charts")
    return ax


def rgrids(radii=None, labels=None, angle=None, fmt=None, **kwargs):
    """Circles at these values of a polar chart. Gives them and their words."""
    ax = _polar_only("rgrids")
    if radii is not None:
        return ax.set_rgrids(radii, labels, angle, fmt, **kwargs)
    return ax.get_yticks(), ax.get_yticklabels()


def thetagrids(angles=None, labels=None, fmt=None, **kwargs):
    """Spokes at these angles of a polar chart, in degrees. Gives them and their words."""
    ax = _polar_only("thetagrids")
    if angles is not None:
        return ax.set_thetagrids(angles, labels, fmt, **kwargs)
    return ax.get_xticks(), ax.get_xticklabels()


def _of_axes(name):
    method = getattr(Axes, name)

    @functools.wraps(method)
    def function(*args, **kwargs):
        return getattr(gca(), name)(*args, **kwargs)

    return function


for _name in _charts.PYPLOT:
    globals()[_name] = _of_axes(_name)
__all__ += [*_charts.PYPLOT]  # noqa: PLE0604
