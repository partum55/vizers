"""Matrices, contours and arrows: numbers as colours."""

import math

from ._artist import Artist, only, take
from ._data import many, numbers, values
from .colors import Colormap, Normalize, colormap_parts, norm_parts

_SHADES = {"cmap": "map", "norm": "norm", "vmin": "vmin", "vmax": "vmax"}


def _shades(given):
    """Puts the map, the norm and its limits into the form of the core."""
    norm = norm_parts(given.pop("norm", None), given.pop("vmin", None), given.pop("vmax", None))
    if norm is not None:
        given["norm"] = norm
    if "map" in given:
        given["map"] = colormap_parts(given["map"])
    return given


def _array(data):
    """Numbers in two or more dimensions. What is `None` or hidden by a mask is a gap."""
    if hasattr(data, "mask") and hasattr(data, "filled"):
        return values(data.astype(float).filled(math.nan))
    if isinstance(data, (list, tuple)):
        data = [[math.nan if v is None else v for v in row] if isinstance(row, (list, tuple)) else row for row in data]
    return values(data)


def _matrix(data, name="the matrix"):
    """Rows, columns, and all numbers."""
    data = _array(data)
    shape = getattr(data, "shape", ())
    if len(shape) != 2 or not all(shape):
        raise TypeError(f"{name} has rows and columns of numbers, and not the shape {tuple(shape)}")
    return *shape, data.reshape(-1)


class ScalarMappable(Artist):
    """An artist that draws numbers as colours."""

    _keys = Artist._keys | _SHADES
    _norm = None

    def _put_all(self, given):
        super()._put_all(_shades(given))

    def set_cmap(self, cmap):
        self.set(cmap=cmap)

    def set_norm(self, norm):
        self.set(norm=Normalize() if norm is None else norm)

    def set_clim(self, vmin=None, vmax=None):
        if vmax is None and many(vmin):
            vmin, vmax = vmin
        low, high = self.get_clim()
        self.set(vmin=low if vmin is None else vmin, vmax=high if vmax is None else vmax)

    def get_clim(self):
        return self.figure._core.color_limits(self.axes._index, self._index)


class AxesImage(ScalarMappable):
    """The picture of an `imshow`."""

    _keys = ScalarMappable._keys | {"interpolation": "blend", "values": "values"}

    def set_data(self, data):
        self._put("data", _matrix(data))

    set_array = set_data


class QuadMesh(ScalarMappable):
    """The cells of a `pcolormesh`."""

    _keys = ScalarMappable._keys | {"edgecolor": "edge", "linewidth": "edge_width", "values": "values"}

    def set_array(self, data):
        self._put("data", _matrix(data))


class QuadContourSet(ScalarMappable):
    """The lines of a `contour`, or the bands of a `contourf`."""

    _keys = ScalarMappable._keys | {
        "levels": "levels",
        "extend": "beyond",
        "colors": "color",
        "linewidth": "widths",
        "linestyles": "dashes",
        "negative_linestyles": "negative_dash",
        "hatches": "hatch",
    }

    @property
    def levels(self):
        return numbers(self.figure._core.contour_levels(self.axes._index, self._index))


class Quiver(ScalarMappable):
    """The arrows of a `quiver`."""

    _keys = ScalarMappable._keys | {"color": "color", "width": "width", "pivot": "pivot", "numbers": "numbers"}

    def set_UVC(self, U, V, C=None):
        self._put("arrows", (numbers(U), numbers(V)))
        if C is not None:
            self._put("numbers", numbers(C))


_EXTEND = {"neither": (False, False), "min": (True, False), "max": (False, True), "both": (True, True)}


def _extend(extend):
    if extend not in _EXTEND:
        raise ValueError(f"extend is one of {', '.join(map(repr, _EXTEND))}, not {extend!r}")
    return _EXTEND[extend]


