"""Colour maps and norms, with the names of `matplotlib.colors`."""

import bisect
import math
from collections.abc import Mapping

import numers as nm

from . import _vizers
from ._data import colors, many, numbers, values
from ._vizers import Colormap


def to_rgba(c, alpha=None):
    """A colour as red, green, blue and alpha from 0 to 1. `"C1"` is the second of the style that new figures have."""
    from . import _settings

    if isinstance(c, tuple) and len(c) == 2 and isinstance(c[0], (str, tuple, list)):  # a colour with its alpha
        c, alpha = c[0], c[1] if alpha is None else alpha
    if alpha is not None and not 0 <= alpha <= 1:
        raise ValueError(f"alpha is from 0 to 1, and not {alpha}")
    if isinstance(c, (int, float)):
        raise TypeError(f"{c!r} is not a colour; a grey is a string, such as '0.5'")
    found = _vizers.color_in(c if isinstance(c, str) else tuple(map(float, c)), _settings.rcParams._core)
    return found if alpha is None or isinstance(c, str) and c.lower() == "none" else (*found[:3], float(alpha))


def to_rgb(c):
    """A colour as red, green and blue from 0 to 1."""
    return to_rgba(c)[:3]


def to_hex(c, keep_alpha=False):
    """A colour as `"#2a78d6"`, or as `"#2a78d680"` with its alpha."""
    return "#" + "".join(f"{round(v * 255):02x}" for v in to_rgba(c)[: 4 if keep_alpha else 3])


def _mapped(cmap, x, alpha=None, bytes=False):
    """What calling a map gives."""
    data = None
    if hasattr(x, "mask") and hasattr(x, "filled"):
        x = values(x)  # what is hidden is a gap
    if isinstance(x, (bool, int)):
        rows = cmap.colors_of([float(x)], True)
    elif isinstance(x, float) or not many(x):
        rows = cmap.colors_of([float(x)], getattr(getattr(x, "dtype", None), "kind", "f") in "iu")
    else:
        found = nm.asarray(x)
        data = values(found)
        whole = getattr(found.dtype, "kind", "f") in "iub"
        rows = nm.frombuffer(cmap.bytes_of(numbers(data), whole), dtype=nm.float64).reshape((*data.shape, 4)).copy()
    if data is None:
        row = rows[0] if alpha is None else (*rows[0][:3], float(alpha))
        return tuple(round(v * 255) for v in row) if bytes else row
    if alpha is not None:
        rows[..., 3] = nm.broadcast_to(nm.asarray(alpha, dtype=nm.float64), data.shape)
    return (rows * 255).round().astype(nm.uint8) if bytes else rows


def to_rgba_array(c, alpha=None):
    """Colours as rows of red, green, blue and alpha."""
    one, each = colors([c] if isinstance(c, str) and c.lower() != "none" else [] if isinstance(c, str) else c)
    rows = [to_rgba(v, alpha) for v in (each if each is not None else [one] if one else [])]
    return numbers([v for row in rows for v in row]).reshape(len(rows), 4) if rows else nm.zeros((0, 4))


def is_color_like(c):
    try:
        to_rgba(c)
    except (TypeError, ValueError):
        return False
    return True


def same_color(c1, c2):
    one, other = to_rgba_array(c1).tolist(), to_rgba_array(c2).tolist()
    if len(one) != len(other):
        raise ValueError("there are more colours on one side than on the other")
    return one == other


def rgb_to_hsv(arr):
    """Hue, saturation and value, all from 0 to 1, of red, green and blue in the last direction of an array."""
    return _hsv(arr, False)


def hsv_to_rgb(hsv):
    """Red, green and blue of hue, saturation and value in the last direction of an array."""
    return _hsv(hsv, True)


def _hsv(data, back):
    data = values(data)
    if data.shape[-1] != 3:
        raise ValueError(f"the last direction has three numbers, not {data.shape[-1]}")
    flat = data.reshape(-1)
    if flat.size and not (float(flat.min()) >= 0 and float(flat.max()) <= 1):
        raise ValueError("these numbers are from 0 to 1")
    return numbers(_vizers.hsv(flat, back)).reshape(data.shape)


