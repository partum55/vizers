"""Figures, axes and artists with matplotlib's names. What is drawn, and how, is in Rust."""

import os
import pathlib

from . import _charts, _vizers
from ._artist import BarContainer, Line2D, PathCollection, only, take
from ._data import colors, many, numbers, parse_format, values

_style = "simple"


class _Spine:
    """The frame of a chart, which vizers does not draw: asking for none is always granted."""

    def __init__(self, names):
        self._names = names

    def set_visible(self, visible):
        if visible:
            raise NotImplementedError("vizers draws no frame around a chart")
        if "bottom" in self._names:
            raise NotImplementedError("the line under the chart belongs to the style: take {'axis_line': False}")


class _Spines:
    def __getitem__(self, key):
        names = (
            [key] if isinstance(key, str) else ["left", "right", "top", "bottom"] if key == slice(None) else list(key)
        )
        for name in names:
            if name not in ("left", "right", "top", "bottom"):
                raise KeyError(name)
        return _Spine(names)

    def __getattr__(self, name):
        try:
            return self[name]
        except KeyError:
            raise AttributeError(name) from None


_CORNERS = {
    "upper left": ("left", "top"),
    "upper center": ("center", "top"),
    "upper right": ("right", "top"),
    "center left": ("left", "center"),
    "center": ("center", "center"),
    "center right": ("right", "center"),
    "right": ("right", "center"),
    "lower left": ("left", "bottom"),
    "lower center": ("center", "bottom"),
    "lower right": ("right", "bottom"),
}


class Axes(*_charts.MIXINS):
    """One chart of a figure."""

    def __init__(self, figure, index):
        self.figure, self._index = figure, index
        self.spines = _Spines()
        self._artists = []

    def _set(self, key, value):
        self.figure._core.set_axes(self._index, key, value)

    def _axis(self, axis, key, value):
        self.figure._core.set_axis(self._index, axis, key, value)

    def _add(self, kind, index, given):
        """Wraps the artist that the core just made, and sets what was asked of it."""
        label = given.get("label")
        artist = kind(self, index, "" if label is None else str(label))
        try:
            if label is not None:
                given["label"] = str(label)
            artist._put_all(given)
        except BaseException:
            artist._put("visible", False)  # half an artist is worse than none
            raise
        self._artists.append(artist)
        return artist

    # ----------------------------------------------------------------------------------------------------- charts

    def plot(self, *args, **given):
        """Lines through points: `plot(y)`, `plot(x, y)`, `plot(x, y, "r--o")`, and several of these in a row."""
        given = take("plot", given, Line2D._keys)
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
            look = take("plot", parse_format(text), Line2D._keys) | given
            for i, column in enumerate(columns):
                one = x[:, i] if getattr(x, "ndim", 1) == 2 else x
                one = one if isinstance(one, list) else numbers(one)
                column = column if isinstance(column, list) else numbers(column)
                index = self.figure._core.line(self._index, one, column, "color" in look)
                lines.append(self._add(Line2D, index, dict(look)))
        return lines

    def scatter(self, x, y, s=None, c=None, marker=None, **given):
        """Points. `s` is their area in points squared, one for all or one for each."""
        given = {"color": c, "marker": marker} | given
        look = take("scatter", given, PathCollection._keys)
        if look.get("edge") == "face":
            del look["edge"]
        if s is not None:
            look["sizes"] = numbers(s) ** 0.5
        own = "color" in look and colors(look["color"])[1] is None
        return self._add(PathCollection, self.figure._core.scatter(self._index, _flat(x), _flat(y), own), look)

    def bar(self, x, height, width=None, bottom=None, *, align="center", **given):
        """Upright bars. `width` is the style's own unless given."""
        look = take("bar", given, BarContainer._keys)
        if align not in ("center", "edge"):
            raise ValueError("align is 'center' or 'edge'")
        x = [x] if isinstance(x, str) else _flat(x)
        height = numbers(height)
        if len(height) == 1 and len(x) > 1:
            height = height.repeat(len(x))
        if width is not None:
            look["widths"] = numbers(width)
        if bottom is not None:
            look["bottom"] = numbers(bottom)
        look["from_edge"] = align == "edge"
        own = "color" in look and colors(look["color"])[1] is None
        return self._add(BarContainer, self.figure._core.bars(self._index, x, height, own), look)

    def hist(self, x, bins=None, range=None, density=False, **given):
        """Counts of values in bins, as bars. Returns the counts, the edges of the bins and the bars."""
        look = take("hist", given, BarContainer._keys)
        bins = 10 if bins is None else bins
        if isinstance(bins, str):
            raise NotImplementedError("vizers takes a number of bins or their edges, not the name of a rule")
        bins = numbers(bins) if many(bins) else int(bins)
        data = values(x)
        if isinstance(data, list) or data.ndim > 1:
            raise NotImplementedError("hist takes one row of numbers: call it once for each data set")
        counts, edges = _vizers.histogram(data, bins, range, density)
        index = self.figure._core.histogram(self._index, counts, edges, "color" in look)
        return numbers(counts), numbers(edges), self._add(BarContainer, index, look)

    # ------------------------------------------------------------------------------------------------------ words

    def set_title(self, label, loc="left", **rest):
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
            for artist in self._artists:
                if all(artist is not h for h in handles):
                    artist._put("label", "")
        if labels is not None:
            shown = handles or [a for a in self._artists if not a._label.startswith("_")]
            for artist, label in zip(shown, labels):
                artist.set_label(label)
        if loc in (None, "best", 0):
            self._set("legend", None)
        elif loc in _CORNERS:
            self._set("legend", _CORNERS[loc])
        else:
            raise ValueError(f"vizers has no place {loc!r} for a legend: take one of {', '.join(_CORNERS)}")

    def get_legend_handles_labels(self):
        named = [a for a in self._artists if a._label and not a._label.startswith("_")]
        return named, [a._label for a in named]

    # ------------------------------------------------------------------------------------------------------- axes

    def _set_limits(self, axis, low, high):
        if high is None and low is not None and many(low):
            low, high = low
        old = self._limits[axis] if hasattr(self, "_limits") else (None, None)
        new = tuple(o if v is None else float(v) for o, v in zip(old, (low, high)))
        self._limits = {**getattr(self, "_limits", {i: (None, None) for i in range(3)}), axis: new}
        self._axis(axis, "limits", new)
        return self.figure._core.limits(self._index, axis)

    def set_xlim(self, left=None, right=None):
        return self._set_limits(0, left, right)

    def set_ylim(self, bottom=None, top=None):
        return self._set_limits(1, bottom, top)

    def get_xlim(self):
        return self.figure._core.limits(self._index, 0)

    def get_ylim(self):
        return self.figure._core.limits(self._index, 1)

    def invert_xaxis(self):
        self.set_xlim(*reversed(self.get_xlim()))

    def invert_yaxis(self):
        self.set_ylim(*reversed(self.get_ylim()))

    def _set_ticks(self, axis, ticks, labels, rotation=None, **rest):
        only("set_ticks", [k for k in rest if k != "ha"])
        if ticks is not None:
            ticks = numbers(ticks)
            self._ticks = {**getattr(self, "_ticks", {}), axis: ticks}
            self._axis(axis, "ticks", ticks)
        if labels is not None:
            at = getattr(self, "_ticks", {}).get(axis)
            if at is None:
                raise ValueError("set the ticks before their labels")
            self._axis(axis, "names", (at, [str(v) for v in labels]))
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

    def set_aspect(self, aspect):
        """`"equal"` makes circles round; a number is how long a unit of `y` is, in units of `x`."""
        self._set("aspect", {"equal": 1.0, "auto": None}.get(aspect, aspect))

    def set_axis_off(self):
        self.axis("off")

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


