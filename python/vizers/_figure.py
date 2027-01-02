"""Figures, axes and artists with matplotlib's names. What is drawn, and how, is in Rust."""

import os
import pathlib

from . import _charts, _layout, _table, _vizers, layout_engine
from ._artist import Artist, BarContainer, Line2D, PathCollection, ScalarMappable, only, scatter_look, take
from ._axis import Spines
from ._data import flat, number, numbers, parse_format, values
from ._events import Events
from ._settings import rcParams
from ._state import _DRAWN, findobj
from ._stats import _bar_errors


@_table.lines_take_data
@_table.takes_data
class Axes(*_charts.MIXINS):
    """One chart of a figure."""

    _legend = None

    def __init__(self, figure, index):
        self.figure, self._index = figure, index
        self._begin()

    def _begin(self):
        """What a chart has before anything is in it."""
        self._artists, self._legend = [], None
        self._set_lim_and_transforms()
        self.spines = Spines(self, tuple(self._gen_axes_spines()))
        self._start_axes()
        self._take_projection()

    def _set(self, key, value):
        self.figure._core.set_axes(self._index, key, value)

    def _axis(self, axis, key, value):
        self.figure._core.set_axis(self._index, axis, key, value)

    def _add(self, kind, index, given):
        """Wraps the artist that the core just made, and sets what was asked of it."""
        artist = self._add_one(kind, index, given)
        self.figure._core.settle(self._index)
        return artist

    def _add_one(self, kind, index, given):
        """The same for one of several that one call makes. After the last, `settle` says that the call is over."""
        label = given.get("label")
        artist = kind.__new__(kind) if isinstance(kind, type) else kind
        artist.axes, artist.figure, artist._index = self, self.figure, index
        artist._label = "" if label is None else str(label)
        return self._dress(artist, given)

    def _dress(self, artist, given):
        """Gives an artist that the core has its look."""
        try:
            if given.get("label") is not None:
                given["label"] = str(given["label"])
            if isinstance(artist, ScalarMappable) and (artist._mapped or "numbers" in given):
                # What was set after the figure was made is for new charts, as in matplotlib.
                cmap = rcParams["image.cmap"]
                if not given.keys() & {"map", "colorizer"} and cmap != self.figure._root._made.get("image.cmap"):
                    given["map"] = cmap
            artist._put_all(given)
        except BaseException:
            artist.remove()  # half an artist is worse than none
            raise
        self._artists.append(artist)
        return artist

    # ----------------------------------------------------------------------------------------------------- charts

    def plot(self, *args, **given):
        """Lines through points: `plot(y)`, `plot(x, y)`, `plot(x, y, "r--o")`, and several of these in a row."""
        # What was set after the figure was made is for new lines, as in matplotlib.
        later = dict(rcParams._core.lines_since(self.figure._root._made))
        later, given = take("plot", later, Line2D._keys), take("plot", given, Line2D._keys)
        groups, args = [], list(args)
        while args:
            data = [args.pop(0)]
            if args and not isinstance(args[0], str):
                data.append(args.pop(0))
            groups.append((data, args.pop(0) if args and isinstance(args[0], str) else ""))
        lines = []
        for data, text in groups:
            y = values(data[-1])
            columns = [y[:, i] for i in range(y.shape[1])] if getattr(y, "ndim", 1) == 2 else [y]
            x = values(data[0] if len(data) == 2 else range(len(columns[0])))
            look = later | take("plot", parse_format(text), Line2D._keys) | given
            for i, column in enumerate(columns):
                one = x[:, i] if getattr(x, "ndim", 1) == 2 else x
                one = one if isinstance(one, list) else numbers(one)
                column = column if isinstance(column, list) else numbers(column)
                index = self.figure._core.line(self._index, one, column)
                lines.append(self._add(Line2D, index, dict(look)))
        return lines

    def scatter(self, x, y, s=None, c=None, marker=None, **given):
        """Points. `s` is their area in points squared, and `c` their colour: one for all or one for each.

        Numbers as `c` become colours by `cmap`, `norm`, `vmin` and `vmax`, and then `colorbar` says which is which.
        """
        x, y = flat(x), flat(y)
        return self._add(
            PathCollection,
            self.figure._core.scatter(self._index, x, y),
            scatter_look(len(x), s, c, marker, given),
        )

    def bar(self, x, height, width=None, bottom=None, *, align="center", **given):
        """Upright bars. `width` is the style's own unless given."""
        errors, given = _bar_errors(given)
        look = take("bar", given, BarContainer._keys)
        if align not in ("center", "edge"):
            raise ValueError("align is 'center' or 'edge'")
        if width is not None:
            look["widths"] = numbers(width)
        if bottom is not None:
            self._dated(1, bottom)
            look["bottom"] = numbers(bottom)
        look["from_edge"] = align == "edge"
        bars = self._add(BarContainer, self.figure._core.bars(self._index, flat(x), numbers(height)), look)
        return self._finish_bars(bars, flat(x), errors, 0)

    # ------------------------------------------------------------------------------------------------------- axes

    def set_box_aspect(self, aspect=None):
        """How high the chart is, in widths of it: 1 is a square. `None` fills the room that there is."""
        self._set("box_aspect", None if aspect is None else float(aspect))
        self._box = aspect

    def get_box_aspect(self):
        return getattr(self, "_box", None)

    def set_adjustable(self, adjustable, share=False):
        """What gives way to an aspect: the `"box"` of the chart, or its limits with `"datalim"`, and then it keeps its size."""
        if adjustable not in ("box", "datalim"):
            raise ValueError("adjustable is 'box' or 'datalim'")
        self._loose = adjustable == "datalim"
        self._set("loose", self._loose)

    _loose = False

    def get_adjustable(self):
        return "datalim" if self._loose else "box"

    def set_aspect(self, aspect, adjustable=None, anchor=None, share=False):
        """`"equal"` makes circles round; a number is how long a unit of `y` is, in units of `x`."""
        if adjustable is not None:
            self.set_adjustable(adjustable)
        if anchor is not None:
            self.set_anchor(anchor)
        self._set("aspect", {"equal": 1.0, "auto": None}.get(aspect, aspect))

    def set_anchor(self, anchor, share=False):
        """Where a chart with an aspect is in its room: `"C"`, `"N"`, `"NE"` and the like, or parts of it from the left and from
        below. By itself it is at the left, under its title."""
        if isinstance(anchor, str) and anchor not in _ANCHORS:
            raise ValueError(f"an anchor is one of {', '.join(map(repr, _ANCHORS))}, or two numbers")
        at = _ANCHORS[anchor] if isinstance(anchor, str) else tuple(anchor)
        self._anchor = anchor
        self._set("anchor", (float(at[0]), 1.0 - float(at[1])))

    def get_anchor(self):
        return getattr(self, "_anchor", "W")

    def set_visible(self, b):
        """An axes that is not visible takes up its place, and shows nothing."""
        self._visible = bool(b)
        self._set("hidden", not b)

    def get_visible(self):
        return getattr(self, "_visible", True)

    def set_facecolor(self, color):
        """What is behind the data; `None` is as the style has it, and `"none"` is nothing."""
        self._set("face", color)

    set_fc = set_facecolor

    def get_facecolor(self):
        """The colour behind the data, as red, green, blue and how dense it is, each from 0 to 1."""
        return tuple(self.figure._core.get_axes(self._index, "face"))

    get_fc = get_facecolor

    def get_legend(self):
        """The legend, or `None` if there is none."""
        return self._legend

    def set_axis_off(self):
        self.axis("off")

    def get_figure(self, root=False):
        """The figure or the part of one that it is in; with `root`, the whole figure."""
        return self.figure._root if root else self.figure

    def set_frame_on(self, b):
        """Draws the lines around the chart, or none of them."""
        self.spines[:].set_visible(b)

    def get_frame_on(self):
        return any(spine.get_visible() for spine in self.spines.values())

    def set(self, **given):
        for name, value in given.items():
            name = "frame_on" if name == "frameon" else name.removesuffix("3d")
            setter = getattr(self, f"set_{name}", None)
            only("Axes.set", [] if setter else [name])
            # `x` in a name is for both kinds of axes: `xlim3d` is `xlim`.
            several = name in ("xlim", "ylim", "zlim")
            setter(*value) if several else setter(value)

    def clear(self):
        self.figure._core.clear_axes(self._index)
        for name in ("_shown", "_named"):
            self.__dict__.pop(name, None)
        self._begin()

    cla = clear


