"""What is written in a chart and on a figure: titles, names of axes, legends, text and annotations."""

import copy
from types import SimpleNamespace

from . import _vizers
from ._artist import Artist, Line2D, _setter, take
from ._settings import rcParams
from ._state import PLACING, Moved
from .transforms import Bbox, BboxBase, Transform, TransformedBbox, as_transform

# What can be asked of letters, by the names of the core.
FONT = {
    "fontsize": "font_size",
    "size": "font_size",
    "fontweight": "weight",
    "weight": "weight",
    "fontstyle": "slant",
    "style": "slant",
    "slant": "slant",
    "fontvariant": "variant",
    "variant": "variant",
    "math_fontfamily": "formulas",
    "font_file": "font_file",
    "family": "family",
    "fontfamily": "family",
    "fontname": "family",
    "color": "color",
    "alpha": "alpha",
    "path_effects": "effects",
}


# What letters are like unless told otherwise, as matplotlib's getters say it.
_PLAIN = {
    "fontweight": lambda: rcParams["font.weight"],
    "fontstyle": lambda: rcParams["font.style"],
    "fontvariant": lambda: rcParams["font.variant"],
    "fontfamily": lambda: names_of(rcParams["font.family"]),
    "math_fontfamily": lambda: rcParams["mathtext.fontset"],
    "alpha": None,
    "rotation": 0.0,
    "rotation_mode": "default",
    "ha": "left",
    "va": "baseline",
}
_ONE_NAME = {
    "size": "fontsize",
    "weight": "fontweight",
    "style": "fontstyle",
    "slant": "fontstyle",
    "variant": "fontvariant",
    "family": "fontfamily",
    "fontname": "fontfamily",
    "name": "fontfamily",
    "c": "color",
    "horizontalalignment": "ha",
    "verticalalignment": "va",
    "multialignment": "ma",
}


def names_of(family):
    return [family] if isinstance(family, str) else list(family)


def letters_of(font):
    """What `FontProperties`, a dict, a pattern such as "serif:bold", or the path of a font say of letters."""
    from .font_manager import FontProperties

    return FontProperties._from_any(font)._asked()


def _one_name(given):
    """One name for each thing, with what `fontproperties` says where nothing else does."""
    given = dict(given)
    for name in ("fontproperties", "font_properties", "font"):
        font = given.pop(name, None)
        if font is not None:
            given = letters_of(font) | {_ONE_NAME.get(k, k): v for k, v in given.items()}
    stretch = given.pop("fontstretch", given.pop("stretch", None))
    if stretch not in (None, "normal", 500):
        raise NotImplementedError("vizers takes wide and narrow fonts by their own names, and not by a stretch")
    return {_ONE_NAME.get(k, k): v for k, v in given.items()}


class _Fonts:
    """The setters and getters that all words have."""

    _asked = {}

    def __init_subclass__(cls):
        super().__init_subclass__()
        names = (
            [n for n in (*_PLAIN, "color", "fontsize", "ma") if n in _one_name(cls._keys)]
            if hasattr(cls, "_keys")
            else []
        )
        for name in [*names, *(short for short, name in _ONE_NAME.items() if name in names)]:
            setattr(cls, f"set_{name}", _setter(_ONE_NAME.get(name, name)))
            if name not in ("ma", "multialignment", "fontname", "name"):
                setattr(cls, f"get_{name}", _getter(_ONE_NAME.get(name, name)))

    def set(self, **given):
        given = _one_name(given)
        super().set(**given)
        self._asked = self._asked | given

    update = lambda self, props: self.set(**props)

    def _usual(self, name):
        """What the style has where nothing else was asked for."""
        if name in _PLAIN:
            usual = _PLAIN[name]
            return usual() if callable(usual) else usual
        color, size = self._core_of()._core.letters(getattr(self, "_which", ""))
        return {"color": color, "fontsize": size}.get(name)

    def set_text(self, text):
        self._put("words", str(text))

    def set_fontproperties(self, fp):
        """`FontProperties`, a dict such as `{"size": 12, "weight": "bold"}`, a name such as "serif", or the path of a font."""
        self.set(fontproperties=fp)

    set_font = set_font_properties = set_fontproperties

    def get_fontproperties(self):
        from .font_manager import FontProperties

        family = self.get_fontfamily()
        return FontProperties(
            names_of(family),
            self.get_fontstyle(),
            self.get_fontvariant(),
            self.get_fontweight(),
            None,
            self.get_fontsize(),
            self._asked.get("font_file"),
        )

    get_font = get_font_properties = get_fontproperties

    def get_fontname(self):
        """The name of the font that its words really have."""
        return self.get_fontproperties().get_name()

    get_name = get_fontname


