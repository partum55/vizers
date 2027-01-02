"""The names of `mpl_toolkits.mplot3d.axes3d`."""

import math

import numers as nm

from .._figure import _KINDS

Axes3D = _KINDS["3d"]


def get_test_data(delta=0.05):
    """A hill and a hollow to try charts in space with: `X`, `Y` and `Z`, with so much between the points."""
    places = nm.arange(-3.0, 3.0, delta)
    x, y = nm.meshgrid(places, places)
    hollow = nm.exp(-(x**2 + y**2) / 2) / (2 * math.pi)
    hill = nm.exp(-(((x - 1) / 1.5) ** 2 + ((y - 1) / 0.5) ** 2) / 2) / (2 * math.pi * 0.5 * 1.5)
    return 10 * x, 10 * y, 500 * (hill - hollow)
