"""Maps of the whole earth: Aitoff, Hammer, Lambert and Mollweide. The core draws them."""

import math

from . import _vizers, ticker
from ._axis import Spine
from .path import Path
from .transforms import Transform


class _MapTransform(Transform):
    """From longitudes and latitudes in radians to a map."""

    _map = None

    def __init__(self, resolution=None):
        super().__init__()
        self._node = _vizers.Transform.globe(self._map, (0.0, 0.0))


class ThetaFormatter(ticker.Formatter):
    """Radians as degrees, rounded to a multiple of `round_to`."""

    def __init__(self, round_to=1.0):
        self._round_to = round_to

    def __call__(self, x, pos=None):
        return f"{round(math.degrees(x) / self._round_to) * self._round_to:0.0f}°"


class GeoAxes:
    """A map of the whole earth: `x` is a longitude and `y` a latitude, both in radians."""

    _middle = (0.0, 0.0)
    ThetaFormatter = ThetaFormatter

    def _begin(self):
        self.figure._core.globe(self._index, self.name, self._middle)
        super()._begin()

    def _ground_path(self):
        return Path.circle((0.5, 0.5), 0.5)

    def _gen_axes_spines(self):
        return {"geo": Spine.circular_spine(self, (0.5, 0.5), 0.5)}

    def set_xlim(self, *args, **kwargs):
        raise TypeError("a map shows the whole earth: its limits can't be changed")

    set_ylim = set_xbound = set_ybound = set_xlim

    def set_xscale(self, value, **_):
        if value != "linear":
            raise NotImplementedError("a map has no scale")

    set_yscale = set_xscale

    def _every(self, axis, whole, degrees):
        """Lines every so many degrees, without those at both ends, which are the line around the map."""
        degrees = float(degrees)
        count = math.ceil(whole / degrees - 1e-9)
        at = [math.radians(-whole / 2 + k * degrees) for k in range(1, count)]
        axis.set_major_locator(ticker.FixedLocator(at))
        axis.set_major_formatter(ThetaFormatter(degrees))

    def set_longitude_grid(self, degrees):
        """A meridian every so many degrees."""
        self._every(self.xaxis, 360.0, degrees)

    def set_latitude_grid(self, degrees):
        """A parallel every so many degrees."""
        self._every(self.yaxis, 180.0, degrees)

    def set_longitude_grid_ends(self, degrees):
        """The latitudes, north and south, that the meridians go to."""
        ends = math.radians(degrees)
        self.figure._core.set_grid_ends(self._index, (-ends, ends))

    def get_data_ratio(self):
        return 1.0

    def format_coord(self, x, y):
        lon, lat = (round(math.degrees(v)) for v in (x, y))
        return f"{abs(lat)}°{'S' if lat < 0 else 'N'}, {abs(lon)}°{'W' if lon < 0 else 'E'}"


class AitoffAxes(GeoAxes):
    """A map on which distances along the equator and the meridian in the middle are true."""

    name = "aitoff"

    class AitoffTransform(_MapTransform):
        """From longitudes and latitudes to the map of Aitoff."""

        _map = "aitoff"


class HammerAxes(GeoAxes):
    """A map on which areas are true."""

    name = "hammer"

    class HammerTransform(_MapTransform):
        """From longitudes and latitudes to the map of Hammer."""

        _map = "hammer"


class MollweideAxes(GeoAxes):
    """A map on which areas are true and the parallels straight."""

    name = "mollweide"

    class MollweideTransform(_MapTransform):
        """From longitudes and latitudes to the map of Mollweide."""

        _map = "mollweide"


class LambertAxes(GeoAxes):
    """A round map on which areas are true, seen from above a place."""

    name = "lambert"
    _own = ("center_longitude", "center_latitude")

    class LambertTransform(_MapTransform):
        """From longitudes and latitudes to the map of Lambert."""

        _map = "lambert"

        def __init__(self, center_longitude=0.0, center_latitude=0.0, resolution=None):
            Transform.__init__(self)
            self._node = _vizers.Transform.globe("lambert", (float(center_longitude), float(center_latitude)))

    def __init__(self, figure, index, center_longitude=0.0, center_latitude=0.0):
        self._middle = (float(center_longitude), float(center_latitude))
        super().__init__(figure, index)


class PolarTransform(Transform):
    """From an angle in radians and a distance from the middle to `x` and `y`."""

    def __init__(self, axis=None, use_rmin=True, *, scale_transform=None, **_):
        super().__init__()
        if axis is not None or scale_transform is not None:
            raise NotImplementedError(
                "vizers has this transform by itself, and not for one chart: leave its arguments out"
            )
        self._node = _vizers.Transform.polar()


class InvertedPolarTransform(Transform):
    """The way back."""

    def __init__(self, axis=None, use_rmin=True, **_):
        super().__init__()
        self._node = PolarTransform(axis)._node.inverse()

    def inverted(self):
        return PolarTransform()


MIXINS, PYPLOT = [], []
PROJECTIONS = {cls.name: cls for cls in (AitoffAxes, HammerAxes, LambertAxes, MollweideAxes)}
