"""Words as a path, with the names of `matplotlib.textpath`: a marker, a shape, or something to cut a picture out with."""

from . import _vizers
from ._data import numbers
from ._text import FONT, _one_name, points_of
from .path import Path

__all__ = ["TextPath"]


class TextPath(Path):
    """The outline of words in points, whose line begins at `xy`. Formulas stand between dollar signs."""

    def __init__(self, xy, s, size=None, prop=None, _interpolation_steps=1, usetex=False):
        if usetex:
            raise NotImplementedError("vizers has no LaTeX: write a formula between dollar signs, without usetex")
        prop = {} if prop is None else prop
        prop = _one_name(prop if isinstance(prop, dict) else {"font": prop})
        self._look = {FONT[name]: value for name, value in prop.items() if name != "fontsize" and value is not None}
        self._xy, self._words = (float(xy[0]), float(xy[1])), str(s)
        self._steps = _interpolation_steps
        self.set_size(points_of(prop.get("fontsize") if size is None else size, 10.0))

    def set_size(self, size):
        """Another size of the letters, in points."""
        self._size = float(size)
        (points, codes), *_ = _vizers.words_outline(self._words, self._size, self._look)
        rows = numbers(points).reshape(-1, 2) + numbers(self._xy)
        super().__init__(rows, codes if len(codes) else None, self._steps)

    def get_size(self):
        return self._size