def _getter(name):
    def getter(self):
        return self._asked.get(name, self._usual(name))

    getter.__name__ = f"get_{name}"
    return getter


class _Around:
    """The frame of words, or their arrow: shapes that go where the words do."""

    def __init__(self, text, which, effects):
        self._text, self._which, self._effects = text, which, effects

    def set(self, **given):
        """Changes its look by the names that `bbox` and `arrowprops` have."""
        effects = given.pop("path_effects", None)
        if given:
            look = dict(self._text._asked.get(self._which) or {}) | given
            self._text.set(**{self._which: look})
        if effects is not None:
            self.set_path_effects(effects)

    update = lambda self, props: self.set(**props)

    def set_path_effects(self, path_effects):
        self._text._put(self._effects, list(path_effects or ()))

    def __getattr__(self, name):
        if name.startswith("set_"):
            return lambda value: self.set(**{name[4:]: value})
        if name.startswith("get_") and name[4:] in (asked := self._text._asked.get(self._which) or {}):
            return lambda: asked[name[4:]]
        raise AttributeError(f"the {self._which} of words has no {name!r}")


class Text(_Fonts, Artist):
    """Words at a place of a chart."""

    @property
    def arrow_patch(self):
        """The arrow, if it has one."""
        return _Around(self, "arrowprops", "arrow_effects") if self._asked.get("arrowprops") is not None else None

    def get_bbox_patch(self):
        """The frame, if it has one."""
        return _Around(self, "bbox", "panel_effects") if self._asked.get("bbox") is not None else None

    def set_bbox(self, rectprops):
        self.set(bbox=rectprops)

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
        "transform_rotates_text": "turn_in_data",
        "bbox": "panel",
        "arrowprops": "arrow",
    }

    _text, _at, _about = "", (0.0, 0.0), None

    @property
    def xy(self):
        """What a note is about."""
        return self._about

    @xy.setter
    def xy(self, xy):
        self._put("about", self.axes._point(*xy))
        self._about = tuple(xy)

    def _core_of(self):
        return self.figure

    def _put_all(self, given):
        for key, value in given.items():
            self._put(key, value)

    def set_text(self, text):
        super().set_text(text)
        self._text = str(text)

    def get_text(self):
        return self._text

    def set_position(self, xy):
        self._put("place", self.axes._point(*xy))
        self._at = tuple(xy)

    def get_position(self):
        return self._at

    def set_x(self, x):
        self.set_position((x, self._at[1]))

    def set_y(self, y):
        self.set_position((self._at[0], y))

    def set_backgroundcolor(self, color):
        self.set(bbox={"facecolor": color, "edgecolor": "none"})


class FigureText(Text):
    """Words on the figure itself."""

    axes = None

    def __init__(self, figure, index):
        self.figure, self._index, self._label = figure, index, ""

    def set_position(self, xy):
        self._put("place", tuple(float(v) for v in xy))
        self._at = tuple(xy)

    def _put(self, key, value):
        if key in PLACING:
            value = self._placed(key, value)
        self.figure._core.set_figure_text(self._index, key, value)

    def get_transform(self):
        return self._transform or self.figure.transFigure

    def get_window_extent(self, renderer=None):
        return self._box(self.figure._core.box_of_text(self._index))


class Words(_Fonts):
    """Words that a chart or a figure has one of: a title, or the name of an axis."""

    _keys = FONT | {"text": "words", "rotation": "turn"}

    def __init__(self, figure, which, index=None):
        self._figure, self._which, self._index = figure, which, index

    def _core_of(self):
        return self._figure

    def _put(self, key, value):
        self._figure._core.set_words(self._which, self._index, key, value)

    def set(self, **given):
        given = _one_name(given)
        for key, value in take(self._which, given, self._keys).items():
            self._put(key, value)
        self._asked = self._asked | given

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
    "path_effects": "effects",  # of its frame: see `legendPatch`
}


# What is so by itself: to ask for it is no mistake.
_USUAL = {"shadow": False, "numpoints": 1, "scatterpoints": 1, "markerscale": 1, "mode": None, "draggable": False}


class _Frame:
    """What is behind the names of a legend."""

    def __init__(self, legend):
        self._legend = legend

    def set_facecolor(self, color):
        self._legend._again(facecolor=color, frameon=True)

    set_fc = set_facecolor

    def set_edgecolor(self, color):
        self._legend._again(edgecolor=color, frameon=True)

    set_ec = set_edgecolor

    def set_alpha(self, alpha):
        self._legend._again(framealpha=alpha)


