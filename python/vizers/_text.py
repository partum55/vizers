"""What is written in a chart and on a figure: titles, names of axes, legends, text and annotations."""

from ._artist import Artist, take

# What can be asked of letters, by the names of the core.
FONT = {
    "fontsize": "font_size",
    "size": "font_size",
    "fontweight": "weight",
    "weight": "weight",
    "fontstyle": "slant",
    "style": "slant",
    "family": "family",
    "fontfamily": "family",
    "fontname": "family",
    "color": "color",
    "alpha": "alpha",
}


class _Fonts:
    """The setters that all words have."""

    def set_text(self, text):
        self._put("words", str(text))

    def set_color(self, color):
        self.set(color=color)

    def set_alpha(self, alpha):
        self.set(alpha=1.0 if alpha is None else alpha)

    def set_fontsize(self, size):
        self.set(fontsize=size)

    set_size = set_fontsize

    def set_fontweight(self, weight):
        self.set(fontweight=weight)

    set_weight = set_fontweight

    def set_fontstyle(self, style):
        self.set(fontstyle=style)

    set_style = set_fontstyle

    def set_rotation(self, rotation):
        self.set(rotation=rotation)


class Text(_Fonts, Artist):
    """Words at a place of a chart."""

    _keys = {
        **Artist._keys,
        **FONT,
        "text": "words",
        "position": "place",
        "ha": "across",
        "horizontalalignment": "across",
        "va": "up",
        "verticalalignment": "up",
        "ma": "lines",
        "multialignment": "lines",
        "rotation": "turn",
        "rotation_mode": "turn_mode",
        "bbox": "panel",
        "arrowprops": "arrow",
    }

    def __init__(self, axes, index, label):
        super().__init__(axes, index, label)
        self._text, self._at = "", (0.0, 0.0)

    def _put_all(self, given):
        for key, value in given.items():
            self._put(key, value)

    def set_text(self, text):
        super().set_text(text)
        self._text = str(text)

    def get_text(self):
        return self._text

    def set_position(self, xy):
        self._put("place", tuple(float(v) for v in xy))
        self._at = tuple(xy)

    def get_position(self):
        return self._at

    def set_x(self, x):
        self.set_position((x, self._at[1]))

    def set_y(self, y):
        self.set_position((self._at[0], y))

    def set_ha(self, align):
        self.set(ha=align)

    set_horizontalalignment = set_ha

    def set_va(self, align):
        self.set(va=align)

    set_verticalalignment = set_va

    def set_bbox(self, bbox):
        self.set(bbox=bbox)


class FigureText(Text):
    """Words on the figure itself."""

    def __init__(self, figure, index):
        self.figure, self._index, self._label = figure, index, ""

    def _put(self, key, value):
        self.figure._core.set_figure_text(self._index, key, value)


class Words(_Fonts):
    """Words that a chart or a figure has one of: a title, or the name of an axis."""

    _keys = FONT | {"text": "words", "rotation": "turn"}

    def __init__(self, figure, which, index=0):
        self._figure, self._which, self._index = figure, which, index

    def _put(self, key, value):
        self._figure._core.set_words(self._which, self._index, key, value)

    def set(self, **given):
        for key, value in take(self._which, given, self._keys).items():
            self._put(key, value)

    def get_text(self):
        return self._figure._core.words(self._which, self._index)


_LEGEND = {
    "title": "title",
    "title_fontsize": "title_font_size",
    "ncols": "columns",
    "ncol": "columns",
    "reverse": "reversed",
    "bbox_to_anchor": "anchor",
    "frameon": "framed",
    "facecolor": "fill",
    "edgecolor": "edge",
    "framealpha": "opacity",
    "fontsize": "font_size",
    "labelcolor": "color",
    "labelspacing": "rows",
    "columnspacing": "column_gap",
    "handlelength": "sample",
    "handletextpad": "beside",
    "borderpad": "around",
}


# What is so by itself: to ask for it is no mistake.
_USUAL = {"shadow": False, "numpoints": 1, "scatterpoints": 1, "markerscale": 1, "mode": None, "draggable": False}


class Legend:
    """The names of the series."""

    def __init__(self, figure, which, index):
        self._title = Words(figure, which, index)

    def get_title(self):
        return self._title

    def set_title(self, title, prop=None):
        self._title.set_text(title)
        self._title.set(**(prop or {}))


def _set_legend(figure, index, artists, args, given):
    """`legend()`, `legend(labels)`, `legend(handles)` and `legend(handles, labels)`, of a chart or of a figure."""
    handles, labels = given.pop("handles", None), given.pop("labels", None)
    args = [list(a) for a in args]
    if len(args) > 2:
        raise TypeError("a legend takes handles and labels")
    if len(args) == 2:
        handles, labels = args
    elif args and all(isinstance(a, str) for a in args[0]):
        labels = args[0]
    elif args:
        handles = args[0]
    if handles is None and labels is not None:
        handles = [a for a in artists if not a._label.startswith("_")]
    if handles is not None:
        handles = list(handles)
        names = [h.get_label() for h in handles] if labels is None else [str(v) for v in labels]
        named = [(h, n) for h, n in zip(handles, names) if n and (labels is not None or not n.startswith("_"))]
        handles = [(n, h.figure._core, h.axes._index, h._index) for h, n in named]
    loc = given.pop("loc", None)
    prop = given.pop("prop", None) or {}
    given.pop("fancybox", None)  # the corners of its frame are the style's
    given = {k: v for k, v in given.items() if k not in _USUAL or v != _USUAL[k]}
    options = take("legend", given, _LEGEND) | take("prop", prop, FONT)
    if "anchor" in options:
        options["anchor"] = [float(v) for v in options["anchor"]]
        loc = "upper left" if loc in (None, "best", 0) else loc
    figure._core.set_legend(index, "best" if loc in (None, 0) else loc, options, handles)
    return Legend(figure, "figure_legend" if index is None else "legend", index or 0)


