"""Charts for presentations behind matplotlib's names: `import vizers.pyplot as plt`."""

from . import animation, cm, colors, image, lines, patches, pyplot, style, tri
from ._figure import Axes, Figure
from ._vizers import __version__
from .colors import colormaps

__all__ = [
    "Axes", "Figure", "__version__", "animation", "cm", "colormaps", "colors", "image", "lines", "patches", "pyplot", "style", "tri",
]  # fmt: skip
