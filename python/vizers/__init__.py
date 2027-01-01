"""Charts for presentations behind matplotlib's names: `import vizers.pyplot as plt`."""

from . import animation, colors, pyplot, style, tri
from ._figure import Axes, Figure
from ._vizers import __version__
from .colors import colormaps

__all__ = ["Axes", "Figure", "__version__", "animation", "colormaps", "colors", "pyplot", "style", "tri"]
