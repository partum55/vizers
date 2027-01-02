"""How charts stand on a page: grids, mosaics, figures in figures, and charts over charts."""

import sys

from . import _vizers, layout_engine
from ._artist import only, take
from ._data import many
from ._fields import FigureFields
from ._settings import rcParams
from ._text import FigureWriting
from .transforms import Bbox


def _edges(given):
    """`left`, `right`, `bottom` and `top` of matplotlib as the room left, above, right and below."""
    left, right, bottom, top = (given.get(k) for k in ("left", "right", "bottom", "top"))
    return [left, None if top is None else 1 - top, None if right is None else 1 - right, bottom]


def _over(place):
    """`[left, bottom, width, height]` from the left bottom corner as the core takes it: from the left top one."""
    if hasattr(place, "bounds"):
        place = place.bounds
    left, bottom, width, height = (float(v) for v in place)
    return left, 1 - bottom - height, width, height


class GridSpecBase:
    """Rows and columns that are not yet charts: `gs[0, :]` is a place for one."""

    def __init__(self, nrows, ncols, width_ratios=None, height_ratios=None, wspace=None, hspace=None, **edges):
        if nrows < 1 or ncols < 1:
            raise ValueError("a grid has at least one row and one column")
        self.nrows, self.ncols = int(nrows), int(ncols)
        self._widths = self._ratios("width_ratios", width_ratios, self.ncols)
        self._heights = self._ratios("height_ratios", height_ratios, self.nrows)
        self._space, self._edges = [hspace, wspace], edges
        self._panels = {}  # the figures that it has charts in, and the panel of its own there
        self._below = []  # panels within its cells: the figure, the panel, and the place

    @staticmethod
    def _ratios(name, ratios, count):
        ratios = [1.0] * count if ratios is None else [float(v) for v in ratios]
        if len(ratios) != count:
            raise ValueError(f"{name} has {len(ratios)} numbers for {count} rows or columns")
        return ratios

    def get_geometry(self):
        return self.nrows, self.ncols

    def get_width_ratios(self):
        return self._widths

    def get_height_ratios(self):
        return self._heights

    def _own_panel(self, core, parent, cell):
        """A panel for this grid alone, with its own distances."""
        panel = core.add_panel(cell, parent)
        core.set_panel(panel, "between", self._space)
        return panel

    def _add_panel(self, figure, cell):
        """A panel in one of the cells."""
        panel = figure._core.add_panel(cell, self._panel_in(figure))
        self._below.append((figure, panel, cell))
        return panel

    def __getitem__(self, key):
        row, column = key if isinstance(key, tuple) else divmod(self._one(key), self.ncols)
        if isinstance(key, slice):  # cells counted row by row, from the first to the last
            first, last = range(self.nrows * self.ncols)[key][0], range(self.nrows * self.ncols)[key][-1]
            (top, left), (bottom, right) = divmod(first, self.ncols), divmod(last, self.ncols)
            return SubplotSpec(self, range(top, bottom + 1), range(min(left, right), max(left, right) + 1))
        return SubplotSpec(self, self._span(row, self.nrows), self._span(column, self.ncols))

    def _one(self, key):
        return 0 if isinstance(key, slice) else range(self.nrows * self.ncols)[key]

    @staticmethod
    def _span(key, count):
        span = range(count)[key if isinstance(key, slice) else slice(key, key + 1 or None)]
        if not span or span.step != 1:
            raise IndexError(f"there is no {key!r} among {count} rows or columns")
        return span

    def __len__(self):
        return self.nrows * self.ncols

    def __iter__(self):
        return (self[i] for i in range(len(self)))

    def subplots(self, *, sharex=False, sharey=False, squeeze=True, subplot_kw=None):
        """A chart in every cell."""
        if self.figure is None:
            raise ValueError("this grid is in no figure: make it with fig.add_gridspec")
        return _grid_of_charts(self.figure, self, sharex, sharey, squeeze, subplot_kw)