def _flat(data):
    data = values(data)
    return data if isinstance(data, list) else data.reshape(-1)


class AxesGrid:
    """The charts of `subplots`, indexed like the array that matplotlib gives."""

    def __init__(self, rows):
        self._rows = rows
        self.shape = (len(rows), len(rows[0]))
        self.ndim, self.size = 2, len(rows) * len(rows[0])

    @property
    def flat(self):
        return iter(self.ravel())

    def ravel(self):
        return AxesRow([ax for row in self._rows for ax in row])

    flatten = ravel

    def tolist(self):
        return [list(row) for row in self._rows]

    def __len__(self):
        return len(self._rows)

    def __iter__(self):
        return (AxesRow(row) for row in self._rows)

    def __getitem__(self, key):
        if not isinstance(key, tuple):
            return AxesGrid(self._rows[key]) if isinstance(key, slice) else AxesRow(self._rows[key])
        row, column = key
        if isinstance(row, slice):
            rows = [r[column] for r in self._rows[row]]
            return AxesGrid(rows) if isinstance(column, slice) else AxesRow(rows)
        return AxesRow(self._rows[row][column]) if isinstance(column, slice) else self._rows[row][column]


class AxesRow(tuple):
    """One row or column of them."""

    shape = property(lambda self: (len(self),))
    size = property(len)
    ndim = 1
    flat = property(iter)

    def ravel(self):
        return self

    flatten = ravel

    def tolist(self):
        return list(self)

    def __getitem__(self, key):
        found = tuple.__getitem__(self, key)
        return AxesRow(found) if isinstance(key, slice) else found