class _Beside:
    """What is written beside a colour bar, where matplotlib has axes. In a chart of its own, everything else is that one's."""

    def __init__(self, bar, chart):
        self._bar, self._chart = bar, chart

    def set_ylabel(self, label, **rest):
        only("the label of a colour bar", [k for k in rest if k not in ("rotation", "va", "ha", "labelpad", "loc")])
        self._bar.set_label(label)

    set_xlabel = set_ylabel

    def __getattr__(self, name):
        if self._chart is None:
            raise AttributeError(f"this colour bar has no axes of its own, and so no {name!r}: give it some with `cax`")
        return getattr(self._chart, name)


_SIDES = {"vertical": "right", "horizontal": "bottom"}


class Colorbar:
    """The bar beside a chart that says which colour is which number."""

    def __init__(
        self, mappable, label="", ticks=None, shrink=1.0, extend=None, side="right", over=(), within=None, **rest
    ):
        # How far away and how wide the bar is belongs to the layout.
        only("colorbar", [k for k in rest if k not in ("fraction", "pad", "aspect")])
        self.mappable, self.ax = mappable, _Beside(self, within)
        self.orientation = "vertical" if side in ("left", "right") else "horizontal"
        self._label, self._ticks, self._names = str(label), None if ticks is None else numbers(ticks), None
        self._shrink, self._extend = float(shrink), None if extend is None else _extend(extend)
        self._place = (side, [ax._index for ax in over], None if within is None else within._index)
        self._put()

    def _put(self):
        parts = (self._label, self._ticks, self._names, self._shrink, self._extend, *self._place)
        self.mappable._put("bar", parts)

    def set_label(self, label):
        self._label = str(label)
        self._put()

    def set_ticks(self, ticks, *, labels=None):
        """Where the numbers stand, and words in their place."""
        self._ticks, self._names = numbers(ticks), None
        if labels is not None:
            self.set_ticklabels(labels)
        self._put()

    def set_ticklabels(self, labels):
        if self._ticks is None or len(self._ticks) != len(labels):
            raise ValueError("set as many ticks before their labels")
        self._names = [str(v) for v in labels]
        self._put()


_FORMATS = "a format is '%.1f', '{:.1f}', a dict of words by level, or a function"


def _words(fmt, levels):
    """What stands on contour lines, or nothing for the plain numbers."""
    if fmt is None:
        return []
    if isinstance(fmt, dict):
        return [str(fmt.get(v, "")) for v in levels]
    if callable(fmt):
        return [str(fmt(v)) for v in levels]
    if not isinstance(fmt, str):
        raise TypeError(_FORMATS)
    if "%" in fmt and "{" not in fmt:
        return [fmt % v for v in levels]
    return [fmt.format(v, x=v) for v in levels]