class GridSpec(GridSpecBase):
    """Rows and columns of a figure: `GridSpec(2, 3, width_ratios=[2, 1, 1])`.

    `wspace` and `hspace` are the distances as a part of the size of a chart; what is written between charts always has its
    room. With `left`, `right`, `bottom` or `top` the grid has only that part of the figure, with all that is written in it.
    """

    def __init__(self, nrows, ncols, figure=None, left=None, bottom=None, right=None, top=None, **rest):
        known = ("wspace", "hspace", "width_ratios", "height_ratios")
        only("GridSpec", [k for k in rest if k not in known])
        edges = {"left": left, "bottom": bottom, "right": right, "top": top}
        super().__init__(nrows, ncols, **rest, **edges)
        self.figure = figure

    left = property(lambda self: self._edges["left"])
    bottom = property(lambda self: self._edges["bottom"])
    right = property(lambda self: self._edges["right"])
    top = property(lambda self: self._edges["top"])

    def _panel_in(self, figure):
        key = id(figure)
        if key not in self._panels:
            usual = self._space == [None, None] and not any(v is not None for v in self._edges.values())
            panel = figure._panel if usual else self._own_panel(figure._core, figure._panel, self._frame())
            self._panels[key] = (figure, panel)
        return self._panels[key][1]

    def _frame(self):
        """The part of the figure that its edges leave, as a cell."""
        left, top, right, bottom = (v or 0.0 for v in _edges(self._edges))
        parts = [[top, 1 - top - bottom, bottom], [left, 1 - left - right, right]]
        if min(parts[0][1], parts[1][1]) <= 0:
            raise ValueError("left is less than right, and bottom less than top")
        # The middle one of three rows and columns, of which the outer ones may be nothing.
        sizes, spans = [], []
        for part in parts:
            before = part[0] > 0
            sizes.append([v for v in part if v > 0])
            spans.append((int(before), int(before) + 1))
        return (*sizes, *spans)

    def update(self, **given):
        """Other distances or edges, also for the charts that it has already."""
        self._change(given)
        for key, (figure, panel) in list(self._panels.items()):
            core = figure._core
            if panel != figure._panel:
                core.move_panel(panel, self._frame(), figure._panel)
                core.set_panel(panel, "between", self._space)
                continue
            # Until now it was the grid of the figure. What is in it moves to a panel of its own.
            panel = self._own_panel(core, figure._panel, self._frame())
            self._panels[key] = (figure, panel)
            for chart in figure._root._charts:
                if chart._spec is not None and chart._spec._grid is self and chart.figure is figure:
                    core.move_to_cell(chart._index, chart._spec._cell, panel)
            for at, below, cell in self._below:
                if at is figure:
                    core.move_panel(below, cell, panel)

    def _change(self, given):
        for key, value in given.items():
            if key in ("hspace", "wspace"):
                self._space[key == "wspace"] = value
            elif key in self._edges:
                self._edges[key] = value
            else:
                only("GridSpec.update", [key])

    def tight_layout(self, figure, renderer=None, pad=None, h_pad=None, w_pad=None, rect=None):
        """Puts the grid into `rect`, which is `(left, bottom, right, top)` in parts of the figure: charts always make room for what
        is written. The distances are in sizes of the font."""
        self._panel_in(figure)
        names = ("left", "bottom", "right", "top")
        self.update(**{n: usual if v is None else v for n, v, usual in zip(names, rect or (None,) * 4, (0, 0, 1, 1))})
        size = rcParams["font.size"]
        apart = [pad if v is None else v for v in (h_pad, w_pad)]
        panel = self._panels[id(figure)][1]
        figure._core.set_panel(panel, "apart", [None if v is None else v * size for v in apart])


class GridSpecFromSubplotSpec(GridSpecBase):
    """Rows and columns within one place of another grid."""

    def __init__(self, nrows, ncols, subplot_spec, **rest):
        only(
            "GridSpecFromSubplotSpec",
            [k for k in rest if k not in ("wspace", "hspace", "width_ratios", "height_ratios")],
        )
        super().__init__(nrows, ncols, **rest)
        self._spec = subplot_spec

    @property
    def figure(self):
        return self._spec.get_gridspec().figure

    def _panel_in(self, figure):
        key = id(figure)
        if key not in self._panels:
            panel = self._spec._grid._add_panel(figure, self._spec._cell)
            figure._core.set_panel(panel, "between", self._space)
            self._panels[key] = (figure, panel)
        return self._panels[key][1]


