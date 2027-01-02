"""Charts in rows and columns with sizes of their own. The core finds where they are when the figure is drawn."""

from .._layout import _over
from . import axes_size as Size

__all__ = [
    "AxesDivider", "Divider", "HBoxDivider", "Size", "SubplotDivider", "VBoxDivider", "make_axes_area_auto_adjustable",
    "make_axes_locatable",
]  # fmt: skip

_ANCHORS = {
    "C": (0.5, 0.5), "SW": (0, 0), "S": (0.5, 0), "SE": (1, 0), "E": (1, 0.5), "NE": (1, 1), "N": (0.5, 1), "NW": (0, 1),
    "W": (0, 0.5),
}  # fmt: skip
_SIDES = ("left", "right", "bottom", "top")


class Locator:
    """Cells of a divider, for `ax.set_axes_locator(...)` or `fig.add_axes(..., axes_locator=...)`."""

    def __init__(self, divider, columns, rows):
        self._divider, self._cells = divider, (columns, rows)

    def get_subplotspec(self):
        return self._divider.get_subplotspec()

    def _put(self, ax):
        self._divider._hold(ax, self)


class Divider:
    """A rectangle of the figure, divided into columns from the left and rows from below."""

    _scaling = None

    def __init__(self, fig, pos, horizontal, vertical, aspect=None, anchor=None):
        self._begin(fig, pos, fig._core.add_divider(_over(pos), fig._panel), horizontal, vertical, aspect, anchor)

    def _begin(self, fig, pos, number, horizontal, vertical, aspect, anchor):
        self._fig, self._pos, self._number, self._aspect = fig, pos, number, aspect
        self._lengths = [list(horizontal), list(vertical)]
        self._before = [0, 0]  # how many columns and rows were put before the first ones
        self._held = {}
        self._anchor = anchor
        if anchor is not None:
            self.set_anchor(anchor)
        self._tell()

    def _set(self, key, value):
        self._fig._core.set_divider(self._number, key, value)

    def _tell(self):
        """Lets the core know what has changed."""
        for key, lengths in zip(("columns", "rows"), self._lengths):
            self._set(key, [length._track() for length in lengths])
        self._set("first", self._before)
        self._set("scaling", self._scaling or ("even" if self.get_aspect() else "free"))
        for ax, locator in self._held.items():
            self._place(ax, locator)

    def _hold(self, ax, locator):
        self._held[ax] = locator
        self._place(ax, locator)

    def _place(self, ax, locator):
        cells = [
            tuple(len(lengths) + 1 + i - before if from_end else i for i, from_end in pair)
            for pair, lengths, before in zip(locator._cells, self._lengths, self._before)
        ]
        self._fig._core.move_to_divider(ax._index, self._number, *cells)

    def new_locator(self, nx, ny, nx1=None, ny1=None):
        """A place for a chart: column `nx` and row `ny`, or from there up to `nx1` and `ny1`, which are not in it."""
        pairs = ((nx, nx + 1 if nx1 is None else nx1), (ny, ny + 1 if ny1 is None else ny1))
        # Numbers below zero are counted from the end, as in a list: -1 is the line after the last column.
        mark = lambda i, before: (i, True) if i < 0 else (i - before, False)
        return Locator(self, *(tuple(mark(i, before) for i in pair) for pair, before in zip(pairs, self._before)))

    def get_horizontal(self):
        return self._lengths[0]

    def get_vertical(self):
        return self._lengths[1]

    def set_horizontal(self, h):
        """The widths of the columns, from the left."""
        self._lengths[0] = list(h)
        self._tell()

    def set_vertical(self, v):
        """The heights of the rows, from below."""
        self._lengths[1] = list(v)
        self._tell()

    def append_size(self, position, size):
        """Another row or column at one side. Locators that there are keep their cells."""
        if position not in _SIDES:
            raise ValueError(f"a side is one of {', '.join(map(repr, _SIDES))}, not {position!r}")
        axis = int(position in ("bottom", "top"))
        if position in ("left", "bottom"):
            self._lengths[axis].insert(0, size)
            self._before[axis] += 1
        else:
            self._lengths[axis].append(size)
        self._tell()

    def add_auto_adjustable_area(self, use_axes, pad=0.1, adjust_dirs=None):
        """Room for what is written around charts, and `pad` inches."""
        charts = [use_axes] if hasattr(use_axes, "_index") else list(use_axes)
        for side in _SIDES if adjust_dirs is None else adjust_dirs:
            self.append_size(side, Size._Words(charts, side) + pad)

    def get_position(self):
        return self._pos

    def set_position(self, pos):
        self._pos = pos
        self._set("place", _over(pos))

    def get_subplotspec(self):
        return None

    def get_aspect(self):
        return bool(self._aspect)

    def set_aspect(self, aspect=False):
        """Whether the units of both axes are equally long."""
        self._aspect = aspect
        self._tell()

    def get_anchor(self):
        return "C" if self._anchor is None else self._anchor

    def set_anchor(self, anchor):
        """Where everything is that does not fill the room: `"C"`, `"SW"`, or two numbers from the left lower corner."""
        if isinstance(anchor, str) and anchor not in _ANCHORS:
            raise ValueError(f"an anchor is one of {', '.join(map(repr, _ANCHORS))}, not {anchor!r}")
        self._anchor = anchor
        across, up = _ANCHORS[anchor] if isinstance(anchor, str) else anchor
        self._set("anchor", (float(across), 1.0 - up))

    def set_locator(self, _locator):
        if _locator is not None:
            raise NotImplementedError("vizers finds the place of a divider by its rectangle or its cell alone")

    def get_locator(self):
        return None


