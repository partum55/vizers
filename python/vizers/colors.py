"""Colour maps and norms, with the names of `matplotlib.colors`."""

import numers as nm

from . import _vizers
from ._data import colors, many, numbers, values
from ._vizers import Colormap


def to_rgba(c, alpha=None):
    """A colour as red, green, blue and alpha from 0 to 1. `"C1"` is the second of the style that new figures have."""
    from . import _settings

    if isinstance(c, tuple) and len(c) == 2 and isinstance(c[0], (str, tuple, list)):  # a colour with its alpha
        c, alpha = c[0], c[1] if alpha is None else alpha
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


# The names that colours have, in the groups of matplotlib.
_NAMES = {name: f"#{rgb:06x}" for name, rgb in _vizers.COLOR_NAMES}
BASE_COLORS = {name: to_rgb(name) for name in "bgrcmykw"}
TABLEAU_COLORS = {
    f"tab:{name}": _NAMES[f"tab:{name}"]
    for name in ("blue", "orange", "green", "red", "purple", "brown", "pink", "gray", "olive", "cyan")
}
CSS4_COLORS = {name: rgb for name, rgb in _NAMES.items() if len(name) > 1 and ":" not in name}


class _Sequences:
    """Colours for kinds and not for numbers, by the name of their map: `color_sequences["tab10"]`."""

    _names = tuple(
        n for n in _vizers.COLORMAPS if n[0].isupper() and n[-1] in "1238t" or n.startswith(("tab", "okabe"))
    )

    def __getitem__(self, name):
        if name not in self._names:
            raise KeyError(name)
        return [c[:3] for c in Colormap.named(name).colors]

    def __iter__(self):
        return iter(self._names)

    def __len__(self):
        return len(self._names)

    def __contains__(self, name):
        return name in self._names


color_sequences = _Sequences()


class ListedColormap(Colormap):
    """These colours, with sharp steps between them."""

    def __new__(cls, colors, name="from_list"):
        return super().__new__(cls, name, [colors] if isinstance(colors, str) else list(colors))


class LinearSegmentedColormap(Colormap):
    """A map that blends from each colour to the next."""

    def __new__(cls, *_, **__):
        raise NotImplementedError("vizers makes these maps with LinearSegmentedColormap.from_list(name, colors)")

    @staticmethod
    def from_list(name, colors, N=256):
        """`colors` are colours that are evenly apart, or pairs of a place from 0 to 1 and a colour."""
        colors = list(colors)
        if not colors or isinstance(colors[0], str) or len(colors[0]) != 2:
            colors = [(i / max(len(colors) - 1, 1), c) for i, c in enumerate(colors)]
        return Colormap.through(name, colors, N)


class _Colormaps:
    """The built-in colour maps by name: `colormaps["viridis"]`. With `_r` at its end a name is the map turned round."""

    def __getitem__(self, name):
        try:
            return Colormap.named(name)
        except ValueError as e:
            raise KeyError(str(e)) from None

    def __iter__(self):
        return (name + end for name in _vizers.COLORMAPS for end in ("", "_r"))

    def __len__(self):
        return 2 * len(_vizers.COLORMAPS)

    def __contains__(self, name):
        return name in iter(self)

    def __getattr__(self, name):  # plt.cm.viridis
        try:
            return self[name]
        except KeyError as e:
            raise AttributeError(*e.args) from None


colormaps = _Colormaps()


def get_cmap(name="viridis", lut=None):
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

    _kind, _numbers = "linear", ()

    def __init__(self, vmin=None, vmax=None, clip=False):
        self.vmin, self.vmax, self.clip = vmin, vmax, clip

    def _parts(self):
        low, high = (None if v is None else float(v) for v in (self.vmin, self.vmax))
        return self._kind, [float(v) for v in self._numbers], low, high, bool(self.clip)

    def __call__(self, value):
        """Where numbers are on a map, from 0 to 1. Limits that are open are taken from them."""
        return self._map(value, False)

    def inverse(self, value):
        """The numbers that are at these places. Limits that are open are 0 and 1."""
        return self._map(value, True)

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

    `ncolors` changes nothing: vizers counts the colours itself.
    """

    _kind = "bands"

    def __init__(self, boundaries, ncolors=None, clip=False, *, extend="neither"):
        if extend != "neither":
            raise NotImplementedError("vizers has BoundaryNorm with extend='neither' only")
        super().__init__(None, None, clip)
        self._numbers = tuple(numbers(boundaries).tolist())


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


def norm_parts(norm, vmin, vmax):
    """A norm with limits as the core takes it, or `None` if nothing was asked for."""
    if norm is None and vmin is None and vmax is None:
        return None
    if isinstance(norm, str):
        if norm not in _NAMES:
            raise ValueError(f"{norm!r} is not a norm of vizers: take 'linear', 'log' or one of vizers.colors")
        norm = _NAMES[norm]()
    elif norm is not None and (vmin is not None or vmax is not None):
        raise ValueError("give vmin and vmax to the norm, or no norm")
    elif norm is not None and not isinstance(norm, Normalize):
        raise TypeError("a norm is 'linear', 'log', or one of those in vizers.colors")
    kind, parts, low, high, clip = (norm or Normalize())._parts()
    return kind, parts, low if vmin is None else float(vmin), high if vmax is None else float(vmax), clip
