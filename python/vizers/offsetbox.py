"""Boxes with artists in them, with the names of `matplotlib.offsetbox`.

They stand in a corner of a chart, as `AnchoredText("a)", loc="upper left")`, or at a place with an arrow, as `AnnotationBbox`.
`ax.add_artist` puts them into a chart. Lengths are points, and those that matplotlib tells in sizes of letters are so here.
"""

from ._artist import Artist, _setter, take
from ._data import numbers
from ._fields import AxesImage
from ._settings import rcParams
from ._text import Text, _arrow_look, _ground, _one_name, _spot, points_of
from .image import bytes_of, rows_of_numbers
from .transforms import Bbox, BboxBase, IdentityTransform, TransformedBbox

__all__ = [
    "AnchoredOffsetbox",
    "AnchoredText",
    "AnnotationBbox",
    "AuxTransformBox",
    "DrawingArea",
    "HPacker",
    "OffsetBox",
    "OffsetImage",
    "PackerBase",
    "PaddedBox",
    "TextArea",
    "VPacker",
]  # fmt: skip


class _Sheet(IdentityTransform):
    """The points of a box, which are what the numbers of the artists in it mean anyway."""


_SHEET = _Sheet()


class _Frame:
    """What is drawn around a box: its look has the names of `bbox` of `ax.text`."""

    def __init__(self, owner, **look):
        self._owner, self._look = owner, look

    def set(self, **given):
        for name in ("boxstyle", "path_effects"):
            if name in given:
                given[name] = _style(given[name]) if name == "boxstyle" else list(given[name] or ())
        self._look |= given
        self._owner._changed()

    update = lambda self, props: self.set(**props)

    def set_boxstyle(self, boxstyle=None, **how):
        """A name with what goes with it, such as `"round,pad=0.,rounding_size=0.2"`."""
        self.set(boxstyle=_style(boxstyle, **how))

    def get_visible(self):
        return self._owner._framed

    def set_visible(self, b):
        self._owner._framed = bool(b)
        self._owner._changed()

    def __getattr__(self, name):
        if name.startswith("set_"):
            return lambda value: self.set(**{name[4:]: value})
        if name.startswith("get_") and name[4:] in self._look:
            return lambda: self._look[name[4:]]
        raise AttributeError(f"the frame of a box has no {name!r}")

    def _asked(self):
        return dict(self._look) if self._owner._framed else None


def _style(name, **how):
    return ",".join([str(name), *(f"{key}={value}" for key, value in how.items())])


def _number_in(axes, artist):
    """Puts an artist into the chart whose box draws it. Gives its number."""
    if artist._index is None:
        axes._adopt(artist, hosted=True)
    return artist._index


class OffsetBox:
    """What all boxes have."""

    axes = figure = _holder = None
    _framed = False

    def __init__(self, *children):
        self._children = []
        for child in children:
            self._take(child)

    def _take(self, child):
        if isinstance(child, OffsetBox):
            child._holder = self
        self._children.append(child)

    def get_children(self):
        return list(self._children)

    def findobj(self, match=None, include_self=True):
        found = []
        for child in self._children:
            found += child.findobj(match) if isinstance(child, (Artist, OffsetBox)) else []
        fits = match is None or (isinstance(self, match) if isinstance(match, type) else bool(match(self)))
        return found + [self] if include_self and fits else found

    def _changed(self):
        """Tells the chart that this is not as it was."""
        if self._holder is not None:
            self._holder._changed()

    def _tree(self, axes):
        raise NotImplementedError


class DrawingArea(OffsetBox):
    """An empty sheet, on which artists are drawn in points from its left lower corner."""

    def __init__(self, width, height, xdescent=0.0, ydescent=0.0, clip=False):
        super().__init__()
        self.width, self.height, self.xdescent, self.ydescent = width, height, xdescent, ydescent
        self._clip_children = bool(clip)

    @property
    def clip_children(self):
        """Whether what goes over its edge is cut off."""
        return self._clip_children

    @clip_children.setter
    def clip_children(self, clip):
        self._clip_children = bool(clip)
        self._changed()

    def get_transform(self):
        return _SHEET

    def add_artist(self, a):
        if isinstance(getattr(a, "_waiting", {}).get("transform"), _Sheet):
            del a._waiting["transform"]
        self._take(a)
        self._changed()

    def _enter_all(self, axes):
        return [_number_in(axes, a) for a in self._children]

    def _tree(self, axes):
        size, before = (float(self.width), float(self.height)), (float(self.xdescent), float(self.ydescent))
        return "sheet", size, before, self._clip_children, self._enter_all(axes)


