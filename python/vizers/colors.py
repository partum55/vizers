"""Colour maps and norms, with the names of `matplotlib.colors`."""

import math

from . import _vizers
from ._data import many, numbers


def to_rgba(color):
    """A colour as red, green, blue and alpha from 0 to 1."""
    return tuple(v / 255 for v in _vizers.color_parts(color if isinstance(color, str) else tuple(map(float, color))))


class Colormap:
    """Colours from the lowest number to the highest. Called with numbers from 0 to 1, it gives their colours."""

    def __init__(self, name, colors, under=None, over=None, bad=None):
        self.name, self._colors = name, [to_rgba(c) for c in colors]
        if not self._colors:
            raise ValueError("a colour map needs at least one colour")
        self._under, self._over, self._bad = (None if c is None else to_rgba(c) for c in (under, over, bad))

    @property
    def N(self):
        return len(self._colors)

    def __call__(self, x):
        if many(x):
            return [self(v) for v in (x.tolist() if hasattr(x, "tolist") else x)]
        if math.isnan(x):
            return self._bad or (0.0, 0.0, 0.0, 0.0)
        i = x if isinstance(x, int) else self.N - 1 if x == 1 else int(x * self.N // 1)
        if i < 0:
            return self._under or self._colors[0]
        return self._colors[i] if i < self.N else self._over or self._colors[-1]

    def __eq__(self, other):
        return isinstance(other, Colormap) and self._parts() == other._parts()

    __hash__ = None

    def _parts(self):
        return self.name, self._colors, [self._under, self._over, self._bad]

    def reversed(self, name=None):
        name = name or (self.name[:-2] if self.name.endswith("_r") else f"{self.name}_r")
        return Colormap(name, self._colors[::-1], self._over, self._under, self._bad)

    def resampled(self, lutsize):
        """The same map in this many steps."""
        steps = [self(i / max(lutsize - 1, 1)) for i in range(lutsize)]
        return Colormap(self.name, steps, self._under, self._over, self._bad)

    def with_extremes(self, *, bad=None, under=None, over=None):
        """The same map with other colours for gaps, and for values below and above the limits."""
        new = (under or self._under, over or self._over, bad or self._bad)
        return Colormap(self.name, self._colors, *new)


class ListedColormap(Colormap):
    """These colours, with sharp steps between them."""

    def __init__(self, colors, name="from_list"):
        super().__init__(name, [colors] if isinstance(colors, str) else colors)


class LinearSegmentedColormap(Colormap):
    """A map that blends from each colour to the next."""

    def __init__(self, *_, **__):
        raise NotImplementedError("vizers makes these maps with LinearSegmentedColormap.from_list(name, colors)")

    @staticmethod
    def from_list(name, colors, N=256):
        """`colors` are colours that are evenly apart, or pairs of a place from 0 to 1 and a colour."""
        colors = list(colors)
        if colors and not isinstance(colors[0], str) and len(colors[0]) == 2:
            places, colors = zip(*colors)
        else:
            places = [i / max(len(colors) - 1, 1) for i in range(len(colors))]
        if not colors or places[0] != 0 or (len(places) > 1 and places[-1] != 1) or list(places) != sorted(places):
            raise ValueError("the places of the colours go up from 0 to 1")
        colors, steps, k = [to_rgba(c) for c in colors], [], 0
        for i in range(N):
            t = i / max(N - 1, 1)
            while k + 2 < len(places) and t > places[k + 1]:
                k += 1
            after = min(k + 1, len(places) - 1)
            part = min((t - places[k]) / ((places[after] - places[k]) or 1), 1.0)
            steps.append(tuple(a + (b - a) * part for a, b in zip(colors[k], colors[after])))
        return Colormap(name, steps)


class _Colormaps:
    """The built-in colour maps by name: `colormaps["viridis"]`. With `_r` at its end a name is the map turned round."""

    def __getitem__(self, name):
        try:
            return Colormap(name, [tuple(v / 255 for v in c) for c in _vizers.map_colors(name)])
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
    if isinstance(cmap, str):
        return cmap
    if isinstance(cmap, Colormap):
        return cmap._parts()
    if callable(cmap) and hasattr(cmap, "N"):
        colors = [tuple(map(float, cmap(i))) for i in range(cmap.N)]
        beyond = [tuple(map(float, cmap(v))) for v in (-0.5, 1.5, float("nan"))]
        return str(getattr(cmap, "name", "")), colors, beyond
    raise TypeError("a colour map is a name, or a Colormap")


class Normalize:
    """Evenly from `vmin` to `vmax`, which follow the data where they are `None`."""

    _kind, _numbers = "linear", ()

    def __init__(self, vmin=None, vmax=None, clip=False):
        self.vmin, self.vmax, self.clip = vmin, vmax, clip

    def _parts(self):
        low, high = (None if v is None else float(v) for v in (self.vmin, self.vmax))
        return self._kind, [float(v) for v in self._numbers], low, high, bool(self.clip)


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
        # matplotlib's linscale is this many decades, longer by the part of one that the curve below the threshold takes.
        self._numbers = (linthresh, linscale / (1 - 1 / base))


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