class SubplotSpec:
    """A place in a grid for one chart, over one cell or several."""

    def __init__(self, grid, rows, columns):
        self._grid, self.rowspan, self.colspan = grid, rows, columns

    @property
    def _cell(self):
        rows, columns = ((span[0], span[-1] + 1) for span in (self.rowspan, self.colspan))
        return self._grid._heights, self._grid._widths, rows, columns

    def get_gridspec(self):
        return self._grid

    def subgridspec(self, nrows, ncols, **rest):
        """A grid within this place."""
        return GridSpecFromSubplotSpec(nrows, ncols, self, **rest)

    def is_first_row(self):
        return self.rowspan[0] == 0

    def is_last_row(self):
        return self.rowspan[-1] == self._grid.nrows - 1

    def is_first_col(self):
        return self.colspan[0] == 0

    def is_last_col(self):
        return self.colspan[-1] == self._grid.ncols - 1


# ------------------------------------------------------------------------------------------------- the array of charts


class AxesGrid:
    """The charts of `subplots`, indexed like the array that matplotlib gives.

    Where NumPy is in use `subplots` gives its array of objects, so that every function of NumPy takes it.
    """

    def __init__(self, rows):
        self._rows = rows
        self.shape = (len(rows), len(rows[0]) if rows else 0)
        self.ndim, self.size = 2, len(rows) * self.shape[1]

    @property
    def flat(self):
        return iter(self.ravel())

    @property
    def T(self):
        return AxesGrid([list(column) for column in zip(*self._rows)])

    def ravel(self, order="C"):
        rows = self._rows if order == "C" else zip(*self._rows)
        return AxesRow([ax for row in rows for ax in row])

    flatten = ravel

    def reshape(self, *shape):
        return _shaped(list(self.flat), shape)

    def tolist(self):
        return [list(row) for row in self._rows]

    def __array__(self, dtype=None, copy=None):
        import numpy as np

        out = np.empty(self.shape, dtype=object)
        for r, row in enumerate(self._rows):
            for c, ax in enumerate(row):
                out[r, c] = ax
        return out

    def __len__(self):
        return len(self._rows)

    def __iter__(self):
        return (AxesRow(row) for row in self._rows)

    def __getitem__(self, key):
        if not isinstance(key, tuple):
            return AxesGrid(self._rows[key]) if isinstance(key, slice) else AxesRow(self._rows[key])
        row, column = key
        if isinstance(row, slice):
            rows = [r[column] for r in self._rows[row]]
            return AxesGrid(rows) if isinstance(column, slice) else AxesRow(rows)
        return AxesRow(self._rows[row][column]) if isinstance(column, slice) else self._rows[row][column]


class AxesRow(tuple):
    """One row or column of them."""

    shape = property(lambda self: (len(self),))
    size = property(len)
    ndim = 1
    flat = property(iter)

    def ravel(self):
        return self

    flatten = ravel

    def reshape(self, *shape):
        return _shaped(list(self), shape)

    def tolist(self):
        return list(self)

    def __array__(self, dtype=None, copy=None):
        import numpy as np

        out = np.empty(len(self), dtype=object)
        out[:] = list(self)
        return out

    def __getitem__(self, key):
        found = tuple.__getitem__(self, key)
        return AxesRow(found) if isinstance(key, slice) else found


def _shaped(charts, shape):
    shape = list(shape[0] if len(shape) == 1 and many(shape[0]) else shape)
    if -1 in shape:
        known = 1
        for n in shape:
            known *= 1 if n == -1 else n
        shape[shape.index(-1)] = len(charts) // known if known else 0
    if len(shape) == 1 and shape[0] == len(charts):
        return AxesRow(charts)
    if len(shape) != 2 or shape[0] * shape[1] != len(charts):
        raise ValueError(f"{len(charts)} charts can't have the shape {tuple(shape)}")
    wide = shape[1]
    return AxesGrid([charts[i : i + wide] for i in range(0, len(charts), wide)])