# Arguments of `savefig` that have nothing to change.
_IDLE = ("bbox_inches", "pad_inches", "bbox_extra_artists", "edgecolor", "orientation", "papertype", "backend")


def _background(transparent, facecolor):
    """What is behind the charts of a file: a colour, `"paper"` for that of the style, or nothing."""
    if transparent:
        return None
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


class Figure(*_charts.FIGURE_MIXINS):
    """A page with one or more charts."""

    def __init__(self, figsize=None, dpi=None, style=None):
        self._core = _vizers.Figure()
        self.axes = []
        self._core.set("style", _style if style is None else style)
        if figsize is not None:
            self._core.set("size", tuple(float(v) for v in figsize))
        if dpi is not None:
            self._core.set("dpi", float(dpi))

    # ------------------------------------------------------------------------------------------------------ parts

    def _add(self, grid, at, span, projection=None):
        if projection not in _KINDS:
            raise ValueError(f"no projection {projection!r}: there are {', '.join(map(repr, _KINDS))}")
        axes = _KINDS[projection](self, self._core.add_axes(grid, at, span))
        self.axes.append(axes)
        return axes

    def add_subplot(self, *args, projection=None, **rest):
        """`add_subplot(2, 3, 1)`, `add_subplot(231)` or `add_subplot(2, 3, (1, 2))` for a chart over two cells. With
        `projection="3d"` it is a chart in space."""
        only("add_subplot", rest)
        if not args:
            args = (1, 1, 1)
        if len(args) == 1:
            args = tuple(int(d) for d in str(args[0]))
        if len(args) != 3:
            raise ValueError("a place is rows, columns and a number, such as (2, 3, 1) or 231")
        rows, columns, place = args
        first, last = place if isinstance(place, tuple) else (place, place)
        if not 1 <= first <= last <= rows * columns:
            raise ValueError(f"a grid of {rows} by {columns} has places 1 to {rows * columns}")
        (top, left), (bottom, right) = divmod(first - 1, columns), divmod(last - 1, columns)
        left, right = min(left, right), max(left, right)
        return self._add([rows, columns], [top, left], [bottom - top + 1, right - left + 1], projection)

    def subplots(self, nrows=1, ncols=1, *, sharex=False, sharey=False, squeeze=True, subplot_kw=None):
        if nrows < 1 or ncols < 1:
            raise ValueError("a grid has at least one row and one column")
        kind = dict(subplot_kw or {})
        projection = kind.pop("projection", None)
        only("subplot_kw", kind)
        rows = [[self._add([nrows, ncols], [r, c], [1, 1], projection) for c in range(ncols)] for r in range(nrows)]
        for r in range(nrows):
            for c in range(ncols):
                for axis, share in enumerate((sharex, sharey)):
                    share = {True: "all", False: "none"}.get(share, share)
                    if share not in ("all", "none", "row", "col"):
                        raise ValueError("sharex and sharey are True, False, 'all', 'none', 'row' or 'col'")
                    if share == "none":
                        continue
                    of = rows[0][0] if share == "all" else rows[r][0] if share == "row" else rows[0][c]
                    self._core.share(rows[r][c]._index, of._index, axis)
                    # Numbers once for each column or row that they hold for.
                    inner = r < nrows - 1 if axis == 0 else c > 0
                    if inner and share in ("all", ("col", "row")[axis]):
                        rows[r][c]._axis(axis, "hide_labels", True)
        if not squeeze:
            return AxesGrid(rows)
        if nrows == ncols == 1:
            return rows[0][0]
        if nrows == 1 or ncols == 1:
            return AxesRow([ax for row in rows for ax in row])
        return AxesGrid(rows)

    def suptitle(self, t, **rest):
        only("suptitle", rest)
        self._core.set("title", str(t))

    def clear(self):
        self._core.clear()
        self.axes = []

    clf = clear

    def tight_layout(self, **_):
        """Does nothing: charts always make room for what is written."""

    def subplots_adjust(self, **_):
        """Does nothing: charts always make room for what is written."""

    # -------------------------------------------------------------------------------------------------------- look

    def set_style(self, style):
        """Another style for the whole figure: a name, or a dict such as `{"base": "dark", "bar_width": 0.8}`."""
        self._core.set("style", style)

    def set_size_inches(self, w, h=None):
        self._core.set("size", tuple(float(v) for v in (w if h is None else (w, h))))

    def get_size_inches(self):
        return self._core.size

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
        kind = (format or suffix.lstrip(".") or "png").lower()
        data = self._core.file(
            kind,
            None if dpi in (None, "figure") else float(dpi),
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

    def show(self):
        """Shows the figure in a notebook, or in the computer's own viewer of pictures."""
        from ._show import show

        show(self)
