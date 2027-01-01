"""Charts for presentations behind matplotlib's names: `import vizers.pyplot as plt`."""

from . import animation, pyplot, style
from ._figure import Axes, Figure
from ._vizers import __version__

__all__ = ["Axes", "Figure", "__version__", "animation", "pyplot", "style"]
