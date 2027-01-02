"""Matrices, contours and arrows: numbers as colours."""

import math
import warnings

from ._artist import _SHADES, Line2D, ScalarMappable, only, take
from ._colorbar import Colorbar, colorbar, extend_parts
from ._data import colors as all_colors
from ._data import many, numbers, values
from .colors import Colormap
from .image import Images, bytes_of, pixels, rows_of_numbers
from .ticker import Locator, LogLocator, _spec


def matrix(data, name="the matrix"):
    """Rows, columns, and all numbers."""
    data = rows_of_numbers(data)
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

    _keys = ScalarMappable._keys | {
        "interpolation": "blend",
        "filterrad": "reach",
        "interpolation_stage": "blend_colors",
        "values": "values",
    }

    def _put_all(self, given):
        if given.get("blend") in ("antialiased", "auto"):
            given["blend"] = "nearest"
        stage = given.get("blend_colors")
        if isinstance(stage, str):
            if stage not in ("data", "rgba", "auto"):
                raise ValueError("interpolation_stage is 'data', 'rgba' or 'auto'")
            given["blend_colors"] = stage == "rgba"
        super()._put_all(given)

    def set_data(self, data):
        self._put("data", matrix(data))
        self._whole = False

    set_array = set_data

    def get_extent(self):
        """Where it is among the data: its left, right, lower and upper edge, as `imshow` takes it."""
        (left, right), (first, last) = self._get("extent")
        return [left, right, last, first] if self._down else [left, right, first, last]

    def set_extent(self, extent):
        """Puts it between other edges: left, right, lower and upper."""
        left, right, low, high = (float(v) for v in extent)
        self._put("extent", ((left, right), (high, low) if self._down else (low, high)))


class QuadMesh(ScalarMappable):
    """The cells of a `pcolormesh`."""

    _keys = ScalarMappable._keys | {"edgecolor": "edge", "linewidth": "edge_width", "values": "values"}

    def set_array(self, data):
        self._put("data", matrix(data))


class QuadContourSet(ScalarMappable):
    """The lines of a `contour`, or the bands of a `contourf`."""

    _keys = ScalarMappable._keys | {
        "levels": "levels",
        "extend": "beyond",
        "colors": "color",
        "linewidth": "widths",
        "linestyle": "dashes",
        "negative_linestyles": "negative_dash",
        "hatches": "hatch",
        "corner_mask": "corners",
    }

    def set_linestyle(self, ls):
        self._put("dashes", [ls] if ls is None or isinstance(ls, (str, tuple)) else list(ls))

    set_ls = set_linestyles = set_linestyle

    def get_linewidth(self):
        """How wide the lines are, one for each level."""
        widths = self._get("edge_widths")
        return numbers([widths[i % len(widths)] for i in range(len(self.levels))])

    get_linewidths = get_linewidth

    def set_linewidth(self, lw):
        self._put("widths", numbers(lw if many(lw) else [lw]))

    set_linewidths = set_linewidth

    def legend_elements(self, variable_name="x", str_format=str):
        """Samples of the bands or of the lines, and words for each, to give to `legend`."""
        from .patches import Patch  # whose own are made of the classes of charts

        core, at = self.figure._core, (self.axes._index, self._index)
        if not self._filled:
            lines = core.contour_lines(*at)
            samples = [Line2D([], [], color=c, linewidth=w, linestyle=d) for _, c, w, d in lines]
            return samples, [f"${variable_name} = {str_format(level)}$" for level, *_ in lines]
        from .patches import Patch

        names, samples = [], []
        for i, (low, high, color) in enumerate(core.contour_bands(*at)):
            hatch = self._hatches[i % len(self._hatches)] if self._hatches else None
            samples.append(Patch(facecolor=color, **({"hatch": hatch} if hatch else {})))
            if low == -math.inf:
                names.append(rf"${variable_name} \leq {str_format(high)}$")
            elif high == math.inf:
                names.append(f"${variable_name} > {str_format(low)}$")
            else:
                names.append(rf"${str_format(low)} < {variable_name} \leq {str_format(high)}$")
        return samples, names

    @property
    def levels(self):
        return numbers(self.figure._core.contour_levels(self.axes._index, self._index))


