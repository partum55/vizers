"""Charts for presentations behind matplotlib's names: `import vizers.pyplot as plt`."""

from . import animation, art3d, cm, collections, colors, image, lines, patches, pyplot, style, tri
from ._figure import Axes, Figure
from ._vizers import __version__
from .colors import colormaps

__all__ = [
    "Axes", "Figure", "__version__", "animation", "art3d", "cm", "collections", "colormaps", "colors", "image", "lines", "patches", "pyplot", "style", "tri",
]  # fmt: skip