class LightSource:
    """Light on heights, from `azdeg` degrees from the north with the clock and `altdeg` above the ground: for the shadows of a
    map, or as `lightsource` of a chart in space."""

    def __init__(self, azdeg=315, altdeg=45, hsv_min_val=0, hsv_max_val=1, hsv_min_sat=1, hsv_max_sat=0):
        self.azdeg, self.altdeg = azdeg, altdeg
        self.hsv_min_val, self.hsv_max_val = hsv_min_val, hsv_max_val
        self.hsv_min_sat, self.hsv_max_sat = hsv_min_sat, hsv_max_sat

    @property
    def _lamp(self):
        return float(self.azdeg), float(self.altdeg)

    @property
    def direction(self):
        """The way to the lamp: east, north and up."""
        return numbers(_vizers.lamp_direction(self._lamp))

    def hillshade(self, elevation, vert_exag=1, dx=1, dy=1, fraction=1.0):
        """How light heights are, from 0 to 1. The first row is in the north, and columns are `dx` apart and rows `dy`."""
        heights = values(elevation)
        if heights.ndim != 2:
            raise ValueError("the heights have rows and columns")
        steps = float(dx), float(dy)
        lit = _vizers.hillshade(self._lamp, numbers(heights), *heights.shape, float(vert_exag), steps, float(fraction))
        return numbers(lit).reshape(heights.shape)

    def shade_normals(self, normals, fraction=1.0):
        """How light surfaces are that face these ways, which are the last direction of an array."""
        normals = values(normals)
        lit = _vizers.shade_normals(self._lamp, numbers(normals), float(fraction))
        return numbers(lit).reshape(normals.shape[:-1])

    def shade(
        self, data, cmap, norm=None, blend_mode="overlay", vmin=None, vmax=None, vert_exag=1, dx=1, dy=1, fraction=1,
        **given,
    ):  # fmt: skip
        """The colours that `cmap` gives to heights, with the light on them: rows of red, green, blue and alpha for `imshow`."""
        data = values(data)
        norm = Normalize(vmin, vmax) if norm is None else norm
        norm.autoscale_None(data)
        flat = [float(v) for v in values(norm(data)).reshape(-1).tolist()]
        rgba = numbers([p for v in get_cmap(cmap)(flat) for p in v]).reshape((*data.shape, 4))
        lit = self.shade_rgb(rgba[..., :3], data, fraction, blend_mode, vert_exag, dx, dy, **given)
        return nm.concatenate([lit, rgba[..., 3:]], axis=-1)

    def shade_rgb(
        self, rgb, elevation, fraction=1.0, blend_mode="hsv", vert_exag=1, dx=1, dy=1, **given
    ):  # fmt: skip
        """A picture of red, green and blue from 0 to 1 with the light on heights of the same size. `blend_mode` is "hsv",
        "soft", "overlay", or a function of the picture and the light."""
        rgb = values(rgb)[..., :3]
        light = self.hillshade(elevation, vert_exag, dx, dy, fraction)
        if light.shape != rgb.shape[:2]:
            raise ValueError("the picture and the heights are not of one size")
        if callable(blend_mode):
            return blend_mode(rgb, light.reshape((*light.shape, 1)), **given)
        if blend_mode == "hsv":
            return self.blend_hsv(rgb, light, **given)
        if given:
            raise TypeError(f"{blend_mode!r} takes no {', '.join(given)}")
        return self._blend(rgb, light, blend_mode)

    def _blend(self, rgb, intensity, how, ends=((0.0, 1.0), (1.0, 0.0))):
        rgb = values(rgb)[..., :3]
        return numbers(_vizers.blend_light(numbers(rgb), numbers(intensity), how, ends)).reshape(rgb.shape)

    def blend_hsv(self, rgb, intensity, hsv_max_sat=None, hsv_max_val=None, hsv_min_val=None, hsv_min_sat=None):
        """Colours that go towards a value and a saturation in the light, and towards others in the dark."""
        either = lambda own, name: float(getattr(self, name) if own is None else own)
        ends = (
            (either(hsv_min_val, "hsv_min_val"), either(hsv_max_val, "hsv_max_val")),
            (either(hsv_min_sat, "hsv_min_sat"), either(hsv_max_sat, "hsv_max_sat")),
        )
        return self._blend(rgb, intensity, "hsv", ends)

    def blend_soft_light(self, rgb, intensity):
        return self._blend(rgb, intensity, "soft")

    def blend_overlay(self, rgb, intensity):
        """Dark colours get darker in the dark, and light ones lighter in the light."""
        return self._blend(rgb, intensity, "overlay")


# The names that colours have, in the groups of matplotlib.
_NAMES = {name: f"#{rgb:06x}" for name, rgb in _vizers.COLOR_NAMES}
BASE_COLORS = {name: to_rgb(name) for name in "bgrcmykw"}
TABLEAU_COLORS = {
    f"tab:{name}": _NAMES[f"tab:{name}"]
    for name in ("blue", "orange", "green", "red", "purple", "brown", "pink", "gray", "olive", "cyan")
}
CSS4_COLORS = {name: rgb for name, rgb in _NAMES.items() if len(name) > 1 and ":" not in name}
XKCD_COLORS = {name: rgb for name, rgb in _NAMES.items() if name.startswith("xkcd:")}


