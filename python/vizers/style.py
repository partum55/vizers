"""Which style new figures take: a built-in one, or one of your own from a file that Rust reads too."""

import os
import warnings
from collections.abc import Mapping
from contextlib import contextmanager

from . import _vizers
from ._settings import RcParams, rcParams


def _warn(name, lacking):
    if lacking:
        warnings.warn(f"vizers leaves out of {os.fspath(name)!r}: {'; '.join(lacking)}", stacklevel=3)


def use(style):
    """Takes a style for all new figures: a name, the path of a `.mplstyle` file, a dict of settings such as
    `{"base": "dark", "axes.titlesize": "x-large"}`, or a list of these.

    `"default"` takes back all settings. Your own styles are files `name.mplstyle` in the folders that `folders()` names.
    The names of matplotlib's styles, such as `"ggplot"`, give their colours and what is behind the data.
    """
    styles = [style] if isinstance(style, (str, os.PathLike, Mapping)) else style
    new = rcParams._core.copy()
    for one in styles:
        new.use_style(one)
    rcParams._core = new


@contextmanager
def context(style, after_reset=False):
    """Takes a style for the figures made inside a `with` block."""
    before = rcParams._core
    try:
        if after_reset:
            rcParams._core = _vizers.Settings()
        use(style)
        yield
    finally:
        rcParams._core = before


def folders():
    """Where your own styles are looked for. The variable `VIZERS_STYLES` adds more."""
    return _vizers.style_folders()


def reload_library():
    """Does nothing: the files are read when a style is asked for."""


def _library():
    library = {}
    for name in [*_vizers.style_names(), *_vizers.their_styles()]:
        library[name] = RcParams()
        library[name]._core.use_style(name)
    return library


def __getattr__(name):
    if name == "available":
        return _vizers.style_names()
    if name == "library":
        return _library()
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}")