class Page:
    """What is on a figure and in none of its charts. Its numbers are parts of the figure."""

    _index = _vizers.PAGE
    _dress, _adopt = Axes._dress, Axes._adopt
    add_line, add_patch, add_artist = Axes.add_line, Axes.add_patch, Axes.add_artist

    def __init__(self, figure):
        self.figure, self._artists = figure, []

    transData = property(lambda self: self.figure.transSubfigure)

    @staticmethod
    def _point(*place):
        return tuple(number(v) for v in place)


# Axes by the name of their projection.
# Parts of the room from the left and from below.
_ANCHORS = {"C": (0.5, 0.5), "N": (0.5, 1), "S": (0.5, 0), "W": (0, 0.5), "E": (1, 0.5)}
_ANCHORS |= {"NW": (0, 1), "NE": (1, 1), "SW": (0, 0), "SE": (1, 0)}
_KINDS = {None: Axes, "rectilinear": Axes} | {
    name: type(cls.__name__, (cls, Axes), {"__doc__": cls.__doc__}) for name, cls in _charts.PROJECTIONS.items()
}


# Arguments of `savefig` that have nothing to change.
_IDLE = ("bbox_inches", "pad_inches", "bbox_extra_artists", "edgecolor", "orientation", "papertype", "backend")


def _background(transparent, facecolor):
    """What is behind the charts of a file: a colour, `"paper"` for that of the style, or nothing."""
    if transparent is None and facecolor is None:
        return rcParams._core.background()
    if transparent:
        return "none"
    if facecolor is not None and facecolor != "auto":
        return facecolor
    return "paper" if transparent is False else None