class _Sequences(Mapping):
    """Colours for kinds and not for numbers, by their names: `color_sequences["tab10"]`."""

    # Most are maps too; the last three are the cycles of styles.
    _maps = ("tab10", "tab20", "tab20b", "tab20c", "Pastel1", "Pastel2", "Paired", "Accent", "okabe_ito", "Dark2")
    _maps += ("Set1", "Set2", "Set3")
    _styles = ("petroff6", "petroff8", "petroff10")

    def __init__(self):
        self._own = {}

    def __getitem__(self, name):
        if name in self._own:
            return list(self._own[name])
        if name in self._maps:
            return [c[:3] for c in Colormap.named(name).colors]
        if name in self._styles:
            settings = _vizers.Settings()
            settings.use_style(name)
            return [to_rgb(c) for c in settings.get("axes.prop_cycle")["color"]]
        raise KeyError(name)

    def __iter__(self):
        return iter((*self._maps, *self._styles, *self._own))

    def __len__(self):
        return len(self._maps) + len(self._styles) + len(self._own)

    def register(self, name, color_list):
        """Gives a name to a list of colours."""
        if name in (*self._maps, *self._styles):
            raise ValueError(f"{name!r} is a list of colours already")
        self._own[name] = [to_rgba(c) if isinstance(c, str) else tuple(c) for c in color_list]

    def unregister(self, name):
        if name in (*self._maps, *self._styles):
            raise ValueError(f"{name!r} is built in")
        self._own.pop(name, None)


color_sequences = _Sequences()


class ListedColormap(Colormap):
    """These colours, with sharp steps between them."""

    def __new__(cls, colors, name="from_list", *, bad=None, under=None, over=None):
        made = super().__new__(cls, name, [colors] if isinstance(colors, str) else list(colors))
        return made.with_extremes(bad=bad, under=under, over=over) if (bad, under, over) != (None,) * 3 else made

    def __init__(self, *_, **__):
        pass


class LinearSegmentedColormap(Colormap):
    """A map that blends from each colour to the next.

    `segmentdata` has "red", "green", "blue" and, if there is one, "alpha": rows of a place from 0 to 1, what the part comes to
    there, and what it goes on from; or a function of the place.
    """

    def __new__(cls, name, segmentdata, N=256, gamma=1.0, *, bad=None, under=None, over=None):
        def turns(key):
            part = segmentdata.get(key, ((0, 1, 1), (1, 1, 1))) if key == "alpha" else segmentdata[key]
            if callable(part):
                places = [(i / (N - 1)) ** gamma for i in range(N)]
                return [(t, v, v) for t, v in zip(places, map(float, numbers(part(numbers(places)))))]
            return [tuple(float(v) for v in row) for row in part]

        found = Colormap.by_parts(name, tuple(map(turns, ("red", "green", "blue", "alpha"))), int(N), float(gamma))
        return found.with_extremes(bad=bad, under=under, over=over)

    @staticmethod
    def from_list(name, colors, N=256, gamma=1.0, *, bad=None, under=None, over=None):
        """`colors` are colours that are evenly apart, or pairs of a place from 0 to 1 and a colour."""
        colors = list(colors)
        if not colors or isinstance(colors[0], str) or len(colors[0]) != 2:
            colors = [(i / max(len(colors) - 1, 1), c) for i, c in enumerate(colors)]
        if gamma != 1:
            places, parts = zip(*((float(t), to_rgba(c)) for t, c in colors))
            rows = [[(t, p[i], p[i]) for t, p in zip(places, parts)] for i in range(4)]
            found = Colormap.by_parts(name, tuple(rows), N, float(gamma))
        else:
            found = Colormap.through(name, colors, N)
        return found.with_extremes(bad=bad, under=under, over=over)


class _Colormaps:
    """The built-in colour maps by name: `colormaps["viridis"]`. With `_r` at its end a name is the map turned round."""

    def __getitem__(self, name):
        try:
            return Colormap.named(name)
        except ValueError as e:
            raise KeyError(str(e)) from None

    def __iter__(self):
        yield from (name + end for name in _vizers.COLORMAPS for end in ("", "_r"))
        yield from _vizers.registered_colormaps()

    def __len__(self):
        return 2 * len(_vizers.COLORMAPS) + len(_vizers.registered_colormaps())

    def register(self, cmap, *, name=None, force=False):
        """Makes the name of a map lead to it, in `cmap="..."` and in the settings too."""
        get_cmap(cmap).register(name or cmap.name, force)

    def unregister(self, name):
        _vizers.unregister_colormap(name)

    def get_cmap(self, cmap):
        return get_cmap(cmap)

    def __contains__(self, name):
        return name in iter(self)

    def __getattr__(self, name):  # plt.cm.viridis
        try:
            return self[name]
        except KeyError as e:
            raise AttributeError(*e.args) from None