class Quiver(ScalarMappable):
    """The arrows of a `quiver`."""

    _mapped = False

    _keys = ScalarMappable._keys | {"color": "color", "width": "width", "pivot": "pivot", "numbers": "numbers"}
    _units = "width"

    def _put_all(self, given):
        if "width" in given:
            size = given["width"]
            size, self._units = size if isinstance(size, tuple) else (size, self._units)
            # The core has no pixels.
            dots = self._units in ("dots", "dot")
            given["width"] = (float(size) / self.figure._root.dpi, "inches") if dots else (float(size), self._units)
        super()._put_all(given)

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


class LineLabels:
    """All numbers on the lines of a `contour`."""

    _effects = ()

    def __init__(self, lines):
        self._lines = lines

    def set(self, *, path_effects):
        self.set_path_effects(path_effects)

    def set_path_effects(self, path_effects):
        """What is drawn of them besides or in place of them: see `vizers.patheffects`."""
        self._effects = list(path_effects or ())
        self._lines._put("label_effects", self._effects)

    def get_path_effects(self):
        return list(self._effects)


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
        chosen = getattr(self.figure._root, "_mappable", None)
        if chosen in self._artists:
            return chosen
        for artist in reversed(self._artists):
            if isinstance(artist, ScalarMappable) and artist._mapped:
                return artist
        raise RuntimeError("there is nothing here that draws numbers as colours")

    def imshow(
        self, X, cmap=None, norm=None, *, aspect=None, origin=None, extent=None, filternorm=True, resample=None, **given
    ):
        """A matrix as a picture, or a picture of given colours: `(rows, columns, 3 or 4)`. `clim` is `vmin` and `vmax` in one.

        `values=True` writes the numbers into the cells if they fit, which the style `minimal` does by itself.
        """
        if given.get("clim") is not None:
            if norm is not None or {"vmin", "vmax"} & given.keys():
                raise ValueError("imshow takes clim, or vmin and vmax, or a norm")
            given["vmin"], given["vmax"] = given["clim"]
        given.pop("clim", None)
        look = take("imshow", given | {"cmap": cmap, "norm": norm}, AxesImage._keys)
        if origin not in (None, "upper", "lower"):
            raise ValueError("the origin is 'upper' or 'lower'")
        place = None if extent is None else [float(v) for v in extent], origin != "lower"
        X = pixels(X)
        data = rows_of_numbers(X)
        if getattr(data, "ndim", 0) == 3 and data.shape[2] in (3, 4):
            rows, cols, parts = data.shape
            byte = bytes_of(X, data).tolist()
            if parts == 3:
                byte = [v for i in range(0, len(byte), 3) for v in (*byte[i : i + 3], 255.0)]
            for name in _SHADES.values():
                look.pop(name, None)
            index = self.figure._core.image_colors(self._index, rows, cols, numbers(byte), *place)
        else:
            index = self.figure._core.image(self._index, *matrix(data), *place)
        if aspect is not None:
            self.set_aspect(aspect)
        image = self._add(AxesImage, index, look)
        image._whole = not hasattr(X, "mask") and getattr(getattr(X, "dtype", None), "kind", "f") in "iu"
        image._down = place[1]
        return image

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
        rows, cols, z = matrix(args[-1], "C")
        if smooth:
            x, y = args[:2] if len(args) == 3 else (range(cols), range(rows))
            self._dated(0, x)
            self._dated(1, y)
            index = self.figure._core.mesh_smooth(self._index, numbers(x), numbers(y), rows, cols, z)
            return self._add(TriMesh, index, look)
        x, y = args[:2] if len(args) == 3 else (range(cols + 1), range(rows + 1))
        self._dated(0, x)
        self._dated(1, y)
        index = self.figure._core.mesh(self._index, numbers(x), numbers(y), rows, cols, z)
        return self._add(QuadMesh, index, look)

    pcolor = pcolormesh

    def pcolorfast(self, *args, **given):
        """`pcolormesh`, where two numbers as `X` or `Y` are the ends of all columns or rows."""
        *places, C = args
        if len(places) == 2:
            shape = getattr(rows_of_numbers(C), "shape", ())
            for i, n in ((0, shape[1]), (1, shape[0])):
                if len(places[i]) == 2:
                    lo, hi = (float(v) for v in places[i])
                    places[i] = [lo + (hi - lo) * k / n for k in range(n + 1)]
        return self.pcolormesh(*places, C, **given)

    def contour(self, *args, **given):
        """Lines where a field has the same value: `contour(Z)`, `contour(X, Y, Z)`, and the levels after them."""
        return self._contours("contour", args, given)

    def contourf(self, *args, **given):
        """The bands between the lines of `contour`."""
        return self._contours("contourf", args, given)

    def _contours(self, name, args, given):
        filled = name == "contourf"
        given = dict(given)
        origin, extent = given.pop("origin", None), given.pop("extent", None)
        if origin not in (None, "upper", "lower", "image"):
            raise ValueError("the origin is 'upper', 'lower', 'image' or None")
        for other in ("nchunk", "algorithm", "antialiased"):  # they change how matplotlib draws, and not what
            given.pop(other, None)
        args = list(args)
        if len(args) in (2, 4):
            given = given | {"levels": args.pop()}
        if len(args) not in (1, 3):
            raise TypeError(f"{name} takes Z, or X, Y and Z, and then the levels")
        other = args[0] if isinstance(args[0], QuadContourSet) else None
        if other is not None and (len(args) == 3 or other.figure._core is not self.figure._core):
            raise TypeError(f"{name} takes contours of the same figure, and then the levels")

        def make():
            if other is not None:
                return self.figure._core.contours_of(self._index, other.axes._index, other._index, filled)
            rows, cols, z = matrix(args[-1], "Z")
            if len(args) == 3:
                x, y = args[:2]
                self._dated(0, x)
                self._dated(1, y)
            else:
                ends = None if extent is None else [float(v) for v in extent]
                down = None if origin is None else origin != "lower"
                x, y = self.figure._core.contour_places(rows, cols, ends, down)
            return self.figure._core.contours(self._index, numbers(x), numbers(y), rows, cols, z, filled)

        return self._contour_set(name, make, filled, given)

    def _contour_set(self, name, make, filled, given):
        """What `make` adds to the core, with the look that was asked for."""
        given = dict(given)
        locator = given.pop("locator", None)
        keys = QuadContourSet._keys
        if filled:
            keys = {k: v for k, v in keys.items() if k not in ("linewidth", "linestyle", "negative_linestyles")}
        else:
            keys = {k: v for k, v in keys.items() if k != "hatches"}
        look = take(name, given, keys)
        if "color" in look and ("map" in look or "norm" in look):
            raise ValueError("give colours or a colour map, not both")
        if "levels" in look and not isinstance(look["levels"], int):
            look["levels"] = numbers(look["levels"])
        if locator is not None and "levels" not in look:
            if isinstance(locator, LogLocator):
                look.setdefault("norm", "log")
            look["marks"] = _spec(locator, Locator)
        if look.get("beyond") in ("lower", "upper"):
            # matplotlib's own example has it, and there it is the same as nothing.
            warnings.warn(f"{name} has no extend={look['beyond']!r}: it is 'min' or 'max'", stacklevel=3)
            del look["beyond"]
        if "beyond" in look:
            look["beyond"] = extend_parts(look["beyond"])
        if "widths" in look:
            look["widths"] = numbers(look["widths"])
        if "dashes" in look and (isinstance(look["dashes"], (str, tuple)) or look["dashes"] is None):
            look["dashes"] = [look["dashes"]]
        made = self._add(QuadContourSet, make(), look)
        made._filled, made._hatches = filled, given.get("hatches")
        return made

    def clabel(
        self,
        CS,
        levels=None,
        *,
        fontsize=None,
        fmt=None,
        inline=True,
        colors=None,
        manual=False,
        use_clabeltext=False,
        **rest,
    ):
        """Writes the numbers on contour lines, where a line is long enough and not too bent.

        `manual` is a list of places: at each, the nearest line gets its number. They turn with the lines, as `use_clabeltext` asks
        for too. Gives a list of one thing that stands for all of them.
        """
        only("clabel", rest)
        if not inline:
            raise NotImplementedError("vizers always breaks the line under its number")
        if manual is True:
            raise NotImplementedError("vizers takes no clicks: give the places as manual=[(x, y), ...]")
        shown = CS.levels if levels is None else numbers(levels)
        size = None if fontsize is None else float(fontsize)
        near = [self._point(*place) for place in manual or []]
        one, each = all_colors(colors)
        paints = each if each is not None else [] if one is None else [one]
        words = _words(fmt, shown.tolist())
        CS._put("line_labels", (size, [] if levels is None else shown.tolist(), words, near, paints))
        return [LineLabels(CS)]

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

    def quiver(
        self,
        *args,
        scale=None,
        scale_units=None,
        angles="uv",
        units="width",
        headwidth=None,
        headlength=None,
        headaxislength=None,
        minshaft=1,
        minlength=1,
        **given,
    ):
        """An arrow at each place: `quiver(U, V)`, `quiver(X, Y, U, V)`, and after them numbers that give the colours."""
        if len(args) not in (2, 3, 4, 5):
            raise TypeError("quiver takes U and V, or X, Y, U and V, and then C")
        look = take("quiver", given, {k: v for k, v in Quiver._keys.items() if k != "numbers"})
        index, shade = self._vectors(args, self.figure._core.arrows, self.figure._core.arrows_grid)
        first = {} if shade is None else {"numbers": numbers(shade)}
        if isinstance(angles, str):
            if angles not in ("uv", "xy"):
                raise ValueError("angles is 'uv', 'xy' or degrees")
            first["along_axes"] = angles == "xy"
        else:
            first["turns"] = numbers(angles if many(angles) else [angles])
            if len(first["turns"]) not in (1, len(numbers(args[-1 if shade is None else -2]))):
                raise ValueError("angles has one number for each arrow")
        if any(v is not None for v in (headwidth, headlength, headaxislength)) or (minshaft, minlength) != (1, 1):
            wide, long, neck = (
                float(u if v is None else v) for v, u in ((headwidth, 3), (headlength, 5), (headaxislength, 4.5))
            )
            first["head"] = (wide, long, neck, float(minshaft * long - long), float(minlength))
        unit = scale_units or units
        if scale is not None:
            size, unit = (
                (float(scale) * self.figure._root.dpi, "inches") if unit in ("dots", "dot") else (float(scale), unit)
            )
            first["length"] = (unit, size)
        elif scale_units == "xy":
            first["length"] = ("xy", 1.0)
        if "width" in look:
            look["width"] = (look["width"], units)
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
        if arrowstyle not in ("-|>", "->", "-"):
            raise NotImplementedError("the heads of streams are '-|>' or '->', or '-' for none")
        first = {"heads": 0 if arrowstyle == "-" else int(num_arrows), "head_size": float(arrowsize)}
        first["open_heads"] = arrowstyle == "->"
        if _is_grid(color):
            first["numbers"], color = matrix(color, "color"), None
        if _is_grid(linewidth):
            first["widths"], linewidth = matrix(linewidth, "linewidth"), None
        given = {"color": color, "linewidth": linewidth, "cmap": cmap, "norm": norm, "zorder": zorder} | given
        own = ("numbers", "widths", "heads", "head_size")
        look = take("streamplot", given, {k: v for k, v in LineCollection._keys.items() if k not in own})
        # Grids that are written in full have the same row, or the same column, over and over.
        x, y = rows_of_numbers(x), rows_of_numbers(y)
        x, y = x[0] if x.ndim == 2 else x, y[:, 0] if y.ndim == 2 else y
        density = [float(d) for d in density] if many(density) else [float(density)] * 2
        starts = None if start_points is None else [[float(v) for v in p] for p in start_points]
        index = self.figure._core.streams(
            self._index,
            numbers(x),
            numbers(y),
            matrix(u, "u"),
            matrix(v, "v"),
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
        return colorbar(self.figure, mappable or self._last_mappable(), **given)


class FigureFields:
    """What `Figure` has for them."""

    def colorbar(self, mappable, cax=None, ax=None, **given):
        """A bar that says which colour is which number.

        It stands beside the chart of `mappable`, beside the charts `ax`, or fills the chart `cax`. `location` is the side:
        "right", "left", "top" or "bottom". `fraction`, `pad` and `aspect` change nothing: the bar is as long as the charts
        unless `shrink` says otherwise, and close to them.
        """
        return colorbar(self, mappable, cax, ax, **given)


MIXINS = [Fields]
FIGURE_MIXINS = [FigureFields, Images]
PYPLOT = [
    "clabel",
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