def _array(rows, squeeze):
    """The charts of a grid as code for matplotlib expects them: one, a row of them, or rows of rows."""
    if squeeze and len(rows) == len(rows[0]) == 1:
        return rows[0][0]
    if squeeze and (len(rows) == 1 or len(rows[0]) == 1):
        charts = AxesRow([ax for row in rows for ax in row])
    else:
        charts = AxesGrid(rows)
    return charts.__array__() if sys.modules.get("numpy") else charts


def _grid_of_charts(figure, grid, sharex, sharey, squeeze, subplot_kw):
    kind = dict(subplot_kw or {})
    rows = [[figure.add_subplot(grid[r, c], **kind) for c in range(grid.ncols)] for r in range(grid.nrows)]
    for axis, share in enumerate((sharex, sharey)):
        figure._core.share_grid(rows[0][0]._index, axis, {True: "all", False: "none"}.get(share, share))
    return _array(rows, squeeze)


# --------------------------------------------------------------------------------------------------------- the figure


# Arguments about the layout that change nothing: charts always make room for what is written.
def asked(given):
    """Takes `layout`, `constrained_layout` and `tight_layout` out of what was given for a figure, and says which it is."""
    layout = given.pop("layout", None)
    for name in ("tight", "constrained"):
        old = given.pop(f"{name}_layout", None)
        if old and layout is None:
            layout = layout_engine.engine(name, old if isinstance(old, dict) else None)
    return layout