class Fields:
    """What `Axes` has for matrices, contours and arrows."""

    def _last_mappable(self):
        for artist in reversed(self._artists):
            if isinstance(artist, ScalarMappable):
                return artist
        raise RuntimeError("there is nothing here that draws numbers as colours")

    def imshow(self, X, cmap=None, norm=None, *, aspect=None, origin=None, extent=None, **given):
        """A matrix as a picture, or a picture of given colours: `(rows, columns, 3 or 4)`.

        `values=True` writes the numbers into the cells if they fit, which the style `minimal` does by itself.
        """
        look = take("imshow", given | {"cmap": cmap, "norm": norm}, AxesImage._keys)
        if origin not in (None, "upper", "lower"):
            raise ValueError("the origin is 'upper' or 'lower'")
        if look.get("blend") in ("none", "antialiased", "auto"):
            look["blend"] = "nearest"
        place = None if extent is None else [float(v) for v in extent], origin != "lower"
        data = _array(X)
        if getattr(data, "ndim", 0) == 3 and data.shape[2] in (3, 4):
            rows, cols, parts = data.shape
            # Whole numbers go to 255, others to 1.
            whole = getattr(getattr(X, "dtype", None), "kind", "f") in "iu"
            byte = [min(max(v if whole else v * 255, 0), 255) for v in data.reshape(-1).tolist()]
            if parts == 3:
                byte = [v for i in range(0, len(byte), 3) for v in (*byte[i : i + 3], 255.0)]
            for name in _SHADES.values():
                look.pop(name, None)
            index = self.figure._core.image_colors(self._index, rows, cols, numbers(byte), *place)
        else:
            index = self.figure._core.image(self._index, *_matrix(data), *place)
        if aspect is not None:
            self.set_aspect(aspect)
        return self._add(AxesImage, index, look)

    def matshow(self, Z, **given):
        """`imshow` with the first row on top."""
        return self.imshow(Z, **{"origin": "upper", **given})

    def pcolormesh(self, *args, shading=None, **given):
        """A matrix as coloured cells: `pcolormesh(C)`, or `pcolormesh(X, Y, C)` with edges or middles of the cells."""
        if shading not in (None, "auto", "flat", "nearest"):
            raise NotImplementedError(f"vizers does not have shading={shading!r}")
        look = take("pcolormesh", given, QuadMesh._keys)
        if look.get("edge") in ("none", "None", "face"):
            del look["edge"]
        if len(args) not in (1, 3):
            raise TypeError("pcolormesh takes C, or X, Y and C")
        rows, cols, z = _matrix(args[-1], "C")
        x, y = args[:2] if len(args) == 3 else (range(cols + 1), range(rows + 1))
        self._dated(0, x)
        self._dated(1, y)
        index = self.figure._core.mesh(self._index, numbers(x), numbers(y), rows, cols, z)
        return self._add(QuadMesh, index, look)

    pcolor = pcolormesh

    def contour(self, *args, **given):
        """Lines where a field has the same value: `contour(Z)`, `contour(X, Y, Z)`, and the levels after them."""
        return self._contours("contour", args, given)

    def contourf(self, *args, **given):
        """The bands between the lines of `contour`."""
        return self._contours("contourf", args, given)

    def _contours(self, name, args, given):
        filled = name == "contourf"
        args = list(args)
        if len(args) in (2, 4):
            given = given | {"levels": args.pop()}
        if len(args) not in (1, 3):
            raise TypeError(f"{name} takes Z, or X, Y and Z, and then the levels")
        keys = QuadContourSet._keys
        if filled:
            keys = {k: v for k, v in keys.items() if k not in ("linewidth", "linestyles", "negative_linestyles")}
        else:
            keys = {k: v for k, v in keys.items() if k != "hatches"}
        look = take(name, given, keys)
        if "color" in look and ("map" in look or "norm" in look):
            raise ValueError("give colours or a colour map, not both")
        if "levels" in look and not isinstance(look["levels"], int):
            look["levels"] = numbers(look["levels"])
        if "beyond" in look:
            look["beyond"] = _extend(look["beyond"])
        if "widths" in look:
            look["widths"] = numbers(look["widths"])
        if "dashes" in look and (isinstance(look["dashes"], (str, tuple)) or look["dashes"] is None):
            look["dashes"] = [look["dashes"]]
        rows, cols, z = _matrix(args[-1], "Z")
        x, y = args[:2] if len(args) == 3 else (range(cols), range(rows))
        self._dated(0, x)
        self._dated(1, y)
        index = self.figure._core.contours(self._index, numbers(x), numbers(y), rows, cols, z, filled)
        return self._add(QuadContourSet, index, look)

    def clabel(self, CS, levels=None, *, fontsize=None, fmt=None, inline=True, **rest):
        """Writes the numbers on contour lines, where a line is long enough and not too bent."""
        only("clabel", rest)
        if not inline:
            raise NotImplementedError("vizers always breaks the line under its number")
        shown = CS.levels if levels is None else numbers(levels)
        size = None if fontsize is None else float(fontsize)
        CS._put("line_labels", (size, [] if levels is None else shown.tolist(), _words(fmt, shown.tolist())))

    def quiver(self, *args, scale=None, scale_units=None, angles="uv", **given):
        """An arrow at each place: `quiver(U, V)`, `quiver(X, Y, U, V)`, and after them numbers that give the colours."""
        if len(args) not in (2, 3, 4, 5):
            raise TypeError("quiver takes U and V, or X, Y, U and V, and then C")
        args = list(args)
        look = take("quiver", given, {k: v for k, v in Quiver._keys.items() if k != "numbers"})
        shade = args.pop() if len(args) in (3, 5) else None
        if angles not in ("uv", "xy"):
            raise NotImplementedError("vizers has angles='uv' and angles='xy'")
        u, v = (values(a) for a in args[-2:])
        rows, cols = u.shape if u.ndim == 2 else (1, u.shape[0])
        x, y = (values(a) for a in args[:2]) if len(args) == 4 else (range(cols), range(rows))
        if getattr(x, "ndim", 1) == 1 and u.ndim == 2 or len(args) == 2:
            index = self.figure._core.arrows_grid(
                self._index, numbers(x), numbers(y), rows, cols, numbers(u), numbers(v)
            )
        else:
            index = self.figure._core.arrows(self._index, numbers(x), numbers(y), numbers(u), numbers(v))
        first = {} if shade is None else {"numbers": numbers(shade)}
        first["along_axes"] = angles == "xy"
        if scale is not None:
            first["length"] = (scale_units or "width", float(scale))
        elif scale_units is not None:
            first["length"] = (scale_units, 1.0) if scale_units == "xy" else None
        return self._add(Quiver, index, {k: v for k, v in first.items() if v is not None} | look)

    def colorbar(self, mappable=None, **given):
        """A bar of the colours of `mappable`, or of the last thing drawn here that has some."""
        return self.figure.colorbar(mappable or self._last_mappable(), **given)


