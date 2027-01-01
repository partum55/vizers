"""Statistical charts with matplotlib's names."""

from ._artist import _ALIASES, Artist, BarContainer, Line2D, only, take
from ._data import colors, many, numbers, parse_format, values


def _flat(data):
    if isinstance(data, str):
        return [data]
    data = values(data)
    return data if isinstance(data, list) else data.reshape(-1)


def _like(value, x):
    """One number as many as there are in `x`."""
    value = numbers(value)
    return value.repeat(len(x)) if len(value) == 1 and len(x) != 1 else value


def _table(data):
    """A table of pandas as an array. An array of numers can become one of NumPy too, but NumPy may not be there."""
    return data.to_numpy() if hasattr(data, "to_numpy") and not hasattr(data, "dtype") else data


def _rows(data):
    """Rows of a table, or the one row that it is."""
    data = _table(data)
    if not hasattr(data, "dtype"):
        data = list(data)
        if any(many(row) for row in data):
            return [numbers(row) for row in data]
    data = values(data)
    if isinstance(data, list):
        raise TypeError("this takes numbers, not names")
    return [data[i] for i in range(data.shape[0])] if data.ndim == 2 else [data.reshape(-1)]


def _groups(data):
    """Groups of values as matplotlib reads them: columns of a table, things in a list, or the one group that it is."""
    data = _table(data)
    if getattr(data, "ndim", 0) == 2:
        data = data.T
    return _rows(data)


def _sideways(orientation, vert):
    if vert is not None:
        return not vert
    if orientation not in ("vertical", "horizontal"):
        raise ValueError("orientation is 'vertical' or 'horizontal'")
    return orientation == "horizontal"


def _own(look):
    return "color" in look and colors(look["color"])[1] is None


def _props(name, given, keys):
    """What is in `boxprops` and the like."""
    return take(name, given or {}, keys)


class _Body:
    """One box or violin of several."""

    def __init__(self, artist, index):
        self._artist, self._index = artist, index

    def set_facecolor(self, color):
        self._artist._put("one_color", (self._index, colors(color)[0]))

    set_color = set_facecolor

    def set_edgecolor(self, color):
        self._artist._put("one_edge", (self._index, colors(color)[0]))

    def set_alpha(self, alpha):
        if alpha not in (None, 1):
            raise NotImplementedError("one of several has no alpha of its own: give alpha to the chart")

    def set(self, **given):
        for key, value in given.items():
            setter = getattr(self, f"set_{_ALIASES.get(key, key)}", None)
            only("one box or violin", [] if setter else [key])
            setter(value)


class _Bodies(Artist):
    """Boxes or violins of one call. It is also the dict that matplotlib gives, with the bodies in it."""

    _keys = Artist._keys | {
        "color": "color",
        "facecolor": "color",
        "edgecolor": "edge",
        "linewidth": "edge_width",
    }
    _name = "boxes"

    def __getitem__(self, key):
        if key == self._name:
            return [_Body(self, i) for i in range(self._count)]
        raise NotImplementedError(f"only {self._name!r} can be changed one by one, not {key!r}")

    def keys(self):
        return [self._name]


class BoxPlot(_Bodies):
    """The boxes of one call."""

    @property
    def stats(self):
        """What was found in each group: quartiles, whiskers and outliers by matplotlib's names."""
        return self.figure._core.box_stats(self.axes._index, self._index)


class ViolinPlot(_Bodies):
    """The violins of one call."""

    _name = "bodies"


class ErrorbarContainer(Line2D):
    """A line with error bars."""

    _keys = Line2D._keys | {"ecolor": "error_color", "elinewidth": "error_width", "capsize": "cap"}

    def set_data(self, x, y):
        raise NotImplementedError("error bars do not move with new points: draw them again")


class PolyCollection(Artist):
    """The area between two curves."""

    _keys = Artist._keys | {"color": "color", "facecolor": "color", "edgecolor": "edge", "linewidth": "edge_width"}


class StemContainer(Artist):
    """The stems of one call."""

    _keys = Artist._keys | {
        "color": "color",
        "linewidth": "width",
        "linestyle": "dash",
        "marker": "marker",
        "markersize": "size",
    }


class Wedge(Artist):
    """One wedge of a pie."""

    _keys = Artist._keys | {"color": "color", "facecolor": "color", "edgecolor": "edge", "linewidth": "edge_width"}


