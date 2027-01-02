"""Counting charts and rows of marks: histograms, hexagons, stairs, events, shares, groups of bars and wind barbs."""

import math

import numers as nm

from . import _vizers
from ._artist import Artist, BarContainer, Line2D, ScalarMappable, only, take
from ._data import colors, flat, many, numbers, values
from ._fields import AxesImage, QuadMesh, matrix
from ._settings import rcParams
from ._stats import _groups, _sideways, _table


class PolyCollection(ScalarMappable):
    """The hexagons of a `hexbin`."""

    _keys = ScalarMappable._keys | {"edgecolor": "edge", "linewidth": "edge_width"}

    def get_offsets(self):
        """The middles of the hexagons: a row of `x` and `y` for each."""
        return nm.asarray(self.figure._core.hexagons(self.axes._index, self._index)[0], dtype=nm.float64).reshape(-1, 2)

    def get_array(self):
        """The number of each hexagon."""
        return numbers(self.figure._core.hexagons(self.axes._index, self._index)[1])

    def set_array(self, data):
        self._put("values", numbers(data))


def _is_row(value):
    """Whether this is one for each data set, and not one for all."""
    return isinstance(value, list) and len(value) > 0


class StepPatch(Artist):
    """The outline that `stairs` gives, or the area under it."""

    _keys = Artist._keys | {
        "color": "color",
        "facecolor": "color",
        "edgecolor": "edge",
        "linewidth": "width",
        "linestyle": "dash",
        "fill": "filled",
        "hatch": "hatch",
        "hatchcolor": "hatch_color",
    }

    def __init__(self, values, edges, *, orientation="vertical", baseline=0, **given):
        look = {"filled": True} | take("StepPatch", given, self._keys)
        look |= {"sideways": _sideways(orientation, None), "base": [] if baseline is None else numbers(baseline)}
        self._baseline = baseline
        self._wait((numbers(values), numbers(edges)), look)

    def _enter(self, chart):
        return chart.figure._core.stairs(chart._index, *self._made)

    def get_data(self):
        """The values, the edges and the line that they stand on."""
        found = self.figure._core.stairs_data(self.axes._index, self._index)
        return (*map(numbers, found), self._baseline)

    _baseline = 0

    def set_data(self, values=None, edges=None, baseline=None):
        if values is not None or edges is not None:
            old = self.get_data()
            heights = old[0] if values is None else numbers(values)
            self._put("stairs", (heights, None if edges is None else numbers(edges)))
        if baseline is not None:
            self._baseline = baseline
            self._put("base", numbers(baseline))


def _upright(orientation):
    if orientation not in ("vertical", "horizontal"):
        raise ValueError("orientation is 'vertical' or 'horizontal'")
    return orientation == "vertical"


class EventCollection(Artist):
    """One row of an `eventplot`."""

    _keys = Artist._keys | {"color": "color", "linewidth": "width", "linestyle": "dash"}

    def __init__(self, positions, orientation="horizontal", *, lineoffset=0, linelength=1, **given):
        look = take("EventCollection", given, self._keys)
        self._row = {"positions": numbers(positions), "offset": float(lineoffset), "length": float(linelength)}
        self._row["upright"] = _upright(orientation)
        self._wait(True, look | {"upright": self._row["upright"]})

    def _enter(self, chart):
        place = (numbers([self._row[key]]) for key in ("offset", "length"))
        return chart.figure._core.events(chart._index, [self._row["positions"]], *place)

    def _put(self, key, value):
        if key in self._row:
            self._row[key] = value
            if self._index is None and key != "upright":
                return
        super()._put(key, value)

    def get_positions(self):
        return self._row["positions"].tolist()

    def set_positions(self, positions):
        self._put("positions", numbers(positions))

    def add_positions(self, position):
        """One more, or several more."""
        self.set_positions([*self.get_positions(), *flat(position)] if position is not None else self.get_positions())

    append_positions = extend_positions = add_positions

    def is_horizontal(self):
        return not self._row["upright"]

    def get_orientation(self):
        return "horizontal" if self.is_horizontal() else "vertical"

    def set_orientation(self, orientation):
        self._put("upright", _upright(orientation))

    def switch_orientation(self):
        self._put("upright", self.is_horizontal())

    def get_lineoffset(self):
        return self._row["offset"]

    def set_lineoffset(self, offset):
        self._put("offset", float(offset))

    def get_linelength(self):
        return self._row["length"]

    def set_linelength(self, length):
        self._put("length", float(length))