colormaps = _Colormaps()


def get_cmap(name=None, lut=None):
    """A map by its name, and without one that of the style. `lut` is how many steps it has."""
    if name is None:
        from ._settings import rcParams

        name = rcParams["image.cmap"]
    cmap = name if isinstance(name, Colormap) else colormaps[name]
    return cmap if lut is None else cmap.resampled(lut)


def colormap_parts(cmap):
    """A map as the core takes it. Those of matplotlib do too."""
    if isinstance(cmap, (str, Colormap)):
        return cmap
    if callable(cmap) and hasattr(cmap, "N"):
        colors = [tuple(map(float, cmap(i))) for i in range(cmap.N)]
        beyond = [tuple(map(float, cmap(v))) for v in (-0.5, 1.5, float("nan"))]
        return Colormap(str(getattr(cmap, "name", "")), colors, *beyond)
    raise TypeError("a colour map is a name, or a Colormap")


class Normalize:
    """Evenly from `vmin` to `vmax`, which follow the data where they are `None`."""

    _kind, _numbers, _users = "linear", (), ()

    def __init__(self, vmin=None, vmax=None, clip=False):
        self.vmin, self.vmax, self.clip = vmin, vmax, clip

    def __setattr__(self, name, value):
        """What is drawn with a norm follows it: `image.norm.vmax = 3`."""
        if name in ("vmin", "vmax", "clip") and self._users:
            self._change(**{name: value})
        else:
            object.__setattr__(self, name, value)

    def _change(self, **given):
        """Sets several things at once, or none if they do not go together."""
        before = {name: getattr(self, name) for name in given}
        vars(self).update(given)
        try:
            for artist in self._users:
                artist._follow(self)
        except ValueError:
            vars(self).update(before)
            raise

    def _fill(self, low, high):
        """Takes limits that are open from the data of the first that is drawn with it, as matplotlib does."""
        for name, value in (("vmin", low), ("vmax", high)):
            if getattr(self, name) is None and self._kind != "bands":  # those have their ends already
                object.__setattr__(self, name, value)

    def _parts(self):
        low, high = (None if v is None else float(v) for v in (self.vmin, self.vmax))
        return self._kind, [float(v) for v in self._numbers], low, high, bool(self.clip)

    def __call__(self, value):
        """Where numbers are on a map, from 0 to 1. Limits that are open are taken from them."""
        return self._map(value, False)

    def inverse(self, value):
        """The numbers that are at these places. Limits that are open are 0 and 1."""
        return self._map(value, True)

    def scaled(self):
        """Whether both limits are set."""
        return self.vmin is not None and self.vmax is not None

    def autoscale(self, A):
        """Takes both limits from numbers."""
        self._change(vmin=None, vmax=None)
        self.autoscale_None(A)

    def autoscale_None(self, A):
        """Takes the limits that are open from numbers."""
        data = [v for v in values(A).reshape(-1).tolist() if math.isfinite(v)]
        if data:
            low, high = (f(data) if v is None else v for f, v in ((min, self.vmin), (max, self.vmax)))
            self._change(vmin=low, vmax=high)

    def _map(self, value, back):
        data = values(value)
        found = numbers(_vizers.normed(self._parts(), data.reshape(-1), back)).reshape(data.shape)
        return found if many(value) else float(found.reshape(-1)[0])


class LogNorm(Normalize):
    """Evenly for equal ratios. Numbers that are not over zero have no colour."""

    _kind = "log"


class SymLogNorm(Normalize):
    """Logarithmic both ways, and linear between `-linthresh` and `linthresh`."""

    _kind = "symlog"

    def __init__(self, linthresh, linscale=1.0, vmin=None, vmax=None, clip=False, *, base=10):
        if base != 10:
            raise NotImplementedError("vizers has SymLogNorm with base 10 only")
        super().__init__(vmin, vmax, clip)
        self._numbers = (linthresh, linscale)


class AsinhNorm(Normalize):
    """Linear about zero and logarithmic far from it, without a corner between the two."""

    _kind = "asinh"

    def __init__(self, linear_width=1, vmin=None, vmax=None, clip=False):
        super().__init__(vmin, vmax, clip)
        self._numbers = (linear_width,)


