"""Charts for presentations behind matplotlib's names: `import vizers.pyplot as plt`."""

from . import colors, pyplot, style
from ._figure import Axes, Figure
from ._vizers import __version__
from .colors import colormaps

__all__ = ["Axes", "Figure", "__version__", "colormaps", "colors", "pyplot", "style"]
