"""Matrices, contours and arrows: numbers as colours."""

import math

from ._artist import _SHADES, ScalarMappable, only, take
from ._data import many, numbers, values
from .colors import Colormap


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


def _is_grid(data):
    """Whether these are rows of numbers, and no colour and no single number."""
    if isinstance(data, str) or not many(data):
        return False
    shape = getattr(data, "shape", None)
    return len(shape) == 2 if shape is not None else all(many(row) and not isinstance(row, str) for row in data)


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
        "linestyles": "dash",
    }

    @property
    def levels(self):
        return numbers(self.figure._core.contour_levels(self.axes._index, self._index))


class Quiver(ScalarMappable):
    """The arrows of a `quiver`."""

    _mapped = False

    _keys = ScalarMappable._keys | {"color": "color", "width": "width", "pivot": "pivot", "numbers": "numbers"}

    def set_UVC(self, U, V, C=None):
        self._put("arrows", (numbers(U), numbers(V)))
        if C is not None:
            self._put("numbers", numbers(C))


class TriMesh(ScalarMappable):
    """The triangles of a `tripcolor`, or the smooth colours of a `pcolormesh`."""

    _keys = ScalarMappable._keys | {"edgecolor": "edge", "linewidth": "edge_width"}

    def set_array(self, data):
        self._put("values", numbers(data))


class LineCollection(ScalarMappable):
    """The lines of a `streamplot`."""

    _keys = ScalarMappable._keys | {
        "color": "color",
        "linewidth": "width",
        "linestyle": "dash",
        "widths": "widths",
        "numbers": "numbers",
        "heads": "heads",
        "head_size": "head_size",
    }
    _mapped = False

    def get_segments(self):
        """The points of each line."""
        found = self.figure._core.stream_lines(self.axes._index, self._index)
        return [numbers([v for p in line for v in p]).reshape(-1, 2) for line in found]


class StreamplotSet:
    """What `streamplot` gives: `lines`, and `arrows`, which are one thing here."""

    def __init__(self, lines):
        self.lines = self.arrows = lines


_EXTEND = {"neither": (False, False), "min": (True, False), "max": (False, True), "both": (True, True)}


def _extend(extend):
    if extend not in _EXTEND:
        raise ValueError(f"extend is one of {', '.join(map(repr, _EXTEND))}, not {extend!r}")
    return _EXTEND[extend]