def _quality(given):
    given = dict(given or {})
    quality = given.pop("quality", None)
    only("pil_kwargs", given)
    return None if quality is None else int(quality)


def _info(metadata):
    """What a file says of itself. `None` leaves something out, as in matplotlib."""
    return [(str(key), str(words)) for key, words in (metadata or {}).items() if words is not None]


class _Pen:
    """What the `draw` of an artist of your own is given. What it asks to be drawn, the core draws."""

    def __init__(self, figure):
        self.figure, self.dpi = figure, figure.dpi

    def points_to_pixels(self, points):
        return points * self.dpi / 72

    def get_canvas_width_height(self):
        return tuple(v * self.dpi for v in self.figure.get_size_inches())

    def flipy(self):
        return False

    def __getattr__(self, name):
        if name.startswith("_"):
            raise AttributeError(name)
        raise NotImplementedError(f"vizers draws in Rust: a draw of your own has other artists drawn, and no {name}")


class _Canvas:
    """The little of matplotlib's canvas that programs call by themselves."""

    def __init__(self, figure):
        self.figure = self.manager = None
        self.figure, self.manager = figure, self

    def draw(self):
        """Lets everybody have a say who waits for a figure to be drawn. Its picture is made when it is shown or written."""
        self.figure._ready()

    draw_idle = draw

    def get_renderer(self):
        return _Pen(self.figure)

    def mpl_connect(self, s, func):
        """Calls `func` with an event when something happens: `"draw_event"`, `"close_event"`, and in a window the buttons, the
        wheel and the moves of the mouse and the keys. What a function changes is shown when it is done."""
        return self.figure._events.connect(s, func)

    def mpl_disconnect(self, cid):
        self.figure._events.disconnect(cid)

    def flush_events(self):
        from .pyplot import pause

        pause(0.0)

    def get_width_height(self):
        return tuple(round(v * self.figure.dpi) for v in self.figure.get_size_inches())

    def set_window_title(self, title):
        self.figure.set_label(title)

    def get_window_title(self):
        return self.figure.get_label()

    def buffer_rgba(self):
        """The pixels of the figure: rows, columns, and red, green, blue and alpha, as bytes."""
        w, h = self.get_width_height()
        return memoryview(self.figure._ready().file("raw")).cast("B", (h, w, 4))

    tostring_rgba = buffer_rgba

    def print_figure(self, filename, **how):
        self.figure.savefig(filename, **how)

    def __getattr__(self, name):
        if name.startswith("_"):
            raise AttributeError(name)
        raise NotImplementedError(f"vizers has no canvas.{name}: it is no widget of another toolkit")