class AuxTransformBox(OffsetBox):
    """Artists in the numbers of a transform, such as `ax.transData`, in a box that goes around them."""

    def __init__(self, aux_transform):
        super().__init__()
        self.aux_transform = aux_transform

    def get_transform(self):
        return _SHEET

    add_artist = DrawingArea.add_artist

    def _tree(self, axes):
        return "through", self.aux_transform._core, [_number_in(axes, a) for a in self._children]


class TextArea(OffsetBox):
    """Words. They stand on their line beside other things, unless they have several lines."""

    def __init__(self, s, *, textprops=None, multilinebaseline=False):
        self._text = Text(0, 0, s, **(textprops or {}))
        super().__init__(self._text)

    def set_text(self, s):
        self._text.set_text(s)

    def get_text(self):
        return self._text.get_text()

    def _tree(self, axes):
        return "words", _number_in(axes, self._text)


class BboxImage(AxesImage):
    """A picture that fills a box of `vizers.transforms`, or one that a function gives. `ax.add_artist` puts it into a chart."""

    def __init__(
        self, bbox, *, cmap=None, norm=None, interpolation=None, origin=None, filternorm=True, filterrad=4.0, resample=False,
        data=None, **given,
    ):  # fmt: skip
        given |= {"cmap": cmap, "norm": norm, "interpolation": interpolation}
        if filterrad != 4.0:
            given["filterrad"] = filterrad
        if origin not in (None, "upper", "lower"):
            raise ValueError("the origin is 'upper' or 'lower'")
        self.bbox, self.origin = bbox, origin or rcParams["image.origin"]
        self._size = (0.0, 1.0, 0.0, 1.0)
        self._wait(None, take(type(self).__name__, given, self._keys))
        if data is not None:
            self.set_data(data)

    def set_data(self, data):
        data = rows_of_numbers(data)
        shape = tuple(getattr(data, "shape", ()))
        if len(shape) == 3 and shape[2] in (3, 4):
            rows, cols, parts = shape
            byte = bytes_of(data, data).tolist()
            if parts == 3:
                byte = [v for i in range(0, len(byte), 3) for v in (*byte[i : i + 3], 255.0)]
            made = rows, cols, 4, numbers(byte)
        elif len(shape) == 2 and all(shape):
            made = *shape, 1, data.reshape(-1)
        else:
            raise TypeError(f"a picture has rows and columns of numbers or of colours, and not the shape {shape}")
        if self._index is not None:
            self._put("data", (*made[:2], made[3]))
        else:
            self._made, self._mapped = made, made[2] == 1

    set_array = set_data

    def _enter(self, axes):
        if self._made is None:
            raise ValueError("this picture has no data yet: call set_data")
        if not self._mapped:
            for name in ("map", "norm", "vmin", "vmax"):
                self._waiting.pop(name, None)
        return axes.figure._core.picture(axes._index, *self._made, self._size, self.origin != "lower")

    def _join(self, axes):
        box = self.bbox
        owner = getattr(box, "__self__", None)
        if isinstance(owner, Artist) and getattr(box, "__name__", "") in ("get_window_extent", "get_tightbbox"):
            way = type(axes.transAxes)._of(
                _ground(owner, axes)[0], axes.figure._root
            )  # wherever that is when it is drawn
        else:
            box = box(None) if callable(box) and not isinstance(box, BboxBase) else box
            way = type(axes.transAxes)._of(box._node, axes.figure._root)
        self._waiting.setdefault("clip_on", False)
        self._waiting["transform"] = way
        return axes._adopt(self)