# What `transform=` and `xycoords=` take: what the two numbers of a place mean.
DATA, AXES, FIGURE = ("data", "data"), ("axes fraction", "axes fraction"), ("figure fraction", "figure fraction")


def _ground(coordinates):
    if isinstance(coordinates, str):
        return (coordinates, coordinates)
    if isinstance(coordinates, tuple) and len(coordinates) == 2 and all(isinstance(c, str) for c in coordinates):
        return coordinates
    raise NotImplementedError("a place is counted in 'data', 'axes fraction', 'offset points' and the like")


class Writing:
    """The methods of `Axes` that write something."""

    transData, transAxes = DATA, AXES

    def get_xaxis_transform(self):
        """`x` in the data, and `y` in parts of the chart."""
        return ("data", "axes fraction")

    def get_yaxis_transform(self):
        """`y` in the data, and `x` in parts of the chart."""
        return ("axes fraction", "data")

    def _name(self, which, words, given, fontdict=None):
        name = Words(self.figure, which, self._index)
        name.set_text(words)
        name.set(**{**(fontdict or {}), **given})
        return name

    def set_title(self, label, fontdict=None, loc="left", pad=None, **given):
        """The title, above the chart at its left."""
        name = self._name("title", label, given, fontdict)
        name._put("align", loc)
        name._put("gap", None if pad is None else float(pad))
        return name

    def get_title(self):
        return Words(self.figure, "title", self._index).get_text()

    def set_xlabel(self, xlabel, fontdict=None, labelpad=None, *, loc="center", **given):
        name = self._name("xlabel", xlabel, given, fontdict)
        name._put("align", loc)
        name._put("gap", 4.0 if labelpad is None else float(labelpad))
        return name

    def set_ylabel(self, ylabel, fontdict=None, labelpad=None, *, loc="center", **given):
        name = self._name("ylabel", ylabel, given, fontdict)
        name._put("align", loc)
        name._put("gap", 4.0 if labelpad is None else float(labelpad))
        return name

    def get_xlabel(self):
        return Words(self.figure, "xlabel", self._index).get_text()

    def get_ylabel(self):
        return Words(self.figure, "ylabel", self._index).get_text()

    def text(self, x, y, s, fontdict=None, *, transform=None, **given):
        """Words at a point of the data, or with `transform=ax.transAxes` at a place of the chart."""
        look = take("text", {**(fontdict or {}), **given}, Text._keys)
        place = (x, y, 0.0, *_ground(DATA if transform is None else transform))
        text = self._add(Text, self.figure._core.text(self._index, str(s), place), look)
        text._text, text._at = str(s), (x, y)
        return text

    def annotate(
        self,
        text,
        xy,
        xytext=None,
        xycoords="data",
        textcoords=None,
        arrowprops=None,
        annotation_clip=None,
        **given,
    ):
        """Words about a point. Without `xytext` they stand beside it, where nothing is in the way."""
        if annotation_clip is False:
            raise NotImplementedError("vizers leaves out what is about a point beyond the limits")
        look = take("annotate", given, Text._keys)
        ground = _ground(xycoords)
        at = None
        if xytext is not None:
            at = (*xytext, 0.0, *(ground if textcoords is None else _ground(textcoords)))
        elif {"across", "up"} & look.keys() and arrowprops is None:
            at = (*xy, 0.0, *ground)  # asked to stand on the point itself
        if arrowprops is not None:
            look["arrow"] = dict(arrowprops)
        index = self.figure._core.text(self._index, str(text), (*xy, 0.0, *ground), at, True)
        note = self._add(Text, index, look)
        note._text, note._at = str(text), xy if xytext is None else xytext
        return note

    def legend(self, *args, **given):
        """Names the series above the chart, or inside it at `loc`. With `bbox_to_anchor` it can stand beside the chart, which
        then makes room for it."""
        return _set_legend(self.figure, self._index, self._artists, args, given)

    def get_legend_handles_labels(self):
        named = [a for a in self._artists if a._label and not a._label.startswith("_")]
        return named, [a._label for a in named]


class FigureWriting:
    """The methods of `Figure` that write something."""

    transFigure = FIGURE

    def suptitle(self, t, *, ha="left", **given):
        """The title over all charts."""
        name = Words(self, "suptitle")
        name.set_text(t)
        name.set(**given)
        name._put("align", ha)
        return name

    def text(self, x, y, s, fontdict=None, **given):
        """Words on the figure, at parts of its width and its height."""
        text = FigureText(self, self._core.figure_text(float(x), float(y), str(s)))
        text._text, text._at = str(s), (x, y)
        text.set(**{**(fontdict or {}), **given})
        return text

    def legend(self, *args, **given):
        """One legend for all charts: above them, or beside them with `loc="center right"`."""
        artists = [a for ax in self.axes for a in ax._artists]
        return _set_legend(self, None, artists, args, given)


MIXINS = [Writing]
FIGURE_MIXINS = [FigureWriting]
PYPLOT = ["annotate", "text"]