class FuncNorm(Normalize):
    """Evenly for what a function gives. `functions` are the function and its inverse, which vizers finds by itself.

    Between the limits the function goes only up, or only down. It gets one number at a time.
    """

    _kind = "function"

    def __init__(self, functions, vmin=None, vmax=None, clip=False):
        super().__init__(vmin, vmax, clip)
        self._function, _ = functions

    def _parts(self):
        kind, _, *limits = super()._parts()
        return kind, self._function, *limits


class PowerNorm(Normalize):
    """`((value - vmin) / (vmax - vmin)) ** gamma`."""

    _kind = "power"

    def __init__(self, gamma, vmin=None, vmax=None, clip=False):
        super().__init__(vmin, vmax, clip)
        self._numbers = (gamma,)


class TwoSlopeNorm(Normalize):
    """`vcenter` is the middle of the map, and each side goes evenly to its end."""

    _kind = "two slopes"

    def __init__(self, vcenter, vmin=None, vmax=None):
        super().__init__(vmin, vmax)
        self._numbers = (vcenter,)


class CenteredNorm(Normalize):
    """`vcenter` is the middle of the map, and both sides are as steep."""

    _kind = "centered"

    def __init__(self, vcenter=0, halfrange=None, clip=False):
        low, high = (None, None) if halfrange is None else (vcenter - halfrange, vcenter + halfrange)
        super().__init__(low, high, clip)
        self._numbers = (vcenter,)


class BoundaryNorm(Normalize):
    """One colour between each two neighbours of `boundaries`, spread over the whole map.

    On a chart `ncolors` changes nothing: vizers counts the colours itself.
    """

    _kind = "bands"

    def __init__(self, boundaries, ncolors=None, clip=False, *, extend="neither"):
        if extend != "neither":
            raise NotImplementedError("vizers has BoundaryNorm with extend='neither' only")
        super().__init__(None, None, clip)
        self._numbers = tuple(numbers(boundaries).tolist())
        self._colors = None if ncolors is None else int(ncolors)

    def __call__(self, value):
        """The whole numbers of the colours of a map with `ncolors`: -1 is for what is below the boundaries, and `ncolors` for what
        is above. Without `ncolors`, places on a map from 0 to 1."""
        if self._colors is None:
            return super().__call__(value)
        if many(value):
            return values([self(v) for v in numbers(value).reshape(-1).tolist()]).astype(int)
        value, steps = float(value), len(self._numbers) - 1
        i = bisect.bisect_right(self._numbers, value) - 1
        if self.clip:
            i = min(max(i, 0), steps - 1)
        if not 0 <= i < steps:
            return -1 if i < 0 else self._colors
        return i * (self._colors - 1) // (steps - 1) if steps > 1 else (self._colors - 1) // 2


def from_levels_and_colors(levels, colors, extend="neither"):
    """A map of these colours, and a norm that gives one to each step between two levels."""
    if extend not in ("neither", "min", "max", "both"):
        raise ValueError(f"extend is 'neither', 'min', 'max' or 'both', not {extend!r}")
    levels, colors = [float(v) for v in levels], list(colors)
    below, above = extend in ("min", "both"), extend in ("max", "both")
    if len(colors) != len(levels) - 1 + below + above:
        raise ValueError(f"{len(levels)} levels with extend={extend!r} take {len(levels) - 1 + below + above} colours")
    inner = colors[below : len(colors) - above]
    cmap = ListedColormap(inner).with_extremes(under=colors[0] if below else None, over=colors[-1] if above else None)
    return cmap, BoundaryNorm(levels, len(inner))


_NAMES = {"linear": Normalize, "log": LogNorm}


def named_norm(name):
    """A norm by the name of a scale."""
    if name not in _NAMES:
        raise ValueError(f"{name!r} is not a norm of vizers: take 'linear', 'log' or one of vizers.colors")
    return _NAMES[name]()


def norm_parts(norm, vmin, vmax):
    """A norm with limits as the core takes it, or `None` if nothing was asked for."""
    if norm is None and vmin is None and vmax is None:
        return None
    if isinstance(norm, str):
        norm = named_norm(norm)
    elif norm is not None and (vmin is not None or vmax is not None):
        raise ValueError("give vmin and vmax to the norm, or no norm")
    elif norm is not None and not isinstance(norm, Normalize):
        raise TypeError("a norm is 'linear', 'log', or one of those in vizers.colors")
    kind, parts, low, high, clip = (norm or Normalize())._parts()
    return kind, parts, low if vmin is None else float(vmin), high if vmax is None else float(vmax), clip