class Figure(*_charts.FIGURE_MIXINS):
    """A page with one or more charts."""

    def __init__(self, figsize=None, dpi=None, style=None, facecolor=None, frameon=True, **rest):
        layouts = _layout.asked(rest)
        only("figure", rest)
        self._made = rcParams._core.copy()
        self._core, self._root = _vizers.Figure(self._made, style), self
        self._charts, self._parts, self._page = [], [], Page(self)
        self._events = Events(self)
        self._animation = None  # the last one that was made of it, which its window plays
        if figsize is not None:
            self._core.set("size", tuple(float(v) for v in figsize))
        if dpi is not None:
            self._core.set("dpi", float(dpi))
        if facecolor is not None:
            self.set_facecolor(facecolor)
        if not frameon:
            self.set_frameon(False)
        if layouts is not None:
            self.set_layout_engine(layouts)

    number = None  # which `pyplot` gives it
    _getting_ready = False

    def add_artist(self, artist, clip=False):
        """Puts a line or a shape of your own on the figure. Its numbers are parts of that, unless it has a transform."""
        return self._page.add_artist(artist)

    @staticmethod
    def _kind(projection):
        if projection not in _KINDS:
            raise ValueError(f"no projection {projection!r}: there are {', '.join(map(repr, _KINDS))}")
        return _KINDS[projection]

    def clear(self, keep_observers=False):
        self._core.clear()
        self._charts, self._parts, self._page = [], [], Page(self)
        for name in ("_said", "_adjusted", "_current"):
            self.__dict__.pop(name, None)

    clf = clear

    _engine = None

    def get_layout_engine(self):
        """What says how far apart the charts are, if something does."""
        return self._engine

    def set_layout_engine(self, layout=None, **given):
        """`"constrained"`, `"compressed"`, `"tight"`, `"none"`, or an engine of `vizers.layout_engine`. Charts always make room for
        what is written, so these are only distances: `fig.set_layout_engine("constrained", w_pad=.1)`."""
        self._engine = layout_engine.engine(layout, given)
        for key, usual in (("edge", None), ("apart", [None] * 2), ("spread", [None] * 2), ("outside", [0.0] * 4)):
            self._core.set_panel(None, key, usual)
        if self._engine is not None:
            self._engine._join(self)

    def tight_layout(self, *, pad=None, h_pad=None, w_pad=None, rect=None):
        """Other distances: charts always make room for what is written. `pad` at the edges and the others between charts are in
        sizes of the font, and `rect` is `(left, bottom, right, top)`, the part of the figure for the charts."""
        layout_engine.TightLayoutEngine(pad=pad, h_pad=h_pad, w_pad=w_pad, rect=rect).execute(self)

    # -------------------------------------------------------------------------------------------------------- look

    def set_style(self, style):
        """Another style for the whole figure: a name, or a dict such as `{"base": "dark", "bar_width": 0.8}`."""
        self._core.set("style", style)

    def set_size_inches(self, w, h=None):
        self._core.set("size", tuple(float(v) for v in (w if h is None else (w, h))))

    def get_size_inches(self):
        return self._core.size

    def get_dpi(self):
        return self._core.dpi

    dpi = property(get_dpi, lambda self, dpi: self.set_dpi(dpi))

    def get_figwidth(self):
        return self._core.size[0]

    def get_figheight(self):
        return self._core.size[1]

    def set_figwidth(self, val):
        self.set_size_inches(val, self.get_figheight())

    def set_figheight(self, val):
        self.set_size_inches(self.get_figwidth(), val)

    def get_facecolor(self):
        """The colour behind all charts, as four numbers from 0 to 1. Without one it is transparent."""
        return self._core.face or (0.0, 0.0, 0.0, 0.0)

    def get_frameon(self):
        """Whether there is a colour behind the charts."""
        return self._core.face is not None

    def set_frameon(self, b):
        if b and not self.get_frameon():
            self.set_facecolor("paper")
        elif not b:
            self.set_facecolor("none")

    frameon = property(get_frameon, set_frameon)

    def sca(self, a):
        """Makes this the chart that `gca` gives."""
        self._current = a
        return a

    def gca(self):
        """The chart in use: the last one that was made or chosen, or a new one."""
        ax = getattr(self, "_current", None)
        if ax is None or ax not in self.axes:
            ax = self.sca(self.axes[-1] if self.axes else self.add_subplot())
        return ax

    def set(self, **given):
        for name, value in given.items():
            setter = getattr(self, f"set_{name}", None) or getattr(self, name if name.startswith("sup") else "_", None)
            only("Figure.set", [] if setter else [name])
            setter(*value) if name == "size_inches" else setter(value)

    def get_label(self):
        return getattr(self, "_label", "")

    def set_label(self, label):
        self._label = str(label)

    def get_figure(self, root=None):
        return self

    @property
    def canvas(self):
        if "_canvas" not in self.__dict__:
            self._canvas = _Canvas(self)
        return self._canvas

    def set_dpi(self, dpi):
        self._core.set("dpi", float(dpi))

    # ------------------------------------------------------------------------------------------------------- files

    def savefig(
        self,
        fname,
        *,
        dpi=None,
        style=None,
        transparent=None,
        facecolor=None,
        format=None,
        metadata=None,
        pil_kwargs=None,
        **rest,
    ):
        """Writes a file of the kind that its name ends in: PNG, PDF, SVG, SVGZ, EPS, PS, JPEG, TIFF, WebP, GIF or raw pixels.

        It is transparent unless `facecolor` is given, `transparent=False`, or the format can't be. Words stay words in a PDF.
        `style` draws this one file in another style. `metadata` is what a PDF, PNG or SVG says of itself: `{"Title": "..."}`.
        `pil_kwargs={"quality": 80}` is for a JPEG. `bbox_inches`, `pad_inches`, `edgecolor`, `orientation` and `backend` change
        nothing: nothing is ever cut off, and there is no edge.
        """
        only("savefig", [k for k in rest if k not in _IDLE])
        named = isinstance(fname, (str, os.PathLike))
        suffix = pathlib.PurePath(fname).suffix if named else ""
        kind = (format or suffix.lstrip(".") or rcParams["savefig.format"]).lower()
        dpi = rcParams["savefig.dpi"] if dpi is None else dpi
        data = self._ready().file(
            kind,
            None if dpi == "figure" else float(dpi),
            style,
            _background(transparent, facecolor),
            _quality(pil_kwargs),
            _info(metadata),
        )
        if not named:
            fname.write(data)
            return
        path = pathlib.Path(fname)
        (path if suffix else path.with_name(f"{path.name}.{kind}")).write_bytes(data)

    def _repr_png_(self):
        # Notebooks are light or dark, so the figure brings its own slide.
        return self._ready().file("png", background="paper")

    def findobj(self, match=None, include_self=True):
        """What is in it: all, those of a class, or those that a function says yes to."""
        return findobj(self, match, include_self)

    def _ready(self):
        """Has artists with a `draw` of their own say what they draw. Gives the core, which draws the rest."""
        root = self._root
        if root._getting_ready:
            return root._core
        root._getting_ready = True
        try:
            root._draw_own()
            root._events.drawn()
        finally:
            root._getting_ready = False
        return root._core

    def _draw_own(self):
        """Calls the `draw` of artists of classes that vizers does not have."""
        root = self
        for place in (*root._charts, root._page):
            for artist in [a for a in place._artists if isinstance(a, Artist)]:
                if type(artist).draw is Artist.draw or type(artist).__module__.startswith("vizers"):
                    continue
                drawn = []
                before = _DRAWN.set(drawn)
                try:
                    artist.draw(_Pen(root))
                finally:
                    _DRAWN.reset(before)
                for one in drawn:
                    if one is not artist and one._index is None:
                        home = one.axes or place
                        home._adopt(one, hosted=True)
                        root._core.host(home._index, [one._index], False)
                root._core.host(place._index, [artist._index], artist not in drawn)

    def show(self, warn=True):
        """Shows the figure in a notebook or in a window, and waits until that is closed.

        In the window the left button moves a chart or turns one in space, the wheel zooms, the right button draws a box to zoom
        to, and F1 tells the keys. Limits and cameras stay as they were in the end.
        """
        from ._show import show

        show([self])
