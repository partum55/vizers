"""Charts on triangles between points."""

from ._artist import Line2D, take
from ._data import numbers, parse_format
from ._fields import TriMesh
from .tri import triangulation


class Triangles:
    """The methods of `Axes` for them."""

    def _corners(self, args, given):
        """The triangles that a call begins with, and what is left of it. Places that are dates make an axis one of dates."""
        found, rest = triangulation(args, given)
        if not hasattr(args[0], "triangles"):
            for i, data in enumerate(args[:2]):
                self._dated(i, data)
        return found, rest

    def triplot(self, *args, **given):
        """The sides of triangles as thin lines: `triplot(x, y)`, `triplot(x, y, triangles)` or `triplot(T)`, and a format.

        Gives the lines, and the points if a marker is asked for.
        """
        found, args = self._corners(args, given)
        if len(args) > 1:
            raise TypeError("triplot takes triangles and a format")
        look = take("triplot", parse_format(args[0] if args else ""), Line2D._keys) | take(
            "triplot", given, Line2D._keys
        )
        marks = {k: look.pop(k) for k in ("marker", "size") if k in look}
        core = self.figure._core
        made = [self._add_one(Line2D, core.triplot(self._index, found._core), look)]
        if marks:
            points = {k: v for k, v in look.items() if k not in ("width", "label")} | {"dash": "none"}
            index = core.line(self._index, found.x, found.y)
            core.follow(self._index, made[0]._index)
            made.append(self._add_one(Line2D, index, points | marks))
        core.settle(self._index)
        return made

    def tripcolor(self, *args, shading="flat", facecolors=None, **given):
        """Triangles in the colours of numbers, one for each point or for each triangle.

        With one for each point a triangle has their mean, or blends them with `shading="gouraud"`.
        """
        if shading not in ("flat", "gouraud"):
            raise ValueError("shading is 'flat' or 'gouraud'")
        found, args = self._corners(args, given)
        if len(args) != (facecolors is None):
            raise TypeError("tripcolor takes triangles and then numbers, or facecolors")
        look = take("tripcolor", given, TriMesh._keys)
        if look.get("edge") in ("none", "None", "face"):
            del look["edge"]
        c = numbers(args[0] if facecolors is None else facecolors)
        if facecolors is not None and shading == "gouraud":
            raise ValueError("shading='gouraud' takes a number for each point")
        how = shading if facecolors is None else "faces"
        index = self.figure._core.tripcolor(self._index, found._core, c, how)
        return self._add(TriMesh, index, look)

    def tricontour(self, *args, **given):
        """Contour lines of numbers at points that are not on a grid: `tricontour(x, y, z)`, and the levels after them."""
        return self._tricontours("tricontour", args, given)

    def tricontourf(self, *args, **given):
        """The bands between the lines of `tricontour`."""
        return self._tricontours("tricontourf", args, given)

    def _tricontours(self, name, args, given):
        found, args = self._corners(args, given)
        if len(args) not in (1, 2):
            raise TypeError(f"{name} takes triangles, numbers for the points, and then the levels")
        filled = name == "tricontourf"
        if len(args) == 2:
            given = given | {"levels": args[1]}
        make = lambda: self.figure._core.tricontours(self._index, found._core, numbers(args[0]), filled)
        return self._contour_set(name, make, filled, given)


MIXINS = [Triangles]
PYPLOT = ["tricontour", "tricontourf", "tripcolor", "triplot"]