class Colorbar:
    """The bar beside a chart that says which colour is which number."""

    def __init__(self, mappable, label="", ticks=None, shrink=1.0, extend=None):
        self.mappable = mappable
        self._label, self._ticks, self._names = str(label), None if ticks is None else numbers(ticks), None
        self._shrink, self._extend = float(shrink), None if extend is None else _extend(extend)
        self._put()

    def _put(self):
        self.mappable._put("bar", (self._label, self._ticks, self._names, self._shrink, self._extend))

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
            if isinstance(artist, ScalarMappable) and artist._mapped:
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
        """A matrix as coloured cells: `pcolormesh(C)`, or `pcolormesh(X, Y, C)` with edges or middles of the cells.

        `shading="gouraud"` blends the colours from one middle to the next.
        """
        if shading not in (None, "auto", "flat", "nearest", "gouraud"):
            raise ValueError(f"shading is 'auto', 'flat', 'nearest' or 'gouraud', not {shading!r}")
        smooth = shading == "gouraud"
        look = take("pcolormesh", given, TriMesh._keys if smooth else QuadMesh._keys)
        if look.get("edge") in ("none", "None", "face"):
            del look["edge"]
        if len(args) not in (1, 3):
            raise TypeError("pcolormesh takes C, or X, Y and C")
        rows, cols, z = _matrix(args[-1], "C")
        if smooth:
            x, y = args[:2] if len(args) == 3 else (range(cols), range(rows))
            index = self.figure._core.mesh_smooth(self._index, numbers(x), numbers(y), rows, cols, z)
            return self._add(TriMesh, index, look)
        x, y = args[:2] if len(args) == 3 else (range(cols + 1), range(rows + 1))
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

        def make():
            rows, cols, z = _matrix(args[-1], "Z")
            x, y = args[:2] if len(args) == 3 else (range(cols), range(rows))
            return self.figure._core.contours(self._index, numbers(x), numbers(y), rows, cols, z, filled)

        return self._contour_set(name, make, filled, given)

    def _contour_set(self, name, make, filled, given):
        """What `make` adds to the core, with the look that was asked for."""
        keys = QuadContourSet._keys
        if filled:
            keys = {k: v for k, v in keys.items() if k not in ("linewidth", "linestyles")}
        look = take(name, given, keys)
        if "color" in look and ("map" in look or "norm" in look):
            raise ValueError("give colours or a colour map, not both")
        if "levels" in look and not isinstance(look["levels"], int):
            look["levels"] = numbers(look["levels"])
        if "beyond" in look:
            look["beyond"] = _extend(look["beyond"])
        if "widths" in look:
            look["widths"] = numbers(look["widths"])
        if "dash" in look and not isinstance(look["dash"], str):
            raise NotImplementedError("vizers has one line style for all contours")
        return self._add(QuadContourSet, make(), look)

    def clabel(self, CS, levels=None, *, fontsize=None, fmt=None, inline=True, **rest):
        """Writes the numbers on contour lines, where a line is long enough and not too bent."""
        only("clabel", rest)
        if not inline:
            raise NotImplementedError("vizers always breaks the line under its number")
        shown = CS.levels if levels is None else numbers(levels)
        size = None if fontsize is None else float(fontsize)
        CS._put("line_labels", (size, [] if levels is None else shown.tolist(), _words(fmt, shown.tolist())))

    def _vectors(self, args, scattered, gridded):
        """Gives `U, V`, or `X, Y, U, V`, to the core. With the number of what it made come the numbers for the colours."""
        args = list(args)
        shade = args.pop() if len(args) in (3, 5) else None
        u, v = (values(a) for a in args[-2:])
        rows, cols = u.shape if u.ndim == 2 else (1, u.shape[0])
        x, y = (values(a) for a in args[:2]) if len(args) == 4 else (range(cols), range(rows))
        if getattr(x, "ndim", 1) == 1 and u.ndim == 2 or len(args) == 2:
            return gridded(self._index, numbers(x), numbers(y), rows, cols, numbers(u), numbers(v)), shade
        return scattered(self._index, numbers(x), numbers(y), numbers(u), numbers(v)), shade

    def quiver(self, *args, scale=None, scale_units=None, angles="uv", **given):
        """An arrow at each place: `quiver(U, V)`, `quiver(X, Y, U, V)`, and after them numbers that give the colours."""
        if len(args) not in (2, 3, 4, 5):
            raise TypeError("quiver takes U and V, or X, Y, U and V, and then C")
        look = take("quiver", given, {k: v for k, v in Quiver._keys.items() if k != "numbers"})
        if angles not in ("uv", "xy"):
            raise NotImplementedError("vizers has angles='uv' and angles='xy'")
        index, shade = self._vectors(args, self.figure._core.arrows, self.figure._core.arrows_grid)
        first = {} if shade is None else {"numbers": numbers(shade)}
        first["along_axes"] = angles == "xy"
        if scale is not None:
            first["length"] = (scale_units or "width", float(scale))
        elif scale_units is not None:
            first["length"] = (scale_units, 1.0) if scale_units == "xy" else None
        return self._add(Quiver, index, {k: v for k, v in first.items() if v is not None} | look)

    def streamplot(
        self,
        x,
        y,
        u,
        v,
        density=1,
        linewidth=None,
        color=None,
        cmap=None,
        norm=None,
        arrowsize=1,
        arrowstyle="-|>",
        minlength=0.1,
        zorder=None,
        start_points=None,
        maxlength=4.0,
        integration_direction="both",
        broken_streamlines=True,
        *,
        integration_max_step_scale=1.0,
        integration_max_error_scale=1.0,
        num_arrows=1,
        **given,
    ):
        """Lines along a field of arrows, such as the flow around something.

        Numbers on the grid of the arrows can give the colour and the width along the lines.
        """
        ways = {"both": [True, True], "backward": [True, False], "forward": [False, True]}
        if integration_direction not in ways:
            raise ValueError("integration_direction is 'both', 'forward' or 'backward'")
        if arrowstyle not in ("-|>", "-"):
            raise NotImplementedError("the heads of streams are '-|>', or '-' for none")
        first = {"heads": 0 if arrowstyle == "-" else int(num_arrows), "head_size": float(arrowsize)}
        if _is_grid(color):
            first["numbers"], color = _matrix(color, "color"), None
        if _is_grid(linewidth):
            first["widths"], linewidth = _matrix(linewidth, "linewidth"), None
        given = {"color": color, "linewidth": linewidth, "cmap": cmap, "norm": norm, "zorder": zorder} | given
        own = ("numbers", "widths", "heads", "head_size")
        look = take("streamplot", given, {k: v for k, v in LineCollection._keys.items() if k not in own})
        # Grids that are written in full have the same row, or the same column, over and over.
        x, y = _array(x), _array(y)
        x, y = x[0] if x.ndim == 2 else x, y[:, 0] if y.ndim == 2 else y
        density = [float(d) for d in density] if many(density) else [float(density)] * 2
        starts = None if start_points is None else [[float(v) for v in p] for p in start_points]
        index = self.figure._core.streams(
            self._index,
            numbers(x),
            numbers(y),
            _matrix(u, "u"),
            _matrix(v, "v"),
            density=density,
            least=float(minlength),
            most=float(maxlength),
            ways=ways[integration_direction],
            broken=bool(broken_streamlines),
            starts=starts,
            step_scale=float(integration_max_step_scale),
            error_scale=float(integration_max_error_scale),
        )
        return StreamplotSet(self._add(LineCollection, index, first | look))

    def colorbar(self, mappable=None, **given):
        """A bar of the colours of `mappable`, or of the last thing drawn here that has some."""
        return _colorbar(mappable or self._last_mappable(), ax=None, **given)


