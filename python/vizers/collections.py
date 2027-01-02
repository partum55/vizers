"""Many lines, polygons or other shapes as one artist, with the names of `matplotlib.collections`:
`ax.add_collection(LineCollection(...))`."""

from ._bins import EventCollection
from ._bodies import LineCollection, PolyCollection
from ._shapes import (
    AsteriskPolygonCollection,
    CircleCollection,
    Collection,
    EllipseCollection,
    PatchCollection,
    PathCollection,
    RegularPolyCollection,
    StarPolygonCollection,
)

__all__ = [
    "AsteriskPolygonCollection", "CircleCollection", "Collection", "EllipseCollection", "EventCollection", "LineCollection",
    "PatchCollection", "PathCollection", "PolyCollection", "RegularPolyCollection", "StarPolygonCollection",
]  # fmt: skip
