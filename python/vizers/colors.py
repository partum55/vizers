"""Colour maps and norms, with the names of `matplotlib.colors`."""

import math

from . import _vizers
from ._data import many, numbers, values
from ._vizers import Colormap


def to_rgba(color):
    """A colour as red, green, blue and alpha from 0 to 1."""
    return _vizers.color_parts(color if isinstance(color, str) else tuple(map(float, color)))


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

    def scaled(self):
        """Whether both limits are set."""
        return self.vmin is not None and self.vmax is not None

    def autoscale(self, A):
        """Takes both limits from numbers."""
        self.vmin = self.vmax = None
        self.autoscale_None(A)

    def autoscale_None(self, A):
        """Takes the limits that are open from numbers."""
        data = [v for v in values(A).reshape(-1).tolist() if math.isfinite(v)]
        if data:
            self.vmin = min(data) if self.vmin is None else self.vmin
            self.vmax = max(data) if self.vmax is None else self.vmax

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
