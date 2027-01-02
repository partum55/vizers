"""Statistical charts with matplotlib's names."""

from ._artist import _ALIASES, Artist, BarContainer, Line2D, only, take
from ._data import colors, flat, many, number, numbers, parse_format, values
from ._marks import pie_words
from ._settings import rcParams
from ._state import CollectionState, PatchState
from ._text import FONT, _one_name


def _bar_errors(given):
    """What `bar` and `barh` take beside the look of the bars, and the rest."""
    names = ("xerr", "yerr", "ecolor", "capsize", "tick_label", "error_kw")
    found = {k: given[k] for k in names if given.get(k) is not None}
    found["error_kw"] = dict(found.get("error_kw") or {})
    return found, {k: v for k, v in given.items() if k not in names}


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


def _errors(errors):
    """How far errors go down and up."""
    rows = _rows(errors if many(errors) else [errors])
    if len(rows) > 2:
        raise ValueError("errors are one number, one for each point, or a row of those down and one of those up")
    return rows[0], rows[-1]


def _sideways(orientation, vert):
    if vert is not None:
        return not vert
    if orientation not in ("vertical", "horizontal"):
        raise ValueError("orientation is 'vertical' or 'horizontal'")
    return orientation == "horizontal"


def _props(name, given, keys):
    """What is in `boxprops` and the like."""
    return take(name, given or {}, keys)


class _Body:
    """One box or violin of several."""

    def __init__(self, artist, index):
        self._artist, self._index = artist, index

    def set_facecolor(self, color):
        self._artist._put("one_color", (self._index, colors(color)[0]))

    def set_color(self, color):
        """The colour of a box: of its area, or as in matplotlib of its outline if `patch_artist` did not ask for areas."""
        self.set_facecolor(color)
        if not getattr(self._artist, "_areas", True):
            self._artist._put("one_hollow", self._index)

    def get_xdata(self):
        """The corners of a box, from the lower left one and round to it again."""
        return self._corners(0)

    def get_ydata(self):
        return self._corners(1)

    def _corners(self, side):
        at, half, *_ = self._artist._spans(self._index)
        s = self._artist.stats[self._index]
        across, along = (
            [at - half, at + half, at + half, at - half, at - half],
            [s[q] for q in ("q1", "q1", "q3", "q3", "q1")],
        )
        return numbers(across if side == int(self._artist._lying) else along)

    def set_edgecolor(self, color):
        self._artist._put("one_edge", (self._index, colors(color)[0]))

    set_fc, set_ec = set_facecolor, set_edgecolor

    def set_linewidth(self, width):
        """That of its edge, which is seen once it has a colour."""
        self._artist._put("one_edge_width", (self._index, float(width)))

    set_lw = set_linewidth

    def get_facecolor(self):
        faces = self._artist._get("faces")
        return faces[self._index if len(faces) > 1 else 0]

    def set_alpha(self, alpha):
        """How opaque its inside is."""
        if alpha is not None:
            self.set_facecolor((*map(float, self.get_facecolor()[:3]), float(alpha)))

    def set(self, **given):
        for key, value in given.items():
            setter = getattr(self, f"set_{_ALIASES.get(key, key)}", None)
            only("one box or violin", [] if setter else [key])
            setter(value)


