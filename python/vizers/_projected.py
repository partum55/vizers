"""What a class of charts can say about itself: where its data goes, its edge, its axes and the lines around it.

These are the hooks that matplotlib's `Axes` has for projections of your own. The core draws the grid, the marks and the numbers
along lines that go through the transform, so a class says only where things are.
"""

import warnings

from ._axis import Spine
from .transforms import CompositeGenericTransform


def _parts(transform):
    """A transform and what it begins with, for each of its parts that is taken from its end."""
    while transform is not None:
        yield transform
        transform = transform._a if isinstance(transform, CompositeGenericTransform) else None


def _before(transform, data):
    """What `transform` does before `data`, or nothing if it is not through it."""
    for part in _parts(transform):
        if part is not data and part.contains_branch(data):
            return part - data
    return None


class Projected:
    """The methods of `Axes` that a class with `name`, for `register_projection`, can have in its own way."""

    def _set_lim_and_transforms(self):
        """Makes `self.transData`, which ends in `self.transAxes`, out of transforms of your own."""
        self.__dict__.pop("_ways", None)

    def _gen_axes_patch(self):
        """The shape of the chart, in parts of it: a `Circle((0.5, 0.5), 0.5)`, for one. `None` is all of its rectangle."""

    def _ground_path(self):
        patch = self._gen_axes_patch()
        return super()._ground_path() if patch is None else patch.get_path()

    def _gen_axes_spines(self):
        """The lines around it by their names."""
        return {name: Spine.linear_spine(self, name) for name in ("left", "right", "bottom", "top")}

    def get_xaxis_text1_transform(self, pad_points):
        """Where the numbers of `x` stand, and which part of them. Through the data it is a line of the chart."""
        return self.get_xaxis_transform("tick1"), "top", "center"

    def get_xaxis_text2_transform(self, pad_points):
        return self.get_xaxis_transform("tick2"), "bottom", "center"

    def get_yaxis_text1_transform(self, pad_points):
        """The same for the numbers of `y`."""
        return self.get_yaxis_transform("tick1"), "center", "right"

    def get_yaxis_text2_transform(self, pad_points):
        return self.get_yaxis_transform("tick2"), "center", "left"

    def _take_projection(self):
        """Tells the core what the class says."""
        data = self.__dict__.get("_ways", {}).get("data")
        if data is None:
            return
        through = data - self.transAxes
        if not data.contains_branch(self.transAxes):
            raise ValueError("self.transData of a projection ends in self.transAxes")
        patch, outline = self._gen_axes_patch(), None
        if patch is not None:
            rows = patch.get_path().to_polygons(closed_only=False)
            outline = rows[0].reshape(-1)
        # Words that go through the data stand along a line of it, where the other coordinate is what 0 comes to.
        places = []
        for i, name in enumerate(("x", "y")):
            words, *_ = getattr(self, f"get_{name}axis_text1_transform")(4.0)
            before = None if outline is None else _before(words, data)
            places.append(None if before is None else float(before.transform((0.0, 0.0))[1 - i]))
        ends = _before(self.get_xaxis_transform("grid"), data)
        self.figure._core.project(self._index, through._core, outline, places, None if ends is None else ends._core)
        self._warn_of_own_drawing()

    def _warn_of_own_drawing(self):
        """vizers draws marks and lines by itself, so a `draw` of their classes is not called."""
        made = [type(axis) for axis in (self.xaxis, self.yaxis)]
        made += [type(spine) for spine in self._gen_axes_spines().values()]
        own = [cls.__name__ for cls in made if not cls.__module__.startswith("vizers.")]
        if own:
            warnings.warn(
                f"vizers draws the marks and the lines of a chart by itself, from its transforms: {', '.join(own)} can't draw them"
                " in another way",
                stacklevel=2,
            )


MIXINS, PYPLOT = [Projected], []
