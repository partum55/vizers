"""The names of `mpl_toolkits.mplot3d`. Charts in space need nothing of it: `projection="3d"` is enough."""

from .. import art3d
from . import axes3d
from .axes3d import Axes3D

__all__ = ["Axes3D", "art3d", "axes3d"]