class _Line:
    """One whisker, median or the like of several, or all such lines of some violins."""

    _keys = {
        "color": "color",
        "markerfacecolor": "color",
        "markeredgecolor": "color",
        "edgecolor": "color",
        "linewidth": "width",
        "linestyle": "dash",
        "markersize": "width",
    }

    def __init__(self, artist, *place):
        self._artist, self._place = artist, place

    def set(self, **given):
        if "marker" in given and self._place[0] == "fliers":
            self._artist._put("one_marker", (self._place[1], given.pop("marker")))
        keys = self._keys | {"visible": "visible", "alpha": "alpha"}
        for key, value in take(f"{self._place[0]!r}", given, keys).items():
            if key == "visible":
                key, value = "dash", "-" if value else "none"
            elif key == "alpha":
                raise NotImplementedError("one of several has no alpha of its own: give a colour with one")
            self._artist._put("one_line", (*self._place, key, colors(value)[0] if key == "color" else value))

    def __getattr__(self, name):
        if name.startswith("set_") and (key := _ALIASES.get(name[4:], name[4:])) in {
            *self._keys,
            "visible",
            "alpha",
            "marker",
        }:
            return lambda value: self.set(**{key: value})
        raise AttributeError(f"{self._place[0]!r} have no {name!r}")

    def _values(self, lying):
        """Where it is along the axis of the values."""
        kind, i = self._place
        box = i // 2 if kind in ("whiskers", "caps") else i
        s = self._artist.stats[box]
        if self._artist._lying != lying:
            at, half, waist, cap = self._artist._spans(box)
            far = {"medians": waist, "caps": cap, "means": half}.get(kind, 0.0)
            return numbers([at] * len(s["fliers"]) if kind == "fliers" else [at - far, at + far])
        end = "whishi" if i % 2 else "whislo"
        found = {"whiskers": (s["q3" if i % 2 else "q1"], s[end]), "caps": (s[end],) * 2, "fliers": s["fliers"]}
        found |= {"medians": (s["med"],) * 2, "means": (s["mean"],) * 2}
        return numbers(found[kind])

    def get_xdata(self):
        return self._values(True)

    def get_ydata(self):
        return self._values(False)


class _Bodies(Artist):
    """Boxes or violins of one call. It is also the dict that matplotlib gives, with the bodies in it."""

    _keys = Artist._keys | {
        "color": "color",
        "facecolor": "color",
        "edgecolor": "edge",
        "linewidth": "edge_width",
        "hatch": "hatch",
    }
    _name = "boxes"

    _others = {}  # the other things in the dict, and how many there are for each body

    def __getitem__(self, key):
        if key == self._name:
            return [_Body(self, i) for i in range(self._count)]
        if key not in self.keys():
            raise KeyError(key)
        return self._other(key)

    def _other(self, key):
        return [_Line(self, key, i) for i in range(self._others[key] * self._count)]

    def __contains__(self, key):
        return key in self.keys()

    def __iter__(self):
        return iter(self.keys())

    def keys(self):
        return [self._name, *self._others]

    def values(self):
        return [self[key] for key in self.keys()]

    def items(self):
        return [(key, self[key]) for key in self.keys()]


class BoxPlot(_Bodies):
    """The boxes of one call."""

    _others = {"whiskers": 2, "caps": 2, "medians": 1, "fliers": 1, "means": 1}

    @property
    def stats(self):
        """What was found in each group: quartiles, whiskers and outliers by matplotlib's names."""
        return self.figure._core.box_stats(self.axes._index, self._index)

    def _spans(self, i):
        """Where a box stands, and half of its width, of its median and of the ends of its whiskers."""
        return self.figure._core.box_spans(self.axes._index, self._index)[i]


class ViolinPlot(_Bodies):
    """The violins of one call."""

    _name = "bodies"
    _others = {"cmeans": 1, "cmedians": 1, "cquantiles": 1, "cmins": 1, "cmaxes": 1, "cbars": 1}

    def _other(self, key):
        return _Line(self, key)


class ErrorbarContainer(Line2D):
    """A line with error bars."""

    _keys = Line2D._keys | {
        "ecolor": "error_color",
        "elinewidth": "error_width",
        "elinestyle": "error_dash",
        "capsize": "cap",
        "capthick": "cap_line",
    }

    def set_data(self, x, y):
        raise NotImplementedError("error bars do not move with new points: draw them again")


class PolyCollection(CollectionState, Artist):
    """The area between two curves."""

    _keys = Artist._keys | {"color": "color", "facecolor": "color", "edgecolor": "edge", "linewidth": "edge_width"}
    _keys |= {"linestyle": "dash", "hatch": "hatch", "hatchcolor": "hatch_color"}


class _StemPart:
    """The heads, the lines or the base of stems."""

    def __init__(self, stems, keys):
        self._stems, self._keys = stems, keys

    def set(self, **given):
        for key, value in take("part of stems", given, self._keys | {"visible": "visible"}).items():
            if key == "visible":
                key = next(iter(self._keys.values())).replace("marker_color", "heads").replace("base_color", "base")
                if key == "color":
                    key, value = "dash", "-" if value else "none"
            self._stems._put(key, colors(value)[0] if key.endswith("color") else value)

    def __getattr__(self, name):
        if name.startswith("set_") and (key := _ALIASES.get(name[4:], name[4:])) in {*self._keys, "visible"}:
            return lambda value: self.set(**{key: value})
        raise AttributeError(f"this part of stems has no {name!r}")


