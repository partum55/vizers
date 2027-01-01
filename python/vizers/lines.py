"""Samples for legends with matplotlib's name: `legend(handles=[Line2D([0], [0], color="C0", label="here")])`."""

from ._marks import line as _line

__all__ = ["Line2D"]


def Line2D(xdata, ydata, **given):
    """A line in no chart, as a handle for a legend."""
    return _line(xdata, ydata, **given)
