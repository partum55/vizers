"""Grids of pictures with fixed distances and colour bars. The core makes them: see `PictureGrid` there."""

from numbers import Number

from .._data import many
from .._layout import SubplotSpec, _over
from . import axes_size as Size
from .mpl_axes import Axes, SimpleAxisArtist

__all__ = ["AxesGrid", "CbarAxesBase", "Grid", "ImageGrid", "Size"]


class CbarAxesBase:
    """A chart that is there for a colour bar: `cax.colorbar(image)`."""

    orientation = "right"

    def colorbar(self, mappable, **kwargs):
        """Fills it with the bar of `mappable`."""
        return self.figure.colorbar(mappable, cax=self, location=self.orientation, **kwargs)


class _CbarAxes(CbarAxesBase, Axes):
    """A chart for a colour bar."""


def _reach(size):
    """A size in inches, or a part of a chart, as the core takes it."""
    size = Size.from_any(size)
    if isinstance(size, Size.Fixed):
        return float(size.fixed_size)
    if isinstance(size, Size.Fraction) and size._fraction_ref is None:
        return "part", float(size._fraction)
    raise TypeError("a colour bar is a number of inches wide, or a part of a chart such as '5%'")


class Grid:
    """Charts in rows and columns that are `axes_pad` inches apart.

    `grid[0]`, `len(grid)` and `for ax in grid` go through the charts in the order of `direction`. `axes_row` and `axes_column`
    have them by lines, and `axes_llc` is the one in the left lower corner.
    """

    _defaultAxesClass = Axes
    _by_data = False

    def __init__(
        self, fig, rect, nrows_ncols, n_axes=None, direction="row", axes_pad=0.02, *, share_all=False, share_x=True,
        share_y=True, label_mode="L", axes_class=None, aspect=False, _bars=None,
    ):  # fmt: skip
        if direction not in ("row", "column"):
            raise ValueError("direction is 'row' or 'column'")
        self._nrows, self._ncols = (int(n) for n in nrows_ncols)
        self._direction, self._figure = direction, fig
        self._pad = [float(v) for v in (axes_pad if many(axes_pad) else (axes_pad, axes_pad))]
        place, panel, self._spec = self._place(fig, rect)
        self._rect = None if self._spec else rect
        self._number, charts, bars = fig._core.picture_grid(
            place,
            panel,
            (self._nrows, self._ncols),
            count=n_axes,
            down=direction == "column",
            pad=self._pad,
            share=(bool(share_all), bool(share_x), bool(share_y)),
            labels=label_mode,
            by_data=self._by_data,
            even=bool(aspect),
            bars=_bars and (*_bars[:2], *(_reach(v) for v in _bars[2:])),
        )
        kind, given = axes_class or self._defaultAxesClass, {}
        if isinstance(kind, (list, tuple)):
            kind, given = kind
        self.axes_all = [fig._new_axes(i, None, None, None, None, dict(given), axes_class=kind) for i in charts]
        self.cbar_axes = [fig._new_axes(i, None, None, None, None, {}, axes_class=_CbarAxes) for i in bars]
        for ax in self.axes_all + self.cbar_axes:
            ax._spec = self._spec
        cells = {self._get_col_row(i): ax for i, ax in enumerate(self.axes_all)}
        columns, rows = range(self._ncols), range(self._nrows)
        self.axes_row = [[cells[c, r] for c in columns if (c, r) in cells] for r in rows]
        self.axes_column = [[cells[c, r] for r in rows if (c, r) in cells] for c in columns]
        self.axes_llc = self.axes_column[0][-1]
        self.set_label_mode(label_mode)

    @staticmethod
    def _place(fig, rect):
        if isinstance(rect, (Number, SubplotSpec)) or len(rect) == 3:
            spec = fig._place((rect,) if isinstance(rect, (Number, SubplotSpec)) else tuple(rect))
            return spec._cell, spec._grid._panel_in(fig), spec
        if len(rect) != 4:
            raise TypeError("a place is 121, (1, 2, 1), or [left, bottom, width, height]")
        return _over(rect), fig._panel, None

    def _get_col_row(self, n):
        if self._direction == "column":
            return divmod(n, self._nrows)
        return divmod(n, self._ncols)[::-1]

    n_axes = property(lambda self: len(self.axes_all))

    def __len__(self):
        return len(self.axes_all)

    def __getitem__(self, i):
        return self.axes_all[i]

    def get_geometry(self):
        """How many rows and columns there are."""
        return self._nrows, self._ncols

    def get_axes_pad(self):
        """The distances between columns and between rows, in inches."""
        return tuple(self._pad)

    def set_axes_pad(self, axes_pad):
        raise NotImplementedError("vizers takes the distances when a grid is made: give it axes_pad")

    def get_aspect(self):
        return self._figure._core.divider_is_even(self._number)

    def set_aspect(self, aspect):
        """Whether units are equally long in both directions."""
        self._figure._core.set_divider(self._number, "scaling", "even" if aspect else "free")

    def set_label_mode(self, mode):
        """Which charts have numbers: `"L"` those at the left and below, `"1"` the one in the corner, `"all"`, or `"keep"`."""
        if mode not in ("L", "1", "all", "keep"):
            raise ValueError("label_mode is 'L', '1', 'all' or 'keep'")
        if mode == "keep":
            return
        for i, ax in enumerate(self.axes_all):
            column, _row = self._get_col_row(i)
            lowest, first = ax is self.axes_column[column][-1], column == 0
            below, left = {"L": (lowest, first), "1": (lowest and first,) * 2, "all": (True, True)}[mode]
            for name, shown in (("bottom", below), ("left", left)):
                own = getattr(ax.axis, "get", lambda _: None)(name)
                own = own or SimpleAxisArtist(ax.xaxis if name == "bottom" else ax.yaxis, 1, ax.spines[name])
                own.toggle(ticklabels=shown, label=shown)


class ImageGrid(Grid):
    """A grid of pictures, each column as wide and each row as high as its pictures are.

    `cbar_mode` is `"each"`, `"edge"`, `"single"` or `None`, and `cbar_location` the side. The charts of the bars are in
    `grid.cbar_axes`, and each chart has its own as `ax.cax`: `ax.cax.colorbar(image)`.
    """

    _by_data = True

    def __init__(
        self, fig, rect, nrows_ncols, n_axes=None, direction="row", axes_pad=0.02, *, share_all=False, aspect=True,
        label_mode="L", cbar_mode=None, cbar_location="right", cbar_pad=None, cbar_size="5%", cbar_set_cax=True,
        axes_class=None,
    ):  # fmt: skip
        if cbar_mode not in ("each", "single", "edge", None):
            raise ValueError("cbar_mode is 'each', 'single', 'edge' or None")
        across = cbar_location in ("left", "right")
        if cbar_pad is None:
            cbar_pad = axes_pad[0 if across else 1] if many(axes_pad) else axes_pad
        bars = cbar_mode and (cbar_mode, cbar_location, cbar_size, cbar_pad)
        super().__init__(
            fig, rect, nrows_ncols, n_axes, direction, axes_pad, share_all=share_all, label_mode=label_mode,
            axes_class=axes_class, aspect=aspect, _bars=bars,
        )  # fmt: skip
        for i, cax in enumerate(self.cbar_axes):
            cax.orientation = cbar_location
        for i, ax in enumerate(self.axes_all if cbar_set_cax and cbar_mode else ()):
            column, row = self._get_col_row(i)
            ax.cax = self.cbar_axes[{"single": 0, "each": i, "edge": row if across else column}[cbar_mode]]


AxesGrid = ImageGrid