class StemContainer(Artist):
    """The stems of one call. It is also matplotlib's three parts: the heads, the lines, and what they stand on."""

    @property
    def markerline(self):
        keys = {"color": "marker_color", "markerfacecolor": "marker_color", "marker": "marker", "markersize": "size"}
        return _StemPart(self, keys)

    @property
    def stemlines(self):
        return _StemPart(self, {"color": "color", "linewidth": "width", "linestyle": "dash"})

    @property
    def baseline(self):
        return _StemPart(self, {"color": "base_color", "linestyle": "base_dash"})

    def __iter__(self):
        return iter((self.markerline, self.stemlines, self.baseline))

    _keys = Artist._keys | {
        "color": "color",
        "linewidth": "width",
        "linestyle": "dash",
        "marker": "marker",
        "markersize": "size",
    }


class Wedge(PatchState, Artist):
    """One wedge of a pie."""

    _keys = Artist._keys | {"color": "color", "facecolor": "color", "edgecolor": "edge", "linewidth": "edge_width"}
    _keys |= {"linestyle": "dash", "hatch": "hatch", "hatchcolor": "hatch_color"}

    def _shaped(self):
        """The same as a shape of `vizers.patches`."""
        from . import patches

        x, y, r, start, end, hole = self._get("sector")
        return patches.Wedge((x, y), r, start, end, width=r - hole)

    center = property(lambda self: self._get("sector")[:2], doc="The middle of its circle.")
    r = property(lambda self: self._get("sector")[2], doc="The radius of its circle.")
    theta1 = property(lambda self: self._get("sector")[3], doc="Where it begins, in degrees.")
    theta2 = property(lambda self: self._get("sector")[4], doc="Where it ends, in degrees.")

    @property
    def width(self):
        """How far it goes in from the edge of its circle, or `None` up to the middle."""
        r, _, _, hole = self._get("sector")[2:]
        return r - hole if hole else None

    def get_path(self):
        return self._shaped().get_path()


class PieContainer:
    """A pie. It is also what matplotlib gives: the wedges, their names, and their shares if there are any."""

    def __init__(self, wedges, names, shares, values):
        self.values = values
        self.wedges, self._parts = wedges, (wedges, names, *([shares] if shares else []))

    def __iter__(self):
        return iter(self._parts)

    def __len__(self):
        return len(self._parts)

    def __getitem__(self, i):
        return self._parts[i]


_DRAWN = {"alpha": "alpha", "zorder": "zorder"}
_MEANS = {
    "color": "mean_color",
    "linewidth": "mean_width",
    "linestyle": "mean_dash",
    "marker": "mean_marker",
    "markersize": "mean_size",
    "markerfacecolor": "mean_fill",
    "markeredgecolor": "mean_edge",
}


def _lines(name):
    return {"color": f"{name}_color", "linewidth": f"{name}_width", "linestyle": f"{name}_dash"}


_FLIERS = {
    "color": "outlier_color",
    "marker": "marker",
    "markersize": "size",
    "markerfacecolor": "outlier_fill",
    "markeredgecolor": "outlier_edge",
    "markeredgewidth": "outlier_edge_width",
}


_EDGE = {"edgecolor": "edge", "ec": "edge", "linewidth": "edge_width", "lw": "edge_width"}


def error_rows(errors):
    """How far errors go down and up."""
    rows = _rows(errors if many(errors) else [errors])
    if len(rows) > 2:
        raise ValueError("errors are one number, one for each point, or a row of those down and one of those up")
    return rows[0], rows[-1]


def _every(errorevery):
    start, every = errorevery if isinstance(errorevery, tuple) else (0, errorevery)
    if start < 0 or every < 1:
        raise ValueError("errorevery is a number over zero, or where to start and a number over zero")
    return int(start), int(every)


def every_of(errorevery, n):
    """The points of `n` that have errors."""
    start, every = _every(errorevery)
    return range(start, n, every)


