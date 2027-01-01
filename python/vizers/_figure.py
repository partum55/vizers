"""Figures, axes and artists with matplotlib's names. What is drawn, and how, is in Rust."""

import os
import pathlib

from . import _charts, _layout, _vizers
from ._artist import BarContainer, Line2D, PathCollection, only, take
from ._data import flat, many, numbers, parse_format, values
from ._settings import rcParams

_SIDES = ("left", "right", "top", "bottom")


class _Spine:
    """Lines around a chart. Their colour and width are those of the style: `axes.edgecolor` and `axes.linewidth`."""

    def __init__(self, axes, names):
        self._axes, self._names = axes, names

    def set_visible(self, visible):
        for name in self._names:
            self._axes._frame[_SIDES.index(name)] = bool(visible)
        self._axes._set("frame", self._axes._frame)

    def get_visible(self):
        i = _SIDES.index(self._names[0])
        shown = self._axes._frame[i]
        return self._axes.figure._core.frame[i] if shown is None else shown


class _Spines:
    def __init__(self, axes):
        self._axes = axes

    def __getitem__(self, key):
        names = [key] if isinstance(key, str) else list(_SIDES) if key == slice(None) else list(key)
        for name in names:
            if name not in _SIDES:
                raise KeyError(name)
        return _Spine(self._axes, names)

    def __getattr__(self, name):
        if name.startswith("_"):
            raise AttributeError(name)
        try:
            return self[name]
        except KeyError:
            raise AttributeError(name) from None

    def __iter__(self):
        return iter(_SIDES)

    def keys(self):
        return list(_SIDES)

    def values(self):
        return [self[name] for name in _SIDES]

    def items(self):
        return [(name, self[name]) for name in _SIDES]


