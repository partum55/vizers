"""Charts for presentations behind matplotlib's names: `import vizers.pyplot as plt`."""

from . import (
    animation,
    art3d,
    axes,
    cm,
    collections,
    colorizer,
    colors,
    dates,
    figure,
    font_manager,
    ft2font,
    gridspec,
    image,
    legend,
    legend_handler,
    lines,
    markers,
    offsetbox,
    patches,
    path,
    patheffects,
    pyplot,
    style,
    text,
    textpath,
    ticker,
    transforms,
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

__all__ = [
    "Axes", "Cycler", "Figure", "RcParams", "__version__", "animation", "art3d", "axes", "cm", "collections", "color_sequences", "colorizer", "colormaps", "colors", "cycler", "dates", "figure", "font_manager", "ft2font", "get_backend", "gridspec", "image", "legend", "legend_handler", "lines", "markers", "offsetbox", "patches", "path", "patheffects", "pyplot", "rc", "rcParams", "rcParamsDefault", "rc_context", "rc_file", "rc_params_from_file", "rcdefaults", "style", "text", "textpath", "ticker", "transforms", "tri", "use",
]  # fmt: skip