class Legend:
    """The names of the series."""

    def __init__(self, which, *asked):
        self._which, self._asked = which, asked

    def _again(self, **given):
        """The same legend, with some things changed."""
        figure, index, artists, args, before = self._asked
        self._asked = _set_legend(figure, index, artists, args, before | given)._asked

    def get_title(self):
        figure, index, *_ = self._asked
        return Words(figure, self._which, figure._panel if index is None else index)

    def set_title(self, title, prop=None):
        self.get_title().set_text(title)
        self.get_title().set(**(prop or {}))

    def set_loc(self, loc=None):
        self._again(loc=loc)

    def set_ncols(self, ncols):
        self._again(ncols=ncols)

    def set_bbox_to_anchor(self, bbox, transform=None):
        if transform is not None:
            raise NotImplementedError("the place of a legend is in parts of the chart")
        self._again(bbox_to_anchor=bbox)

    def set_frame_on(self, b):
        self._again(frameon=bool(b))

    draw_frame = set_frame_on

    def get_frame_on(self):
        return bool(self._asked[4].get("frameon", True))

    def get_frame(self):
        return _Frame(self)

    legendPatch = property(get_frame)


def _sample(artist):
    """The figure, the axes and the number of an artist. One that is in no chart gets a figure of its own, which nobody sees."""
    if artist.axes is not None:
        return artist.figure._core, artist.axes._index, artist._index
    if getattr(artist, "_made", None) is None:
        raise ValueError("this was taken out of its chart for good: make another one")
    core = _vizers.Figure()
    core.add_at((0, 0, 1, 1))
    twin = copy.copy(artist)
    twin.figure = SimpleNamespace(_core=core)
    twin.axes, twin._index = SimpleNamespace(figure=twin.figure, _index=0), 0
    if isinstance(artist, Line2D):
        core.line(0, *artist._made)
    else:
        core.patch(0, artist._made)
    twin._put_all(dict(artist._waiting))
    return core, 0, 0


def _set_legend(figure, index, artists, args, given):
    """`legend()`, `legend(labels)`, `legend(handles)` and `legend(handles, labels)`, of a chart or of a figure."""
    asked = (figure, index, artists, args, dict(given))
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
        handles = [(n, *_sample(h)) for h, n in named]
    loc = given.pop("loc", None)
    if loc is None and "bbox_to_anchor" not in given and index is not None:
        loc = rcParams["legend.loc"]
    if isinstance(loc, str):
        loc = loc.removeprefix("outside ")  # a legend of the figure always has room of its own
    given.pop("bbox_transform", None) if given.get("bbox_to_anchor") is None else None
    prop = given.pop("prop", None) or {}
    given.pop("fancybox", None)  # the corners of its frame are the style's
    given = {k: v for k, v in given.items() if k not in _USUAL or v != _USUAL[k]}
    prop = _one_name(prop if isinstance(prop, dict) else {"font": prop})
    options = take("legend", given, _LEGEND) | take("prop", prop, FONT)
    if "anchor" in options:
        options["anchor"] = [float(v) for v in options["anchor"]]
        loc = "upper left" if loc in (None, "best", 0) else loc
    figure._core.set_legend(index, "best" if loc in (None, 0) else loc, options, handles, figure._panel)
    return Legend("figure_legend" if index is None else "legend", *asked)


def _ground(coordinates, axes=None):
    """What the two numbers of a place mean, one by one: names, or transforms of the core."""
    if isinstance(coordinates, tuple) and len(coordinates) == 2:
        return tuple(_ground(c, axes)[i] for i, c in enumerate(coordinates))
    if isinstance(coordinates, str):
        return coordinates, coordinates
    if isinstance(coordinates, Moved):  # parts of the box around another artist
        if coordinates.axes is None:
            raise ValueError("that artist is in no chart yet")
        way = _vizers.Transform.artist(coordinates.axes._index, coordinates._index)
    elif isinstance(coordinates, BboxBase):
        way = coordinates._node
    elif isinstance(coordinates, Transform) or hasattr(coordinates, "_as_mpl_transform"):
        way = as_transform(coordinates, axes)._core
    elif callable(coordinates):  # a function that is given what draws, and says one of these
        return _ground(coordinates(None), axes)
    else:
        raise TypeError(
            "a place is counted in 'data', 'axes fraction', 'offset points' and the like, or by a transform"
        )
    return way, way


