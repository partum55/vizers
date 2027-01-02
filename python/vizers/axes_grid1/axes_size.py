"""How wide a column and how high a row of a divider is: in inches, as a share of the room, or as an axis of a chart goes."""

from numbers import Real

__all__ = ["Add", "AxesX", "AxesY", "Fixed", "Fraction", "Scalable", "Scaled", "from_any"]


class _Base:
    """Lengths can be added to each other and to inches, and taken several times."""

    def _track(self):
        """The same as the core takes it."""
        raise NotImplementedError

    def __mul__(self, other):
        return Fraction(other, self) if isinstance(other, Real) else NotImplemented

    __rmul__ = __mul__

    def __truediv__(self, other):
        return self * (1 / other)

    def __neg__(self):
        return self * -1

    def __add__(self, other):
        return Add(self, other if isinstance(other, _Base) else Fixed(other))

    __radd__ = __add__

    def __sub__(self, other):
        return self + -other


class Add(_Base):
    """Two lengths, one after the other."""

    def __init__(self, a, b):
        self._a, self._b = a, b

    def _track(self):
        return "sum", [self._a._track(), self._b._track()]


class Fixed(_Base):
    """So many inches."""

    def __init__(self, fixed_size):
        if not isinstance(fixed_size, Real):
            raise TypeError("a fixed size is a number of inches")
        self.fixed_size = fixed_size

    def _track(self):
        return "inches", float(self.fixed_size)


class Scaled(_Base):
    """A share of the room that is left."""

    def __init__(self, scalable_size):
        self._scalable_size = scalable_size

    def _track(self):
        return "share", float(self._scalable_size)


Scalable = Scaled


class _AxesSize(_Base):
    _axis = 0

    def __init__(self, axes, aspect=1.0, ref_ax=None):
        if aspect == "axes" and ref_ax is None:
            raise ValueError("with aspect='axes' say beside which chart, as ref_ax")
        self._axes, self._aspect, self._ref_ax = axes, aspect, ref_ax

    def _track(self):
        unit = (self._ref_ax._index,) if self._aspect == "axes" else float(self._aspect)
        return "axis", self._axes._index, self._axis, unit


class AxesX(_AxesSize):
    """As wide as the `x` axis of a chart goes."""


class AxesY(_AxesSize):
    """As high as the `y` axis of a chart goes."""

    _axis = 1


class Fraction(_Base):
    """A part of another length."""

    def __init__(self, fraction, ref_size):
        if not isinstance(fraction, Real):
            raise TypeError("a fraction is a number")
        self._fraction, self._fraction_ref = fraction, ref_size

    def _track(self):
        if self._fraction_ref is None:
            return "share", float(self._fraction)
        return "part", float(self._fraction), self._fraction_ref._track()


class _Words(_Base):
    """The room that is written in at one side of charts."""

    def __init__(self, axes, side):
        self._axes, self._side = axes, side

    def _track(self):
        return "words", [ax._index for ax in self._axes], self._side


class _MaxExtent(_Base):
    def __init__(self, artist_list):
        raise NotImplementedError(
            "vizers makes room for what is written by itself: see Divider.add_auto_adjustable_area"
        )


class MaxWidth(_MaxExtent):
    """As wide as the widest of some artists, which vizers does not have."""


class MaxHeight(_MaxExtent):
    """As high as the highest of some artists, which vizers does not have."""


def from_any(size, fraction_ref=None):
    """A number is in inches, and `"5%"` is a part of `fraction_ref`."""
    if isinstance(size, _Base):
        return size
    if isinstance(size, Real):
        return Fixed(size)
    if isinstance(size, str) and size.endswith("%"):
        return Fraction(float(size[:-1]) / 100, fraction_ref)
    raise ValueError(f"a size is a number of inches, or a part such as '5%', and not {size!r}")