def _colorbar(mappable, ax, label="", ticks=None, shrink=1.0, extend=None, orientation=None, location=None, **rest):
    # How far away and how wide the bar is belongs to the layout.
    only("colorbar", [k for k in rest if k not in ("fraction", "pad", "aspect")])
    if not isinstance(mappable, ScalarMappable):
        raise TypeError("a colour bar is for what draws numbers as colours, such as what imshow gives")
    if not mappable._mapped:
        raise ValueError("this has no numbers for a colour bar: give them, as in scatter(x, y, c=numbers)")
    if orientation not in (None, "vertical") or location not in (None, "right"):
        raise NotImplementedError("vizers has colour bars at the right only")
    if ax is not None and ax is not mappable.axes:
        raise NotImplementedError("vizers puts a colour bar beside the chart that it belongs to, and no other")
    return Colorbar(mappable, label, ticks, shrink, extend)


class FigureFields:
    """What `Figure` has for them."""

    def colorbar(self, mappable, cax=None, ax=None, **given):
        """A bar beside the chart of `mappable` that says which colour is which number.

        `fraction`, `pad` and `aspect` change nothing: the bar is always as high as the chart, and close to it.
        """
        only("colorbar", [] if cax is None else ["cax"])
        return _colorbar(mappable, ax, **given)


MIXINS = [Fields]
FIGURE_MIXINS = [FigureFields]
PYPLOT = [
    "clabel",
    "colorbar",
    "contour",
    "contourf",
    "imshow",
    "matshow",
    "pcolor",
    "pcolormesh",
    "quiver",
    "streamplot",
]

__all__ = ["AxesImage", "Colorbar", "Colormap", "QuadContourSet", "QuadMesh", "Quiver", "ScalarMappable"]