class Layout:
    """What a figure and a part of it can hold."""

    _panel = None
    _rest = ()

    def add_gridspec(self, nrows=1, ncols=1, **rest):
        """Rows and columns to put charts into: `fig.add_subplot(gs[0, :])`."""
        rest.pop("figure", None)
        return GridSpec(nrows, ncols, figure=self, **rest)

    def _place(self, args):
        """The place that the arguments of `add_subplot` mean."""
        if not args:
            args = (1, 1, 1)
        if len(args) == 1:
            spec = args[0]
            if isinstance(spec, SubplotSpec):
                return spec
            if isinstance(spec, GridSpecBase):
                return spec[:, :]
            args = tuple(int(d) for d in str(spec))
        if len(args) != 3:
            raise ValueError("a place is rows, columns and a number, such as (2, 3, 1) or 231")
        rows, columns, place = args
        if isinstance(place, SubplotSpec):
            return place
        first, last = place if isinstance(place, tuple) else (place, place)
        if not 1 <= first <= last <= rows * columns:
            raise ValueError(f"a grid of {rows} by {columns} has places 1 to {rows * columns}")
        return GridSpec(rows, columns, figure=self)[first - 1 : last]

    def add_subplot(
        self, *args, projection=None, polar=False, axes_class=None, sharex=None, sharey=None, label=None, **rest
    ):
        """A chart: `add_subplot(2, 3, 1)`, `add_subplot(231)`, `add_subplot(2, 3, (1, 2))` for one over two cells, or
        `add_subplot(gs[0, :])`. With `projection="3d"` it is a chart in space, and with `axes_class` one of this class. All
        else is set as by `ax.set(...)`."""
        if len(args) == 1 and hasattr(args[0], "_artists"):
            return self._known(args[0])
        spec = self._place(args)
        index = self._core.add_cell(spec._cell, spec._grid._panel_in(self))
        return self._new_axes(index, "polar" if polar else projection, sharex, sharey, label, rest, spec, axes_class)

    def _known(self, ax):
        """A chart that is there already: toolkits of matplotlib make it first and add it then."""
        if ax not in self._root._charts:
            raise NotImplementedError("vizers can't move a chart from one figure to another, or put one back")
        return ax

    def add_axes(
        self, rect, projection=None, polar=False, axes_class=None, sharex=None, sharey=None, label=None, **rest
    ):
        """A chart exactly at `[left, bottom, width, height]`, in parts of the figure. What is written around it lies beyond."""
        if hasattr(rect, "_artists"):
            return self._known(rect)
        if not many(rect) and not hasattr(rect, "bounds"):
            raise TypeError("a place is [left, bottom, width, height], in parts of the figure")
        index = self._core.add_at(_over(rect), self._panel)
        kind = "polar" if polar else projection
        return self._new_axes(index, kind, sharex, sharey, label, rest, axes_class=axes_class)

    def _new_axes(self, index, projection, sharex, sharey, label, rest, spec=None, axes_class=None):
        if axes_class is not None and projection is not None:
            raise ValueError("a chart has a projection or a class of its own, and not both")
        kind = axes_class or self._kind(projection)
        if not hasattr(kind, "_own"):
            raise TypeError(f"axes_class is a class of vizers.axes.Axes, and not {kind!r}")
        axes = kind(self, index, **{name: rest.pop(name) for name in kind._own if name in rest})
        axes._spec, axes._called = spec, "" if label is None else str(label)
        self._root._charts.append(axes)
        for axis, of in enumerate((sharex, sharey)):
            if of is not None:
                self._core.share_axis(index, of._index, axis)
        if rest:
            axes.set(**rest)
        return axes

    def subplots(
        self,
        nrows=1,
        ncols=1,
        *,
        sharex=False,
        sharey=False,
        squeeze=True,
        width_ratios=None,
        height_ratios=None,
        subplot_kw=None,
        gridspec_kw=None,
    ):
        """A grid of charts."""
        grid = _ratios_too(gridspec_kw, width_ratios, height_ratios)
        return _grid_of_charts(self, self.add_gridspec(nrows, ncols, **grid), sharex, sharey, squeeze, subplot_kw)

    def subplot_mosaic(
        self,
        mosaic,
        *,
        sharex=False,
        sharey=False,
        width_ratios=None,
        height_ratios=None,
        empty_sentinel=".",
        subplot_kw=None,
        per_subplot_kw=None,
        gridspec_kw=None,
    ):
        """Charts by a pattern of their names, such as `"AAB;CCB"` or `[["top", "top"], ["left", "right"]]`. Gives a dict of
        them by name. A row may hold a pattern in place of a name."""
        for name, share in (("sharex", sharex), ("sharey", sharey)):
            if not isinstance(share, bool):
                raise TypeError(f"{name} of a mosaic is True or False")
        each = {}
        for names, given in (per_subplot_kw or {}).items():
            for name in names if isinstance(names, tuple) or isinstance(mosaic, str) else (names,):
                each[name] = given
        if isinstance(mosaic, str):
            lines = mosaic.replace(";", "\n").split("\n")
            mosaic = [list(line.strip()) for line in lines if line.strip()]
        grid = self.add_gridspec(*_size(mosaic), **_ratios_too(gridspec_kw, width_ratios, height_ratios))
        charts = {}
        self._fill(mosaic, grid, empty_sentinel, dict(subplot_kw or {}), each, charts)
        unknown = [name for name in each if name not in charts]
        if unknown:
            raise ValueError(f"the pattern has no {', '.join(map(repr, unknown))}")
        for axis, share in enumerate((sharex, sharey)):
            if share:
                self._core.share_all([ax._index for ax in charts.values()], axis)
        return charts

    def _fill(self, mosaic, grid, empty, common, each, charts):
        names, rows = [], []
        for row in mosaic:
            rows.append([])
            for name in row:
                if isinstance(name, str) and name == empty or name is empty:
                    rows[-1].append(None)
                    continue
                known = next(
                    (i for i, n in enumerate(names) if n is name or not isinstance(n, list) and n == name), None
                )
                if known is None:
                    known = len(names)
                    names.append(name)
                rows[-1].append(known)
        for i, (top, bottom), (left, right) in _vizers.mosaic(rows):
            spec, name = grid[top:bottom, left:right], names[i]
            if many(name) and not isinstance(name, tuple):
                inner = [list(row) for row in name]
                self._fill(inner, spec.subgridspec(*_size(inner)), empty, common, each, charts)
            elif name in charts:
                raise ValueError(f"there are two charts with the name {name!r}")
            else:
                charts[name] = self.add_subplot(spec, label=str(name), **common | each.get(name, {}))

    def add_subfigure(self, subplotspec, *, facecolor=None, edgecolor=None, linewidth=None, **rest):
        """A part of the figure with a title, a legend and a grid of its own."""
        only("add_subfigure", [k for k in rest if k != "frameon"])
        if edgecolor is not None or linewidth:
            raise NotImplementedError("vizers draws no frame around a part of a figure")
        panel = subplotspec._grid._add_panel(self, subplotspec._cell)
        part = SubFigure(self, panel)
        if facecolor is not None:
            part.set_facecolor(facecolor)
        self._root._parts.append(part)
        return part

    def subfigures(
        self, nrows=1, ncols=1, *, squeeze=True, wspace=None, hspace=None, width_ratios=None, height_ratios=None, **rest
    ):
        """A grid of figures in this one."""
        grid = self.add_gridspec(
            nrows, ncols, wspace=wspace, hspace=hspace, width_ratios=width_ratios, height_ratios=height_ratios
        )
        rows = [[self.add_subfigure(grid[r, c], **rest) for c in range(ncols)] for r in range(nrows)]
        return _array(rows, squeeze)

    @property
    def subfigs(self):
        return [part for part in self._root._parts if part._parent is self]

    @property
    def axes(self):
        """The charts, without those that were removed."""
        return [ax for ax in self._root._charts if ax.figure is self or self._holds(ax.figure)]

    def _holds(self, part):
        while part is not None and part is not self:
            part = getattr(part, "_parent", None)
        return part is self

    def get_axes(self):
        return self.axes

    def delaxes(self, ax):
        """Takes a chart off the figure. Its place stays empty."""
        ax.remove()

    def set_facecolor(self, color):
        """The colour behind all charts; `None` or `"none"` is transparent."""
        self._core.set_panel(self._panel, "face", color)

    @property
    def subplotpars(self):
        """Where the charts of the grid begin and end now, in parts of the figure, and what was asked for between them."""
        return SubplotParams._of(self)

    def subplots_adjust(self, left=None, bottom=None, right=None, top=None, wspace=None, hspace=None):
        """Other distances. Charts always keep the room for what is written, so these are the least."""
        edges = {"left": left, "bottom": bottom, "right": right, "top": top}
        known = self.__dict__.setdefault("_adjusted", [[None] * 2, [None] * 4])
        for old, new in zip(known, ([hspace, wspace], _edges(edges))):
            old[:] = [o if n is None else float(n) for o, n in zip(old, new)]
        self._core.set_panel(self._panel, "between", known[0])
        self._core.set_panel(self._panel, "around", known[1])


