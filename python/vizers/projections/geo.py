"""The names of `matplotlib.projections.geo`: maps of the whole earth."""

from .._figure import _KINDS
from .._globe import GeoAxes as _Geo
from .._globe import ThetaFormatter

__all__ = ["AitoffAxes", "GeoAxes", "HammerAxes", "LambertAxes", "MollweideAxes", "ThetaFormatter"]

GeoAxes = _Geo
AitoffAxes, HammerAxes, LambertAxes, MollweideAxes = (
    _KINDS[name] for name in ("aitoff", "hammer", "lambert", "mollweide")
)