class Axes(*_charts.MIXINS):
    """One chart of a figure."""

    def __init__(self, figure, index):
        self.figure, self._index = figure, index
        self.spines, self._frame = _Spines(self), [None] * 4
        self._artists = []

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
        artist = kind.__new__(kind)
        artist.axes, artist.figure, artist._index = self, self.figure, index
        artist._label = "" if label is None else str(label)
        return self._dress(artist, given)

    def _dress(self, artist, given):
        """Gives an artist that the core has its look."""
        try:
            if given.get("label") is not None:
                given["label"] = str(given["label"])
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
        """Points. `s` is their area in points squared, one for all or one for each."""
        usual = rcParams["scatter.marker"]
        given = {"color": c, "marker": usual if marker is None and usual != "o" else marker} | given
        look = take("scatter", given, PathCollection._keys)
        if look.get("edge") == "face":
            del look["edge"]
        if s is not None:
            look["sizes"] = numbers(s) ** 0.5
        return self._add(PathCollection, self.figure._core.scatter(self._index, flat(x), flat(y)), look)

    def bar(self, x, height, width=None, bottom=None, *, align="center", **given):
        """Upright bars. `width` is the style's own unless given."""
        look = take("bar", given, BarContainer._keys)
        if align not in ("center", "edge"):
            raise ValueError("align is 'center' or 'edge'")
        if width is not None:
            look["widths"] = numbers(width)
        if bottom is not None:
            look["bottom"] = numbers(bottom)
        look["from_edge"] = align == "edge"
        return self._add(BarContainer, self.figure._core.bars(self._index, flat(x), numbers(height)), look)

    def hist(self, x, bins=None, range=None, density=False, **given):
        """Counts of values in bins, as bars. Returns the counts, the edges of the bins and the bars."""
        look = take("hist", given, BarContainer._keys)
        bins = rcParams["hist.bins"] if bins is None else bins
        if isinstance(bins, str):
            raise NotImplementedError("vizers takes a number of bins or their edges, not the name of a rule")
        bins = numbers(bins) if many(bins) else int(bins)
        data = values(x)
        if isinstance(data, list) or data.ndim > 1:
            raise NotImplementedError("hist takes one row of numbers: call it once for each data set")
        counts, edges, index = self.figure._core.histogram(self._index, data, bins, range, bool(density))
        return numbers(counts), numbers(edges), self._add(BarContainer, index, look)

    # ------------------------------------------------------------------------------------------------------ words

    def set_title(self, label, loc=None, **rest):
        only("set_title", rest)
        self._set("title_align", loc)
        self._set("title", str(label))

    def set_xlabel(self, label, **rest):
        only("set_xlabel", rest)
        self._axis(0, "label", str(label))

    def set_ylabel(self, label, **rest):
        only("set_ylabel", rest)
        self._axis(1, "label", str(label))

    def legend(self, *args, loc=None, frameon=None, ncols=None, ncol=None, **rest):
        """Names the series above the chart, or inside it at `loc`.

        `frameon`, `ncols` and `ncol` change nothing: there is no frame, and the names take the room that there is.
        """
        only("legend", [k for k in rest if k not in ("labels", "handles")])
        handles = rest.get("handles") or (args[0] if len(args) == 2 else None)
        labels = rest.get("labels") or (args[-1] if args else None)
        if handles is not None:
            handles = list(handles)
            for handle in handles:
                if handle.axes is None:
                    self._name_only(handle)
            for artist in self._artists:
                if all(artist is not h for h in handles):
                    artist._put("label", "")
        if labels is not None:
            shown = handles or [a for a in self._artists if not a._label.startswith("_")]
            for artist, label in zip(shown, labels):
                artist.set_label(label)
        loc = rcParams["legend.loc"] if loc is None else loc
        self._set("legend", "best" if loc == 0 else loc)

    def get_legend_handles_labels(self):
        named = [a for a in self._artists if a._label and not a._label.startswith("_")]
        return named, [a._label for a in named]

    # ------------------------------------------------------------------------------------------------------- axes

    def _set_limits(self, axis, low, high):
        if high is None and low is not None and many(low):
            low, high = low
        self._axis(axis, "limits", tuple(None if v is None else float(v) for v in (low, high)))
        return self.figure._core.limits(self._index, axis)

    def set_xlim(self, left=None, right=None):
        return self._set_limits(0, left, right)

    def set_ylim(self, bottom=None, top=None):
        return self._set_limits(1, bottom, top)

    def get_xlim(self):
        return self.figure._core.limits(self._index, 0)

    def get_ylim(self):
        return self.figure._core.limits(self._index, 1)

    def _invert(self, axis):
        self._axis(axis, "inverted", not self.figure._core.is_inverted(self._index, axis))

    def invert_xaxis(self):
        self._invert(0)

    def invert_yaxis(self):
        self._invert(1)

    def _set_ticks(self, axis, ticks, labels, rotation=None, **rest):
        only("set_ticks", [k for k in rest if k != "ha"])
        if ticks is not None:
            self._axis(axis, "ticks", numbers(ticks))
        if labels is not None:
            self.figure._core.set_tick_labels(self._index, axis, [str(v) for v in labels])
        if rotation is not None:
            self._rotate(axis, rotation)

    def _rotate(self, axis, rotation):
        if axis == 1:
            raise NotImplementedError("vizers does not turn the labels of the y axis")
        self._axis(0, "rotation", {"horizontal": 0.0, "vertical": 90.0}.get(rotation, rotation))

    def set_xticks(self, ticks, labels=None, **rest):
        self._set_ticks(0, ticks, labels, **rest)

    def set_yticks(self, ticks, labels=None, **rest):
        self._set_ticks(1, ticks, labels, **rest)

    def set_xticklabels(self, labels, **rest):
        self._set_ticks(0, None, labels, **rest)

    def set_yticklabels(self, labels, **rest):
        self._set_ticks(1, None, labels, **rest)

    def tick_params(self, axis="both", labelrotation=None, rotation=None, labelbottom=None, labelleft=None, **rest):
        only("tick_params", rest)
        turn = labelrotation if labelrotation is not None else rotation
        if turn is not None:
            self._rotate(1 if axis == "y" else 0, turn)
        for i, shown in enumerate((labelbottom, labelleft)):
            if shown is not None:
                self._axis(i, "hide_labels", not shown)

    def grid(self, visible=None, which="major", axis="both", **rest):
        """Draws or hides the lines behind the marks. Their look is the style's."""
        only("grid", rest)
        for i, name in enumerate("xy"):
            if axis in ("both", name):
                self._axis(i, "grid", visible is None or bool(visible))

    def axis(self, arg=None):
        if arg in ("off", False):
            self._set("hide_axes", True)
        elif arg in ("on", True):
            self._set("hide_axes", False)
        elif arg is not None and not isinstance(arg, str):
            left, right, bottom, top = arg
            self.set_xlim(left, right)
            self.set_ylim(bottom, top)
        elif arg in ("equal", "scaled"):
            self.set_aspect("equal")
        elif arg is not None:
            raise NotImplementedError(f"vizers has no axis({arg!r}) yet")
        return (*self.get_xlim(), *self.get_ylim())

    def set_box_aspect(self, aspect=None):
        """How high the chart is, in widths of it: 1 is a square. `None` fills the room that there is."""
        self._set("box_aspect", None if aspect is None else float(aspect))
        self._box = aspect

    def get_box_aspect(self):
        return getattr(self, "_box", None)

    def set_adjustable(self, adjustable, share=False):
        """What gives way to an aspect: always the box of the chart, and never its limits."""
        if adjustable != "box":
            raise NotImplementedError("vizers keeps the limits of a chart with an aspect: adjustable is 'box'")

    def get_adjustable(self):
        return "box"

    def set_aspect(self, aspect):
        """`"equal"` makes circles round; a number is how long a unit of `y` is, in units of `x`."""
        self._set("aspect", {"equal": 1.0, "auto": None}.get(aspect, aspect))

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
            setter = getattr(self, f"set_{name}", None)
            only("Axes.set", [] if setter else [name])
            setter(*value) if name in ("xlim", "ylim") else setter(value)

    def clear(self):
        self.figure._core.clear_axes(self._index)
        self.__init__(self.figure, self._index)

    cla = clear