class FigureFields:
    """What `Figure` has for them."""

    def colorbar(self, mappable, cax=None, ax=None, *, orientation=None, location=None, **given):
        """A bar that says which colour is which number: beside the chart of `mappable`, beside the charts `ax`, or in the
        place of the chart `cax`. It is at the right unless `location` says another side.

        `fraction`, `pad` and `aspect` change nothing: the bar is as long as the chart, or as all of them, and close to it.
        """
        if not isinstance(mappable, ScalarMappable):
            raise TypeError("a colour bar is for what imshow, pcolormesh, contour, contourf or quiver gives")
        if orientation not in (None, *_SIDES):
            raise ValueError("a colour bar is 'vertical' or 'horizontal'")
        side = location or _SIDES[orientation or "vertical"]
        if side not in ("left", "right", "top", "bottom"):
            raise ValueError("a colour bar is at the 'left', 'right', 'top' or 'bottom'")
        if orientation is not None and (orientation == "vertical") != (side in ("left", "right")):
            raise ValueError(f"a {orientation} colour bar is not at the {side}")
        over = [] if ax is None else [ax] if hasattr(ax, "_artists") else _flat(ax)
        home = cax or next(iter(over), None) or mappable.axes
        if home is None:
            raise ValueError("these colours are of no chart: say with `ax` or `cax` where their bar goes")
        if mappable.axes is None:
            mappable._join(home)
        if getattr(mappable, "_bar", None) is not None:
            raise NotImplementedError("these colours have a bar already, and vizers draws one for each artist")
        root = mappable.axes.figure._root
        if any(chart.figure._root is not root for chart in [home, *over]):
            raise ValueError("a colour bar is in the figure of its colours")
        if cax is not None:
            cax.set_axis_off()
            place = {"within": cax}
        else:
            place = {"over": [] if over == [mappable.axes] else over}
        mappable._bar = Colorbar(mappable, side=side, **place, **given)
        return mappable._bar


def _flat(charts):
    """The charts in an array or in lists of lists."""
    return [charts] if hasattr(charts, "_artists") else [ax for part in charts for ax in _flat(part)]


MIXINS = [Fields]
FIGURE_MIXINS = [FigureFields]
PYPLOT = ["clabel", "contour", "contourf", "imshow", "matshow", "pcolor", "pcolormesh", "quiver"]

__all__ = ["AxesImage", "Colorbar", "Colormap", "QuadContourSet", "QuadMesh", "Quiver", "ScalarMappable"]
