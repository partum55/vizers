"""matplotlib.pyplot's functions: `import vizers.pyplot as plt`."""

import functools
import time

from . import _charts, _show, cm, style  # noqa: F401
from ._figure import Axes, Figure
from ._settings import cycler, rc, rc_context, rcdefaults, rcParams, rcParamsDefault, xkcd  # noqa: F401 (pyplot has them)
from ._state import findobj as _findobj
from ._state import getp, setp  # noqa: F401
from .colors import Normalize, color_sequences, colormaps, get_cmap  # noqa: F401
from .gridspec import GridSpec, SubplotSpec  # noqa: F401
from .image import imread, imsave  # noqa: F401
from .lines import Line2D  # noqa: F401
from .patches import Circle, Polygon, Rectangle  # noqa: F401
from .ticker import (  # noqa: F401
    AutoLocator,
    FixedFormatter,
    FixedLocator,
    FormatStrFormatter,
    Formatter,
    FuncFormatter,
    IndexLocator,
    LinearLocator,
    Locator,
    LogFormatter,
    LogFormatterExponent,
    LogFormatterMathtext,
    LogLocator,
    MaxNLocator,
    MultipleLocator,
    NullFormatter,
    NullLocator,
    ScalarFormatter,
)

# The open figures by number, in the order they were last used.
_figures = {}


def figure(num=None, figsize=None, dpi=None, *, style=None, clear=False, FigureClass=Figure, **rest):  # noqa: F811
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
        if style is not None:
            rest["style"] = style
        fig = FigureClass(figsize=figsize, dpi=dpi, **rest)
        num = num if num is not None else max((n for n in _figures if isinstance(n, int)), default=0) + 1
        fig.number = num
        fig.set_label(name)
    _figures[num] = fig
    return fig


def gcf():
    return next(reversed(_figures.values())) if _figures else figure()


def gca():
    return gcf().gca()


def sca(ax):
    """Makes this the axes that functions without one go to."""
    fig = ax.figure._root
    if fig.number in _figures:
        _figures[fig.number] = _figures.pop(fig.number)
    fig.sca(ax)


def gci():
    """The last artist here that draws numbers as colours, or nothing."""
    if not _figures:
        return None
    fig = gcf()
    chosen = getattr(fig, "_mappable", None)
    charts = [fig.gca(), *reversed(fig.axes)] if fig.axes else []
    artists = [a for ax in charts for a in reversed(ax._artists) if getattr(a, "_mapped", False)]
    return chosen if chosen in artists else next(iter(artists), None)


def sci(im):
    """Makes this the artist that `clim`, `set_cmap` and `colorbar` are about."""
    sca(im.axes)
    im.figure._root._mappable = im


def colorbar(mappable=None, cax=None, ax=None, **kwargs):
    """A bar that says which colour is which number: of `mappable`, or of what was drawn last that has such colours."""
    mappable = mappable or gci()
    if mappable is None:
        raise RuntimeError("there is nothing here that draws numbers as colours")
    return gcf().colorbar(mappable, cax, ax, **kwargs)


def clim(vmin=None, vmax=None):
    """Which numbers have the first and the last colour of the map."""
    artist = gci()
    if artist is None:
        raise RuntimeError("there is nothing here that draws numbers as colours")
    artist.set_clim(vmin, vmax)


def set_cmap(cmap):
    """Another colour map, for what is drawn from now on and for the last thing that has one."""
    name = getattr(get_cmap(cmap), "name", cmap)
    rcParams["image.cmap"] = name
    if gci() is not None:
        gci().set_cmap(cmap)


def _setter(name):
    def function():
        set_cmap(name)

    function.__name__, function.__doc__ = name, f"Takes the colour map `{name}`, as `set_cmap` does."
    return function


for _name in ("autumn", "bone", "cool", "copper", "flag", "gray", "hot", "hsv", "inferno", "jet", "magma", "nipy_spectral", "pink",
              "plasma", "prism", "spring", "summer", "viridis", "winter"):  # fmt: skip
    globals()[_name] = _setter(_name)


def box(on=None):
    """Draws the lines around the chart or hides them; without an argument, changes that."""
    ax = gca()
    ax.set_frame_on(not ax.get_frame_on() if on is None else on)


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
        for gone in _figures.values():
            _show.close(gone)
        _figures.clear()
    elif _figures:
        number = gcf().number if fig is None else getattr(fig, "number", fig)
        if isinstance(number, str):
            number = next((n for n, f in _figures.items() if f.get_label() == number), None)
        if number in _figures:
            _show.close(_figures.pop(number))


def _forget(fig):
    """Its window was closed."""
    if _figures.get(fig.number) is fig:
        del _figures[fig.number]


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


_interactive = False


def show(block=None):
    """Shows all open figures in windows, or in the notebook, and waits until the windows are closed.

    With `block=False`, or after `ion()`, it does not wait: the windows then work while `pause` runs.
    """
    figures = list(_figures.values())
    for fig in _show.show(figures, block=not _interactive if block is None else block):
        _forget(fig)


def pause(interval):
    """Shows the open figures as they are by now, and lets their windows work for so many seconds."""
    if _figures and not _show.in_notebook() and _show.has_screen():
        figures = list(_figures.values())
        _show.open_windows(figures)
        for fig in _show.run(figures, interval):
            _forget(fig)
    else:
        time.sleep(interval)


def draw():
    """Shows what the figure in use is by now, if it has a window."""
    if _interactive:
        pause(0.001)


draw_if_interactive = draw


def ion():
    """From now on `show` does not wait."""
    global _interactive
    _interactive = True


def ioff():
    """From now on `show` waits until the windows are closed."""
    global _interactive
    _interactive = False


def isinteractive():
    return _interactive


def switch_backend(newbackend):
    """`"agg"` and the others of matplotlib that only write files open no windows. All the rest are the windows of vizers."""
    rcParams["backend"] = newbackend


def clf():
    gcf().clear()


def cla():
    gca().clear()


def figimage(X, *args, **kwargs):
    return gcf().figimage(X, *args, **kwargs)


def savefig(fname, **kwargs):
    gcf().savefig(fname, **kwargs)


def suptitle(t, **kwargs):
    return gcf().suptitle(t, **kwargs)


def figtext(x, y, s, fontdict=None, **kwargs):
    return gcf().text(x, y, s, fontdict, **kwargs)


def figlegend(*args, **kwargs):
    return gcf().legend(*args, **kwargs)


def tight_layout(*, pad=None, h_pad=None, w_pad=None, rect=None):
    """Other distances: charts always make room for what is written."""
    gcf().tight_layout(pad=pad, h_pad=h_pad, w_pad=w_pad, rect=rect)


def subplots_adjust(left=None, bottom=None, right=None, top=None, wspace=None, hspace=None):
    """Other distances between charts. What is written always has its room."""
    gcf().subplots_adjust(left, bottom, right, top, wspace, hspace)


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

__all__ = [_name for _name in globals() if not _name.startswith("_") and _name not in ("functools", "time")]
