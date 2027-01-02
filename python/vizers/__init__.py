"""Charts for presentations behind matplotlib's names: `import vizers.pyplot as plt`."""

from . import (
    animation,
    art3d,
    axes,
    axes_grid1,
    axis,
    axisartist,
    cbook,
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
    layout_engine,
    legend,
    legend_handler,
    lines,
    markers,
    mplot3d,
    offsetbox,
    patches,
    path,
    patheffects,
    projections,
    pyplot,
    spines,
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
from .cbook import get_data_path
from .colors import color_sequences, colormaps
from .pyplot import switch_backend as use

__all__ = [
    "Axes", "Cycler", "Figure", "RcParams", "__version__", "animation", "art3d", "axes", "axes_grid1", "axis", "axisartist", "cbook", "cm", "collections", "color_sequences", "colorizer", "colormaps", "colors", "cycler", "dates", "figure", "font_manager", "ft2font", "get_backend", "get_data_path", "gridspec", "image", "layout_engine", "legend", "legend_handler", "lines", "markers", "mplot3d", "offsetbox", "patches", "path", "patheffects", "projections", "pyplot", "rc", "rcParams", "rcParamsDefault", "rc_context", "rc_file", "rc_params_from_file", "rcdefaults", "spines", "style", "text", "textpath", "ticker", "transforms", "tri", "use",
]  # fmt: skip
