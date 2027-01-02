"""Charts for presentations behind matplotlib's names: `import vizers.pyplot as plt`."""

from . import (
    _frames,
    animation,
    art3d,
    axes,
    cm,
    collections,
    colors,
    dates,
    figure,
    gridspec,
    image,
    lines,
    patches,
    pyplot,
    style,
    ticker,
    tri,
)
from ._figure import Axes, Figure
from ._settings import (
    Cycler,
    RcParams,
    cycler,
    rc,
    rc_context,
    rc_file,
    rc_params_from_file,
    rcdefaults,
    rcParams,
    rcParamsDefault,
)  # fmt: skip
from ._show import backend as get_backend
from ._vizers import __version__
from .colors import color_sequences, colormaps
from .pyplot import switch_backend as use

_frames.to_all()

__all__ = [
    "Axes", "Cycler", "Figure", "RcParams", "__version__", "animation", "art3d", "axes", "cm", "collections", "color_sequences", "colormaps", "colors", "cycler", "dates", "figure", "get_backend", "gridspec", "image", "lines", "patches", "pyplot", "rc", "rcParams", "rcParamsDefault", "rc_context", "rc_file", "rc_params_from_file", "rcdefaults", "style", "ticker", "tri", "use",
]  # fmt: skip
