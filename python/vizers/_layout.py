"""How charts stand on a page: grids, mosaics, figures in figures, and charts over charts."""

import sys

from . import _vizers
from ._artist import only
from ._data import many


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


class Bbox(tuple):
    """A place on the page, as parts of it: left, bottom, right and top."""

    x0, y0, x1, y1 = (property(lambda self, i=i: self[i]) for i in range(4))
    width = property(lambda self: self[2] - self[0])
    height = property(lambda self: self[3] - self[1])
    bounds = property(lambda self: (self[0], self[1], self.width, self.height))


class GridSpecBase:
    """Rows and columns that are not yet charts: `gs[0, :]` is a place for one."""

    def __init__(self, nrows, ncols, width_ratios=None, height_ratios=None, wspace=None, hspace=None, **edges):
        if nrows < 1 or ncols < 1:
            raise ValueError("a grid has at least one row and one column")
        self.nrows, self.ncols = int(nrows), int(ncols)
        self._widths = self._ratios("width_ratios", width_ratios, self.ncols)
        self._heights = self._ratios("height_ratios", height_ratios, self.nrows)
        self._space, self._edges = [hspace, wspace], edges
        self._panels = {}  # the panel of the core that this grid is in, for each figure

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

    def _panel_in(self, figure):
        if self._space == [None, None] and not any(v is not None for v in self._edges.values()):
            return figure._panel
        key = id(figure)
        if key not in self._panels:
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
            self._panels[key] = self._own_panel(figure._core, figure._panel, (*sizes, *spans))
        return self._panels[key]

    def update(self, **given):
        """Other distances or edges, for a grid without charts."""
        if self._panels:
            raise NotImplementedError("vizers can't change a grid that has charts already: use fig.subplots_adjust")
        for key, value in given.items():
            if key in ("hspace", "wspace"):
                self._space[key == "wspace"] = value
            elif key in self._edges:
                self._edges[key] = value
            else:
                only("GridSpec.update", [key])

    def tight_layout(self, *_, **__):
        """Does nothing: charts always make room for what is written."""


class GridSpecFromSubplotSpec(GridSpecBase):
    """Rows and columns within one place of another grid."""

    def __init__(self, nrows, ncols, subplot_spec, **rest):
        only("GridSpecFromSubplotSpec", [k for k in rest if k not in ("wspace", "hspace", "width_ratios", "height_ratios")])
        super().__init__(nrows, ncols, **rest)
        self._spec = subplot_spec

    @property
    def figure(self):
        return self._spec.get_gridspec().figure

    def _panel_in(self, figure):
        key = id(figure)
        if key not in self._panels:
            parent = self._spec._grid._panel_in(figure)
            self._panels[key] = self._own_panel(figure._core, parent, self._spec._cell)
        return self._panels[key]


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


def _shared(share, name):
    share = {True: "all", False: "none", 1: "all", 0: "none"}.get(share, share)
    if share not in ("all", "none", "row", "col"):
        raise ValueError(f"{name} is True, False, 'all', 'none', 'row' or 'col'")
    return share


def _grid_of_charts(figure, grid, sharex, sharey, squeeze, subplot_kw):
    shares = _shared(sharex, "sharex"), _shared(sharey, "sharey")
    kind = dict(subplot_kw or {})
    nrows, ncols = grid.nrows, grid.ncols
    rows = [[figure.add_subplot(grid[r, c], **kind) for c in range(ncols)] for r in range(nrows)]
    for r in range(nrows):
        for c in range(ncols):
            for axis, share in enumerate(shares):
                if share == "none":
                    continue
                of = rows[0][0] if share == "all" else rows[r][0] if share == "row" else rows[0][c]
                figure._core.share(rows[r][c]._index, of._index, axis)
                # Numbers once for each column or row that they hold for.
                inner = r < nrows - 1 if axis == 0 else c > 0
                if inner and share in ("all", ("col", "row")[axis]):
                    rows[r][c]._axis(axis, "hide_labels", True)
    return _array(rows, squeeze)