class Writing:
    """The methods of `Axes` that write something."""

    @property
    def texts(self):
        return [a for a in self._artists if isinstance(a, Text)]

    def _name(self, which, words, given, fontdict=None):
        name = Words(self.figure, which, self._index)
        name.set_text(words)
        name.set(**_one_name(fontdict or {}) | _one_name(given))
        return name

    def set_title(self, label, fontdict=None, loc=None, pad=None, **given):
        """The title, above the chart: at its left, unless `loc` or the style says another side."""
        name = self._name("title", label, given, fontdict)
        name._put("align", loc)
        name._put("gap", None if pad is None else float(pad))
        return name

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

    def text(self, x, y, s, fontdict=None, *, transform=None, **given):
        """Words at a point of the data, or with `transform=ax.transAxes` at a place of the chart."""
        if transform is not None:
            given["transform"] = transform
        return self._text_at((*self._point(x, y), 0.0, "data", "data"), s, _one_name(fontdict or {}) | _one_name(given))

    def _text_at(self, place, s, given):
        given = _one_name(given)
        look = take("text", given, Text._keys)
        text = self._add(Text, self.figure._core.text(self._index, str(s), place), look)
        text._text, text._at, text._asked = str(s), place[:2], given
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
        given = _one_name(given)
        look = take("annotate", given, Text._keys)
        if annotation_clip is not None:
            look["only_inside"] = bool(annotation_clip)
        ground = _ground(xycoords, self)
        at = None
        if xytext is not None:
            at = (*self._point(*xytext), 0.0, *(ground if textcoords is None else _ground(textcoords, self)))
        elif {"across", "up"} & look.keys() and arrowprops is None:
            at = (*self._point(*xy), 0.0, *ground)  # asked to stand on the point itself
        if arrowprops is not None:
            look["arrow"] = dict(arrowprops)
        index = self.figure._core.text(self._index, str(text), (*self._point(*xy), 0.0, *ground), at, True)
        note = self._add(Text, index, look)
        note._text, note._at, note._asked = str(text), xy if xytext is None else xytext, given
        if arrowprops is not None:
            note._asked = given | {"arrowprops": dict(arrowprops)}
        note._about = tuple(xy)
        return note

    def legend(self, *args, **given):
        """Names the series above the chart, or inside it at `loc`. With `bbox_to_anchor` it can stand beside the chart, which
        then makes room for it."""
        self._legend = _set_legend(self.figure, self._index, self._artists, args, given)
        return self._legend

    def get_legend_handles_labels(self):
        named = [a for a in self._artists if a._label and not a._label.startswith("_")]
        return named, [a._label for a in named]


class FigureWriting:
    """The methods of `Figure` that write something."""

    @property
    def transFigure(self):
        """Parts of the whole figure: 0 is its left or lower edge, and 1 the other."""
        return Transform._of(_vizers.Transform.figure(), self._root)

    @property
    def transSubfigure(self):
        """Parts of this part of the figure."""
        return Transform._of(_vizers.Transform.figure(self._panel), self._root)

    @property
    def dpi_scale_trans(self):
        """Inches from the left lower corner of the page."""
        return Transform._of(_vizers.Transform.inches(), self._root)

    @property
    def bbox(self):
        """Where it is, in pixels from the left lower corner of the page."""
        return TransformedBbox(Bbox.unit(), self.transSubfigure)

    @property
    def bbox_inches(self):
        return TransformedBbox(self.bbox, self.dpi_scale_trans.inverted())

    def suptitle(self, t, *, x=None, y=None, ha="left", va=None, **given):
        """The title over all charts. It has room of its own there, so that `x`, `y` and `va` change nothing."""
        name = self._heading("suptitle", t, given)
        name._put("align", ha)
        return name

    def supxlabel(self, t, **given):
        """A label under all charts."""
        return self._heading("supxlabel", t, given)

    def supylabel(self, t, **given):
        """A label at the left of all charts."""
        return self._heading("supylabel", t, given)

    def _heading(self, which, words, given):
        name = Words(self, which, self._panel)
        name.set_text(words)
        name.set(**given)
        return name

    def get_suptitle(self):
        return self._core.words("suptitle", self._panel)

    def get_supxlabel(self):
        return self._core.words("supxlabel", self._panel)

    def get_supylabel(self):
        return self._core.words("supylabel", self._panel)

    def text(self, x, y, s, fontdict=None, **given):
        """Words on the figure, at parts of its width and its height."""
        if self._panel is not None:
            raise NotImplementedError("vizers writes on the whole figure: use `text` of that, or of a chart")
        text = FigureText(self, self._core.figure_text(float(x), float(y), str(s)))
        text._text, text._at = str(s), (x, y)
        text.set(**_one_name(fontdict or {}) | _one_name(given))
        return text

    def legend(self, *args, **given):
        """One legend for all charts: above them, or beside them with `loc="center right"`."""
        artists = [a for ax in self.axes for a in ax._artists]
        return _set_legend(self, None, artists, args, given)


MIXINS = [Writing]
FIGURE_MIXINS = [FigureWriting]
PYPLOT = ["annotate", "text"]
