"""Samples for legends with matplotlib's name: `legend(handles=[Patch(color="C0", label="here")])`."""

from ._marks import patch as _patch

__all__ = ["Patch"]


def Patch(**given):
    """An area in no chart, as a handle for a legend."""
    return _patch("Patch", **given)