class OffsetImage(OffsetBox):
    """A picture, whose pixels are `zoom` points large."""

    def __init__(
        self, arr, *, zoom=1, cmap=None, norm=None, interpolation=None, origin=None, filternorm=True, filterrad=4.0, resample=False,
        dpi_cor=True, **given,
    ):  # fmt: skip
        if not dpi_cor:
            raise NotImplementedError("vizers has no pixels: a picture in a box is so many points large")
        picture = BboxImage(
            Bbox.unit(),
            cmap=cmap,
            norm=norm,
            interpolation=interpolation,
            origin=origin,
            filterrad=filterrad,
            data=arr,
            **given,
        )
        super().__init__(picture)
        self.image, self._data = picture, arr
        self.set_zoom(zoom)

    def set_zoom(self, zoom):
        self._zoom = float(zoom)
        if self.image._index is None:
            rows, cols = self.image._made[:2]
            self._points = cols * self._zoom, rows * self._zoom
            self.image._size = (0.0, self._points[0], 0.0, self._points[1])
        elif self._holder is not None:
            raise NotImplementedError("the zoom of a picture is set before it is in a chart")

    def get_zoom(self):
        return self._zoom

    def set_data(self, arr):
        self.image.set_data(arr)
        self._data = arr

    def get_data(self):
        return self._data

    def _tree(self, axes):
        return "sheet", self._points, (0.0, 0.0), False, [_number_in(axes, self.image)]


class PackerBase(OffsetBox):
    """Things in a row or in a column."""

    _down = False

    def __init__(self, pad=0.0, sep=0.0, width=None, height=None, align="baseline", mode="fixed", children=None):
        super().__init__(*(children or ()))
        self.pad, self.sep, self.width, self.height, self._align, self.mode = pad, sep, width, height, align, mode

    def _tree(self, axes):
        size = [None if v is None else float(v) for v in (self.width, self.height)]
        inside = [child._tree(axes) for child in self._children]
        return "pack", inside, self._down, float(self.pad or 0), float(self.sep or 0), self._align, self.mode, size


class HPacker(PackerBase):
    """Things side by side, `sep` points from each other."""


class VPacker(PackerBase):
    """Things one under the other."""

    _down = True


class PaddedBox(OffsetBox):
    """A thing with `pad` points around it, and a frame if asked for."""

    def __init__(self, child, pad=0.0, *, draw_frame=False, patch_attrs=None):
        super().__init__(child)
        self.pad, self._framed = pad, bool(draw_frame)
        self.patch = _Frame(self, boxstyle="square,pad=0")
        self.patch.set(**(patch_attrs or {}))

    def draw_frame(self, b=True):
        self.patch.set_visible(b)

    def _tree(self, axes):
        return "padded", self._children[0]._tree(axes), float(self.pad or 0), self.patch._asked()


class _Seated(OffsetBox, Artist):
    """A box that a chart has as an artist."""

    _keys = Artist._keys
    _index = None
    findobj, get_children = OffsetBox.findobj, OffsetBox.get_children

    def _hold(self, prop, frameon, given):
        prop = {} if prop is None else prop
        prop = _one_name(prop if isinstance(prop, dict) else {"font": prop})
        self._letters, self._framed = prop.get("fontsize"), bool(frameon)
        self._wait(True, take(type(self).__name__, given, self._keys))

    def _font_size(self, axes):
        return points_of(self._letters, axes.figure._core.letters("legend")[1])

    def _changed(self):
        if getattr(self, "_index", None) is not None:
            core = self.figure._core
            core.nest_again(self.axes._index, self._index, self._children[0]._tree(self.axes))
            core.set_artist(self.axes._index, self._index, "frame", self.patch._asked())

    def _dressed(self, axes, pad):
        """What the core is told of its frame."""
        self._waiting |= {"size": self._font_size(axes), "pad": pad, "frame": self.patch._asked()}

    def _join(self, axes):
        if not self._children:
            raise ValueError("this box has nothing in it")
        return axes._adopt(self)


_CORNERS = (
    None, "upper right", "upper left", "lower left", "lower right", "right", "center left", "center right", "lower center",
    "upper center", "center",
)  # fmt: skip