class Barbs(ScalarMappable):
    """The wind barbs of a `barbs`."""

    _keys = ScalarMappable._keys | {
        "color": "color",
        "barbcolor": "color",
        "flagcolor": "flag_color",
        "length": "length",
        "linewidth": "width",
        "pivot": "pivot",
        "rounding": "rounding",
        "fill_empty": "fill_calm",
    }
    _mapped = False

    def set_UVC(self, U, V, C=None):
        self._put("wind", (numbers(U), numbers(V)))
        if C is not None:
            self._put("numbers", numbers(C))


class _GroupedBars:
    """What `grouped_bar` gives: the bars of each series in `bar_containers`."""

    def __init__(self, bar_containers):
        self.bar_containers = bar_containers


_REDUCE = {"mean": "mean", "average": "mean", "sum": "sum", "amin": "min", "min": "min", "amax": "max", "max": "max"}
_REDUCE["median"] = "median"


def _each(name, value, n, one=None):
    """One for all of `n`, or one for each, as a list."""
    value = value if one is None and many(value) else [value]
    value = list(value)
    if len(value) == 1:
        value = value * n
    if len(value) != n:
        raise ValueError(f"{len(value)} {name} for {n} rows: give one for all or one for each")
    return value


def _one_look(colors_, n):
    """One colour for each of `n` data sets, or `None`."""
    if colors_ is None:
        return [None] * n
    one, each = colors(colors_)
    each = [one] * n if each is None else each
    if len(each) != n:
        raise ValueError(f"{len(each)} colours for {n} data sets")
    return each


