"""Markers of every kind with the names of `matplotlib.markers`: by letter, by corners, by words, and any path."""

from ._data import numbers
from ._enums import CapStyle, JoinStyle
from ._state import LineState
from ._vizers import Sign
from .path import Path
from .transforms import Affine2D, IdentityTransform

__all__ = ["CapStyle", "JoinStyle", "MarkerStyle"]

TICKLEFT, TICKRIGHT, TICKUP, TICKDOWN = range(4)
CARETLEFT, CARETRIGHT, CARETUP, CARETDOWN, CARETLEFTBASE, CARETRIGHTBASE, CARETUPBASE, CARETDOWNBASE = range(4, 12)

_NOTHING = ("", " ", "None", "none")

# The short strokes and the small triangles that have numbers, from the place that they mark. None of them is in the middle.
_TICKS = {TICKLEFT: (-1, 0), TICKRIGHT: (1, 0), TICKUP: (0, 1), TICKDOWN: (0, -1)}
_CARET = {CARETUP: 0, CARETLEFT: 90, CARETDOWN: 180, CARETRIGHT: 270}


class _Numbered:
    """A marker that one of the numbers stands for, as a path and whether it is filled."""

    def __new__(cls, number):
        if number in _TICKS:
            x, y = _TICKS[number]
            return Path([(0, 0), (x, y)]), 2.0  # as long as the marker is large
        base = number >= CARETLEFTBASE
        turn = Affine2D().rotate_deg(_CARET[number - 4 if base else number])
        # Its tip is at the place, or the side across from it.
        corners = [(-1, 0), (0, 1.5), (1, 0), (-1, 0)] if base else [(-1, -1.5), (0, 0), (1, -1.5), (-1, -1.5)]
        return Path(turn.transform(corners), closed=True), 1.5


class MarkerStyle:
    """A marker with all that can be said of it: the half that is filled, a transform, and how its lines end and bend.

    `marker` is a letter, a number of matplotlib's such as `CARETUP`, `(corners, style, angle)` with style 0 for a polygon, 1 for
    a star and 2 for lines, words between dollar signs, a `Path`, or the points of one.
    """

    markers = LineState.markers | {"none": "nothing", " ": "nothing", "": "nothing"}
    filled_markers = LineState.filled_markers
    fillstyles = LineState.fillStyles

    def __init__(self, marker, fillstyle=None, transform=None, capstyle=None, joinstyle=None):
        if fillstyle is not None and fillstyle not in self.fillstyles:
            raise ValueError(f"{fillstyle!r} is no fillstyle: take one of {', '.join(map(repr, self.fillstyles))}")
        self._given = (marker, fillstyle, transform, capstyle, joinstyle)
        if isinstance(marker, MarkerStyle):
            first = marker._given
            marker, *rest = first
            rest = [
                new if new is not None else old for new, old in zip((fillstyle, transform, capstyle, joinstyle), rest)
            ]
            self._given = (marker, *rest)
        self._marker, self._fillstyle, self._user, cap, join = self._given
        self._ends = [None if v is None else type_(v).value for type_, v in ((CapStyle, cap), (JoinStyle, join))]
        sign = self._made(self._marker)
        if sign is not None:
            if self._fillstyle in ("left", "right", "top", "bottom"):
                sign = sign.halved(self._fillstyle)
            if self._user is not None:
                a, b, _, c, d, _, e, f, _ = [v for column in zip(*self._user.get_matrix().tolist()) for v in column]
                sign = sign.through([a, b, c, d, e, f])
            if any(self._ends):
                sign = sign.ending(*self._ends)
        self._sign = sign

    @staticmethod
    def _made(marker):
        if isinstance(marker, str):
            if marker in _NOTHING:
                return None
            if len(marker) > 2 and marker[0] == marker[-1] == "$":
                return Sign.words(marker)
            return Sign.known(marker)
        if marker is None:
            raise ValueError("None is no marker: take 'None' for nothing")
        if isinstance(marker, int):
            if marker not in MarkerStyle.markers:
                raise ValueError(f"{marker} is not one of the markers that have numbers")
            path, size = _Numbered(marker)
            return _sized(Sign.outline(path._core), size)
        if isinstance(marker, tuple) and len(marker) in (2, 3) and not hasattr(marker[0], "__len__"):
            corners, style, *angle = marker
            return Sign.corners(int(corners), int(style), float(angle[0]) if angle else 0.0)
        if hasattr(marker, "vertices"):
            codes = None if marker.codes is None else [int(c) for c in marker.codes]
            return Sign.outline(Path(marker.vertices, codes)._core)
        if hasattr(marker, "__len__"):
            points = numbers([v for p in marker for v in p])
            return Sign.outline(Path(points.reshape(len(points) // 2, 2))._core)
        raise ValueError(f"{marker!r} is not a marker")

    def __bool__(self):
        return self._sign is not None

    def __eq__(self, other):
        return isinstance(other, MarkerStyle) and self._sign == other._sign

    __hash__ = object.__hash__

    def is_filled(self):
        """Whether it has an inside."""
        return self._sign is not None and self._sign.filled and self._fillstyle != "none"

    def get_fillstyle(self):
        return self._fillstyle or "full"

    def get_marker(self):
        return self._marker

    def get_capstyle(self):
        return CapStyle(self._ends[0] or "butt")

    def get_joinstyle(self):
        return JoinStyle(self._ends[1] or "miter")

    def get_path(self):
        """Its outline, that of a marker that is as large as 1. What transforms it has are in it."""
        return Path([[0.0, 0.0]], [Path.STOP]) if self._sign is None else Path._of(self._sign.paths()[0])

    def get_alt_path(self):
        """The same for its other half, if it has one."""
        other = None if self._sign is None else self._sign.paths()[1]
        return None if other is None else Path._of(other)

    def get_transform(self):
        """Changes nothing: see `get_path`."""
        return IdentityTransform()

    get_alt_transform = get_transform

    def get_user_transform(self):
        """The one that it was made with."""
        return None if self._user is None else self._user.frozen()

    def transformed(self, transform):
        """A new one that goes through this transform as well, where 1 is the size of the marker."""
        marker, fillstyle, own, cap, join = self._given
        return MarkerStyle(marker, fillstyle, transform if own is None else own + transform, cap, join)

    def rotated(self, *, deg=None, rad=None):
        """A new one that is turned against the clock."""
        if (deg is None) == (rad is None):
            raise ValueError("give an angle as deg or as rad, and not both")
        return self.transformed(Affine2D().rotate_deg(deg) if rad is None else Affine2D().rotate(rad))

    def scaled(self, sx, sy=None):
        """A new one of another size."""
        return self.transformed(Affine2D().scale(sx, sx if sy is None else sy))


def _sized(sign, size):
    return sign.through([size, 0.0, 0.0, size, 0.0, 0.0])