class PieContainer:
    """A pie. It is also what matplotlib gives: the wedges, their names, and their shares if there are any."""

    def __init__(self, wedges, names, shares):
        self.wedges, self._parts = wedges, (wedges, names, *([shares] if shares else []))

    def __iter__(self):
        return iter(self._parts)

    def __len__(self):
        return len(self._parts)

    def __getitem__(self, i):
        return self._parts[i]


_DRAWN = {"alpha": "alpha", "zorder": "zorder"}
_FLIERS = {"color": "outlier_color", "markerfacecolor": "outlier_color", "marker": "marker", "markersize": "size"}


class Statistics:
    """The methods of `Axes` for statistical charts."""

    def _group_ticks(self, axis, at, labels):
        """Names the groups, beside those that are named already."""
        known = self.__dict__.setdefault("_group_names", {}).setdefault(axis, {})
        for place, label in zip(at, labels):
            if labels is not at or place not in known:
                known[place] = f"{place:g}" if labels is at else str(label)
        self._set_ticks(axis, list(known), list(known.values()))

    def _add_groups(self, kind, make, data, positions, widths, sideways, look, names, manage_ticks):
        groups = _groups(data)
        at = [float(v) for v in (range(1, len(groups) + 1) if positions is None else numbers(positions))]
        if names is not None and len(names) != len(groups):
            raise ValueError(f"{len(names)} labels for {len(groups)} groups")
        index = make(self._index, groups, _own(look))
        look |= {"at": numbers(at), "sideways": sideways}
        if widths is not None:
            look["widths"] = numbers(widths)
        artist = self._add(kind, index, look)
        artist._count = len(groups)
        if manage_ticks and groups:
            self._group_ticks(1 if sideways else 0, at, at if names is None else list(names))
        return artist

    def boxplot(
        self,
        x,
        notch=False,
        sym=None,
        vert=None,
        orientation="vertical",
        whis=1.5,
        positions=None,
        widths=None,
        patch_artist=None,
        showmeans=False,
        showcaps=False,
        showfliers=True,
        boxprops=None,
        tick_labels=None,
        flierprops=None,
        medianprops=None,
        whiskerprops=None,
        manage_ticks=True,
        *,
        labels=None,
        **given,
    ):
        """A box plot of each group: of each column of a table, or of each thing in a list.

        The boxes are full; `patch_artist=False` makes them outlines. Values that are not finite are left out.
        """
        look = take("boxplot", given, _Bodies._keys)
        look |= _props("boxprops", boxprops, {**_DRAWN, **_Bodies._keys})
        look |= _props("whiskerprops", whiskerprops, {"linewidth": "width"})
        look |= _props("medianprops", medianprops, {"color": "median_color", "linewidth": "median_width"})
        look |= _props("flierprops", flierprops, _FLIERS)
        if sym is not None:
            if sym == "":
                showfliers = False
            else:
                given = parse_format(sym)
                if given.pop("linestyle", "none") != "none":
                    raise NotImplementedError("outliers are not joined by a line")
                look |= take("sym", given, _FLIERS)
        look |= {
            "notch": bool(notch),
            "caps": bool(showcaps),
            "outliers": bool(showfliers),
            "mean": bool(showmeans),
            "filled": patch_artist is None or bool(patch_artist),
            "whiskers": tuple(float(v) for v in whis) if many(whis) else float(1.5 if whis is None else whis),
        }
        names = tick_labels if tick_labels is not None else labels
        sideways = _sideways(orientation, vert)
        core = self.figure._core
        return self._add_groups(BoxPlot, core.boxes, x, positions, widths, sideways, look, names, manage_ticks)

    def violinplot(
        self,
        dataset,
        positions=None,
        vert=None,
        orientation="vertical",
        widths=None,
        showmeans=False,
        showextrema=False,
        showmedians=True,
        quantiles=None,
        points=100,
        bw_method=None,
        side="both",
        facecolor=None,
        *,
        tick_labels=None,
        **given,
    ):
        """A violin for each group: for each column of a table, or for each thing in a list.

        The median and the quartiles are marked; `showmedians=False` takes them out.
        """
        look = take("violinplot", {"facecolor": facecolor} | given, _Bodies._keys)
        look |= {
            "mean": bool(showmeans),
            "ends": bool(showextrema),
            "median": bool(showmedians),
            "points": int(points),
            "side": side,
        }
        if quantiles is not None and len(quantiles) > 0:
            look["quantiles"] = _groups(quantiles)
        if bw_method is not None:
            if callable(bw_method):
                raise NotImplementedError("bw_method is 'scott', 'silverman' or a number, not a function")
            look["bandwidth"] = bw_method
        sideways = _sideways(orientation, vert)
        core = self.figure._core
        return self._add_groups(ViolinPlot, core.violins, dataset, positions, widths, sideways, look, tick_labels, True)

    def errorbar(
        self,
        x,
        y,
        yerr=None,
        xerr=None,
        fmt="",
        ecolor=None,
        elinewidth=None,
        capsize=None,
        barsabove=False,
        errorevery=1,
        **given,
    ):
        """A line, or points with `fmt="o"`, with the error of each. `fmt="none"` is only the errors."""
        given = {"ecolor": ecolor, "elinewidth": elinewidth, "capsize": capsize} | given
        look = take("errorbar", given, ErrorbarContainer._keys)
        text = {"linestyle": "none"} if str(fmt).lower() == "none" else parse_format(fmt)
        look = take("errorbar", text, Line2D._keys) | look
        for key, errors in (("x_errors", xerr), ("y_errors", yerr)):
            if errors is not None:
                rows = _rows(errors if many(errors) else [errors])
                if len(rows) > 2:
                    raise ValueError(
                        "errors are one number, one for each point, or a row of those down and one of those up"
                    )
                look[key] = (rows[0], rows[-1])
        start, every = errorevery if isinstance(errorevery, tuple) else (0, errorevery)
        if start < 0 or every < 1:
            raise ValueError("errorevery is a number over zero, or where to start and a number over zero")
        look |= {"every": (int(start), int(every)), "above": bool(barsabove)}
        index = self.figure._core.error_bars(self._index, _flat(x), _flat(y), "color" in look)
        return self._add(ErrorbarContainer, index, look)

    def _fill(self, name, x, low, high, where, interpolate, step, given, sideways):
        look = take(name, given, PolyCollection._keys)
        x = _flat(x)
        if where is not None:
            look["only"] = ([bool(v) for v in where], bool(interpolate))
        if step is not None:
            look["steps"] = step
        index = self.figure._core.area(self._index, x, _like(low, x), _like(high, x), sideways)
        return self._add(PolyCollection, index, look)

    def fill_between(self, x, y1, y2=0, where=None, interpolate=False, step=None, **given):
        """The area between two curves. It is see-through unless `alpha` is given, and has the colour of the line of the same
        number, so that a band goes with its line."""
        return self._fill("fill_between", x, y2, y1, where, interpolate, step, given, False)

    def fill_betweenx(self, y, x1, x2=0, where=None, step=None, interpolate=False, **given):
        """The area between two curves that go up."""
        return self._fill("fill_betweenx", y, x2, x1, where, interpolate, step, given, True)

    def stackplot(self, x, *args, labels=(), colors=None, baseline="zero", **given):
        """Layers on each other: `stackplot(x, a, b, c)`, or a table with a row for each."""
        look = take("stackplot", given, {**_DRAWN, "edgecolor": "edge", "linewidth": "edge_width"})
        layers = [row for part in args for row in _rows(part)]
        paints = [None] * len(layers) if colors is None else list(colors)
        if layers and not paints:
            raise ValueError("colors is empty")
        first = self.figure._core.stack(self._index, _flat(x), layers, baseline, colors is not None)
        labels, artists = list(labels), []
        for i in range(len(layers)):
            one = dict(look)
            if i < len(labels):
                one["label"] = labels[i]
            if paints[i % len(paints)] is not None:
                one["color"] = paints[i % len(paints)]
            artists.append(self._add(PolyCollection, first + i, one))
        return artists

    def pie(
        self,
        x,
        explode=None,
        labels=None,
        colors=None,
        autopct=None,
        pctdistance=None,
        labeldistance=1.1,
        startangle=90,
        radius=1,
        counterclock=False,
        wedgeprops=None,
        center=(0, 0),
        *,
        normalize=True,
        **rest,
    ):
        """A pie, or a ring with `wedgeprops={"width": 0.4}`.

        It starts at twelve o'clock and goes with the clock, unless `startangle` and `counterclock` say otherwise. Shares that do
        not fit on a wedge are written beside it.
        """
        from ._data import colors as paint

        only("pie", [k for k, v in rest.items() if v not in (None, False)])
        x = numbers(x)
        props = _props(
            "wedgeprops", wedgeprops, {**_DRAWN, "width": "ring", "edgecolor": "edge", "linewidth": "edge_width"}
        )
        options = {
            "start": float(startangle),
            "clockwise": not counterclock,
            "whole": bool(normalize),
            "radius": float(radius),
            "center": [float(v) for v in center],
            "name_distance": labeldistance,
            "share_distance": pctdistance,
        }
        names = [] if labels is None else [str(v) for v in labels]
        shares = []
        if autopct is not None:
            whole = float(x.sum()) if normalize else 1.0
            parts = [100.0 * float(v) / whole if whole else 0.0 for v in x]
            shares = [autopct(p) if callable(autopct) else autopct % p for p in parts]
        if labels is not None:
            options["names"] = names
        if shares:
            options["shares"] = [str(s) for s in shares]
        if explode is not None:
            options["apart"] = numbers(explode)
        if "ring" in props:
            options["hole"] = 1.0 - float(props.pop("ring")) / float(radius)
        if colors is not None:
            one, each = paint(colors)
            options["colors"] = [one] if each is None else each
        first = self.figure._core.pie(self._index, x, options)
        wedges = []
        for i in range(len(x)):
            one = dict(props)
            if names:
                one["label"] = names[i]
            wedges.append(self._add(Wedge, first + i, one))
        return PieContainer(wedges, names, shares)

    def barh(self, y, width, height=None, left=None, *, align="center", **given):
        """Bars that lie. `height` is the style's own unless given. The first one is at the bottom."""
        look = take("barh", given, BarContainer._keys)
        if align not in ("center", "edge"):
            raise ValueError("align is 'center' or 'edge'")
        y = _flat(y)
        width = _like(width, y)
        if height is not None:
            look["widths"] = numbers(height)
        if left is not None:
            look["bottom"] = numbers(left)
        look["from_edge"] = align == "edge"
        return self._add(BarContainer, self.figure._core.bars_across(self._index, y, width, _own(look)), look)

    def step(self, x, y, *args, where="pre", **given):
        """A line that goes by steps: `where` is "pre", "post" or "mid", for where it jumps."""
        if where not in ("pre", "post", "mid"):
            raise ValueError("where is 'pre', 'post' or 'mid'")
        lines = self.plot(x, y, *args, **given)
        for line in lines:
            line._put("steps", where)
        return lines

    def stem(
        self,
        *args,
        linefmt=None,
        markerfmt=None,
        basefmt=None,
        bottom=0,
        label=None,
        orientation="vertical",
    ):
        """Points on lines from `bottom`: `stem(heads)` or `stem(places, heads)`."""
        args = list(args)
        if args and isinstance(args[-1], str) and len(args) > 1:
            linefmt = args.pop() if linefmt is None else linefmt
        if not 1 <= len(args) <= 2:
            raise TypeError("stem takes the heads, or the places and the heads")
        heads = _flat(args[-1])
        places = _flat(args[0]) if len(args) == 2 else numbers(range(len(heads)))
        sideways = _sideways(orientation, None)
        look = {"bottom": float(bottom), "sideways": sideways, "label": label}
        if linefmt is not None:
            look |= take("linefmt", parse_format(linefmt), {"color": "color", "linestyle": "dash"})
        if markerfmt is not None:
            if markerfmt.strip():
                given = parse_format(markerfmt)
                if given.pop("linestyle", "none") != "none":
                    raise NotImplementedError("the heads of stems are not joined by a line")
                look |= take("markerfmt", given, {"color": "marker_color", "marker": "marker"})
            else:
                look["heads"] = False
        if basefmt is not None:
            if basefmt.strip():
                given = parse_format(basefmt)
                if given.pop("linestyle", "-") != "-":
                    raise NotImplementedError("the line that stems stand on is solid")
                look |= take("basefmt", given, {"color": "base_color"})
            else:
                look["base"] = False
        if label is None:
            del look["label"]
        index = self.figure._core.stems(self._index, places, heads, "color" in look)
        return self._add(StemContainer, index, look)


MIXINS = [Statistics]
PYPLOT = [
    "barh", "boxplot", "errorbar", "fill_between", "fill_betweenx", "pie", "stackplot", "stem", "step", "violinplot",
]  # fmt: skip