class SubplotDivider(Divider):
    """The same in a cell of a grid: `SubplotDivider(fig, 2, 2, 1)`."""

    def __init__(self, fig, *args, horizontal=None, vertical=None, aspect=None, anchor=None):
        self._spec = fig._place(args)
        number = fig._core.add_divider(self._spec._cell, self._spec._grid._panel_in(fig))
        self._begin(fig, None, number, horizontal or [], vertical or [], aspect, anchor)

    def get_subplotspec(self):
        return self._spec

    def set_subplotspec(self, subplotspec):
        self._spec = subplotspec
        self._set("place", subplotspec._cell)

    def get_position(self):
        """About where its cell is, without the room for words."""
        (top, bottom), (left, right) = (
            (sum(sizes[: span[0]]) / sum(sizes), sum(sizes[: span[1]]) / sum(sizes))
            for sizes, span in zip(self._spec._cell[:2], self._spec._cell[2:])
        )
        return left, 1 - bottom, right - left, bottom - top


class HBoxDivider(SubplotDivider):
    """Charts beside each other that are equally high and keep their shapes."""

    _scaling = "heights"

    def new_locator(self, nx, nx1=None):
        return super().new_locator(nx, 0, nx1, 1)


class VBoxDivider(SubplotDivider):
    """Charts under each other that are equally wide and keep their shapes."""

    _scaling = "widths"

    def new_locator(self, ny, ny1=None):
        return super().new_locator(0, ny, 1, ny1)


class AxesDivider(Divider):
    """The room of a chart, to put others beside it that are exactly as high or as wide."""

    def __init__(self, axes, xref=None, yref=None):
        self._axes = axes
        self._xref = xref or Size.AxesX(axes)
        self._yref = yref or Size.AxesY(axes, aspect="axes", ref_ax=axes)
        self._spec_of_axes = axes.get_subplotspec()
        self._begin(axes.figure, None, axes.figure._core.divide(axes._index), [self._xref], [self._yref], None, None)

    def _tell(self):
        super()._tell()
        if self._aspect is None:  # with a picture it has an aspect, which may come later
            self._set("scaling", self._axes._index)

    def get_aspect(self):
        return self._axes.get_aspect() != "auto" if self._aspect is None else bool(self._aspect)

    def get_subplotspec(self):
        return self._spec_of_axes

    def get_position(self):
        return self._axes.get_position().bounds

    def append_axes(self, position, size, pad=None, *, axes_class=None, **kwargs):
        """Another chart at the `"left"`, `"right"`, `"bottom"` or `"top"`. `size` and `pad` are inches, or a part of the chart
        such as `"5%"`."""
        if position not in _SIDES:
            raise ValueError(f"a side is one of {', '.join(map(repr, _SIDES))}, not {position!r}")
        upright = position in ("left", "right")
        ref = self._xref if upright else self._yref
        pad = 0.2 * ref if pad is None else Size.from_any(pad, ref)
        if not (isinstance(pad, Size.Fixed) and pad.fixed_size == 0):
            self.append_size(position, pad)
        self.append_size(position, Size.from_any(size, ref))
        last = len(self._lengths[not upright]) - 1
        at = 0 if position in ("left", "bottom") else last
        cells = (at, self._before[1]) if upright else (self._before[0], at)
        kind = type(self._axes) if axes_class is None else axes_class
        # Its place is that of the divider: this one is not seen.
        ax = self._fig.add_axes((0, 0, 1, 1), axes_class=kind, **kwargs)
        ax.set_axes_locator(self.new_locator(*cells))
        return ax


def make_axes_locatable(axes):
    """Lets a chart have others beside it: `make_axes_locatable(ax).append_axes("right", size="5%", pad=0.05)`."""
    divider = AxesDivider(axes)
    axes.set_axes_locator(divider.new_locator(nx=0, ny=0))
    return divider


def make_axes_area_auto_adjustable(ax, use_axes=None, pad=0.1, adjust_dirs=None):
    """Makes a chart so much smaller that what is written around it is within its place."""
    make_axes_locatable(ax).add_auto_adjustable_area(ax if use_axes is None else use_axes, pad, adjust_dirs)