class SubplotParams:
    """The places of the charts of a figure, as `subplots_adjust` takes them."""

    def __init__(self, left=None, bottom=None, right=None, top=None, wspace=None, hspace=None):
        usual = (0.125, 0.11, 0.9, 0.88, 0.2, 0.2)
        given = (left, bottom, right, top, wspace, hspace)
        self.left, self.bottom, self.right, self.top, self.wspace, self.hspace = (
            u if v is None else float(v) for u, v in zip(usual, given)
        )

    @classmethod
    def _of(cls, figure):
        boxes = [ax.get_position() for ax in figure.axes if ax.get_subplotspec() is not None]
        hspace, wspace = figure.__dict__.get("_adjusted", [[None] * 2])[0]
        if not boxes:
            return cls(wspace=wspace, hspace=hspace)
        edges = min(b.x0 for b in boxes), min(b.y0 for b in boxes), max(b.x1 for b in boxes), max(b.y1 for b in boxes)
        return cls(*edges, wspace, hspace)

    def __repr__(self):
        return f"SubplotParams({', '.join(f'{k}={v:.3g}' for k, v in vars(self).items())})"


def _size(mosaic):
    mosaic = [list(row) for row in mosaic]
    return len(mosaic), len(mosaic[0]) if mosaic else 0