# Axes by the name of their projection.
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


class _Canvas:
    """The little of matplotlib's canvas that programs call by themselves."""

    def __init__(self, figure):
        self.figure = self.manager = None
        self.figure, self.manager = figure, self

    def draw(self):
        """Does nothing: a figure is drawn when it is shown or written."""

    draw_idle = draw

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
        return memoryview(self.figure._core.file("raw")).cast("B", (h, w, 4))

    tostring_rgba = buffer_rgba

    def print_figure(self, filename, **how):
        self.figure.savefig(filename, **how)

    def __getattr__(self, name):
        if name.startswith("_"):
            raise AttributeError(name)
        raise NotImplementedError(f"vizers has no canvas.{name}: its window keeps its keys and clicks to itself")


class Figure(*_charts.FIGURE_MIXINS):
    """A page with one or more charts."""

    def __init__(self, figsize=None, dpi=None, style=None, facecolor=None, **rest):
        only("figure", [k for k in rest if k not in _layout._AUTOMATIC])
        self._made = rcParams._core.copy()
        self._core, self._root = _vizers.Figure(self._made, style), self
        self._charts, self._parts = [], []
        self._animation = None  # the last one that was made of it, which its window plays
        if figsize is not None:
            self._core.set("size", tuple(float(v) for v in figsize))
        if dpi is not None:
            self._core.set("dpi", float(dpi))
        if facecolor is not None:
            self.set_facecolor(facecolor)

    number = None  # which `pyplot` gives it

    @staticmethod
    def _kind(projection):
        if projection not in _KINDS:
            raise ValueError(f"no projection {projection!r}: there are {', '.join(map(repr, _KINDS))}")
        return _KINDS[projection]

    def clear(self, keep_observers=False):
        self._core.clear()
        self._charts, self._parts = [], []
        for name in ("_said", "_adjusted", "_current"):
            self.__dict__.pop(name, None)

    clf = clear

    def tight_layout(self, **_):
        """Does nothing: charts always make room for what is written."""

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
        return _Canvas(self)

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
        data = self._core.file(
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
        return self._core.file("png", background="paper")

    def show(self, warn=True):
        """Shows the figure in a notebook or in a window, and waits until that is closed.

        In the window the left button moves a chart or turns one in space, the wheel zooms, the right button draws a box to zoom
        to, and F1 tells the keys. Limits and cameras stay as they were in the end.
        """
        from ._show import show

        show([self])