# --------------------------------------------------------------------------------------------------------- the figure

# Arguments about the layout that change nothing: charts always make room for what is written.
_AUTOMATIC = ("layout", "constrained_layout", "tight_layout")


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

    def add_subplot(self, *args, projection=None, polar=False, sharex=None, sharey=None, label=None, **rest):
        """A chart: `add_subplot(2, 3, 1)`, `add_subplot(231)`, `add_subplot(2, 3, (1, 2))` for one over two cells, or
        `add_subplot(gs[0, :])`. With `projection="3d"` it is a chart in space. All else is set as by `ax.set(...)`."""
        spec = self._place(args)
        index = self._core.add_cell(spec._cell, spec._grid._panel_in(self))
        return self._new_axes(index, "polar" if polar else projection, sharex, sharey, label, rest, spec)

    def add_axes(self, rect, projection=None, polar=False, sharex=None, sharey=None, label=None, **rest):
        """A chart exactly at `[left, bottom, width, height]`, in parts of the figure. What is written around it lies beyond."""
        if not many(rect) and not hasattr(rect, "bounds"):
            raise TypeError("a place is [left, bottom, width, height], in parts of the figure")
        index = self._core.add_at(_over(rect), self._panel)
        return self._new_axes(index, "polar" if polar else projection, sharex, sharey, label, rest)

    def _new_axes(self, index, projection, sharex, sharey, label, rest, spec=None):
        axes = self._kind(projection)(self, index)
        axes._spec, axes._name = spec, "" if label is None else str(label)
        self._root._charts.append(axes)
        for axis, of in enumerate((sharex, sharey)):
            if of is not None:
                self._core.share(index, of._index, axis)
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
                raise ValueError(f"{name} of a mosaic is True or False")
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
        first = next(iter(charts.values()), None)
        for ax in charts.values():
            for axis, share in enumerate((sharex, sharey)):
                if share:
                    self._core.share(ax._index, first._index, axis)
                    spec = ax.get_subplotspec()
                    if not (spec.is_last_row() if axis == 0 else spec.is_first_col()):
                        ax._axis(axis, "hide_labels", True)
        return charts

    def _fill(self, mosaic, grid, empty, common, each, charts):
        names, rows = [], []
        for row in mosaic:
            rows.append([])
            for name in row:
                if isinstance(name, str) and name == empty or name is empty:
                    rows[-1].append(None)
                    continue
                known = next((i for i, n in enumerate(names) if n is name or not isinstance(n, list) and n == name), None)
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
        panel = self._core.add_panel(subplotspec._cell, subplotspec._grid._panel_in(self))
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

    def suptitle(self, t, **rest):
        """A title over all charts, at the left like theirs."""
        only("suptitle", [k for k in rest if k not in ("x", "y", "ha", "va", "horizontalalignment", "verticalalignment")])
        self._heading("title", t)

    def supxlabel(self, t, **rest):
        """A label under all charts."""
        only("supxlabel", rest)
        self._heading("xlabel", t)

    def supylabel(self, t, **rest):
        """A label at the left of all charts."""
        only("supylabel", rest)
        self._heading("ylabel", t)

    def _heading(self, key, words):
        self._core.set_panel(self._panel, key, str(words))
        self.__dict__.setdefault("_said", {})[key] = str(words)

    def get_suptitle(self):
        return self.__dict__.get("_said", {}).get("title", "")

    def get_supxlabel(self):
        return self.__dict__.get("_said", {}).get("xlabel", "")

    def get_supylabel(self):
        return self.__dict__.get("_said", {}).get("ylabel", "")

    def legend(self, *args, loc=None, handles=None, labels=None, **rest):
        """Names the series of all charts once, above them, or under them if `loc` is a lower place.

        `ncols`, `ncol`, `frameon` and `bbox_to_anchor` change nothing: the names take the room that there is.
        """
        only("legend", [k for k in rest if k not in ("ncols", "ncol", "frameon", "bbox_to_anchor", "bbox_transform")])
        if len(args) == 2:
            handles, labels = args
        elif len(args) == 1:
            labels = args[0]
        place = {None: "upper", 0: "upper", "best": "upper"}.get(loc, str(loc).removeprefix("outside "))
        if not place.startswith(("upper", "lower")):
            raise NotImplementedError(f"vizers has no place {loc!r} for the legend of a figure: take 'upper center' or 'lower center'")
        names = []
        if handles is None and labels is not None:
            handles = [a for ax in self.axes for a in ax._artists if a._label and not a._label.startswith("_")]
        for i, artist in enumerate(handles or ()):
            name = labels[i] if labels is not None and i < len(labels) else artist._label
            if labels is None or i < len(labels):
                names.append((artist.axes._index, artist._index, str(name)))
        self._core.set_panel(self._panel, "legend", (place.startswith("lower"), names))

    def set_facecolor(self, color):
        """The colour behind all charts; `None` or `"none"` is transparent."""
        self._core.set_panel(self._panel, "face", color)

    def subplots_adjust(self, left=None, bottom=None, right=None, top=None, wspace=None, hspace=None):
        """Other distances. Charts always keep the room for what is written, so these are the least."""
        edges = {"left": left, "bottom": bottom, "right": right, "top": top}
        known = self.__dict__.setdefault("_adjusted", [[None] * 2, [None] * 4])
        for old, new in zip(known, ([hspace, wspace], _edges(edges))):
            old[:] = [o if n is None else float(n) for o, n in zip(old, new)]
        self._core.set_panel(self._panel, "between", known[0])
        self._core.set_panel(self._panel, "around", known[1])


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