def _ratios_too(gridspec_kw, widths, heights):
    grid = dict(gridspec_kw or {})
    for name, ratios in (("width_ratios", widths), ("height_ratios", heights)):
        if ratios is not None:
            if name in grid:
                raise ValueError(f"{name} is given twice")
            grid[name] = ratios
    return grid


class SubFigure(FigureWriting, FigureFields, Layout):
    """A part of a figure, which divides its own room."""

    def __init__(self, parent, panel):
        self._parent, self._panel, self._root = parent, panel, parent._root
        self._core = self._root._core
        self._kind = parent._kind

    @property
    def figure(self):
        return self._root

    @property
    def number(self):
        return getattr(self._root, "number", None)

    def get_figure(self, root=None):
        return self._root

    @property
    def canvas(self):
        """That of the whole figure."""
        return self._root.canvas


# --------------------------------------------------------------------------------------------------------- the charts


class Placed:
    """Where a chart is, and the charts that lie over it."""

    _spec, _called = None, ""
    _own = ()  # arguments of its own that a class of charts is made with

    def get_subplotspec(self):
        return self._spec

    def set_subplotspec(self, spec):
        self._spec = spec
        self.figure._core.move_to_cell(self._index, spec._cell, spec._grid._panel_in(self.figure))

    def get_gridspec(self):
        return self._spec and self._spec.get_gridspec()

    def get_position(self, original=False):
        """Where the data is on the page, in parts of it from the left bottom corner."""
        x, y, w, h = self.figure._core.places()[self._index]
        return Bbox.from_extents(x, 1 - y - h, x + w, 1 - y)

    def set_position(self, pos, which="both"):
        """Takes the chart out of its grid, to `[left, bottom, width, height]` in parts of the figure."""
        self.figure._core.move_axes(self._index, _over(pos))
        self._spec = None

    def set_axes_locator(self, locator):
        """Puts the chart into cells of a divider of `vizers.axes_grid1`."""
        if not hasattr(locator, "_put"):
            raise NotImplementedError("vizers takes the locators of vizers.axes_grid1, and no functions of your own")
        locator._put(self)
        self._locator = locator

    def get_axes_locator(self):
        return getattr(self, "_locator", None)

    def label_outer(self, remove_inner_ticks=False):
        """Leaves the labels to the charts at the edges of the grid."""
        self.figure._core.label_outer(self._index)

    def remove(self):
        """Takes the chart off the figure. Its place stays empty."""
        self.clear()
        self._set("hidden", True)
        charts = self.figure._root._charts
        if self in charts:
            charts.remove(self)

    def inset_axes(
        self,
        bounds,
        *,
        transform=None,
        zorder=None,
        projection=None,
        polar=False,
        sharex=None,
        sharey=None,
        label=None,
        **rest,
    ):
        """A chart over this one, at `[left, bottom, width, height]` in parts of it."""
        if transform is not None and transform != self.transAxes:
            raise NotImplementedError("vizers takes the place of an inset in parts of the chart: leave `transform` out")
        xlim, ylim = rest.pop("xlim", None), rest.pop("ylim", None)
        index = self.figure._core.add_inset(self._index, _over(bounds))
        inset = self.figure._new_axes(index, "polar" if polar else projection, sharex, sharey, label, rest)
        inset._over = self
        if zorder is not None:
            inset.set_zorder(self.get_zorder() + zorder)
        if xlim is not None:
            inset.set_xlim(*xlim)
        if ylim is not None:
            inset.set_ylim(*ylim)
        return inset

    def indicate_inset_zoom(self, inset_ax, **rest):
        """Frames the part of this chart that an inset shows, and joins the two."""
        look = take("indicate_inset_zoom", rest, {"edgecolor": "color", "alpha": "alpha", "linewidth": "width"})
        if getattr(inset_ax, "_over", None) is not self:
            raise ValueError("this is not an inset of this chart")
        self.figure._core.mark_inset(inset_ax._index, True, **look)


MIXINS = [Placed]
PYPLOT = []
FIGURE_MIXINS = [Layout]
