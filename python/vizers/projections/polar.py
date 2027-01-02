"""The names of `matplotlib.projections.polar`."""

from .._figure import _KINDS
from .._globe import InvertedPolarTransform, PolarTransform

__all__ = ["InvertedPolarTransform", "PolarAxes", "PolarTransform"]

PolarAxes = _KINDS["polar"]
PolarAxes.PolarTransform, PolarAxes.InvertedPolarTransform = PolarTransform, InvertedPolarTransform