def stem_look(linefmt, markerfmt, basefmt, bottom, label):
    """The look of stems for the core, from matplotlib's three formats."""
    look = {"bottom": number(bottom)} | ({} if label is None else {"label": label})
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
            look |= take("basefmt", given, {"color": "base_color", "linestyle": "base_dash"})
        else:
            look["base"] = False
    return look


class _Kde:
    """What a function given as `bw_method` is told of a group."""

    def __init__(self, data):
        self.dataset = [data]
        self.num_dp = self.n = len(data)
        self.dim = self.d = 1

    def scotts_factor(self):
        return self.n**-0.2

    def silverman_factor(self):
        return (self.n * 0.75) ** -0.2


class Statistics:
    """The methods of `Axes` for statistical charts."""

    def _add_groups(self, kind, make, groups, positions, widths, sideways, look, names, ticks):
        look |= {"sideways": sideways, "ticks": bool(ticks)}
        if positions is not None:
            self._dated(int(sideways), positions)
            look["at"] = numbers(positions)
        if names is not None:
            look["names"] = [str(v) for v in names]
        if widths is not None:
            look["widths"] = numbers(widths)
        artist = self._add(kind, make(self._index, groups), look)
        artist._count, artist._lying = len(groups), sideways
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
        showcaps=None,
        showbox=True,
        showfliers=True,
        boxprops=None,
        tick_labels=None,
        flierprops=None,
        medianprops=None,
        whiskerprops=None,
        capprops=None,
        capwidths=None,
        meanline=False,
        meanprops=None,
        manage_ticks=True,
        bootstrap=None,
        usermedians=None,
        conf_intervals=None,
        autorange=False,
        *,
        labels=None,
        _make=None,
        **given,
    ):
        """A box plot of each group: of each column of a table, or of each thing in a list.

        The boxes are full; `patch_artist=False` makes them outlines. Values that are not finite are left out.
        """
        look = take("boxplot", given, _Bodies._keys)
        look |= _props("boxprops", boxprops, {**_DRAWN, **_Bodies._keys, "linestyle": "edge_dash"})
        if patch_artist is None and {"edge_dash", "edge_width"} & look.keys() and "edge" not in look:
            patch_artist = False  # what is said of lines is for boxes that are outlines, as matplotlib's are
        look |= _props("whiskerprops", whiskerprops, _lines("whisker"))
        look |= _props("medianprops", medianprops, _lines("median"))
        look |= _props("capprops", capprops, _lines("cap") | {"linewidth": "cap_line"})
        look |= _props("meanprops", meanprops, _MEANS)
        if capprops or capwidths is not None:
            showcaps = True if showcaps is None else showcaps
        if capwidths is not None:
            look["cap_widths"] = numbers(capwidths)
        look |= {"mean_line": bool(meanline), "bodies": bool(showbox)}
        look |= _props("flierprops", flierprops, _FLIERS)
        if sym is not None:
            if sym == "":
                showfliers = False
            else:
                given = parse_format(sym)
                if given.pop("linestyle", "none") != "none":
                    raise NotImplementedError("outliers are not joined by a line")
                look |= take("sym", given, _FLIERS)
        whiskers = {"whiskers": tuple(float(v) for v in whis) if many(whis) else float(1.5 if whis is None else whis)}
        look |= {} if _make else whiskers
        look |= {
            "notch": bool(notch),
            "caps": bool(showcaps),
            "outliers": bool(showfliers),
            "mean": bool(showmeans),
            "filled": patch_artist is None or bool(patch_artist),
        }
        if autorange:
            look["whole_if_flat"] = True
        if bootstrap is not None:
            look["drawn_again"] = int(bootstrap)
        if usermedians is not None:
            look["medians"] = [None if v is None else float(v) for v in usermedians]
        if conf_intervals is not None:
            look["notches"] = [None if v is None else (float(v[0]), float(v[1])) for v in conf_intervals]
        names = tick_labels if tick_labels is not None else labels
        sideways = _sideways(orientation, vert)
        core = self.figure._core
        made = self._add_groups(
            BoxPlot,
            _make or core.boxes,
            x if _make else _groups(x),
            positions,
            widths,
            sideways,
            look,
            names,
            manage_ticks,
        )
        made._areas = bool(patch_artist)
        return made

    def bxp(self, bxpstats, positions=None, **given):
        """Box plots of statistics that are there already: a dict for each, with "med", "q1", "q3", "whislo" and "whishi", and if
        there are any "mean", "cilo", "cihi", "fliers" and "label"."""
        given = {{"shownotches": "notch"}.get(k, k): v for k, v in given.items()}
        names = [s.get("label") for s in bxpstats]
        names = None if all(n is None for n in names) else ["" if n is None else n for n in names]
        make = self.figure._core.bxp
        stats = [dict(s) for s in bxpstats]
        return self.boxplot(stats, positions=positions, _make=make, tick_labels=names, **given)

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
        linecolor=None,
        *,
        tick_labels=None,
        _make=None,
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
        if linecolor is not None:
            look["line_color"] = linecolor
        if bw_method is not None:
            look["bandwidth"] = (
                [float(bw_method(_Kde(g))) for g in _groups(dataset)] if callable(bw_method) else bw_method
            )
        sideways = _sideways(orientation, vert)
        core = self.figure._core
        return self._add_groups(
            ViolinPlot,
            _make or core.violins,
            dataset if _make else _groups(dataset),
            positions,
            widths,
            sideways,
            look,
            tick_labels,
            True,
        )

    def violin(self, vpstats, positions=None, **given):
        """Violins of statistics that are there already: a dict for each, with "coords", "vals", "mean", "median", "min" and
        "max", and if there are any "quantiles"."""
        return self.violinplot([dict(s) for s in vpstats], positions, _make=self.figure._core.violin, **given)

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
        lolims=False,
        uplims=False,
        xlolims=False,
        xuplims=False,
        **given,
    ):
        """A line, or points with `fmt="o"`, with the error of each. `fmt="none"` is only the errors."""
        capsize = capsize if capsize is not None else rcParams["errorbar.capsize"] or None
        given = {"ecolor": ecolor, "elinewidth": elinewidth, "capsize": capsize} | given
        look = take("errorbar", given, ErrorbarContainer._keys)
        text = {"linestyle": "none"} if str(fmt).lower() == "none" else parse_format(fmt)
        look = take("errorbar", text, Line2D._keys) | look
        for key, errors in (("x_errors", xerr), ("y_errors", yerr)):
            if errors is not None:
                look[key] = error_rows(errors)
        look |= {"every": _every(errorevery), "above": bool(barsabove)}
        for key, limits in (("y_lower", lolims), ("y_upper", uplims), ("x_lower", xlolims), ("x_upper", xuplims)):
            if limits is not False:
                look[key] = [bool(v) for v in (limits if many(limits) else [limits])]
        index = self.figure._core.error_bars(self._index, flat(x), flat(y))
        return self._add(ErrorbarContainer, index, look)

    def _fill(self, name, x, low, high, where, interpolate, step, given, sideways):
        look = take(name, given, PolyCollection._keys)
        if where is not None:
            look["only"] = ([bool(v) for v in where], bool(interpolate))
        if step is not None:
            look["steps"] = step
        for limit in (low, high):
            self._dated(int(not sideways), limit)
        index = self.figure._core.area(self._index, flat(x), numbers(low), numbers(high), sideways)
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
        look = take(
            "stackplot",
            given,
            {
                **_DRAWN,
                "edgecolor": "edge",
                "linewidth": "edge_width",
                "linestyle": "dash",
                "hatch": "hatch",
                "hatchcolor": "hatch_color",
            },
        )
        hatches = look.pop("hatch", None)
        hatches = [hatches] if isinstance(hatches, str) else list(hatches or [None])
        layers = [row for part in args for row in _rows(part)]
        paints = [None] * len(layers) if colors is None else list(colors)
        if layers and not paints:
            raise ValueError("colors is empty")
        first = self.figure._core.stack(self._index, flat(x), layers, baseline)
        labels, artists = list(labels), []
        for i in range(len(layers)):
            one = dict(look)
            if i < len(labels):
                one["label"] = labels[i]
            if hatches[i % len(hatches)] is not None:
                one["hatch"] = hatches[i % len(hatches)]
            if paints[i % len(paints)] is not None:
                one["color"] = paints[i % len(paints)]
            artists.append(self._add_one(PolyCollection, first + i, one))
        self.figure._core.settle(self._index)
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
        startangle=None,
        radius=1,
        counterclock=None,
        wedgeprops=None,
        center=(0, 0),
        *,
        normalize=True,
        textprops=None,
        rotatelabels=False,
        hatch=None,
        frame=False,
        shadow=False,
        **rest,
    ):
        """A pie, or a ring with `wedgeprops={"width": 0.4}`.

        It starts at twelve o'clock and goes with the clock. With a `startangle` of your own it goes against the clock from there,
        as in matplotlib, unless `counterclock` says otherwise. Shares that do not fit on a wedge are written beside it.
        """
        from ._data import colors as paint

        if counterclock is None:
            counterclock = startangle is not None
        startangle = 90 if startangle is None else startangle
        only("pie", [k for k, v in rest.items() if v not in (None, False)])
        x = numbers(x)
        props = _props(
            "wedgeprops",
            wedgeprops,
            {
                **_DRAWN,
                "width": "ring",
                "edgecolor": "edge",
                "linewidth": "edge_width",
                "linestyle": "dash",
                "hatch": "hatch",
            },
        )
        options = take("textprops", _one_name(textprops or {}), FONT)
        if hatch is not None:
            options["hatches"] = [hatch] if isinstance(hatch, str) else list(hatch)
        options |= {
            "turned": bool(rotatelabels),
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
        if shadow:
            given = {"ox": -0.02, "oy": -0.02, "shade": 0.7, "alpha": 0.5} | (
                shadow if isinstance(shadow, dict) else {}
            )
            line = take("shadow", {k: given.pop(k) for k in [*given] if k in _EDGE}, _EDGE)
            only("shadow", [k for k in given if k not in ("ox", "oy", "shade", "alpha", "label")])
            sizes = [float(given[k]) for k in ("ox", "oy", "shade", "alpha")]
            options["shadow"] = (sizes, line.get("edge"), float(line.get("edge_width", 1.0)))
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
            wedges.append(self._add_one(Wedge, first + i, one))
        self.figure._core.settle(self._index)
        if frame:
            self.axis("on")
        words = self._add_one(Artist, first + len(wedges), {})
        names = pie_words(words, names or [""] * len(wedges), False)
        return PieContainer(wedges, names, pie_words(words, shares, True), x)

    def barh(self, y, width, height=None, left=None, *, align="center", **given):
        """Bars that lie. `height` is the style's own unless given. The first one is at the bottom."""
        errors, given = _bar_errors(given)
        look = take("barh", given, BarContainer._keys)
        if align not in ("center", "edge"):
            raise ValueError("align is 'center' or 'edge'")
        if height is not None:
            look["widths"] = numbers(height)
        if left is not None:
            self._dated(0, left)
            look["bottom"] = numbers(left)
        look["from_edge"] = align == "edge"
        bars = self._add(BarContainer, self.figure._core.bars_across(self._index, flat(y), numbers(width)), look)
        return self._finish_bars(bars, flat(y), errors, 1)

    def _finish_bars(self, bars, at, errors, axis):
        """Names at the axis, and how uncertain each bar is."""
        labels = errors.pop("tick_label", None)
        if labels is not None:
            labels = [labels] * len(at) if isinstance(labels, str) else labels
            self._set_ticks(axis, None if isinstance(at, list) else at, labels)
        along, across = (errors.pop(k, None) for k in (("xerr", "yerr") if axis else ("yerr", "xerr")))
        if along is not None or across is not None:
            look = {**errors.pop("error_kw"), **errors}
            look = take("error_kw", look, ErrorbarContainer._keys)
            down, up = _errors([float("nan")] if along is None else along)
            if across is not None:
                look["y_errors" if axis else "x_errors"] = _errors(across)
            core = self.figure._core
            bars.errorbar = self._add(ErrorbarContainer, core.bar_errors(self._index, bars._index, down, up), look)
        return bars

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
        heads = flat(args[-1])
        places = flat(args[0]) if len(args) == 2 else numbers(range(len(heads)))
        sideways = _sideways(orientation, None)
        look = stem_look(linefmt, markerfmt, basefmt, bottom, label) | {"sideways": sideways}
        index = self.figure._core.stems(self._index, places, heads)
        return self._add(StemContainer, index, look)


MIXINS = [Statistics]
PYPLOT = [
    "barh", "boxplot", "errorbar", "fill_between", "fill_betweenx", "pie", "stackplot", "stem", "step", "violinplot",
]  # fmt: skip