class Bins:
    """The methods of `Axes` for them."""

    def hist(
        self,
        x,
        bins=None,
        range=None,
        density=False,
        weights=None,
        cumulative=False,
        bottom=None,
        histtype="bar",
        align="mid",
        orientation="vertical",
        rwidth=None,
        log=False,
        color=None,
        label=None,
        stacked=False,
        **given,
    ):
        """Counts of values in bins, as bars: of one data set, or of several beside each other or `stacked`.

        `bins` is their number, their edges, or a rule such as "auto". Names are counted one by one. Gives the counts, the
        edges of the bins and the bars, or lists of these for several data sets.
        """
        if histtype not in ("bar", "barstacked", "step", "stepfilled"):
            raise ValueError("histtype is 'bar', 'barstacked', 'step' or 'stepfilled'")
        if align not in ("left", "mid", "right"):
            raise ValueError("align is 'left', 'mid' or 'right'")
        kind = BarContainer if histtype.startswith("bar") else StepPatch
        each = {
            k: given.pop(k)
            for k in ("hatch", "hatchcolor", "edgecolor", "facecolor", "linewidth", "linestyle")
            if _is_row(given.get(k))
        }
        look = take("hist", given, kind._keys)
        sideways = _sideways(orientation, None)
        stacked = bool(stacked) or histtype == "barstacked"
        if _are_names(x):
            only("hist of names", [] if bins is None and weights is None else ["bins, or weights"])
            return self._hist_names(list(x), sideways, {"color": color, "label": label} | given)
        groups = _groups(x if many(x) else [x])
        self._dated(int(sideways), x[0] if many(x) and isinstance(x, (list, tuple)) and x and many(x[0]) else x)
        several = len(groups) > 1 or getattr(x, "ndim", 1) > 1
        rows = [] if weights is None else _groups(weights)
        paints, labels = _one_look(color, len(groups)), label
        if labels is None or not many(labels):
            labels = [labels] + [None] * (len(groups) - 1)
        labels = [None if name is None else str(name) for name in labels]
        bins = rcParams["hist.bins"] if bins is None else bins
        bins = bins if isinstance(bins, str) else numbers(bins) if many(bins) else int(bins)
        tops, edges, first = self.figure._core.hist(
            self._index,
            groups,
            bins,
            None if range is None else tuple(float(v) for v in range),
            bool(density),
            stacked,
            0 if not cumulative else 1 if cumulative > 0 else -1,
            rows,
            histtype,
            None if rwidth is None else float(rwidth),
            {"left": 0.0, "mid": 0.5, "right": 1.0}[align],
            sideways,
            [] if bottom is None else numbers(bottom),
        )
        made = []
        for i, (paint, name) in enumerate(zip(paints, labels)):
            one = dict(look)
            if paint is not None:
                one["color"] = paint
            one |= take("hist", {k: v[i % len(v)] for k, v in each.items()}, kind._keys)
            if name is not None:
                one["label"] = name
            made.append(self._add_one(kind, first + i, one))
        self.figure._core.settle(self._index)
        if log:
            self._set_scale(0 if sideways else 1, "log", {"nonpositive": "clip"})
        counts = numbers(tops[0]) if not several else nm.asarray(tops, dtype=nm.float64)
        return counts, numbers(edges), made if several else made[0]

    def _hist_names(self, names, sideways, given):
        found = {}
        for name in names:
            found[name] = found.get(name, 0) + 1
        bars = (self.barh if sideways else self.bar)(list(found), list(found.values()), **given)
        return numbers(list(found.values())), numbers([i - 0.5 for i in range(len(found) + 1)]), bars

    def hist2d(self, x, y, bins=10, range=None, density=False, weights=None, cmin=None, cmax=None, **given):
        """Counts of pairs on a grid, as coloured cells. Gives the counts (a row for each bin of `x`), the edges and the cells."""
        look = take("hist2d", given, QuadMesh._keys)
        own = bins if isinstance(bins, (list, tuple)) and len(bins) == 2 else None
        if own is None and hasattr(bins, "dtype") and bins.size == 2:
            own = [int(v) for v in bins]
        each = [numbers(b) if many(b) else b if isinstance(b, str) else int(b) for b in (own or [bins, bins])]
        ends = [None, None] if range is None else [None if r is None else tuple(float(v) for v in r) for r in range]
        weights = None if weights is None else numbers(weights)
        self._dated(0, x)
        self._dated(1, y)
        rows, cols, counts, xs, ys = _vizers.histogram_2d(
            numbers(x), numbers(y), tuple(each), ends, bool(density), weights
        )
        low, high = -math.inf if cmin is None else cmin, math.inf if cmax is None else cmax
        counts = [v if low <= v <= high else math.nan for v in counts]
        xs, ys, counts = numbers(xs), numbers(ys), numbers(counts)
        index = self.figure._core.mesh(self._index, xs, ys, rows, cols, counts)
        return counts.reshape(rows, cols).T, xs, ys, self._add(QuadMesh, index, look)

    def hexbin(
        self,
        x,
        y,
        C=None,
        gridsize=30,
        bins=None,
        xscale="linear",
        yscale="linear",
        extent=None,
        *,
        reduce_C_function=None,
        mincnt=None,
        marginals=False,
        **given,
    ):
        """Points counted in hexagons, or with `C` the mean of their numbers; `reduce_C_function` takes something else.

        `marginals` adds strips at the edges, with what the points come to along one axis alone.
        There are 30 hexagons across unless `gridsize` says otherwise, and those without a point are not drawn. They are even
        on the page: on an axis that is logarithmic already, or that `xscale` or `yscale` makes so, powers are even steps.
        """
        if "norm" not in given and isinstance(bins, str) and bins == "log":
            given, bins = given | {"norm": "log"}, None
        look = take("hexbin", given, PolyCollection._keys)
        if look.get("edge") in ("none", "face"):
            del look["edge"]
        nx, ny = (int(v) for v in gridsize) if many(gridsize) else (int(gridsize), max(int(gridsize / math.sqrt(3)), 1))
        x, y, extent = flat(x), flat(y), None if extent is None else [float(v) for v in extent]
        for i, (data, scale) in enumerate([(x, xscale), (y, yscale)]):
            if scale == "linear":
                continue
            if scale != "log":
                raise ValueError("the scale of hexagons is 'linear' or 'log'")
            if min(numbers(data).tolist(), default=1.0) <= 0:
                raise ValueError(f"{'xy'[i]} has numbers that are not over zero, so it cannot be logarithmic")
            self._set_scale(i, "log", {})
            if extent is not None:  # matplotlib takes the powers
                extent[2 * i : 2 * i + 2] = [10.0**v for v in extent[2 * i : 2 * i + 2]]
        least = 1 if mincnt is None else max(int(mincnt), 1)
        how = _REDUCE.get(getattr(reduce_C_function, "__name__", "mean"), "own")
        C = None if C is None else numbers(C)
        if marginals and how == "own" and C is not None:
            raise NotImplementedError("marginals take the mean, the sum, the least, the greatest or the median")
        core = self.figure._core
        index = core.hexbin(
            self._index, x, y, [nx, ny], extent, C if how != "own" else None, how, least, bool(marginals)
        )
        artist = self._add(PolyCollection, index, {} if bins is not None or how == "own" else look)
        if C is not None and how == "own":
            groups = core.hexagon_points(self._index, index)
            reduced = [
                float(reduce_C_function([C[i] for i in group])) if len(group) >= least else math.nan for group in groups
            ]
            artist._put("values", numbers(reduced))
        if bins is not None:
            self._in_steps(artist, bins)
        if bins is not None or how == "own":
            artist._put_all(look)
        return artist

    def _in_steps(self, artist, bins):
        """The numbers of the hexagons as those of the steps that they are in."""
        found = artist.get_array()
        if not many(bins):
            low, high, n = float(found.min()), float(found.max()), int(bins) - 1
            bins = [low + (high - low) * i / n for i in range(n)]
        bins = sorted(float(v) for v in bins)
        artist._put("values", numbers([float(sum(b < v for b in bins)) for v in found.tolist()]))

    def stairs(self, values, edges=None, *, orientation="vertical", baseline=0, fill=False, **given):
        """Values that each hold from one edge to the next, as an outline, or with `fill` the area under it."""
        look = take("stairs", given, StepPatch._keys)
        values = numbers(values)
        self._dated(int(orientation == "horizontal"), edges)
        edges = numbers(range(len(values) + 1) if edges is None else edges)
        index = self.figure._core.stairs(self._index, values, edges)
        first = {"filled": bool(fill), "sideways": _sideways(orientation, None)}
        first["base"] = [] if baseline is None else numbers(baseline)
        artist = self._add(StepPatch, index, first | look)
        artist._baseline = baseline
        return artist

    def eventplot(
        self,
        positions,
        orientation="horizontal",
        lineoffsets=1,
        linelengths=1,
        linewidths=None,
        colors=None,
        alpha=None,
        linestyles="solid",
        **given,
    ):
        """A short line at each position: one row, or a row for each list of positions."""
        given = {"linewidth": linewidths, "color": colors, "alpha": alpha, "linestyle": linestyles} | {
            {"linewidths": "linewidth", "colors": "color", "linestyles": "linestyle"}.get(k, k): v
            for k, v in given.items()
        }
        rows = (
            [flat(p) for p in positions] if many(positions) and any(many(p) for p in positions) else [flat(positions)]
        )
        n = len(rows)
        looks = {"color": _one_look(given.pop("color"), n)}
        for key in ("linewidth", "alpha", "linestyle"):
            value = given.pop(key)
            looks[key] = [value] * n if value is None or not many(value) else _each(key, value, n)
        label = given.pop("label", None)
        labels = [label] + [None] * (n - 1) if label is None or isinstance(label, str) else _each("labels", label, n)
        only("eventplot", [k for k in given if k not in EventCollection._keys])
        upright = _upright(orientation)
        self._dated(int(upright), rows[0])
        first = self.figure._core.events(self._index, rows, numbers(lineoffsets), numbers(linelengths))
        made = []
        for i in range(n):
            look = take(
                "eventplot", given | {k: v[i] for k, v in looks.items()} | {"label": labels[i]}, EventCollection._keys
            )
            place = {k: values(v).reshape(-1).tolist() for k, v in (("offset", lineoffsets), ("length", linelengths))}
            row = {k: v[i % len(v)] for k, v in place.items()} | {"positions": numbers(rows[i]), "upright": upright}
            event = EventCollection.__new__(EventCollection)
            event._row = row
            made.append(self._add_one(event, first + i, look | {"upright": upright}))
        self.figure._core.settle(self._index)
        return made

    def ecdf(self, x, weights=None, *, complementary=False, orientation="vertical", compress=False, **given):
        """The share of values that are not above each, from 0 to 1, as a line by steps. `complementary` is the share above."""
        look = take("ecdf", given, Line2D._keys)
        sideways = _sideways(orientation, None)
        self._dated(int(sideways), x)
        weights = None if weights is None else numbers(weights)
        index = self.figure._core.ecdf(self._index, numbers(x), weights, bool(complementary), sideways, bool(compress))
        return self._add(Line2D, index, look)

    def grouped_bar(
        self,
        heights,
        *,
        positions=None,
        group_spacing=1.5,
        bar_spacing=0.08,
        tick_labels=None,
        labels=None,
        orientation="vertical",
        colors=None,
        bottom=None,
        **given,
    ):
        """Bars of several series side by side: lists of heights, a dict of them by name, or a table with a column for each."""
        look = take("grouped_bar", given, BarContainer._keys)
        if hasattr(heights, "columns") and hasattr(heights, "to_numpy"):
            labels = list(heights.columns) if labels is None else labels
            tick_labels = list(heights.index) if tick_labels is None else tick_labels
            heights = heights.to_numpy()
        elif hasattr(heights, "keys"):
            if labels is not None:
                raise ValueError("the names of a dict are the labels")
            labels, heights = list(heights.keys()), list(heights.values())
        rows = _groups(heights)
        n = len(rows[0]) if rows else 0
        at = numbers(range(n) if positions is None else positions)
        if labels is not None and len(labels) != len(rows):
            raise ValueError(f"{len(labels)} labels for {len(rows)} series")
        sideways = _sideways(orientation, None)
        first = self.figure._core.grouped_bar(self._index, at, rows, float(group_spacing), float(bar_spacing), sideways)
        made = []
        for i in range(len(rows)):
            one = dict(look)
            if labels is not None:
                one["label"] = labels[i]
            if colors is not None:
                one["color"] = list(colors)[i % len(colors)]
            if bottom is not None:
                one["bottom"] = numbers(bottom)
            made.append(self._add_one(BarContainer, first + i, one))
        self.figure._core.settle(self._index)
        if tick_labels is not None:
            self._set_ticks(1 if sideways else 0, at, list(tick_labels))
        return _GroupedBars(made)

    def spy(self, Z, precision=0, marker=None, markersize=None, aspect="equal", origin="upper", **given):
        """Where a matrix is not zero: as cells, or as points if `marker` or `markersize` is given or the matrix is sparse."""
        if origin not in ("upper", "lower"):
            raise ValueError("the origin is 'upper' or 'lower'")
        sparse = Z.tocoo() if hasattr(Z, "tocoo") else None
        if sparse is not None:
            (rows, cols) = sparse.shape
            found = zip(sparse.row.tolist(), sparse.col.tolist(), sparse.data.tolist())
            if precision != "present":
                found = [f for f in found if abs(f[2]) > precision]
        else:
            rows, cols, cells = matrix(_table(Z))
            found = [(i // cols, i % cols) for i, v in enumerate(cells.tolist()) if abs(v) > precision]
        if sparse is None and marker is None and markersize is None:
            only("spy", ["interpolation"] if "interpolation" in given else [])
            look = take("spy", given, AxesImage._keys)
            index = self.figure._core.spy(self._index, rows, cols, cells, float(precision), origin == "upper")
            self.set_aspect(aspect)
            return self._add(AxesImage, index, look)
        look = take("spy", given, Line2D._keys)
        line = self.plot([f[1] for f in found], [f[0] for f in found], linestyle="none", marker=marker or "s")[0]
        line._put_all(look | ({} if markersize is None else {"size": float(markersize)}))
        self.set_xlim(-0.5, cols - 0.5)
        self.set_ylim(*((rows - 0.5, -0.5) if origin == "upper" else (-0.5, rows - 0.5)))
        self.set_aspect(aspect)
        return line

    def barbs(self, *args, sizes=None, barb_increments=None, flip_barb=False, **given):
        """Wind barbs: `barbs(U, V)`, `barbs(X, Y, U, V)`, and after them numbers that give the colours."""
        if len(args) not in (2, 3, 4, 5):
            raise TypeError("barbs takes U and V, or X, Y, U and V, and then C")
        look = take("barbs", given, Barbs._keys)
        index, shade = self._vectors(args, self.figure._core.barbs, self.figure._core.barbs_grid)
        first = {} if shade is None else {"numbers": numbers(shade)}
        if barb_increments:
            steps = {"half": 5, "full": 10, "flag": 50} | barb_increments
            only("barb_increments", [k for k in steps if k not in ("half", "full", "flag")])
            first["steps"] = [float(steps[k]) for k in ("half", "full", "flag")]
        if sizes:
            parts = {"spacing": 0.125, "height": 0.4, "width": 0.25, "emptybarb": 0.12} | sizes
            only("sizes", [k for k in parts if k not in ("spacing", "height", "width", "emptybarb")])
            first["parts"] = [float(parts[k]) for k in ("spacing", "height", "width", "emptybarb")]
        first["flip"] = [bool(f) for f in flip_barb] if many(flip_barb) else [bool(flip_barb)]
        if "length" in look:
            look["length"] = 3.5 * float(look["length"])  # matplotlib counts it in these units
        return self._add(Barbs, index, first | look)


def _are_names(x):
    """Whether these are names, as of things that are counted."""
    if isinstance(x, str) or not many(x):
        return isinstance(x, str)
    kind = getattr(getattr(x, "dtype", None), "kind", None)
    if kind in "iufb" if kind else False:
        return False
    items = x.tolist() if hasattr(x, "tolist") else list(x)
    return bool(items) and all(isinstance(v, str) for v in items)


MIXINS = [Bins]
PYPLOT = [
    "barbs", "ecdf", "eventplot", "grouped_bar", "hexbin", "hist", "hist2d", "spy", "stairs",
]  # fmt: skip
__all__ = ["Barbs", "EventCollection", "PolyCollection", "StepPatch"]