class SubFigure(Layout):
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


# --------------------------------------------------------------------------------------------------------- the charts


class Placed:
    """Where a chart is, and the charts that lie over it."""

    _spec, _name = None, ""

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
        return Bbox((x, 1 - y - h, x + w, 1 - y))

    def set_position(self, pos, which="both"):
        """Takes the chart out of its grid, to `[left, bottom, width, height]` in parts of the figure."""
        self.figure._core.move_axes(self._index, _over(pos))
        self._spec = None

    def label_outer(self, remove_inner_ticks=False):
        """Leaves the labels to the charts at the edges of the grid."""
        spec = self._spec
        if spec is None:
            return
        for axis, outer in enumerate((spec.is_last_row(), spec.is_first_col())):
            if not outer:
                self._axis(axis, "hide_labels", True)
                self._axis(axis, "label", "")

    def sharex(self, other):
        self.figure._core.share(self._index, other._index, 0)

    def sharey(self, other):
        self.figure._core.share(self._index, other._index, 1)

    def remove(self):
        """Takes the chart off the figure. Its place stays empty."""
        self.clear()
        self._set("hidden", True)
        charts = self.figure._root._charts
        if self in charts:
            charts.remove(self)

    def inset_axes(self, bounds, *, transform=None, zorder=None, projection=None, polar=False, **rest):
        """A chart over this one, at `[left, bottom, width, height]` in parts of it."""
        if transform is not None and transform is not getattr(self, "transAxes", None):
            raise NotImplementedError("vizers takes the place of an inset in parts of the chart: leave `transform` out")
        xlim, ylim = rest.pop("xlim", None), rest.pop("ylim", None)
        index = self.figure._core.add_inset(self._index, _over(bounds))
        inset = self.figure._new_axes(index, "polar" if polar else projection, None, None, None, rest)
        inset._over = self
        if xlim is not None:
            inset.set_xlim(*xlim)
        if ylim is not None:
            inset.set_ylim(*ylim)
        return inset

    def indicate_inset_zoom(self, inset_ax, **rest):
        """Frames the part of this chart that an inset shows, and joins the two."""
        only("indicate_inset_zoom", [k for k in rest if k not in ("edgecolor", "alpha")])
        if getattr(inset_ax, "_over", None) is not self:
            raise ValueError("this is not an inset of this chart")
        self.figure._core.mark_inset(inset_ax._index, True)


MIXINS = [Placed]
PYPLOT = []
FIGURE_MIXINS = [Layout]