class AnchoredOffsetbox(_Seated):
    """A box in a corner of a chart, or of `bbox_to_anchor`. `pad` and `borderpad` are in sizes of letters."""

    codes = {name: i for i, name in enumerate(_CORNERS) if name}

    def __init__(
        self, loc, *, pad=0.4, borderpad=0.5, child=None, prop=None, frameon=True, bbox_to_anchor=None, bbox_transform=None, **given
    ):  # fmt: skip
        OffsetBox.__init__(self, *(() if child is None else (child,)))
        loc = _CORNERS[loc] if isinstance(loc, int) and 0 < loc < len(_CORNERS) else loc
        if loc not in self.codes:
            raise ValueError(f"loc is one of {', '.join(map(repr, self.codes))}, not {loc!r}")
        self.loc, self.pad, self.borderpad = loc, pad, borderpad
        self.patch = _Frame(self, boxstyle="square,pad=0")
        self._hold(prop, frameon, {"zorder": 5} | given)
        self.set_bbox_to_anchor(bbox_to_anchor, bbox_transform)

    def set_child(self, child):
        self._children = []
        self._take(child)
        self._changed()

    def get_child(self):
        return self._children[0] if self._children else None

    def set_bbox_to_anchor(self, bbox, transform=None):
        """A box or a point that it stands at, in the numbers of the transform, or in pixels without one."""
        if self._index is not None:
            raise NotImplementedError("the place of a box is set before it is in a chart")
        if bbox is not None and not isinstance(bbox, BboxBase):
            bbox = Bbox.from_bounds(*bbox, *((0.0, 0.0) if len(bbox) == 2 else ()))
        self._anchor = bbox if bbox is None or transform is None else TransformedBbox(bbox, transform)

    def _enter(self, axes):
        size = self._font_size(axes)
        self._dressed(axes, self.pad * size)
        within = None if self._anchor is None else self._anchor._node
        core = axes.figure._core
        return core.nest_in_corner(axes._index, self._children[0]._tree(axes), self.loc, self.borderpad * size, within)


class AnchoredText(AnchoredOffsetbox):
    """Words in a corner of a chart: `ax.add_artist(AnchoredText("a)", loc="upper left"))`."""

    def __init__(self, s, loc, *, pad=0.4, borderpad=0.5, prop=None, **given):
        prop = dict(prop or {})
        self.txt = TextArea(s, textprops=prop)
        size = {"size": self.txt._text._asked["fontsize"]} if "fontsize" in self.txt._text._asked else None
        super().__init__(loc, pad=pad, borderpad=borderpad, child=self.txt, prop=size, **given)


class AnnotationBbox(_Seated):
    """A box at a place, about a point, with an arrow to that if it has `arrowprops`. Places are told as in `ax.annotate`."""

    def __init__(
        self, offsetbox, xy, xybox=None, xycoords="data", boxcoords=None, *, frameon=True, pad=0.4, annotation_clip=None,
        box_alignment=(0.5, 0.5), bboxprops=None, arrowprops=None, fontsize=None, **given,
    ):  # fmt: skip
        OffsetBox.__init__(self, offsetbox)
        self.offsetbox, self.xy, self.xybox = offsetbox, tuple(xy), tuple(xy if xybox is None else xybox)
        self.xycoords, self.boxcoords = xycoords, xycoords if boxcoords is None else boxcoords
        self.arrowprops, self._box_alignment = arrowprops, tuple(map(float, box_alignment))
        self.patch = _Frame(self, boxstyle=f"square,pad={pad}", **(bboxprops or {}))
        self._hold(None if fontsize is None else {"fontsize": fontsize}, frameon, {"zorder": 3} | given)
        inside = xycoords == "data" if annotation_clip is None else bool(annotation_clip)
        self._waiting["only_inside"] = inside
        if arrowprops is not None:
            self._waiting["arrow"] = _arrow_look(arrowprops)

    def _enter(self, axes):
        self._dressed(axes, 0.0)
        about = _spot(axes, self.xy, self.xycoords)
        at = _spot(axes, self.xybox, self.boxcoords)
        return axes.figure._core.nest_at(axes._index, self._children[0]._tree(axes), at, self._box_alignment, about)


for _name in ("zorder", "visible", "alpha"):
    if not hasattr(_Seated, f"set_{_name}"):
        setattr(_Seated, f"set_{_name}", _setter(_name))
